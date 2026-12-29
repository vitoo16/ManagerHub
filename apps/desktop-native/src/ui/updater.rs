//! Opt-In In-App Release Update Checker.
//!
//! - ZERO automatic background network traffic on startup (strictly user-triggered).
//! - Uses Windows system `curl.exe` over TLS 1.2+ (`--proto =https --tlsv1.2`) on a background
//!   thread so zero HTTP/async-runtime crates bloat the native binary or idle RAM.
//! - Strictly validates `https://` release URLs before opening the user's default browser.

use super::*;
use serde::Deserialize;

pub(crate) const RELEASES_API_URL: &str =
    "https://api.github.com/repos/vitoo16/ManagerHub/releases/latest";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SemVer {
    pub(crate) major: u32,
    pub(crate) minor: u32,
    pub(crate) patch: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseInfo {
    pub(crate) version: String,
    pub(crate) published_at: String,
    pub(crate) download_url: String,
    pub(crate) installer_sha256: Option<String>,
    pub(crate) notes_en: String,
    pub(crate) notes_vi: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UpdateCheckOutcome {
    UpToDate {
        current: String,
        latest: String,
    },
    UpdateAvailable {
        current: String,
        release: ReleaseInfo,
    },
    Failed(String),
}

#[derive(Default)]
pub(super) struct UpdaterState {
    pub(super) checking: bool,
    pub(super) outcome: Option<UpdateCheckOutcome>,
}

pub(crate) fn parse_semver(raw: &str) -> Option<SemVer> {
    let clean = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
    })
}

pub(crate) fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub(crate) fn validate_https_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") || trimmed.len() > 512 {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '|'))
    {
        return None;
    }
    Some(trimmed.to_owned())
}

#[derive(Deserialize)]
struct CustomManifest {
    version: String,
    #[serde(default)]
    published_at: String,
    download_url: String,
    #[serde(default)]
    installer_sha256: Option<String>,
    #[serde(default)]
    notes_en: String,
    #[serde(default)]
    notes_vi: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

fn extract_sha256_from_notes(body: &str) -> Option<String> {
    for token in body.split(|c: char| !c.is_ascii_hexdigit()) {
        if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(token.to_ascii_lowercase());
        }
    }
    None
}

/// Parses either a ManagerHub `ReleaseManifest` JSON or a GitHub `/releases/latest` payload.
pub(crate) fn parse_release_json(raw: &str) -> Result<ReleaseInfo, String> {
    if let Ok(m) = serde_json::from_str::<CustomManifest>(raw) {
        let download_url = validate_https_url(&m.download_url)
            .ok_or_else(|| "Invalid HTTPS release URL".to_owned())?;
        let _ = parse_semver(&m.version).ok_or_else(|| "Invalid semantic version".to_owned())?;
        return Ok(ReleaseInfo {
            version: m.version.trim_start_matches(['v', 'V']).to_owned(),
            published_at: m.published_at,
            download_url,
            installer_sha256: m.installer_sha256,
            notes_en: m.notes_en,
            notes_vi: m.notes_vi,
        });
    }
    let gh = serde_json::from_str::<GitHubRelease>(raw)
        .map_err(|_| "Release manifest could not be parsed.".to_owned())?;
    let download_url =
        validate_https_url(&gh.html_url).ok_or_else(|| "Invalid HTTPS release URL".to_owned())?;
    let version = gh.tag_name.trim_start_matches(['v', 'V']).to_owned();
    let _ = parse_semver(&version)
        .ok_or_else(|| "Invalid semantic version in release tag".to_owned())?;
    let body = gh.body.unwrap_or_default();
    let installer_sha256 = extract_sha256_from_notes(&body);
    let summary: String = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(5)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(ReleaseInfo {
        version,
        published_at: gh.published_at.unwrap_or_default(),
        download_url,
        installer_sha256,
        notes_en: summary,
        notes_vi: None,
    })
}

fn fetch_latest_release_blocking(current_version: &str) -> UpdateCheckOutcome {
    let curl = if cfg!(windows) {
        r"C:\Windows\System32\curl.exe"
    } else {
        "curl"
    };
    let ua = format!("ManagerHub-Desktop/{current_version}");
    let mut cmd = std::process::Command::new(curl);
    cmd.args([
        "--fail",
        "--silent",
        "--show-error",
        "--max-time",
        "10",
        "--proto",
        "=https",
        "--tlsv1.2",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &format!("User-Agent: {ua}"),
        RELEASES_API_URL,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = match cmd.output() {
        Ok(out) => out,
        Err(err) => {
            return UpdateCheckOutcome::Failed(format!("Update check unavailable: {err}"));
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = if stderr.contains("404") {
            "No published GitHub release found yet (running latest build).".to_owned()
        } else {
            format!(
                "Network check could not reach release server ({}).",
                stderr.trim()
            )
        };
        return UpdateCheckOutcome::Failed(msg);
    }
    let body = String::from_utf8_lossy(&output.stdout);
    match parse_release_json(&body) {
        Ok(release) => {
            if is_newer_version(current_version, &release.version) {
                UpdateCheckOutcome::UpdateAvailable {
                    current: current_version.to_owned(),
                    release,
                }
            } else {
                UpdateCheckOutcome::UpToDate {
                    current: current_version.to_owned(),
                    latest: release.version,
                }
            }
        }
        Err(err) => UpdateCheckOutcome::Failed(err),
    }
}

fn open_verified_https_url(url: &str) {
    let Some(clean) = validate_https_url(url) else {
        return;
    };
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &clean])
            .spawn();
    }
}

impl AppView {
    pub(super) fn check_for_updates_opt_in(&mut self, cx: &mut Context<Self>) {
        if self.studio.updater.checking {
            return;
        }
        let current = env!("CARGO_PKG_VERSION").to_owned();
        self.studio.updater.checking = true;
        self.studio.updater.outcome = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let outcome = cx
                .background_spawn(async move { fetch_latest_release_blocking(&current) })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.studio.updater.checking = false;
                this.studio.updater.outcome = Some(outcome);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn studio_updates_tab(&self, cx: &mut Context<Self>) -> Div {
        let version = env!("CARGO_PKG_VERSION");
        let git_sha = option_env!("MANAGERHUB_GIT_SHA").unwrap_or("dev");
        let state = &self.studio.updater;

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
                                        "OPT-IN RELEASE UPDATE CHECKER",
                                        "KIỂM TRA CẬP NHẬT CHỦ ĐỘNG (KHÔNG CHẠY NGẦM)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{}: v{version} · {git_sha}",
                                        self.t("Installed build", "Bản đang cài")
                                    )),
                            ),
                    )
                    .child(
                        Button::new("updater-check-now-btn")
                            .xsmall()
                            .primary()
                            .icon(IconName::RefreshCw)
                            .label(if state.checking {
                                self.t("Checking…", "Đang kiểm tra…")
                            } else {
                                self.t("Check for Updates", "Kiểm tra bản mới")
                            })
                            .disabled(state.checking)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.check_for_updates_opt_in(cx);
                            })),
                    ),
            )
            .child(match &state.outcome {
                None if state.checking => div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.45))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Contacting GitHub Releases over HTTPS (TLS 1.2+)…",
                        "Đang kết nối GitHub Releases qua HTTPS (TLS 1.2+)…",
                    )),
                None => div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.45))
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.7))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(self.t(
                                "Zero Background Network Traffic",
                                "Tuyệt đối không kết nối mạng khi khởi động",
                            )),
                    )
                    .child(self.t(
                        "ManagerHub only checks GitHub Releases when you press Check for Updates. Official installers include SHA-256 checksums for verification.",
                        "ManagerHub chỉ kiểm tra GitHub Releases khi bạn chủ động bấm Kiểm tra bản mới. Mọi bộ cài chính thức đều kèm mã kiểm tra SHA-256.",
                    )),
                Some(UpdateCheckOutcome::UpToDate { current, latest }) => div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().primary.opacity(0.14))
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.45))
                    .text_xs()
                    .child(format!(
                        "{} (v{current} / latest v{latest}).",
                        self.t(
                            "You are running the latest version of ManagerHub",
                            "Bạn đang sử dụng phiên bản ManagerHub mới nhất"
                        )
                    )),
                Some(UpdateCheckOutcome::UpdateAvailable { current, release }) => {
                    let url = release.download_url.clone();
                    let notes = if self.vi() {
                        release
                            .notes_vi
                            .as_deref()
                            .unwrap_or(release.notes_en.as_str())
                    } else {
                        release.notes_en.as_str()
                    };
                    div()
                        .p_3()
                        .rounded(px(8.))
                        .bg(Hsla::from(rgb(0xeab308)).opacity(0.14))
                        .border_1()
                        .border_color(Hsla::from(rgb(0xeab308)).opacity(0.5))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(format!(
                                            "v{current} → v{} {}",
                                            release.version,
                                            self.t("available", "đã có sẵn")
                                        )),
                                )
                                .child(
                                    Button::new("updater-open-download-btn")
                                        .xsmall()
                                        .primary()
                                        .label(self.t("Open Release Page ↗", "Mở trang tải ↗"))
                                        .on_click(cx.listener(move |_, _, _, _| {
                                            open_verified_https_url(&url);
                                        })),
                                ),
                        )
                        .when(!notes.is_empty(), |box_div| {
                            box_div.child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(notes.to_owned()),
                            )
                        })
                        .when_some(release.installer_sha256.as_ref(), |box_div, sha| {
                            box_div.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("SHA-256: {sha}")),
                            )
                        })
                }
                Some(UpdateCheckOutcome::Failed(err)) => div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.5))
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(err.clone()),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{SemVer, is_newer_version, parse_release_json, parse_semver, validate_https_url};

    #[test]
    fn semver_parsing_and_comparison_work() {
        assert_eq!(
            parse_semver("v1.2.3"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "1.0.0-rc.1"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert_eq!(parse_semver("not-a-version"), None);
    }

    #[test]
    fn parse_release_json_handles_github_and_custom_manifests() {
        let gh = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/vitoo16/ManagerHub/releases/tag/v0.2.0",
            "published_at": "2026-12-30T10:00:00Z",
            "body": "Radar Crest release.\nSHA-256: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        }"#;
        let parsed = parse_release_json(gh).unwrap();
        assert_eq!(parsed.version, "0.2.0");
        assert_eq!(
            parsed.installer_sha256.as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );

        let custom = r#"{
            "version": "0.3.0",
            "published_at": "2027-01-01",
            "download_url": "https://github.com/vitoo16/ManagerHub/releases/latest",
            "notes_en": "New studio features",
            "notes_vi": "Tính năng studio mới"
        }"#;
        let parsed_custom = parse_release_json(custom).unwrap();
        assert_eq!(parsed_custom.version, "0.3.0");
        assert_eq!(
            parsed_custom.notes_vi.as_deref(),
            Some("Tính năng studio mới")
        );
    }

    #[test]
    fn validate_https_url_rejects_unsafe_schemes_and_injection() {
        assert!(validate_https_url("https://github.com/vitoo16/ManagerHub/releases").is_some());
        assert!(validate_https_url("http://example.com/a").is_none());
        assert!(validate_https_url("file:///C:/Windows/calc.exe").is_none());
        assert!(validate_https_url("https://github.com/a\" & calc").is_none());
    }
}
