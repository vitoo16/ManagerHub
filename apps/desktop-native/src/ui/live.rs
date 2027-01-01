//! Live FM2013 workspace state, tab orchestration, and live editor controls.
use super::*;
use chrono::{Datelike, NaiveDate};
#[cfg(test)]
use managerhub_fm_live::SeasonStatLine;
use managerhub_fm_live::{
    Admission, AttributeCategory, CandidateKind, CandidatePlayer, ClubRelation,
    ContractObservation, LiveError, Observation, ObservationCheck, ObservationMode,
    ObservationTicket, ObservedClub,
};
use managerhub_save_session::live_stats::StatKind;

mod analysis;
mod apply_dock;
mod assistant;
mod audit_log;
mod browse;
mod chrome;
mod club_meta_panel;
mod club_modules;
mod context_menu;
mod custom_presets;
mod direct_inputs;
mod dynamic_ca_export;
mod entity_edit;
mod entity_panels;
mod finder;
mod freeze;
mod game_switcher;
mod graph;
mod growth_tracker;
mod list_selection;
mod mass_live;
mod matchday_hud;
mod person_meta_panel;
mod personal;
mod player_clone;
mod player_detail;
mod player_dev_tracker;
mod player_view;
mod ppm;
mod preflight;
mod presets;
mod profiles;
mod queries;
mod quick_search;
mod radar;
mod recruitment;
mod scout_table;
mod squad_map;
mod squad_ops;
mod staff;
mod staff_bulk_ops;
mod staff_table;
mod watch;

pub(super) use presets::StaffPresetRole;

const LIVE_PAGE_SIZE: usize = 25;
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

fn contract_date_is_unset(date: NaiveDate) -> bool {
    // FM2013 uses dates in 1900 as placeholders, including for youth contract expiry.
    date.year() <= 1900
}

fn single_linked_expiry(
    contracts: Option<&ContractObservation>,
    link: Option<&managerhub_fm_live::ClubLink>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let ContractObservation::Observed(records) = contracts? else {
        return None;
    };
    let [contract] = records.as_slice() else {
        return None;
    };
    if contract.club()? != link?.club() || contract.start_date().is_some_and(|date| date > today) {
        return None;
    }
    contract
        .expiry_date()
        .filter(|date| !contract_date_is_unset(*date) && *date >= today)
}

fn contract_date_text(date: Option<NaiveDate>, unavailable: &str) -> String {
    date.filter(|date| !contract_date_is_unset(*date))
        .map_or_else(|| unavailable.into(), |date| date.to_string())
}

#[cfg(test)]
fn season_stat_text(line: SeasonStatLine, penalties_label: &str) -> String {
    if line == SeasonStatLine::default() {
        return "Apps 0".into();
    }
    let avg = line
        .average_rating()
        .map(|rating| format!("{rating:.2}"))
        .unwrap_or_else(|| "—".into());
    let apps = if line.subs > 0 {
        format!("{} ({})", line.starts, line.subs)
    } else {
        format!("{}", line.starts)
    };
    let goalkeeper = if line.clean_sheets > 0 || line.goals_conceded > 0 {
        format!(" · CS {} · Conc {}", line.clean_sheets, line.goals_conceded)
    } else {
        String::new()
    };
    format!(
        "Apps {apps} · G {} · A {} · Min {} · Avg {avg} · YC {} · RC {} · PoM {}{goalkeeper} · {penalties_label} {}/{}",
        line.goals,
        line.assists,
        line.minutes,
        line.yellow_cards,
        line.red_cards,
        line.player_of_match,
        line.penalties_scored,
        line.penalties_taken,
    )
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LiveTab {
    #[default]
    Overview,
    Attributes,
    Traits,
    Tactics,
    Compare,
    Season,
    Contract,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui) enum LiveObject {
    Personal,
    #[default]
    Player,
    Staff,
    Club,
    Team,
    Stadium,
    Nation,
    Competition,
    Assistant,
    Dashboard,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ClubTab {
    #[default]
    LinkedPlayers,
    Staff,
    Stadium,
    Overview,
    Squad,
    Finance,
    Facilities,
    Season,
    Contracts,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum StaffTab {
    #[default]
    Overview,
    Coaching,
    Contract,
    Season,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TacticsSubTab {
    #[default]
    PositionsAndRoles,
    Development,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) enum OpenTab {
    Search(LiveObject),
    Player(u32),
    Staff(u32),
    Club(u32),
    Stadium(u32),
}

impl OpenTab {
    pub(super) fn uid(self) -> u32 {
        match self {
            Self::Search(_) => 0,
            Self::Player(id) | Self::Staff(id) | Self::Club(id) | Self::Stadium(id) => id,
        }
    }
}

pub(super) struct LiveControls {
    pub(super) search: Entity<InputState>,
    pub(super) club_search: Entity<InputState>,
    pub(super) staff_search: Entity<InputState>,
    pub(super) stadium_search: Entity<InputState>,
    pub(super) nation_search: Entity<InputState>,
    pub(super) comp_search: Entity<InputState>,
    pub(super) team_search: Entity<InputState>,
    direct_inputs: direct_inputs::DirectNumericInputs,
    mass_inputs: mass_live::MassEditInputs,
    search_language: Option<Language>,
    staff_offset: usize,
    staff_selected: Option<u32>,
    staff_tab: StaffTab,
    stadium_offset: usize,
    stadium_selected: Option<u32>,
    nation_offset: usize,
    nation_selected: Option<u32>,
    comp_offset: usize,
    comp_selected: Option<u32>,
    team_offset: usize,
    team_selected: Option<u32>,
    pub(super) stats: super::live_stats::StatsControls,
    pub(in crate::ui) object: LiveObject,
    player_view_mode: scout_table::PlayerViewMode,
    scout_table: scout_table::ScoutTableState,
    staff_view_mode: staff_table::StaffViewMode,
    staff_table: staff_table::StaffTableState,
    pub(in crate::ui) quick_search: quick_search::QuickSearchState,
    pub(in crate::ui) audit_log: audit_log::LiveAuditState,
    pub(in crate::ui) custom_presets: custom_presets::CustomPresetState,
    personal_tab: personal::PersonalTab,
    pub(in crate::ui) personal_manager_index: usize,
    personal_club_override: Option<u32>,
    personal_squad_offset: usize,
    personal_squad_selected: std::collections::BTreeSet<u32>,
    club_staff_selected: std::collections::BTreeSet<u32>,
    active_list_target: std::cell::RefCell<list_selection::ActiveListTarget>,
    squad_sort: personal::SquadSort,
    personal_scroll: gpui_kit::gpui::ScrollHandle,
    squad_map: squad_map::SquadMapState,
    pub(in crate::ui) list_collapsed: bool,
    pub(in crate::ui) matchday_hud: bool,
    compact_detail: bool,
    squad_cache: std::collections::BTreeMap<u32, CandidatePlayer>,
    squad_roles: std::collections::BTreeMap<u32, String>,
    squad_cache_key: Option<(u64, u32)>,
    squad_cache_loading: bool,
    staff_meta_cache: Option<(u64, u32, managerhub_fm_live::PersonMeta)>,
    staff_meta_loading: Option<(u64, u32)>,
    club_meta_cache: Option<(u64, u32, managerhub_fm_live::ClubMeta)>,
    club_meta_loading: Option<(u64, u32)>,
    pub(super) batch_receipts: Vec<managerhub_fm_live::writer::CompensationReceipt>,
    club_offset: usize,
    club_selected: Option<u32>,
    club_tab: ClubTab,
    club_formation: managerhub_domain::squad::Formation,
    club_players_offset: usize,
    draft_offset: usize,
    offset: usize,
    selected: Option<u32>,
    open_tabs: Vec<OpenTab>,
    pub(in crate::ui) tab_context_menu: Option<(OpenTab, f32, f32)>,
    pub(in crate::ui::live) entity_context_menu:
        Option<(context_menu::ContextMenuTarget, f32, f32)>,
    draft_edits: std::collections::BTreeMap<(u32, String), i32>,
    draft_text_edits: std::collections::BTreeMap<(u32, String), String>,
    review: preflight::Review,
    freeze: freeze::FreezeState,
    growth: growth_tracker::GrowthTrackerState,
    cloned_template: Option<player_clone::PlayerTemplate>,
    entity_editor: entity_edit::EntityEditorState,
    apply_notice: Option<String>,
    staff_preset_role: StaffPresetRole,
    analysis: analysis::LiveAnalysisState,
    tab: LiveTab,
    tactics_subtab: TacticsSubTab,
    ppm_filter: ppm::PpmFilter,
    ppm_search: Entity<InputState>,
    watch_cancel: Option<Arc<AtomicBool>>,
    check_matched: bool,
    pub(in crate::ui) stale: Option<(ObservationTicket, ObservationCheck)>,
    queries: queries::LiveQueries,
    recruitment: recruitment::RecruitmentControls,
    assistant: assistant::AssistantState,
    pub(in crate::ui) game_switcher: game_switcher::GameSwitcherState,
}

impl LiveControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            search: cx.new(|cx| InputState::new(window, cx)),
            club_search: cx.new(|cx| InputState::new(window, cx)),
            staff_search: cx.new(|cx| InputState::new(window, cx)),
            stadium_search: cx.new(|cx| InputState::new(window, cx)),
            nation_search: cx.new(|cx| InputState::new(window, cx)),
            comp_search: cx.new(|cx| InputState::new(window, cx)),
            team_search: cx.new(|cx| InputState::new(window, cx)),
            direct_inputs: direct_inputs::DirectNumericInputs::new(window, cx),
            mass_inputs: mass_live::MassEditInputs::new(window, cx),
            search_language: None,
            staff_offset: 0,
            staff_selected: None,
            staff_tab: StaffTab::Overview,
            stadium_offset: 0,
            stadium_selected: None,
            nation_offset: 0,
            nation_selected: None,
            comp_offset: 0,
            comp_selected: None,
            team_offset: 0,
            team_selected: None,
            stats: super::live_stats::StatsControls::new(window, cx),
            object: LiveObject::Player,
            player_view_mode: scout_table::PlayerViewMode::ScoutTable,
            scout_table: scout_table::ScoutTableState::new(window, cx),
            staff_view_mode: staff_table::StaffViewMode::FilterTable,
            staff_table: staff_table::StaffTableState::new(window, cx),
            quick_search: quick_search::QuickSearchState::new(window, cx),
            audit_log: audit_log::LiveAuditState::default(),
            custom_presets: custom_presets::CustomPresetState::new(window, cx),
            personal_tab: personal::PersonalTab::Manager,
            personal_manager_index: 0,
            personal_club_override: None,
            personal_squad_offset: 0,
            personal_squad_selected: std::collections::BTreeSet::new(),
            club_staff_selected: std::collections::BTreeSet::new(),
            active_list_target: std::cell::RefCell::new(list_selection::ActiveListTarget::default()),
            squad_sort: personal::SquadSort::POS_ASC,
            personal_scroll: gpui_kit::gpui::ScrollHandle::new(),
            squad_map: squad_map::SquadMapState::default(),
            list_collapsed: false,
            matchday_hud: false,
            compact_detail: false,
            squad_cache: std::collections::BTreeMap::new(),
            squad_roles: std::collections::BTreeMap::new(),
            squad_cache_key: None,
            squad_cache_loading: false,
            staff_meta_cache: None,
            staff_meta_loading: None,
            club_meta_cache: None,
            club_meta_loading: None,
            batch_receipts: Vec::new(),
            club_offset: 0,
            club_selected: None,
            club_tab: ClubTab::LinkedPlayers,
            club_formation: managerhub_domain::squad::Formation::FourThreeThree,
            club_players_offset: 0,
            draft_offset: 0,
            offset: 0,
            selected: None,
            open_tabs: Vec::new(),
            tab_context_menu: None,
            entity_context_menu: None,
            draft_edits: std::collections::BTreeMap::new(),
            draft_text_edits: std::collections::BTreeMap::new(),
            review: preflight::Review::default(),
            freeze: freeze::FreezeState::default(),
            growth: growth_tracker::GrowthTrackerState::default(),
            cloned_template: None,
            entity_editor: entity_edit::EntityEditorState::default(),
            apply_notice: None,
            staff_preset_role: StaffPresetRole::Physio,
            analysis: analysis::LiveAnalysisState::default(),
            tab: LiveTab::Overview,
            tactics_subtab: TacticsSubTab::PositionsAndRoles,
            ppm_filter: ppm::PpmFilter::default(),
            ppm_search: cx.new(|cx| InputState::new(window, cx)),
            watch_cancel: None,
            check_matched: false,
            stale: None,
            queries: queries::LiveQueries::default(),
            recruitment: recruitment::RecruitmentControls::default(),
            assistant: assistant::AssistantState::new(window, cx),
            game_switcher: game_switcher::GameSwitcherState::default(),
        }
    }
    pub(super) fn localize_search(
        &mut self,
        language: Language,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        if self.search_language == Some(language) {
            return;
        }
        self.search_language = Some(language);
        for (input, english, vietnamese) in [
            (&self.search, "Name / UID (uid:123)", "Tên / UID (uid:123)"),
            (&self.club_search, "Club / UID", "CLB / UID"),
            (&self.staff_search, "Staff / UID", "Nhân sự / UID"),
            (&self.stadium_search, "Stadium / UID", "Sân vận động / UID"),
            (&self.nation_search, "Nation / UID", "Quốc gia / UID"),
            (&self.comp_search, "Competition / UID", "Giải đấu / UID"),
            (&self.team_search, "Team / Club / UID", "Đội / CLB / UID"),
            (
                &self.scout_table.filter_input,
                "Filter name or club…",
                "Lọc tên cầu thủ hoặc CLB…",
            ),
            (
                &self.staff_table.inputs.query,
                "Filter staff name, club, or UID…",
                "Lọc tên nhân sự, CLB hoặc UID…",
            ),
            (
                &self.quick_search.input,
                "Search Players, Clubs, Staff, Stadiums, #UID…",
                "Tìm Cầu thủ, CLB, Nhân sự, Sân VĐ, #UID…",
            ),
            (
                &self.ppm_search,
                "Search player traits (e.g. curls, killer, offside…)",
                "Tìm thói quen thi đấu (vd: cua long, choc khe, sut xa…)",
            ),
            (
                &self.custom_presets.name_input,
                "Preset name (e.g. Pressing Striker)…",
                "Tên preset (vd: Tiền đạo Pressing)…",
            ),
            (
                &self.custom_presets.import_input,
                "Paste preset JSON to import…",
                "Dán chuỗi JSON preset để nhập…",
            ),
            (
                &self.scout_table.save_filter_input,
                "Save filter preset name…",
                "Đặt tên bộ lọc để lưu…",
            ),
        ] {
            input.update(cx, |state, cx| {
                state.set_placeholder(language.text(english, vietnamese), window, cx);
            });
        }
        self.direct_inputs.localize(language, window, cx);
        self.mass_inputs.localize(language, window, cx);
    }

    pub(super) fn reset_player(&mut self) {
        self.draft_changed();
        self.queries.reset_search();
        self.stats.cancel();
        self.offset = 0;
        self.selected = None;
        self.tab = LiveTab::Overview;
    }

    pub(super) fn reset_club(&mut self) {
        self.stats.cancel();
        self.club_offset = 0;
        self.club_selected = None;
        self.club_tab = ClubTab::LinkedPlayers;
        self.club_formation = managerhub_domain::squad::Formation::FourThreeThree;
        self.club_players_offset = 0;
        self.club_staff_selected.clear();
    }

    pub(super) fn reset_staff(&mut self) {
        self.stats.cancel();
        self.staff_offset = 0;
        self.staff_selected = None;
        self.staff_tab = StaffTab::Overview;
    }

    pub(super) fn reset_stadium(&mut self) {
        self.stats.cancel();
        self.stadium_offset = 0;
        self.stadium_selected = None;
    }

    pub(super) fn reset_nation(&mut self) {
        self.stats.cancel();
        self.nation_offset = 0;
        self.nation_selected = None;
    }

    pub(super) fn reset_comp(&mut self) {
        self.stats.cancel();
        self.comp_offset = 0;
        self.comp_selected = None;
    }

    pub(super) fn reset_team(&mut self) {
        self.stats.cancel();
        self.team_offset = 0;
        self.team_selected = None;
    }

    fn open_nation(&mut self, uid: u32) {
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Nation;
        self.nation_selected = Some(uid);
    }

    pub(super) fn has_unsaved_edits(&self) -> bool {
        !self.draft_edits.is_empty()
            || !self.draft_text_edits.is_empty()
            || self.entity_editor.has_drafts()
    }

    pub(in crate::ui) fn close_all_overlays(&mut self) {
        self.quick_search.close();
        self.audit_log.close();
        self.custom_presets.close();
        self.game_switcher.close();
        self.tab_context_menu = None;
        self.entity_context_menu = None;
    }

    pub(in crate::ui) fn has_open_overlay(&self) -> bool {
        self.quick_search.open
            || self.audit_log.open
            || self.custom_presets.open
            || self.game_switcher.open
            || self.tab_context_menu.is_some()
            || self.entity_context_menu.is_some()
    }

    pub(in crate::ui) fn toggle_quick_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        self.audit_log.close();
        self.custom_presets.close();
        self.quick_search.toggle(window, cx);
    }

    pub(in crate::ui) fn toggle_audit_drawer(&mut self) {
        self.quick_search.close();
        self.custom_presets.close();
        self.audit_log.toggle();
    }

    pub(in crate::ui) fn open_custom_presets(&mut self) {
        self.quick_search.close();
        self.audit_log.close();
        self.custom_presets.open_panel();
    }

    pub(in crate::ui) fn toggle_matchday_hud(&mut self) {
        self.close_all_overlays();
        self.matchday_hud = !self.matchday_hud;
        self.squad_cache_key = None;
    }

    pub(in crate::ui) fn apply_notice(&self) -> Option<&str> {
        self.apply_notice.as_deref()
    }

    pub(in crate::ui) fn set_apply_notice(&mut self, msg: String) {
        self.apply_notice = Some(msg);
    }

    pub(in crate::ui) fn active_freeze_count(&self) -> usize {
        self.freeze.entries.len()
    }

    pub(in crate::ui) fn is_matchday_guard_enabled(&self) -> bool {
        self.freeze.guard.enabled
    }

    /// Soft refresh when FM2013 advances its in-game date or user clicks Refresh:
    /// clears stale caches and stops the old watcher while PRESERVING open tabs,
    /// active screen, selected player/club/staff/stadium, and manager context.
    pub(in crate::ui) fn prepare_soft_refresh(&mut self) {
        self.cancel_watch();
        self.stale = None;
        self.check_matched = false;
        self.queries.clear();
        self.squad_cache.clear();
        self.squad_roles.clear();
        self.squad_cache_key = None;
        self.staff_meta_cache = None;
        self.staff_meta_loading = None;
        self.club_meta_cache = None;
        self.club_meta_loading = None;
        self.assistant.reset();
        self.squad_cache_loading = false;
        self.scout_table.invalidate();
        self.assistant.invalidate();
        self.quick_search.close();
        self.tab_context_menu = None;
        self.entity_context_menu = None;
        self.review.cancel();
        self.batch_receipts.clear();
    }

    /// After a refreshed observation arrives, drop any open/selected UID that no
    /// longer exists in the refreshed roster while keeping everything else intact.
    pub(in crate::ui) fn prune_missing_selection(
        &mut self,
        roster: &managerhub_fm_live::RosterObservation,
    ) {
        if self
            .selected
            .is_some_and(|uid| roster.player(uid).is_none())
        {
            self.selected = None;
        }
        if self
            .club_selected
            .is_some_and(|uid| roster.clubs().club(uid).is_none())
        {
            self.club_selected = None;
        }
        if self
            .staff_selected
            .is_some_and(|uid| roster.staff(uid).is_none())
        {
            self.staff_selected = None;
        }
        if self
            .stadium_selected
            .is_some_and(|uid| !roster.stadiums().iter().any(|s| s.uid() == uid))
        {
            self.stadium_selected = None;
        }
        self.open_tabs.retain(|tab| match *tab {
            OpenTab::Search(_) => true,
            OpenTab::Player(uid) => roster.player(uid).is_some(),
            OpenTab::Staff(uid) => roster.staff(uid).is_some(),
            OpenTab::Club(uid) => roster.clubs().club(uid).is_some(),
            OpenTab::Stadium(uid) => roster.stadiums().iter().any(|s| s.uid() == uid),
        });
    }

    pub(super) fn open_personal_on_connect(&mut self) {
        if self.selected.is_none()
            && self.club_selected.is_none()
            && self.staff_selected.is_none()
            && self.stadium_selected.is_none()
        {
            self.object = LiveObject::Personal;
            self.personal_tab = personal::PersonalTab::Manager;
            self.personal_manager_index = 0;
            self.personal_club_override = None;
            self.personal_squad_offset = 0;
        }
    }

    fn reset(&mut self) {
        self.reset_player();
        self.entity_editor.reset();
        self.audit_log.clear();
        self.custom_presets.close();
        self.matchday_hud = false;
        self.open_tabs.clear();
        self.tab_context_menu = None;
        self.entity_context_menu = None;
        self.squad_cache.clear();
        self.squad_roles.clear();
        self.squad_cache_key = None;
        self.staff_meta_cache = None;
        self.staff_meta_loading = None;
        self.club_meta_cache = None;
        self.club_meta_loading = None;
        self.assistant.reset();
        self.squad_cache_loading = false;
        self.scout_table.invalidate();
        self.assistant.invalidate();
        self.quick_search.close();
        self.batch_receipts.clear();
        self.draft_offset = 0;
        self.review.cancel();
        self.review = preflight::Review::default();
        self.freeze.clear();
        self.cloned_template = None;
        self.draft_edits.clear();
        self.draft_text_edits.clear();
        self.apply_notice = None;

        self.analysis.invalidate();
        self.reset_club();
        self.reset_staff();
        self.player_view_mode = scout_table::PlayerViewMode::ScoutTable;
        self.staff_view_mode = staff_table::StaffViewMode::FilterTable;
        self.staff_table.clear_selection();
        self.reset_stadium();
        self.reset_nation();
        self.reset_comp();
        self.reset_team();
        self.personal_tab = personal::PersonalTab::Manager;
        self.personal_manager_index = 0;
        self.personal_club_override = None;
        self.personal_squad_offset = 0;
        self.personal_squad_selected.clear();
        self.club_staff_selected.clear();
        self.squad_sort = personal::SquadSort::POS_ASC;
        self.squad_map.reset_for_new_session();
        self.list_collapsed = false;
        self.object = LiveObject::Player;
        self.compact_detail = false;
    }

    fn push_tab(&mut self, tab: OpenTab) {
        if !self.open_tabs.contains(&tab) {
            if self.open_tabs.len() >= 10 {
                let oldest = self.open_tabs.remove(0);
                self.release_profile(oldest);
            }
            self.open_tabs.push(tab);
        }
    }

    /// Preserves the active Search / Browse screen as its own tab before opening a clicked
    /// entity profile in a new tab beside it (so Search results are never overwritten).
    fn preserve_search_tab(&mut self) {
        let search_tab = match self.object {
            LiveObject::Player
                if self.player_view_mode == scout_table::PlayerViewMode::ScoutTable
                    || self.selected.is_none() =>
            {
                Some(OpenTab::Search(LiveObject::Player))
            }
            LiveObject::Staff
                if self.staff_view_mode == staff_table::StaffViewMode::FilterTable
                    || self.staff_selected.is_none() =>
            {
                Some(OpenTab::Search(LiveObject::Staff))
            }
            LiveObject::Club if self.club_selected.is_none() => {
                Some(OpenTab::Search(LiveObject::Club))
            }
            LiveObject::Stadium if self.stadium_selected.is_none() => {
                Some(OpenTab::Search(LiveObject::Stadium))
            }
            _ => None,
        };
        if let Some(tab) = search_tab {
            self.push_tab(tab);
        }
    }

    fn activate_tab(&mut self, tab: OpenTab) {
        self.tab_context_menu = None;
        self.queries.cancel_pending_open();
        if self.active_profile() == Some(tab) {
            self.compact_detail = !matches!(tab, OpenTab::Search(_));
            return;
        }
        match tab {
            OpenTab::Search(obj) => {
                self.stats.cancel();
                self.object = obj;
                self.compact_detail = false;
                match obj {
                    LiveObject::Player => {
                        self.player_view_mode = scout_table::PlayerViewMode::ScoutTable;
                    }
                    LiveObject::Staff => {
                        self.staff_view_mode = staff_table::StaffViewMode::FilterTable;
                    }
                    LiveObject::Club => self.club_selected = None,
                    LiveObject::Stadium => self.stadium_selected = None,
                    _ => {}
                }
            }
            OpenTab::Player(uid) => self.open_player(uid),
            OpenTab::Staff(uid) => self.open_staff(uid),
            OpenTab::Club(uid) => self.open_club(uid),
            OpenTab::Stadium(uid) => self.open_stadium(uid),
        }
    }

    fn close_tab(&mut self, tab: OpenTab) {
        self.tab_context_menu = None;
        self.queries.cancel_pending_open();
        self.open_tabs.retain(|&t| t != tab);
        let was_active = self.active_profile() == Some(tab);
        self.release_profile(tab);
        if was_active {
            self.stats.cancel();
            if let Some(prev) = self.open_tabs.last().copied() {
                self.activate_tab(prev);
            } else {
                self.compact_detail = false;
            }
        }
    }

    pub(super) fn close_other_tabs(&mut self, keep: OpenTab) {
        self.tab_context_menu = None;
        self.queries.cancel_pending_open();
        let removed: Vec<OpenTab> = self
            .open_tabs
            .iter()
            .copied()
            .filter(|&t| t != keep)
            .collect();
        self.open_tabs.retain(|&t| t == keep);
        for tab in removed {
            self.release_profile(tab);
        }
        if self.active_profile() != Some(keep) {
            self.activate_tab(keep);
        }
    }

    pub(super) fn close_tabs_to_right(&mut self, anchor: OpenTab) {
        self.tab_context_menu = None;
        self.queries.cancel_pending_open();
        let Some(pos) = self.open_tabs.iter().position(|&t| t == anchor) else {
            return;
        };
        let removed: Vec<OpenTab> = self.open_tabs.drain((pos + 1)..).collect();
        let active = self.active_profile();
        let active_removed = active.is_some_and(|a| removed.contains(&a));
        for tab in removed {
            self.release_profile(tab);
        }
        if active_removed {
            self.stats.cancel();
            self.activate_tab(anchor);
        }
    }

    pub(super) fn close_all_tabs(&mut self) {
        self.tab_context_menu = None;
        self.queries.cancel_pending_open();
        let removed = std::mem::take(&mut self.open_tabs);
        for tab in removed {
            self.release_profile(tab);
        }
        self.stats.cancel();
        self.compact_detail = false;
    }

    fn release_profile(&mut self, tab: OpenTab) {
        if let OpenTab::Player(uid) = tab {
            self.analysis.forget_player(uid);
        }
        match tab {
            OpenTab::Player(uid) if self.selected == Some(uid) => self.selected = None,
            OpenTab::Staff(uid) if self.staff_selected == Some(uid) => self.staff_selected = None,
            OpenTab::Club(uid) if self.club_selected == Some(uid) => self.club_selected = None,
            OpenTab::Stadium(uid) if self.stadium_selected == Some(uid) => {
                self.stadium_selected = None
            }
            _ => {}
        }
    }

    fn open_club(&mut self, uid: u32) {
        self.preserve_search_tab();
        let changed = self.club_selected != Some(uid);
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Club;
        self.club_selected = Some(uid);
        self.club_tab = ClubTab::LinkedPlayers;
        self.club_players_offset = 0;
        if changed {
            self.personal_squad_selected.clear();
            self.club_staff_selected.clear();
            self.squad_cache_key = None;
        }
        self.push_tab(OpenTab::Club(uid));
    }

    fn open_staff(&mut self, uid: u32) {
        self.preserve_search_tab();
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Staff;
        self.staff_view_mode = staff_table::StaffViewMode::Profile;
        self.staff_selected = Some(uid);
        self.staff_tab = StaffTab::Overview;
        self.push_tab(OpenTab::Staff(uid));
    }

    fn open_stadium(&mut self, uid: u32) {
        self.preserve_search_tab();
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Stadium;
        self.stadium_selected = Some(uid);
        self.push_tab(OpenTab::Stadium(uid));
    }

    fn open_player(&mut self, uid: u32) {
        self.preserve_search_tab();
        if self.selected != Some(uid) {
            self.draft_changed();
        }
        self.queries.cancel_pending_open();
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Player;
        self.player_view_mode = scout_table::PlayerViewMode::Profile;
        self.selected = Some(uid);
        self.push_tab(OpenTab::Player(uid));
    }

    pub(super) fn draft_value(&self, uid: u32, key: &str, base: i32) -> i32 {
        let k = (uid, key.to_owned());
        self.draft_edits.get(&k).copied().unwrap_or(base)
    }

    fn before_draft_change(&mut self, uid: u32) {
        self.review.history.begin_edit(
            uid,
            &mut self.review.originals,
            &mut self.draft_edits,
            &self.draft_text_edits,
        );
        self.draft_changed();
    }

    pub(super) fn set_draft_value(
        &mut self,
        uid: u32,
        key: String,
        base: i32,
        next: i32,
        min: i32,
        max: i32,
    ) {
        let clamped = next.clamp(min, max);
        if self.draft_value(uid, &key, base) == clamped {
            return;
        }
        self.before_draft_change(uid);
        let k = (uid, key);
        let original = *self.review.originals.entry(k.clone()).or_insert(base);
        if clamped == original {
            self.review.originals.remove(&k);
            self.draft_edits.remove(&k);
        } else {
            self.draft_edits.insert(k, clamped);
        }
    }

    pub(super) fn player_draft_count(&self, uid: u32) -> usize {
        self.draft_edits.keys().filter(|(id, _)| *id == uid).count()
            + self
                .draft_text_edits
                .keys()
                .filter(|(id, _)| *id == uid)
                .count()
    }

    pub(super) fn total_draft_count(&self) -> usize {
        self.draft_edits.len() + self.draft_text_edits.len()
    }

    pub(super) fn first_pending_player_uid(&self) -> Option<u32> {
        self.draft_edits
            .keys()
            .next()
            .or_else(|| self.draft_text_edits.keys().next())
            .map(|(uid, _)| *uid)
    }

    pub(super) fn clear_player_drafts(&mut self, uid: u32) {
        self.before_draft_change(uid);
        self.review.originals.retain(|(id, _), _| *id != uid);
        self.draft_edits.retain(|(id, _), _| *id != uid);
        self.draft_text_edits.retain(|(id, _), _| *id != uid);
    }

    /// Applies a verified live-writable player preset as one atomic undo step while preserving
    /// each field's true original observation for `Ctrl+S` preflight and `LiveWriter` CAS guards.
    pub(super) fn apply_player_quick_preset(
        &mut self,
        uid: u32,
        edits: &[(String, i32, i32)],
    ) -> usize {
        if edits.is_empty() {
            return 0;
        }
        self.before_draft_change(uid);
        let mut applied = 0;
        for (key, base, target) in edits {
            let k = (uid, key.clone());
            let original = *self.review.originals.entry(k.clone()).or_insert(*base);
            if *target == original {
                self.review.originals.remove(&k);
                self.draft_edits.remove(&k);
            } else {
                self.draft_edits.insert(k, *target);
                applied += 1;
            }
        }
        applied
    }

    pub(super) fn cancel_watch(&mut self) {
        self.review.cancel();
        self.queries.clear();
        if let Some(cancel) = self.watch_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.recruitment = Default::default();
        self.cancel_watch();
        self.reset();
        self.check_matched = false;
        self.stale = None;
    }
}
