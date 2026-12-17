use super::*;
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct RecruitmentRequest {
    slot: usize,
    filter: ClubFilter,
}

#[derive(Default)]
pub(super) struct RecruitmentControls {
    draft: RecruitmentRequest,
    pub(super) request: Option<RecruitmentRequest>,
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
            retain(&mut self.shortlist, RecruitmentRow { uid, fit, club });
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
    let mut initial = RecruitmentResult::default();
    let mut uids = Vec::with_capacity(roster.players().len());
    for player in roster.players() {
        if cancel.load(Ordering::Acquire) {
            return Err(fail(LiveError::Cancelled, uids.len()));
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
                acc.score(slot, roster, player);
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
    pub(super) fn live_recruitment(
        &self,
        observation: &Observation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div()
            .id("live-recruitment")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2();
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return panel.child(self.t(
                "Verified ratings for recruitment require Editor Preview.",
                "Cần chế độ Xem trước Editor để dùng chỉ số xác minh cho tuyển trạch.",
            ));
        }
        let controls = &self.live.recruitment;
        let ticket = observation.ticket().clone();
        panel = panel
            .child(div().text_sm().child(self.t(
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
            ))
            .child(div().flex().flex_wrap().gap_1().children([
                Some((ClubFilter::Any, self.t("All observed", "Tất cả đã quan sát"))),
                Some((ClubFilter::Known, self.t("Verified club link", "Liên kết CLB đã xác minh"))),
                self.live.club_selected.map(|uid| (ClubFilter::Outside(uid), self.t("Outside selected club", "Ngoài CLB đã chọn"))),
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
                .disabled(self.live.queries.projection_loading())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket && !ticket.expired()) {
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
        if let Some(result) = &self.live.queries.recruitment_result {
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
            panel = panel.children(result.shortlist.iter().map(|row| {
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
                            .label(format!("{} · {}", row.fit.name, uid))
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
                        "{} · {}/100 · {:.0}%",
                        row.club.as_deref().unwrap_or("—"),
                        row.fit.score,
                        row.fit.coverage * 100.
                    )))
            }));
        }
        panel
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
