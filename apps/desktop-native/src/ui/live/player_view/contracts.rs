//! Live Player contract slots, decoded clauses, and live contract editor.
use super::super::*;

impl AppView {
    pub(in crate::ui::live) fn live_contract_slots(
        &self,
        contracts: Option<&ContractObservation>,
        cx: &App,
    ) -> Div {
        let mut panel = div().flex().flex_col().gap_2();
        match contracts {
            None => {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Switch to Editor mode to view contract details.",
                            "Chuyển sang Chế độ Editor để xem chi tiết hợp đồng.",
                        )),
                );
            }
            Some(ContractObservation::Unavailable) => {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Contract details are currently unavailable. Click Refresh to retry.",
                            "Chưa đọc được thông tin hợp đồng. Bấm Làm mới để thử lại.",
                        )),
                );
            }
            Some(ContractObservation::EmptyVector) => {
                panel = panel.child(
                    div()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Free Agent / No active contract.",
                            "Cầu thủ tự do / Chưa có hợp đồng đang hiệu lực.",
                        )),
                );
            }
            Some(ContractObservation::Observed(records)) => {
                for (i, contract) in records.iter().enumerate() {
                    let heading = if records.len() == 1 {
                        self.t("Active Contract", "Hợp đồng hiện tại").to_owned()
                    } else {
                        format!("{} #{}", self.t("Contract", "Hợp đồng"), i + 1)
                    };
                    panel = panel.child(
                        div()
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().primary)
                                    .child(heading),
                            )
                            .child(property(
                                self.t("Club", "Câu lạc bộ").into(),
                                contract
                                    .club()
                                    .map(|club| club.name().to_owned())
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .when_some(
                                contract
                                    .job_type()
                                    .map(managerhub_fm_live::StaffJobType::from_raw)
                                    .filter(|jt| {
                                        !matches!(
                                            jt,
                                            managerhub_fm_live::StaffJobType::Free
                                                | managerhub_fm_live::StaffJobType::Unknown(_)
                                        )
                                    }),
                                |card, jt| {
                                    card.child(property(
                                        self.t("Job Role", "Vai trò công việc").into(),
                                        self.t(jt.label_en(), jt.label_vi()).to_owned(),
                                        cx,
                                    ))
                                },
                            )
                            .when_some(contract.squad_number(), |card, num| {
                                card.child(property(
                                    self.t("Squad Number", "Số áo").into(),
                                    format!("#{num}"),
                                    cx,
                                ))
                            })
                            .child(property(
                                self.t("Weekly Wage", "Lương tuần").into(),
                                self.live_contract_wage_text(contract.weekly_wage_gbp()),
                                cx,
                            ))
                            .child(property(
                                self.t("Start Date", "Ngày bắt đầu").into(),
                                contract_date_text(contract.start_date(), self.missing_live()),
                                cx,
                            ))
                            .child(property(
                                self.t("Expiry Date", "Ngày hết hạn").into(),
                                contract_date_text(contract.expiry_date(), self.missing_live()),
                                cx,
                            ))
                            .when(!contract.clauses().is_empty(), |card| {
                                let fmt_gbp = super::super::entity_edit::format_gbp_signed;
                                let mut cl_box = div()
                                    .mt_1()
                                    .pt_1()
                                    .border_t_1()
                                    .border_color(cx.theme().border.opacity(0.6))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(cx.theme().primary)
                                            .child(
                                                self.t("CONTRACT CLAUSES", "ĐIỀU KHOẢN HỢP ĐỒNG"),
                                            ),
                                    );
                                for cl in contract.clauses() {
                                    let (label, val_txt) = match cl.clause_type {
                                        0 => (
                                            self.t(
                                                "Minimum Fee Release Clause",
                                                "Phí giải phóng hợp đồng",
                                            ),
                                            fmt_gbp(cl.value),
                                        ),
                                        1 => (
                                            self.t(
                                                "Relegation Release Clause",
                                                "Phí giải phóng khi xuống hạng",
                                            ),
                                            fmt_gbp(cl.value),
                                        ),
                                        2 => (
                                            self.t(
                                                "Non-Promotion Release Clause",
                                                "Phí giải phóng khi không thăng hạng",
                                            ),
                                            fmt_gbp(cl.value),
                                        ),
                                        3 => (
                                            self.t("Yearly Wage Rise", "Tăng lương hàng năm"),
                                            format!("+{}%", cl.value),
                                        ),
                                        4 => (
                                            self.t(
                                                "Promotion Wage Rise",
                                                "Tăng lương khi thăng hạng",
                                            ),
                                            format!("+{}%", cl.value),
                                        ),
                                        5 => (
                                            self.t(
                                                "Relegation Wage Drop",
                                                "Giảm lương khi xuống hạng",
                                            ),
                                            format!("-{}%", cl.value),
                                        ),
                                        8 => (
                                            self.t("Sell-On Fee %", "Hoa hồng bán lại"),
                                            format!("{}%", cl.value),
                                        ),
                                        9 => (
                                            self.t(
                                                "Sell-On Profit %",
                                                "Hoa hồng lợi nhuận bán lại",
                                            ),
                                            format!("{}%", cl.value),
                                        ),
                                        16 => (
                                            self.t(
                                                "Min Fee Release (Foreign)",
                                                "Phí giải phóng (CLB ngoại)",
                                            ),
                                            fmt_gbp(cl.value),
                                        ),
                                        17 => (
                                            self.t(
                                                "Min Fee Release (Higher Div)",
                                                "Phí giải phóng (Hạng trên)",
                                            ),
                                            fmt_gbp(cl.value),
                                        ),
                                        38 => (
                                            self.t(
                                                "Leaving at End of Contract",
                                                "Rời CLB khi hết hợp đồng",
                                            ),
                                            self.t("Active", "Đang áp dụng").to_owned(),
                                        ),
                                        other => (
                                            self.t("Contract Clause", "Điều khoản hợp đồng"),
                                            format!("#{other}: {}", cl.value),
                                        ),
                                    };
                                    cl_box = cl_box.child(property(label.into(), val_txt, cx));
                                }
                                card.child(cl_box)
                            }),
                    );
                }
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Read live from FM2013 (weekly wage & release clauses in GBP).",
                            "Đọc trực tiếp từ FM2013 (lương tuần và phí giải phóng hợp đồng tính theo GBP).",
                        )),
                );
            }
        }
        panel
    }

    pub(in crate::ui::live) fn live_contract_wage_text(&self, wage: Option<i32>) -> String {
        match wage {
            Some(wage) if wage >= 0 => format!("£{wage} / {}", self.t("wk", "tuần")),
            _ => self.missing_live().into(),
        }
    }

    pub(in crate::ui::live) fn live_player_contracts(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let p_uid = player.uid();
        let expiry = single_linked_expiry(
            player.editor_values().map(|values| values.contracts()),
            player.club(),
            observation.candidate_game_date(),
        );
        let date_to_i32 =
            |d: NaiveDate| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32;
        let fmt_yyyymmdd =
            |v: i32| format!("{:04}-{:02}-{:02}", v / 10_000, (v / 100) % 100, v % 100);
        let extend = |years: u32| {
            expiry.and_then(|date| date.checked_add_months(chrono::Months::new(years * 12)))
        };
        let one_y = extend(1);
        let three = extend(3);
        let five = extend(5);
        let tomorrow_i32 = observation
            .candidate_game_date()
            .succ_opt()
            .map(date_to_i32);
        let base_asking = player
            .editor_values()
            .and_then(|v| v.dynamic())
            .map(|d| d.asking_price_gbp.unwrap_or(-1));
        let primary_contract = player.editor_values().and_then(|v| match v.contracts() {
            ContractObservation::Observed(rows) => rows.first(),
            _ => None,
        });
        let primary_wage = primary_contract.and_then(|c| c.weekly_wage_gbp());
        let primary_num = primary_contract.and_then(|c| c.squad_number());
        let primary_release = primary_contract.and_then(|c| c.minimum_fee_release_gbp());
        let primary_status = primary_contract
            .and_then(|c| c.team_status())
            .filter(|&s| s <= 11);
        let primary_happiness = primary_contract
            .and_then(|c| c.happiness())
            .filter(|h| (-100..=100).contains(h));
        let primary_expiry_i32 = primary_contract
            .and_then(|c| c.expiry_date())
            .filter(|d| !contract_date_is_unset(*d))
            .map(date_to_i32);
        let live_contract_editor = if primary_wage.is_some()
            || primary_num.is_some()
            || primary_release.is_some()
            || primary_status.is_some()
            || primary_happiness.is_some()
        {
            let mut card = div()
                .p_3()
                .rounded(px(10.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div().flex().items_center().justify_between().child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(self.t(
                                "LIVE CONTRACT EDITOR (CTRL+S TO APPLY)",
                                "CHỈNH HỢP ĐỒNG TRỰC TIẾP (CTRL+S ĐỂ GHI)",
                            )),
                    ),
                );
            if let Some(base_wage) = primary_wage {
                let cur = self.live.draft_value(p_uid, "weekly_wage", base_wage);
                card = card.child(self.player_direct_input_row(
                    "contract-wage-set",
                    p_uid,
                    "weekly_wage",
                    self.t("Weekly Wage (GBP)", "Lương tuần (GBP)"),
                    base_wage,
                    0,
                    5_000_000,
                    super::super::direct_inputs::NumericParseMode::Integer {
                        allow_negative: false,
                    },
                    format!("£{cur}/{}", self.t("wk", "tuần")),
                    self.live.direct_inputs.weekly_wage.clone(),
                    124.0,
                    cx,
                ));
            }
            if let Some(base_num) = primary_num {
                let base_i = i32::from(base_num);
                let cur = self.live.draft_value(p_uid, "squad_number", base_i);
                card = card.child(self.player_direct_input_row(
                    "contract-num-set",
                    p_uid,
                    "squad_number",
                    self.t("Squad Number", "Số áo"),
                    base_i,
                    1,
                    99,
                    super::super::direct_inputs::NumericParseMode::Integer {
                        allow_negative: false,
                    },
                    format!("#{cur}"),
                    self.live.direct_inputs.squad_number.clone(),
                    78.0,
                    cx,
                ));
            }
            if let Some(base_rel) = primary_release {
                let cur = self.live.draft_value(p_uid, "min_fee_release", base_rel);
                card = card.child(self.player_direct_input_row(
                    "contract-release-set",
                    p_uid,
                    "min_fee_release",
                    self.t("Min Fee Release Clause (GBP)", "Phí giải phóng HĐ (GBP)"),
                    base_rel,
                    0,
                    2_000_000_000,
                    super::super::direct_inputs::NumericParseMode::Integer {
                        allow_negative: false,
                    },
                    super::super::entity_edit::format_gbp_signed(cur),
                    self.live.direct_inputs.min_fee_release.clone(),
                    124.0,
                    cx,
                ));
            }
            if let Some(base_st) = primary_status {
                let base_i = i32::from(base_st);
                let cur = self.live.draft_value(p_uid, "squad_status", base_i);
                let statuses: [(i32, &str, &str); 7] = [
                    (0, "Key Player", "Trụ cột"),
                    (1, "First Team", "Đá chính"),
                    (2, "Rotation", "Xoay tua"),
                    (3, "Backup", "Dự bị"),
                    (4, "Hot Prospect", "Tài năng trẻ"),
                    (5, "Youngster", "Cầu thủ trẻ"),
                    (6, "Not Needed", "Không cần dùng"),
                ];
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pt_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t("Squad Status", "Vai trò trong đội")),
                        )
                        .child(div().flex().flex_wrap().gap_1().children(
                            statuses.into_iter().map(|(val, en, vi_l)| {
                                let btn = Button::new(("contract-squad-st", val as usize))
                                    .xsmall()
                                    .label(self.t(en, vi_l))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.set_draft_value(
                                            p_uid,
                                            "squad_status".into(),
                                            base_i,
                                            val,
                                            0,
                                            11,
                                        );
                                        cx.notify();
                                    }));
                                if cur == val {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }),
                        )),
                );
            }
            if let Some(base_hap) = primary_happiness {
                let base_i = i32::from(base_hap);
                let cur = self.live.draft_value(p_uid, "contract_happiness", base_i);
                card = card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .pt_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}: {cur} / 100",
                                    self.t("Contract Happiness", "Mức hài lòng hợp đồng")
                                )),
                        )
                        .child(
                            Button::new("contract-clear-unhappiness")
                                .xsmall()
                                .primary()
                                .disabled(cur >= 100)
                                .label(self.t("Make Happy (100)", "Hết bất mãn (100)"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.set_draft_value(
                                        p_uid,
                                        "contract_happiness".into(),
                                        base_i,
                                        100,
                                        -100,
                                        100,
                                    );
                                    cx.notify();
                                })),
                        ),
                );
            }
            Some(card)
        } else {
            None
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when_some(live_contract_editor, |root, card| root.child(card))
            .child(
                div()
                    .p_3()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                self.t(
                                    "Live Contract Renewal (Ctrl+S to apply)",
                                    "Gia hạn hợp đồng trực tiếp (Ctrl+S để ghi FM)",
                                ),
                            ))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                                match primary_expiry_i32 {
                                    Some(base_exp) => {
                                        let cur_exp = self.live.draft_value(
                                            p_uid,
                                            "contract_expiry_date",
                                            base_exp,
                                        );
                                        if cur_exp != base_exp {
                                            format!(
                                                "{}: {} → {}",
                                                self.t("Expiry", "Hết hạn"),
                                                fmt_yyyymmdd(base_exp),
                                                fmt_yyyymmdd(cur_exp)
                                            )
                                        } else {
                                            format!(
                                                "{}: {}",
                                                self.t("Current expiry", "Ngày hết hạn hiện tại"),
                                                fmt_yyyymmdd(base_exp)
                                            )
                                        }
                                    }
                                    None => self
                                        .t(
                                            "Requires an active club contract with a valid expiry date.",
                                            "Cần hợp đồng CLB đang hiệu lực có ngày hết hạn hợp lệ.",
                                        )
                                        .to_owned(),
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new("player-renew-1y")
                                    .xsmall()
                                    .outline()
                                    .disabled(one_y.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+1 Year", "+1 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, one_y) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-3y")
                                    .xsmall()
                                    .outline()
                                    .disabled(three.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+3 Years", "+3 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, three) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-5y")
                                    .xsmall()
                                    .primary()
                                    .disabled(five.is_none() || primary_expiry_i32.is_none())
                                    .label(self.t("+5 Years", "+5 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(date)) = (primary_expiry_i32, five) {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                date_to_i32(date),
                                                19_010_101,
                                                22_001_231,
                                            );
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_wrap()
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
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t(
                                        "Safe Transfer & Free-Agent Helper (Engine-Native)",
                                        "Hỗ trợ Chuyển nhượng & Tự do an toàn (Chuẩn Engine FM)",
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(
                                        "Uses verified scalar fields (no unsafe raw pointer swaps): FM2013 cleanly releases the player tomorrow with zero Save/Reload corruption.",
                                        "Chỉ dùng các trường giá trị đã xác minh (không tráo con trỏ bộ nhớ nguy hiểm): FM2013 tự thanh lý cầu thủ an toàn vào ngày mai, bảo toàn tuyệt đối Save/Reload.",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new("player-expire-tomorrow")
                                    .xsmall()
                                    .outline()
                                    .disabled(primary_expiry_i32.is_none() || tomorrow_i32.is_none())
                                    .label(self.t(
                                        "Expire Tomorrow (Free Agent)",
                                        "Hết HĐ ngày mai (Tự do)",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let (Some(base_exp), Some(tom)) =
                                            (primary_expiry_i32, tomorrow_i32)
                                        {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "contract_expiry_date".into(),
                                                base_exp,
                                                tom,
                                                19_010_101,
                                                22_001_231,
                                            );
                                            if let Some(ask) = base_asking
                                                && ask != 0
                                            {
                                                this.live.set_draft_value(
                                                    p_uid,
                                                    "asking_price".into(),
                                                    ask,
                                                    0,
                                                    -1,
                                                    2_000_000_000,
                                                );
                                            }
                                            if let Some(st) = primary_status
                                                && st != 6
                                            {
                                                this.live.set_draft_value(
                                                    p_uid,
                                                    "squad_status".into(),
                                                    i32::from(st),
                                                    6,
                                                    0,
                                                    11,
                                                );
                                            }
                                            this.live.apply_notice = Some(format!(
                                                "UID {p_uid} · {} — {}",
                                                this.t(
                                                    "Staged Free Agent Tomorrow (Expiry + £0 Asking Price + Not Needed)",
                                                    "Đã nạp nháp Tự do ngày mai (Hết HĐ + Giá bán £0 + Không cần dùng)"
                                                ),
                                                this.t(
                                                    "Press Ctrl+S to verify & apply.",
                                                    "Nhấn Ctrl+S để kiểm tra & ghi vào FM2013."
                                                )
                                            ));
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-asking-zero")
                                    .xsmall()
                                    .ghost()
                                    .disabled(base_asking.is_none() || base_asking == Some(0))
                                    .label(self.t("Set £0 Asking Price", "Đặt giá bán £0"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(ask) = base_asking {
                                            this.live.set_draft_value(
                                                p_uid,
                                                "asking_price".into(),
                                                ask,
                                                0,
                                                -1,
                                                2_000_000_000,
                                            );
                                            this.live.apply_notice = Some(format!(
                                                "UID {p_uid} · {} — {}",
                                                this.t(
                                                    "Staged Asking Price = £0",
                                                    "Đã nạp nháp Giá bán yêu cầu = £0"
                                                ),
                                                this.t(
                                                    "Press Ctrl+S to apply.",
                                                    "Nhấn Ctrl+S để ghi."
                                                )
                                            ));
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
            .child(property(
                self.t("Current Club", "Câu lạc bộ hiện tại").into(),
                self.live_club_text(player),
                cx,
            ))
            .child(
                self.live_contract_slots(player.editor_values().map(|value| value.contracts()), cx),
            )
    }
}
