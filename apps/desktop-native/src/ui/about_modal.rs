//! Unified ManagerHub Studio Center Modal (`About & Themes`, `Save Backup`, `Diagnostics`,
//! `License`, `Updates`).
//! Keeps the Topbar clean while giving users one cohesive commercial hub for brand identity,
//! WCAG AA theme presets, keyboard shortcuts, 1-click SHA-256 save backups, privacy-safe
//! support bundles, offline Ed25519 licensing, and strictly opt-in release checks.

use super::*;
use crate::studio_settings::ThemePreset;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum StudioTab {
    #[default]
    About,
    Backup,
    Diagnostics,
    License,
    Updates,
}

pub(super) struct StudioCenterState {
    pub(super) tab: StudioTab,
    pub(super) backup: crate::ui::save_backup::SaveBackupState,
    pub(super) diagnostics: crate::ui::diagnostics_export::DiagnosticsExportState,
    pub(super) license: crate::ui::license_modal::LicenseUiState,
    pub(super) updater: crate::ui::updater::UpdaterState,
}

impl StudioCenterState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            tab: StudioTab::About,
            backup: Default::default(),
            diagnostics: Default::default(),
            license: crate::ui::license_modal::LicenseUiState::new(window, cx),
            updater: Default::default(),
        }
    }
}

impl AppView {
    pub(super) fn open_studio_center(&mut self, tab: StudioTab, cx: &mut Context<Self>) {
        self.live.close_all_overlays();
        self.about_open = true;
        self.studio.tab = tab;
        if tab == StudioTab::Backup {
            self.studio
                .backup
                .refresh(self.studio_settings.last_backup_folder.as_deref());
        }
        cx.notify();
    }

    pub(super) fn apply_theme_preset(&mut self, preset: ThemePreset, cx: &mut Context<Self>) {
        self.studio_settings.theme_preset = preset;
        self.dark = preset.is_dark();
        let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
        crate::theme::apply_preset(preset, cx);
        // Sync preferences.v1 Dark/Light bit when loaded so portable exports stay consistent.
        if let Some(expected) = self.preferences {
            let cur = expected.unwrap_or(managerhub_save_session::preferences::DEFAULT);
            let target_theme = if preset.is_dark() {
                PreferenceTheme::Dark
            } else {
                PreferenceTheme::Light
            };
            if cur.theme != target_theme {
                let mut next = cur;
                next.theme = target_theme;
                self.start(
                    Request::WritePreferences {
                        expected,
                        value: next,
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub(super) fn studio_theme_picker_row(
        &self,
        id_prefix: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let vi = self.vi();
        let active_preset = self.studio_settings.theme_preset;
        div().flex().flex_wrap().items_center().gap_1().children(
            ThemePreset::ALL.into_iter().enumerate().map(|(i, preset)| {
                let selected = active_preset == preset;
                let swatch = rgb(preset.accent_hex());
                let btn = Button::new((id_prefix, i))
                    .xsmall()
                    .label(preset.label(vi))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_theme_preset(preset, cx);
                    }));
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if selected {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .bg(if selected {
                        cx.theme()
                            .primary
                            .opacity(if self.dark { 0.16 } else { 0.10 })
                    } else {
                        cx.theme().muted.opacity(0.45)
                    })
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(swatch))
                    .child(btn.ghost())
            }),
        )
    }

    fn studio_about_tab(&self, cx: &mut Context<Self>) -> Div {
        let shortcuts: [(&str, &str, &str); 9] = [
            (
                "Ctrl + K",
                "Global Quick Search (Players, Staff, Clubs, Stadiums)",
                "Tìm nhanh toàn cục (Cầu thủ, Nhân sự, CLB, Sân VĐ)",
            ),
            (
                "Ctrl + S",
                "Apply staged edits to FM2013 / FM2026",
                "Lưu các chỉnh sửa vào FM2013 / FM2026",
            ),
            (
                "Ctrl + Z",
                "Undo last staged draft edit",
                "Hoàn tác chỉnh sửa bản nháp gần nhất",
            ),
            (
                "Ctrl + W",
                "Close currently active object tab",
                "Đóng nhanh tab đối tượng đang mở",
            ),
            (
                "Ctrl + Tab",
                "Cycle open object tabs (+ Shift for previous)",
                "Chuyển nhanh qua lại giữa các tab đang mở (+ Shift để lùi)",
            ),
            (
                "Right-Click Tab",
                "Tab context menu (Close others / right / all / Copy UID)",
                "Menu chuột phải trên Tab (Đóng tab khác / bên phải / chép UID)",
            ),
            (
                "Middle-Click Tab",
                "Instantly close object tab",
                "Đóng nhanh tab đối tượng bằng chuột giữa",
            ),
            (
                "Esc",
                "Close active modal, search palette, or context menu",
                "Đóng nhanh hộp thoại, tìm kiếm hoặc menu nổi đang mở",
            ),
            (
                "Tab / Shift+Tab",
                "Navigate keyboard focus across controls",
                "Di chuyển tiêu điểm bàn phím giữa các điều khiển",
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap_3()
            // Studio Theme Switcher
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t(
                                "STUDIO THEME PRESETS (WCAG AA)",
                                "BẢNG MÀU STUDIO (CHUẨN WCAG AA)",
                            )),
                    )
                    .child(self.studio_theme_picker_row("about-theme-preset", cx)),
            )
            // Local Facepack / Logopack Folder
            .child({
                let face_count = self.assets_pack.index.faces.len();
                let logo_count = self.assets_pack.index.logos.len();
                let root_count = self.assets_pack.index.scanned_roots.len();
                let scanning = self.assets_pack.scanning;
                let has_custom = self
                    .studio_settings
                    .custom_graphics_dir
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.4))
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(self.t(
                                        "FACEPACK & LOGOPACK (LOCAL GRAPHICS)",
                                        "FACEPACK & LOGOPACK (ẢNH CỤC BỘ)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(if scanning {
                                        self.t("Scanning config.xml…", "Đang quét config.xml…")
                                            .to_owned()
                                    } else {
                                        format!(
                                            "{face_count} {} · {logo_count} {} ({root_count} {})",
                                            self.t("faces", "ảnh mặt"),
                                            self.t("logos", "logo CLB"),
                                            self.t("folders", "thư mục")
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.assets_pack.path_input).xsmall()),
                            )
                            .child(
                                Button::new("about-graphics-save-rescan")
                                    .xsmall()
                                    .primary()
                                    .disabled(scanning)
                                    .label(self.t("Save & Rescan", "Lưu & Quét lại"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let raw = this
                                            .assets_pack
                                            .path_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_owned();
                                        this.studio_settings.custom_graphics_dir =
                                            (!raw.is_empty()).then_some(raw);
                                        let _ = crate::studio_settings::save_studio_settings(
                                            &this.studio_settings,
                                        );
                                        this.scan_graphics_packs_async(cx);
                                        cx.notify();
                                    })),
                            )
                            .when(has_custom, |row| {
                                row.child(
                                    Button::new("about-graphics-reset-auto")
                                        .xsmall()
                                        .ghost()
                                        .label(self.t("Auto", "Mặc định"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.studio_settings.custom_graphics_dir = None;
                                            let _ = crate::studio_settings::save_studio_settings(
                                                &this.studio_settings,
                                            );
                                            this.assets_pack.path_input.update(cx, |inp, cx| {
                                                inp.set_value("", window, cx);
                                            });
                                            this.scan_graphics_packs_async(cx);
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(
                                "Auto-scans Documents\\Sports Interactive\\Football Manager 2026 & 2013\\graphics. Leave blank for auto-detection or paste a custom graphics folder.",
                                "Tự động quét Documents\\Sports Interactive\\Football Manager 2026 & 2013\\graphics. Để trống để dùng mặc định hoặc dán đường dẫn thư mục graphics tùy chỉnh.",
                            )),
                    )
            })
            // Keyboard Shortcuts Cheat Sheet
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .pb_1()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t("KEYBOARD SHORTCUTS", "PHÍM TẮT NHANH")),
                    )
                    .children(shortcuts.into_iter().map(|(key, en, vn)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .py(px(2.5))
                            .border_b_1()
                            .border_color(cx.theme().border.opacity(0.4))
                            .text_xs()
                            .child(
                                div()
                                    .px_2()
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(cx.theme().muted)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(key),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(en, vn)),
                            )
                    })),
            )
            // Privacy & Legal Footer + Onboarding Reset
            .child(
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(cx.theme().muted.opacity(0.55))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(self.t(
                                        "100% Local-First Privacy · Original Save Files Protected",
                                        "100% Cục bộ & Riêng tư · Tệp Save gốc luôn được bảo vệ",
                                    )),
                            )
                            .when(self.studio_settings.onboarding_dismissed, |row| {
                                row.child(
                                    Button::new("about-reset-onboarding")
                                        .xsmall()
                                        .ghost()
                                        .label(self.t("Show Start Guide", "Hiện hướng dẫn đầu"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.studio_settings.onboarding_dismissed = false;
                                            let _ = crate::studio_settings::save_studio_settings(
                                                &this.studio_settings,
                                            );
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(self.t(
                        "ManagerHub never uploads saves or runs hidden background telemetry. Unofficial third-party companion tool; not affiliated with Sports Interactive or SEGA. Bundled font: Be Vietnam Pro (SIL OFL 1.1).",
                        "ManagerHub không gửi tệp save lên mạng và không theo dõi ngầm. Đây là công cụ hỗ trợ bên thứ ba độc lập, không trực thuộc Sports Interactive hay SEGA. Font đi kèm: Be Vietnam Pro (SIL OFL 1.1).",
                    )),
            )
    }

    pub(super) fn about_modal_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.about_open {
            return None;
        }
        let version = env!("CARGO_PKG_VERSION");
        let git_sha = option_env!("MANAGERHUB_GIT_SHA").unwrap_or("dev");
        let active_tab = self.studio.tab;
        let tabs: [(StudioTab, &'static str, &'static str); 5] = [
            (StudioTab::About, "About & Themes", "Giới thiệu & Màu"),
            (StudioTab::Backup, "Save Backup", "Sao lưu Save"),
            (StudioTab::Diagnostics, "Diagnostics", "Chẩn đoán"),
            (StudioTab::License, "License", "Bản quyền"),
            (StudioTab::Updates, "Updates", "Cập nhật"),
        ];

        let tab_body = match active_tab {
            StudioTab::About => self.studio_about_tab(cx),
            StudioTab::Backup => self.studio_backup_tab(cx),
            StudioTab::Diagnostics => self.studio_diagnostics_tab(cx),
            StudioTab::License => self.studio_license_tab(cx),
            StudioTab::Updates => self.studio_updates_tab(cx),
        };

        let gold_ink = if self.dark {
            rgb(0xeab308)
        } else {
            rgb(0xb45309)
        };
        let card = div()
            .id("about-modal-card")
            .w(px(700.))
            .max_w(px(720.))
            .rounded(px(12.))
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .shadow_lg()
            .flex()
            .flex_col()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            // Brand Signature Accent Bar
            .child(
                div()
                    .w_full()
                    .h(px(3.))
                    .flex()
                    .child(div().flex_1().bg(rgb(0x34d399)))
                    .child(div().flex_1().bg(rgb(0x10b981)))
                    .child(div().flex_1().bg(rgb(0xeab308))),
            )
            .child(
                div()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // Top branded header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(brand::brand_crest(46.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_lg()
                                                            .font_weight(FontWeight::BOLD)
                                                            .child("ManagerHub Studio"),
                                                    )
                                                    .child(
                                                        div()
                                                            .px_2()
                                                            .py(px(1.))
                                                            .rounded_sm()
                                                            .bg(Hsla::from(rgb(0xeab308))
                                                                .opacity(0.18))
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(gold_ink)
                                                            .child(format!(
                                                                "v{version} · {git_sha}"
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(self.t(
                                                        "Football Tactical & Live Studio · Rust Native + GPUI Kit 0.12",
                                                        "Studio Chiến thuật & Live Editor · Rust Native + GPUI Kit 0.12",
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                Button::new("about-close-btn")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Close)
                                    .tooltip(self.t("Close (Esc)", "Đóng (Esc)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.about_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // 5-Tab Studio Navigation Strip
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .pb_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .children(tabs.into_iter().enumerate().map(|(i, (tab, en, vn))| {
                                let selected = active_tab == tab;
                                let btn = Button::new(("studio-modal-tab", i))
                                    .xsmall()
                                    .label(self.t(en, vn))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.studio.tab = tab;
                                        if tab == StudioTab::Backup {
                                            this.studio.backup.refresh(
                                                this.studio_settings.last_backup_folder.as_deref(),
                                            );
                                        }
                                        cx.notify();
                                    }));
                                if selected { btn.primary() } else { btn.ghost() }
                            })),
                    )
                    // Active Tab Content
                    .child(tab_body),
            );

        Some(
            div()
                .id("about-modal-backdrop")
                .absolute()
                .inset_0()
                .bg(Hsla::from(rgb(0x000000)).opacity(0.60))
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.about_open = false;
                        cx.notify();
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }
}
