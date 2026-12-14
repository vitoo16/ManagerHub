use super::*;
use managerhub_fm_live::{
    MAX_PLAYER_PROJECTIONS, PlayerFields, PlayerOrder, PlayerPage, PlayerProjection,
    PlayerSearchResult, RosterObservation, StaffKind,
};
use std::{collections::VecDeque, sync::Mutex, time::Duration};

const SEARCH_DELAY: Duration = Duration::from_millis(200);
const DETAIL_CACHE_BYTES: usize = 16 * 1024 * 1024;
const DETAIL_CACHE_ROWS: usize = 256;

#[derive(PartialEq, Eq, Clone)]
struct ProjectionRequest {
    uids: Vec<u32>,
    fields: PlayerFields,
    club_summary: Option<u32>,
}

#[derive(Default)]
pub(super) struct LiveQueries {
    search: String,
    search_cancel: Option<Arc<AtomicBool>>,
    search_result: Option<PlayerSearchResult>,
    request: Option<ProjectionRequest>,
    pub(super) club_summary: Option<club_modules::ClubAnalyticalResult>,
    projection_cancel: Option<Arc<AtomicBool>>,
    projection_error: Option<LiveError>,
    limited_cohort: bool,
    cache: VecDeque<(ProjectionRequest, PlayerProjection)>,
    worker: Arc<Mutex<()>>,
}

fn cancel(slot: &mut Option<Arc<AtomicBool>>) {
    if let Some(cancel) = slot.take() {
        cancel.store(true, Ordering::Release);
    }
}

impl LiveQueries {
    pub(super) fn projection_pending(&self) -> bool {
        self.projection_cancel.is_some() || self.projection_error.is_some() || self.limited_cohort
    }

    pub(super) fn can_retry_projection(&self) -> bool {
        self.projection_cancel.is_none()
            && !self.limited_cohort
            && matches!(
                self.projection_error,
                Some(LiveError::MemoryUnavailable | LiveError::OsFailure)
            )
    }

    pub(super) fn retry_projection(&mut self) {
        if self.can_retry_projection() {
            self.request = None;
            self.projection_error = None;
        }
    }

    pub(super) fn clear(&mut self) {
        cancel(&mut self.search_cancel);
        cancel(&mut self.projection_cancel);
        self.search.clear();
        self.search_result = None;
        self.request = None;
        self.club_summary = None;
        self.projection_error = None;
        self.limited_cohort = false;
        self.cache.clear();
    }

    pub(super) fn player_page<'a>(
        &self,
        roster: &'a RosterObservation,
        offset: usize,
        limit: usize,
    ) -> Option<PlayerPage<'a>> {
        self.search_result.as_ref()?.page(roster, offset, limit)
    }

    fn remember(&mut self, key: ProjectionRequest, value: PlayerProjection) {
        self.cache.push_back((key, value));
        while self
            .cache
            .iter()
            .map(|(_, value)| value.rows().len())
            .sum::<usize>()
            > DETAIL_CACHE_ROWS
            || self
                .cache
                .iter()
                .map(|(_, value)| value.retained_bytes())
                .sum::<usize>()
                > DETAIL_CACHE_BYTES
        {
            self.cache.pop_front();
        }
    }
}

fn request_for(
    controls: &LiveControls,
    observation: &Observation,
) -> Option<(ProjectionRequest, bool)> {
    let roster = observation.roster();
    let editor = roster.mode() == ObservationMode::EditorPreview;
    let profile = PlayerFields::BIOGRAPHY
        .with(PlayerFields::ABILITY)
        .with(PlayerFields::RATINGS);
    let mut uids = Vec::new();
    let mut limited = false;
    let mut club_summary = None;
    let fields = match controls.object {
        LiveObject::Player => {
            uids.push(controls.selected?);
            match controls.tab {
                LiveTab::Season => PlayerFields::SEASON,
                LiveTab::Overview if editor => profile,
                LiveTab::Attributes if editor => {
                    PlayerFields::RATINGS.with(PlayerFields::PERSONALITY)
                }
                LiveTab::Positions | LiveTab::Roles if editor => PlayerFields::RATINGS,
                LiveTab::Contract if editor => PlayerFields::CONTRACTS,
                LiveTab::Compare if editor => {
                    if let Some(uid) = controls.analysis.compare_uid {
                        uids.push(uid);
                    }
                    profile
                }
                LiveTab::Development if editor => profile,
                _ => return None,
            }
        }
        LiveObject::Staff if editor => {
            let uid = controls.staff_selected?;
            if roster.staff(uid)?.kind() != StaffKind::PlayerStaff {
                return None;
            }
            uids.push(uid);
            match controls.staff_tab {
                StaffTab::Overview => PlayerFields::BIOGRAPHY,
                StaffTab::Contract => PlayerFields::CONTRACTS,
                StaffTab::Tactics => PlayerFields::PERSONALITY,
                _ => return None,
            }
        }
        LiveObject::Club => {
            let fields = match controls.club_tab {
                ClubTab::Season => PlayerFields::COMPETITIVE,
                ClubTab::Squad if editor => profile,
                ClubTab::Contracts | ClubTab::Finance if editor => PlayerFields::CONTRACTS,
                _ => return None,
            };
            let club_uid = controls.club_selected?;
            let cohort = roster.clubs().club(club_uid)?.player_uids();
            if matches!(
                controls.club_tab,
                ClubTab::Season | ClubTab::Contracts | ClubTab::Finance
            ) {
                club_summary = Some(club_uid);
            }
            // Squad/youth still use the legacy one-batch consumer. Do not truncate.
            limited = club_summary.is_none() && cohort.len() > MAX_PLAYER_PROJECTIONS;
            uids.extend(cohort.iter().copied());
            fields
        }
        _ => return None,
    };
    if uids.is_empty() {
        return None;
    }
    uids.sort_unstable();
    uids.dedup();
    Some((
        ProjectionRequest {
            uids,
            fields,
            club_summary,
        },
        limited,
    ))
}

impl AppView {
    pub(in crate::ui) fn sync_live_queries(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(observation)) = &self.live_admission else {
            return;
        };
        if observation.ticket().expired() {
            self.live.queries.clear();
            return;
        }
        self.sync_live_search(cx);
        self.sync_live_projection(cx);
    }

    fn sync_live_search(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(observation)) = &self.live_admission else {
            return;
        };
        let text = self.live.search.read(cx).value().to_string();
        let query = if self.live.object == LiveObject::Player {
            text.trim()
        } else {
            ""
        };
        let queries = &mut self.live.queries;
        if queries.search == query {
            return;
        }
        cancel(&mut queries.search_cancel);
        queries.search = query.to_owned();
        queries.search_result = None;
        self.live.offset = 0;
        if query.is_empty() {
            return;
        }
        let Some(job) = observation
            .roster()
            .prepare_player_search(&text, None, PlayerOrder::Uid)
        else {
            return;
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let ticket = observation.ticket().clone();
        queries.search_cancel = Some(cancelled.clone());
        let delay = if query.to_ascii_lowercase().starts_with("uid:") {
            Duration::ZERO
        } else {
            SEARCH_DELAY
        };
        cx.spawn(async move |view, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            if cancelled.load(Ordering::Acquire) {
                return;
            }
            let worker_cancel = cancelled.clone();
            let result = cx.background_spawn(async move { job.run(&worker_cancel) }).await;
            let _ = view.update(cx, |this, cx| {
                if !cancelled.load(Ordering::Acquire)
                    && !ticket.expired()
                    && matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket)
                {
                    this.live.queries.search_result = result.ok();
                    this.live.queries.search_cancel = None;
                    cx.notify();
                }
            });
        }).detach();
    }

    fn sync_live_projection(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(observation)) = &mut self.live_admission else {
            return;
        };
        let target = request_for(&self.live, observation);
        let queries = &mut self.live.queries;
        if target.as_ref().map(|(key, _)| key) == queries.request.as_ref() {
            return;
        }
        cancel(&mut queries.projection_cancel);
        queries.projection_error = None;
        queries.club_summary = None;
        observation.show_player_projection(None);
        let Some((request, limited)) = target else {
            queries.request = None;
            queries.limited_cohort = false;
            return;
        };
        queries.request = Some(request.clone());
        queries.limited_cohort = limited;
        // Reject still-unmigrated oversized squad/youth cohorts without false totals.
        if limited {
            return;
        }
        if let Some(club_uid) = request.club_summary {
            // Clone the address-free compact roster (its player identities share an Arc)
            // and bounded native locator metadata once. The detailed projection is cleared.
            let snapshot = observation.as_ref().clone();
            let worker = queries.worker.clone();
            let cancelled = Arc::new(AtomicBool::new(false));
            queries.projection_cancel = Some(cancelled.clone());
            let ticket = observation.ticket().clone();
            cx.spawn(async move |view, cx| {
                let worker_cancel = cancelled.clone();
                let work_request = request.clone();
                let result = cx.background_spawn(async move {
                    let _worker = worker.lock().map_err(|_| LiveError::OsFailure)?;
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err(LiveError::Cancelled);
                    }
                    club_modules::read_club_summary(
                        &snapshot, club_uid, &work_request.uids, work_request.fields, &worker_cancel,
                    )
                }).await;
                let _ = view.update(cx, |this, cx| {
                    if cancelled.load(Ordering::Acquire)
                        || ticket.expired()
                        || this.live.queries.request.as_ref() != Some(&request)
                        || !matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket)
                    {
                        return;
                    }
                    this.live.queries.projection_cancel = None;
                    match result {
                        Ok(summary) => this.live.queries.club_summary = Some(summary),
                        Err(error @ (LiveError::ChangingDate | LiveError::CareerChanged
                            | LiveError::ProcessChanged | LiveError::NoStableCareer)) => {
                            this.live_admission = None;
                            this.live.invalidate();
                            this.live.stale = Some((ticket, ObservationCheck::Rejected(error)));
                        }
                        Err(error) => this.live.queries.projection_error = Some(error),
                    }
                    cx.notify();
                });
            }).detach();
            return;
        }
        let Some(job) = observation.prepare_players(&request.uids, request.fields) else {
            queries.projection_error = Some(LiveError::MemoryUnavailable);
            return;
        };
        // Re-evaluate analytical cohorts as one observation per request.
        let cached = if request.uids.len() <= 2 {
            queries
                .cache
                .iter()
                .position(|(key, _)| key == &request)
                .and_then(|index| queries.cache.remove(index))
                .map(|(_, projection)| projection)
        } else {
            None
        };
        let worker = queries.worker.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        queries.projection_cancel = Some(cancelled.clone());
        let ticket = observation.ticket().clone();
        cx.spawn(async move |view, cx| {
            let worker_cancel = cancelled.clone();
            let result = cx
                .background_spawn(async move {
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err(LiveError::Cancelled);
                    }
                    let _worker = worker.lock().map_err(|_| LiveError::OsFailure)?;
                    job.read_cached(cached, &worker_cancel)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if cancelled.load(Ordering::Acquire)
                    || this.live.queries.request.as_ref() != Some(&request)
                {
                    return;
                }
                let Some(Admission::Observed(observation)) = &mut this.live_admission else {
                    return;
                };
                if observation.ticket() != &ticket || ticket.expired() {
                    return;
                }
                this.live.queries.projection_cancel = None;
                match result {
                    Ok(projection) => {
                        observation.show_player_projection(Some(projection.clone()));
                        if request.uids.len() <= 2 {
                            this.live.queries.remember(request, projection);
                        }
                        if this.live.object == LiveObject::Player
                            && this.live.tab == LiveTab::Development
                            && let Some(uid) = this.live.selected
                        {
                            this.live.analysis.sync_dev_player(
                                analysis::analysis_key(observation),
                                observation.roster(),
                                uid,
                            );
                        }
                    }
                    Err(
                        error @ (LiveError::ChangingDate
                        | LiveError::CareerChanged
                        | LiveError::ProcessChanged
                        | LiveError::NoStableCareer),
                    ) => {
                        this.live_admission = None;
                        this.live.invalidate();
                        this.live.stale = Some((ticket, ObservationCheck::Rejected(error)));
                    }
                    Err(error) => this.live.queries.projection_error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn live_projection_status(&self) -> Option<&'static str> {
        if self.live.queries.projection_cancel.is_some() {
            Some(self.t(
                "Reading requested fields…",
                "Đang đọc các trường được yêu cầu…",
            ))
        } else if self.live.queries.projection_error.is_some() {
            Some(self.t(
                "Requested fields could not be verified.",
                "Không xác minh được các trường được yêu cầu.",
            ))
        } else if self.live.queries.limited_cohort {
            Some(self.t(
                "Analysis not run: the linked cohort exceeds the current single-batch limit.",
                "Chưa chạy phân tích: nhóm liên kết vượt giới hạn một lượt đọc hiện tại.",
            ))
        } else {
            None
        }
    }
}
