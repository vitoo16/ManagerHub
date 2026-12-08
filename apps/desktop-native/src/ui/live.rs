//! Address-free read-only inspection of one bounded observation. Never an active career.
use super::*;
use managerhub_fm_live::{
    Admission, AttributeCategory, CandidateKind, CandidatePlayer, ClubRelation, LiveError,
    Observation, ObservationCheck, ObservationMode, ObservationTicket, ScanStop,
};

const LIVE_PAGE_SIZE: usize = 25;
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LiveTab {
    #[default]
    Overview,
    Attributes,
    Positions,
    Season,
    Contract,
}

pub(super) struct LiveControls {
    pub(super) search: Entity<InputState>,
    offset: usize,
    selected: Option<u32>,
    tab: LiveTab,
    watch_cancel: Option<Arc<AtomicBool>>,
    check_matched: bool,
    stale: Option<(ObservationTicket, ObservationCheck)>,
}

impl LiveControls {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Name / UID")),
            offset: 0,
            selected: None,
            tab: LiveTab::Overview,
            watch_cancel: None,
            check_matched: false,
            stale: None,
        }
    }
    pub(super) fn reset(&mut self) {
        self.offset = 0;
        self.selected = None;
        self.tab = LiveTab::Overview;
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
    /// One watcher per observation; weak view, cancellation, no roster scan and
    /// no waiting on a busy Workspace. The ticket equality check rejects late
    /// results from an overwritten observation or a changed mode.
    pub(super) fn watch_live(&mut self, ticket: ObservationTicket, cx: &mut Context<Self>) {
        self.live.cancel_watch();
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
                let result = cx.background_spawn(async move {
                    if worker_cancel.load(Ordering::Acquire) {
                        return None;
                    }
                    if worker_ticket.expired() {
                        return Some(ObservationCheck::Expired);
                    }
                    let lock = worker_workspace.try_lock();
                    match lock {
                        Ok(mut workspace) => Some(workspace.check_live(&worker_ticket, &worker_cancel)),
                        Err(std::sync::TryLockError::WouldBlock) => None,
                        Err(std::sync::TryLockError::Poisoned(_)) =>
                            Some(ObservationCheck::Rejected(LiveError::OsFailure)),
                    }
                }).await;
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let Some(result) = result else { continue; };
                let keep_watching = view.update(cx, |this, cx| {
                    let same = matches!(&this.live_admission, Some(Admission::Observed(observation))
                        if observation.ticket() == &current_ticket);
                    if !same || cancel.load(Ordering::Acquire) {
                        return false;
                    }
                    if result == ObservationCheck::ProcessAndDateMatched {
                        // A heartbeat never renews capture age or asserts career identity.
                        if !this.live.check_matched {
                            this.live.check_matched = true;
                            cx.notify();
                        }
                        true
                    } else {
                        this.live_admission = None; // release all old player values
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
        }).detach();
    }

    fn live_refresh_allowed(check: ObservationCheck) -> bool {
        matches!(check, ObservationCheck::DateChanged(_) | ObservationCheck::Expired
            | ObservationCheck::Rejected(LiveError::ChangingDate))
    }

    fn live_stale_status(&self, check: ObservationCheck) -> String {
        match check {
            ObservationCheck::DateChanged(date) => format!("{}: {date}. {}",
                self.t("Game date changed", "Ngày trong game đã thay đổi"),
                self.t("Refresh to observe the selected process again.", "Hãy làm mới để quan sát lại tiến trình đã chọn.")),
            ObservationCheck::Expired => self.t(
                "Observation expired. The old player data is no longer displayed.",
                "Quan sát đã hết hạn. Dữ liệu cầu thủ cũ không còn được hiển thị.").into(),
            ObservationCheck::Rejected(error) => self.live_error(error).into(),
            ObservationCheck::ProcessAndDateMatched => self.t(
                "Process and date matched; career still unverified.",
                "Tiến trình và ngày khớp; chưa xác minh career.").into(),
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
                if label == path { source_name.into() } else { label }
            }
        }
    }

    fn missing_live(&self) -> &'static str {
        self.t("Not decoded", "Chưa giải mã")
    }

    fn live_rating(&self, label: String, value: u8, allow_zero: bool, cx: &App) -> impl IntoElement {
        let palette = if self.dark { DARK_TIERS } else { LIGHT_TIERS };
        let color = attribute_tier(i64::from(value), allow_zero).map(|tier| rgb(palette[tier]).into());
        colored_property(label, value.to_string(), color, cx)
    }

    fn live_club_text(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(|| self.missing_live().into(), |link| {
            format!("{} · UID {}", link.club().name(), link.club().uid())
        })
    }

    fn live_link_description(&self, player: &CandidatePlayer) -> String {
        player.club().map_or_else(|| self.missing_live().into(), |link| match link.relation() {
            ClubRelation::PlayerTeam => self.t("Observed team → club link", "Liên kết đội → CLB quan sát được"),
            ClubRelation::FirstContractTeam => self.t("First contract's team → club (role not verified)", "Đội từ hợp đồng đầu tiên → CLB (chưa xác minh vai trò)"),
        }.into())
    }

    fn live_player_detail(
        &self, observation: &Observation, player: &CandidatePlayer, cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let roster = observation.roster();
        let editor = player.editor_values();
        let tabs = [LiveTab::Overview, LiveTab::Attributes, LiveTab::Positions, LiveTab::Season, LiveTab::Contract];
        let content = match self.live.tab {
            LiveTab::Overview => {
                let mut overview = div().flex().flex_col().gap_1()
                    .child(property("UID".into(), player.uid().to_string(), cx))
                    .child(property(self.t("Club link", "Liên kết CLB").into(), self.live_club_text(player), cx))
                    .child(property(self.t("Relation", "Quan hệ").into(), self.live_link_description(player), cx));
                if let Some(values) = editor {
                    overview = overview
                        .child(property(self.t("Birth date", "Ngày sinh").into(),
                            values.birth_date().map(|date| date.to_string()).unwrap_or_else(|| self.missing_live().into()), cx))
                        .child(property(self.t("Age (calendar, observed date)", "Tuổi (lịch, ngày quan sát)").into(),
                            values.calendar_age(observation.candidate_game_date()).map(|age| age.to_string()).unwrap_or_else(|| self.missing_live().into()), cx))
                        .child(property(self.t("Primary nation link", "Liên kết quốc gia chính").into(),
                            values.primary_nation().map(|nation| format!("{} · UID {}", nation.name(), nation.uid())).unwrap_or_else(|| self.missing_live().into()), cx));
                } else {
                    overview = overview.child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                        self.t("Exact biography and ratings are withheld in public inspection until manager visibility is verified.",
                            "Thông tin tiểu sử và chỉ số chính xác được ẩn khi xem công khai cho đến khi xác minh quyền quan sát của HLV.")));
                }
                overview
                    .when(player.kind() == CandidateKind::PlayerStaff, |panel| panel.child(
                        div().text_sm().child(self.t(
                            "PlayerStaff: player facet only. Staff role, coaching and staff contract not decoded.",
                            "PlayerStaff: mới có phần cầu thủ. Vai trò, huấn luyện và hợp đồng nhân sự chưa giải mã."))))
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
                    for category in [AttributeCategory::Technical, AttributeCategory::Mental, AttributeCategory::Physical, AttributeCategory::Goalkeeping] {
                        panel = panel.child(div().flex().flex_col().gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.live_category_label(category)))
                            .children(ratings.iter().filter(|(field, _)| field.category() == category).map(|(field, value)| {
                                self.live_rating(self.live_attribute_label(field.key(), field.source_name()), *value, false, cx)
                            })));
                    }
                } else {
                    panel = panel.child(self.t("Exact ratings are not included in this public observation.", "Không có chỉ số chính xác trong quan sát công khai này."));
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
                    panel = panel.child(self.t("Exact positions are withheld in public inspection.", "Chỉ số vị trí chính xác được ẩn trong quan sát công khai."));
                }
                panel.into_any_element()
            }
            LiveTab::Season => div().flex().flex_col().gap_1()
                .child(div().text_sm().child(self.t(
                    "Season, competition and team statistics are not decoded from this build yet. No inferred totals.",
                    "Chưa giải mã thống kê theo mùa, giải đấu và đội ở build này. Không suy diễn tổng số.")))
                .children([
                    self.t("Season / competition", "Mùa / giải đấu"),
                    self.t("Appearances", "Số trận"),
                    self.t("Minutes", "Số phút"),
                    self.t("Goals", "Bàn thắng"),
                    self.t("Assists", "Kiến tạo"),
                    self.t("Average rating", "Điểm trung bình"),
                    self.t("Yellow / red cards", "Thẻ vàng / đỏ"),
                ].into_iter().map(|label| property(label.into(), self.missing_live().into(), cx)))
                .into_any_element(),
            LiveTab::Contract => div().flex().flex_col().gap_1()
                .child(property(self.t("Observed club link", "Liên kết CLB quan sát được").into(), self.live_club_text(player), cx))
                .child(div().text_sm().child(self.t(
                    "The club link is not proof of employment or a loan. Contract records, date semantics, wage units and clauses are not admitted.",
                    "Liên kết CLB không chứng minh việc ký hợp đồng hoặc cho mượn. Chưa xác minh bản ghi hợp đồng, ý nghĩa ngày, đơn vị lương và điều khoản.")))
                .children([
                    self.t("Employer / parent club", "Đơn vị ký / CLB chủ quản"),
                    self.t("Contract / loan type", "Loại hợp đồng / cho mượn"),
                    self.t("Role / status", "Vai trò / trạng thái"),
                    self.t("Wage / currency / frequency", "Lương / tiền tệ / kỳ trả"),
                    self.t("Start / expiry", "Ngày bắt đầu / hết hạn"),
                    self.t("Bonuses / clauses / options", "Thưởng / điều khoản / tùy chọn"),
                ].into_iter().map(|label| property(label.into(), self.missing_live().into(), cx)))
                .into_any_element(),
        };
        div().flex_1().min_w_0().min_h_0().flex().flex_col().gap_3()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(player.name().to_owned()))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!(
                "UID {} · {} · {}", player.uid(),
                if player.kind() == CandidateKind::PlayerStaff { "PlayerStaff" } else { "Player" },
                self.t("Provisional · Read-only", "Tạm thời · Chỉ đọc")
            )))
            .child(div().flex().flex_wrap().gap_1().children(tabs.into_iter().enumerate().map(|(i, tab)| {
                let button = Button::new(("live-profile-tab", i)).small().label(self.live_tab_label(tab))
                    .on_click(cx.listener(move |this, _, _, cx| { this.live.tab = tab; cx.notify(); }));
                if self.live.tab == tab { button.primary() } else { button.ghost() }
            })))
            .child(div().id("live-profile-scroll").flex_1().min_h_0().overflow_y_scroll().child(content))
    }

    fn live_roster(&self, observation: &Observation, cx: &mut Context<Self>) -> impl IntoElement {
        let roster = observation.roster();
        let search = self.live.search.read(cx).value().to_string();
        let page = roster.browse(&search, self.live.offset, LIVE_PAGE_SIZE);
        let mut list = div().w(px(380.)).min_h_0().flex().flex_col().gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.t("Observed players", "Cầu thủ quan sát được")))
            .child(Input::new(&self.live.search).disabled(self.busy));
        if let Some(page) = page {
            let total = page.total;
            let offset = page.offset;
            list = list
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(
                    format!("{}–{} / {total}", if total == 0 { 0 } else { offset + 1 }, (offset + LIVE_PAGE_SIZE).min(total))))
                .child(div().id("live-player-rows").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap_1()
                    .children(page.rows.into_iter().map(|player| {
                        let uid = player.uid();
                        let button = Button::new(("live-player", uid as usize)).small()
                            .label(format!("{} · {}", player.name(), uid))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.live.selected = Some(uid);
                                this.live.tab = LiveTab::Overview;
                                cx.notify();
                            }));
                        if self.live.selected == Some(uid) { button.primary() } else { button.ghost() }
                    })))
                .child(div().flex().gap_2()
                    .child(Button::new("live-prev").small().label(self.t("Previous", "Trước"))
                        .disabled(offset == 0).on_click(cx.listener(move |this, _, _, cx| {
                            this.live.offset = offset.saturating_sub(LIVE_PAGE_SIZE); cx.notify();
                        })))
                    .child(Button::new("live-next").small().label(self.t("Next", "Sau"))
                        .disabled(offset + LIVE_PAGE_SIZE >= total).on_click(cx.listener(move |this, _, _, cx| {
                            this.live.offset = offset + LIVE_PAGE_SIZE; cx.notify();
                        }))));
        } else {
            list = list.child(self.t("Search is too long.", "Nội dung tìm kiếm quá dài."));
        }
        let detail = self.live.selected.and_then(|uid| roster.player(uid)).map_or_else(
            || div().flex_1().min_w_0().child(self.t("Select an observed player to inspect.", "Chọn một cầu thủ quan sát được để xem hồ sơ.")).into_any_element(),
            |player| self.live_player_detail(observation, player, cx).into_any_element(),
        );
        div().flex_1().min_h_0().flex().gap_4().child(list).child(detail)
    }

    pub(super) fn live_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let observed = match &self.live_admission {
            Some(Admission::Observed(observation)) => Some(observation),
            _ => None,
        };
        let expired = observed.is_some_and(|observation| observation.ticket().expired());
        let refresh_ticket = observed.map(Observation::ticket).or_else(|| {
            self.live.stale.as_ref().and_then(|(ticket, check)| {
                Self::live_refresh_allowed(*check).then_some(ticket)
            })
        });
        let status: String = if self.live_request {
            self.t("Checking running FM2013…", "Đang kiểm tra FM2013 đang chạy…").into()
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
                    "Process/date heartbeat matched. Player values are point-in-time; career unverified, writing disabled.",
                    "Tiến trình/ngày khớp khi kiểm tra. Dữ liệu cầu thủ tại thời điểm đọc; chưa xác minh career, khóa quyền ghi."),
                Some(Admission::Observed(_)) => self.t("Point-in-time observation. Loaded career is not verified; writing disabled.",
                    "Quan sát tại một thời điểm. Chưa xác minh career đang tải; khóa quyền ghi."),
                Some(Admission::Rejected(error)) => self.live_error(*error),
            }.into()
        };
        let candidates = match &self.live_admission {
            Some(Admission::Choose(candidates)) => candidates.as_slice(),
            _ => &[],
        };
        let mut panel = div().flex_1().min_w_0().min_h_0().flex().flex_col().gap_3().p_4()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("FM2013 · Live Editor"))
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
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                "Editor preview explicitly includes provisional exact ratings and biography; neither option edits FM or opens a save file.",
                "Xem trước Editor cho phép xem chỉ số chính xác và tiểu sử tạm thời; cả hai lựa chọn đều không sửa FM hoặc mở tệp save.")))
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
        if let Some((ticket, check)) = &self.live.stale {
            if Self::live_refresh_allowed(*check) {
                let mode = if ticket.mode() == ObservationMode::EditorPreview {
                    self.t("Editor preview", "Xem trước Editor")
                } else {
                    self.t("Public inspection", "Quan sát công khai")
                };
                panel = panel.child(div().text_sm().text_color(cx.theme().muted_foreground)
                    .child(format!("PID {} · {mode}", ticket.pid())));
            }
        }
        if let Some(observation) = observed.filter(|_| !expired) {
            let roster = observation.roster();
            let players = roster.players().iter().filter(|p| p.kind() == CandidateKind::Player).count();
            let dual = roster.players().len() - players;
            let stop = match roster.stop() {
                ScanStop::SelectedMappingsExhausted => self.t("Selected mappings exhausted", "Đã quét hết vùng được chọn"),
                ScanStop::ByteLimit => self.t("Byte limit", "Giới hạn dung lượng"),
                ScanStop::TimeLimit => self.t("Time limit", "Giới hạn thời gian"),
                ScanStop::RecordLimit => self.t("Record limit", "Giới hạn số bản ghi"),
                ScanStop::MatchLimit => self.t("Match limit", "Giới hạn dấu hiệu"),
                ScanStop::QueryFailed => self.t("Memory query stopped", "Truy vấn bộ nhớ bị dừng"),
            };
            panel = panel.child(div().flex().flex_wrap().gap_3().text_sm()
                .child(format!("PID {} · {} · {}", observation.pid(), observation.build(), observation.candidate_game_date()))
                .child(if roster.mode() == ObservationMode::EditorPreview { self.t("Editor preview", "Xem trước Editor") } else { self.t("Public inspection", "Quan sát công khai") })
                .child(format!("{players} Player · {dual} PlayerStaff"))
                .child(format!("{:.1} MiB · {stop}", roster.attempted_bytes() as f64 / 1_048_576.)))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                    "{}: {} / {} / {} / {}", self.t("Matches / rejected / duplicates / chunk faults", "Dấu hiệu / bị loại / trùng / lỗi khối đọc"),
                    roster.matches(), roster.rejected(), roster.duplicate_records(), roster.read_faults()
                )))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.t(
                    "5-second process/date checks; 2-minute capture limit. Same-day career reloads are not detectable yet.",
                    "Kiểm tra tiến trình/ngày mỗi 5 giây; giới hạn quan sát 2 phút. Chưa phát hiện được tải career khác cùng ngày.")))
                .child(self.live_roster(observation, cx));
        }
        panel
    }
}
