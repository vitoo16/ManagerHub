use super::*;
use managerhub_fm_live::{
    PlayerBatchCoverage, PlayerBatchFailure, PlayerFields, PlayerOrder, PlayerPage,
    PlayerProjection, PlayerSearchResult, RosterObservation, StaffKind,
};
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const SEARCH_DELAY: Duration = Duration::from_millis(200);
const DETAIL_CACHE_BYTES: usize = 16 * 1024 * 1024;
const DETAIL_CACHE_ROWS: usize = 256;

fn exact_uid_query(query: &str) -> bool {
    query
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("uid:"))
}

pub(super) fn invalid_uid_query(query: &str) -> bool {
    exact_uid_query(query) && query[4..].trim().parse::<u32>().is_err()
}

fn trace_search() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("MANAGERHUB_QA_LIVE_SEARCH_TIMING").is_some())
}

#[derive(PartialEq, Eq, Clone)]
struct ProjectionRequest {
    uids: Vec<u32>,
    fields: PlayerFields,
    analysis: Option<AnalysisRequest>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnalysisRequest {
    Club(u32, club_modules::ClubAnalysis),
    Recruitment(recruitment::RecruitmentRequest),
}

enum AnalysisResult {
    Club(club_modules::ClubAnalyticalResult),
    Recruitment(recruitment::RecruitmentResult),
}

#[derive(Default)]
pub(super) struct LiveQueries {
    search: Option<(String, PlayerOrder, bool)>,
    pub(super) order: PlayerOrder,
    pub(super) dual_only: bool,
    open_when_ready: Option<LiveObject>,
    search_cancel: Option<Arc<AtomicBool>>,
    search_result: Option<PlayerSearchResult>,
    request: Option<ProjectionRequest>,
    pub(super) club_summary: Option<club_modules::ClubAnalyticalResult>,
    pub(super) recruitment_result: Option<recruitment::RecruitmentResult>,
    pub(super) recruitment_progress: Option<Arc<recruitment::RecruitmentProgress>>,
    projection: ProjectionState,
    cache: DetailCache<PlayerProjection>,
    pub(super) worker: Arc<Mutex<()>>,
}

#[derive(Default)]
enum ProjectionState {
    #[default]
    NotLoaded,
    Loading(Arc<AtomicBool>),
    Available,
    Partial,
    Unavailable,
    Cancelled,
    ReadFailed(LiveError, Option<PlayerBatchCoverage>),
}

impl ProjectionState {
    fn done(present: usize, expected: usize) -> Self {
        match (present, expected) {
            (present, expected) if present == expected => Self::Available,
            (0, _) => Self::Unavailable,
            _ => Self::Partial,
        }
    }

    fn clear(&mut self) {
        if let Self::Loading(cancel) = std::mem::take(self) {
            cancel.store(true, Ordering::Release);
        }
    }
}

fn cancel(slot: &mut Option<Arc<AtomicBool>>) {
    if let Some(cancel) = slot.take() {
        cancel.store(true, Ordering::Release);
    }
}

struct CachedDetail<T> {
    request: ProjectionRequest,
    value: T,
    rows: usize,
    bytes: usize,
}

struct DetailCache<T> {
    entries: VecDeque<CachedDetail<T>>,
    rows: usize,
    bytes: usize,
}

impl<T> Default for DetailCache<T> {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            rows: 0,
            bytes: 0,
        }
    }
}

impl<T> DetailCache<T> {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn take(&mut self, request: &ProjectionRequest) -> Option<T> {
        let index = self
            .entries
            .iter()
            .position(|entry| &entry.request == request)?;
        let entry = self.entries.remove(index)?;
        self.rows -= entry.rows;
        self.bytes -= entry.bytes;
        Some(entry.value)
    }

    fn remember(&mut self, request: ProjectionRequest, value: T, rows: usize, bytes: usize) {
        if rows > DETAIL_CACHE_ROWS || bytes > DETAIL_CACHE_BYTES {
            return;
        }
        self.rows += rows;
        self.bytes += bytes;
        self.entries.push_back(CachedDetail {
            request,
            value,
            rows,
            bytes,
        });
        while self.rows > DETAIL_CACHE_ROWS || self.bytes > DETAIL_CACHE_BYTES {
            let entry = self
                .entries
                .pop_front()
                .expect("cache accounting requires an entry");
            self.rows -= entry.rows;
            self.bytes -= entry.bytes;
        }
    }
}

impl LiveQueries {
    fn owns_projection(&self, request: &ProjectionRequest, token: &Arc<AtomicBool>) -> bool {
        matches!(&self.projection, ProjectionState::Loading(active) if Arc::ptr_eq(active, token))
            && !token.load(Ordering::Acquire)
            && self.request.as_ref() == Some(request)
    }

    pub(super) fn projection_pending(&self) -> bool {
        matches!(
            self.projection,
            ProjectionState::Loading(_)
                | ProjectionState::ReadFailed(..)
                | ProjectionState::Cancelled
        )
    }

    pub(super) fn projection_loading(&self) -> bool {
        matches!(self.projection, ProjectionState::Loading(_))
    }

    pub(super) fn cancel_projection(&mut self) {
        if self.projection_loading() {
            self.projection.clear();
            self.projection = ProjectionState::Cancelled;
            self.recruitment_progress = None;
        }
    }

    pub(super) fn rerun_analysis(&mut self) {
        if !self.projection_loading() {
            self.request = None;
        }
    }
    pub(super) fn failed_coverage(&self) -> Option<PlayerBatchCoverage> {
        match self.projection {
            ProjectionState::ReadFailed(_, coverage) => coverage,
            _ => None,
        }
    }

    pub(super) fn can_retry_projection(&self) -> bool {
        matches!(
            self.projection,
            ProjectionState::Cancelled
                | ProjectionState::ReadFailed(
                    LiveError::MemoryUnavailable | LiveError::OsFailure,
                    _
                )
        )
    }

    pub(super) fn retry_projection(&mut self) {
        if self.can_retry_projection() {
            self.request = None;
            self.projection.clear();
        }
    }

    pub(super) fn clear(&mut self) {
        self.reset_search();
        self.projection.clear();
        self.order = PlayerOrder::Uid;
        self.dual_only = false;
        self.request = None;
        self.club_summary = None;
        self.recruitment_result = None;
        self.recruitment_progress = None;
        self.cache.clear();
    }

    pub(super) fn reset_search(&mut self) {
        cancel(&mut self.search_cancel);
        self.search = None;
        self.search_result = None;
        self.open_when_ready = None;
    }

    pub(super) fn cancel_pending_open(&mut self) {
        self.open_when_ready = None;
    }

    pub(super) fn searching(&self) -> bool {
        self.search_cancel.is_some()
    }

    pub(super) fn player_page<'a>(
        &self,
        roster: &'a RosterObservation,
        offset: usize,
        limit: usize,
    ) -> Option<PlayerPage<'a>> {
        if self.search.is_none() {
            return roster.browse("", offset, limit);
        }
        self.search_result.as_ref()?.page(roster, offset, limit)
    }
}

fn request_for(controls: &LiveControls, observation: &Observation) -> Option<ProjectionRequest> {
    let roster = observation.roster();
    let editor = roster.mode() == ObservationMode::EditorPreview;
    let mut uids = Vec::new();
    let fields = match controls.object {
        LiveObject::Player => {
            uids.push(controls.selected?);
            match controls.tab {
                LiveTab::Compare if editor => {
                    if let Some(uid) = controls.analysis.compare_uid {
                        uids.push(uid);
                    }
                    PlayerFields::ALL
                }
                _ if editor => PlayerFields::ALL,
                LiveTab::Season => PlayerFields::SEASON,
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
                StaffTab::Overview => PlayerFields::BIOGRAPHY
                    .with(PlayerFields::PERSONALITY)
                    .with(PlayerFields::CONTRACTS),
                StaffTab::Coaching => PlayerFields::PERSONALITY,
                StaffTab::Contract => PlayerFields::CONTRACTS,
                StaffTab::Season => return None,
            }
        }
        LiveObject::Club => {
            use club_modules::ClubAnalysis;
            let kind = match controls.club_tab {
                ClubTab::Season => ClubAnalysis::Season,
                ClubTab::Squad if editor => ClubAnalysis::Squad(controls.club_formation),
                ClubTab::Contracts | ClubTab::Finance if editor => ClubAnalysis::Contracts,
                _ => return None,
            };
            let club_uid = controls.club_selected?;
            roster.clubs().club(club_uid)?;
            return Some(ProjectionRequest {
                uids,
                fields: PlayerFields::IDENTITY,
                analysis: Some(AnalysisRequest::Club(club_uid, kind)),
            });
        }
        LiveObject::Assistant if editor => {
            return Some(ProjectionRequest {
                uids,
                fields: PlayerFields::IDENTITY,
                analysis: Some(AnalysisRequest::Recruitment(controls.recruitment.request?)),
            });
        }
        _ => return None,
    };
    uids.sort_unstable();
    uids.dedup();
    Some(ProjectionRequest {
        uids,
        fields,
        analysis: None,
    })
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
        self.sync_staff_person_meta(cx);
        self.sync_club_meta(cx);
        self.ensure_assistant_report(cx);
    }

    pub(in crate::ui) fn open_unique_player(&mut self, cx: &mut Context<Self>) {
        if self.busy
            || !matches!(self.live.object, LiveObject::Player | LiveObject::Dashboard)
            || (self.live.search.read(cx).value().trim().is_empty() && !self.live.queries.dual_only)
        {
            return;
        }
        self.sync_live_search(cx);
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() {
            return;
        }
        if self.live.queries.searching() {
            self.live.queries.open_when_ready = Some(self.live.object);
            return;
        }
        if let Some(page) = self.live.queries.player_page(obs.roster(), 0, 1)
            && page.total == 1
            && let Some(player) = page.rows.first()
        {
            self.live.open_player(player.uid());
            cx.notify();
        }
    }

    fn sync_live_search(&mut self, cx: &mut Context<Self>) {
        let Some(Admission::Observed(observation)) = &self.live_admission else {
            return;
        };
        let text = self.live.search.read(cx).value().to_string();
        let queries = &mut self.live.queries;
        let query = text.trim();
        let visible = matches!(self.live.object, LiveObject::Player | LiveObject::Dashboard);
        let active = visible
            && (!query.is_empty() || queries.dual_only || queries.order != PlayerOrder::Uid);
        if queries.open_when_ready != Some(self.live.object) {
            queries.open_when_ready = None;
        }
        let key = active.then(|| (query.to_owned(), queries.order, queries.dual_only));
        if queries.search == key {
            return;
        }
        queries.reset_search();
        self.live.offset = 0;
        queries.search = key;
        if !active || query.len() > 512 || invalid_uid_query(query) {
            return;
        }
        let submitted = trace_search().then(Instant::now);
        let Some(job) = observation.roster().prepare_player_search(
            query,
            queries.dual_only.then_some(CandidateKind::PlayerStaff),
            queries.order,
        ) else {
            return;
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let ticket = observation.ticket().clone();
        queries.search_cancel = Some(cancelled.clone());
        let exact = exact_uid_query(query);
        let submitted_order = queries.order;
        let submitted_dual = queries.dual_only;
        let delay = if exact { Duration::ZERO } else { SEARCH_DELAY };
        cx.spawn(async move |view, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            if cancelled.load(Ordering::Acquire) {
                return;
            }
            let worker_cancel = cancelled.clone();
            let (result, work) = cx.background_spawn(async move {
                let started = submitted.map(|_| Instant::now());
                let result = job.run(&worker_cancel);
                (result, started.map(|started| started.elapsed()))
            }).await;
            let _ = view.update(cx, |this, cx| {
                if !cancelled.load(Ordering::Acquire)
                    && !ticket.expired()
                    && let Some(Admission::Observed(current)) = &this.live_admission
                    && current.ticket() == &ticket
                    && matches!(this.live.object, LiveObject::Player | LiveObject::Dashboard)
                    && this.live.search.read(cx).value().trim() == text.trim()
                    && this.live.queries.order == submitted_order
                    && this.live.queries.dual_only == submitted_dual
                {
                    if let Some((submitted, work)) = submitted.zip(work) {
                        let kind = if exact { "uid" } else { "name" };
                        eprintln!("live_search kind={kind} indexed={} worker_us={} submit_to_publish_us={}",
                            current.roster().players().len(), work.as_micros(), submitted.elapsed().as_micros());
                    }
                    this.live.queries.search_result = result.ok();
                    this.live.queries.search_cancel = None;
                    if this.live.queries.open_when_ready.take() == Some(this.live.object) {
                        this.open_unique_player(cx);
                    }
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
        if target == queries.request {
            return;
        }
        queries.projection.clear();
        queries.club_summary = None;
        queries.recruitment_result = None;
        queries.recruitment_progress = None;
        observation.show_player_projection(None);
        let Some(request) = target else {
            queries.request = None;
            return;
        };
        queries.request = Some(request.clone());
        if let Some(analysis) = request.analysis {
            // Clone the address-free compact roster (its player identities share an Arc)
            // and bounded native locator metadata once. The detailed projection is cleared.
            let snapshot = observation.as_ref().clone();
            let worker = queries.worker.clone();
            let cancelled = Arc::new(AtomicBool::new(false));
            queries.projection = ProjectionState::Loading(cancelled.clone());
            let ticket = observation.ticket().clone();
            let progress = Arc::new(recruitment::RecruitmentProgress::default());
            if matches!(analysis, AnalysisRequest::Recruitment(_)) {
                queries.recruitment_progress = Some(progress.clone());
                let watch = cancelled.clone();
                cx.spawn(async move |view, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(200)).await;
                        if watch.load(Ordering::Acquire) {
                            break;
                        }
                        let active = view.update(cx, |this, cx| {
                            let active = matches!(&this.live.queries.projection, ProjectionState::Loading(token) if Arc::ptr_eq(token, &watch));
                            if active { cx.notify(); }
                            active
                        }).unwrap_or(false);
                        if !active { break; }
                    }
                }).detach();
            }
            cx.spawn(async move |view, cx| {
                let worker_cancel = cancelled.clone();
                let result = cx.background_spawn(async move {
                    let _worker = worker.lock().map_err(|_| PlayerBatchFailure {
                        error: LiveError::OsFailure,
                        coverage: PlayerBatchCoverage {
                            requested: match analysis {
                                AnalysisRequest::Club(uid, _) => snapshot.roster().clubs().club(uid).map_or(0, |club| club.player_uids().len()),
                                AnalysisRequest::Recruitment(_) => progress.requested.load(Ordering::Relaxed),
                            },
                            processed: 0, rejected: 0,
                        },
                    })?;
                    match analysis {
                        AnalysisRequest::Club(uid, kind) => club_modules::read_club_summary(&snapshot, uid, kind, &worker_cancel)
                            .map(AnalysisResult::Club),
                        AnalysisRequest::Recruitment(spec) => recruitment::read_recruitment(&snapshot, spec, &progress, &worker_cancel)
                            .map(AnalysisResult::Recruitment),
                    }
                }).await;
                let _ = view.update(cx, |this, cx| {
                    if !this.live.queries.owns_projection(&request, &cancelled)
                        || ticket.expired()
                        || !matches!(&this.live_admission, Some(Admission::Observed(current)) if current.ticket() == &ticket)
                    {
                        return;
                    }
                    this.live.queries.recruitment_progress = None;
                    match result {
                        Ok(AnalysisResult::Club(summary)) => {
                            let (available, expected) = summary.coverage();
                            this.live.queries.projection = ProjectionState::done(available, expected);
                            this.live.queries.club_summary = Some(summary);
                        }
                        Ok(AnalysisResult::Recruitment(result)) => {
                            let (available, expected) = result.availability();
                            this.live.queries.projection = ProjectionState::done(available, expected);
                            this.live.queries.recruitment_result = Some(result);
                        }
                        Err(PlayerBatchFailure {
                            error: error @ (LiveError::ChangingDate | LiveError::NoStableCareer),
                            coverage,
                        }) => {
                            this.live.queries.projection =
                                ProjectionState::ReadFailed(error, Some(coverage));
                        }
                        Err(PlayerBatchFailure {
                            error: error @ (LiveError::CareerChanged | LiveError::ProcessChanged),
                            ..
                        }) => {
                            this.disconnect_on_game_lost(
                                ticket,
                                ObservationCheck::Rejected(error),
                                cx,
                            );
                        }
                        Err(failure) => {
                            this.live.queries.projection = ProjectionState::ReadFailed(failure.error, Some(failure.coverage));
                        }
                    }
                    cx.notify();
                });
            }).detach();
            return;
        }
        let Some(job) = observation.prepare_players(&request.uids, request.fields) else {
            queries.projection = ProjectionState::ReadFailed(LiveError::MemoryUnavailable, None);
            return;
        };
        let cached = queries.cache.take(&request);
        let worker = queries.worker.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        queries.projection = ProjectionState::Loading(cancelled.clone());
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
                if !this.live.queries.owns_projection(&request, &cancelled) {
                    return;
                }
                let Some(Admission::Observed(observation)) = &mut this.live_admission else {
                    return;
                };
                if observation.ticket() != &ticket || ticket.expired() {
                    return;
                }
                match result {
                    Ok(projection) => {
                        let (present, expected) = projection.field_coverage();
                        this.live.queries.projection = ProjectionState::done(present, expected);
                        observation.show_player_projection(Some(projection.clone()));
                        if request.uids.len() <= 2 {
                            let rows = projection.rows().len();
                            let bytes = projection.retained_bytes()
                                + request.uids.capacity() * std::mem::size_of::<u32>();
                            this.live
                                .queries
                                .cache
                                .remember(request, projection, rows, bytes);
                        }
                        if this.live.object == LiveObject::Player
                            && this.live.tab == LiveTab::Tactics
                            && let Some(uid) = this.live.selected
                        {
                            this.live.analysis.sync_dev_player(
                                analysis::analysis_key(observation),
                                observation.roster(),
                                uid,
                            );
                        }
                    }
                    Err(error @ (LiveError::ChangingDate | LiveError::NoStableCareer)) => {
                        this.live.queries.projection = ProjectionState::ReadFailed(error, None);
                    }
                    Err(error @ (LiveError::CareerChanged | LiveError::ProcessChanged)) => {
                        this.disconnect_on_game_lost(ticket, ObservationCheck::Rejected(error), cx);
                    }
                    Err(error) => {
                        this.live.queries.projection = ProjectionState::ReadFailed(error, None)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn live_projection_status(&self) -> Option<&'static str> {
        match self.live.queries.projection {
            ProjectionState::Loading(_) => Some(self.t(
                "Reading requested fields…",
                "Đang đọc các trường được yêu cầu…",
            )),
            ProjectionState::ReadFailed(..) => Some(self.t(
                "Read failed. Requested fields could not be verified.",
                "Đọc thất bại. Không xác minh được các trường yêu cầu.",
            )),
            ProjectionState::Cancelled => Some(self.t("Read cancelled.", "Đã hủy đọc.")),
            ProjectionState::Unavailable => Some(self.t(
                "Requested fields are unavailable.",
                "Các trường yêu cầu không khả dụng.",
            )),
            ProjectionState::Partial => Some(self.t(
                "Some requested fields are unavailable.",
                "Một số trường yêu cầu không khả dụng.",
            )),
            ProjectionState::Available | ProjectionState::NotLoaded => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Arc, AtomicBool, DETAIL_CACHE_BYTES, DETAIL_CACHE_ROWS, DetailCache, LiveError,
        LiveQueries, Ordering, PlayerFields, ProjectionRequest, ProjectionState, exact_uid_query,
    };

    #[test]
    fn incomplete_uid_and_overflow_are_not_empty_result_sets() {
        assert!(super::invalid_uid_query("UID:"));
        assert!(super::invalid_uid_query("uid:4294967296"));
        assert!(!super::invalid_uid_query("Uid: 5108390"));
        assert!(!super::invalid_uid_query("Fauré"));
    }

    #[test]
    fn changing_the_search_cancels_deferred_navigation_but_keeps_filters() {
        let token = Arc::new(AtomicBool::new(false));
        let mut queries = LiveQueries {
            dual_only: true,
            search_cancel: Some(token.clone()),
            open_when_ready: Some(super::LiveObject::Dashboard),
            ..Default::default()
        };
        queries.reset_search();
        assert!(token.load(Ordering::Acquire));
        assert!(queries.open_when_ready.is_none());
        assert!(queries.dual_only);
        queries.clear();
        assert!(!queries.dual_only);
    }

    fn request(uid: u32) -> ProjectionRequest {
        ProjectionRequest {
            uids: vec![uid],
            fields: PlayerFields::RATINGS,
            analysis: None,
        }
    }

    #[test]
    fn detail_cache_evicts_and_reclaims_rows_and_bytes() {
        let mut cache = DetailCache::default();
        let first = Arc::new(());
        let first_ref = Arc::downgrade(&first);
        cache.remember(request(1), first, 1, 64);
        for uid in 2..=DETAIL_CACHE_ROWS as u32 {
            cache.remember(request(uid), Arc::new(()), 1, 64);
        }
        let next = cache.take(&request(1)).unwrap();
        cache.remember(request(1), next, 1, 64);
        cache.remember(request(257), Arc::new(()), 1, 64);
        assert_eq!(cache.rows, DETAIL_CACHE_ROWS);
        assert!(cache.take(&request(2)).is_none());
        assert!(first_ref.upgrade().is_some());

        let large = Arc::new(());
        let large_ref = Arc::downgrade(&large);
        cache.remember(request(258), large, 1, DETAIL_CACHE_BYTES);
        assert_eq!((cache.rows, cache.bytes), (1, DETAIL_CACHE_BYTES));
        assert!(first_ref.upgrade().is_none());
        cache.remember(request(259), Arc::new(()), 1, DETAIL_CACHE_BYTES + 1);
        assert!(cache.take(&request(259)).is_none());
        cache.clear();
        assert_eq!((cache.rows, cache.bytes), (0, 0));
        assert!(large_ref.upgrade().is_none());
    }

    #[test]
    fn cancelled_work_stays_cancelled_until_an_explicit_retry_or_new_request() {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut queries = LiveQueries {
            request: Some(request(1)),
            projection: ProjectionState::Loading(cancel.clone()),
            ..Default::default()
        };
        queries.cancel_projection();
        assert!(cancel.load(Ordering::Acquire));
        assert!(queries.can_retry_projection());
        assert!(queries.request.is_some());
        queries.retry_projection();
        assert!(queries.request.is_none());
        assert!(!queries.can_retry_projection());
        queries.projection = ProjectionState::ReadFailed(LiveError::AccessDenied, None);
        assert!(!queries.can_retry_projection());
        let next = Arc::new(AtomicBool::new(false));
        queries.projection = ProjectionState::Loading(next.clone());
        queries.clear();
        assert!(next.load(Ordering::Acquire));
        assert!(!queries.projection_pending());
    }

    #[test]
    fn only_the_active_worker_can_publish_a_projection() {
        let requested = request(1);
        let completed = Arc::new(AtomicBool::new(false));
        let mut queries = LiveQueries {
            request: Some(requested.clone()),
            projection: ProjectionState::Loading(completed.clone()),
            ..Default::default()
        };
        assert!(queries.owns_projection(&requested, &completed));

        // A cancellation after the worker has prepared its reply still rejects publication.
        queries.cancel_projection();
        assert!(!queries.owns_projection(&requested, &completed));
        let replacement = Arc::new(AtomicBool::new(false));
        queries.projection = ProjectionState::Loading(replacement.clone());
        assert!(queries.owns_projection(&requested, &replacement));
        assert!(!queries.owns_projection(&requested, &completed));
        assert!(!queries.owns_projection(&request(2), &replacement));

        queries.clear();
        assert!(!queries.owns_projection(&requested, &replacement));
    }

    #[test]
    fn coverage_and_exact_ui_query_have_distinct_states() {
        assert!(matches!(
            ProjectionState::done(0, 0),
            ProjectionState::Available
        ));
        assert!(matches!(
            ProjectionState::done(0, 1),
            ProjectionState::Unavailable
        ));
        assert!(matches!(
            ProjectionState::done(1, 2),
            ProjectionState::Partial
        ));
        assert!(exact_uid_query("UID:28011399"));
        assert!(!exact_uid_query("28011399"));
        assert!(!exact_uid_query("Cầu thủ"));
    }
}
