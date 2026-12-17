//! Address-free read-only inspection of one bounded observation. Never an active career.
use super::*;
use managerhub_fm_live::{
    Admission, AttributeCategory, CandidateKind, CandidatePlayer, ClubRelation,
    ContractObservation, LiveError, Observation, ObservationCheck, ObservationMode,
    ObservationTicket, ObservedClub, ScanStop,
};
use managerhub_save_session::live_stats::StatKind;

mod analysis;
mod club_modules;
mod graph;
mod staff;

const LIVE_PAGE_SIZE: usize = 25;
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LiveTab {
    #[default]
    Overview,
    Attributes,
    Tactics,
    Compare,
    Season,
    Contract,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum StaffPresetRole {
    #[default]
    Physio,
    Scout,
    FitnessCoach,
    GkCoach,
    Coach,
    AssistantManager,
    Manager,
    DirectorOfFootball,
}

impl StaffPresetRole {
    pub(super) const ALL: [Self; 8] = [
        Self::Physio,
        Self::Scout,
        Self::FitnessCoach,
        Self::GkCoach,
        Self::Coach,
        Self::AssistantManager,
        Self::Manager,
        Self::DirectorOfFootball,
    ];

    pub(super) fn label(self, vi: bool) -> &'static str {
        match self {
            Self::Physio => {
                if vi {
                    "Vật lý trị liệu (Physio)"
                } else {
                    "Physio"
                }
            }
            Self::Scout => {
                if vi {
                    "Tuyển trạch viên (Scout)"
                } else {
                    "Scout"
                }
            }
            Self::FitnessCoach => {
                if vi {
                    "HLV Thể lực"
                } else {
                    "Fitness Coach"
                }
            }
            Self::GkCoach => {
                if vi {
                    "HLV Thủ môn"
                } else {
                    "Goalkeeping Coach"
                }
            }
            Self::Coach => {
                if vi {
                    "HLV Chuyên môn (Coach)"
                } else {
                    "Coach"
                }
            }
            Self::AssistantManager => {
                if vi {
                    "Trợ lý HLV"
                } else {
                    "Assistant Manager"
                }
            }
            Self::Manager => {
                if vi {
                    "HLV Trưởng (Manager)"
                } else {
                    "Manager"
                }
            }
            Self::DirectorOfFootball => {
                if vi {
                    "Giám đốc bóng đá (DoF)"
                } else {
                    "Director of Football"
                }
            }
        }
    }

    /// Role-safe attributes boosted to 20/20 (plus CA/PA=200). All other staff attributes remain untouched.
    pub(super) fn boosted_attributes(
        self,
    ) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Self::Physio => &[("staff:physiotherapy", "Physiotherapy", "Vật lý trị liệu")],
            Self::Scout => &[
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                ("staff:adaptability", "Adaptability", "Thích nghi"),
                ("staff:determination", "Determination", "Quyết tâm"),
            ],
            Self::FitnessCoach => &[
                ("staff:fitness", "Fitness", "Thể lực"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::GkCoach => &[
                ("staff:goalkeepers", "Goalkeepers", "Thủ môn"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::Coach => &[
                ("staff:attacking", "Attacking", "Tấn công"),
                ("staff:defending", "Defending", "Phòng ngự"),
                ("staff:tactical", "Tactical", "Chiến thuật"),
                ("staff:technical", "Technical", "Kỹ thuật"),
                ("staff:mental", "Mental", "Tinh thần"),
                ("staff:youngsters", "Working with Youngsters", "Đào tạo trẻ"),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::AssistantManager | Self::Manager => &[
                ("staff:attacking", "Attacking", "Tấn công"),
                ("staff:defending", "Defending", "Phòng ngự"),
                ("staff:tactical", "Tactical", "Chiến thuật"),
                ("staff:technical", "Technical", "Kỹ thuật"),
                ("staff:mental", "Mental", "Tinh thần"),
                ("staff:youngsters", "Working with Youngsters", "Đào tạo trẻ"),
                (
                    "staff:people_management",
                    "People Management",
                    "Quản lý nhân sự",
                ),
                (
                    "staff:tactical_knowledge",
                    "Tactical Knowledge",
                    "Kiến thức chiến thuật",
                ),
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:discipline", "Level of Discipline", "Kỷ luật"),
                ("staff:motivating", "Motivating", "Động viên"),
            ],
            Self::DirectorOfFootball => &[
                (
                    "staff:judging_ability",
                    "Judging Player Ability",
                    "Đánh giá năng lực",
                ),
                (
                    "staff:judging_potential",
                    "Judging Player Potential",
                    "Đánh giá tiềm năng",
                ),
                (
                    "staff:people_management",
                    "People Management",
                    "Quản lý nhân sự",
                ),
                ("staff:determination", "Determination", "Quyết tâm"),
                ("staff:adaptability", "Adaptability", "Thích nghi"),
            ],
        }
    }

    pub(super) fn preserved_summary(self, vi: bool) -> &'static str {
        match self {
            Self::Physio => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Huấn luyện, Chiến thuật, Tuyển trạch"
                } else {
                    "Preserved untouched: People Management, Coaching, Tactical, Scouting"
                }
            }
            Self::Scout => {
                if vi {
                    "Giữ nguyên trạng: Huấn luyện, Quản lý nhân sự, Vật lý trị liệu"
                } else {
                    "Preserved untouched: Coaching, People Management, Physiotherapy"
                }
            }
            Self::FitnessCoach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Chiến thuật, Thủ môn, Vật lý trị liệu"
                } else {
                    "Preserved untouched: People Management, Tactical, Goalkeepers, Physiotherapy"
                }
            }
            Self::GkCoach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Thể lực, Tấn công/Phòng ngự, Vật lý trị liệu"
                } else {
                    "Preserved untouched: People Management, Fitness, Outfield Coaching, Physiotherapy"
                }
            }
            Self::Coach => {
                if vi {
                    "Giữ nguyên trạng: Quản lý nhân sự, Vật lý trị liệu, Tuyển trạch"
                } else {
                    "Preserved untouched: People Management, Physiotherapy, Scouting"
                }
            }
            Self::AssistantManager | Self::Manager => {
                if vi {
                    "Giữ nguyên trạng: Vật lý trị liệu, Thủ môn, Thể lực chuyên biệt"
                } else {
                    "Preserved untouched: Physiotherapy, Specialist GK/Fitness"
                }
            }
            Self::DirectorOfFootball => {
                if vi {
                    "Giữ nguyên trạng: Huấn luyện sân cỏ, Vật lý trị liệu"
                } else {
                    "Preserved untouched: Pitch Coaching, Physiotherapy"
                }
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LiveObject {
    #[default]
    Player,
    Staff,
    Club,
    Team,
    Stadium,
    Nation,
    Competition,
    Dashboard,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ClubTab {
    #[default]
    Overview,
    LinkedPlayers,
    Squad,
    Season,
    Contracts,
    Finance,
    Facilities,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum StaffTab {
    #[default]
    Overview,
    Coaching,
    Contract,
    Career,
    Season,
    Tactics,
    Editor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenTab {
    Player(u32),
    Staff(u32),
    Club(u32),
    Stadium(u32),
}

pub(super) struct LiveControls {
    pub(super) search: Entity<InputState>,
    pub(super) club_search: Entity<InputState>,
    pub(super) staff_search: Entity<InputState>,
    pub(super) stadium_search: Entity<InputState>,
    pub(super) nation_search: Entity<InputState>,
    pub(super) comp_search: Entity<InputState>,
    pub(super) team_search: Entity<InputState>,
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
    object: LiveObject,
    club_offset: usize,
    club_selected: Option<u32>,
    club_tab: ClubTab,
    club_formation: managerhub_domain::squad::Formation,
    club_players_offset: usize,
    offset: usize,
    selected: Option<u32>,
    open_tabs: Vec<OpenTab>,
    selected_position: Option<String>,
    selected_role_idx: usize,
    draft_edits: std::collections::BTreeMap<(u32, String), i32>,
    draft_text_edits: std::collections::BTreeMap<(u32, String), String>,
    saved_edits: std::collections::BTreeMap<(u32, String), i32>,
    saved_text_edits: std::collections::BTreeMap<(u32, String), String>,
    last_saved_notice: Option<String>,
    staff_preset_role: StaffPresetRole,
    live_notice: Option<String>,
    analysis: analysis::LiveAnalysisState,
    tab: LiveTab,
    watch_cancel: Option<Arc<AtomicBool>>,
    check_matched: bool,
    stale: Option<(ObservationTicket, ObservationCheck)>,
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
            club_offset: 0,
            club_selected: None,
            club_tab: ClubTab::Overview,
            club_formation: managerhub_domain::squad::Formation::FourThreeThree,
            club_players_offset: 0,
            offset: 0,
            selected: None,
            open_tabs: Vec::new(),
            selected_position: None,
            selected_role_idx: 0,
            draft_edits: std::collections::BTreeMap::new(),
            draft_text_edits: std::collections::BTreeMap::new(),
            saved_edits: std::collections::BTreeMap::new(),
            saved_text_edits: std::collections::BTreeMap::new(),
            last_saved_notice: None,
            staff_preset_role: StaffPresetRole::Physio,
            live_notice: None,
            analysis: analysis::LiveAnalysisState::default(),
            tab: LiveTab::Overview,
            watch_cancel: None,
            check_matched: false,
            stale: None,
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
            (&self.search, "Name / UID", "Tên / UID"),
            (&self.club_search, "Club / UID", "CLB / UID"),
            (&self.staff_search, "Staff / UID", "Nhân sự / UID"),
            (&self.stadium_search, "Stadium / UID", "Sân vận động / UID"),
            (&self.nation_search, "Nation / UID", "Quốc gia / UID"),
            (&self.comp_search, "Competition / UID", "Giải đấu / UID"),
            (&self.team_search, "Team / Club / UID", "Đội / CLB / UID"),
        ] {
            input.update(cx, |state, cx| {
                state.set_placeholder(language.text(english, vietnamese), window, cx);
            });
        }
    }

    pub(super) fn reset_player(&mut self) {
        self.stats.cancel();
        self.offset = 0;
        self.selected = None;
        self.open_tabs.clear();
        self.selected_position = None;
        self.selected_role_idx = 0;
        self.draft_edits.clear();
        self.draft_text_edits.clear();
        self.saved_edits.clear();
        self.saved_text_edits.clear();
        self.last_saved_notice = None;
        self.live_notice = None;
        self.tab = LiveTab::Overview;
    }

    pub(super) fn reset_club(&mut self) {
        self.stats.cancel();
        self.club_offset = 0;
        self.club_selected = None;
        self.club_tab = ClubTab::Overview;
        self.club_formation = managerhub_domain::squad::Formation::FourThreeThree;
        self.club_players_offset = 0;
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
        self.stats.cancel();
        self.object = LiveObject::Nation;
        self.nation_selected = Some(uid);
    }

    fn reset(&mut self) {
        self.reset_player();
        self.analysis.invalidate();
        self.reset_club();
        self.reset_staff();
        self.reset_stadium();
        self.reset_nation();
        self.reset_comp();
        self.reset_team();
        self.object = LiveObject::Player;
    }

    fn push_tab(&mut self, tab: OpenTab) {
        if !self.open_tabs.contains(&tab) {
            if self.open_tabs.len() >= 10 {
                self.open_tabs.remove(0);
            }
            self.open_tabs.push(tab);
        }
    }

    fn activate_tab(&mut self, tab: OpenTab) {
        match tab {
            OpenTab::Player(uid) => self.open_player(uid),
            OpenTab::Staff(uid) => self.open_staff(uid),
            OpenTab::Club(uid) => self.open_club(uid),
            OpenTab::Stadium(uid) => self.open_stadium(uid),
        }
    }

    fn close_tab(&mut self, tab: OpenTab) {
        self.open_tabs.retain(|&t| t != tab);
        let was_active = match tab {
            OpenTab::Player(uid) => self.object == LiveObject::Player && self.selected == Some(uid),
            OpenTab::Staff(uid) => {
                self.object == LiveObject::Staff && self.staff_selected == Some(uid)
            }
            OpenTab::Club(uid) => {
                self.object == LiveObject::Club && self.club_selected == Some(uid)
            }
            OpenTab::Stadium(uid) => {
                self.object == LiveObject::Stadium && self.stadium_selected == Some(uid)
            }
        };
        if was_active {
            if let Some(prev) = self.open_tabs.last().copied() {
                self.activate_tab(prev);
            } else {
                match tab {
                    OpenTab::Player(_) => self.selected = None,
                    OpenTab::Staff(_) => self.staff_selected = None,
                    OpenTab::Club(_) => self.club_selected = None,
                    OpenTab::Stadium(_) => self.stadium_selected = None,
                }
            }
        }
    }

    fn open_club(&mut self, uid: u32) {
        self.stats.cancel();
        self.object = LiveObject::Club;
        self.club_selected = Some(uid);
        self.club_tab = ClubTab::Overview;
        self.club_players_offset = 0;
        self.push_tab(OpenTab::Club(uid));
    }

    fn open_staff(&mut self, uid: u32) {
        self.stats.cancel();
        self.object = LiveObject::Staff;
        self.staff_selected = Some(uid);
        self.staff_tab = StaffTab::Overview;
        self.push_tab(OpenTab::Staff(uid));
    }

    fn open_stadium(&mut self, uid: u32) {
        self.stats.cancel();
        self.object = LiveObject::Stadium;
        self.stadium_selected = Some(uid);
        self.push_tab(OpenTab::Stadium(uid));
    }

    fn open_player(&mut self, uid: u32) {
        self.stats.cancel();
        self.object = LiveObject::Player;
        if self.selected != Some(uid) {
            self.analysis.dev.reset_scenario();
            self.selected_position = None;
            self.selected_role_idx = 0;
        }
        self.selected = Some(uid);
        self.push_tab(OpenTab::Player(uid));
    }

    pub(super) fn draft_value(&self, uid: u32, key: &str, base: i32) -> i32 {
        let k = (uid, key.to_owned());
        self.draft_edits
            .get(&k)
            .or_else(|| self.saved_edits.get(&k))
            .copied()
            .unwrap_or(base)
    }

    pub(super) fn draft_text(&self, uid: u32, key: &str) -> Option<&str> {
        let k = (uid, key.to_owned());
        self.draft_text_edits
            .get(&k)
            .or_else(|| self.saved_text_edits.get(&k))
            .map(String::as_str)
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
        let k = (uid, key);
        let effective_base = self.saved_edits.get(&k).copied().unwrap_or(base);
        if clamped == effective_base {
            self.draft_edits.remove(&k);
        } else {
            self.draft_edits.insert(k, clamped);
        }
    }

    pub(super) fn set_draft_text(&mut self, uid: u32, key: String, value: String) {
        self.draft_text_edits.insert((uid, key), value);
    }

    pub(super) fn player_draft_count(&self, uid: u32) -> usize {
        self.draft_edits.keys().filter(|(id, _)| *id == uid).count()
            + self
                .draft_text_edits
                .keys()
                .filter(|(id, _)| *id == uid)
                .count()
    }

    pub(super) fn player_saved_count(&self, uid: u32) -> usize {
        self.saved_edits.keys().filter(|(id, _)| *id == uid).count()
            + self
                .saved_text_edits
                .keys()
                .filter(|(id, _)| *id == uid)
                .count()
    }

    pub(super) fn total_draft_count(&self) -> usize {
        self.draft_edits.len() + self.draft_text_edits.len()
    }

    pub(super) fn clear_player_drafts(&mut self, uid: u32) {
        self.draft_edits.retain(|(id, _), _| *id != uid);
        self.draft_text_edits.retain(|(id, _), _| *id != uid);
    }

    pub(super) fn clear_player_all_edits(&mut self, uid: u32) {
        self.clear_player_drafts(uid);
        self.saved_edits.retain(|(id, _), _| *id != uid);
        self.saved_text_edits.retain(|(id, _), _| *id != uid);
    }

    pub(super) fn apply_player_fitness_preset(&mut self, uid: u32) {
        self.draft_edits
            .insert((uid, "fitness:condition".into()), 100);
        self.draft_edits
            .insert((uid, "fitness:sharpness".into()), 100);
        self.draft_edits.insert((uid, "fitness:morale".into()), 20);
        self.draft_edits
            .insert((uid, "fitness:jadedness".into()), 0);
    }

    pub(super) fn apply_renew_contract_preset(
        &mut self,
        uid: u32,
        observed_date: &str,
        years: i32,
    ) {
        let base_year: i32 = observed_date
            .split('-')
            .next()
            .and_then(|y| y.parse().ok())
            .unwrap_or(2013);
        let new_expiry = format!("{}-06-30", base_year + years);
        self.set_draft_text(uid, "contract:expiry".into(), new_expiry);
    }

    pub(super) fn apply_staff_role_preset(&mut self, uid: u32, role: StaffPresetRole) {
        self.staff_preset_role = role;
        // Clear previous staff:* drafts for this staff so switching role never leaks unrelated attributes.
        self.draft_edits
            .retain(|(id, k), _| !(*id == uid && k.starts_with("staff:")));
        self.draft_edits.insert((uid, "staff:ca".into()), 200);
        self.draft_edits.insert((uid, "staff:pa".into()), 200);
        for (key, _, _) in role.boosted_attributes() {
            self.draft_edits.insert((uid, (*key).to_owned()), 20);
        }
    }

    pub(super) fn cancel_watch(&mut self) {
        if let Some(cancel) = self.watch_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.cancel_watch();
        self.reset();
        self.check_matched = false;
        self.stale = None;
    }
}

impl AppView {
    pub(super) fn commit_live_edits(&mut self, cx: &mut Context<Self>) {
        let vi = self.language == Language::Vietnamese;
        let numeric_edits: Vec<(u32, String, i32)> = self
            .live
            .draft_edits
            .iter()
            .map(|((uid, key), val)| (*uid, key.clone(), *val))
            .collect();
        let text_count = self.live.draft_text_edits.len();
        if numeric_edits.is_empty() && text_count == 0 {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let pid = obs.pid();
        match obs.apply_player_edits(&numeric_edits) {
            Ok(report) => {
                for (k, v) in std::mem::take(&mut self.live.draft_edits) {
                    self.live.saved_edits.insert(k, v);
                }
                for (k, v) in std::mem::take(&mut self.live.draft_text_edits) {
                    self.live.saved_text_edits.insert(k, v);
                }
                let unmapped_total = report.skipped_unmapped.len() + text_count;
                let failed_total = report.failed.len();
                let msg = if report.applied > 0 && unmapped_total == 0 && failed_total == 0 {
                    if vi {
                        format!(
                            "Đã ghi trực tiếp {} thay đổi vào bộ nhớ FM2013 (PID {pid}) — có hiệu lực ngay trong game! (Lưu save trong FM2013 để giữ vĩnh viễn)",
                            report.applied
                        )
                    } else {
                        format!(
                            "Applied {} edit(s) directly to live FM2013 memory (PID {pid}) — active immediately in-game! (Use FM2013 Save Game to persist)",
                            report.applied
                        )
                    }
                } else if report.applied > 0 {
                    if vi {
                        format!(
                            "Đã ghi trực tiếp {} thay đổi vào FM2013 (PID {pid}) · Bỏ qua {unmapped_total} trường chưa giải mã offset, lỗi {failed_total}.",
                            report.applied
                        )
                    } else {
                        format!(
                            "Applied {} edit(s) directly to FM2013 (PID {pid}) · Skipped {unmapped_total} unmapped field(s), {failed_total} failed.",
                            report.applied
                        )
                    }
                } else if failed_total > 0 {
                    if vi {
                        format!(
                            "Không thể ghi vào bộ nhớ FM2013 ({failed_total} lỗi: {}). Hãy bấm Làm mới FM rồi thử lại.",
                            report.failed.join(", ")
                        )
                    } else {
                        format!(
                            "Could not write to FM2013 memory ({failed_total} failed: {}). Click Refresh FM and retry.",
                            report.failed.join(", ")
                        )
                    }
                } else if vi {
                    format!(
                        "{unmapped_total} trường này chưa giải mã offset bộ nhớ FM2013 nên chưa thể ghi trực tiếp. Hãy chỉnh CA, PA, 49 Thuộc tính hoặc 15 Vị trí để ghi trực tiếp ngay vào game."
                    )
                } else {
                    format!(
                        "These {unmapped_total} field(s) do not have decoded FM2013 memory offsets yet. Edit CA, PA, any of the 49 Attributes, or 15 Positions for instant live in-game writes."
                    )
                };
                self.live.last_saved_notice = Some(msg);
            }
            Err(err) => {
                self.live.last_saved_notice = Some(if vi {
                    format!(
                        "Không thể ghi vào bộ nhớ FM2013 (PID {pid}): {}",
                        self.live_error(err)
                    )
                } else {
                    format!(
                        "Live write to FM2013 (PID {pid}) failed: {}",
                        self.live_error(err)
                    )
                });
            }
        }
        cx.notify();
    }

    /// One watcher per observation; weak view, cancellation, no roster scan and
    /// no waiting on a busy Workspace. The ticket equality check rejects late
    /// results from an overwritten observation or a changed mode.
    pub(super) fn watch_live(&mut self, ticket: ObservationTicket, cx: &mut Context<Self>) {
        self.live.cancel_watch();
        self.live
            .analysis
            .sync_observation((ticket.generation(), ticket.pid(), ticket.mode()));
        self.live.check_matched = false;
        self.live.stale = None;
        let cancel = Arc::new(AtomicBool::new(false));
        self.live.watch_cancel = Some(cancel.clone());
        let workspace = self.workspace.clone();
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(WATCH_INTERVAL).await;
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let current_ticket = ticket.clone();
                let worker_ticket = current_ticket.clone();
                let worker_cancel = cancel.clone();
                let worker_workspace = workspace.clone();
                let result = cx
                    .background_spawn(async move {
                        if worker_cancel.load(Ordering::Acquire) {
                            return None;
                        }
                        let lock = worker_workspace.try_lock();
                        match lock {
                            Ok(mut workspace) => {
                                Some(workspace.check_live(&worker_ticket, &worker_cancel))
                            }
                            Err(std::sync::TryLockError::WouldBlock) => None,
                            Err(std::sync::TryLockError::Poisoned(_)) => {
                                Some(ObservationCheck::Rejected(LiveError::OsFailure))
                            }
                        }
                    })
                    .await;
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let Some(result) = result else {
                    continue;
                };
                let keep_watching = view.update(cx, |this, cx| {
                    let same = matches!(&this.live_admission, Some(Admission::Observed(observation))
                        if observation.ticket() == &current_ticket);
                    if !same || cancel.load(Ordering::Acquire) {
                        return false;
                    }
                    match result {
                        ObservationCheck::Matched | ObservationCheck::Expired => {
                            // Keep the loaded live snapshot active for lazy interactive inspection
                            // until the user explicitly clicks Refresh FM or Disconnect.
                            if !this.live.check_matched {
                                this.live.check_matched = true;
                                cx.notify();
                            }
                            true
                        }
                        ObservationCheck::DateChanged(date) => {
                            // Soft non-blocking notice: never wipe open tabs or pending edits.
                            let notice = format!(
                                "{}: {date}",
                                this.t("Game date updated", "Ngày trong game đã đổi")
                            );
                            if this.live.live_notice.as_deref() != Some(notice.as_str()) {
                                this.live.live_notice = Some(notice);
                                cx.notify();
                            }
                            true
                        }
                        ObservationCheck::Rejected(_) => {
                            let notice = this
                                .t(
                                    "FM2013 process changed — viewing loaded snapshot",
                                    "Tiến trình FM2013 đã đổi — đang xem dữ liệu đã tải",
                                )
                                .to_owned();
                            if this.live.live_notice.as_deref() != Some(notice.as_str()) {
                                this.live.live_notice = Some(notice);
                                cx.notify();
                            }
                            false
                        }
                    }
                });
                if !matches!(keep_watching, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn live_refresh_allowed(check: ObservationCheck) -> bool {
        matches!(
            check,
            ObservationCheck::DateChanged(_)
                | ObservationCheck::Expired
                | ObservationCheck::Rejected(LiveError::ChangingDate)
        )
    }

    fn live_stale_status(&self, check: ObservationCheck) -> String {
        match check {
            ObservationCheck::DateChanged(date) => format!(
                "{}: {date}. {}",
                self.t("Game date changed", "Ngày trong game đã thay đổi"),
                self.t(
                    "Refresh to observe the selected process again.",
                    "Hãy làm mới để quan sát lại tiến trình đã chọn."
                )
            ),
            ObservationCheck::Expired => self
                .t(
                    "Observation expired. The old object data is no longer displayed.",
                    "Quan sát đã hết hạn. Dữ liệu đối tượng cũ không còn được hiển thị.",
                )
                .into(),
            ObservationCheck::Rejected(error) => self.live_error(error).into(),
            ObservationCheck::Matched => self
                .t(
                    "Process, date and save marker matched.",
                    "Tiến trình, ngày và dấu hiệu nhận diện save đều khớp.",
                )
                .into(),
        }
    }

    fn live_error(&self, error: LiveError) -> &'static str {
        match error {
            LiveError::Cancelled => self.t("Connection check cancelled.", "Đã hủy kiểm tra kết nối."),
            LiveError::UnsupportedPlatform => self.t(
                "Live connection requires Windows x64.",
                "Kết nối trực tiếp cần Windows x64.",
            ),
            LiveError::TooManyProcesses => self.t(
                "Too many processes to inspect safely. Close unused instances and retry.",
                "Có quá nhiều tiến trình. Hãy đóng các phiên không dùng rồi thử lại.",
            ),
            LiveError::AccessDenied => self.t(
                "Windows denied read access to FM. Use the same Windows account.",
                "Windows từ chối quyền đọc FM. Hãy dùng cùng tài khoản Windows.",
            ),
            LiveError::ProcessChanged => self.t(
                "The FM process exited or changed. Check again.",
                "Tiến trình FM đã thoát hoặc thay đổi. Hãy kiểm tra lại.",
            ),
            LiveError::UnsupportedBuild => self.t(
                "Unsupported executable or architecture. This reader targets FM2013 13.3.3f359652 x86.",
                "Không hỗ trợ executable hoặc kiến trúc này. Bộ đọc nhắm FM2013 13.3.3f359652 x86.",
            ),
            LiveError::ImageUnavailable => self.t(
                "The local FM executable or module could not be verified.",
                "Không thể xác minh executable hoặc module FM cục bộ.",
            ),
            LiveError::MemoryUnavailable => self.t(
                "FM's date or player layout could not be read safely. Wait for the game to finish loading.",
                "Không thể đọc an toàn ngày hoặc cấu trúc cầu thủ trong FM. Hãy chờ game tải xong.",
            ),
            LiveError::NoStableCareer => self.t(
                "No stable save marker. Load a career in FM2013 or wait for loading to finish.",
                "Chưa có dấu hiệu nhận diện save ổn định. Hãy tải career trong FM2013 hoặc đợi game tải xong.",
            ),
            LiveError::CareerChanged => self.t(
                "The save marker changed. Use Load Game to inspect the current career.",
                "Dấu hiệu nhận diện save đã thay đổi. Bấm Kết nối game để kiểm tra career hiện tại.",
            ),
            LiveError::ChangingDate => self.t(
                "The observed date changed during reading. Pause game progress and retry.",
                "Ngày quan sát thay đổi khi đọc. Hãy ngừng tiến thời gian trong game rồi thử lại.",
            ),
            LiveError::InvalidDate => self.t(
                "No valid game date observed. Load your career in FM and retry.",
                "Chưa quan sát được ngày hợp lệ. Hãy tải career trong FM rồi thử lại.",
            ),
            LiveError::OsFailure => self.t(
                "Windows could not complete the process check. Retry.",
                "Windows không thể hoàn tất kiểm tra tiến trình. Hãy thử lại.",
            ),
        }
    }

    fn live_tab_label(&self, tab: LiveTab) -> &'static str {
        match tab {
            LiveTab::Overview => self.t("Overview", "Tổng quan"),
            LiveTab::Attributes => self.t("Attributes", "Thuộc tính"),
            LiveTab::Tactics => self.t("Tactics & Roles", "Chiến thuật & Vai trò"),
            LiveTab::Compare => self.t("Compare", "So sánh"),
            LiveTab::Season => self.t("Season & History", "Thống kê mùa & Lịch sử"),
            LiveTab::Contract => self.t("Contract", "Hợp đồng"),
        }
    }

    fn live_category_label(&self, category: AttributeCategory) -> &'static str {
        match category {
            AttributeCategory::Technical => self.t("Technical", "Kỹ thuật"),
            AttributeCategory::Mental => self.t("Mental", "Tinh thần"),
            AttributeCategory::Physical => self.t("Physical", "Thể chất"),
            AttributeCategory::Goalkeeping => self.t("Goalkeeping", "Thủ môn"),
        }
    }

    fn live_attribute_label(&self, key: &str, source_name: &str) -> String {
        match key {
            "aerialAbility" => self.t("Aerial ability", "Khả năng bóng bổng").into(),
            "creativity" => self.t("Creativity", "Sáng tạo").into(),
            "influence" => self.t("Influence", "Ảnh hưởng").into(),
            "workrate" => self.t("Work rate", "Nỗ lực").into(),
            "jumping" => self.t("Jumping", "Bật nhảy").into(),
            "leftFoot" | "rightFoot" => self.field_label(DraftEntity::Player, key),
            "freekicks" => self.t("Free kicks", "Đá phạt").into(),
            "longthrows" => self.t("Long throws", "Ném biên xa").into(),
            _ => {
                let path = format!("attributes.{key}");
                let label = self.field_label(DraftEntity::Player, &path);
                if label == path {
                    source_name.into()
                } else {
                    label
                }
            }
        }
    }

    fn missing_live(&self) -> &'static str {
        self.t("Not decoded", "Chưa giải mã")
    }

    fn live_rating(
        &self,
        label: String,
        value: u8,
        allow_zero: bool,
        cx: &App,
    ) -> impl IntoElement {
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let tier_color: Hsla = attribute_tier(i64::from(value), allow_zero)
            .map(|tier| rgb(palette[tier]).into())
            .unwrap_or(cx.theme().foreground);
        let badge_bg = tier_color.opacity(if self.dark { 0.18 } else { 0.13 });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py(px(6.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.6))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(30.))
                    .h(px(22.))
                    .rounded_sm()
                    .bg(badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tier_color)
                    .child(value.to_string()),
            )
    }

    fn live_rating_editable(
        &self,
        uid: u32,
        key: String,
        label: String,
        base_value: u8,
        allow_zero: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let min = if allow_zero { 0 } else { 1 };
        let current = self.live.draft_value(uid, &key, i32::from(base_value));
        let modified = current != i32::from(base_value);
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let tier_color: Hsla = attribute_tier(i64::from(current), allow_zero)
            .map(|tier| rgb(palette[tier]).into())
            .unwrap_or(cx.theme().foreground);
        let badge_bg = tier_color.opacity(if self.dark { 0.18 } else { 0.13 });
        let dec_key = key.clone();
        let inc_key = key.clone();
        let id_base = format!("attr-{uid}-{key}");
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py(px(6.))
            .rounded_sm()
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.6))
            .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(if modified {
                        cx.theme().primary
                    } else {
                        cx.theme().muted_foreground
                    })
                    .font_weight(if modified {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(modified, |r| {
                        let delta = current - i32::from(base_value);
                        r.child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(format!("{delta:+}")),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_base}-dec")))
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(cx.theme().muted)
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.set_draft_value(
                                    uid,
                                    dec_key.clone(),
                                    i32::from(base_value),
                                    current - 1,
                                    min,
                                    20,
                                );
                                cx.notify();
                            }))
                            .child("−"),
                    )
                    .child(
                        div()
                            .w(px(30.))
                            .h(px(22.))
                            .rounded_sm()
                            .bg(badge_bg)
                            .border_1()
                            .border_color(if modified {
                                cx.theme().primary
                            } else {
                                Hsla::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tier_color)
                            .child(current.to_string()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_base}-inc")))
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(cx.theme().muted)
                            .hover(|s| s.bg(cx.theme().accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.set_draft_value(
                                    uid,
                                    inc_key.clone(),
                                    i32::from(base_value),
                                    current + 1,
                                    min,
                                    20,
                                );
                                cx.notify();
                            }))
                            .child("+"),
                    ),
            )
    }

    pub(super) fn entity_list_row(
        id: (&'static str, usize),
        primary: String,
        meta: String,
        selected: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let (bg, fg, meta_fg) = if selected {
            (
                cx.theme().primary,
                cx.theme().primary_foreground,
                cx.theme().primary_foreground.opacity(0.85),
            )
        } else {
            (
                Hsla::transparent_black(),
                cx.theme().foreground,
                cx.theme().muted_foreground,
            )
        };
        let hover_bg = if selected {
            cx.theme().primary_hover
        } else {
            cx.theme().accent
        };
        div()
            .id(id)
            .w_full()
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(bg)
            .hover(move |style| style.bg(hover_bg))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .child(primary),
            )
            .child(div().flex_none().text_xs().text_color(meta_fg).child(meta))
    }

    fn live_club_text(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(
            || self.missing_live().into(),
            |link| format!("{} · UID {}", link.club().name(), link.club().uid()),
        )
    }

    fn live_link_description(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(
            || self.missing_live().into(),
            |link| {
                match link.relation() {
                    ClubRelation::PlayerTeam => self.t(
                        "Observed team → club link",
                        "Liên kết đội → CLB quan sát được",
                    ),
                    ClubRelation::FirstContractTeam => self.t(
                        "First contract's team → club (role not verified)",
                        "Đội từ hợp đồng đầu tiên → CLB (chưa xác minh vai trò)",
                    ),
                }
                .into()
            },
        )
    }

    fn live_contract_slots(&self, contracts: Option<&ContractObservation>, cx: &App) -> Div {
        let mut panel = div().flex().flex_col().gap_3()
            .child(div().text_sm().child(self.t(
                "A native contract slot is not proof of employment, loan status or expiry status. Wage units and roles remain unverified.",
                "Vị trí bản ghi hợp đồng không chứng minh quan hệ lao động, cho mượn hay tình trạng hết hạn. Chưa xác minh đơn vị lương và vai trò.")));
        match contracts {
            None => {
                panel = panel.child(self.t(
                    "No editor contract observation in this view.",
                    "Không có quan sát hợp đồng Editor trong chế độ này.",
                ));
            }
            Some(ContractObservation::Unavailable) => {
                panel = panel.child(self.t("Contract vector unreadable, invalid or changed. No contract conclusion.", "Vector hợp đồng không đọc được, không hợp lệ hoặc thay đổi. Không kết luận tình trạng hợp đồng."));
            }
            Some(ContractObservation::EmptyVector) => {
                panel = panel.child(self.t(
                    "Observed empty vector; not proof of employment status.",
                    "Quan sát thấy vector rỗng; không chứng minh tình trạng lao động.",
                ));
            }
            Some(ContractObservation::Observed(records)) => {
                panel = panel.child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                    format!(
                        "{}: {}",
                        self.t("Observed native slots", "Số vị trí quan sát được"),
                        records.len()
                    ),
                ));
                for (i, contract) in records.iter().enumerate() {
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                "{} {}",
                                self.t("Contract slot", "Bản ghi hợp đồng"),
                                i + 1
                            )))
                            .child(property(
                                self.t("Team → club link", "Liên kết đội → CLB").into(),
                                contract
                                    .club()
                                    .map(|club| format!("{} · UID {}", club.name(), club.uid()))
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .child(property(
                                self.t(
                                    "Weekly wage (native GBP, provisional)",
                                    "Lương tuần (GBP gốc, tạm thời)",
                                )
                                .into(),
                                contract
                                    .weekly_wage_gbp()
                                    .map(|w| format!("£{w} / wk"))
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .child(property(
                                self.t("Start date (candidate)", "Ngày bắt đầu (tạm thời)")
                                    .into(),
                                contract
                                    .start_date()
                                    .map(|date| date.to_string())
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            ))
                            .child(property(
                                self.t("Expiry date (candidate)", "Ngày hết hạn (tạm thời)")
                                    .into(),
                                contract
                                    .expiry_date()
                                    .map(|date| date.to_string())
                                    .unwrap_or_else(|| self.missing_live().into()),
                                cx,
                            )),
                    );
                }
            }
        }
        panel
    }

    fn live_player_season_stats(&self, player: &CandidatePlayer, cx: &App) -> Div {
        let mut panel =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                    "Observed Current-Season Statistics (Public)",
                    "Thống kê mùa giải hiện tại quan sát được (Công khai)",
                )));
        let Some(stats) = player.season_stats() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Current-season stats container unavailable in this snapshot.",
                        "Không đọc được bảng thống kê mùa giải hiện tại trong bản chụp này.",
                    )),
            );
        };
        let scopes = [
            (
                self.t("Competitive Club Total", "Tổng CLB chính thức"),
                stats.competitive,
            ),
            (self.t("League", "Giải VĐQG"), stats.league),
            (self.t("Domestic Cup", "Cúp quốc nội"), stats.cup),
            (self.t("Continental", "Cúp châu lục"), stats.continental),
            (
                self.t("International (Season)", "ĐTQG (Mùa này)"),
                stats.international,
            ),
            (self.t("Friendlies", "Giao hữu"), stats.friendlies),
        ];
        let show_gk = scopes
            .iter()
            .filter_map(|(_, line)| *line)
            .any(|s| s.clean_sheets > 0 || s.goals_conceded > 0);
        let col_head = |label: &'static str, width: f32| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(label)
        };
        let col_val = |val: String, width: f32, bold: bool| {
            div()
                .flex_none()
                .w(px(width))
                .text_right()
                .text_sm()
                .font_weight(if bold {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(val)
        };
        let mut table = div()
            .flex()
            .flex_col()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(cx.theme().muted)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t("Competition / Scope", "Giải đấu / Phạm vi")),
                    )
                    .child(col_head(self.t("Apps", "Trận"), 64.))
                    .child(col_head(self.t("Goals", "Bàn"), 46.))
                    .child(col_head(self.t("Ast", "KT"), 46.))
                    .child(col_head(self.t("Min", "Phút"), 60.))
                    .child(col_head(self.t("Avg", "ĐTB"), 54.))
                    .child(col_head(self.t("YC", "TV"), 40.))
                    .child(col_head(self.t("RC", "TĐ"), 40.))
                    .child(col_head("PoM", 44.))
                    .when(show_gk, |h| {
                        h.child(col_head("CS", 42.)).child(col_head("Conc", 46.))
                    }),
            );
        let mut any = false;
        let mut row_idx = 0usize;
        for (label, line) in scopes {
            let Some(s) = line else {
                continue;
            };
            any = true;
            let avg = s
                .average_rating()
                .map(|r| format!("{r:.2}"))
                .unwrap_or_else(|| "—".into());
            let apps = if s.subs > 0 {
                format!("{} ({})", s.starts, s.subs)
            } else {
                format!("{}", s.starts)
            };
            let is_total = row_idx == 0;
            let row_bg = if row_idx % 2 == 1 {
                cx.theme().muted.opacity(0.45)
            } else {
                Hsla::transparent_black()
            };
            row_idx += 1;
            table = table.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.55))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(if is_total {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(label),
                    )
                    .child(col_val(apps, 64., is_total))
                    .child(col_val(s.goals.to_string(), 46., s.goals > 0))
                    .child(col_val(s.assists.to_string(), 46., s.assists > 0))
                    .child(col_val(s.minutes.to_string(), 60., false))
                    .child(col_val(avg, 54., true))
                    .child(col_val(s.yellow_cards.to_string(), 40., false))
                    .child(col_val(s.red_cards.to_string(), 40., false))
                    .child(col_val(s.player_of_match.to_string(), 44., false))
                    .when(show_gk, |r| {
                        r.child(col_val(s.clean_sheets.to_string(), 42., false))
                            .child(col_val(s.goals_conceded.to_string(), 46., false))
                    }),
            );
        }
        if any {
            panel = panel.child(table);
        }
        if !any {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "0 appearances recorded across all current-season scopes.",
                        "0 lần ra sân được ghi nhận ở các đấu trường mùa hiện tại.",
                    )),
            );
        }
        panel
    }

    fn live_player_contracts(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> Div {
        let p_uid = player.uid();
        let obs_date = observation.candidate_game_date().to_string();
        let renewed = self
            .live
            .draft_text(p_uid, "contract:expiry")
            .map(str::to_owned);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().sidebar)
                    .border_1()
                    .border_color(cx.theme().border)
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
                                self.t("Contract Renewal Preset", "Preset Gia hạn hợp đồng"),
                            ))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                                match &renewed {
                                    Some(date) => format!(
                                        "{}: {date}",
                                        self.t("Scheduled new expiry", "Ngày hết hạn mới đã đặt")
                                    ),
                                    None => self
                                        .t(
                                            "Extend contract expiry by +3 or +5 years from game date.",
                                            "Gia hạn ngày hết hạn hợp đồng thêm +3 hoặc +5 năm kể từ ngày game.",
                                        )
                                        .to_owned(),
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("player-renew-3y")
                                    .small()
                                    .primary()
                                    .label(self.t("Renew +3y", "Gia hạn +3 năm"))
                                    .on_click(cx.listener({
                                        let obs_date = obs_date.clone();
                                        move |this, _, _, cx| {
                                            this.live.apply_renew_contract_preset(p_uid, &obs_date, 3);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("player-renew-5y")
                                    .small()
                                    .outline()
                                    .label(self.t("Renew +5y", "Gia hạn +5 năm"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.apply_renew_contract_preset(p_uid, &obs_date, 5);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(property(
                self.t("Observed club link", "Liên kết CLB quan sát được")
                    .into(),
                self.live_club_text(player),
                cx,
            ))
            .child(
                self.live_contract_slots(player.editor_values().map(|value| value.contracts()), cx),
            )
            .children(
                [
                    self.t("Employer / parent club", "Đơn vị ký / CLB chủ quản"),
                    self.t("Contract / loan type", "Loại hợp đồng / cho mượn"),
                    self.t("Role / status", "Vai trò / trạng thái"),
                    self.t("Verified pay terms", "Điều khoản trả lương đã xác minh"),
                    self.t(
                        "Bonuses / clauses / options",
                        "Thưởng / điều khoản / tùy chọn",
                    ),
                ]
                .into_iter()
                .map(|label| property(label.into(), self.missing_live().into(), cx)),
            )
    }

    fn live_player_detail(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let tabs = [
            LiveTab::Overview,
            LiveTab::Attributes,
            LiveTab::Tactics,
            LiveTab::Compare,
            LiveTab::Season,
            LiveTab::Contract,
        ];
        let content = match self.live.tab {
            LiveTab::Overview => {
                let p_uid = player.uid();
                let mut overview = div().flex().flex_col().gap_3();
                if let Some(values) = editor {
                    let rca_snapshot =
                        analysis::inspect_live_ability(roster, player, observation.build());
                    let sw = analysis::strengths_and_weaknesses(roster, player);
                    if let Some(ability) = values.ability() {
                        let base_ca = i32::from(ability.current_ability);
                        let base_pa = i32::from(ability.potential_ability);
                        let cur_ca = self.live.draft_value(p_uid, "CA", base_ca);
                        let cur_pa = self.live.draft_value(p_uid, "PA", base_pa);
                        let ca_mod = cur_ca != base_ca;
                        let pa_mod = cur_pa != base_pa;
                        let rem = if cur_pa > 0 {
                            format!("{:+}", cur_pa - cur_ca)
                        } else {
                            "—".into()
                        };
                        let (rca_val, rca_sub) = rca_snapshot
                            .as_ref()
                            .and_then(|snap| {
                                snap.advisory_rca.map(|rca| {
                                    let pos = snap.rca_diagnostics.selected_position.unwrap_or("—");
                                    let cov =
                                        (snap.rca_diagnostics.observed_weight_coverage * 100.0)
                                            .round() as u32;
                                    let delta = snap
                                        .ca_minus_advisory_rca
                                        .map(|d| format!(" · Δ {:+}", d))
                                        .unwrap_or_default();
                                    (rca.to_string(), format!("{pos} · {cov}%{delta}"))
                                })
                            })
                            .unwrap_or_else(|| ("—".into(), String::new()));
                        let step_btn =
                            |id: &'static str,
                             label: &'static str,
                             field: &'static str,
                             base: i32,
                             next: i32,
                             cx: &mut Context<Self>| {
                                div()
                                    .id(id)
                                    .px_1()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(cx.theme().muted)
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.set_draft_value(
                                            p_uid,
                                            field.into(),
                                            base,
                                            next,
                                            1,
                                            200,
                                        );
                                        cx.notify();
                                    }))
                                    .child(label)
                            };
                        overview = overview.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(150.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().primary.opacity(0.6))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(
                                                    self.t("Current Ability (CA)", "Năng lực (CA)"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(cx.theme().primary)
                                                        .child(cur_ca.to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(step_btn(
                                                            "ca-m5",
                                                            "-5",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca - 5,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-m1",
                                                            "−",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca - 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-p1",
                                                            "+",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca + 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "ca-p5",
                                                            "+5",
                                                            "CA",
                                                            base_ca,
                                                            cur_ca + 5,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if ca_mod {
                                                    format!(
                                                        "{} {base_ca} → {cur_ca}",
                                                        self.t("Draft:", "Nháp:")
                                                    )
                                                } else {
                                                    self.t(
                                                        "Interactive · 1–200",
                                                        "Tương tác · 1–200",
                                                    )
                                                    .into()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(150.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(if pa_mod {
                                            cx.theme().primary
                                        } else {
                                            cx.theme().border
                                        })
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Potential (PA)", "Tiềm năng (PA)")),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(cur_pa.to_string()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(step_btn(
                                                            "pa-m5",
                                                            "-5",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa - 5,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-m1",
                                                            "−",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa - 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-p1",
                                                            "+",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa + 1,
                                                            cx,
                                                        ))
                                                        .child(step_btn(
                                                            "pa-p5",
                                                            "+5",
                                                            "PA",
                                                            base_pa,
                                                            cur_pa + 5,
                                                            cx,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(if pa_mod {
                                                    format!(
                                                        "{} {base_pa} → {cur_pa}",
                                                        self.t("Draft:", "Nháp:")
                                                    )
                                                } else {
                                                    self.t("Ceiling · 1–200", "Giới hạn · 1–200")
                                                        .into()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(120.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Remaining", "Còn lại")),
                                        )
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(rem),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("PA − CA"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(140.))
                                        .px_3()
                                        .py_2()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().sidebar)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(self.t("Advisory RCA", "RCA tham khảo")),
                                        )
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::BOLD)
                                                .child(rca_val),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(rca_sub),
                                        ),
                                ),
                        );
                    }
                    let left_card = div()
                        .flex_1()
                        .min_w_0()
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
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t("Profile & Club", "Hồ sơ & CLB")),
                        )
                        .child(property(
                            self.t("Club link", "Liên kết CLB").into(),
                            self.live_club_text(player),
                            cx,
                        ))
                        .child(property(
                            self.t("Relation", "Quan hệ").into(),
                            self.live_link_description(player),
                            cx,
                        ))
                        .child(property(
                            self.t("Birth date", "Ngày sinh").into(),
                            values
                                .birth_date()
                                .map(|d| d.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Age", "Tuổi").into(),
                            values
                                .calendar_age(observation.candidate_game_date())
                                .map(|a| a.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Nationality", "Quốc tịch").into(),
                            values
                                .primary_nation()
                                .map(|n| format!("{} · UID {}", n.name(), n.uid()))
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Season summary", "Tổng kết mùa").into(),
                            self.missing_live().into(),
                            cx,
                        ));
                    let mut right_card = div()
                        .flex_1()
                        .min_w_0()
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
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t(
                                    "Vitals, Reputation & Analysis",
                                    "Thể chất, Danh tiếng & Phân tích",
                                )),
                        )
                        .child(property(
                            self.t("Height / Weight", "Chiều cao / Cân nặng").into(),
                            values
                                .vitals()
                                .map(|v| format!("{} cm / {} kg", v.height_cm, v.weight_kg))
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Reputation (Cur / Home / World)",
                                "Danh tiếng (HT / QN / TG)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|v| {
                                    format!(
                                        "{} / {} / {}",
                                        v.current_reputation, v.home_reputation, v.world_reputation
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Int Caps / Goals (Senior · U21)",
                                "Trận / Bàn ĐTQG (ĐTQG · U21)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|v| {
                                    format!(
                                        "{} / {} · U21 {} / {}",
                                        v.int_caps, v.int_goals, v.u21_caps, v.u21_goals
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ));
                    if let Some((strengths, weaknesses)) = sw {
                        let fmt_list = |items: Vec<(&str, &str, u8)>| {
                            items
                                .into_iter()
                                .map(|(k, src, v)| {
                                    format!("{} ({v})", self.live_attribute_label(k, src))
                                })
                                .collect::<Vec<_>>()
                                .join(" · ")
                        };
                        right_card = right_card
                            .child(property(
                                self.t("Top 3 strengths", "3 điểm mạnh nhất").into(),
                                fmt_list(strengths),
                                cx,
                            ))
                            .child(property(
                                self.t("Top 3 weaknesses", "3 điểm yếu nhất").into(),
                                fmt_list(weaknesses),
                                cx,
                            ));
                    }
                    overview = overview.child(
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .child(left_card)
                            .child(right_card),
                    );
                } else {
                    overview = overview
                        .child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(property("UID".into(), player.uid().to_string(), cx))
                                .child(property(self.t("Club link", "Liên kết CLB").into(), self.live_club_text(player), cx))
                                .child(property(self.t("Relation", "Quan hệ").into(), self.live_link_description(player), cx))
                                .child(property(self.t("Season summary", "Tổng kết mùa").into(), self.missing_live().into(), cx)),
                        )
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                            self.t("Exact biography and ratings are withheld in Realism mode.", "Thông tin tiểu sử và chỉ số chính xác được ẩn trong chế độ Realism.")));
                }
                overview.into_any_element()
            }
            LiveTab::Attributes => {
                let p_uid = player.uid();
                let mut panel = div().flex().flex_col().gap_3();
                if let Some(ratings) = roster.ratings(p_uid) {
                    let ratings: Vec<_> = ratings.collect();
                    panel = panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                        self.t("Interactive 1–20 attribute editor (draft overlay). Click − / + to adjust any rating.",
                            "Trình chỉnh chỉ số 1–20 tương tác (bản nháp). Bấm − / + để thay đổi trực tiếp bất kỳ chỉ số nào.")));
                    let category_card = |category: AttributeCategory, cx: &mut Context<Self>| {
                        let items: Vec<_> = ratings
                            .iter()
                            .filter(|(field, _)| field.category() == category)
                            .map(|(field, value)| {
                                (
                                    field.key().to_owned(),
                                    self.live_attribute_label(field.key(), field.source_name()),
                                    *value,
                                )
                            })
                            .collect();
                        let mut card = div()
                            .flex_1()
                            .min_w_0()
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
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.live_category_label(category)),
                            );
                        for (key, label, value) in items {
                            card = card.child(
                                self.live_rating_editable(p_uid, key, label, value, false, cx),
                            );
                        }
                        card
                    };
                    let tech = category_card(AttributeCategory::Technical, cx);
                    let mental = category_card(AttributeCategory::Mental, cx);
                    let physical = category_card(AttributeCategory::Physical, cx);
                    let gk = category_card(AttributeCategory::Goalkeeping, cx);
                    panel = panel.child(
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .child(tech)
                            .child(mental)
                            .child(physical),
                    );
                    let mut secondary_row = div().flex().items_start().gap_3().child(gk);
                    if let Some(hidden) = editor.and_then(|values| values.hidden()) {
                        let rows = [
                            (
                                "consistency",
                                self.t("Consistency", "Ổn định"),
                                hidden.consistency,
                            ),
                            (
                                "dirtiness",
                                self.t("Dirtiness", "Chơi tiểu xảo"),
                                hidden.dirtiness,
                            ),
                            (
                                "important_matches",
                                self.t("Important Matches", "Trận đấu lớn"),
                                hidden.important_matches,
                            ),
                            (
                                "injury_proneness",
                                self.t("Injury Proneness", "Dễ chấn thương"),
                                hidden.injury_proneness,
                            ),
                            (
                                "versatility",
                                self.t("Versatility", "Đa năng"),
                                hidden.versatility,
                            ),
                        ];
                        let mut card = div()
                            .flex_1()
                            .min_w_0()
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
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t("Hidden Attributes", "Chỉ số ẩn")),
                            );
                        for (key, label, value) in rows {
                            card = card.child(self.live_rating_editable(
                                p_uid,
                                key.into(),
                                label.into(),
                                value,
                                false,
                                cx,
                            ));
                        }
                        secondary_row = secondary_row.child(card);
                    }
                    if let Some(personality) = editor.and_then(|values| values.personality()) {
                        let rows = [
                            (
                                "adaptability",
                                self.t("Adaptability", "Thích nghi"),
                                personality.adaptability,
                            ),
                            (
                                "ambition",
                                self.t("Ambition", "Tham vọng"),
                                personality.ambition,
                            ),
                            (
                                "loyalty",
                                self.t("Loyalty", "Trung thành"),
                                personality.loyalty,
                            ),
                            (
                                "pressure",
                                self.t("Pressure", "Chịu áp lực"),
                                personality.pressure,
                            ),
                            (
                                "professionalism",
                                self.t("Professionalism", "Chuyên nghiệp"),
                                personality.professionalism,
                            ),
                            (
                                "sportsmanship",
                                self.t("Sportsmanship", "Tinh thần thể thao"),
                                personality.sportsmanship,
                            ),
                            (
                                "temperament",
                                self.t("Temperament", "Kiềm chế"),
                                personality.temperament,
                            ),
                            (
                                "controversy",
                                self.t("Controversy", "Gây tranh cãi"),
                                personality.controversy,
                            ),
                        ];
                        let mut card = div()
                            .flex_1()
                            .min_w_0()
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
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.t("Personality", "Tính cách")),
                            );
                        for (key, label, value) in rows {
                            card = card.child(self.live_rating_editable(
                                p_uid,
                                key.into(),
                                label.into(),
                                value,
                                false,
                                cx,
                            ));
                        }
                        secondary_row = secondary_row.child(card);
                    }
                    panel = panel.child(secondary_row);
                } else {
                    panel = panel.child(self.t(
                        "Exact ratings are not included in Realism mode.",
                        "Không có chỉ số chính xác trong chế độ Realism.",
                    ));
                }
                panel.into_any_element()
            }
            LiveTab::Tactics => {
                let p_uid = player.uid();
                let expected_key = analysis::analysis_key(observation);
                let mut panel = div().flex().flex_col().gap_4();
                let mut active_pos_for_roles: Option<String> = None;
                if let Some(positions) = roster.familiarity(p_uid) {
                    let pos_map: std::collections::BTreeMap<String, u8> = positions
                        .map(|(field, value)| (field.native_code().to_owned(), value))
                        .collect();
                    let best_code = pos_map
                        .iter()
                        .max_by_key(|(c, v)| {
                            self.live
                                .draft_value(p_uid, &format!("pos:{c}"), i32::from(**v))
                        })
                        .map(|(c, _)| c.clone())
                        .unwrap_or_else(|| "ST".into());
                    let active_code = self
                        .live
                        .selected_position
                        .clone()
                        .filter(|c| pos_map.contains_key(c))
                        .unwrap_or(best_code);
                    active_pos_for_roles = Some(active_code.clone());
                    let active_base = pos_map.get(&active_code).copied().unwrap_or(1);
                    let active_key = format!("pos:{active_code}");
                    let active_val =
                        self.live
                            .draft_value(p_uid, &active_key, i32::from(active_base));
                    let active_mod = active_val != i32::from(active_base);

                    let pos_full_name = |code: &str| match code {
                        "GK" => self.t("Goalkeeper", "Thủ môn"),
                        "SW" => self.t("Sweeper", "Trung vệ quét"),
                        "DL" => self.t("Defender Left", "Hậu vệ trái"),
                        "DC" => self.t("Defender Center", "Trung vệ"),
                        "DR" => self.t("Defender Right", "Hậu vệ phải"),
                        "WBL" => self.t("Wing Back Left", "Hậu vệ biên công trái"),
                        "WBR" => self.t("Wing Back Right", "Hậu vệ biên công phải"),
                        "DM" => self.t("Defensive Midfielder", "Tiền vệ phòng ngự"),
                        "ML" => self.t("Midfielder Left", "Tiền vệ trái"),
                        "MC" => self.t("Midfielder Center", "Tiền vệ trung tâm"),
                        "MR" => self.t("Midfielder Right", "Tiền vệ phải"),
                        "AML" => self.t("Attacking Midfielder Left", "Tiền vệ công trái"),
                        "AMC" => self.t("Attacking Midfielder Center", "Tiền vệ công giữa"),
                        "AMR" => self.t("Attacking Midfielder Right", "Tiền vệ công phải"),
                        "ST" => self.t("Striker", "Tiền đạo cắm"),
                        _ => self.t("Position", "Vị trí"),
                    };
                    let fam_tier_label = |v: i32| {
                        if v >= 18 {
                            self.t("Natural", "Tự nhiên")
                        } else if v >= 15 {
                            self.t("Accomplished", "Thành thạo")
                        } else if v >= 10 {
                            self.t("Competent", "Đạt yêu cầu")
                        } else if v >= 5 {
                            self.t("Unconvincing", "Chưa thuyết phục")
                        } else {
                            self.t("Ineffectual", "Không quen")
                        }
                    };
                    let fam_color = |v: i32| -> Hsla {
                        if v >= 18 {
                            rgb(0x22c55e).into()
                        } else if v >= 15 {
                            rgb(0x84cc16).into()
                        } else if v >= 10 {
                            rgb(0xf59e0b).into()
                        } else if v >= 5 {
                            rgb(0xf97316).into()
                        } else {
                            rgb(0x64748b).into()
                        }
                    };

                    let pitch_node = |code: &'static str, cx: &mut Context<Self>| {
                        let base = pos_map.get(code).copied().unwrap_or(1);
                        let val =
                            self.live
                                .draft_value(p_uid, &format!("pos:{code}"), i32::from(base));
                        let is_selected = active_code == code;
                        let col = fam_color(val);
                        let node_bg: Hsla = if val >= 10 {
                            col.opacity(0.92)
                        } else {
                            Hsla::from(rgb(0x0f1f17)).opacity(0.82)
                        };
                        let text_col: Hsla = if val >= 10 {
                            rgb(0x07140d).into()
                        } else {
                            rgb(0xd1fae5).into()
                        };
                        div()
                            .id(SharedString::from(format!("pitch-node-{p_uid}-{code}")))
                            .w(px(62.))
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(node_bg)
                            .border_2()
                            .border_color(if is_selected {
                                rgb(0xffffff).into()
                            } else {
                                col.opacity(0.75)
                            })
                            .hover(|s| s.opacity(0.95))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.selected_position = Some(code.to_owned());
                                this.live.selected_role_idx = 0;
                                this.dispatch_live_dev_action(
                                    expected_key,
                                    p_uid,
                                    analysis::DevAction::SelectPosition(code.to_owned()),
                                    cx,
                                );
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(text_col)
                                    .child(format!("{code} · {val}")),
                            )
                    };

                    let pitch_bg: Hsla = rgb(if self.dark { 0x113624 } else { 0x1a5e3c }).into();
                    let line_col: Hsla = rgb(0xffffff).opacity(0.24).into();
                    let pitch_row = |nodes: Vec<Stateful<Div>>| {
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_around()
                            .gap_2()
                            .children(nodes)
                    };
                    let r_st = pitch_row(vec![pitch_node("ST", cx)]);
                    let r_am = pitch_row(vec![
                        pitch_node("AML", cx),
                        pitch_node("AMC", cx),
                        pitch_node("AMR", cx),
                    ]);
                    let r_mid = pitch_row(vec![
                        pitch_node("ML", cx),
                        pitch_node("MC", cx),
                        pitch_node("MR", cx),
                    ]);
                    let r_dm = pitch_row(vec![
                        pitch_node("WBL", cx),
                        pitch_node("DM", cx),
                        pitch_node("WBR", cx),
                    ]);
                    let r_def = pitch_row(vec![
                        pitch_node("DL", cx),
                        pitch_node("DC", cx),
                        pitch_node("DR", cx),
                    ]);
                    let r_sw = pitch_row(vec![pitch_node("SW", cx)]);
                    let r_gk = pitch_row(vec![pitch_node("GK", cx)]);

                    let pitch_canvas = div()
                        .w(px(370.))
                        .flex_none()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(pitch_bg)
                        .border_2()
                        .border_color(line_col)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .w_full()
                                .pb_2()
                                .border_b_1()
                                .border_color(line_col)
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(r_st)
                                .child(r_am),
                        )
                        .child(
                            div()
                                .w_full()
                                .py_1()
                                .border_b_1()
                                .border_color(line_col)
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(r_mid)
                                .child(r_dm),
                        )
                        .child(
                            div()
                                .w_full()
                                .pt_1()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(r_def)
                                .child(r_sw)
                                .child(r_gk),
                        );

                    let active_col = fam_color(active_val);
                    let fill_ratio = (active_val.clamp(0, 20) as f32 / 20.0).clamp(0.0, 1.0);
                    let preset_btn = |id: &'static str,
                                      label: &'static str,
                                      target_val: i32,
                                      key: String,
                                      base: u8,
                                      cx: &mut Context<Self>| {
                        Button::new(id)
                            .small()
                            .outline()
                            .label(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.set_draft_value(
                                    p_uid,
                                    key.clone(),
                                    i32::from(base),
                                    target_val,
                                    0,
                                    20,
                                );
                                cx.notify();
                            }))
                    };
                    let mut strong_pills = Vec::new();
                    for (code, base) in &pos_map {
                        let v =
                            self.live
                                .draft_value(p_uid, &format!("pos:{code}"), i32::from(*base));
                        if v >= 10 {
                            let c_own = code.clone();
                            let col = fam_color(v);
                            strong_pills.push(
                                div()
                                    .id(SharedString::from(format!("strong-pos-{p_uid}-{code}")))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(col.opacity(if self.dark { 0.18 } else { 0.14 }))
                                    .border_1()
                                    .border_color(col.opacity(0.6))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(col)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.selected_position = Some(c_own.clone());
                                        cx.notify();
                                    }))
                                    .child(format!("{code} {v}/20")),
                            );
                        }
                    }

                    let inspector = div()
                        .flex_1()
                        .min_w_0()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(div().text_lg().font_weight(FontWeight::BOLD).child(
                                            format!(
                                                "{} ({active_code})",
                                                pos_full_name(&active_code)
                                            ),
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(active_col)
                                                .child(format!(
                                                    "{} · {active_val}/20{}",
                                                    fam_tier_label(active_val),
                                                    if active_mod {
                                                        format!(" (gốc {active_base})")
                                                    } else {
                                                        String::new()
                                                    }
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(44.))
                                        .h(px(36.))
                                        .rounded_md()
                                        .bg(active_col.opacity(0.18))
                                        .border_1()
                                        .border_color(active_col)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(active_col)
                                        .child(active_val.to_string()),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(10.))
                                .rounded_full()
                                .bg(cx.theme().muted)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fill_ratio))
                                        .rounded_full()
                                        .bg(active_col),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(preset_btn(
                                    "pos-m5",
                                    "-5",
                                    active_val - 5,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-m1",
                                    "−1",
                                    active_val - 1,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-p1",
                                    "+1",
                                    active_val + 1,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                ))
                                .child(preset_btn(
                                    "pos-p5",
                                    "+5",
                                    active_val + 5,
                                    active_key.clone(),
                                    active_base,
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t("Quick presets", "Đặt nhanh mức độ quen")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(preset_btn(
                                            "pos-nat",
                                            self.t("Natural (20)", "Tự nhiên (20)"),
                                            20,
                                            active_key.clone(),
                                            active_base,
                                            cx,
                                        ))
                                        .child(preset_btn(
                                            "pos-acc",
                                            self.t("Accomplished (16)", "Thành thạo (16)"),
                                            16,
                                            active_key.clone(),
                                            active_base,
                                            cx,
                                        ))
                                        .child(preset_btn(
                                            "pos-comp",
                                            self.t("Competent (12)", "Đạt (12)"),
                                            12,
                                            active_key.clone(),
                                            active_base,
                                            cx,
                                        ))
                                        .child(preset_btn(
                                            "pos-clr",
                                            self.t("Ineffectual (1)", "Xóa (1)"),
                                            1,
                                            active_key.clone(),
                                            active_base,
                                            cx,
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .pt_2()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Playable positions (≥ 10)",
                                            "Các vị trí thi đấu tốt (≥ 10)",
                                        )),
                                )
                                .child(div().flex().flex_wrap().gap_2().children(strong_pills)),
                        );

                    let (pos_strengths, pos_weaknesses) =
                        analysis::position_strengths_weaknesses(roster, player, &active_code);
                    let inspector = inspector.when(
                        !pos_strengths.is_empty() || !pos_weaknesses.is_empty(),
                        |card| {
                            card.child(
                                div()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .flex()
                                    .flex_wrap()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(170.))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0x16a34a))
                                                    .child(format!(
                                                        "{} ({active_code})",
                                                        self.t("Strengths at", "Điểm mạnh tại")
                                                    )),
                                            )
                                            .child(div().flex().flex_wrap().gap_1().children(
                                                pos_strengths.into_iter().map(|(k, v)| {
                                                    div()
                                                        .px_2()
                                                        .py(px(2.))
                                                        .rounded_sm()
                                                        .bg(Hsla::from(rgb(0x16a34a)).opacity(
                                                            if self.dark { 0.2 } else { 0.12 },
                                                        ))
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!(
                                                            "{} ({v})",
                                                            self.live_attribute_label(&k, &k)
                                                        ))
                                                }),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(170.))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xdc2626))
                                                    .child(format!(
                                                        "{} ({active_code})",
                                                        self.t("Weaknesses at", "Điểm yếu tại")
                                                    )),
                                            )
                                            .child(div().flex().flex_wrap().gap_1().children(
                                                pos_weaknesses.into_iter().map(|(k, v)| {
                                                    div()
                                                        .px_2()
                                                        .py(px(2.))
                                                        .rounded_sm()
                                                        .bg(Hsla::from(rgb(0xdc2626)).opacity(
                                                            if self.dark { 0.2 } else { 0.12 },
                                                        ))
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!(
                                                            "{} ({v})",
                                                            self.live_attribute_label(&k, &k)
                                                        ))
                                                }),
                                            )),
                                    ),
                            )
                        },
                    );

                    panel = panel
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.t(
                                    "1. Interactive Tactics Pitch & Position Strengths",
                                    "1. Sân chiến thuật tương tác & Điểm mạnh / Điểm yếu theo vị trí",
                                )),
                        )
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                            self.t(
                                "Click any position on the pitch to inspect strengths/weaknesses, filter roles below, and sync Development.",
                                "Bấm trực tiếp vào vị trí trên sân để xem điểm mạnh/yếu, lọc vai trò phù hợp và đồng bộ mô phỏng phát triển bên dưới.",
                            )))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap_3()
                                .child(pitch_canvas)
                                .child(inspector),
                        );
                }
                panel = panel
                    .child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(self.live_player_roles_tab(
                                observation,
                                player,
                                active_pos_for_roles.as_deref(),
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                                "3. Development Planner (Synced to Selected Position & Role)",
                                "3. Mô phỏng Phát triển (Đồng bộ theo vị trí & vai trò đang chọn)",
                            )))
                            .child(self.live_player_development_tab(observation, player, cx)),
                    );
                panel.into_any_element()
            }
            LiveTab::Compare => self
                .live_player_compare_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Season => {
                let mut season_box = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.live_player_season_stats(player, cx));
                if let Some(values) = editor
                    && let Some(v) = values.vitals()
                {
                    season_box =
                        season_box.child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().sidebar)
                                .border_1()
                                .border_color(cx.theme().border)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                    self.t(
                                        "Career International Record (Historical)",
                                        "Thành tích ĐTQG (Lịch sử sự nghiệp)",
                                    ),
                                ))
                                .child(property(
                                    self.t("Senior Caps / Goals", "Trận / Bàn ĐTQG").into(),
                                    format!("{} / {}", v.int_caps, v.int_goals),
                                    cx,
                                ))
                                .child(property(
                                    self.t("U21 Caps / Goals", "Trận / Bàn U21").into(),
                                    format!("{} / {}", v.u21_caps, v.u21_goals),
                                    cx,
                                )),
                        );
                }
                season_box
                    .child(self.live_season_stats(StatKind::Player, cx))
                    .into_any_element()
            }
            LiveTab::Contract => self
                .live_player_contracts(observation, player, cx)
                .into_any_element(),
        };
        let p_uid = player.uid();
        let obs_date = observation.candidate_game_date().to_string();
        let draft_count = self.live.player_draft_count(p_uid);
        let saved_count = self.live.player_saved_count(p_uid);
        let has_fitness_preset = self
            .live
            .draft_edits
            .contains_key(&(p_uid, "fitness:condition".into()))
            || self
                .live
                .saved_edits
                .contains_key(&(p_uid, "fitness:condition".into()));
        let club_name = player.club().map(|c| c.club().name().to_owned());
        let club_uid_link = player
            .club()
            .filter(|link| {
                roster
                    .clubs()
                    .club(link.club().uid())
                    .is_some_and(|club| club.club() == link.club())
            })
            .map(|link| link.club().uid());
        let age_nation = editor.and_then(|v| {
            let age = v.calendar_age(observation.candidate_game_date());
            let nat = v.primary_nation().map(|n| n.name().to_owned());
            match (age, nat) {
                (Some(a), Some(n)) => Some(format!("{a} {} · {n}", self.t("yo", "tuổi"))),
                (Some(a), None) => Some(format!("{a} {}", self.t("yo", "tuổi"))),
                (None, Some(n)) => Some(n),
                (None, None) => None,
            }
        });
        let identity_card = div()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().sidebar)
            .border_1()
            .border_color(cx.theme().border)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(player.name().to_owned()),
                    )
                    .when_some(club_name, |row, cname| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx
                                    .theme()
                                    .primary
                                    .opacity(if self.dark { 0.18 } else { 0.12 }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(cname),
                        )
                    })
                    .when_some(age_nation, |row, meta| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(meta),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "UID #{p_uid} · {}",
                                if player.kind() == CandidateKind::PlayerStaff {
                                    "PlayerStaff"
                                } else {
                                    "Player"
                                }
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("player-preset-max-fitness")
                            .small()
                            .outline()
                            .label(self.t("Max Fitness & Sharpness", "Max Thể lực & Phong độ"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.apply_player_fitness_preset(p_uid);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("player-preset-renew-header")
                            .small()
                            .outline()
                            .label(self.t("Renew +3y", "Gia hạn HĐ +3 năm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.apply_renew_contract_preset(p_uid, &obs_date, 3);
                                cx.notify();
                            })),
                    )
                    .when_some(club_uid_link, |bar, c_uid| {
                        bar.child(
                            Button::new("live-open-linked-club")
                                .small()
                                .outline()
                                .label(self.t("Open Club", "Mở CLB"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(c_uid);
                                    cx.notify();
                                })),
                        )
                    })
                    .when(roster.staff(p_uid).is_some(), |bar| {
                        bar.child(
                            Button::new("live-open-staff-facet")
                                .small()
                                .outline()
                                .label(self.t("Staff Profile", "Hồ sơ nhân sự"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(p_uid);
                                    cx.notify();
                                })),
                        )
                    }),
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(identity_card)
            .when(has_fitness_preset, |root| {
                let cond = self.live.draft_value(p_uid, "fitness:condition", 100);
                let sharp = self.live.draft_value(p_uid, "fitness:sharpness", 100);
                let morale = self.live.draft_value(p_uid, "fitness:morale", 20);
                let jade = self.live.draft_value(p_uid, "fitness:jadedness", 0);
                root.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().primary)
                                .child(self.t(
                                    "Condition & Sharpness Preset:",
                                    "Preset Thể lực & Phong độ:",
                                )),
                        )
                        .child(format!("{}: {cond}%", self.t("Condition", "Thể lực")))
                        .child(format!("{}: {sharp}%", self.t("Match Sharpness", "Phong độ trận")))
                        .child(format!("{}: {morale}/20", self.t("Morale", "Tinh thần")))
                        .child(format!("{}: {jade}", self.t("Jadedness", "Mệt mỏi"))),
                )
            })
            .when(draft_count > 0 || saved_count > 0, |root| {
                let mut parts: Vec<String> = self
                    .live
                    .draft_edits
                    .iter()
                    .filter(|((id, _), _)| *id == p_uid)
                    .map(|((_, k), v)| format!("{k}={v}"))
                    .chain(
                        self.live
                            .draft_text_edits
                            .iter()
                            .filter(|((id, _), _)| *id == p_uid)
                            .map(|((_, k), v)| format!("{k}={v}")),
                    )
                    .take(5)
                    .collect();
                if parts.is_empty() {
                    parts = self
                        .live
                        .saved_edits
                        .iter()
                        .filter(|((id, _), _)| *id == p_uid)
                        .map(|((_, k), v)| format!("{k}={v}"))
                        .chain(
                            self.live
                                .saved_text_edits
                                .iter()
                                .filter(|((id, _), _)| *id == p_uid)
                                .map(|((_, k), v)| format!("{k}={v}")),
                        )
                        .take(5)
                        .collect();
                }
                let summary = parts.join(" · ");
                let heading = if draft_count > 0 {
                    format!(
                        "{} ({draft_count}): {summary}",
                        self.t("Unsaved Live Edits", "Thay đổi chưa lưu")
                    )
                } else {
                    format!(
                        "{} ({saved_count}): {summary}",
                        self.t("Saved in Live Session", "Đã lưu trong phiên Live")
                    )
                };
                root.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().primary.opacity(if self.dark { 0.14 } else { 0.10 }))
                        .border_1()
                        .border_color(cx.theme().primary.opacity(0.6))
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
                                        .text_color(cx.theme().primary)
                                        .child(heading),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.t(
                                            "Click Save Changes (Ctrl+S) to write CA, PA, Attributes & Positions directly into running FM2013 memory (instant effect in-game!).",
                                            "Bấm Lưu thay đổi (Ctrl+S) để ghi trực tiếp CA, PA, Thuộc tính & Vị trí vào bộ nhớ FM2013 đang chạy (có hiệu lực ngay trong game!).",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(draft_count > 0, |bar| {
                                    bar.child(
                                        Button::new("save-player-drafts")
                                            .small()
                                            .primary()
                                            .label(self.t("Save Changes (Ctrl+S)", "Lưu thay đổi (Ctrl+S)"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.commit_live_edits(cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("reset-player-drafts")
                                        .small()
                                        .outline()
                                        .label(self.t("Reset all", "Hoàn tác"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.clear_player_all_edits(p_uid);
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(tabs.into_iter().enumerate().map(|(i, tab)| {
                        let button = Button::new(("live-profile-tab", i))
                            .small()
                            .label(self.live_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.tab = tab;
                                if tab == LiveTab::Season {
                                    this.ensure_live_layouts(cx);
                                } else if tab == LiveTab::Tactics
                                    && let Some(Admission::Observed(obs)) = &this.live_admission
                                    && let Some(uid) = this.live.selected
                                {
                                    this.live.analysis.sync_dev_player(
                                        analysis::analysis_key(obs),
                                        obs.roster(),
                                        uid,
                                    );
                                }
                                cx.notify();
                            }));
                        if self.live.tab == tab {
                            button.primary()
                        } else {
                            button.ghost()
                        }
                    })),
            )
            .child(
                div()
                    .id("live-profile-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            )
    }

    fn live_roster(&self, observation: &Observation, cx: &mut Context<Self>) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.search.read(cx).value().to_string();
        let page = roster.browse(&search, self.live.offset, LIVE_PAGE_SIZE);
        let mut list = div()
            .w(px(350.))
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Observed players", "Cầu thủ quan sát được")),
            )
            .child(Input::new(&self.live.search).disabled(self.busy));
        if let Some(page) = page {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{}–{} / {total}",
                            if total == 0 { 0 } else { offset + 1 },
                            (offset + LIVE_PAGE_SIZE).min(total)
                        )),
                )
                .child(
                    div()
                        .id("live-player-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|player| {
                            let uid = player.uid();
                            Self::entity_list_row(
                                ("live-player", uid as usize),
                                player.name().to_owned(),
                                uid.to_string(),
                                self.live.selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .selected
            .and_then(|uid| roster.player(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select an observed player to inspect.",
                            "Chọn một cầu thủ quan sát được để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |player| {
                    self.live_player_detail(observation, player, cx)
                        .into_any_element()
                },
            );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap_4()
            .child(list)
            .child(detail)
    }

    fn live_club_tab_label(&self, tab: ClubTab) -> &'static str {
        match tab {
            ClubTab::Overview => self.t("Overview", "Tổng quan"),
            ClubTab::LinkedPlayers => self.t("Linked Players", "Cầu thủ liên kết"),
            ClubTab::Squad => self.t("Squad & Set Pieces", "Đội hình & Cố định"),
            ClubTab::Season => self.t("Season Stats", "Thống kê mùa"),
            ClubTab::Contracts => self.t("Transfers & contracts", "Chuyển nhượng & HĐ"),
            ClubTab::Finance => self.t("Finance", "Tài chính"),
            ClubTab::Facilities => self.t("Facilities", "Cơ sở vật chất"),
        }
    }

    fn live_club_detail(
        &self,
        observation: &Observation,
        club: &ObservedClub,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let uid = club.club().uid();
        let roster = observation.roster();
        let unavailable = |labels: &[&'static str], cx: &App| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            "Not decoded from the game. No inferred values.",
                            "Chưa giải mã từ game. Không suy diễn giá trị.",
                        )),
                )
                .children(
                    labels
                        .iter()
                        .map(|label| property((*label).into(), self.missing_live().into(), cx)),
                )
                .into_any_element()
        };
        let content = match self.live.club_tab {
            ClubTab::Overview => div().flex().flex_col().gap_1()
                .child(property("UID".into(), uid.to_string(), cx))
                .child(property(self.t("Observed player links", "Liên kết cầu thủ quan sát được").into(), club.observed_links().to_string(), cx))
                .child(property(self.t("Direct team-pointer links", "Liên kết qua đội trực tiếp").into(), club.direct_team_links().to_string(), cx))
                .child(property(self.t("First-contract team links", "Liên kết qua đội của hợp đồng đầu tiên").into(), club.first_contract_links().to_string(), cx))
                .child(div().text_sm().child(self.t("These are links in the observed player cohort, not the club's full squad or employment roster.",
                    "Đây là liên kết trong tập cầu thủ quan sát được, không phải toàn bộ đội hình hay danh sách lao động CLB.")))
                .children([
                    self.t("Nation / city", "Quốc gia / thành phố"),
                    self.t("League / division", "Giải đấu / hạng đấu"),
                    self.t("Manager", "HLV trưởng"),
                    self.t("Stadium", "Sân vận động"),
                ].into_iter().map(|label| property(label.into(), self.missing_live().into(), cx)))
                .into_any_element(),
            ClubTab::LinkedPlayers => {
                let mut panel = div().flex().flex_col().gap_2()
                    .child(div().text_sm().child(self.t("Observed links only; team and loan roles are unverified.", "Chỉ có liên kết quan sát được; chưa xác minh đội và vai trò cho mượn.")));
                if let Some(page) = roster.club_players(uid, self.live.club_players_offset, LIVE_PAGE_SIZE) {
                    let total = page.total;
                    let offset = page.offset;
                    panel = panel.child(div().text_sm().child(format!("{}–{} / {total}", if total == 0 { 0 } else { offset + 1 }, (offset + LIVE_PAGE_SIZE).min(total))))
                        .children(page.rows.into_iter().map(|player| {
                            let player_uid = player.uid();
                            div().flex().justify_between().items_center().gap_2().border_b_1().border_color(cx.theme().border)
                                .child(Button::new(("club-linked-player", player_uid as usize)).small().ghost()
                                    .label(format!("{} · {}", player.name(), player_uid))
                                    .on_click(cx.listener(move |this, _, _, cx| { this.live.open_player(player_uid); cx.notify(); })))
                                .when(roster.staff(player_uid).is_some(), |row| row.child(
                                    Button::new(("club-linked-dual-staff", player_uid as usize)).small().ghost()
                                        .label(self.t("Staff facet", "Hồ sơ nhân sự"))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.open_staff(player_uid); cx.notify();
                                        }))))
                                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(
                                    player.club().map_or(self.missing_live(), |link| match link.relation() {
                                        ClubRelation::PlayerTeam => self.t("Direct team", "Đội trực tiếp"),
                                        ClubRelation::FirstContractTeam => self.t("Contract team", "Đội qua hợp đồng"),
                                    })))
                        }))
                        .child(div().flex().gap_2()
                            .child(Button::new("club-members-prev").small().label(self.t("Previous", "Trước"))
                                .disabled(offset == 0).on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_players_offset = offset.saturating_sub(LIVE_PAGE_SIZE); cx.notify();
                                })))
                            .child(Button::new("club-members-next").small().label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total).on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_players_offset = offset + LIVE_PAGE_SIZE; cx.notify();
                                }))));
                }
                panel.into_any_element()
            }
            ClubTab::Squad => self.live_club_squad_tab(observation, club, cx).into_any_element(),
            ClubTab::Season => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_club_season_summary(roster, club, cx))
                .child(self.live_season_stats(StatKind::Club, cx))
                .into_any_element(),
            ClubTab::Contracts => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_club_contracts_and_finance(observation, club, false, cx))
                .child(unavailable(&[
                    self.t("Transfers / loans", "Chuyển nhượng / cho mượn"),
                    self.t("Clauses / bonuses", "Điều khoản / thưởng"),
                ], cx))
                .into_any_element(),
            ClubTab::Finance => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_club_contracts_and_finance(observation, club, true, cx))
                .child(unavailable(&[
                    self.t("Balance", "Số dư"),
                    self.t("Transfer budget", "Ngân sách chuyển nhượng"),
                    self.t("Wage budget", "Ngân sách lương"),
                    self.t("Income / expenditure", "Thu / chi"),
                    self.t("Debt / sponsorship", "Nợ / tài trợ"),
                ], cx))
                .into_any_element(),
            ClubTab::Facilities => unavailable(&[
                self.t("Stadium / capacity", "Sân vận động / sức chứa"),
                self.t("Training facilities", "Cơ sở tập luyện"), self.t("Youth facilities", "Cơ sở đào tạo trẻ"),
                self.t("Junior coaching / recruitment", "Huấn luyện / tuyển trẻ"),
            ], cx),
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(club.club().name().to_owned()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "UID {uid} · {}",
                        self.t("Linked club · Provisional", "CLB liên kết · Tạm thời")
                    )),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [
                        ClubTab::Overview,
                        ClubTab::LinkedPlayers,
                        ClubTab::Squad,
                        ClubTab::Season,
                        ClubTab::Contracts,
                        ClubTab::Finance,
                        ClubTab::Facilities,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, tab)| {
                        let button = Button::new(("live-club-tab", i))
                            .small()
                            .label(self.live_club_tab_label(tab))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.club_tab = tab;
                                if tab == ClubTab::Season {
                                    this.ensure_live_layouts(cx);
                                }
                                cx.notify();
                            }));
                        if self.live.club_tab == tab {
                            button.primary()
                        } else {
                            button.ghost()
                        }
                    }),
                ),
            )
            .child(
                div()
                    .id("live-club-detail-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            )
    }

    fn live_clubs(&self, observation: &Observation, cx: &mut Context<Self>) -> impl IntoElement {
        let index = observation.roster().clubs();
        let search = self.live.club_search.read(cx).value().to_string();
        let mut list = div()
            .w(px(350.))
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Linked clubs", "CLB liên kết")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{}: {} · {}: {}",
                        self.t("Unknown player links", "Liên kết cầu thủ chưa rõ"),
                        index.unknown_player_links(),
                        self.t("Conflicting player links", "Liên kết mâu thuẫn"),
                        index.conflicted_player_links(),
                    )),
            )
            .child(Input::new(&self.live.club_search).disabled(self.busy));
        if let Some(page) = index.browse(&search, self.live.club_offset, LIVE_PAGE_SIZE) {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-club-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|club| {
                            let uid = club.club().uid();
                            Self::entity_list_row(
                                ("live-club", uid as usize),
                                club.club().name().to_owned(),
                                format!("{uid} · {}", club.observed_links()),
                                self.live.club_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_club(uid);
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-club-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_offset = offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-club-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.club_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .club_selected
            .and_then(|uid| index.club(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t("Select a linked club.", "Chọn CLB liên kết."))
                        .into_any_element()
                },
                |club| {
                    self.live_club_detail(observation, club, cx)
                        .into_any_element()
                },
            );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap_4()
            .child(list)
            .child(detail)
    }

    fn live_stadiums(&self, observation: &Observation, cx: &mut Context<Self>) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.stadium_search.read(cx).value().to_string();
        let mut list = div()
            .w(px(350.))
            .min_h_0()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Observed stadiums", "Sân vận động quan sát được")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(
                        "Observed stadium identity (UID and name). Capacity, seating, pitch and facilities are not yet decoded.",
                        "Danh tính sân vận động (UID và tên). Chưa giải mã sức chứa, ghế ngồi, mặt sân và cơ sở vật chất.",
                    )),
            )
            .child(Input::new(&self.live.stadium_search).disabled(self.busy));
        if let Some(page) =
            roster.browse_stadiums(&search, self.live.stadium_offset, LIVE_PAGE_SIZE)
        {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().child(format!(
                    "{}–{} / {total}",
                    if total == 0 { 0 } else { offset + 1 },
                    (offset + LIVE_PAGE_SIZE).min(total)
                )))
                .child(
                    div()
                        .id("live-stadium-rows")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|stadium| {
                            let uid = stadium.uid();
                            Self::entity_list_row(
                                ("live-stadium", uid as usize),
                                stadium.name().to_owned(),
                                uid.to_string(),
                                self.live.stadium_selected == Some(uid),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.live.open_stadium(uid);
                                    cx.notify();
                                },
                            ))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("live-stadium-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(offset == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset =
                                        offset.saturating_sub(LIVE_PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("live-stadium-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(offset + LIVE_PAGE_SIZE >= total)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_offset = offset + LIVE_PAGE_SIZE;
                                    cx.notify();
                                })),
                        ),
                );
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self
            .live
            .stadium_selected
            .and_then(|uid| roster.stadium(uid))
            .map_or_else(
                || {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.t(
                            "Select an observed stadium to inspect.",
                            "Chọn một sân vận động quan sát được để xem hồ sơ.",
                        ))
                        .into_any_element()
                },
                |stadium| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(stadium.name().to_owned()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "UID {} · {}",
                                    stadium.uid(),
                                    self.t("Provisional · Read-only", "Tạm thời · Chỉ đọc")
                                )),
                        )
                        .child(property("UID".into(), stadium.uid().to_string(), cx))
                        .child(property(
                            self.t("Capacity / Seating", "Sức chứa / Ghế ngồi").into(),
                            self.missing_live().into(),
                            cx,
                        ))
                        .child(property(
                            self.t("Pitch / Condition", "Mặt sân / Tình trạng").into(),
                            self.missing_live().into(),
                            cx,
                        ))
                        .child(property(
                            self.t("Owner / City", "Chủ sở hữu / Thành phố").into(),
                            self.missing_live().into(),
                            cx,
                        ))
                        .into_any_element()
                },
            );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap_4()
            .child(list)
            .child(detail)
    }

    pub(super) fn live_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = match &self.live_admission {
            Some(Admission::Observed(observation)) => Some(observation.as_ref()),
            _ => None,
        };
        let refresh_ticket = observed.map(Observation::ticket).or_else(|| {
            self.live
                .stale
                .as_ref()
                .and_then(|(ticket, check)| Self::live_refresh_allowed(*check).then_some(ticket))
        });
        let status: String = if self.live_request {
            self.t(
                "Checking running FM2013…",
                "Đang kiểm tra FM2013 đang chạy…",
            )
            .into()
        } else if let Some((_, check)) = &self.live.stale {
            self.live_stale_status(*check)
        } else {
            match &self.live_admission {
                None => self.t("Start FM2013 and load a career in the game first.", "Khởi động FM2013 và tải career trong game trước."),
                Some(Admission::NoProcess) => self.t(
                    "No running fm.exe found. Start FM2013 and load a career, then click Load Game again.",
                    "Không tìm thấy fm.exe đang chạy. Hãy mở FM2013, tải một career rồi bấm Kết nối game lại.",
                ),
                Some(Admission::Choose(_)) => self.t("Multiple FM processes found. Choose an instance.", "Tìm thấy nhiều tiến trình FM. Hãy chọn phiên cần kiểm tra."),
                Some(Admission::Observed(_)) => self.t(
                    "Live Editor session loaded. Data stays cached for instant lazy browsing until you click Refresh FM.",
                    "Phiên Live Editor đã tải. Dữ liệu được giữ sẵn để thao tác mượt cho đến khi bạn bấm Làm mới FM.",
                ),
                Some(Admission::Rejected(error)) => self.live_error(*error),
            }.into()
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        let connected = observed.is_some();
        let needs_attention = matches!(
            self.live_admission,
            Some(Admission::NoProcess | Admission::Rejected(_))
        ) || self.live.stale.is_some();
        let mut panel = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .p_3();
        if !connected {
            panel = panel
                .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("FM2013 · Live Editor"))
                .child(if needs_attention {
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().sidebar)
                        .border_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().foreground)
                        .child(status.clone())
                } else {
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(status.clone())
                })
                .child(div().flex().flex_wrap().gap_2()
                    .child(Button::new("load-game").primary().label(self.t("Load Game", "Kết nối game"))
                        .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| {
                            this.start(Request::DiscoverLive(ObservationMode::EditorPreview), cx);
                        })))
                    .when_some(refresh_ticket.cloned(), |bar, ticket| bar.child(
                        Button::new("refresh-live").outline().label(self.t("Refresh selected FM", "Làm mới phiên FM đã chọn"))
                            .disabled(self.busy).on_click(cx.listener(move |this, _, _, cx| {
                                this.start(Request::RefreshLive(ticket.clone()), cx);
                            }))))
                    .when(self.live_admission.is_some() || self.live.stale.is_some(), |bar| bar.child(
                        Button::new("clear-live-observation").outline().label(self.t("Clear observation", "Xóa quan sát"))
                            .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| {
                                this.start(Request::ForgetLive, cx);
                            })))))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Loads your running FM2013 career once into memory for instant lazy browsing, tactics/role analysis, and interactive Live Editor edits.",
                    "Tải career FM2013 đang chạy một lần vào bộ nhớ để duyệt nhanh dạng lazy-loading, phân tích chiến thuật/vai trò và chỉnh sửa Live Editor.")))
                .child(div().flex().flex_wrap().gap_2().children(candidates.iter().copied().map(|candidate| {
                    let mut label = format!("PID {} · Live Editor", candidate.pid());
                    if let Some(error) = candidate.error() { label = format!("{label} · {}", self.live_error(error)); }
                    Button::new(("fm-process", candidate.pid() as usize)).small().label(label)
                        .disabled(self.busy || candidate.error().is_some())
                        .on_click(cx.listener(move |this, _, _, cx| this.start(Request::ObserveLive(candidate), cx)))
                })));
        }
        if let Some(observation) = observed {
            let roster = observation.roster();
            let players_total = roster.players().len();
            let total_drafts = self.live.total_draft_count();
            let _ = ScanStop::SelectedMappingsExhausted;
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .pb_2()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                    "FM2013 {} · {}",
                                    observation.build(),
                                    observation.candidate_game_date()
                                )))
                                .child(div().text_color(cx.theme().muted_foreground).child(
                                    format!(
                                        "PID {} · Live Editor · {:.0} MiB",
                                        observation.pid(),
                                        roster.attempted_bytes() as f64 / 1_048_576.
                                    ),
                                ))
                                .when_some(self.live.live_notice.clone(), |row, notice| {
                                    row.child(
                                        div()
                                            .px_2()
                                            .py(px(1.))
                                            .rounded_sm()
                                            .bg(cx.theme().muted)
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .child(notice),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .when(total_drafts > 0, |bar| {
                                    bar.child(
                                        Button::new("save-all-live-edits")
                                            .small()
                                            .primary()
                                            .label(format!(
                                                "{} ({total_drafts})",
                                                self.t("Save Changes", "Lưu thay đổi")
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.commit_live_edits(cx);
                                            })),
                                    )
                                })
                                .when_some(refresh_ticket.cloned(), |bar, ticket| {
                                    let btn = Button::new("refresh-live")
                                        .small()
                                        .label(self.t("Refresh FM", "Làm mới FM"))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.live.live_notice = None;
                                            this.start(Request::RefreshLive(ticket.clone()), cx);
                                        }));
                                    bar.child(if total_drafts > 0 {
                                        btn.outline()
                                    } else {
                                        btn.primary()
                                    })
                                })
                                .child(
                                    Button::new("clear-live-observation")
                                        .small()
                                        .outline()
                                        .label(self.t("Disconnect", "Ngắt kết nối"))
                                        .disabled(self.busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.start(Request::ForgetLive, cx);
                                        })),
                                ),
                        ),
                )
                .when_some(self.live.last_saved_notice.clone(), |p, saved_msg| {
                    p.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(cx.theme().radius)
                            .bg(cx
                                .theme()
                                .primary
                                .opacity(if self.dark { 0.22 } else { 0.13 }))
                            .border_1()
                            .border_color(cx.theme().primary.opacity(0.6))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().primary)
                                    .child(saved_msg),
                            )
                            .child(
                                Button::new("dismiss-saved-notice")
                                    .xsmall()
                                    .ghost()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.last_saved_notice = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .when(needs_attention, |p| {
                    p.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().sidebar)
                            .border_1()
                            .border_color(cx.theme().border)
                            .text_sm()
                            .text_color(cx.theme().foreground)
                            .child(status),
                    )
                })
                .child(
                    div().flex().flex_wrap().gap_2().children(
                        [
                            LiveObject::Player,
                            LiveObject::Staff,
                            LiveObject::Club,
                            LiveObject::Team,
                            LiveObject::Stadium,
                            LiveObject::Nation,
                            LiveObject::Competition,
                            LiveObject::Dashboard,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, object)| {
                            let label = match object {
                                LiveObject::Player => {
                                    format!("{} ({players_total})", self.t("Players", "Cầu thủ"))
                                }
                                LiveObject::Staff => format!(
                                    "{} ({})",
                                    self.t("Staff", "Nhân sự"),
                                    roster.staff_count()
                                ),
                                LiveObject::Club => {
                                    self.t("Linked Clubs", "CLB liên kết").to_string()
                                }
                                LiveObject::Team => format!(
                                    "{} ({})",
                                    self.t("Teams", "Đội bóng"),
                                    roster.teams().len()
                                ),
                                LiveObject::Stadium => format!(
                                    "{} ({})",
                                    self.t("Stadiums", "Sân vận động"),
                                    roster.stadiums().len()
                                ),
                                LiveObject::Nation => format!(
                                    "{} ({})",
                                    self.t("Nations", "Quốc gia"),
                                    roster.nations().len()
                                ),
                                LiveObject::Competition => format!(
                                    "{} ({})",
                                    self.t("Competitions", "Giải đấu"),
                                    roster.competitions().len()
                                ),
                                LiveObject::Dashboard => {
                                    self.t("Dashboard", "Tổng quan").to_string()
                                }
                            };
                            let button = Button::new(("live-object", i))
                                .small()
                                .label(label)
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stats.cancel();
                                    this.live.object = object;
                                    if (object == LiveObject::Player
                                        && this.live.tab == LiveTab::Season)
                                        || (object == LiveObject::Club
                                            && this.live.club_tab == ClubTab::Season)
                                        || (object == LiveObject::Staff
                                            && this.live.staff_tab == StaffTab::Season)
                                    {
                                        this.ensure_live_layouts(cx);
                                    }
                                    cx.notify();
                                }));
                            if self.live.object == object {
                                button.primary()
                            } else {
                                button.ghost()
                            }
                        }),
                    ),
                )
                .when(!self.live.open_tabs.is_empty(), |root| {
                    let tabs_vec = self.live.open_tabs.clone();
                    root.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .pb_1()
                            .border_b_1()
                            .border_color(cx.theme().border.opacity(0.7))
                            .children(tabs_vec.into_iter().enumerate().map(|(ti, tab)| {
                                let (badge, title, sub, active, drafts) = match tab {
                                    OpenTab::Player(uid) => {
                                        let (n, s) = roster
                                            .player(uid)
                                            .map(|p| {
                                                (
                                                    p.name().to_owned(),
                                                    p.club()
                                                        .map(|c| c.club().name().to_owned())
                                                        .unwrap_or_else(|| format!("#{uid}")),
                                                )
                                            })
                                            .unwrap_or_else(|| {
                                                (format!("Player #{uid}"), String::new())
                                            });
                                        (
                                            "P",
                                            n,
                                            s,
                                            self.live.object == LiveObject::Player
                                                && self.live.selected == Some(uid),
                                            self.live.player_draft_count(uid),
                                        )
                                    }
                                    OpenTab::Staff(uid) => {
                                        let n = roster
                                            .staff(uid)
                                            .map(|s| s.name().to_owned())
                                            .unwrap_or_else(|| format!("Staff #{uid}"));
                                        (
                                            "S",
                                            n,
                                            format!("#{uid}"),
                                            self.live.object == LiveObject::Staff
                                                && self.live.staff_selected == Some(uid),
                                            0,
                                        )
                                    }
                                    OpenTab::Club(uid) => {
                                        let n = roster
                                            .clubs()
                                            .club(uid)
                                            .map(|c| c.club().name().to_owned())
                                            .unwrap_or_else(|| format!("Club #{uid}"));
                                        (
                                            "C",
                                            n,
                                            format!("#{uid}"),
                                            self.live.object == LiveObject::Club
                                                && self.live.club_selected == Some(uid),
                                            0,
                                        )
                                    }
                                    OpenTab::Stadium(uid) => {
                                        let n = roster
                                            .stadium(uid)
                                            .map(|s| s.name().to_owned())
                                            .unwrap_or_else(|| format!("Stadium #{uid}"));
                                        (
                                            "ST",
                                            n,
                                            format!("#{uid}"),
                                            self.live.object == LiveObject::Stadium
                                                && self.live.stadium_selected == Some(uid),
                                            0,
                                        )
                                    }
                                };
                                div()
                                    .id(("global-open-tab", ti))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .border_1()
                                    .border_color(if active {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().border
                                    })
                                    .bg(if active {
                                        cx.theme().primary.opacity(if self.dark {
                                            0.18
                                        } else {
                                            0.12
                                        })
                                    } else {
                                        cx.theme().sidebar
                                    })
                                    .hover(|s| s.bg(cx.theme().accent))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.live.activate_tab(tab);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(if active {
                                                cx.theme().primary
                                            } else {
                                                cx.theme().muted
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if active {
                                                cx.theme().primary_foreground
                                            } else {
                                                cx.theme().muted_foreground
                                            })
                                            .child(badge),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if active {
                                                cx.theme().primary
                                            } else {
                                                cx.theme().foreground
                                            })
                                            .child(title),
                                    )
                                    .when(!sub.is_empty(), |t| {
                                        t.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(sub),
                                        )
                                    })
                                    .when(drafts > 0, |t| {
                                        t.child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(cx.theme().primary)
                                                .text_xs()
                                                .text_color(cx.theme().primary_foreground)
                                                .child(format!("*{drafts}")),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id(("close-global-tab", ti))
                                            .px_1()
                                            .rounded_sm()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .hover(|s| s.bg(cx.theme().muted))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.live.close_tab(tab);
                                                cx.notify();
                                            }))
                                            .child("×"),
                                    )
                            })),
                    )
                })
                .child(match self.live.object {
                    LiveObject::Player => self.live_roster(observation, cx).into_any_element(),
                    LiveObject::Staff => self.live_staff(observation, cx).into_any_element(),
                    LiveObject::Club => self.live_clubs(observation, cx).into_any_element(),
                    LiveObject::Team => self.live_teams(observation, cx).into_any_element(),
                    LiveObject::Stadium => self.live_stadiums(observation, cx).into_any_element(),
                    LiveObject::Nation => self.live_nations(observation, cx).into_any_element(),
                    LiveObject::Competition => {
                        self.live_competitions(observation, cx).into_any_element()
                    }
                    LiveObject::Dashboard => {
                        self.live_dashboard(observation, cx).into_any_element()
                    }
                });
        }
        panel
    }
}
