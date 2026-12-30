//! Lazy Club deep metadata sync (`ClubMeta`: Debts/Loans, Affiliated Clubs, Chairman)
//! and GPUI Studio cards for Club Governance (Sugar Daddy, Club Status, Chairman Status,
//! Transfer Embargo), Active Debts (`Clear Debt £0`), and Affiliated Clubs (Parent/Feeder).

use super::direct_inputs::NumericParseMode;
use super::entity_edit::format_gbp_signed;
use super::*;
use managerhub_fm_live::writer::entity_writer::{ClubField, EntityField, EntityTarget};
use std::num::NonZeroU32;

impl AppView {
    /// Lazily reads deep Club metadata (debts, affiliations, chairman, season ticket holders)
    /// for the currently viewed Club in Editor mode (0 ms Load Game cost).
    pub(super) fn sync_club_meta(&mut self, cx: &mut Context<Self>) {
        if self.live.object != LiveObject::Club
            || !matches!(self.live.club_tab, ClubTab::Overview | ClubTab::Finance)
        {
            return;
        }
        let Some(uid) = self.live.club_selected else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }
        let generation = obs.ticket().generation();
        if self
            .live
            .club_meta_cache
            .as_ref()
            .is_some_and(|(g, u, _)| *g == generation && *u == uid)
            || self.live.club_meta_loading == Some((generation, uid))
        {
            return;
        }
        self.live.club_meta_loading = Some((generation, uid));
        let obs_clone = (**obs).clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let cancel = AtomicBool::new(false);
                    obs_clone.read_club_meta(uid, &cancel)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.live.club_meta_loading == Some((generation, uid)) {
                    this.live.club_meta_loading = None;
                }
                if let Ok(meta) = result {
                    this.live.club_meta_cache = Some((generation, uid, meta));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn cached_club_meta(
        &self,
        observation: &Observation,
        club_uid: u32,
    ) -> Option<&managerhub_fm_live::ClubMeta> {
        let generation = observation.ticket().generation();
        self.live
            .club_meta_cache
            .as_ref()
            .filter(|(g, u, _)| *g == generation && *u == club_uid)
            .map(|(_, _, m)| m)
    }

    /// Renders Club Governance (Sugar Daddy, Status, Chairman Status, Transfer Embargo)
    /// and Active Debts / Loans cards inside `Club -> Finance`.
    pub(super) fn live_club_governance_and_debts_cards(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let uid = club.club().uid();
        let target = NonZeroU32::new(uid).map(EntityTarget::Club);
        let details = club.details();
        let fin = details.and_then(|d| d.finance);
        let meta = self.cached_club_meta(observation, uid);

        let mut grid = div().flex().flex_wrap().items_start().gap_3();

        // Card 1: Ownership, Club Status, Chairman Status & Transfer Embargo
        if let Some(t) = target {
            let mut gov = div()
                .flex_1()
                .min_w(px(280.))
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .pb_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().primary)
                        .child(self.t(
                            "OWNERSHIP, STATUS & EMBARGO (LIVE)",
                            "CHỦ SỞ HỮU, TRẠNG THÁI & CẤM CHUYỂN NHƯỢNG (LIVE)",
                        )),
                );

            if let Some(f) = fin {
                let sd_base = i32::from(f.sugar_daddy.min(3));
                let sd_cur = self.live.entity_editor.current_value(
                    t,
                    EntityField::Club(ClubField::SugarDaddy),
                    sd_base,
                );
                let sd_opts: [(i32, &str, &str); 4] = [
                    (0, "None", "Không"),
                    (1, "Foreground", "Đầu tư mạnh"),
                    (2, "Background", "Hậu thuẫn"),
                    (3, "Underwriter", "Bảo lãnh"),
                ];
                gov =
                    gov.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Sugar Daddy Backing", "Chủ tịch tài phiệt")),
                            )
                            .child(div().flex().flex_wrap().gap_1().children(
                                sd_opts.into_iter().map(|(val, en, vi_l)| {
                                    let active = sd_cur == val;
                                    let btn = Button::new(("club-sd", val as usize))
                                        .xsmall()
                                        .disabled(!is_editor || self.busy)
                                        .label(self.t(en, vi_l))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Club(ClubField::SugarDaddy),
                                                sd_base,
                                                val,
                                            );
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.outline() }
                                }),
                            )),
                    );
            }

            if let Some(st_raw) = details
                .and_then(|d| d.status)
                .filter(|&s| (1..=3).contains(&s))
            {
                let st_base = i32::from(st_raw);
                let st_cur = self.live.entity_editor.current_value(
                    t,
                    EntityField::Club(ClubField::Status),
                    st_base,
                );
                let st_opts: [(i32, &str, &str); 3] = [
                    (1, "Professional", "Chuyên nghiệp"),
                    (2, "Semi-Pro", "Bán chuyên"),
                    (3, "Amateur", "Nghiệp dư"),
                ];
                gov =
                    gov.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Club Status", "Trạng thái CLB")),
                            )
                            .child(div().flex().flex_wrap().gap_1().children(
                                st_opts.into_iter().map(|(val, en, vi_l)| {
                                    let active = st_cur == val;
                                    let btn = Button::new(("club-st", val as usize))
                                        .xsmall()
                                        .disabled(!is_editor || self.busy)
                                        .label(self.t(en, vi_l))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Club(ClubField::Status),
                                                st_base,
                                                val,
                                            );
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.outline() }
                                }),
                            )),
                    );
            }

            if let Some(cs) = details.and_then(|d| d.chairman_status) {
                gov = gov.child(self.entity_direct_input_row(
                    "club-chair-st",
                    t,
                    EntityField::Club(ClubField::ChairmanStatus),
                    self.t(
                        "Chairman Status (0–10,000)",
                        "Độ gắn bó Chủ tịch (0–10,000)",
                    ),
                    i32::from(cs),
                    NumericParseMode::Integer {
                        allow_negative: false,
                    },
                    |v| format!("{v} / 10,000"),
                    self.live.direct_inputs.club_chairman_status.clone(),
                    88.0,
                    is_editor,
                    cx,
                ));
            }

            if let Some(f) = fin {
                let game_date = observation.candidate_game_date();
                if let Some(end_dt) = f.embargo_end_date.filter(|&d| d >= game_date) {
                    let old_ymd =
                        end_dt.year() * 10_000 + end_dt.month() as i32 * 100 + end_dt.day() as i32;
                    let yesterday = game_date.pred_opt().unwrap_or(game_date);
                    let lift_ymd = yesterday.year() * 10_000
                        + yesterday.month() as i32 * 100
                        + yesterday.day() as i32;
                    gov = gov.child(
                        div()
                            .mt_1()
                            .p_2()
                            .rounded_sm()
                            .bg(cx.theme().danger.opacity(0.12))
                            .border_1()
                            .border_color(cx.theme().danger.opacity(0.45))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().danger)
                                    .child(format!(
                                        "{} {end_dt}",
                                        self.t("Transfer Embargo until", "Cấm chuyển nhượng đến")
                                    )),
                            )
                            .when(is_editor, |row| {
                                row.child(
                                    Button::new("club-lift-embargo")
                                        .xsmall()
                                        .primary()
                                        .disabled(self.busy)
                                        .label(self.t("Lift Embargo", "Gỡ lệnh cấm"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.entity_editor.stage(
                                                t,
                                                EntityField::Club(
                                                    ClubField::TransferEmbargoEndDate,
                                                ),
                                                old_ymd,
                                                lift_ymd,
                                            );
                                            cx.notify();
                                        })),
                                )
                            }),
                    );
                } else {
                    gov = gov.child(property(
                        self.t("Transfer Embargo", "Cấm chuyển nhượng").into(),
                        self.t("None active", "Không có lệnh cấm").into(),
                        cx,
                    ));
                }
            }

            grid = grid.child(gov);
        }

        // Card 2: Active Club Debts & Loans
        let mut debt_card = div()
            .flex_1()
            .min_w(px(280.))
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_2();
        let active_debts: Vec<_> = meta
            .map(|m| {
                m.debts
                    .iter()
                    .filter(|d| d.amount_gbp > 0)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let total_debt: i64 = active_debts.iter().map(|d| i64::from(d.amount_gbp)).sum();
        let mut debt_hdr = div()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(format!(
                        "{} ({})",
                        self.t("CLUB DEBTS & LOANS", "NỢ & KHOẢN VAY CLB"),
                        active_debts.len()
                    )),
            );
        if is_editor
            && !active_debts.is_empty()
            && let Some(t) = target
        {
            let batch_debts: Vec<(u8, i32)> = active_debts
                .iter()
                .map(|d| (d.index, d.amount_gbp))
                .collect();
            debt_hdr = debt_hdr.child(
                Button::new("club-clear-all-debts")
                    .xsmall()
                    .primary()
                    .disabled(self.busy)
                    .label(self.t("Clear All Debts (£0)", "Xóa toàn bộ nợ (£0)"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        for &(idx, old_amt) in &batch_debts {
                            this.live.entity_editor.stage(
                                t,
                                EntityField::Club(ClubField::DebtAmount(idx)),
                                old_amt,
                                0,
                            );
                        }
                        cx.notify();
                    })),
            );
        }
        debt_card = debt_card.child(debt_hdr);

        if meta.is_none() {
            debt_card = debt_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Loading club debt ledger…", "Đang đọc sổ nợ CLB…")),
            );
        } else if active_debts.is_empty() {
            debt_card = debt_card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No active bank or chairman loans.",
                        "CLB không có khoản vay / nợ nào đang hoạt động.",
                    )),
            );
        } else {
            if total_debt > 0 {
                let capped = total_debt.clamp(0, i64::from(i32::MAX)) as i32;
                debt_card = debt_card.child(property(
                    self.t("Total Outstanding Debt", "Tổng dư nợ hiện tại")
                        .into(),
                    format_gbp_signed(capped),
                    cx,
                ));
            }
            for debt in active_debts {
                let idx = debt.index;
                let base_amt = debt.amount_gbp;
                let cur_amt = target.map_or(base_amt, |t| {
                    self.live.entity_editor.current_value(
                        t,
                        EntityField::Club(ClubField::DebtAmount(idx)),
                        base_amt,
                    )
                });
                let end_meta = debt
                    .end_date
                    .map(|d| format!(" · {} {d}", self.t("until", "đến")))
                    .unwrap_or_default();
                let mut row = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(3.))
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.45))
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(format!("{}{end_meta}", debt.loaned_from.label(self.vi()))),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if cur_amt == 0 {
                                cx.theme().primary
                            } else {
                                cx.theme().foreground
                            })
                            .child(format_gbp_signed(cur_amt)),
                    );
                if is_editor && let Some(t) = target {
                    row = row.child(
                        Button::new(("club-clear-debt", idx as usize))
                            .xsmall()
                            .outline()
                            .disabled(self.busy || cur_amt == 0)
                            .label(if cur_amt == 0 {
                                self.t("Cleared", "Đã xóa")
                            } else {
                                self.t("Clear £0", "Xóa £0")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.entity_editor.stage(
                                    t,
                                    EntityField::Club(ClubField::DebtAmount(idx)),
                                    base_amt,
                                    0,
                                );
                                cx.notify();
                            })),
                    );
                }
                debt_card = debt_card.child(row);
            }
        }

        grid.child(debt_card)
    }

    /// Renders Affiliated Clubs (Parent & Feeder links with 1-click navigation) inside `Club -> Overview`.
    pub(super) fn live_club_affiliations_card(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let uid = club.club().uid();
        let meta = self.cached_club_meta(observation, uid);
        let affs = meta.map(|m| m.affiliations.as_slice()).unwrap_or(&[]);

        let mut card = div()
            .w_full()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary)
                    .child(format!(
                        "{} ({})",
                        self.t(
                            "AFFILIATED CLUBS (PARENT & FEEDER)",
                            "CLB LIÊN KẾT (CLB MẸ & SÂN SAU)"
                        ),
                        affs.len()
                    )),
            );

        if meta.is_none() {
            return card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Loading affiliated clubs…",
                        "Đang tải danh sách CLB liên kết…",
                    )),
            );
        }
        if affs.is_empty() {
            return card.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No parent or feeder club affiliations observed.",
                        "Không có CLB liên kết nào.",
                    )),
            );
        }

        for (i, aff) in affs.iter().enumerate() {
            let is_parent = aff.parent_club_uid == Some(uid);
            let (role_label, other_uid, other_name) = if is_parent {
                (
                    self.t("Feeder", "Sân sau"),
                    aff.feeder_club_uid,
                    aff.feeder_club_name.as_deref().unwrap_or("—"),
                )
            } else {
                (
                    self.t("Parent", "CLB mẹ"),
                    aff.parent_club_uid,
                    aff.parent_club_name.as_deref().unwrap_or("—"),
                )
            };
            let fee_meta = if aff.annual_payment_gbp > 0 {
                format!(" · {}/yr", format_gbp_signed(aff.annual_payment_gbp))
            } else {
                String::new()
            };
            let clickable_uid = other_uid.filter(|&u| u != uid && roster.clubs().club(u).is_some());
            let mut row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .py(px(3.))
                .border_b_1()
                .border_color(cx.theme().border.opacity(0.45))
                .text_xs()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_1()
                                .py(px(1.))
                                .rounded_sm()
                                .bg(cx.theme().primary.opacity(0.14))
                                .text_color(cx.theme().primary)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(role_label),
                        )
                        .child(div().text_color(cx.theme().muted_foreground).child(format!(
                            "{}{fee_meta}",
                            aff.affiliation_type.label(self.vi())
                        ))),
                );
            if let Some(dest_uid) = clickable_uid {
                row = row.child(
                    Button::new(("club-aff-jump", i))
                        .xsmall()
                        .ghost()
                        .label(format!("{other_name} ↗"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_club(dest_uid);
                            cx.notify();
                        })),
                );
            } else {
                row = row.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(other_name.to_owned()),
                );
            }
            card = card.child(row);
        }
        card
    }
}
