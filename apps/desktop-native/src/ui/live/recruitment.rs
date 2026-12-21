use super::*;
use managerhub_domain::roles::{self, DutyScorer, RoleTarget};
use managerhub_domain::squad::{self, Formation};
use managerhub_fm_live::{
    PlayerBatchCoverage, PlayerBatchFailure, PlayerFields, RosterObservation,
};
use std::{
    cmp::Ordering as Sort,
    collections::{BTreeMap, BTreeSet},
    sync::atomic::AtomicUsize,
};

const SHORTLIST_SIZE: usize = 25;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ClubFilter {
    #[default]
    Any,
    Known,
    Outside(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct RoleBrief {
    source: u32,
    position: &'static str,
    role: &'static str,
    duty: &'static str,
    minimum: u8,
}

impl RoleBrief {
    pub(super) fn new(source: u32, selected: &analysis::ConcreteRoleEval) -> Option<Self> {
        let role = roles::role_choices().find(|r| r.id == selected.role_id)?;
        let duty = role
            .duties
            .iter()
            .find(|d| d.as_str() == selected.duty.as_str())?;
        RoleTarget::new(selected.position, role.id, duty)?;
        Some(Self {
            source,
            position: selected.position,
            role: role.id,
            duty: duty.as_str(),
            minimum: 15,
        })
    }

    fn target(self) -> Option<RoleTarget> {
        RoleTarget::new(self.position, self.role, self.duty)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct RecruitmentRequest {
    slot: usize,
    brief: Option<RoleBrief>,
    filter: ClubFilter,
}

#[derive(Default)]
pub(super) struct RecruitmentControls {
    draft: RecruitmentRequest,
    saved: Option<(ObservationTicket, RecruitmentRequest, RecruitmentResult)>,
    pub(super) request: Option<RecruitmentRequest>,
}

impl RecruitmentControls {
    fn saved_for(&self, ticket: &ObservationTicket) -> Option<&RecruitmentResult> {
        let (source, request, result) = self.saved.as_ref()?;
        (source == ticket && !ticket.expired() && self.draft == *request && self.request.is_none())
            .then_some(result)
    }

    pub(super) fn has_return_path(&self, ticket: &ObservationTicket, uid: u32) -> bool {
        self.saved_for(ticket)
            .is_some_and(|result| result.shortlist.iter().any(|r| r.uid == uid))
    }

    pub(super) fn select_brief(&mut self, brief: RoleBrief) {
        self.saved = None;
        self.draft = RecruitmentRequest {
            brief: Some(brief),
            ..Default::default()
        };
        self.request = None;
    }
}

#[derive(Default)]
pub(super) struct RecruitmentProgress {
    pub(super) requested: AtomicUsize,
    pub(super) processed: AtomicUsize,
}

#[derive(Default)]
pub(super) struct RecruitmentResult {
    coverage: PlayerBatchCoverage,
    unavailable: usize,
    unverified_club: usize,
    filtered: usize,
    ineligible: usize,
    scored: usize,
    shortlist: Vec<RecruitmentRow>,
}

struct RecruitmentRow {
    uid: u32,
    fit: squad::Candidate,
    familiarity: Option<u8>,
    club: Option<String>,
}

fn compare(a: &RecruitmentRow, b: &RecruitmentRow) -> Sort {
    b.fit
        .score
        .cmp(&a.fit.score)
        .then_with(|| b.fit.coverage.total_cmp(&a.fit.coverage))
        .then_with(|| a.uid.cmp(&b.uid))
}

fn retain(shortlist: &mut Vec<RecruitmentRow>, candidate: RecruitmentRow) {
    let index = shortlist.partition_point(|row| compare(row, &candidate).is_lt());
    if index < SHORTLIST_SIZE {
        shortlist.insert(index, candidate);
        shortlist.truncate(SHORTLIST_SIZE);
    }
}

fn verified_club<'a>(
    roster: &'a RosterObservation,
    player: &CandidatePlayer,
) -> Option<&'a ObservedClub> {
    let club = roster.clubs().club(player.club()?.club().uid())?;
    club.player_uids().binary_search(&player.uid()).ok()?;
    Some(club)
}

impl RecruitmentResult {
    pub(super) fn availability(&self) -> (usize, usize) {
        let processed = self.coverage.processed;
        (processed.saturating_sub(self.unavailable), processed)
    }

    fn score_role(
        &mut self,
        brief: RoleBrief,
        scorer: &DutyScorer,
        roster: &RosterObservation,
        player: &CandidatePlayer,
    ) {
        let uid = player.uid();
        if uid == brief.source {
            return;
        }
        let Some(familiarity) = roster
            .familiarity_for(player)
            .and_then(|mut rows| rows.find(|(pos, _)| pos.native_code() == brief.position))
            .map(|(_, rating)| rating)
            .filter(|value| (1..=20).contains(value))
        else {
            self.unavailable += 1;
            return;
        };
        if familiarity < brief.minimum {
            self.ineligible += 1;
            return;
        }
        // Iterate the fixed live profile in place instead of allocating a map per player.
        let fit = scorer.fit(|key| {
            roster
                .ratings_for(player)?
                .find_map(|(attr, value)| (analysis::model_key(attr.key()) == key).then_some(value))
        });
        // All shortlisted players must be ranked on the same full set of demands.
        let Some(score) = fit.score.filter(|_| fit.coverage == 1.0) else {
            self.unavailable += 1;
            return;
        };
        self.scored += 1;
        if self.shortlist.len() == SHORTLIST_SIZE
            && self.shortlist.last().is_some_and(|r| score < r.fit.score)
        {
            return;
        }
        retain(
            &mut self.shortlist,
            RecruitmentRow {
                uid,
                fit: squad::Candidate {
                    player_id: uid.to_string(),
                    name: player.name().to_owned(),
                    score,
                    coverage: fit.coverage,
                },
                familiarity: Some(familiarity),
                club: verified_club(roster, player).map(|club| club.club().name().to_owned()),
            },
        );
    }

    fn score(&mut self, slot: &squad::Slot, roster: &RosterObservation, player: &CandidatePlayer) {
        let Some(familiarity) = roster.familiarity_for(player) else {
            self.unavailable += 1;
            return;
        };
        let mut known = false;
        let positions: BTreeSet<_> = familiarity
            .inspect(|(_, score)| known |= (1..=20).contains(score))
            .filter(|(_, score)| *score >= 15)
            .filter_map(|(pos, _)| club_modules::native_pos_to_exact_squad_slot(pos.native_code()))
            .collect();
        if !known {
            self.unavailable += 1;
            return;
        }
        if !positions.contains(slot.position.as_str()) {
            self.ineligible += 1;
            return;
        }
        let Some(ratings) = roster.ratings_for(player) else {
            self.unavailable += 1;
            return;
        };
        let attrs: BTreeMap<_, _> = ratings
            .filter(|(_, v)| (1..=20).contains(v))
            .map(|(attr, value)| (attr.key(), value))
            .collect();
        let uid = player.uid();
        let Some(fit) = squad::candidate(slot, uid.to_string(), player.name(), &positions, |key| {
            attrs.get(key).copied()
        }) else {
            self.unavailable += 1;
            return;
        };
        self.scored += 1;
        if self
            .shortlist
            .last()
            .is_none_or(|row| self.shortlist.len() < SHORTLIST_SIZE || fit.score >= row.fit.score)
        {
            let club = verified_club(roster, player).map(|club| club.club().name().to_owned());
            retain(
                &mut self.shortlist,
                RecruitmentRow {
                    uid,
                    fit,
                    club,
                    familiarity: None,
                },
            );
        }
    }
}

pub(super) fn read_recruitment(
    observation: &Observation,
    request: RecruitmentRequest,
    progress: &RecruitmentProgress,
    cancel: &AtomicBool,
) -> Result<RecruitmentResult, PlayerBatchFailure> {
    let roster = observation.roster();
    let fail = |error, requested| PlayerBatchFailure {
        error,
        coverage: PlayerBatchCoverage {
            requested,
            processed: 0,
            rejected: 0,
        },
    };
    if roster.mode() != ObservationMode::EditorPreview {
        return Err(fail(LiveError::AccessDenied, 0));
    }
    let slot = squad::slots(Formation::FourThreeThree)
        .get(request.slot)
        .ok_or_else(|| fail(LiveError::MemoryUnavailable, 0))?;
    let role = if let Some(brief) = request.brief {
        let scorer = brief
            .target()
            .filter(|_| roster.player(brief.source).is_some())
            .and_then(|target| DutyScorer::new("FM2013", &target))
            .ok_or_else(|| fail(LiveError::MemoryUnavailable, 0))?;
        Some((brief, scorer))
    } else {
        None
    };
    let mut initial = RecruitmentResult::default();
    let mut uids = Vec::with_capacity(roster.players().len());
    for player in roster.players() {
        if cancel.load(Ordering::Acquire) {
            return Err(fail(LiveError::Cancelled, uids.len()));
        }
        if request
            .brief
            .is_some_and(|brief| player.uid() == brief.source)
        {
            continue;
        }
        let eligible = match request.filter {
            ClubFilter::Any => true,
            ClubFilter::Known | ClubFilter::Outside(_) => match verified_club(roster, player) {
                Some(club) => request.filter != ClubFilter::Outside(club.club().uid()),
                None => {
                    initial.unverified_club += 1;
                    continue;
                }
            },
        };
        if eligible {
            uids.push(player.uid());
        } else {
            initial.filtered += 1;
        }
    }
    progress.requested.store(uids.len(), Ordering::Relaxed);
    let mut result = observation.fold_player_projections(
        &uids,
        PlayerFields::RATINGS,
        initial,
        cancel,
        |acc, batch| {
            for player in batch.rows() {
                if cancel.load(Ordering::Acquire) {
                    return Err(LiveError::Cancelled);
                }
                if let Some((brief, scorer)) = &role {
                    acc.score_role(*brief, scorer, roster, player);
                } else {
                    acc.score(slot, roster, player);
                }
            }
            progress
                .processed
                .fetch_add(batch.rows().len(), Ordering::Relaxed);
            Ok(())
        },
    )?;
    result.coverage = PlayerBatchCoverage {
        requested: uids.len(),
        processed: uids.len(),
        rejected: 0,
    };
    Ok(result)
}

impl AppView {
    fn replacement_panel(
        &self,
        observation: &Observation,
        brief: RoleBrief,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(16.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar);
        let Some(source) = observation.roster().player(brief.source) else {
            return card.child(self.t("Source player unavailable.", "Không tìm thấy cầu thủ gốc."));
        };
        let Some(target) = brief.target() else {
            return card.child(self.t("Role unavailable.", "Vai trò không khả dụng."));
        };
        card = card.child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
            "{} · {} · UID {}", self.t("Replacing", "Tìm người thay"), source.name(), brief.source,
        )))
        .child(div().text_sm().text_color(cx.theme().primary)
            .child(self.recruitment_role_label(&target)))
        .child(div().text_xs().child(self.t(
            "The source player is excluded. Only full duty data qualifies. Fees and transfer availability are unknown.",
            "Loại cầu thủ gốc. Chỉ xếp hạng khi đủ chỉ số cho nhiệm vụ. Phí và khả năng chuyển nhượng chưa được xác minh.",
        )));
        let mut duties = div().flex().flex_wrap().items_center().gap_1();
        if let Some(role) = roles::role_choices().find(|r| r.id == brief.role) {
            for (i, duty) in role.duties.iter().enumerate() {
                let next = RoleBrief {
                    duty: duty.as_str(),
                    ..brief
                };
                if next.target().is_none() {
                    continue;
                }
                let button = Button::new(("replacement-duty", i))
                    .small()
                    .label(self.recruitment_duty_label(duty))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.live.recruitment.draft.brief == Some(brief) && next != brief {
                            this.live.recruitment.draft.brief = Some(next);
                            this.live.recruitment.request = None;
                            cx.notify();
                        }
                    }));
                duties = duties.child(if next == brief {
                    button.primary()
                } else {
                    button.ghost()
                });
            }
        }
        card.child(duties)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .child(self.t("Minimum familiarity", "Độ quen vị trí tối thiểu")),
                    )
                    .children([10, 15, 18].into_iter().enumerate().map(|(i, minimum)| {
                        let button = Button::new(("replacement-minimum", i))
                            .small()
                            .label(format!("{minimum}/20"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.live.recruitment.draft.brief == Some(brief)
                                    && minimum != brief.minimum
                                {
                                    this.live.recruitment.draft.brief =
                                        Some(RoleBrief { minimum, ..brief });
                                    this.live.recruitment.request = None;
                                    cx.notify();
                                }
                            }));
                        if brief.minimum == minimum {
                            button.primary()
                        } else {
                            button.ghost()
                        }
                    })),
            )
            .child(
                Button::new("replacement-clear")
                    .small()
                    .outline()
                    .label(self.t("Switch to 4-3-3 slots", "Chuyển sang sơ đồ 4-3-3"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.live.recruitment = RecruitmentControls::default();
                        cx.notify();
                    })),
            )
    }

    fn open_recruitment_comparison(
        &mut self,
        ticket: &ObservationTicket,
        expected: RecruitmentRequest,
        uid: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(brief) = expected.brief else { return };
        let Some(target) = brief.target() else { return };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if self.busy
            || ticket.expired()
            || obs.ticket() != ticket
            || self.live.object != LiveObject::Recruitment
            || self.live.recruitment.draft != expected
            || !self
                .live
                .queries
                .recruitment_result
                .as_ref()
                .filter(|_| self.live.recruitment.request == Some(expected))
                .or_else(|| self.live.recruitment.saved_for(ticket))
                .is_some_and(|r| r.shortlist.iter().any(|row| row.uid == uid))
            || uid == brief.source
            || obs.roster().player(uid).is_none()
        {
            return;
        }
        if self
            .live
            .analysis
            .pin_compare(analysis::analysis_key(obs), obs.roster(), brief.source)
        {
            if let Some(result) = self.live.queries.recruitment_result.take() {
                self.live.recruitment.saved = Some((ticket.clone(), expected, result));
            }
            self.live.recruitment.request = None;
            self.live.open_player(uid);
            self.live.analysis.focus_recruit(uid, target);
            self.live.tab = LiveTab::Compare;
            cx.notify();
        }
    }

    pub(super) fn live_recruitment(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let viewport = div()
            .id("live-recruitment")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .pb_4();
        let mut panel = div().flex().flex_col().gap_2();
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return viewport.child(self.t(
                "Verified ratings for recruitment require Editor Preview.",
                "Cần chế độ Xem trước Editor để dùng chỉ số xác minh cho tuyển trạch.",
            ));
        }
        let controls = &self.live.recruitment;
        let ticket = observation.ticket().clone();
        let draft = controls.draft;
        let roster = observation.roster();
        let excluded_club = draft
            .brief
            .and_then(|brief| roster.player(brief.source))
            .and_then(|p| verified_club(roster, p))
            .map(|club| club.club().uid())
            .or(self.live.club_selected);
        let stale_filter =
            matches!(draft.filter, ClubFilter::Outside(uid) if Some(uid) != excluded_club);
        if stale_filter {
            panel = panel.child(div().text_sm().child(self.t(
                "The selected club changed. Choose a club filter before ranking again.",
                "CLB đang chọn đã thay đổi. Hãy chọn lại bộ lọc CLB trước khi xếp hạng.",
            )));
        }
        if let Some(brief) = draft.brief {
            panel = panel.child(self.replacement_panel(observation, brief, cx));
        } else {
            panel = panel.child(div().text_sm().child(self.t(
                "Role fit across the observed index. The shortlist covers eligible players with available ratings. Fees and availability require separate verification.",
                "Độ hợp vai trò trên chỉ mục đã quan sát. Danh sách gồm cầu thủ đủ vị trí và có chỉ số khả dụng. Phí và tình trạng chuyển nhượng cần xác minh riêng.",
            )))
            .child(div().flex().flex_wrap().gap_1().children(
                squad::slots(Formation::FourThreeThree).iter().enumerate().map(|(idx, slot)| {
                    let button = Button::new(("live-recruitment-slot", idx)).small().label(slot.label().to_owned())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.live.recruitment.draft.slot = idx;
                            this.live.recruitment.request = None;
                            cx.notify();
                        }));
                    if idx == controls.draft.slot { button.primary() } else { button.ghost() }
                }),
            ));
        }
        panel = panel.child(div().flex().flex_wrap().gap_1().children([
                Some((ClubFilter::Any, self.t("All observed", "Tất cả đã quan sát").to_owned())),
                Some((ClubFilter::Known, self.t("Verified club link", "CLB đã xác minh").to_owned())),
                excluded_club.and_then(|uid| roster.clubs().club(uid).map(|club| (
                    ClubFilter::Outside(uid),
                    format!("{} {}", self.t("Outside", "Ngoài"), club.club().name()),
                ))),
            ].into_iter().flatten().enumerate().map(|(idx, (filter, label))| {
                let button = Button::new(("live-recruitment-filter", idx)).small().label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.recruitment.draft.filter = filter;
                        this.live.recruitment.request = None;
                        cx.notify();
                    }));
                if controls.draft.filter == filter { button.primary() } else { button.ghost() }
            })))
            .child(Button::new("live-recruitment-run").small().primary()
                .label(self.t("Rank candidates", "Xếp hạng cầu thủ"))
                .disabled(stale_filter || self.busy || self.live.queries.projection_loading())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket && !ticket.expired()) {
                        this.live.recruitment.saved = None;
                        this.live.queries.rerun_analysis();
                        this.live.recruitment.request = Some(this.live.recruitment.draft);
                        cx.notify();
                    }
                })));
        if let Some(progress) = &self.live.queries.recruitment_progress {
            panel = panel.child(property(
                self.t("Processed / Requested", "Đã xử lý / Yêu cầu").into(),
                format!(
                    "{} / {}",
                    progress.processed.load(Ordering::Relaxed),
                    progress.requested.load(Ordering::Relaxed)
                ),
                cx,
            ));
        }
        if stale_filter {
            return viewport.child(panel);
        }
        let saved = controls.saved_for(observation.ticket());
        if saved.is_some() {
            panel = panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Showing the previous ranking from this observation. Rank again to refresh.",
                "Đang xem bảng xếp hạng trước trong cùng phiên. Chọn Xếp hạng cầu thủ để cập nhật.",
            )));
        }
        if let Some(result) = self
            .live
            .queries
            .recruitment_result
            .as_ref()
            .filter(|_| controls.request == Some(draft))
            .or(saved)
        {
            panel = panel.child(self.live_analysis_coverage(
                observation.roster().players().len(),
                result.coverage,
                Some(result.unavailable),
                cx,
            ));
            panel = panel.child(property(
                self.t(
                    "Club excluded / Club unknown / Position ineligible / Scored",
                    "Loại theo CLB / Chưa biết CLB / Sai vị trí / Đã chấm",
                )
                .into(),
                format!(
                    "{} / {} / {} / {}",
                    result.filtered, result.unverified_club, result.ineligible, result.scored
                ),
                cx,
            ));
            if result.shortlist.is_empty() {
                panel = panel.child(self.t(
                    "No scored candidates within the requested scope.",
                    "Không có cầu thủ được chấm trong phạm vi yêu cầu.",
                ));
            }
            if !result.shortlist.is_empty() {
                panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {} / {}",
                    self.t("Shortlist", "Danh sách ứng viên"),
                    result.shortlist.len(),
                    result.scored,
                )));
            }
            panel = panel.children(result.shortlist.iter().enumerate().map(|(index, row)| {
                let uid = row.uid;
                let ticket = observation.ticket().clone();
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new(("live-recruitment-player", uid as usize))
                            .small()
                            .ghost()
                            .label(format!("#{} · {} · {}", index + 1, row.fit.name, uid))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !ticket.expired()
                                    && matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket)
                                {
                                    this.live.open_player(uid);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(div().text_sm().child(format!(
                        "{} · {}/100 · {}",
                        row.club.as_deref().unwrap_or("—"),
                        row.fit.score,
                        row.familiarity.map_or_else(
                            || format!("{:.0}%", row.fit.coverage * 100.),
                            |value| format!("{} {value}/20", self.t("Familiarity", "Độ quen vị trí")),
                        ),
                    )))
                    .when(draft.brief.is_some(), |line| {
                        let ticket = observation.ticket().clone();
                        line.child(Button::new(("replacement-compare", uid as usize)).small().outline()
                            .label(self.t("Compare with source", "So với cầu thủ gốc"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_recruitment_comparison(&ticket, draft, uid, cx);
                            })))
                    })
            }));
        }
        viewport.child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Formation, RecruitmentResult, RecruitmentRow, SHORTLIST_SIZE, retain, squad, verified_club,
    };
    use managerhub_fm_live::{
        ClubRelation, ObservationMode, RosterObservation, SyntheticPlayerFixture,
    };

    #[test]
    fn recruitment_ranks_with_canonical_role_scores_and_distinguishes_missing_inputs() {
        let ratings = |value| {
            [
                "handling",
                "reflexes",
                "oneOnOnes",
                "communication",
                "positioning",
                "concentration",
            ]
            .into_iter()
            .map(|key| (key, value))
            .collect()
        };
        let players = (1..=257)
            .map(|uid| SyntheticPlayerFixture {
                uid,
                name: format!("Keeper {uid}"),
                ratings: if uid == 3 {
                    Vec::new()
                } else {
                    ratings(if uid == 257 { 20 } else { 12 })
                },
                positions: match uid {
                    1 => Vec::new(),
                    2 => vec![("ST", 18)],
                    _ => vec![("GK", 20)],
                },
                club: (uid != 1).then(|| (44, "Club".to_string(), ClubRelation::PlayerTeam)),
                ..Default::default()
            })
            .collect();
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, players);
        let slot = &squad::slots(Formation::FourThreeThree)[0];
        let mut result = RecruitmentResult::default();
        for batch in roster
            .players()
            .chunks(managerhub_fm_live::MAX_PLAYER_PROJECTIONS)
        {
            for player in batch {
                result.score(slot, &roster, player);
            }
        }
        assert_eq!(result.shortlist[0].uid, 257);
        assert_eq!(result.shortlist[0].fit.score, 100);
        assert_eq!(
            (result.ineligible, result.unavailable, result.scored),
            (1, 2, 254)
        );
        assert!(verified_club(&roster, roster.player(1).unwrap()).is_none());
        assert_eq!(
            verified_club(&roster, roster.player(257).unwrap())
                .unwrap()
                .club()
                .uid(),
            44
        );
    }

    #[test]
    fn replacements_use_exact_duty_and_exclude_source_missing_data_and_unfamiliar_players() {
        let brief = super::RoleBrief {
            source: 1,
            position: "ST",
            role: "deep-lying-forward",
            duty: "support",
            minimum: 15,
        };
        let fixture = (1..=5)
            .map(|uid| {
                let mut ratings = vec![
                    ("firstTouch", 14),
                    ("passing", 14),
                    ("teamwork", 14),
                    ("creativity", 14),
                    ("technique", 14),
                    ("strength", 14),
                    ("offTheBall", 14),
                    ("decisions", 14),
                    ("composure", 14),
                ];
                if uid != 5 {
                    ratings.push(("finishing", if uid == 3 { 19 } else { 10 }));
                }
                SyntheticPlayerFixture {
                    uid,
                    name: format!("Forward {uid}"),
                    positions: vec![("ST", if uid == 4 { 14 } else { 15 })],
                    ratings,
                    ..Default::default()
                }
            })
            .collect();
        let roster =
            RosterObservation::synthetic_player_fixture(ObservationMode::EditorPreview, fixture);
        let rank = |request: super::RoleBrief| {
            let scorer = super::DutyScorer::new("FM2013", &request.target().unwrap()).unwrap();
            let mut result = RecruitmentResult::default();
            for player in roster.players() {
                result.score_role(request, &scorer, &roster, player);
            }
            result
        };
        let support = rank(brief);
        assert_eq!(support.shortlist[0].uid, 2);
        assert_eq!(
            (support.scored, support.ineligible, support.unavailable),
            (3, 1, 0)
        );
        let attack = rank(super::RoleBrief {
            duty: "attack",
            ..brief
        });
        assert_eq!(attack.shortlist[0].uid, 3);
        assert_eq!(
            (attack.scored, attack.ineligible, attack.unavailable),
            (2, 1, 1)
        );
        assert_eq!(
            rank(super::RoleBrief {
                minimum: 10,
                ..brief
            })
            .scored,
            4
        );
    }

    #[test]
    fn bounded_top_k_keeps_the_best_last_batch_and_deterministic_ties() {
        for size in [10_000, 50_000, 150_000] {
            let start = std::time::Instant::now();
            let mut shortlist = Vec::new();
            for uid in (1..=size).rev() {
                retain(
                    &mut shortlist,
                    RecruitmentRow {
                        uid,
                        club: None,
                        familiarity: None,
                        fit: squad::Candidate {
                            player_id: uid.to_string(),
                            name: "Synthetic player".into(),
                            score: if uid == size { 100 } else { 80 },
                            coverage: 1.0,
                        },
                    },
                );
            }
            assert_eq!(shortlist.len(), SHORTLIST_SIZE);
            assert_eq!(shortlist[0].uid, size);
            assert_eq!(shortlist[1].uid, 1);
            assert_eq!(shortlist[SHORTLIST_SIZE - 1].uid, 24);
            eprintln!(
                "recruitment Top-K: {size} synthetic scores, {:?}",
                start.elapsed()
            );
        }
    }
}
