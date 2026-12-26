//! Typed request/response protocol between GPUI views and the background Rust [`Workspace`].
use super::{
    AppearanceAction, AppearanceResult, HistoricalAction, HistoricalView, InspectionAction,
    InspectionView, LibraryAction, LibraryView, PlayerLibraryAction, PlayerLibraryView,
    ScoutLibraryAction, ScoutLibraryView, SquadLibraryAction, SquadLibraryView,
    TacticalLibraryAction, TacticalLibraryView, WorkbenchAction, WorkbenchView,
};
use managerhub_domain::{
    development::Scenario,
    squad::{Formation, Plan},
    tactical::Scenario as TacticalScenario,
};
use managerhub_save_session::{
    AllocationRequest, BatchPreview, BatchRequest, ClubPlanningRequest, DraftAction, DraftEntity,
    DraftFields, DraftInput, DraftPage, DraftPreview, EntityKind, IdentityQuery, MatchdayRequest,
    ReadMode, ScoutRequest, Selection, SessionAbilityBudget, SessionClubPlanning,
    SessionDevelopment, SessionEntityDetail, SessionIdentityPage, SessionMatchday, SessionRoleFits,
    SessionScout, SessionSetPiece, SessionSquad, SessionSquadCandidates, SessionTactical,
};
use std::{collections::BTreeMap, path::PathBuf};

pub(crate) enum Request {
    ReadPreferences,
    ReadLiveStatsLayouts,
    WriteLiveStatsLayouts {
        expected: Option<managerhub_save_session::live_stats::Layouts>,
        value: managerhub_save_session::live_stats::Layouts,
    },
    AppearanceBackup(AppearanceAction),
    Inspections(InspectionAction),
    PlayerLibrary(PlayerLibraryAction),
    HistoricalLibrary(HistoricalAction),
    WritePreferences {
        expected: Option<managerhub_save_session::preferences::Preferences>,
        value: managerhub_save_session::preferences::Preferences,
    },
    DiscoverLive(managerhub_fm_live::ObservationMode),
    ObserveLive(managerhub_fm_live::Candidate),
    RefreshLive(managerhub_fm_live::ObservationTicket),
    ForgetLive,
    Open(PathBuf),
    AttachLanguage {
        id: String,
        path: PathBuf,
    },
    Browse {
        id: String,
        kind: EntityKind,
        query: IdentityQuery,
        offset: usize,
    },
    Inspect {
        id: String,
        kind: EntityKind,
        uid: i32,
    },
    Mode {
        id: String,
        mode: ReadMode,
    },
    Squad {
        id: String,
        plans: Box<[Plan; 2]>,
    },
    AdoptOpponentTrial {
        preview: Box<managerhub_save_session::OpponentTrialAdoption>,
        plans: Box<[Plan; 2]>,
    },
    SquadLibrary {
        id: String,
        action: SquadLibraryAction,
    },
    SquadCandidates {
        id: String,
        formation: Formation,
        slot_id: Option<String>,
        search: String,
    },
    TacticalLibrary {
        id: String,
        action: TacticalLibraryAction,
    },
    Tactical {
        id: String,
        plan: usize,
        scenario: TacticalScenario,
        lineup: BTreeMap<String, String>,
    },
    SetPiece {
        id: String,
        plan: usize,
        formation: Formation,
        lineup: BTreeMap<String, String>,
        routine: String,
        preferences: BTreeMap<String, String>,
    },
    Workbench {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        action: WorkbenchAction,
    },
    RestoreOpponentTrial {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        revision: String,
        expected: String,
        record_id: String,
    },
    CompareOpponentTrials {
        id: String,
        request: managerhub_save_session::WorkbenchRequest,
        revision: String,
        expected: String,
        record_ids: Vec<String>,
    },
    ExportReport {
        id: String,
        request: Box<managerhub_save_session::ReportRequest>,
        path: PathBuf,
    },
    Matchday {
        id: String,
        request: MatchdayRequest,
    },
    ClubPlanning {
        id: String,
        request: ClubPlanningRequest,
    },
    Scout {
        id: String,
        request: ScoutRequest,
    },
    ScoutAdd {
        id: String,
        uid: i32,
        ids: Vec<String>,
    },
    ScoutLibrary {
        id: String,
        action: ScoutLibraryAction,
    },
    Development {
        id: String,
        uid: i32,
        scenarios: Box<[Scenario; 2]>,
        allocation: Option<AllocationRequest>,
    },
    DevelopmentLibrary {
        id: String,
        uid: i32,
        action: LibraryAction,
    },
    ManagedClub {
        id: String,
        uid: Option<i32>,
    },
    Preview {
        id: String,
        input: DraftInput,
    },
    Preset {
        id: String,
        kind: DraftEntity,
        uid: i32,
        preset: String,
    },
    Mass {
        id: String,
        batch: BatchRequest,
    },
    DraftPage {
        id: String,
        offset: usize,
    },
    Apply {
        id: String,
        token: String,
    },
    History {
        id: String,
        action: DraftAction,
    },
    Close {
        id: String,
    },
}

pub(crate) struct Inspection {
    pub(crate) detail: SessionEntityDetail,
    pub(crate) drafts: Option<DraftFields>,
    pub(crate) roles: Option<SessionRoleFits>,
    pub(crate) ability: Option<SessionAbilityBudget>,
}

pub(crate) enum Response {
    Inspections(Box<InspectionView>),
    PlayerLibrary(Box<PlayerLibraryView>),
    PlayerLibraryClosed,
    HistoricalLibrary(Box<HistoricalView>),
    HistoricalClosed,
    Preferences(Option<managerhub_save_session::preferences::Preferences>),
    LiveStatsLayouts(Option<managerhub_save_session::live_stats::Layouts>),
    AppearanceBackup(AppearanceResult),
    LiveAdmission(managerhub_fm_live::Admission),
    LiveCleared,
    Selection(Box<Selection>),
    Page(SessionIdentityPage),
    Squad {
        plans: Box<[Plan; 2]>,
        result: Box<SessionSquad>,
    },
    OpponentTrialAdopted {
        index: usize,
        previous: Box<Plan>,
        plans: Box<[Plan; 2]>,
        result: Box<SessionSquad>,
    },
    SquadCandidates(Box<SessionSquadCandidates>),
    SquadLibrary(Box<SquadLibraryView>),
    TacticalLibrary(Box<TacticalLibraryView>),
    Tactical {
        plan: usize,
        result: Box<SessionTactical>,
    },
    SetPiece {
        plan: usize,
        result: Box<SessionSetPiece>,
    },
    Workbench(Box<WorkbenchView>),
    Matchday(Box<SessionMatchday>),
    OpponentComparison(Box<managerhub_save_session::SavedOpponentTrialComparison>),
    ReportExported {
        rows: usize,
    },
    ClubPlanning(Box<SessionClubPlanning>),
    Scout(Box<SessionScout>),
    ScoutLibrary(Box<ScoutLibraryView>),
    Development(Box<SessionDevelopment>),
    DevelopmentLibrary(Box<LibraryView>),
    Inspection(Box<Inspection>),
    Preview(DraftPreview),
    Preset {
        preset: String,
        result: Box<BatchPreview>,
    },
    Mass(Box<BatchPreview>),
    DraftPage(DraftPage),
    Closed,
}
