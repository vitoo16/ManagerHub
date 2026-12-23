# ManagerHub — Tài liệu Tổng hợp Kiến trúc & Module (`MASTER-MODULE-GUIDE`)

> **Quy tắc bắt buộc:** Đây là **tài liệu tổng trung tâm (Single Source of Truth)** giải thích kiến trúc, từng crate, từng module và cơ chế kỹ thuật của toàn bộ dự án ManagerHub theo 3 trục: **Đã làm gì (What) · Tại sao / Vì sao (Why) · Cách nào (How)**.
> Mọi PR hoặc commit thêm/sửa/xóa module code phải cập nhật đồng bộ tài liệu này trong cùng commit.

---

## 1. Kiến trúc tổng thể (Rust-First Native Windows + GPUI Kit)

ManagerHub theo kiến trúc **ADR 43 (Live Editor chính)** kết hợp **ADR 25 (Rust-First Native Desktop, không nhúng WebView/Node/React vào runtime production)**:

```mermaid
flowchart TD
    UI["apps/desktop-native (GPUI Kit 0.12.0)\nThin Presentation Layer — Zero unsafe"] --> WS["Workspace + LiveControls\nTyped Request/Response & Worker Thread"]
    WS --> LIVE["crates/fm-live\nFM2013 Live Reader & Typestate Live Writer"]
    WS --> SESS["crates/save-session\nOffline Session, Libraries, Archives, Recovery"]
    WS --> DOM["crates/domain\nCanonical Football Engines (RCA, Roles, Squad, Tactics, Dev)"]
    SESS --> SAVE["crates/fm-save\nOffline .fm AFE v4 Decoder & HMAC-SHA512"]
    SESS --> DOM
    LIVE -->|"ReadProcessMemory / WriteProcessMemory\n(Chỉ cô lập tại platform/*.rs)"| FM["FM2013 13.3.3f359652 (Đang chạy)"]
    FM -->|"FM2013 tự lưu đĩa"| DISK["Save Game (.fm)"]
    LEGACY["apps/web + apps/desktop + packages/*\nLegacy Parity Baseline & TS Differential Oracle"] -. "Đối chứng tự động" .-> DOM
```

### Nguyên tắc thiết kế Rust 2024 áp dụng toàn workspace

| Quy tắc (`rust-skills`) | Cách áp dụng tại ManagerHub |
| --- | --- |
| `proj-mod-by-feature` | Tổ chức submodule theo tính năng (`players/{model,roster,decode}`, `analysis/{state,scoring,render_*}`, `club_modules/{summary,squad,render}`), không dồn hàng nghìn dòng vào 1 file. |
| `api-typestate` & `api-parse-dont-validate` | `LiveWriter` bắt buộc đi qua `DraftPatchSet → ReviewedPatchSet → ConfirmedPatchSet → ApplyReport` ở tầng kiểu dữ liệu; trình biên dịch chặn mọi lệnh ghi chưa qua kiểm duyệt và xác nhận. |
| `api-sans-io` & `test-mock-traits` | Toàn bộ logic giao dịch ghi RAM nằm trong `crates/fm-live/src/writer.rs` qua trait `LiveMemoryPort` (0 dòng `unsafe`), cho phép unit test 100% các tình huống lỗi (stale CAS, short write, readback mismatch, hoàn tác giữ phần dư byte). |
| `unsafe-minimize-scope` & `unsafe-safety-comment` | Workspace đặt `unsafe_code = "forbid"`. Duy nhất `crates/fm-live` đặt `unsafe_code = "deny"` và chỉ cho phép `#[allow(unsafe_code)]` kèm `// SAFETY:` ở các wrapper Win32 nhỏ nhất trong `platform.rs` và `platform/write.rs`. |
| `proj-pub-super-parent` & `api-no-glob-reexports` | Dùng `pub(super)` / `pub(crate)` siết phạm vi hiển thị nội bộ, re-export tường minh từng symbol ở file facade (`players.rs`, `analysis.rs`, `club_modules.rs`). |

---

## 2. Kết quả tái cấu trúc Monolith → Modular Rust 2024 (PR #195)

| File Monolith cũ | Trước (dòng) | Cấu trúc Modular mới | Lý do tách (Why) |
| --- | ---: | --- | --- |
| `crates/fm-live/src/players.rs` | 3.558 | `players.rs` (36) + `players/{model (480), roster (938), decode (977), tests (963)}` | Tách rõ mô hình dữ liệu, bộ chỉ mục/tìm kiếm, codec nhị phân + mode-3 CA/PA, và test; giảm thời gian biên dịch & đọc code. |
| `crates/fm-live/src/platform/watford_qa.rs` + `scripts/qa/watford-editor.ps1` | 1.102 | **Đã xóa bỏ hoàn toàn** → thay bằng `writer.rs` (660 prod + tests) + `platform/write.rs` (178) | Loại bỏ code QA hardcode UID 66 / Watford / `GetPixel` 1920×1009 khỏi source sản phẩm; thay bằng Live Writer tổng quát, an toàn theo ADR 43. |
| `apps/desktop-native/src/workspace.rs` | 5.133 | `workspace.rs` (549) + `workspace/protocol.rs` (247) + `workspace/tests.rs` (4.311) | Tách riêng 4.300 dòng test và giao thức `Request`/`Response` khỏi bộ điều phối `Workspace`. |
| `apps/desktop-native/src/ui/live.rs` | 4.238 | `live.rs` (509) + `live/{presets (233), watch (252), player_view (512), player_detail (380) + player_detail/{overview (503), attributes (211), tactics (594)}, browse (1.015)}` | Chia UI Live theo trách nhiệm rõ ràng: state/lifecycle, staff presets, heartbeat/watch, rating/contract widgets, từng tab hồ sơ cầu thủ độc lập, danh sách & khung chính. |
| `apps/desktop-native/src/ui.rs` | 2.300 | `ui.rs` (436) + `ui/{session_dispatch (949), shell (924)}` | Tách rời vòng đời khởi tạo/gửi-nhận `Request`/`Response` (`session_dispatch.rs`) và 5 khung giao diện desktop (`shell.rs`) khỏi điểm vào `ui.rs`. |
| `crates/fm-live/src/lib.rs` | 1.820 | `lib.rs` (637) + `incarnation.rs` (414) + `projection.rs` (218) + `tests.rs` (579) | Tách riêng kiểm soát incarnation/RTTI/ngày sống (`incarnation.rs`), bộ chiếu cầu thủ phân lô (`projection.rs`) và unit test (`tests.rs`) khỏi facade công khai `lib.rs`. |
| `crates/fm-live/src/writer.rs` | 1.207 | `writer.rs` (717) + `writer/{codec (132), tests (372)}` | Tách tầng ánh xạ địa chỉ/mã hóa byte từng trường (`writer/codec.rs`) và toàn bộ unit test (`writer/tests.rs`) để sẵn sàng mở rộng trường mới sạch sẽ. |
| `apps/desktop-native/src/ui/live/analysis.rs` | 3.145 | `analysis.rs` (16) + `analysis/{state (509), scoring (233), render_roles (660), render_dev (635), render_dashboard (359), tests (692)}` | Tách rạch ròi state quản lý tab, bộ chấm điểm thuần Rust, 3 màn hình GPUI độc lập và test. |
| `apps/desktop-native/src/ui/live/club_modules.rs` | 2.061 | `club_modules.rs` (8) + `club_modules/{summary (470), squad (345), render (542), tests (654)}` | Tách bộ gộp dữ liệu Season/Contracts/Finance, bộ tối ưu Squad/Youth/Set-Piece, phần vẽ GPUI và test. |

---

## 3. Chi tiết từng Crate & Module (What · Why · How)

### 3.1. `crates/fm-live` — Kết nối, Đọc & Ghi trực tiếp FM2013 (`13.3.3f359652`)

| Module | Đã làm gì (What) | Tại sao / Vì sao (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `src/lib.rs`, `src/incarnation.rs`, `src/projection.rs`, `src/tests.rs` | Public API facade (`lib.rs`): `Observation`, `ObservationTicket`, `ObservationMode`, `LiveError`, `Admission`, `discover`/`observe`/`check_observation`/`refresh_observation`; kiểm soát thực thể gốc & ngày sống (`incarnation.rs`); truy vấn chiếu cầu thủ theo batch 256 (`projection.rs`); bộ test cô lập (`tests.rs`). | Giữ toàn bộ địa chỉ heap, `ObjectAnchor` và handle Windows ẩn bên trong crate (ADR 43) đồng thời chia nhỏ trách nhiệm rõ ràng theo Rust 2024 (mỗi file sản phẩm < 650 dòng). | `incarnation.rs` kiểm tra RTTI vtable của `GAME`, `DATABASE`, `DATABASE_SUMMARY`, `COMP_MANAGER`, `LOAD_UTILITY == "NONE"`, `SAVE_UTILITY active == 0`, đọc ngày từ `CURRENT_DATE → SI_DATE`; `projection.rs` cuộn theo lô tối đa 256 UID và đọc đối chứng 2 lần (`read_for_review`). |
| `src/clubs.rs` | `ClubIndex`, `ObservedClub`, `ClubPage`: lập chỉ mục CLB liên kết từ tập cầu thủ quan sát được. | FM2013 live scan phát hiện CLB qua liên kết cầu thủ; cần phân biệt rõ CLB liên kết sạch với bản ghi xung đột. | Nhóm UID cầu thủ theo CLB đích, loại trừ mâu thuẫn (`conflicted_club_uids`), hỗ trợ phân trang ổn định. |
| `src/players.rs` | Facade module của nhóm `players/*`, re-export tường minh từng kiểu công khai. | Tránh file 3.500 dòng và cấm glob re-export (`api-no-glob-reexports`). | Khai báo `mod model; mod roster; pub(crate) mod decode; #[cfg(test)] mod tests;` với `pub use` từng item. |
| `src/players/model.rs` | Định nghĩa toàn bộ cấu trúc dữ liệu không chứa địa chỉ: `CandidatePlayer`, `EditorValues`, `AbilitySummary`, `PlayerVitals`, `HiddenAttributes`, `PersonalityAttributes`, `ObservedContract`, `PlayerSeasonStats`, `ObservedStaff/Stadium/Nation/Competition/Team`, `PlayerFields`. | Bảo đảm cách ly tuyệt đối giữa chế độ `Public` (chỉ thông tin công khai + Season Stats) và `EditorPreview` (chỉ số ẩn, CA/PA, hợp đồng). | Bitmask `PlayerFields` tự lọc `for_mode(Public)` ở biên đọc; các trường nội bộ dùng `pub(super)` để chỉ `players/*` truy cập được. |
| `src/players/roster.rs` | `RosterObservation`, `GraphDiagnostics`, `PlayerSearch`, `StaffFacet`, `SyntheticPlayerFixture`. | Cung cấp tìm kiếm Unicode không phân biệt hoa thường, phân trang giới hạn, lọc theo CLB và thống kê độ phủ từng nhóm đối tượng. | Sắp xếp chỉ mục theo UID (`binary_search`), chuẩn hóa chuỗi bằng `contains_ci` (tương thích ký tự tiếng Việt/Unicode), không quét lại RAM khi đổi tab. |
| `src/players/decode.rs` | Codec giải mã & mã hóa nhị phân FM2013 (`13.3.3f359652`): RTTI markers, UTF-16 strings, attributes, positions, contracts, `PLAYER_STATS_INFO`, và **CA/PA mode-3 (`decode_ca_mode3`, `decode_pa_mode3`, `encode_ca_mode3`, `encode_pa_mode3`)**. | FM2013 mã hóa CA/PA theo địa chỉ hiệu dụng (mode-3 XOR + rotate) và lưu chỉ số cầu thủ dưới dạng `u8` (scale `×5` trong `1..=100`). | Đọc 2 lần liên tiếp (`before == after`) để chống đọc xé dữ liệu (torn read); dùng checked arithmetic toàn bộ cho mọi phép cộng offset. |
| `src/players/tests.rs` | Bộ unit test cô lập của `players/*` (giải mã dual class, CA/PA mode-3, hợp đồng, Unicode search, cách ly Public). | Tách gần 1.000 dòng test khỏi file nguồn sản phẩm. | Dựng bộ nhớ ảo bằng `BTreeMap<u32, u8>` và kiểm tra mọi biên lỗi. |
| `src/writer.rs`, `src/writer/codec.rs`, `src/writer/tests.rs` | **Engine ghi trực tiếp tổng quát (0 dòng `unsafe`)**: typestate pipeline (`DraftPatchSet → ReviewedPatchSet → ConfirmedPatchSet → ApplyReport`), `CompensationReceipt`, `LiveMemoryPort` (`writer.rs`); codec ánh xạ địa chỉ & encode/decode byte (`writer/codec.rs`); bộ unit test giả lập RAM (`writer/tests.rs`). | Thay thế hoàn toàn `watford_qa.rs` (hardcode UID 66 + `GetPixel`) và tách sạch tầng codec để dễ mở rộng thêm trường mới mà không làm phình bộ máy giao dịch. | **3 pha giao dịch:** (1) Kiểm tra `verify_live_state` + Compare-and-Swap toàn bộ `expected_old` trước khi ghi byte đầu tiên (sai 1 trường → hủy cả batch, không chạm RAM); (2) Ghi tuần tự, kiểm tra đủ `bytes_written`, đọc lại (`readback`) giải mã xác nhận ngay lập tức; (3) Kiểm tra lại `verify_live_state` cuối batch. Lưu raw byte gốc (gồm cả phần dư làm tròn) trong `CompensationReceipt` mờ để hoàn tác bit-for-bit. |
| `src/platform.rs` | Ranh giới Win32 đọc tiến trình: tìm `fm.exe`, kiểm tra SHA-256 file thực thi, x86 WoW64, `creation_ticks`, `image_base`, `check_bound_observation`, `project_players`. | Cô lập mọi lời gọi Win32 đọc tiến trình vào 1 nơi duy nhất được kiểm duyệt an toàn. | Dùng `OpenProcess` quyền tối thiểu (`PROCESS_QUERY_INFORMATION \| PROCESS_VM_READ \| SYNCHRONIZE`), `VirtualQueryEx`, `ReadProcessMemory`. |
| `src/platform/roster.rs` | Bộ quét vùng nhớ có giới hạn (byte limit, time limit, batch tối đa 256 UID) và đọc theo yêu cầu (`lazy projection`). | Tránh ngốn RAM và đảm bảo tải danh sách 17.912 cầu thủ không gây treo UI. | Duyệt vùng `MEM_COMMIT` đọc được qua `VirtualQueryEx`, khớp RTTI vtable của 7 nhóm đối tượng, thu thập `ObjectAnchor` gọn nhẹ. |
| `src/platform/write.rs` | Adapter Win32 hẹp (~178 dòng) triển khai `LiveMemoryPort` cho `WriteProcessMemory`. | Chỉ module này được phép mở quyền `PROCESS_VM_WRITE \| PROCESS_VM_OPERATION`, tách biệt hoàn toàn với đường đọc mặc định. | Trước mỗi lần `WriteProcessMemory`, gọi `check_bound_observation` + `verify_object_anchor` + `query_region` xác nhận trang nhớ `MEM_COMMIT` có quyền ghi (`PAGE_READWRITE` / `PAGE_WRITECOPY`) và đủ kích thước, sau đó trả đúng `bytes_written`. |

---

### 3.2. `crates/domain` — Bộ máy Nghiệp vụ Bóng đá Chuẩn (Canonical Football Engines)

> **Tại sao tách riêng thành crate `domain`?** Không phụ thuộc OS, Win32 hay GPUI; chia sẻ 100% quy tắc bóng đá cho cả Live Session và Offline `.fm`, đồng thời đối chứng trực tiếp 1-1 với TypeScript oracle (`packages/domain`) qua các file `crates/domain/tests/*_parity.rs`.

| Module | Đã làm gì (What) | Tại sao / Vì sao (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `src/rca.rs` | Đánh giá **Advisory RCA** (Recommended Current Ability), trọng số 10 nhóm vị trí, quy tắc chân không thuận (`weaker_foot`), `inspect_ability`, `inspect_fm2013_draft`, `DraftCa`. | Cung cấp ước tính CA minh bạch theo trọng số vị trí (630/630 trọng số đã đối chiếu khớp `FMRTE 26/Ratings/rca.json`), không bao giờ tự động tăng PA. | Nạp nhúng `packages/domain/src/rca-model.json` qua `OnceLock`, tính trung bình có trọng số quan sát được, áp hệ số tuyến tính theo nhóm vị trí, làm tròn chuẩn ECMAScript. |
| `src/roles.rs` + `roles/comparison.rs` | Danh mục 28 vai trò FM2013 (`Position × Role × Duty`), chấm điểm độ phù hợp vai trò (`score_duty`) và so sánh 2 cầu thủ trên cùng một nhiệm vụ. | Phân tách rõ **độ hợp chỉ số (`/100`)** với **độ quen vị trí (`0–20`)**; tránh nhân bản logic chấm điểm giữa Player Lab, Tactics và Recruitment. | Chấm điểm trực tiếp trên closure tra cứu chỉ số (zero-clone), giữ lại bằng chứng từng chỉ số then chốt (`evidence`). |
| `src/development.rs` + `development/pathway.rs` | Mô phỏng phát triển cầu thủ theo kịch bản A/B, phân bổ điểm cộng (`1..=40`), khóa chỉ số, và mô hình lộ trình 3 mùa giải có xét tuổi, khối lượng tập & giới hạn PA. | Giúp người chơi lập kế hoạch tập luyện/đổi vị trí có căn cứ mà không sửa dữ liệu gốc. | Phân bổ tham lam có ràng buộc khóa & ngưỡng mục tiêu; cảnh báo khi vượt PA hoặc cần tập vị trí mới (`FeasibilityWarning`). |
| `src/squad.rs` + `squad/depth.rs` | Bộ tối ưu đội hình Best XI (`4-3-3`, `4-2-3-1`) cho Plan A/B, khóa vị trí, loại trừ cầu thủ, đo độ sâu dự bị & xoay tua. | Đảm bảo không bao giờ xếp trùng 1 cầu thủ vào 2 vị trí và so sánh Plan A/B công bằng. | Giải bài toán gán tối ưu 11 vị trí duy nhất từ tập ứng viên đủ điều kiện quen vị trí (`>= 15`). |
| `src/tactical.rs` | Chẩn đoán hình khối 2 pha (có bóng / không bóng) và tương tác giữa các vai trò (lộ khoảng trống trung vệ, dâng cao 2 biên thiếu bọc lót, chồng lấn trung tuyến), kèm gợi ý chỉnh sửa có thể hoàn tác. | Cung cấp phân tích chiến thuật giải thích được (MH-07/08/09) thay vì chấm điểm hộp đen. | Đánh giá hình học lưới tọa độ sân bóng trên đội hình 11 người hoàn chỉnh, trả về danh sách `finding` + hành động điều chỉnh gắn chặt ID. |
| `src/set_piece.rs` | Lập kế hoạch 6 bài tình huống cố định (Phạt góc tấn công/phòng ngự, Đá phạt, Ném biên, Phạt đền) từ 10 cầu thủ ngoài sân của Best XI. | Tránh phân công trùng lặp và minh bạch lý do chọn chuyên gia (MH-10). | Chấm điểm từng vai trò cố định theo bộ trọng số chuẩn, gán không trùng lặp và tôn trọng ưu tiên thủ công. |
| `src/recruitment.rs` | Tính mức đóng góp đội hình, độ nhạy chiều sâu vị trí và thử nghiệm ghép cầu thủ mục tiêu vào XI giả lập (MH-12). | Trả lời câu hỏi "mua cầu thủ này thay ai và nâng XI thêm bao nhiêu điểm". | Loại cầu thủ đá chính hiện tại, chạy lại `squad::Optimizer` có và không có ứng viên để đo chênh lệch chuẩn xác. |
| `src/club_planning.rs` & `club_strategy.rs` | Phân tích thời hạn hợp đồng, ngân sách chuyển nhượng/lương, kịch bản mua bán What-if, đội trẻ U21 và kế hoạch kế thừa 1/3/5 năm (MH-13/14/19/21/22/23). | Hợp nhất dữ liệu hợp đồng & đội hình thành quyết định chiến lược CLB. | Chuẩn hóa mốc ngày career qua `calendar.rs`, phân loại rủi ro hết hạn hợp đồng và chạy lại XI khi mất cầu thủ sắp hết hạn. |
| `src/matchday.rs`, `opposition.rs`, `training.rs` | Chuẩn bị ngày thi đấu (Plan C khi vắng 1–3 trụ cột, chọn đội trưởng, phân tích đối thủ, ưu tiên tập luyện theo khoảng trống chỉ số) (MH-15/16/17/18/20/24). | Hỗ trợ vận hành từng trận đấu dựa trên dữ liệu quan sát thật. | Dùng chung `squad::Optimizer` và `roles` để bảo đảm kết quả nhất quán với Squad Planner. |
| `src/drafts.rs` & `draft_presets.rs` | Danh mục 128+ trường nháp chuẩn hóa, quy tắc hợp lệ (range/type), 10 preset cầu thủ/CLB/đội hình và mass-edit preview (MH-03). | Dùng chung 1 bảng quy tắc sửa đổi cho cả Editor offline và Editor live. | Biểu diễn thưa (sparse diff map), tách riêng trạng thái bản nháp với dữ liệu gốc. |
| `src/calendar.rs` | Tiện ích tính toán ngày tháng an toàn (năm nhuận, gia hạn hợp đồng theo tháng/năm). | Tránh lỗi tràn ngày tháng (ví dụ 29/02) hoặc ngày sentinel hết hạn giả. | Dùng `chrono::NaiveDate` với `checked_add_months`. |

---

### 3.3. `crates/fm-save` — Giải mã tệp Save Offline `.fm` (AFE v4)

| Module | Đã làm gì (What) | Tại sao / Vì sao (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `src/archive.rs` & `archive/candidate.rs` | Đọc cấu trúc container AFE v4 / FMF, giải nén zlib, giải mã từng member AES-128-CTR và xác thực footer 64-byte `HMAC-SHA512`. | Giữ khả năng phân tích file `.fm` offline độc lập mà không bao giờ thay đổi file gốc của người dùng. | Đọc tuần tự có giới hạn dung lượng/tỷ lệ nén (chống zip bomb), khóa ký đọc lúc chạy từ `fm.exe` (không nhúng byte bản quyền trong source). |
| `src/game_db/*` & `game_db/layout/*` | Giải mã toàn bộ **51 bảng** của `game_db.dat` (`0x757`–`0x774`): Player, Staff (kèm 18 chỉ số `NON_PLAYING_DATA`), Club, Team, Stadium, Nation, Competition, Contracts, Humans. | Tạo mô hình dữ liệu đầy đủ cho phân tích lịch sử/offline với kiểm tra `remaining == 0` tuyệt đối. | Chia layout nhị phân theo từng thực thể (`person.rs`, `club.rs`, `human.rs`, `common.rs`), chỉ giữ trường đã xác minh. |
| `src/lang_db.rs`, `summary.rs`, `binary.rs` | Đọc `lang_db.dat` (15 bảng chuỗi tĩnh cho tên sân vận động/giải đấu/thành phố chưa sửa), `save_game_summary.dat`, và reader nhị phân checked. | Giải quyết các tên gốc không lưu trong file `.fm` và tách rõ nguồn gốc tên (`nameProvenance`). | Tra cứu theo UID trên bản chỉ mục chỉ đọc. |

---

### 3.4. `crates/save-session` — Phiên Lưu trữ, Thư viện Người dùng & Khôi phục

| Nhóm Module | Đã làm gì (What) | Tại sao / Vì sao (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `lib.rs`, `drafts.rs`, `batch_drafts.rs`, `ability.rs` | Quản lý phiên `SelectionSession` offline thống nhất, số phiên bản (`revision`), tách chế độ Realism/Editor, giao dịch nháp thưa & Undo/Redo. | Bảo đảm mọi tab/module dùng chung 1 phiên duy nhất, không giải mã lại file mỗi lần chuyển tab. | Đóng gói truy vấn theo `(source_id, revision)` và kiểm tra token chống dữ liệu cũ (stale). |
| `squad.rs`, `development.rs`, `recruitment.rs`, `club_planning.rs`, `club_strategy.rs`, `matchday.rs`, `staff_briefing.rs`, `reports.rs`, `file_export.rs` | Lớp điều phối truy vấn có giới hạn (bounded DTOs) giữa `fm-save` và `domain`, kèm xuất báo cáo CSV an toàn (chống formula injection `=`, `+`, `-`, `@`). | Giữ tầng UI mỏng, không đẩy toàn bộ database lên giao diện. | Chiếu dữ liệu theo trang & theo đúng chế độ quyền (`ReadMode`), làm sạch tên file và ô CSV trước khi xuất. |
| `preferences.rs`, `live_stats.rs`, `artifacts.rs`, `player_library/*`, `historical_library.rs`, `inspection_library.rs`, `development_library.rs`, `workbench.rs`, `portable_json.rs` | Lưu trữ cục bộ bền vững cho cài đặt giao diện (Dark/Light, VI/EN), cấu hình cột thống kê Live, kế hoạch Plan A/B, shortlist, kịch bản phát triển, thư viện lịch sử và xuất/nhập bản sao lưu JSON v1. | Bảo toàn 100% dữ liệu người dùng giữa các lần khởi động và hỗ trợ di chuyển an toàn từ bản Web/Tauri cũ sang GPUI native. | Ghi nguyên tử qua file tạm + khóa CAS chống ghi đè đồng thời; xác thực chặt schema & SHA-256 khi khôi phục. |
| `recovery_inventory.rs` & `writer_candidate/*` | Khung kiểm tra phục hồi D4 (chỉ dùng cho đường offline thử nghiệm, có khóa độc quyền, journal digest và kiểm tra dung lượng ổ đĩa). | Phục vụ kiểm thử độ an toàn thay thế file Windows (`ReplaceFileW`) mà không ảnh hưởng đường Live Editor chính. | Tách sau feature thử nghiệm; không tự động ghi đè save gốc khi chưa qua D5. |

---

### 3.5. `apps/desktop-native` — Ứng dụng Windows Native GPUI Kit (`=0.12.0`)

| Module / Thư mục | Đã làm gì (What) | Tại sao / Vì sao (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `src/main.rs`, `theme.rs`, `profile.rs`, `ui.rs`, `ui/session_dispatch.rs`, `ui/shell.rs` | Khởi tạo ứng dụng GPUI native (`ui.rs` 436 dòng: `Language`, `RosterTable`, `Render`, `run()`), vòng đời phiên & xử lý `Request`/`Response` (`ui/session_dispatch.rs`), và 5 vùng giao diện chính `toolbar`/`sidebar`/`roster`/`inspector`/`status` (`ui/shell.rs`). | Đạt tốc độ khởi động ~460 ms, RAM ~75–96 MiB và chấm dứt file `ui.rs` nguyên khối 2.300 dòng khó bảo trì. | Kết xuất trực tiếp bằng GPUI Kit native components; tách luồng tính toán nặng sang `background_spawn`, gọi liên module qua `pub(super)`. |
| `src/workspace.rs` + `workspace/protocol.rs` + `workspace/*_library.rs` + `workspace/tests.rs` | Điều phối tất cả tác vụ bất đồng bộ cho phiên Offline, thư viện lưu trữ và xuất file theo giao thức `Request` / `Response`. | Tránh chặn luồng UI chính và dễ kiểm thử toàn diện (4.300 dòng test nằm gọn trong `workspace/tests.rs`). | Nhận `Request` có kiểu dữ liệu tĩnh, xử lý tuần tự trên worker, trả `Response` đã cắt gọn theo trang. |
| `src/live_review.rs` | Logic thuần quản lý lịch sử bản nháp Live (`DraftHistory`), đối chiếu `Original / Draft / FM at check` (`FieldReview`), tính toán bản nháp Auto Match CA (`follow_draft_ca`) không ảnh hưởng PA. | Tách logic kiểm tra bản nháp khỏi GPUI để test độc lập 100%. | Lưu giá trị gốc lần đầu chỉnh sửa theo `(uid, key)`; hỗ trợ bỏ từng trường và hoàn tác nhóm thao tác. |
| `src/ui/live.rs` | Khai báo hệ thống submodule `ui/live/*`, các enum trạng thái (`LiveTab`, `LiveObject`, `ClubTab`, `StaffTab`, `OpenTab`) và cấu trúc `LiveControls`. | Điểm neo gọn gàng (509 dòng thay vì 4.238 dòng) quản lý vòng đời phiên Live và thanh tab đa đối tượng. | Mọi thao tác reset/đổi đối tượng đều hủy tác vụ nền cũ (`cancel_watch`, `cancel_pending_open`) để tránh dữ liệu đến muộn ghi đè UI. |
| `src/ui/live/presets.rs` | Định nghĩa 8 vai trò mẫu (`StaffPresetRole`) cho bản nháp nhân sự trong Editor Preview. | Tách bảng dữ liệu hằng số dài ra khỏi luồng điều khiển chính. | Ánh xạ từng vai trò sang danh sách chỉ số cần nâng và thông điệp bảo toàn song ngữ EN/VI. |
| `src/ui/live/watch.rs` | Vòng lặp heartbeat kiểm tra phiên FM mỗi 5 giây (`watch_live`), ánh xạ trạng thái hết hạn/lỗi (`LiveError`), nhãn song ngữ EN/VI và xử lý `Ctrl+Z` (`undo_live_draft`). | Phát hiện ngay khi FM đóng, đổi career hoặc sang ngày mới mà không quét lại toàn bộ RAM. | Chạy tác vụ nền định kỳ kiểm tra `ObservationTicket`; tự xóa cache và thông báo khi nguồn đổi. |
| `src/ui/live/preflight.rs` | **Trung tâm `Ctrl+S` Preflight, Auto Match CA & Xác nhận Ghi trực tiếp vào FM2013 + Hoàn tác ghi (`Undo Live Apply`).** | Bảo đảm luồng chỉnh sửa an toàn tuyệt đối: luôn đọc tươi lại từ FM trước khi mở nút **Xác nhận ghi vào FM2013**, và luôn cho phép hoàn tác về byte gốc. | `Ctrl+S` → gọi `read_for_review` (đọc uncached 2 lần kiểm tra ổn định) → tạo `DraftPatchSet → ReviewedPatchSet` → hiển thị nút **Xác nhận ghi vào FM2013 (N)** → gọi `Observation::apply_patches` trên worker → lưu `CompensationReceipt` cho nút **Hoàn tác ghi FM** (`Observation::compensate_patches`). |
| `src/ui/live/player_view.rs`, `player_detail.rs`, `player_detail/{overview,attributes,tactics}.rs` | Hiển thị ô chỉ số màu 7 bậc (có chỉnh sửa `+`/`-` ở Editor Preview), thẻ hợp đồng, thống kê thi đấu công khai và tách riêng 6 tab hồ sơ cầu thủ (`player_detail.rs` 380 dòng làm khung điều phối; `overview.rs`, `attributes.rs`, `tactics.rs` vẽ từng tab độc lập). | Chấm dứt hàm `live_player_detail` dài 1.640 dòng và đáp ứng chuẩn P05 UX (phân biệt rõ số `0` thật với dữ liệu không có). | Dùng chung `profiles::profile_frame`, giữ nguyên trạng thái cuộn và chỉ nạp dữ liệu chi tiết theo nhu cầu (`queries.rs`). |
| `src/ui/live/browse.rs` | Thanh công cụ **Kết nối game / Xem trước Editor / Làm mới / Ngắt kết nối**, danh sách cầu thủ/CLB/SVD, bố cục chia đôi responsive và thanh thông báo xác nhận ghi/hoàn tác. | Tập trung toàn bộ luồng điều hướng cấp cao của Live Editor vào một file rõ ràng. | Đã loại bỏ 100% banner/logic Watford QA; gắn trực tiếp nút `Confirm Apply to FM2013` và `Undo Live Apply` vào thanh hành động. |
| `src/ui/live/queries.rs`, `finder.rs`, `profiles.rs`, `graph.rs`, `staff.rs`, `recruitment.rs` | Bộ điều phối lazy query & cache (`queries.rs`), tìm kiếm nhanh đa đối tượng (`finder.rs`), khung hồ sơ & tab mở (`profiles.rs`), duyệt Team/Nation/Competition (`graph.rs`), hồ sơ nhân sự (`staff.rs`) và tìm người thay thế theo vai trò (`recruitment.rs`). | Giữ tốc độ phản hồi mượt với 17.912+ cầu thủ và cho phép nhảy qua lại giữa Player ↔ Club ↔ Staff ↔ Stadium mà không mất truy vấn. | Mỗi truy vấn nền mang token định danh duy nhất; nếu người dùng hủy hoặc đổi tab, kết quả đến muộn bị loại bỏ trước khi công bố. |
| `src/ui/live/analysis/*` | Mô-đun phân tích Live hoàn chỉnh gồm 8 file: `state.rs` (trạng thái kịch bản theo từng cầu thủ/nhiệm vụ), `scoring.rs` (gọi `domain::{rca, roles}`), `comparison.rs` (so sánh 2 cầu thủ cùng duty), `guide.rs` (giải thích lộ trình 3 mùa), `render_roles.rs`, `render_dev.rs`, `render_dashboard.rs`, `tests.rs`. | Chấm dứt tình trạng file `analysis.rs` 3.145 dòng khó bảo trì; tái sử dụng 100% `crates/domain`. | Chia rõ lớp trạng thái thuần, lớp chấm điểm và 3 file vẽ GPUI riêng biệt. |
| `src/ui/live/club_modules/*` | Mô-đun phân tích CLB Live gồm 5 file: `summary.rs` (Season Leaders, Contracts, Finance), `squad.rs` (Best XI, Set-Pieces, Youth U21), `render.rs` (vẽ 5 tab CLB), `tests.rs`. | Tổng hợp dữ liệu CLB trực tiếp từ nhóm cầu thủ liên kết theo từng batch tối đa 256 người. | Dùng `Observation::fold_player_projections` để gộp có kiểm soát bộ nhớ, hủy ngay nếu phát hiện career thay đổi giữa chừng. |
| `src/ui/{squad,matchday,club_planning,development,player_library,scout,mass,presets,historical_library,inspection_library,appearance_backup,artifact_archive,workbench_archive,recovery,reports,live_stats,file_dialog}.rs` | Toàn bộ các màn hình Offline / Thư viện / Sao lưu / Cài đặt cột thống kê phục vụ đủ 27 module sản phẩm. | Bảo toàn 100% tính năng từ bản Tauri/React cũ khi chuyển hẳn sang GPUI native (Contract 26). | Giao tiếp qua `Workspace` bằng `Request`/`Response` định kiểu, không truy cập đĩa trực tiếp từ UI. |

---

### 3.6. Legacy Parity Baseline (`apps/web`, `apps/desktop`, `packages/*`)

| Thư mục | Đã làm gì (What) | Tại sao còn giữ (Why) | Cách nào (How) |
| --- | --- | --- | --- |
| `packages/domain` | Bộ máy TypeScript gốc + file nguồn chung `rca-model.json`, `fm2013-live-profile.json`, `squad-formations.json`. | Đóng vai trò **Differential Oracle** (479 Vitest) để kiểm chứng chéo kết quả của `crates/domain` và `crates/save-session`. | Chia sẻ trực tiếp các file JSON cấu hình; các test `*_parity.rs` so sánh đầu ra Rust vs TS. |
| `packages/{ui,storage,motion}`, `apps/web`, `apps/desktop` | Giao diện React/Vite + Tauri host cũ. | Duy trì baseline đối chứng (`release-legacy`) theo Contract 26 cho đến khi GPUI hoàn tất toàn bộ cổng chấp nhận `L7`. | Không nhúng vào `apps/desktop-native`; được kiểm thử độc lập bởi `npm run test` và Playwright. |

---

## 4. Trạng thái trung thực các Cổng kiểm thử (`L0–L7`) & Việc cần làm tiếp

| Hạng mục | Trạng thái hiện tại | Bằng chứng & Ghi chú trung thực |
| --- | --- | --- |
| **Kiến trúc, Tách Monolith Rust 2024 & Tương thích Node 26** | **Đã hoàn thiện đợt 1 & 2** | Đã tách toàn bộ các monolith lớn nhất (`players.rs`, `workspace.rs`, `ui/live.rs`, `ui/live/analysis.rs`, `ui/live/club_modules.rs`, `ui.rs`, `fm-live/src/lib.rs`, `fm-live/src/writer.rs`, `ui/live/player_detail.rs`), loại bỏ hoàn toàn `watford_qa.rs` / `watford-editor.ps1`, và chuyển `FixedWidthPatch` sang cú pháp TypeScript thuần erasable (bỏ cờ `--experimental-transform-types` đã bị gỡ ở Node 26) giúp `cargo test --workspace --locked` chạy xanh 100% trên cả Node 24 lẫn Node 26. |
| **Live Reader (L1–L4)** | **Đã hoạt động & có bằng chứng thực tế** | 100% parity trên Career A (4.064 UID) & Career B (5.087 UID), xử lý mượt Career C (17.912 UID), Public Season Stats & Penalties khớp FM2013. |
| **General Live Writer (`crates/fm-live/src/writer.rs` + `platform/write.rs`)** | **Đã vượt qua kiểm tra trực tiếp trên FM2013 thật (`MH195-QA-B`, `PID 29500`)** | Hỗ trợ đầy đủ 49 attributes, 15 positions/feet, mode-3 CA & PA + `CompensationReceipt` Undo + GPUI `Ctrl+S` confirm. **Bằng chứng live thực tế (`crates/fm-live/tests/live_writer_roundtrip.rs`, 8,24s):** vượt qua cả `Player` (`uid=66`: Passing `14→15→14`, `pos:MC 20→19→20`, `CA 144→145→144`, `PA 168→169→168`) lẫn `PlayerStaff` (`uid=9214`: Passing `9→10→9`, `pos:MC 20→19→20`, `CA 35→36→35`, `PA 130→131→130`), chặn stale CAS không chạm RAM, đọc lại hoàn tác bit-for-bit (khớp `ratings_fingerprint`), cầu thủ đối chứng (`uid=1145`) và SHA-256 cả hai file QA giữ nguyên tuyệt đối. Còn lại để khép L5 hoàn toàn: thử lưu qua `Continue → Save Game → Đóng/Mở lại FM` trên career thứ hai. |
| **Auto Match CA (RCA)** | **Đã kiểm chứng thực nghiệm trên 11.291 cầu thủ FM2013, hiệu chỉnh `WideMidfielder` & bật trong Editor Preview** | **REA FMRTE 26:** `Ratings/rca.json` chỉ chứa 630 trọng số (khớp 630/630); `FmrteAvalonia.dll` (`ev_d8d3e50d...`) chỉ chứa UI bindings; `Fmrte.Framework.dll` mã hóa trong `uAutp` (tuyệt đối không giải mã). **Đối chứng thực nghiệm trên 5 save FM2013 cục bộ (`n = 11.291` cầu thủ duy nhất, chỉ đọc):** nhóm đơn vị trí thuần (`n = 5.448`) đạt **`R² = 0,9799`, `bias = +0,05`, `MAE = 4,41`, `p50 = 4,0`**. Đã cập nhật hệ số `WideMidfielder` trong `packages/domain/src/rca-model.json` từ fallback universal `(-101,24 / 18,673)` sang OLS thực nghiệm `(-95,03 / 18,093)` (`n = 517`, `R² = 0,9772`, SHA-256 model mới `2a050d8f...`), dùng chung tự động cho cả Rust (`crates/domain`) và TypeScript (`packages/domain`). Người dùng bật/áp CA ước tính trong bản nháp và chủ động xác nhận qua `Ctrl+S` (không bao giờ tự tăng PA). |
| **Mở rộng Ghi Staff / Club / Stadium / Contract & L6–L7 Production GO** | **Bước kế tiếp** | Tái sử dụng cùng kiến trúc `LiveMemoryPort` / `FieldPatch` cho Staff, Club, Stadium; nối các module còn offline-only sang Live Session và chạy `release-native` + UAT cuối. |
