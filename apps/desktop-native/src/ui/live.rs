//! Address-free read-only inspection of one bounded observation. Never an active career.
use super::*;
use chrono::{Datelike, NaiveDate};
use managerhub_fm_live::{
    Admission, AttributeCategory, CandidateKind, CandidatePlayer, ClubRelation,
    ContractObservation, FamilyCoverage, LiveError, ObjectFamily, Observation, ObservationCheck,
    ObservationMode, ObservationTicket, ObservedClub, ScanStop, SeasonStatLine,
};
use managerhub_save_session::live_stats::StatKind;

mod analysis;
mod club_modules;
mod graph;
mod queries;
mod recruitment;
mod staff;

const LIVE_PAGE_SIZE: usize = 25;
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

fn contract_date_is_unset(date: NaiveDate) -> bool {
    // FM2013 uses dates in 1900 as placeholders, including for youth contract expiry.
    date.year() <= 1900
}

fn contract_date_text(date: Option<NaiveDate>, unavailable: &str) -> String {
    date.filter(|date| !contract_date_is_unset(*date))
        .map_or_else(|| unavailable.into(), |date| date.to_string())
}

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
    Positions,
    Roles,
    Compare,
    Development,
    Season,
    Contract,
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
    Recruitment,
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
    compact_detail: bool,
    club_offset: usize,
    club_selected: Option<u32>,
    club_tab: ClubTab,
    club_formation: managerhub_domain::squad::Formation,
    club_players_offset: usize,
    offset: usize,
    selected: Option<u32>,
    analysis: analysis::LiveAnalysisState,
    tab: LiveTab,
    watch_cancel: Option<Arc<AtomicBool>>,
    check_matched: bool,
    stale: Option<(ObservationTicket, ObservationCheck)>,
    queries: queries::LiveQueries,
    recruitment: recruitment::RecruitmentControls,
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
            compact_detail: false,
            club_offset: 0,
            club_selected: None,
            club_tab: ClubTab::Overview,
            club_formation: managerhub_domain::squad::Formation::FourThreeThree,
            club_players_offset: 0,
            offset: 0,
            selected: None,
            analysis: analysis::LiveAnalysisState::default(),
            tab: LiveTab::Overview,
            watch_cancel: None,
            check_matched: false,
            stale: None,
            queries: queries::LiveQueries::default(),
            recruitment: recruitment::RecruitmentControls::default(),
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
        self.compact_detail = true;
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
        self.compact_detail = false;
    }

    fn open_club(&mut self, uid: u32) {
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Club;
        self.club_selected = Some(uid);
        self.club_tab = ClubTab::Overview;
        self.club_players_offset = 0;
    }

    fn open_staff(&mut self, uid: u32) {
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Staff;
        self.staff_selected = Some(uid);
        self.staff_tab = StaffTab::Overview;
    }

    fn open_player(&mut self, uid: u32) {
        self.compact_detail = true;
        self.stats.cancel();
        self.object = LiveObject::Player;
        if self.selected != Some(uid) {
            self.analysis.dev.reset_scenario();
        }
        self.selected = Some(uid);
        self.tab = LiveTab::Overview;
    }

    pub(super) fn cancel_watch(&mut self) {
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

impl AppView {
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
                        if worker_ticket.expired() {
                            return Some(ObservationCheck::Expired);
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
                    if result == ObservationCheck::Matched {
                        // A heartbeat never renews capture age or asserts career identity.
                        if !this.live.check_matched {
                            this.live.check_matched = true;
                            cx.notify();
                        }
                        true
                    } else {
                        this.live_admission = None; // release all old object values
                        this.live.invalidate();
                        this.live.stale = Some((current_ticket, result));
                        cx.notify();
                        false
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
            LiveTab::Positions => self.t("Positions", "Vị trí"),
            LiveTab::Roles => self.t("Role Fit", "Vai trò"),
            LiveTab::Compare => self.t("Compare", "So sánh"),
            LiveTab::Development => self.t("Development", "Phát triển"),
            LiveTab::Season => self.t("Season Stats", "Thống kê mùa"),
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
        let color =
            attribute_tier(i64::from(value), allow_zero).map(|tier| rgb(palette[tier]).into());
        colored_property(label, value.to_string(), color, cx)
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
                                    "Weekly wage field (native GBP, provisional)",
                                    "Trường lương tuần (GBP gốc, tạm thời)",
                                )
                                .into(),
                                self.live_contract_wage_text(contract.weekly_wage_gbp()),
                                cx,
                            ))
                            .child(property(
                                self.t("Start date (candidate)", "Ngày bắt đầu (tạm thời)")
                                    .into(),
                                contract_date_text(contract.start_date(), self.missing_live()),
                                cx,
                            ))
                            .child(property(
                                self.t("Expiry date (candidate)", "Ngày hết hạn (tạm thời)")
                                    .into(),
                                contract_date_text(contract.expiry_date(), self.missing_live()),
                                cx,
                            )),
                    );
                }
            }
        }
        panel
    }

    fn live_contract_wage_text(&self, wage: Option<i32>) -> String {
        match wage {
            Some(wage) if wage > 0 => format!("£{wage} / wk"),
            Some(0) => self
                .t(
                    "0 recorded · wage applicability unverified",
                    "Ghi nhận 0 · chưa rõ trường lương có áp dụng",
                )
                .into(),
            _ => self.missing_live().into(),
        }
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
            (
                self.t("Non-competitive aggregate", "Tổng trận không chính thức"),
                stats.friendlies,
            ),
        ];
        let mut any = false;
        for (label, line) in scopes {
            let Some(s) = line else {
                continue;
            };
            any = true;
            panel = panel.child(property(
                label.into(),
                season_stat_text(
                    s,
                    self.t("Penalties (scored/taken)", "Phạt đền (ghi bàn/lượt sút)"),
                ),
                cx,
            ));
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

    fn live_player_contracts(&self, player: &CandidatePlayer, cx: &App) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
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
            LiveTab::Positions,
            LiveTab::Roles,
            LiveTab::Compare,
            LiveTab::Development,
            LiveTab::Season,
            LiveTab::Contract,
        ];
        let content = match self.live.tab {
            _ if self.live.queries.projection_pending() => div().into_any_element(),
            LiveTab::Overview => {
                let mut overview = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(property("UID".into(), player.uid().to_string(), cx))
                    .child(property(
                        self.t("Club link", "Liên kết CLB").into(),
                        self.live_club_text(player),
                        cx,
                    ))
                    .child(property(
                        self.t("Relation", "Quan hệ").into(),
                        self.live_link_description(player),
                        cx,
                    ));
                if let Some(link) = player.club()
                    && roster
                        .clubs()
                        .club(link.club().uid())
                        .is_some_and(|club| club.club() == link.club())
                {
                    let uid = link.club().uid();
                    overview = overview.child(
                        Button::new("live-open-linked-club")
                            .small()
                            .outline()
                            .label(self.t("Open linked club", "Mở CLB liên kết"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.open_club(uid);
                                cx.notify();
                            })),
                    );
                }
                if let Some(values) = editor {
                    let rca_snapshot =
                        analysis::inspect_live_ability(roster, player, observation.build());
                    let sw = analysis::strengths_and_weaknesses(roster, player);
                    overview = overview
                        .child(property(
                            self.t("Birth date", "Ngày sinh").into(),
                            values
                                .birth_date()
                                .map(|date| date.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Age (calendar, observed date)",
                                "Tuổi (lịch, ngày quan sát)",
                            )
                            .into(),
                            values
                                .calendar_age(observation.candidate_game_date())
                                .map(|age| age.to_string())
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t("Primary nation link", "Liên kết quốc gia chính")
                                .into(),
                            values
                                .primary_nation()
                                .map(|nation| format!("{} · UID {}", nation.name(), nation.uid()))
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Current / Potential Ability (CA / PA · Remaining)",
                                "Năng lực hiện tại / Tiềm năng (CA / PA · Còn lại)",
                            )
                            .into(),
                            values
                                .ability()
                                .map(|ability| {
                                    let rem = ability
                                        .remaining_potential()
                                        .map(|r| format!(" · {:+}", r))
                                        .unwrap_or_default();
                                    format!(
                                        "{} / {}{rem}",
                                        ability.current_ability, ability.potential_ability
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Advisory Recommended CA (FM2013 RCA)",
                                "CA khuyến nghị tham khảo (FM2013 RCA)",
                            )
                            .into(),
                            rca_snapshot
                                .as_ref()
                                .and_then(|snap| {
                                    snap.advisory_rca.map(|rca| {
                                        let pos =
                                            snap.rca_diagnostics.selected_position.unwrap_or("—");
                                        let cov = (snap.rca_diagnostics.observed_weight_coverage
                                            * 100.0)
                                            .round()
                                            as u32;
                                        let delta = snap
                                            .ca_minus_advisory_rca
                                            .map(|d| format!(" · CA−RCA {:+}", d))
                                            .unwrap_or_default();
                                        format!("{rca} ({pos}, {cov}%{delta})")
                                    })
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .when_some(sw, |panel, (strengths, weaknesses)| {
                            let fmt_list = |items: Vec<(&str, &str, u8)>| {
                                items
                                    .into_iter()
                                    .map(|(k, src, v)| {
                                        format!("{} ({v})", self.live_attribute_label(k, src))
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            };
                            panel
                                .child(property(
                                    self.t("Top 3 strengths", "3 điểm mạnh nhất").into(),
                                    fmt_list(strengths),
                                    cx,
                                ))
                                .child(property(
                                    self.t("Top 3 weaknesses", "3 điểm yếu nhất").into(),
                                    fmt_list(weaknesses),
                                    cx,
                                ))
                        })
                        .child(property(
                            self.t("Height / Weight", "Chiều cao / Cân nặng").into(),
                            values
                                .vitals()
                                .map(|vitals| {
                                    format!("{} cm / {} kg", vitals.height_cm, vitals.weight_kg)
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "Reputation (Current / Home / World)",
                                "Danh tiếng (Hiện tại / Quốc nội / Thế giới)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|vitals| {
                                    format!(
                                        "{} / {} / {}",
                                        vitals.current_reputation,
                                        vitals.home_reputation,
                                        vitals.world_reputation
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ))
                        .child(property(
                            self.t(
                                "International Caps / Goals (Senior · U21)",
                                "Trận / Bàn ĐTQG (ĐTQG · U21)",
                            )
                            .into(),
                            values
                                .vitals()
                                .map(|vitals| {
                                    format!(
                                        "{} / {} · U21 {} / {}",
                                        vitals.int_caps,
                                        vitals.int_goals,
                                        vitals.u21_caps,
                                        vitals.u21_goals
                                    )
                                })
                                .unwrap_or_else(|| self.missing_live().into()),
                            cx,
                        ));
                } else {
                    overview = overview.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                        self.t("Exact biography and ratings are withheld in public inspection until manager visibility is verified.",
                            "Thông tin tiểu sử và chỉ số chính xác được ẩn khi xem công khai cho đến khi xác minh quyền quan sát của HLV.")));
                }
                overview
                    .when(roster.staff(player.uid()).is_some(), |panel| {
                        let uid = player.uid();
                        panel.child(div().text_sm().child(self.t(
                            "Dual PlayerStaff identity. Staff role and coaching are not decoded.",
                            "Danh tính kép PlayerStaff. Chưa giải mã vai trò và năng lực huấn luyện.")))
                            .child(Button::new("live-open-staff-facet").small().outline()
                                .label(self.t("Open staff facet", "Mở hồ sơ nhân sự"))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_staff(uid); cx.notify();
                                })))
                    })
                    .child(property(self.t("Season summary", "Tổng kết mùa").into(), self.missing_live().into(), cx))
                    .into_any_element()
            }
            LiveTab::Attributes => {
                let mut panel = div().flex().flex_col().gap_3();
                if let Some(ratings) = roster.ratings(player.uid()) {
                    let ratings: Vec<_> = ratings.collect();
                    panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                        self.t("Provisional reference scale 1–20 · exact data, not scouting knowledge or write capability.",
                            "Thang điểm tham chiếu tạm thời 1–20 · dữ liệu chính xác theo mẫu đọc, không phải báo cáo scouting hay quyền ghi.")));
                    for category in [
                        AttributeCategory::Technical,
                        AttributeCategory::Mental,
                        AttributeCategory::Physical,
                        AttributeCategory::Goalkeeping,
                    ] {
                        panel = panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.live_category_label(category)),
                                )
                                .children(
                                    ratings
                                        .iter()
                                        .filter(|(field, _)| field.category() == category)
                                        .map(|(field, value)| {
                                            self.live_rating(
                                                self.live_attribute_label(
                                                    field.key(),
                                                    field.source_name(),
                                                ),
                                                *value,
                                                false,
                                                cx,
                                            )
                                        }),
                                ),
                        );
                    }
                    if let Some(hidden) = editor.and_then(|values| values.hidden()) {
                        let rows = [
                            (self.t("Consistency", "Ổn định"), hidden.consistency),
                            (self.t("Dirtiness", "Chơi tiểu xảo"), hidden.dirtiness),
                            (
                                self.t("Important Matches", "Trận đấu lớn"),
                                hidden.important_matches,
                            ),
                            (
                                self.t("Injury Proneness", "Dễ chấn thương"),
                                hidden.injury_proneness,
                            ),
                            (self.t("Versatility", "Đa năng"), hidden.versatility),
                        ];
                        panel = panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                                    "Hidden Attributes (Editor Preview)",
                                    "Chỉ số ẩn (Xem trước Editor)",
                                )))
                                .children(rows.into_iter().map(|(label, value)| {
                                    self.live_rating(label.into(), value, false, cx)
                                })),
                        );
                    }
                    if let Some(personality) = editor.and_then(|values| values.personality()) {
                        let rows = [
                            (
                                self.t("Adaptability", "Thích nghi"),
                                personality.adaptability,
                            ),
                            (self.t("Ambition", "Tham vọng"), personality.ambition),
                            (self.t("Loyalty", "Trung thành"), personality.loyalty),
                            (self.t("Pressure", "Chịu áp lực"), personality.pressure),
                            (
                                self.t("Professionalism", "Chuyên nghiệp"),
                                personality.professionalism,
                            ),
                            (
                                self.t("Sportsmanship", "Tinh thần thể thao"),
                                personality.sportsmanship,
                            ),
                            (self.t("Temperament", "Kiềm chế"), personality.temperament),
                            (
                                self.t("Controversy", "Gây tranh cãi"),
                                personality.controversy,
                            ),
                        ];
                        panel = panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t(
                                    "Personality (Editor Preview)",
                                    "Tính cách (Xem trước Editor)",
                                )))
                                .children(rows.into_iter().map(|(label, value)| {
                                    self.live_rating(label.into(), value, false, cx)
                                })),
                        );
                    }
                } else {
                    panel = panel.child(self.t(
                        "Exact ratings are not included in this public observation.",
                        "Không có chỉ số chính xác trong quan sát công khai này.",
                    ));
                }
                panel.into_any_element()
            }
            LiveTab::Positions => {
                let mut panel = div().flex().flex_col().gap_1();
                if let Some(positions) = roster.familiarity(player.uid()) {
                    panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                        self.t("Observed familiarity · 0–20 · no eligibility inference.", "Độ quen thuộc quan sát được · 0–20 · không suy ra điều kiện thi đấu.")))
                        .children(positions.map(|(field, value)| self.live_rating(field.native_code().into(), value, true, cx)));
                } else {
                    panel = panel.child(self.t(
                        "Exact positions are withheld in public inspection.",
                        "Chỉ số vị trí chính xác được ẩn trong quan sát công khai.",
                    ));
                }
                panel.into_any_element()
            }
            LiveTab::Roles => self
                .live_player_roles_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Compare => self
                .live_player_compare_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Development => self
                .live_player_development_tab(observation, player, cx)
                .into_any_element(),
            LiveTab::Season => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.live_player_season_stats(player, cx))
                .child(self.live_season_stats(StatKind::Player, cx))
                .into_any_element(),
            LiveTab::Contract => self.live_player_contracts(player, cx).into_any_element(),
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
                    .child(player.name().to_owned()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "UID {} · {} · {}",
                        player.uid(),
                        if player.kind() == CandidateKind::PlayerStaff {
                            "PlayerStaff"
                        } else {
                            "Player"
                        },
                        self.t("Provisional · Read-only", "Tạm thời · Chỉ đọc")
                    )),
            )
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
                                } else if tab == LiveTab::Development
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

    fn live_roster(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.search.read(cx).value();
        let page = if search.trim().is_empty() {
            roster.browse("", self.live.offset, LIVE_PAGE_SIZE)
        } else {
            self.live
                .queries
                .player_page(roster, self.live.offset, LIVE_PAGE_SIZE)
        };
        let mut list = div()
            .min_h_0()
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
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|player| {
                            let uid = player.uid();
                            let button = Button::new(("live-player", uid as usize))
                                .small()
                                .label(format!("{} · {}", player.name(), uid))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_player(uid);
                                    cx.notify();
                                }));
                            if self.live.selected == Some(uid) {
                                button.primary()
                            } else {
                                button.ghost()
                            }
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
            if total == 0 && !search.trim().is_empty() {
                list = list.child(self.t(
                    "No matching player in the observed index.",
                    "Không thấy cầu thủ phù hợp trong chỉ mục đã quan sát.",
                ));
            }
        } else if search.len() > 512 {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        } else {
            list = list.child(self.t(
                "Searching observed players…",
                "Đang tìm trong danh sách quan sát…",
            ));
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
        self.live_split(list, detail, compact, cx)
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
            _ if self.live.queries.projection_pending() => div().into_any_element(),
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

    fn live_clubs(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let index = observation.roster().clubs();
        let search = self.live.club_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|club| {
                            let uid = club.club().uid();
                            let button = Button::new(("live-club", uid as usize))
                                .small()
                                .label(format!(
                                    "{} · {} · {}",
                                    club.club().name(),
                                    uid,
                                    club.observed_links()
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.open_club(uid);
                                    cx.notify();
                                }));
                            if self.live.club_selected == Some(uid) {
                                button.primary()
                            } else {
                                button.ghost()
                            }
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
        self.live_split(list, detail, compact, cx)
    }

    fn live_stadiums(
        &self,
        observation: &Observation,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.stadium_search.read(cx).value().to_string();
        let mut list = div()
            .min_h_0()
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
                        "Native STADIUM identity (UID and name). Capacity, seating, pitch and facilities are not yet decoded.",
                        "Danh tính STADIUM native (UID và tên). Chưa giải mã sức chứa, ghế ngồi, mặt sân và cơ sở vật chất.",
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
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(page.rows.into_iter().map(|stadium| {
                            let uid = stadium.uid();
                            let button = Button::new(("live-stadium", uid as usize))
                                .small()
                                .label(format!("{} · {uid}", stadium.name()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.stadium_selected = Some(uid);
                                    this.live.compact_detail = true;
                                    cx.notify();
                                }));
                            if self.live.stadium_selected == Some(uid) {
                                button.primary()
                            } else {
                                button.ghost()
                            }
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
        self.live_split(list, detail, compact, cx)
    }

    fn live_split(
        &self,
        list: Div,
        detail: AnyElement,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let container = div().flex_1().min_h_0().min_w_0().flex().gap_3();
        if !compact {
            return container.child(list.w(px(380.)).flex_none()).child(detail);
        }
        if self.live.compact_detail {
            container
                .flex_col()
                .child(
                    Button::new("live-compact-back")
                        .small()
                        .ghost()
                        .label(self.t("Back to list", "Về danh sách"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.compact_detail = false;
                            cx.notify();
                        })),
                )
                .child(detail)
        } else {
            container.child(list.flex_1().min_w_0())
        }
    }

    pub(super) fn live_panel(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = match &self.live_admission {
            Some(Admission::Observed(observation)) => Some(observation.as_ref()),
            _ => None,
        };
        let expired = observed.is_some_and(|observation| observation.ticket().expired());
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
        } else if expired {
            self.live_stale_status(ObservationCheck::Expired)
        } else if let Some((_, check)) = &self.live.stale {
            self.live_stale_status(*check)
        } else {
            match &self.live_admission {
                None => self.t("Start FM2013 and load a career in the game first.", "Khởi động FM2013 và tải career trong game trước."),
                Some(Admission::NoProcess) => self.t("No running fm.exe found.", "Không tìm thấy fm.exe đang chạy."),
                Some(Admission::Choose(_)) => self.t("Multiple FM processes found. Choose an instance.", "Tìm thấy nhiều tiến trình FM. Hãy chọn phiên cần kiểm tra."),
                Some(Admission::Observed(_)) if self.live.check_matched => self.t(
                    "Process, date and save marker matched. Read-only snapshot.",
                    "Tiến trình, ngày và dấu hiệu nhận diện save đều khớp. Dữ liệu chỉ đọc tại thời điểm quan sát."),
                Some(Admission::Observed(_)) => self.t("Point-in-time observation. Loaded career is not verified; writing disabled.",
                    "Quan sát tại một thời điểm. Chưa xác minh career đang tải; khóa quyền ghi."),
                Some(Admission::Rejected(error)) => self.live_error(*error),
            }.into()
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        let compact_observation = compact && observed.is_some() && !expired;
        let mut panel = div().flex_1().min_w_0().min_h_0().flex().flex_col().gap_3().p_4()
            .when(compact, |panel| panel.gap_2().p_2())
            .when(!compact_observation, |panel| panel.child(
                div().text_xl().font_weight(FontWeight::SEMIBOLD).child("FM2013 · Live Editor")
            ))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(status))
            .child(div().flex().flex_wrap().gap_2()
                .child(Button::new("load-game").primary().label(self.t("Load Game", "Kết nối game"))
                    .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| {
                        this.start(Request::DiscoverLive(ObservationMode::Public), cx);
                    })))
                .child(Button::new("load-editor-preview").outline().label(self.t("Load Game · Editor preview", "Kết nối game · Xem trước Editor"))
                    .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| {
                        this.start(Request::DiscoverLive(ObservationMode::EditorPreview), cx);
                    })))
                .when_some(refresh_ticket.cloned(), |bar, ticket| bar.child(
                    Button::new("refresh-live").outline().label(self.t("Refresh selected FM", "Làm mới phiên FM đã chọn"))
                        .disabled(self.busy).on_click(cx.listener(move |this, _, _, cx| {
                            this.start(Request::RefreshLive(ticket.clone()), cx);
                        }))))
                .when(self.live_admission.is_some() || self.live.stale.is_some(), |bar| bar.child(
                    Button::new("clear-live-observation").ghost().label(self.t("Clear observation", "Xóa quan sát"))
                        .disabled(self.busy).on_click(cx.listener(|this, _, _, cx| {
                            this.start(Request::ForgetLive, cx);
                        })))))
            .when(!compact || observed.is_none(), |panel| panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Editor preview explicitly includes provisional exact ratings, biography and contract dates; neither option edits FM or opens a save file.",
                "Xem trước Editor cho phép xem chỉ số chính xác, tiểu sử và ngày hợp đồng tạm thời; cả hai lựa chọn đều không sửa FM hoặc mở tệp save."))))
            .child(div().flex().flex_wrap().gap_2().children(candidates.iter().copied().map(|candidate| {
                let mode = if candidate.mode() == ObservationMode::EditorPreview {
                    self.t("Editor preview", "Xem trước Editor")
                } else { self.t("Public inspection", "Quan sát công khai") };
                let mut label = format!("PID {} · {mode}", candidate.pid());
                if let Some(error) = candidate.error() { label = format!("{label} · {}", self.live_error(error)); }
                Button::new(("fm-process", candidate.pid() as usize)).small().label(label)
                    .disabled(self.busy || candidate.error().is_some())
                    .on_click(cx.listener(move |this, _, _, cx| this.start(Request::ObserveLive(candidate), cx)))
            })));
        if let Some((ticket, check)) = &self.live.stale
            && Self::live_refresh_allowed(*check)
        {
            let mode = if ticket.mode() == ObservationMode::EditorPreview {
                self.t("Editor preview", "Xem trước Editor")
            } else {
                self.t("Public inspection", "Quan sát công khai")
            };
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("PID {} · {mode}", ticket.pid())),
            );
        }
        if let Some(observation) = observed.filter(|_| !expired) {
            let roster = observation.roster();
            let diagnostics = roster.diagnostics();
            let players = diagnostics.player.accepted;
            let dual = diagnostics.player_staff.accepted;
            let show_scan_details = !compact || self.live.object == LiveObject::Dashboard;
            let partial_players = [ObjectFamily::Player, ObjectFamily::PlayerStaff]
                .into_iter()
                .any(|family| {
                    roster.family_coverage(family) != FamilyCoverage::SelectedMappingsExhausted
                });
            let stop = match roster.stop() {
                ScanStop::SelectedMappingsExhausted => {
                    self.t("Selected mappings exhausted", "Đã quét hết vùng được chọn")
                }
                ScanStop::ByteLimit => self.t("Byte limit", "Giới hạn dung lượng"),
                ScanStop::TimeLimit => self.t("Time limit", "Giới hạn thời gian"),
                ScanStop::RecordLimit => self.t("Record limit", "Giới hạn số bản ghi"),
                ScanStop::MatchLimit => self.t("Match limit", "Giới hạn dấu hiệu"),
                ScanStop::QueryFailed => self.t("Memory query stopped", "Truy vấn bộ nhớ bị dừng"),
            };
            panel = panel.child(div().flex().flex_wrap().gap_3().text_sm()
                .child(format!("PID {} · {} · {}", observation.pid(), observation.build(), observation.candidate_game_date()))
                .child(if roster.mode() == ObservationMode::EditorPreview { self.t("Editor preview", "Xem trước Editor") } else { self.t("Public inspection", "Quan sát công khai") })
                .when(!show_scan_details, |summary| summary.child(format!(
                    "{} {}",
                    players + dual,
                    self.t("observed players", "cầu thủ quan sát được")
                )))
                .when(show_scan_details, |summary| summary.child(format!(
                    "{players} Player · {dual} PlayerStaff · {} Staff · {} Team · {} Stadium · {} Nation · {} Comp",
                    diagnostics.standalone_staff.accepted + dual,
                    roster.teams().len(),
                    roster.stadiums().len(),
                    roster.nations().len(),
                    roster.competitions().len()
                )))
                .when(partial_players, |summary| summary.child(self.t("Partial player index", "Chỉ mục cầu thủ chưa đầy đủ")))
                .when(show_scan_details, |summary| summary.child(format!("{:.1} MiB · {stop}", roster.attempted_bytes() as f64 / 1_048_576.))))
                .when(show_scan_details, |panel| panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                    "{}: {} / {} / {} / {}", self.t("Matches / rejected / duplicates / chunk faults", "Dấu hiệu / bị loại / trùng / lỗi khối đọc"),
                    roster.matches(), roster.rejected(), roster.duplicate_records(), roster.read_faults()
                ))))
                .when(show_scan_details, |panel| panel.child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "Checks every 5 seconds. The snapshot expires in 2 minutes. Reloads that keep the same save marker can be missed.",
                    "Kiểm tra mỗi 5 giây. Dữ liệu quan sát hết hạn sau 2 phút. Có thể bỏ sót lần tải lại có cùng dấu hiệu nhận diện save."))))
                .child(div().flex().flex_wrap().gap_2().when(compact, |tabs| tabs.gap_1())
                    .children([
                        LiveObject::Player,
                        LiveObject::Staff,
                        LiveObject::Club,
                        LiveObject::Team,
                        LiveObject::Stadium,
                        LiveObject::Nation,
                        LiveObject::Competition,
                        LiveObject::Recruitment,
                        LiveObject::Dashboard,
                    ].into_iter().enumerate().map(|(i, object)| {
                        let label = match object {
                            LiveObject::Player => self.t("Players", "Cầu thủ"),
                            LiveObject::Staff => self.t("Staff", "Nhân sự"),
                            LiveObject::Club => self.t("Linked Clubs", "CLB liên kết"),
                            LiveObject::Team => self.t("Teams", "Đội bóng"),
                            LiveObject::Stadium => self.t("Stadiums", "Sân vận động"),
                            LiveObject::Nation => self.t("Nations", "Quốc gia"),
                            LiveObject::Competition => self.t("Competitions", "Giải đấu"),
                            LiveObject::Recruitment => self.t("Recruitment", "Tuyển trạch"),
                            LiveObject::Dashboard => self.t("Dashboard", "Tổng quan"),
                        };
                        let button = Button::new(("live-object", i)).small().label(label)
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.stats.cancel();
                                this.live.object = object;
                                this.live.compact_detail = false;
                                this.live.recruitment.request = None;
                                if (object == LiveObject::Player && this.live.tab == LiveTab::Season)
                                    || (object == LiveObject::Club && this.live.club_tab == ClubTab::Season)
                                    || (object == LiveObject::Staff && this.live.staff_tab == StaffTab::Season) {
                                    this.ensure_live_layouts(cx);
                                }
                                cx.notify();
                            }));
                        if self.live.object == object { button.primary() } else { button.ghost() }
                    })))
                .when_some(self.live_projection_status(), |panel, status| {
                    panel.child(div().text_sm().child(status))
                })
                .when_some(self.live.queries.failed_coverage(), |panel, coverage| {
                    panel.child(self.live_analysis_coverage(
                        observation.roster().players().len(), coverage, None, cx,
                    ))
                })
                .when(self.live.queries.projection_loading(), |panel| {
                    panel.child(Button::new("live-projection-cancel").small()
                        .label(self.t("Cancel read", "Hủy đọc"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live.queries.cancel_projection();
                            cx.notify();
                        })))
                })
                .when(self.live.queries.can_retry_projection(), |panel| {
                    panel.child(
                        Button::new("live-projection-retry")
                            .small()
                            .label(self.t("Retry fields", "Thử đọc lại"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.live.queries.retry_projection();
                                this.sync_live_queries(cx);
                                cx.notify();
                            })),
                    )
                })
                .child(match self.live.object {
                    LiveObject::Player => self.live_roster(observation, compact, cx).into_any_element(),
                    LiveObject::Staff => self.live_staff(observation, compact, cx).into_any_element(),
                    LiveObject::Club => self.live_clubs(observation, compact, cx).into_any_element(),
                    LiveObject::Team => self.live_teams(observation, compact, cx).into_any_element(),
                    LiveObject::Stadium => self.live_stadiums(observation, compact, cx).into_any_element(),
                    LiveObject::Nation => self.live_nations(observation, compact, cx).into_any_element(),
                    LiveObject::Competition => self.live_competitions(observation, compact, cx).into_any_element(),
                    LiveObject::Recruitment => self.live_recruitment(observation, cx).into_any_element(),
                    LiveObject::Dashboard => self.live_dashboard(observation, cx).into_any_element(),
                });
        }
        panel
    }
}
