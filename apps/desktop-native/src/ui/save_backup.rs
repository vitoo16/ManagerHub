//! 1-Click Local FM2013 Save Backup Manager.
//!
//! - Discovers `.fm` files in the user's standard Football Manager 2013 saves folder (read-only).
//! - Streams a verified copy into `%LOCALAPPDATA%\ManagerHub\backups\<stem>_<YYYYMMDD-HHMMSS>.fm`
//!   alongside a `.sha256` receipt while keeping original `.fm` files 100% untouched.

use super::*;
use chrono::{DateTime, Local};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscoveredSave {
    pub(crate) file_name: String,
    pub(crate) path: PathBuf,
    pub(crate) size_bytes: u64,
    pub(crate) modified_label: String,
    modified_epoch: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BackupEntry {
    pub(crate) file_name: String,
    pub(crate) path: PathBuf,
    pub(crate) size_bytes: u64,
    pub(crate) sha256_short: Option<String>,
    pub(crate) modified_label: String,
    modified_epoch: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BackupReceipt {
    pub(crate) backup_path: PathBuf,
    pub(crate) sha256_hex: String,
    pub(crate) size_bytes: u64,
}

#[derive(Default)]
pub(super) struct SaveBackupState {
    pub(super) saves_dir: Option<PathBuf>,
    pub(super) saves: Vec<DiscoveredSave>,
    pub(super) backups: Vec<BackupEntry>,
    pub(super) busy: bool,
    pub(super) feedback: Option<(bool, String)>,
}

impl SaveBackupState {
    pub(super) fn refresh(&mut self, custom_folder: Option<&str>) {
        let dir = custom_folder
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                default_fm26_saves_dir()
                    .filter(|d| d.exists())
                    .or_else(default_fm2013_saves_dir)
            });
        let mut saves = dir.as_deref().map(discover_fm_saves).unwrap_or_default();
        if custom_folder.is_none_or(|s| s.trim().is_empty()) {
            // Merge both FM26 and FM2013 save directories so multi-edition users see all careers!
            for extra in [default_fm26_saves_dir(), default_fm2013_saves_dir()]
                .into_iter()
                .flatten()
            {
                if dir.as_ref() != Some(&extra) {
                    saves.extend(discover_fm_saves(&extra));
                }
            }
            saves.sort_by(|a, b| {
                b.modified_epoch
                    .cmp(&a.modified_epoch)
                    .then_with(|| a.file_name.cmp(&b.file_name))
            });
            saves.truncate(30);
        }
        self.saves = saves;
        self.saves_dir = dir;
        self.backups = default_backup_root()
            .as_deref()
            .map(list_existing_backups)
            .unwrap_or_default();
    }
}

pub(crate) fn default_fm26_saves_dir() -> Option<PathBuf> {
    dirs::document_dir().map(|d| {
        d.join("Sports Interactive")
            .join("Football Manager 26")
            .join("games")
    })
}

pub(crate) fn default_fm2013_saves_dir() -> Option<PathBuf> {
    dirs::document_dir().map(|d| {
        d.join("Sports Interactive")
            .join("Football Manager 2013")
            .join("games")
    })
}

pub(crate) fn default_backup_root() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("ManagerHub").join("backups"))
}

fn format_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn format_size_mib(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn modified_info(meta: &std::fs::Metadata) -> (i64, String) {
    let Ok(time) = meta.modified() else {
        return (0, "—".into());
    };
    let dt: DateTime<Local> = time.into();
    (dt.timestamp(), dt.format("%Y-%m-%d %H:%M").to_string())
}

pub(crate) fn discover_fm_saves(dir: &Path) -> Vec<DiscoveredSave> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_fm = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fm"));
        if !is_fm {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let (modified_epoch, modified_label) = modified_info(&meta);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("save.fm")
            .to_owned();
        list.push(DiscoveredSave {
            file_name,
            path,
            size_bytes: meta.len(),
            modified_label,
            modified_epoch,
        });
    }
    list.sort_by(|a, b| {
        b.modified_epoch
            .cmp(&a.modified_epoch)
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
    list.truncate(25);
    list
}

pub(crate) fn list_existing_backups(backup_root: &Path) -> Vec<BackupEntry> {
    let Ok(entries) = std::fs::read_dir(backup_root) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_fm = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fm"));
        if !is_fm {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let (modified_epoch, modified_label) = modified_info(&meta);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("backup.fm")
            .to_owned();
        let sha_path = PathBuf::from(format!("{}.sha256", path.display()));
        let sha256_short = std::fs::read_to_string(sha_path)
            .ok()
            .and_then(|raw| raw.split_whitespace().next().map(str::to_owned))
            .map(|hex| hex.chars().take(12).collect());
        list.push(BackupEntry {
            file_name,
            path,
            size_bytes: meta.len(),
            sha256_short,
            modified_label,
            modified_epoch,
        });
    }
    list.sort_by(|a, b| {
        b.modified_epoch
            .cmp(&a.modified_epoch)
            .then_with(|| a.file_name.cmp(&b.file_name))
    });
    list.truncate(20);
    list
}

/// Streams a read-only copy of `source` into `backup_root` with a verified `.sha256` receipt.
/// Never opens or modifies `source` for writing.
pub(crate) fn backup_save_file(source: &Path, backup_root: &Path) -> Result<BackupReceipt, String> {
    let meta =
        std::fs::symlink_metadata(source).map_err(|e| format!("Cannot inspect save file: {e}"))?;
    if !meta.file_type().is_file() {
        return Err("Only regular local .fm save files can be backed up.".into());
    }
    let is_fm = source
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fm"));
    if !is_fm {
        return Err("Selected file does not have a .fm extension.".into());
    }
    std::fs::create_dir_all(backup_root)
        .map_err(|e| format!("Cannot create backup folder: {e}"))?;

    let raw_stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fm2013_save");
    let clean_stem: String = raw_stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let mut candidate_name = format!("{}_{stamp}.fm", clean_stem.trim());
    let mut dest = backup_root.join(&candidate_name);
    let mut suffix = 1u32;
    while dest.exists() {
        candidate_name = format!("{}_{stamp}-{suffix}.fm", clean_stem.trim());
        dest = backup_root.join(&candidate_name);
        suffix = suffix.saturating_add(1);
    }

    let tmp_path = backup_root.join(format!("{candidate_name}.tmp"));
    let mut src_file = File::open(source).map_err(|e| format!("Cannot open save file: {e}"))?;
    let mut dst_file =
        File::create(&tmp_path).map_err(|e| format!("Cannot create backup file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total_bytes = 0u64;
    loop {
        let read = src_file
            .read(&mut buf)
            .map_err(|e| format!("Error reading save file: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        dst_file
            .write_all(&buf[..read])
            .map_err(|e| format!("Error writing backup file: {e}"))?;
        total_bytes = total_bytes.saturating_add(read as u64);
    }
    dst_file
        .sync_all()
        .map_err(|e| format!("Error flushing backup file: {e}"))?;
    drop(dst_file);

    std::fs::rename(&tmp_path, &dest).map_err(|e| format!("Cannot finalize backup file: {e}"))?;

    let sha256_hex = format_hex_lower(&hasher.finalize());
    let receipt_path = PathBuf::from(format!("{}.sha256", dest.display()));
    let _ = std::fs::write(&receipt_path, format!("{sha256_hex}  {candidate_name}\n"));

    Ok(BackupReceipt {
        backup_path: dest,
        sha256_hex,
        size_bytes: total_bytes,
    })
}

pub(crate) fn open_folder_in_explorer(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
}

impl AppView {
    pub(super) fn trigger_save_backup(&mut self, source: PathBuf, cx: &mut Context<Self>) {
        if self.studio.backup.busy {
            return;
        }
        let Some(root) = default_backup_root() else {
            self.studio.backup.feedback = Some((
                false,
                self.t(
                    "Local backup folder is unavailable.",
                    "Không tìm thấy thư mục sao lưu cục bộ.",
                )
                .into(),
            ));
            cx.notify();
            return;
        };
        let file_label = source
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("save.fm")
            .to_owned();
        self.studio.backup.busy = true;
        self.studio.backup.feedback = Some((
            true,
            format!("{} {file_label}…", self.t("Backing up", "Đang sao lưu")),
        ));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move { backup_save_file(&source, &root) })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.studio.backup.busy = false;
                match result {
                    Ok(receipt) => {
                        let short: String = receipt.sha256_hex.chars().take(12).collect();
                        let size = format_size_mib(receipt.size_bytes);
                        let msg = if this.vi() {
                            format!("Đã sao lưu an toàn {file_label} ({size} · SHA-256 {short}…). Tệp gốc giữ nguyên.")
                        } else {
                            format!("Backed up {file_label} ({size} · SHA-256 {short}…). Original file untouched.")
                        };
                        this.studio.backup.feedback = Some((true, msg));
                        this.studio
                            .backup
                            .refresh(this.studio_settings.last_backup_folder.as_deref());
                    }
                    Err(err) => {
                        this.studio.backup.feedback = Some((false, err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn studio_backup_tab(&self, cx: &mut Context<Self>) -> Div {
        let state = &self.studio.backup;
        let saves_dir_label = state
            .saves_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| {
                "Documents\\Sports Interactive\\Football Manager 2013\\games".into()
            });

        div()
            .flex()
            .flex_col()
            .gap_3()
            // Top bar
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "1-CLICK FM2013 SAVE BACKUP (SHA-256 VERIFIED)",
                                        "SAO LƯU SAVE FM2013 1 CHẠM (XÁC THỰC SHA-256)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(saves_dir_label),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("backup-refresh-btn")
                                    .xsmall()
                                    .outline()
                                    .icon(IconName::RefreshCw)
                                    .label(self.t("Scan", "Quét lại"))
                                    .disabled(state.busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.studio.backup.refresh(
                                            this.studio_settings.last_backup_folder.as_deref(),
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("backup-open-folder-btn")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::FolderOpen)
                                    .label(self.t("Open Backups", "Mở thư mục"))
                                    .on_click(cx.listener(|_, _, _, _| {
                                        if let Some(root) = default_backup_root() {
                                            open_folder_in_explorer(&root);
                                        }
                                    })),
                            ),
                    ),
            )
            // Feedback banner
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
                        .text_color(cx.theme().foreground)
                        .child(msg.clone()),
                )
            })
            // Discovered FM2013 saves list
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(format!(
                                "{} ({})",
                                self.t("FM2013 Career Saves", "Tệp Save FM2013 tìm thấy"),
                                state.saves.len()
                            )),
                    )
                    .child(if state.saves.is_empty() {
                        div()
                            .p_3()
                            .rounded(px(6.))
                            .bg(cx.theme().muted.opacity(0.5))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "No .fm files found in the default FM2013 games folder. Click Scan after saving a career.",
                                "Không tìm thấy tệp .fm trong thư mục games mặc định của FM2013. Hãy bấm Quét lại sau khi lưu game.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .id("backup-saves-scroll")
                            .max_h(px(165.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(state.saves.iter().enumerate().map(|(i, item)| {
                                let path = item.path.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(cx.theme().muted.opacity(0.45))
                                    .border_1()
                                    .border_color(cx.theme().border.opacity(0.6))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .truncate()
                                                    .child(item.file_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!(
                                                        "{} · {}",
                                                        format_size_mib(item.size_bytes),
                                                        item.modified_label
                                                    )),
                                            ),
                                    )
                                    .child(
                                        Button::new(("backup-save-item", i))
                                            .xsmall()
                                            .primary()
                                            .label(self.t("Backup Now", "Sao lưu ngay"))
                                            .disabled(state.busy)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_save_backup(path.clone(), cx);
                                            })),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
            // Recent verified backups
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(format!(
                                "{} ({})",
                                self.t("Verified Local Backups", "Bản sao lưu đã xác thực"),
                                state.backups.len()
                            )),
                    )
                    .child(if state.backups.is_empty() {
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "No backups created yet. Backups are stored locally with SHA-256 receipts.",
                                "Chưa có bản sao lưu nào. Các bản sao lưu được giữ cục bộ kèm mã SHA-256.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .id("backup-history-scroll")
                            .max_h(px(115.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .children(state.backups.iter().map(|entry| {
                                let sha_label = entry
                                    .sha256_short
                                    .as_deref()
                                    .map(|h| format!("SHA {h}…"))
                                    .unwrap_or_else(|| "SHA —".into());
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py(px(3.))
                                    .rounded(px(4.))
                                    .bg(cx.theme().muted.opacity(0.35))
                                    .text_xs()
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .text_color(cx.theme().foreground)
                                            .child(entry.file_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!(
                                                "{} · {sha_label}",
                                                format_size_mib(entry.size_bytes)
                                            )),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{backup_save_file, discover_fm_saves, list_existing_backups};
    use std::path::PathBuf;

    #[test]
    fn backup_save_file_copies_byte_for_byte_with_sha256_and_leaves_original_intact() {
        let dir = tempfile::tempdir().unwrap();
        let games = dir.path().join("games");
        let backups = dir.path().join("backups");
        std::fs::create_dir_all(&games).unwrap();

        let src = games.join("Watford_Season1.fm");
        let payload = b"FM2013-SYNTHETIC-SAVE-BYTES-0123456789";
        std::fs::write(&src, payload).unwrap();

        let saves = discover_fm_saves(&games);
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].file_name, "Watford_Season1.fm");

        let receipt = backup_save_file(&src, &backups).unwrap();
        assert_eq!(receipt.size_bytes, payload.len() as u64);
        assert_eq!(std::fs::read(&src).unwrap(), payload);
        assert_eq!(std::fs::read(&receipt.backup_path).unwrap(), payload);

        let sha_file = PathBuf::from(format!("{}.sha256", receipt.backup_path.display()));
        let sha_contents = std::fs::read_to_string(&sha_file).unwrap();
        assert!(sha_contents.starts_with(&receipt.sha256_hex));

        let listed = list_existing_backups(&backups);
        assert_eq!(listed.len(), 1);
        assert_eq!(
            listed[0].sha256_short.as_deref(),
            Some(&receipt.sha256_hex[..12])
        );
    }

    #[test]
    fn backup_rejects_non_fm_files() {
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, b"hello").unwrap();
        assert!(backup_save_file(&txt, &dir.path().join("out")).is_err());
    }
}
