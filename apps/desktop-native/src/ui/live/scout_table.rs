//! Live Scout & Wonderkid Finder Table: bounded background index across all observed FM2013
//! players using `Observation::fold_player_projections`, with instant multi-criteria filtering,
//! 1-click presets (Wonderkids, Elite Stars, Expiring Contracts, Top Scorers), and sortable columns.
use super::*;
use managerhub_fm_live::PlayerFields;

const SCOUT_PAGE_SIZE: usize = 40;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum PlayerViewMode {
    #[default]
    Profile,
    ScoutTable,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ScoutPosFilter {
    #[default]
    All,
    Gk,
    Def,
    Dm,
    Mid,
    Am,
    Fwd,
}

impl ScoutPosFilter {
    const ALL: [Self; 7] = [
        Self::All,
        Self::Gk,
        Self::Def,
        Self::Dm,
        Self::Mid,
        Self::Am,
        Self::Fwd,
    ];

    fn matches(self, mask: u16) -> bool {
        match self {
            Self::All => true,
            Self::Gk => mask & (1 << 0) != 0,
            Self::Def => {
                mask & ((1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6)) != 0
            }
            Self::Dm => mask & (1 << 7) != 0,
            Self::Mid => mask & ((1 << 8) | (1 << 9) | (1 << 10)) != 0,
            Self::Am => mask & ((1 << 11) | (1 << 12) | (1 << 13)) != 0,
            Self::Fwd => mask & (1 << 14) != 0,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ScoutSort {
    #[default]
    PaDesc,
    CaDesc,
    AgeAsc,
    ValueDesc,
    GoalsDesc,
    AvgDesc,
    NameAsc,
}

#[derive(Clone)]
pub(super) struct ScoutRow {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) name_lower: String,
    pub(super) club: String,
    pub(super) club_lower: String,
    pub(super) best_pos: String,
    pub(super) pos_mask: u16,
    pub(super) age: Option<u8>,
    pub(super) ca: Option<i16>,
    pub(super) pa: Option<i16>,
    pub(super) value_gbp: Option<i32>,
    pub(super) cond_pct: Option<u8>,
    pub(super) goals: u16,
    pub(super) assists: u16,
    pub(super) avg_x100: Option<u16>,
    pub(super) expiring_within_12m: bool,
}

pub(super) struct ScoutTableState {
    pub(super) filter_input: Entity<InputState>,
    pub(super) pos_filter: ScoutPosFilter,
    pub(super) max_age: Option<u8>,
    pub(super) min_pa: Option<i16>,
    pub(super) min_ca: Option<i16>,
    pub(super) max_value_gbp: Option<i32>,
    pub(super) min_goals: Option<u16>,
    pub(super) expiring_only: bool,
    pub(super) sort: ScoutSort,
    pub(super) offset: usize,
    pub(super) rows: Vec<ScoutRow>,
    pub(super) scanned_generation: Option<u64>,
    pub(super) scanning: bool,
    pub(super) scanned_count: Arc<std::sync::atomic::AtomicUsize>,
    pub(super) total_count: usize,
    pub(super) scan_cancel: Option<Arc<AtomicBool>>,
    pub(super) error: Option<String>,
    pub(super) selected_uids: std::collections::BTreeSet<u32>,
    pub(super) mass_panel_open: bool,
}

impl ScoutTableState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            filter_input: cx.new(|cx| InputState::new(window, cx)),
            pos_filter: ScoutPosFilter::All,
            max_age: None,
            min_pa: None,
            min_ca: None,
            max_value_gbp: None,
            min_goals: None,
            expiring_only: false,
            sort: ScoutSort::PaDesc,
            offset: 0,
            rows: Vec::new(),
            scanned_generation: None,
            scanning: false,
            scanned_count: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            total_count: 0,
            scan_cancel: None,
            error: None,
            selected_uids: std::collections::BTreeSet::new(),
            mass_panel_open: false,
        }
    }

    pub(super) fn cancel_scan(&mut self) {
        if let Some(c) = self.scan_cancel.take() {
            c.store(true, Ordering::Release);
        }
        self.scanning = false;
    }

    pub(super) fn invalidate(&mut self) {
        self.cancel_scan();
        self.rows.clear();
        self.scanned_generation = None;
        self.total_count = 0;
        self.error = None;
        self.offset = 0;
        self.selected_uids.clear();
        self.mass_panel_open = false;
    }

    pub(super) fn clear_filters(&mut self) {
        self.pos_filter = ScoutPosFilter::All;
        self.max_age = None;
        self.min_pa = None;
        self.min_ca = None;
        self.max_value_gbp = None;
        self.min_goals = None;
        self.expiring_only = false;
        self.offset = 0;
    }

    fn matches(&self, row: &ScoutRow, query_lower: &str) -> bool {
        if !query_lower.is_empty()
            && !row.name_lower.contains(query_lower)
            && !row.club_lower.contains(query_lower)
        {
            return false;
        }
        if !self.pos_filter.matches(row.pos_mask) {
            return false;
        }
        if let Some(max_age) = self.max_age
            && row.age.is_none_or(|a| a > max_age)
        {
            return false;
        }
        if let Some(min_pa) = self.min_pa
            && row.pa.is_none_or(|p| p < min_pa)
        {
            return false;
        }
        if let Some(min_ca) = self.min_ca
            && row.ca.is_none_or(|c| c < min_ca)
        {
            return false;
        }
        if let Some(max_val) = self.max_value_gbp
            && row.value_gbp.is_none_or(|v| v > max_val)
        {
            return false;
        }
        if let Some(min_g) = self.min_goals
            && row.goals < min_g
        {
            return false;
        }
        !(self.expiring_only && !row.expiring_within_12m)
    }

    fn filtered_indices(&self, query_lower: &str) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| self.matches(row, query_lower).then_some(i))
            .collect();
        let rows = &self.rows;
        match self.sort {
            ScoutSort::PaDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .pa
                    .cmp(&rows[a].pa)
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::CaDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .ca
                    .cmp(&rows[a].ca)
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::AgeAsc => indices.sort_by(|&a, &b| {
                rows[a]
                    .age
                    .unwrap_or(99)
                    .cmp(&rows[b].age.unwrap_or(99))
                    .then_with(|| rows[b].pa.cmp(&rows[a].pa))
            }),
            ScoutSort::ValueDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .value_gbp
                    .cmp(&rows[a].value_gbp)
                    .then_with(|| rows[b].ca.cmp(&rows[a].ca))
            }),
            ScoutSort::GoalsDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .goals
                    .cmp(&rows[a].goals)
                    .then_with(|| rows[b].assists.cmp(&rows[a].assists))
            }),
            ScoutSort::AvgDesc => indices.sort_by(|&a, &b| {
                rows[b]
                    .avg_x100
                    .cmp(&rows[a].avg_x100)
                    .then_with(|| rows[b].goals.cmp(&rows[a].goals))
            }),
            ScoutSort::NameAsc => {
                indices.sort_by(|&a, &b| rows[a].name_lower.cmp(&rows[b].name_lower))
            }
        }
        indices
    }
}

fn pos_bit(code: &str) -> u16 {
    match code {
        "GK" => 1 << 0,
        "SW" => 1 << 1,
        "DL" => 1 << 2,
        "DC" => 1 << 3,
        "DR" => 1 << 4,
        "WBL" => 1 << 5,
        "WBR" => 1 << 6,
        "DM" => 1 << 7,
        "ML" => 1 << 8,
        "MC" => 1 << 9,
        "MR" => 1 << 10,
        "AML" => 1 << 11,
        "AMC" => 1 << 12,
        "AMR" => 1 << 13,
        "ST" => 1 << 14,
        _ => 0,
    }
}

impl AppView {
    /// Starts or ensures the bounded background Scout index for the active FM2013 generation.
    pub(in crate::ui) fn ensure_scout_index(&mut self, cx: &mut Context<Self>) {
        if self.live.object != LiveObject::Player
            || self.live.player_view_mode != PlayerViewMode::ScoutTable
            || self.live.scout_table.scanning
        {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let generation = obs.ticket().generation();
        if obs.ticket().expired()
            || obs.roster().mode() != ObservationMode::EditorPreview
            || self.live.scout_table.scanned_generation == Some(generation)
        {
            return;
        }
        let mut uids: Vec<u32> = obs.roster().players().iter().map(|p| p.uid()).collect();
        uids.sort_unstable();
        uids.dedup();
        let total = uids.len();
        if total == 0 {
            self.live.scout_table.scanned_generation = Some(generation);
            return;
        }
        self.live.scout_table.cancel_scan();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        self.live.scout_table.scan_cancel = Some(cancel.clone());
        self.live.scout_table.scanned_count = progress.clone();
        self.live.scout_table.total_count = total;
        self.live.scout_table.scanning = true;
        self.live.scout_table.error = None;

        let obs_clone = (**obs).clone();
        let game_date = obs_clone.candidate_game_date();
        let cutoff = game_date
            .checked_add_months(chrono::Months::new(12))
            .unwrap_or(game_date);

        cx.spawn(async move |this, cx| {
            let cancel_bg = cancel.clone();
            let result = cx
                .background_spawn(async move {
                    let fields = PlayerFields::BIOGRAPHY
                        .with(PlayerFields::ABILITY)
                        .with(PlayerFields::RATINGS)
                        .with(PlayerFields::CONTRACTS)
                        .with(PlayerFields::COMPETITIVE);
                    let roster = obs_clone.roster();
                    obs_clone.fold_player_projections(
                        &uids,
                        fields,
                        Vec::with_capacity(total),
                        &cancel_bg,
                        |acc, proj| {
                            for p in proj.rows() {
                                let ev = p.editor_values();
                                let ability = ev.and_then(|e| e.ability());
                                let dyn_info = ev.and_then(|e| e.dynamic());
                                let age = ev
                                    .and_then(|e| e.calendar_age(game_date))
                                    .and_then(|a| u8::try_from(a).ok());
                                let mut best_pos = "—".to_owned();
                                let mut best_val = 0u8;
                                let mut pos_mask = 0u16;
                                if let Some(fam) = roster.familiarity_for(p) {
                                    for (def, v) in fam {
                                        if v >= 15 {
                                            pos_mask |= pos_bit(def.native_code());
                                        }
                                        if v > best_val {
                                            best_val = v;
                                            best_pos = def.native_code().to_owned();
                                        }
                                    }
                                    if pos_mask == 0 && best_val > 0 {
                                        pos_mask |= pos_bit(&best_pos);
                                    }
                                }
                                let club = p
                                    .club()
                                    .map(|c| c.club().name().to_owned())
                                    .unwrap_or_default();
                                let expiring_within_12m = p.club().is_none()
                                    || ev
                                        .and_then(|e| match e.contracts() {
                                            ContractObservation::Observed(rows) => rows
                                                .first()
                                                .and_then(|c| c.expiry_date())
                                                .filter(|d| !contract_date_is_unset(*d)),
                                            _ => None,
                                        })
                                        .is_some_and(|d| d <= cutoff);
                                let comp = p.season_stats().and_then(|s| s.competitive);
                                let avg_x100 = comp
                                    .and_then(|c| c.average_rating())
                                    .map(|r| (r * 100.0).round().clamp(0.0, 1000.0) as u16);
                                let name = p.name().to_owned();
                                acc.push(ScoutRow {
                                    uid: p.uid(),
                                    name_lower: name.to_lowercase(),
                                    name,
                                    club_lower: club.to_lowercase(),
                                    club,
                                    best_pos,
                                    pos_mask,
                                    age,
                                    ca: ability.map(|a| a.current_ability),
                                    pa: ability.map(|a| a.potential_ability),
                                    value_gbp: dyn_info.map(|d| d.market_value_gbp),
                                    cond_pct: dyn_info
                                        .map(|d| (d.condition_x100.clamp(0, 10_000) / 100) as u8),
                                    goals: comp.map_or(0, |c| c.goals),
                                    assists: comp.map_or(0, |c| c.assists),
                                    avg_x100,
                                    expiring_within_12m,
                                });
                            }
                            progress.fetch_add(proj.rows().len(), Ordering::Relaxed);
                            Ok(())
                        },
                    )
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                this.live.scout_table.scanning = false;
                this.live.scout_table.scan_cancel = None;
                match result {
                    Ok(rows) => {
                        this.live.scout_table.rows = rows;
                        this.live.scout_table.scanned_generation = Some(generation);
                        this.live.scout_table.offset = 0;
                    }
                    Err(failure) => {
                        this.live.scout_table.error =
                            Some(this.live_error(failure.error).to_owned());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn live_scout_table_view(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let st = &self.live.scout_table;
        let query = st.filter_input.read(cx).value().trim().to_lowercase();
        let filtered = st.filtered_indices(&query);
        let total_matches = filtered.len();
        let offset = st
            .offset
            .min(total_matches.saturating_sub(1) / SCOUT_PAGE_SIZE * SCOUT_PAGE_SIZE);
        let end = (offset + SCOUT_PAGE_SIZE).min(total_matches);

        let fmt_money = |gbp: Option<i32>| -> String {
            let Some(v) = gbp else {
                return "—".to_owned();
            };
            if v >= 1_000_000 {
                format!("£{:.1}M", f64::from(v) / 1_000_000.0)
            } else if v >= 1_000 {
                format!("£{}K", v / 1_000)
            } else {
                format!("£{v}")
            }
        };

        // 1. Preset Strip (Wonderkids, Elite Stars, Expiring/Free, Top Scorers, Reset)
        let preset_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("scout-preset-wonderkids")
                            .xsmall()
                            .icon(IconName::Star)
                            .label(self.t("Wonderkids (U21 · PA≥155)", "Thần đồng (U21 · PA≥155)"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.max_age = Some(21);
                                this.live.scout_table.min_pa = Some(155);
                                this.live.scout_table.sort = ScoutSort::PaDesc;
                                cx.notify();
                            }))
                            .outline(),
                    )
                    .child(
                        Button::new("scout-preset-elite")
                            .xsmall()
                            .label(self.t("World Class (CA≥160)", "Đẳng cấp (CA≥160)"))
                            .outline()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.min_ca = Some(160);
                                this.live.scout_table.sort = ScoutSort::CaDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-expiring")
                            .xsmall()
                            .label(self.t("Expiring / Free (≤12m)", "Sắp hết HĐ / Tự do"))
                            .outline()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.expiring_only = true;
                                this.live.scout_table.sort = ScoutSort::PaDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-scorers")
                            .xsmall()
                            .label(self.t("Top Scorers (G≥3)", "Vua phá lưới (B≥3)"))
                            .outline()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.min_goals = Some(3);
                                this.live.scout_table.sort = ScoutSort::GoalsDesc;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("scout-preset-reset")
                            .xsmall()
                            .ghost()
                            .label(self.t("Reset filters", "Đặt lại lọc"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.live.scout_table.clear_filters();
                                this.live.scout_table.filter_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if st.scanning {
                                format!(
                                    "{} {}/{}…",
                                    self.t("Indexing live players", "Đang lập chỉ mục"),
                                    st.scanned_count.load(Ordering::Relaxed),
                                    st.total_count
                                )
                            } else {
                                format!(
                                    "{total_matches} / {} {}",
                                    st.rows.len(),
                                    self.t("players", "cầu thủ")
                                )
                            }),
                    )
                    .when(st.scanning, |bar| {
                        bar.child(
                            Button::new("scout-cancel-scan")
                                .xsmall()
                                .ghost()
                                .label(self.t("Cancel", "Hủy"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.cancel_scan();
                                    cx.notify();
                                })),
                        )
                    })
                    .when(!st.scanning && st.rows.is_empty(), |bar| {
                        bar.child(
                            Button::new("scout-rescan")
                                .xsmall()
                                .primary()
                                .icon(IconName::RefreshCw)
                                .label(self.t("Scan All Players", "Quét toàn bộ cầu thủ"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.scout_table.scanned_generation = None;
                                    this.ensure_scout_index(cx);
                                    cx.notify();
                                })),
                        )
                    }),
            );

        // 2. Interactive Multi-Criteria Filter Strip
        let pos_label = |p: ScoutPosFilter| match p {
            ScoutPosFilter::All => self.t("All", "Tất cả"),
            ScoutPosFilter::Gk => "GK",
            ScoutPosFilter::Def => "DEF",
            ScoutPosFilter::Dm => "DM",
            ScoutPosFilter::Mid => "MID",
            ScoutPosFilter::Am => "AM",
            ScoutPosFilter::Fwd => "ST",
        };
        let filter_bar =
            div()
                .p_2()
                .rounded(px(8.))
                .bg(cx.theme().sidebar)
                .border_1()
                .border_color(cx.theme().border.opacity(0.75))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(210.))
                        .child(Input::new(&st.filter_input).small()),
                )
                .child(div().flex().items_center().gap(px(2.)).children(
                    ScoutPosFilter::ALL.into_iter().enumerate().map(|(i, p)| {
                        let active = st.pos_filter == p;
                        let btn = Button::new(("scout-pos", i))
                            .xsmall()
                            .label(pos_label(p))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.scout_table.pos_filter = p;
                                this.live.scout_table.offset = 0;
                                cx.notify();
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    }),
                ))
                .child(
                    div().flex().items_center().gap(px(2.)).children(
                        [
                            (None, self.t("Any Age", "Mọi tuổi")),
                            (Some(19u8), "≤19"),
                            (Some(21), "≤21"),
                            (Some(24), "≤24"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (val, lbl))| {
                            let active = st.max_age == val;
                            let btn = Button::new(("scout-age", i)).xsmall().label(lbl).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.max_age = val;
                                    this.live.scout_table.offset = 0;
                                    cx.notify();
                                }),
                            );
                            if active { btn.primary() } else { btn.ghost() }
                        }),
                    ),
                )
                .child(
                    div().flex().items_center().gap(px(2.)).children(
                        [
                            (None, self.t("Any PA", "Mọi PA")),
                            (Some(140i16), "PA≥140"),
                            (Some(155), "PA≥155"),
                            (Some(170), "PA≥170"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (val, lbl))| {
                            let active = st.min_pa == val;
                            let btn = Button::new(("scout-pa", i)).xsmall().label(lbl).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.min_pa = val;
                                    this.live.scout_table.offset = 0;
                                    cx.notify();
                                }),
                            );
                            if active { btn.primary() } else { btn.ghost() }
                        }),
                    ),
                )
                .child(
                    div().flex().items_center().gap(px(2.)).children(
                        [
                            (None, self.t("Any £", "Mọi giá")),
                            (Some(1_000_000i32), "≤£1M"),
                            (Some(5_000_000), "≤£5M"),
                            (Some(20_000_000), "≤£20M"),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (val, lbl))| {
                            let active = st.max_value_gbp == val;
                            let btn = Button::new(("scout-val", i)).xsmall().label(lbl).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.max_value_gbp = val;
                                    this.live.scout_table.offset = 0;
                                    cx.notify();
                                }),
                            );
                            if active { btn.primary() } else { btn.ghost() }
                        }),
                    ),
                );

        // 3. Sortable Table Header
        let sort_btn = |id: &'static str,
                        label: &'static str,
                        sort: ScoutSort,
                        w: Option<Pixels>,
                        right: bool,
                        cx: &mut Context<Self>| {
            let active = st.sort == sort;
            let text = if active {
                format!("{label} ↓")
            } else {
                label.to_owned()
            };
            let mut el = div()
                .id(id)
                .cursor_pointer()
                .text_xs()
                .font_weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(if active {
                    cx.theme().primary
                } else {
                    cx.theme().muted_foreground
                })
                .hover(|s| s.text_color(cx.theme().foreground))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.live.scout_table.sort = sort;
                    this.live.scout_table.offset = 0;
                    cx.notify();
                }))
                .child(text);
            if let Some(width) = w {
                el = el.w(width).flex_none();
            } else {
                el = el.flex_1().min_w(px(140.));
            }
            if right {
                el = el.text_right();
            }
            el
        };

        let is_editor = observation.roster().mode() == ObservationMode::EditorPreview;
        let page_uids: Vec<u32> = filtered[offset..end]
            .iter()
            .map(|&i| st.rows[i].uid)
            .collect();
        let filtered_top_uids: Vec<u32> = filtered
            .iter()
            .take(super::mass_live::MAX_MASS_EDIT_PLAYERS)
            .map(|&i| st.rows[i].uid)
            .collect();
        let sel_count = st.selected_uids.len();
        let mass_bar = is_editor.then(|| {
            let page_toggle = page_uids.clone();
            let top_sel = filtered_top_uids.clone();
            let mass_open = st.mass_panel_open;
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("scout-select-page")
                                .xsmall()
                                .outline()
                                .disabled(page_uids.is_empty())
                                .label(self.t("Select Page", "Chọn trang này"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    for &u in &page_toggle {
                                        if this.live.scout_table.selected_uids.len()
                                            < super::mass_live::MAX_MASS_EDIT_PLAYERS
                                        {
                                            this.live.scout_table.selected_uids.insert(u);
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("scout-select-top100")
                                .xsmall()
                                .outline()
                                .disabled(filtered_top_uids.is_empty())
                                .label(format!(
                                    "{} ({})",
                                    self.t("Select Filtered", "Chọn kết quả lọc"),
                                    filtered_top_uids.len()
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.selected_uids =
                                        top_sel.iter().copied().collect();
                                    cx.notify();
                                })),
                        )
                        .when(sel_count > 0, |row| {
                            row.child(
                                Button::new("scout-clear-sel")
                                    .xsmall()
                                    .ghost()
                                    .label(format!("{} ({sel_count})", self.t("Clear", "Bỏ chọn")))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.scout_table.selected_uids.clear();
                                        this.live.scout_table.mass_panel_open = false;
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .when(sel_count > 0, |bar| {
                    bar.child({
                        let btn = Button::new("scout-toggle-mass-drawer")
                            .xsmall()
                            .label(format!(
                                "{} ({sel_count})",
                                if mass_open {
                                    self.t("Hide Mass Edit", "Đóng Sửa hàng loạt")
                                } else {
                                    self.t("Mass Edit Selected", "Sửa hàng loạt")
                                }
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.scout_table.mass_panel_open =
                                    !this.live.scout_table.mass_panel_open;
                                cx.notify();
                            }));
                        if mass_open {
                            btn.outline()
                        } else {
                            btn.primary()
                        }
                    })
                })
        });

        let header = div()
            .px_3()
            .py(px(6.))
            .border_b_1()
            .border_color(cx.theme().border)
            .flex()
            .items_center()
            .gap_2()
            .when(is_editor, |r| r.child(div().w(px(24.)).flex_none()))
            .child(sort_btn(
                "sort-name",
                self.t("Player", "Cầu thủ"),
                ScoutSort::NameAsc,
                None,
                false,
                cx,
            ))
            .child(
                div()
                    .w(px(44.))
                    .flex_none()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Pos", "VT")),
            )
            .child(sort_btn(
                "sort-age",
                self.t("Age", "Tuổi"),
                ScoutSort::AgeAsc,
                Some(px(44.)),
                true,
                cx,
            ))
            .child(
                div()
                    .w(px(130.))
                    .flex_none()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Club", "CLB")),
            )
            .child(sort_btn(
                "sort-ca",
                "CA",
                ScoutSort::CaDesc,
                Some(px(44.)),
                true,
                cx,
            ))
            .child(sort_btn(
                "sort-pa",
                "PA",
                ScoutSort::PaDesc,
                Some(px(48.)),
                true,
                cx,
            ))
            .child(sort_btn(
                "sort-val",
                self.t("Value", "Giá"),
                ScoutSort::ValueDesc,
                Some(px(68.)),
                true,
                cx,
            ))
            .child(
                div()
                    .w(px(50.))
                    .flex_none()
                    .text_right()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t("Cond", "TL")),
            )
            .child(sort_btn(
                "sort-goals",
                self.t("G/A", "B/KT"),
                ScoutSort::GoalsDesc,
                Some(px(56.)),
                true,
                cx,
            ))
            .child(sort_btn(
                "sort-avg",
                self.t("Avg", "ĐTB"),
                ScoutSort::AvgDesc,
                Some(px(48.)),
                true,
                cx,
            ));

        let mut body = div()
            .id(("scout-table-body", offset))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        if let Some(err) = &st.error {
            body = body.child(
                div()
                    .p_4()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(err.clone()),
            );
        } else if st.scanning && st.rows.is_empty() {
            body = body.child(
                div()
                    .p_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Scanning live FM2013 player database (CA, PA, Age, Value, Season Stats)… takes ~1–2 seconds once per session.",
                        "Đang quét cơ sở dữ liệu cầu thủ FM2013 (CA, PA, Tuổi, Giá trị, Thống kê mùa)… chỉ mất ~1–2 giây một lần duy nhất.",
                    )),
            );
        } else if filtered.is_empty() {
            body = body.child(
                div()
                    .p_6()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "No players match the current filters. Try loosening PA, Age, or Value.",
                        "Không có cầu thủ nào khớp bộ lọc hiện tại. Hãy nới điều kiện PA, Tuổi hoặc Giá trị.",
                    )),
            );
        } else {
            for (vis_idx, &row_idx) in filtered[offset..end].iter().enumerate() {
                let row = &st.rows[row_idx];
                let uid = row.uid;
                let checked = st.selected_uids.contains(&uid);
                let row_bg = if checked {
                    cx.theme()
                        .primary
                        .opacity(if self.dark { 0.12 } else { 0.08 })
                } else if vis_idx % 2 == 1 {
                    cx.theme().muted.opacity(0.32)
                } else {
                    Hsla::transparent_black()
                };
                let pa_highlight = row.pa.is_some_and(|p| p >= 160);
                body = body.child(
                    div()
                        .id(("scout-row", uid as usize))
                        .px_3()
                        .py(px(5.))
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.4))
                        .hover(|s| s.bg(cx.theme().accent))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.open_player(uid);
                            this.live.player_view_mode = PlayerViewMode::Profile;
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .when(is_editor, |r| {
                            r.child(
                                div().w(px(24.)).flex_none().child(
                                    Button::new(("scout-chk", uid as usize))
                                        .xsmall()
                                        .ghost()
                                        .label(if checked { "☑" } else { "☐" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.live.scout_table.selected_uids.remove(&uid)
                                                && this.live.scout_table.selected_uids.len()
                                                    < super::mass_live::MAX_MASS_EDIT_PLAYERS
                                            {
                                                this.live.scout_table.selected_uids.insert(uid);
                                            }
                                            cx.stop_propagation();
                                            cx.notify();
                                        })),
                                ),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(140.))
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(row.name.clone()),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().primary)
                                .child(row.best_pos.clone()),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(row.age.map_or_else(|| "—".to_owned(), |a| a.to_string())),
                        )
                        .child(
                            div()
                                .w(px(130.))
                                .flex_none()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(if row.club.is_empty() {
                                    self.t("Free Agent", "Tự do").to_owned()
                                } else {
                                    row.club.clone()
                                }),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(row.ca.map_or_else(|| "—".to_owned(), |c| c.to_string())),
                        )
                        .child(
                            div()
                                .w(px(48.))
                                .flex_none()
                                .text_right()
                                .font_weight(if pa_highlight {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .text_color(if pa_highlight {
                                    cx.theme().primary
                                } else {
                                    cx.theme().foreground
                                })
                                .child(row.pa.map_or_else(|| "—".to_owned(), |p| p.to_string())),
                        )
                        .child(
                            div()
                                .w(px(68.))
                                .flex_none()
                                .text_right()
                                .text_color(cx.theme().muted_foreground)
                                .child(fmt_money(row.value_gbp)),
                        )
                        .child(
                            div()
                                .w(px(50.))
                                .flex_none()
                                .text_right()
                                .text_color(match row.cond_pct {
                                    Some(c) if c >= 90 => cx.theme().primary,
                                    Some(c) if c < 75 => cx.theme().danger,
                                    _ => cx.theme().muted_foreground,
                                })
                                .child(
                                    row.cond_pct
                                        .map_or_else(|| "—".to_owned(), |c| format!("{c}%")),
                                ),
                        )
                        .child(
                            div()
                                .w(px(56.))
                                .flex_none()
                                .text_right()
                                .text_color(if row.goals > 0 || row.assists > 0 {
                                    cx.theme().primary
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .child(format!("{}/{}", row.goals, row.assists)),
                        )
                        .child(
                            div()
                                .w(px(48.))
                                .flex_none()
                                .text_right()
                                .font_weight(FontWeight::MEDIUM)
                                .child(row.avg_x100.map_or_else(
                                    || "—".to_owned(),
                                    |v| format!("{:.2}", f64::from(v) / 100.0),
                                )),
                        ),
                );
            }
        }

        let pager = (total_matches > SCOUT_PAGE_SIZE).then(|| {
            div()
                .px_3()
                .py(px(6.))
                .border_t_1()
                .border_color(cx.theme().border)
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{}–{end} / {total_matches}", offset + 1)),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            Button::new("scout-prev")
                                .xsmall()
                                .outline()
                                .label(self.t("Prev", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.offset =
                                        offset.saturating_sub(SCOUT_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("scout-next")
                                .xsmall()
                                .outline()
                                .label(self.t("Next", "Sau"))
                                .disabled(end >= total_matches)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.scout_table.offset = end;
                                    cx.notify();
                                })),
                        ),
                )
        });

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(preset_bar)
            .child(filter_bar)
            .when_some(mass_bar, |root, bar| root.child(bar))
            .when_some(self.live_mass_edit_drawer(cx), |root, drawer| {
                root.child(drawer)
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(10.))
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.75))
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(body)
                    .when_some(pager, |card, p| card.child(p)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{ScoutPosFilter, pos_bit};

    #[test]
    fn scout_pos_filter_groups_map_all_fifteen_native_codes() {
        assert!(ScoutPosFilter::Gk.matches(pos_bit("GK")));
        assert!(!ScoutPosFilter::Gk.matches(pos_bit("ST")));
        assert!(ScoutPosFilter::Def.matches(pos_bit("DC")));
        assert!(ScoutPosFilter::Def.matches(pos_bit("WBL")));
        assert!(ScoutPosFilter::Dm.matches(pos_bit("DM")));
        assert!(ScoutPosFilter::Mid.matches(pos_bit("MC")));
        assert!(ScoutPosFilter::Am.matches(pos_bit("AMC")));
        assert!(ScoutPosFilter::Fwd.matches(pos_bit("ST")));
        assert!(ScoutPosFilter::All.matches(0));
    }
}
