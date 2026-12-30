//! Offline-First Ed25519 Commercial Licensing tab inside the ManagerHub Studio Center modal.

use super::*;
use chrono::{DateTime, Utc};
use managerhub_domain::licensing::{
    COMMERCIAL_ENFORCEMENT, LicenseError, LicenseStatus, LicenseTier, live_write_allowed,
    verify_saved_license,
};

pub(super) struct LicenseUiState {
    pub(super) input: Entity<InputState>,
    pub(super) feedback: Option<(bool, String)>,
}

impl LicenseUiState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("MHPRO-<payload>.<sig>"));
        Self {
            input,
            feedback: None,
        }
    }
}

fn current_unix_secs() -> u64 {
    Utc::now().timestamp().max(0) as u64
}

fn format_unix_date(ts: u64) -> String {
    DateTime::<Utc>::from_timestamp(ts as i64, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "—".into())
}

impl AppView {
    pub(super) fn current_license_status(&self) -> LicenseStatus {
        verify_saved_license(
            self.studio_settings.license_key.as_deref(),
            current_unix_secs(),
        )
    }

    pub(super) fn live_writes_licensed(&self) -> bool {
        let status = self.current_license_status();
        live_write_allowed(&status, COMMERCIAL_ENFORCEMENT)
    }

    pub(super) fn require_live_write_license(&mut self, cx: &mut Context<Self>) -> bool {
        if self.live_writes_licensed() {
            return true;
        }
        let msg = self.t(
            "Pro Editor license required to apply live writes in this retail build. Open Studio Center → License to activate offline.",
            "Cần bản quyền Pro Editor để ghi trực tiếp vào FM2013 ở bản phát hành này. Mở Trung tâm Studio → Bản quyền để kích hoạt ngoại tuyến.",
        );
        self.live.set_apply_notice(msg.into());
        self.about_open = true;
        self.studio.tab = crate::ui::about_modal::StudioTab::License;
        cx.notify();
        false
    }

    fn license_error_text(&self, err: LicenseError) -> &'static str {
        match err {
            LicenseError::Empty => self.t(
                "Paste a ManagerHub license key first.",
                "Hãy dán mã bản quyền ManagerHub trước.",
            ),
            LicenseError::InvalidFormat => self.t(
                "Invalid key format. Keys start with MHPRO- followed by payload.signature.",
                "Định dạng mã không hợp lệ. Mã phải bắt đầu bằng MHPRO- và có dạng payload.signature.",
            ),
            LicenseError::InvalidEncoding => self.t(
                "Corrupted Base64URL encoding in license key.",
                "Chuỗi mã hóa Base64URL trong mã bản quyền bị lỗi.",
            ),
            LicenseError::InvalidSignature => self.t(
                "Ed25519 cryptographic signature check failed. Key was modified or is not genuine.",
                "Xác thực chữ ký Ed25519 thất bại. Mã đã bị sửa đổi hoặc không hợp lệ.",
            ),
            LicenseError::UnsupportedSchema => self.t(
                "This license schema requires a newer version of ManagerHub.",
                "Định dạng bản quyền này yêu cầu phiên bản ManagerHub mới hơn.",
            ),
            LicenseError::InvalidPayload => self.t(
                "License metadata is incomplete or unreadable.",
                "Thông tin bên trong mã bản quyền bị thiếu hoặc không đọc được.",
            ),
        }
    }

    pub(super) fn activate_license_from_input(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.studio.license.input.read(cx).value().trim().to_owned();
        let status = verify_saved_license(Some(&raw), current_unix_secs());
        match status {
            LicenseStatus::Active(payload) => {
                self.studio_settings.license_key = Some(raw);
                let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
                self.studio
                    .license
                    .input
                    .update(cx, |state, cx| state.set_value("", window, cx));
                let msg = if self.vi() {
                    format!(
                        "Kích hoạt ngoại tuyến thành công: {} · {} ({}).",
                        payload.tier.label(true),
                        payload.holder,
                        payload.license_id
                    )
                } else {
                    format!(
                        "Offline activation succeeded: {} · {} ({}).",
                        payload.tier.label(false),
                        payload.holder,
                        payload.license_id
                    )
                };
                self.studio.license.feedback = Some((true, msg));
            }
            LicenseStatus::Expired(payload) => {
                let date = payload
                    .expires_unix
                    .map(format_unix_date)
                    .unwrap_or_else(|| "—".into());
                let msg = if self.vi() {
                    format!(
                        "Mã bản quyền {} đã hết hạn vào ngày {date}.",
                        payload.license_id
                    )
                } else {
                    format!("License {} expired on {date}.", payload.license_id)
                };
                self.studio.license.feedback = Some((false, msg));
            }
            LicenseStatus::Invalid(err) => {
                self.studio.license.feedback = Some((false, self.license_error_text(err).into()));
            }
            LicenseStatus::CommunityFree => {
                self.studio.license.feedback =
                    Some((false, self.license_error_text(LicenseError::Empty).into()));
            }
        }
        cx.notify();
    }

    pub(super) fn remove_saved_license(&mut self, cx: &mut Context<Self>) {
        self.studio_settings.license_key = None;
        let _ = crate::studio_settings::save_studio_settings(&self.studio_settings);
        self.studio.license.feedback = Some((
            true,
            self.t(
                "Saved license key removed from this device.",
                "Đã gỡ mã bản quyền khỏi thiết bị này.",
            )
            .into(),
        ));
        cx.notify();
    }

    pub(super) fn studio_license_tab(&self, cx: &mut Context<Self>) -> Div {
        let status = self.current_license_status();
        let has_saved = self
            .studio_settings
            .license_key
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());

        let (badge_text, badge_color, detail_line) = match &status {
            LicenseStatus::Active(p) => {
                let exp = p
                    .expires_unix
                    .map(format_unix_date)
                    .unwrap_or_else(|| self.t("Lifetime", "Vĩnh viễn").into());
                let badge = p.tier.label(self.vi()).to_owned();
                let color = if p.tier == LicenseTier::Founder {
                    crate::theme::amber_accent(self.dark)
                } else {
                    cx.theme().primary
                };
                let detail = format!("{} · ID {} · {}: {exp}", p.holder, p.license_id, self.t("Valid until", "Hiệu lực đến"));
                (badge, color, detail)
            }
            LicenseStatus::Expired(p) => (
                self.t("License Expired", "Bản quyền hết hạn").to_owned(),
                cx.theme().danger,
                format!("{} · ID {}", p.holder, p.license_id),
            ),
            LicenseStatus::Invalid(err) => (
                self.t("Invalid Key", "Mã không hợp lệ").to_owned(),
                cx.theme().danger,
                self.license_error_text(*err).to_owned(),
            ),
            LicenseStatus::CommunityFree if !COMMERCIAL_ENFORCEMENT => {
                let n = managerhub_fm_live::writer::VERIFIED_LIVE_FIELD_COUNT;
                (
                    self.t(
                        "Studio Unlocked (Open / QA Build)",
                        "Mở khóa đầy đủ (Bản Open / QA)",
                    )
                    .to_owned(),
                    cx.theme().primary,
                    if self.vi() {
                        format!(
                            "Toàn bộ {n} trường live, preset, sao lưu và công cụ chiến thuật đang mở khóa ở bản này. Bạn vẫn có thể kiểm tra kích hoạt mã Pro Ed25519 ngoại tuyến bên dưới."
                        )
                    } else {
                        format!(
                            "All {n} live fields, presets, backups and tactical tools are unlocked in this build. You can still test offline Ed25519 Pro keys below."
                        )
                    },
                )
            }
            LicenseStatus::CommunityFree => (
                LicenseTier::Community.label(self.vi()).to_owned(),
                crate::theme::amber_accent(self.dark),
                self.t(
                    "Read-only scouting, tactical analysis, save backup & diagnostics are free forever. Activate a Pro key for live editing.",
                    "Tuyển trạch, phân tích chiến thuật, sao lưu save & chẩn đoán miễn phí trọn đời. Kích hoạt mã Pro để bật chỉnh sửa trực tiếp.",
                )
                .to_owned(),
            ),
        };

        let tier_card = |title: &'static str, accent: Hsla, items: &[String], cx: &App| {
            div()
                .flex_1()
                .p_3()
                .rounded(px(8.))
                .bg(cx.theme().muted.opacity(0.45))
                .border_1()
                .border_color(accent.opacity(0.35))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(accent)
                        .child(title),
                )
                .children(items.iter().map(|line| {
                    div()
                        .text_size(px(11.5))
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("• {line}"))
                }))
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            // Current Status Card
            .child(
                div()
                    .p_3()
                    .rounded(px(8.))
                    .bg(badge_color.opacity(0.10))
                    .border_1()
                    .border_color(badge_color.opacity(0.4))
                    .flex()
                    .flex_col()
                    .gap_1()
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
                                    .text_color(badge_color)
                                    .child(badge_text),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(cx.theme().muted_foreground)
                                    .child("RFC 8032 Ed25519 · 100% Offline"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(detail_line),
                    ),
            )
            // Activation Input Row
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
                            .child(self.t(
                                "Activate Offline License Key",
                                "Kích hoạt Mã Bản Quyền Ngoại Tuyến",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.studio.license.input).small()),
                            )
                            .child(
                                Button::new("license-activate-btn")
                                    .xsmall()
                                    .primary()
                                    .label(self.t("Activate", "Kích hoạt"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.activate_license_from_input(window, cx);
                                    })),
                            )
                            .when(has_saved, |row| {
                                row.child(
                                    Button::new("license-remove-btn")
                                        .xsmall()
                                        .ghost()
                                        .label(self.t("Remove", "Gỡ mã"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.remove_saved_license(cx);
                                        })),
                                )
                            }),
                    ),
            )
            .when_some(self.studio.license.feedback.as_ref(), |col, (ok, msg)| {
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
            // Community vs Pro Comparison
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(tier_card(
                        self.t("COMMUNITY (FREE)", "COMMUNITY (MIỄN PHÍ)"),
                        cx.theme().muted_foreground,
                        &[
                            self.t(
                                "Live FM2013 Scouting & 8-Axis Radar",
                                "Tuyển trạch trực tiếp & Radar 8 trục",
                            )
                            .to_owned(),
                            self.t(
                                "Best XI, Tactics & Development Simulator",
                                "Tối ưu đội hình, Chiến thuật & Mô phỏng phát triển",
                            )
                            .to_owned(),
                            self.t(
                                "1-Click SHA-256 Save Backup & Diagnostics",
                                "Sao lưu Save SHA-256 & Gói chẩn đoán",
                            )
                            .to_owned(),
                        ],
                        cx,
                    ))
                    .child(tier_card(
                        self.t("PRO STUDIO (OFFLINE KEY)", "PRO STUDIO (MÃ NGOẠI TUYẾN)"),
                        if self.dark {
                            rgb(0xeab308).into()
                        } else {
                            rgb(0xb45309).into()
                        },
                        &[
                            {
                                let n = managerhub_fm_live::writer::VERIFIED_LIVE_FIELD_COUNT;
                                if self.vi() {
                                    format!("Chỉnh trực tiếp {n} trường CAS & Hoàn tác đa bước")
                                } else {
                                    format!("{n}-Field CAS Live Editor & Multi-Step Undo")
                                }
                            },
                            self.t(
                                "Freeze Stats, Matchday Guard & Mass Squad Ops",
                                "Đóng băng chỉ số, Matchday Guard & Chỉnh hàng loạt",
                            )
                            .to_owned(),
                            self.t(
                                "Player Clone, Custom JSON Presets & Staff Roles",
                                "Sao chép cầu thủ, Preset JSON & Vai trò Nhân sự",
                            )
                            .to_owned(),
                        ],
                        cx,
                    )),
            )
    }
}
