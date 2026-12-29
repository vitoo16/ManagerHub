//! 1-Click Privacy-Safe Support Diagnostic Bundle Export.
//!
//! Writes a strictly redacted JSON diagnostic report to
//! `%LOCALAPPDATA%\ManagerHub\diagnostics\managerhub-diagnostic-<timestamp>.json`.
//! Contains ZERO save bytes, ZERO career/player/club names, ZERO license keys, and
//! redacts OS usernames and home directory paths.

use super::*;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(crate) const DIAGNOSTIC_SCHEMA_V1: &str = "managerhub.diagnostic.v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DiagnosticCounts {
    pub(crate) players: usize,
    pub(crate) staff: usize,
    pub(crate) clubs: usize,
    pub(crate) stadiums: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DiagnosticReport {
    pub(crate) schema: String,
    pub(crate) exported_at_utc: String,
    pub(crate) app_version: String,
    pub(crate) git_sha: String,
    pub(crate) os: String,
    pub(crate) arch: String,
    pub(crate) theme_preset: String,
    pub(crate) language: String,
    pub(crate) commercial_licensing_enabled: bool,
    pub(crate) license_tier: String,
    pub(crate) fm_connected: bool,
    pub(crate) fm_game_date: Option<String>,
    pub(crate) entity_counts: Option<DiagnosticCounts>,
    pub(crate) audit_entries_in_session: usize,
    pub(crate) active_freezes: usize,
    pub(crate) last_error_redacted: Option<String>,
}

#[derive(Default)]
pub(super) struct DiagnosticsExportState {
    pub(super) last_exported_path: Option<PathBuf>,
    pub(super) feedback: Option<(bool, String)>,
}

pub(crate) fn default_diagnostics_root() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("ManagerHub").join("diagnostics"))
}

/// Redacts local OS user-profile path segments (`C:\Users\<name>`, `/Users/<name>`, `/home/<name>`)
/// so diagnostic logs never expose usernames or private folder hierarchies.
pub(crate) fn redact_private_paths(input: &str) -> String {
    let mut result = input.to_owned();
    for marker in ["\\Users\\", "/Users/", "/home/"] {
        let mut search_from = 0usize;
        while let Some(rel_idx) = result[search_from..]
            .to_ascii_lowercase()
            .find(&marker.to_ascii_lowercase())
        {
            let abs_idx = search_from + rel_idx;
            let start = if marker == "\\Users\\"
                && abs_idx >= 2
                && result.as_bytes()[abs_idx - 1] == b':'
                && result.as_bytes()[abs_idx - 2].is_ascii_alphabetic()
            {
                abs_idx - 2
            } else {
                abs_idx
            };
            let after_marker = abs_idx + marker.len();
            let user_len = result[after_marker..]
                .find(['\\', '/', ' ', '"', '\'', '\n', '\r', ';', ')'])
                .unwrap_or(result.len() - after_marker);
            let end = after_marker + user_len;
            result.replace_range(start..end, "<USER_HOME>");
            search_from = start + "<USER_HOME>".len();
        }
    }
    result
}

pub(crate) fn export_diagnostic_bundle(
    report: &DiagnosticReport,
    dir: &Path,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create diagnostics folder: {e}"))?;
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("managerhub-diagnostic-{stamp}.json"));
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(report).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| format!("Cannot write diagnostic file: {e}"))?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&tmp, &path).map_err(|e| format!("Cannot finalize diagnostic file: {e}"))?;
    Ok(path)
}

impl AppView {
    pub(super) fn build_diagnostic_report(&self) -> DiagnosticReport {
        let now_unix = Utc::now().timestamp().max(0) as u64;
        let lic = managerhub_domain::licensing::verify_saved_license(
            self.studio_settings.license_key.as_deref(),
            now_unix,
        );
        let (fm_connected, fm_game_date, entity_counts, audit_entries) =
            match self.live_admission.as_ref() {
                Some(managerhub_fm_live::Admission::Observed(obs)) if !obs.ticket().expired() => {
                    let diag = obs.roster().diagnostics();
                    let counts = DiagnosticCounts {
                        players: diag.player.accepted + diag.player_staff.accepted,
                        staff: diag.standalone_staff.accepted + diag.player_staff.accepted,
                        clubs: obs.roster().clubs().rows().len(),
                        stadiums: obs.roster().stadiums().len(),
                    };
                    let audits = self
                        .live
                        .audit_log
                        .active_count_for_generation(obs.ticket().generation());
                    (
                        true,
                        Some(obs.candidate_game_date().to_string()),
                        Some(counts),
                        audits,
                    )
                }
                _ => (false, None, None, 0),
            };
        let combined_error = self
            .error
            .as_deref()
            .or(self.live.apply_notice())
            .map(redact_private_paths);

        DiagnosticReport {
            schema: DIAGNOSTIC_SCHEMA_V1.to_owned(),
            exported_at_utc: Utc::now().to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            git_sha: option_env!("MANAGERHUB_GIT_SHA")
                .unwrap_or("dev")
                .to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            theme_preset: format!("{:?}", self.studio_settings.theme_preset),
            language: if self.vi() { "vi" } else { "en" }.to_owned(),
            commercial_licensing_enabled: managerhub_domain::licensing::COMMERCIAL_ENFORCEMENT,
            license_tier: lic.tier().label(false).to_owned(),
            fm_connected,
            fm_game_date,
            entity_counts,
            audit_entries_in_session: audit_entries,
            active_freezes: self.live.active_freeze_count(),
            last_error_redacted: combined_error,
        }
    }

    pub(super) fn trigger_diagnostic_export(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = default_diagnostics_root() else {
            self.studio.diagnostics.feedback = Some((
                false,
                self.t(
                    "Local diagnostics folder is unavailable.",
                    "Không tìm thấy thư mục chẩn đoán cục bộ.",
                )
                .into(),
            ));
            cx.notify();
            return;
        };
        let report = self.build_diagnostic_report();
        match export_diagnostic_bundle(&report, &dir) {
            Ok(path) => {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("diagnostic.json")
                    .to_owned();
                cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
                self.studio.diagnostics.last_exported_path = Some(path);
                let msg = if self.vi() {
                    format!(
                        "Đã xuất {file_name} (đã ẩn đường dẫn riêng tư & sao chép đường dẫn vào clipboard)."
                    )
                } else {
                    format!(
                        "Exported {file_name} (private paths redacted & path copied to clipboard)."
                    )
                };
                self.studio.diagnostics.feedback = Some((true, msg));
            }
            Err(err) => {
                self.studio.diagnostics.feedback = Some((false, err));
            }
        }
        cx.notify();
    }

    pub(super) fn studio_diagnostics_tab(&self, cx: &mut Context<Self>) -> Div {
        let preview = self.build_diagnostic_report();
        let state = &self.studio.diagnostics;
        let row = |k: &'static str, v: String, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(3.))
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.4))
                .text_xs()
                .child(div().text_color(cx.theme().muted_foreground).child(k))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(v),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "PRIVACY-SAFE SUPPORT DIAGNOSTIC BUNDLE",
                                        "GÓI CHẨN ĐOÁN HỖ TRỢ KỸ THUẬT (BẢO VỆ RIÊNG TƯ)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(
                                        "Zero save bytes, zero player/club names, zero license keys, OS paths redacted.",
                                        "Không chứa dữ liệu save, không tên cầu thủ/CLB, không mã bản quyền, tự ẩn đường dẫn cá nhân.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("diag-export-btn")
                                    .xsmall()
                                    .primary()
                                    .icon(IconName::File)
                                    .label(self.t("Export JSON", "Xuất JSON"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_diagnostic_export(cx);
                                    })),
                            )
                            .child(
                                Button::new("diag-open-folder-btn")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::FolderOpen)
                                    .label(self.t("Open Folder", "Mở thư mục"))
                                    .on_click(cx.listener(|_, _, _, _| {
                                        if let Some(root) = default_diagnostics_root() {
                                            crate::ui::save_backup::open_folder_in_explorer(&root);
                                        }
                                    })),
                            ),
                    ),
            )
            .when_some(state.feedback.as_ref(), |col, (ok, msg)| {
                col.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(6.))
                        .bg(if *ok {
                            cx.theme().primary.opacity(0.14)
                        } else {
                            cx.theme().danger.opacity(0.14)
                        })
                        .border_1()
                        .border_color(if *ok {
                            cx.theme().primary.opacity(0.45)
                        } else {
                            cx.theme().danger.opacity(0.45)
                        })
                        .text_xs()
                        .child(msg.clone()),
                )
            })
            .child(
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.45))
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.7))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(row(
                        self.t("Build & SHA", "Phiên bản & SHA"),
                        format!("v{} · {}", preview.app_version, preview.git_sha),
                        cx,
                    ))
                    .child(row(
                        self.t("Platform", "Nền tảng"),
                        format!("{} ({})", preview.os, preview.arch),
                        cx,
                    ))
                    .child(row(
                        self.t("Theme & Locale", "Giao diện & Ngôn ngữ"),
                        format!("{} · {}", preview.theme_preset, preview.language.to_uppercase()),
                        cx,
                    ))
                    .child(row(
                        self.t("FM2013 Session", "Phiên FM2013"),
                        if preview.fm_connected {
                            format!(
                                "Connected · {}",
                                preview.fm_game_date.as_deref().unwrap_or("—")
                            )
                        } else {
                            self.t("Disconnected", "Chưa kết nối").into()
                        },
                        cx,
                    ))
                    .child(row(
                        self.t("Session Telemetry", "Thống kê phiên"),
                        format!(
                            "{} edits · {} freezes",
                            preview.audit_entries_in_session, preview.active_freezes
                        ),
                        cx,
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DIAGNOSTIC_SCHEMA_V1, DiagnosticCounts, DiagnosticReport, export_diagnostic_bundle,
        redact_private_paths,
    };

    #[test]
    fn redact_private_paths_strips_windows_and_unix_usernames() {
        assert_eq!(
            redact_private_paths(r"Failed opening C:\Users\viett\Documents\save.fm"),
            "Failed opening <USER_HOME>\\Documents\\save.fm"
        );
        assert_eq!(
            redact_private_paths("Path /Users/alice/Games/test.fm failed"),
            "Path <USER_HOME>/Games/test.fm failed"
        );
        assert_eq!(
            redact_private_paths("Error at /home/bob/fm2013/a.fm"),
            "Error at <USER_HOME>/fm2013/a.fm"
        );
    }

    #[test]
    fn export_diagnostic_bundle_writes_valid_redacted_json() {
        let dir = tempfile::tempdir().unwrap();
        let report = DiagnosticReport {
            schema: DIAGNOSTIC_SCHEMA_V1.into(),
            exported_at_utc: "2026-12-29T00:00:00Z".into(),
            app_version: "0.1.0".into(),
            git_sha: "abc1234".into(),
            os: "windows".into(),
            arch: "x86_64".into(),
            theme_preset: "ObsidianPitch".into(),
            language: "en".into(),
            commercial_licensing_enabled: false,
            license_tier: "Community (Read-Only)".into(),
            fm_connected: true,
            fm_game_date: Some("2012-07-09".into()),
            entity_counts: Some(DiagnosticCounts {
                players: 17912,
                staff: 2484,
                clubs: 481,
                stadiums: 25523,
            }),
            audit_entries_in_session: 2,
            active_freezes: 1,
            last_error_redacted: Some(redact_private_paths(r"C:\Users\secret\a.fm")),
        };
        let path = export_diagnostic_bundle(&report, dir.path()).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("secret"));
        let parsed: DiagnosticReport = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed, report);
    }
}
