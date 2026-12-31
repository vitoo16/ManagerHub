//! Local-first Facepack / Logopack (`graphics/config.xml`) indexer & GPU-drawn KPI Rings.
//!
//! Zero game injection, zero local HTTP image servers: scans standard Sports Interactive
//! `graphics/` folders (plus an optional custom path in `StudioSettings`) on a background thread
//! and renders matched PNG/JPG portraits & club crests natively via `gpui::img(PathBuf)`.

use super::*;
use gpui::{ObjectFit, PathBuilder, canvas, img, point};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_SCAN_DEPTH: usize = 6;
const MAX_CONFIG_FILES: usize = 512;
const MAX_CONFIG_BYTES: u64 = 64 * 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

#[derive(Clone, Debug, Default)]
pub(super) struct GraphicsPackIndex {
    pub faces: HashMap<u32, PathBuf>,
    pub logos: HashMap<u32, PathBuf>,
    pub scanned_roots: Vec<PathBuf>,
}

pub(super) struct AssetsPackState {
    pub index: Arc<GraphicsPackIndex>,
    pub scanning: bool,
    pub path_input: Entity<InputState>,
}

impl AssetsPackState {
    pub(super) fn from_settings(
        settings: &crate::studio_settings::StudioSettings,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) -> Self {
        let initial_custom = settings.custom_graphics_dir.as_deref();
        let path_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx)
                .placeholder("C:\\Users\\...\\Football Manager 2026\\graphics");
            if let Some(p) = initial_custom
                && !p.trim().is_empty()
            {
                input.set_value(p.trim().to_owned(), window, cx);
            }
            input
        });
        Self {
            index: Arc::new(GraphicsPackIndex::default()),
            scanning: false,
            path_input,
        }
    }
}

/// Discovers default Sports Interactive `graphics/` directories plus an optional custom directory.
pub(super) fn discover_graphics_roots(custom_dir: Option<&str>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(custom) = custom_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            roots.push(p);
        }
    }
    let mut doc_dirs = Vec::new();
    if let Some(docs) = dirs::document_dir() {
        doc_dirs.push(docs);
    }
    if let Ok(od) = std::env::var("OneDrive") {
        let p = PathBuf::from(od).join("Documents");
        if !doc_dirs.iter().any(|d| d == &p) {
            doc_dirs.push(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let p = home.join("OneDrive").join("Documents");
        if !doc_dirs.iter().any(|d| d == &p) {
            doc_dirs.push(p);
        }
    }
    for docs in doc_dirs {
        let si = docs.join("Sports Interactive");
        for folder in [
            "Football Manager 2026",
            "Football Manager 26",
            "Football Manager 2013",
            "Football Manager 2024",
        ] {
            let g = si.join(folder).join("graphics");
            if g.is_dir() && !roots.iter().any(|existing| existing == &g) {
                roots.push(g);
            }
        }
    }
    roots
}

/// Recursively scans Sports Interactive `config.xml` files under `roots` for person portraits
/// and club logos without external XML dependencies.
pub(super) fn scan_graphics_packs(roots: &[PathBuf]) -> GraphicsPackIndex {
    let mut index = GraphicsPackIndex {
        faces: HashMap::new(),
        logos: HashMap::new(),
        scanned_roots: roots.to_vec(),
    };
    let mut xml_files = Vec::new();
    for root in roots {
        collect_config_xmls(root, 0, &mut xml_files);
        if xml_files.len() >= MAX_CONFIG_FILES {
            break;
        }
    }
    for xml_path in xml_files {
        let Ok(meta) = fs::metadata(&xml_path) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > MAX_CONFIG_BYTES {
            continue;
        }
        let Ok(text) = fs::read_to_string(&xml_path) else {
            continue;
        };
        let Some(base_dir) = xml_path.parent() else {
            continue;
        };
        parse_config_xml_into(&text, base_dir, &mut index.faces, &mut index.logos);
    }
    index
}

fn collect_config_xmls(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_CONFIG_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_CONFIG_FILES {
            break;
        }
        let path = entry.path();
        if let Ok(ft) = entry.file_type() {
            if ft.is_file() {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("config.xml"))
                {
                    out.push(path);
                }
            } else if ft.is_dir() {
                collect_config_xmls(&path, depth + 1, out);
            }
        }
    }
}

/// Extracts `from="..."` and `to="..."` pairs from FM `config.xml` `<record>` entries.
/// Pre-indexes `base_dir` filenames once so 200k+ entry megapacks (e.g. DF11 18 MB `config.xml`)
/// resolve in-memory with zero per-line filesystem syscalls.
fn parse_config_xml_into(
    xml: &str,
    base_dir: &Path,
    faces: &mut HashMap<u32, PathBuf>,
    logos: &mut HashMap<u32, PathBuf>,
) {
    let mut dir_files: HashMap<String, PathBuf> = HashMap::new();
    if let Ok(entries) = fs::read_dir(base_dir) {
        for entry in entries.flatten() {
            if let Ok(ft) = entry.file_type()
                && ft.is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                dir_files.insert(name.to_ascii_lowercase(), entry.path());
            }
        }
    }

    for line in xml.lines() {
        if !line.contains("from=") || !line.contains("to=") {
            continue;
        }
        let Some(from_val) = extract_xml_attr(line, "from") else {
            continue;
        };
        let Some(to_val) = extract_xml_attr(line, "to") else {
            continue;
        };
        let to_lower = to_val.to_ascii_lowercase();
        if let Some((is_face, uid)) = classify_graphics_target(&to_lower) {
            let map = if is_face { &mut *faces } else { &mut *logos };
            if map.contains_key(&uid) {
                continue;
            }
            let resolved = if !from_val.contains('/') && !from_val.contains('\\') {
                let lower = from_val.to_ascii_lowercase();
                dir_files.get(&lower).cloned().or_else(|| {
                    IMAGE_EXTENSIONS
                        .iter()
                        .find_map(|ext| dir_files.get(&format!("{lower}.{ext}")).cloned())
                })
            } else {
                resolve_pack_image(base_dir, from_val)
            };
            if let Some(path) = resolved {
                map.insert(uid, path);
            }
        }
    }
}

fn extract_xml_attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    let val = rest[..end].trim();
    (!val.is_empty()).then_some(val)
}

/// Recognizes FM `config.xml` targets:
/// - `graphics/pictures/person/<uid>/portrait` (or `r-<uid>`)
/// - `graphics/pictures/club/<uid>/logo` or `.../icon`
fn classify_graphics_target(to_lower: &str) -> Option<(bool, u32)> {
    if let Some(pos) = to_lower.find("/person/") {
        let rest = &to_lower[pos + 8..];
        let seg = rest.split('/').next()?;
        let uid = parse_fm_uid_segment(seg)?;
        if rest.contains("portrait") || !rest.contains("icon") {
            return Some((true, uid));
        }
    }
    if let Some(pos) = to_lower.find("/club/") {
        let rest = &to_lower[pos + 6..];
        let seg = rest.split('/').next()?;
        let uid = parse_fm_uid_segment(seg)?;
        if rest.contains("logo") || rest.contains("icon") {
            return Some((false, uid));
        }
    }
    None
}

fn parse_fm_uid_segment(seg: &str) -> Option<u32> {
    let clean = seg.strip_prefix("r-").unwrap_or(seg);
    clean.parse::<u32>().ok().filter(|&id| id > 0)
}

fn resolve_pack_image(base_dir: &Path, from_rel: &str) -> Option<PathBuf> {
    // Reject path traversal (`..`) or rooted paths inside external `config.xml`.
    let rel = Path::new(from_rel);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return None;
    }
    let direct = base_dir.join(rel);
    if direct.is_file() {
        return Some(direct);
    }
    for ext in IMAGE_EXTENSIONS {
        let candidate = base_dir.join(format!("{from_rel}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn initials_for(name: &str) -> String {
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_uppercase());
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{a}{b}"),
        (Some(a), None) => a.to_string(),
        _ => "?".to_owned(),
    }
}

fn fallback_accent_hex(uid: u32) -> u32 {
    const PALETTE: [u32; 6] = [0x10b981, 0x38bdf8, 0x8b5cf6, 0xf59e0b, 0xec4899, 0x14b8a6];
    PALETTE[(uid as usize) % PALETTE.len()]
}

/// GPU-drawn circular KPI Ring (`0.0..=1.0` arc) rendered via `gpui::canvas` + `PathBuilder`.
pub(super) fn kpi_ring_canvas(
    fraction: f32,
    accent: Hsla,
    track: Hsla,
    size: f32,
) -> impl IntoElement {
    let frac = fraction.clamp(0.0, 1.0);
    canvas(
        move |_, _, _| {},
        move |bounds, (), window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let stroke = (size * 0.10).clamp(3.0, 5.5);
            let r = (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5
                - stroke * 0.7)
                .max(6.0);
            let steps = 40usize;

            // Full background ring track
            let mut bg_pb = PathBuilder::stroke(px(stroke));
            for i in 0..=steps {
                let a =
                    (i as f32 / steps as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                if i == 0 {
                    bg_pb.move_to(pt);
                } else {
                    bg_pb.line_to(pt);
                }
            }
            if let Ok(path) = bg_pb.build() {
                window.paint_path(path, track);
            }

            // Active progress arc starting from 12 o'clock clockwise
            if frac > 0.005 {
                let arc_steps = ((steps as f32 * frac).ceil() as usize).max(2);
                let mut fg_pb = PathBuilder::stroke(px(stroke));
                for i in 0..=arc_steps {
                    let t = (i as f32 / arc_steps as f32) * frac;
                    let a = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                    if i == 0 {
                        fg_pb.move_to(pt);
                    } else {
                        fg_pb.line_to(pt);
                    }
                }
                if let Ok(path) = fg_pb.build() {
                    window.paint_path(path, accent);
                }
            }
        },
    )
    .w(px(size))
    .h(px(size))
}

/// Compact circular KPI Ring badge with centered big value and crisp caption below.
pub(super) fn kpi_ring_badge(
    value_text: String,
    label: &'static str,
    fraction: f32,
    accent: Hsla,
    dark: bool,
    cx: &App,
) -> Div {
    let size = 56.0_f32;
    let track = cx.theme().border.opacity(if dark { 0.7 } else { 0.5 });
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(3.))
        .child(
            div()
                .relative()
                .w(px(size))
                .h(px(size))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(kpi_ring_canvas(fraction, accent, track, size)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent)
                        .child(value_text),
                ),
        )
        .child(
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .whitespace_nowrap()
                .child(label),
        )
}

impl AppView {
    /// Launches a non-blocking background scan of Sports Interactive Facepack / Logopack folders.
    pub(super) fn scan_graphics_packs_async(&mut self, cx: &mut Context<Self>) {
        if self.assets_pack.scanning {
            return;
        }
        let custom = self.studio_settings.custom_graphics_dir.clone();
        self.assets_pack.scanning = true;
        cx.spawn(async move |view, cx| {
            let indexed = cx
                .background_spawn(async move {
                    let roots = discover_graphics_roots(custom.as_deref());
                    Arc::new(scan_graphics_packs(&roots))
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.assets_pack.index = indexed;
                this.assets_pack.scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Circular Player / Staff portrait (`gpui::img` when found in local Facepack, crisp initials otherwise).
    pub(super) fn person_avatar(&self, uid: u32, name: &str, size: f32, cx: &App) -> Div {
        let base = div()
            .w(px(size))
            .h(px(size))
            .flex_none()
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border.opacity(0.75))
            .flex()
            .items_center()
            .justify_center();

        if let Some(path) = self.assets_pack.index.faces.get(&uid) {
            base.bg(cx.theme().muted).child(
                img(path.clone())
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            let accent: Hsla = rgb(fallback_accent_hex(uid)).into();
            let font_sz = (size * 0.38).clamp(9.0, 18.0);
            base.bg(accent.opacity(if self.dark { 0.22 } else { 0.14 }))
                .text_size(px(font_sz))
                .font_weight(FontWeight::BOLD)
                .text_color(accent)
                .child(initials_for(name))
        }
    }

    /// Club crest logo (`gpui::img` when found in local Logopack, crisp shield initials otherwise).
    pub(super) fn club_logo(&self, uid: u32, name: &str, size: f32, cx: &App) -> Div {
        let radius = (size * 0.22).clamp(4.0, 10.0);
        let base = div()
            .w(px(size))
            .h(px(size))
            .flex_none()
            .rounded(px(radius))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();

        if let Some(path) = self.assets_pack.index.logos.get(&uid) {
            base.border_1()
                .border_color(cx.theme().border.opacity(0.45))
                .child(
                    img(path.clone())
                        .size_full()
                        .rounded(px(radius))
                        .object_fit(ObjectFit::Contain),
                )
        } else {
            let accent: Hsla = rgb(fallback_accent_hex(uid)).into();
            let font_sz = (size * 0.36).clamp(9.0, 16.0);
            base.bg(accent.opacity(if self.dark { 0.20 } else { 0.14 }))
                .border_1()
                .border_color(accent.opacity(0.45))
                .text_size(px(font_sz))
                .font_weight(FontWeight::BOLD)
                .text_color(accent)
                .child(initials_for(name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{classify_graphics_target, parse_config_xml_into, scan_graphics_packs};
    use std::{collections::HashMap, fs};

    #[test]
    fn parses_fm_config_xml_for_faces_logos_and_rejects_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("43124203.png"), b"png").unwrap();
        fs::write(tmp.path().join("680.png"), b"png").unwrap();
        let xml = r#"
<record>
  <list id="maps">
    <record from="43124203" to="graphics/pictures/person/43124203/portrait"/>
    <record from="680" to="graphics/pictures/club/680/logo"/>
    <record from="../secret" to="graphics/pictures/person/999/portrait"/>
  </list>
</record>
"#;
        let mut faces = HashMap::new();
        let mut logos = HashMap::new();
        parse_config_xml_into(xml, tmp.path(), &mut faces, &mut logos);
        assert_eq!(
            faces.get(&43_124_203),
            Some(&tmp.path().join("43124203.png"))
        );
        assert_eq!(logos.get(&680), Some(&tmp.path().join("680.png")));
        assert!(!faces.contains_key(&999));

        fs::write(tmp.path().join("config.xml"), xml).unwrap();
        let idx = scan_graphics_packs(&[tmp.path().to_path_buf()]);
        assert_eq!(idx.faces.len(), 1);
        assert_eq!(idx.logos.len(), 1);
    }

    #[test]
    fn classifies_regen_prefix_and_club_icon_targets() {
        assert_eq!(
            classify_graphics_target("graphics/pictures/person/r-2002087800/portrait"),
            Some((true, 2_002_087_800))
        );
        assert_eq!(
            classify_graphics_target("graphics/pictures/club/679/icon"),
            Some((false, 679))
        );
    }
}
