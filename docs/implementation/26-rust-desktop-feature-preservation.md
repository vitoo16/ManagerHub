# ManagerHub — Rust-first Desktop Migration & Feature Preservation Contract

> **2026-12-08 owner-approved primary-source overlay:** [ADR 43 — Live Editor](43-live-editor-architecture-adr.md), [P05 — Live object profiles UX](../product/05-live-object-profiles-ux.md) and [L0–L7 acceptance](44-live-editor-acceptance.md) are the new source/interaction requirements. FM2013 runs and loads the career; ManagerHub connects to that career and uses one shared live session. Certified live apply does not require game restart/reload. The original-path file workflow, D4/D5 file-specific tests and diagrams below are retained for the optional offline baseline and historical evidence, not the primary live workflow. All 27 modules, seven phases, GPUI, data safety, resource and quality gates remain in force. No module or writer is newly certified.

**Ngày:** 30/11/2026 · Cập nhật renderer 04/12/2026

**Vai trò:** Tech Lead / Architecture Reviewer

**Đối tượng sử dụng:** DEV/Agent tiếp tục phát triển ManagerHub trên Windows.

**Baseline đã đối chiếu:** `vitoo16/ManagerHub`, `main@301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1` (merge PR #134). Remote main và checkout khớp SHA tại thời điểm lập tài liệu.

**Trạng thái:** đặc tả triển khai và nghiệm thu, KHÔNG phải báo cáo đã migrate, đã build desktop hay đã chứng nhận writer.

**Quyết định của chủ dự án:** dùng Rust làm nền tảng, cài đặt app trên Windows, mở và lưu trực tiếp file FM2013 ở đường dẫn gốc, RAM thấp, code sạch, không bỏ tính năng.

> **Lệnh thực hiện cho DEV:** Đọc toàn bộ tài liệu này, ADR Desktop, AGENTS.md và các tài liệu có thẩm quyền ở mục 2. Bắt đầu từ main mới nhất đã được chấp nhận. Xây dựng bản desktop Rust-first bằng các bước migration có thể kiểm chứng, không tạo ứng dụng mới rỗng rồi viết lại các màn hình mẫu. Hoàn thành tính năng hiện có và tiếp tục phạm vi đầy đủ MH-01..MH-27. Tất cả chức năng, dữ liệu người dùng, hành vi, bảo mật, localization và test hiện có phải được giữ hoặc thay thế bằng tương đương đã chứng minh. Không được đơn giản hóa sản phẩm để đạt chỉ tiêu hiệu năng.

---

## 1. Phạm vi, mục tiêu và các điều cấm

### 1.1 Sản phẩm sau migration

- ManagerHub là Windows desktop application cài bằng installer EXE/MSI; mở được offline, không phải mở browser hay chạy web server Node/Express ngầm.
- Rust là core: file I/O, parser/writer binary, session, storage, permission checks, validation, query/indexing và các engine nghiệp vụ/tính toán chuyển dần sang Rust có kiểm chứng parity.
- Chủ dự án chọn **GPUI Kit, UI native Rust** ngày 04/12/2026. Renderer chỉ giữ DTO trang hiển thị và UI state nhỏ, truy cập session Rust trực tiếp qua adapter typed, không WebView2/React/IPC trong target. Tauri/React tiếp tục làm baseline parity và đường lui tạm thời, không xóa trước khi xác nhận tương đương.
- FM2013 là mục tiêu native hiện tại; đúng edition/build, không suy diễn FM26/FM27 thành FM2013.
- Open local `.fm` → decode đúng một lần cho revision nguồn → một shared DB → tất cả module sử dụng cùng session → chỉnh sửa draft → Ctrl+S có xác nhận → backup + kiểm tra + thay thế file gốc nếu writer đạt chứng nhận. Save As, CSV/JSON/HTML/TSV vẫn còn theo đúng use case; không bắt buộc qua CSV hay download trình duyệt.
- Toàn bộ 27 module, 7 phase product delivery, Editor/Realism, các tính năng FMRTE-grade hiện có và các tính năng ManagerHub nâng cao được giữ nguyên.
- Chi phí RAM/CPU/disk phải bounded kể cả mở save lớn, điều hướng nhiều lần, Undo/Redo dài, mass edit, restore, hoặc refresh source.

### 1.2 Cấm tuyệt đối

1. Không giảm 27 module thành MVP, bỏ chức năng khó, làm route placeholder, cắt nút hoặc đổi tính năng thành lời mô tả rồi tuyên bố parity.
2. Không xóa/skip/relax test, bundle budget, kiểm tra quyền hoặc cổng chứng nhận chỉ để build xanh; không dùng mock trong production.
3. Không giữ đồng thời full JS dataset + full Rust dataset + full SQLite materialization. Không decode lại khi chuyển tab, đổi Realism/Editor, tìm kiếm, mở modal hoặc thay đổi đội được quản lý.
4. Không preload tất cả module khi startup; không mount ẩn vô hạn để giữ state; không giữ toàn bộ 8 save trong RAM vì giới hạn thư viện là 8.
5. Không lặp domain formula, validator, field registry, role catalogue, optimizer, CSV encoder, component hoặc store. Trong giai đoạn port, TypeScript oracle chỉ dùng cho differential tests hoặc feature chưa cutover, không chạy hai engine production trên cùng một thao tác.
6. Không làm native Save giả, không ghi file thật từ writer thử nghiệm, không bỏ qua fail-closed, không ghi khi FM đang mở trong phạm vi release ban đầu. Không thay thế save bằng dữ liệu SQLite.
7. Không đưa binary game, save thật, khóa ký, hash/offset nghiên cứu, log, benchmark dump, build output, script probe, file backup, mã thử hoặc dependency rác vào source production/git.
8. Không bịa thuộc tính chưa decode, CA/PA/RCA, xG, morale, workload, kết quả kiểm thử hoặc phần trăm tăng tốc. Không nâng capability flag chỉ vì unit test pass.
9. Không viết lại package manager, thiết kế UI, sản phẩm hoặc roadmap ngoài phạm vi migration; chỉ thay phần đã có quyết định rõ ràng.
10. Không tuyên bố ứng dụng nhanh nếu RAM lúc mở app hoặc lúc xử lý save vượt ngân sách. 4 GB là FAIL, kể cả peak ngắn.

## 2. Nguồn sự thật, snapshot và thứ tự xử lý

| Concern | Nguồn canonical trong repo |
|---|---|
| Instruction | `AGENTS.md`, `.agents/README.md`, registry skill liên quan |
| Phạm vi 27 module | `docs/product/01-full-feature-catalog.md` |
| Phase sản phẩm | `docs/implementation/01-full-delivery-plan.md` |
| Trạng thái đã triển khai/chưa nghiệm thu | `docs/implementation/05-feature-acceptance-ledger.md`, code thực tế, CI exact SHA |
| Charter / clean code | `docs/implementation/00-execution-charter.md` |
| UI | `docs/product/02-design-system.md`, `03-liquid-glass-motion-spec.md` (implementation) |
| Native editor & Development | `docs/implementation/12-phase-e1-player-editor.md` đến `16-phase-f-development-v3.md` |
| Club / Matchday / AI | `docs/implementation/17-phase-h-club-planning.md` đến `24-production-continuation-batch.md` |
| Business/schema | `docs/business/README.md`, `docs/system/README.md`, domain code |
| Baseline code/test | `apps/web/src`, `packages/domain/src`, `packages/storage/src`, `packages/ui`, `packages/motion`, `tests/e2e`, `scripts/local-ci.mjs` |
| Native research | `docs/research/fmrte/` (chỉ làm evidence), đặc biệt offline decoder và parity matrix |
| Quyết định migration | [Rust desktop ADR](25-rust-desktop-architecture-adr.md) ngày 30/11/2026 và tài liệu này |
| Performance defect baseline | [Performance audit baseline](../engineering/architecture-performance-audit-2026-11-30.md) |

Nếu main mới hơn snapshot: fetch, xác định exact SHA, diff các chức năng và fixture, cập nhật inventory, không reset/xóa thay đổi của người dùng. Nếu ledger thiếu feature nhỏ đã có, cập nhật từ code/test. Nếu ledger mâu thuẫn tài liệu cũ, ưu tiên source và current exact evidence. Không tự nâng tất cả module thành Complete.

**Quan trọng:** catalogue cũ mô tả read-only original/Save As; yêu cầu mới bổ sung direct-save đúng đường dẫn gốc **chỉ sau certification + consent**. Điều này không nới lỏng yêu cầu an toàn của charter. ADR đã được nối vào AGENTS.md, charter và các spec liên quan. Các mô tả cũ chưa cập nhật là historical baseline; ưu tiên quyết định mới trong ADR, không thay thế toàn bộ charter hoặc đẻ thêm instruction cạnh tranh.

### 2.1 Trạng thái thực tế cần giữ trung thực

- Latest baseline ledger ghi cả 27 module **In progress**. Đã có nhiều implementation slice, nhưng không có căn cứ nói tất cả 27 module/7 phase đã đạt Complete.
- Baseline báo cáo `24-production-continuation-batch.md`: 384/384 Vitest trong 58 file, 138/138 Node (59 AFE + 76 FM2013 + 3 CI provenance), build/budget pass, Playwright 214 case được đăng ký nhưng không chạy ở batch đó; chưa có Windows Release/UAT cho final integration trong báo cáo này. Đây là số được repo ghi nhận, không phải test vừa chạy khi soạn tài liệu.
- Writer thử nghiệm giới hạn `13.3.3f359652`; production web chỉ preview; same-decoder readback không phải independent game readback. Đừng coi native direct save đã hoạt động.
- Kiểm tra baseline mới trên máy Windows người dùng là bước D0, không được tái sử dụng receipt của SHA trước cho bản mới.

## 3. Kiến trúc target: Rust-native / one canonical data owner

Các chi tiết Tauri IPC/React phía dưới chỉ mô tả baseline và oracle trong giai đoạn chuyển đổi. Thay transport bằng adapter GPUI, không thay schema/domain hoặc các gate. Giữ nguyên toàn bộ ma trận 27 module. Xem [slice GPUI và bằng chứng](36-gpui-native-renderer.md).

```mermaid
flowchart TD
    UI[GPUI native renderer - paged DTO and UI state] --> ADAPTER[Typed native presentation adapter]
    ADAPTER --> S[Native Session Service]
    S --> AD[Edition and capability adapter]
    AD --> FM[FM2013 read / certified write]
    S --> DB[Bounded indexed repository]
    S --> TX[Draft and revision transaction engine]
    DB --> DOMAIN[Rust domain rules and analytics]
    TX --> DOMAIN
    FM --> SOURCE[Selected original .fm]
    FM --> REC[Temporary candidate / backup / recovery]
    S --> PREF[Local user artifacts and preferences]
```

### 3.1 Cấu trúc dự kiến, không tạo folder rỗng

```text
ManagerHub/
  apps/
    desktop-native/              GPUI Kit native renderer over Rust session
    web/                         existing React/Vite parity baseline
    desktop/
      src-tauri/                 Tauri wrapper + native command routing + capability manifest
  crates/
    fm-save/                     binary reader/writer, exact-build schema and verification
    save-session/                lifecycle, repository facade, identity, transaction/backup
    domain/                      verified domain rules migrated incrementally
  packages/
    domain/                      existing TS contract & remaining rules during migration
    storage/                     storage interfaces and temporary browser migration adapter
    ui/                          current shared components
    motion/                      current bounded motion primitives
  tests/                         current E2E + cross-language contracts/native integration
  scripts/                       existing Local CI, extended native checks
  docs/
    implementation/              ADR, phase gates, acceptance ledger
    research/                    research only, no imports from production
```

Chỉ thêm crate/package khi boundary có implementation thật; có thể giữ domain trong crate hiện có ban đầu. Dùng Cargo workspace, Cargo.lock, toolchain pin phù hợp Windows; npm workspace/npm lock tiếp tục dành UI. Không tự chuyển pnpm hoặc tạo repo mới. Tauri application command layer mỏng, không nhét parsing, SQL, business rule hoặc writer vào handler UI.

### 3.2 Ownership matrix

| Dữ liệu / nghiệp vụ | Owner target | React được phép giữ |
|---|---|---|
| Save bytes, file handle, identity, full decoded DB | Rust save-session | session ID, display path/name, status |
| Entity/field schema, range, capability | Rust canonical schema / generated or contract-checked TS DTO | render metadata, inputs |
| Base facts and current draft | Rust repository + edit transactions | bounded entity detail/visible page, edit input chưa submit |
| Derived role score, optimizer, RCA, plans, diagnostics | Rust domain, chuyển theo parity gate | kết quả bounded, user controls |
| User preferences, plan/scenario/shortlist, persistent history | Rust artifact storage, explicit opt-in | visible metadata, active editor state |
| Navigation, focus, language, component state | GPUI presentation (React baseline) | state nhỏ, không duplicate facts |
| Crypto/writer/temporary paths/backup | Native only | diff, capability and confirmation status |
| Mode Redaction/permissions | Native projection boundary, UI secondary guard | only mode-authorized fields |

- Phân biệt dữ liệu immutable từ save, sparse edit overlay và planning assumptions. Planning không được ghi native save. Cùng một edit transaction làm tăng revision và invalidate đúng derived index/query phụ thuộc; không clone toàn bộ DB hoặc recompute mọi tab.
- Có một active session decode trong memory. Multi-save library giữ metadata, user data và tùy chọn disk cache; inactive session unload/cancel, không mất career khác. Mở cùng fingerprint có thể dùng cache đã xác thực; cùng path nhưng nội dung đổi là revision khác.
- Query dữ liệu cần theo cursor/page/filter/sort, search debounce/coalescing và stable tiebreak; không IPC transfer full binary/db, không gọi từng row N+1. Giới hạn page size mặc định 50, tối đa 200; export lớn dùng Rust streaming. Đây là thiết kế mặc định đề xuất, benchmark và điều chỉnh không làm mất chức năng.
- Lazy mount theo workspace đang xem, giữ UI state mỏng/saved artifact khi unmount. Close save giải phóng indexes, caches, buffers, job và subscription; test lặp.
- Index có mục đích, cache byte-budget + LRU và TTL nếu phù hợp. SQLite là lựa chọn backing store/index phía Rust cho dataset không vừa RAM; đo trước hoặc bật khi cần, không thêm full mirror. Schema version, migration atomic, quota, cache rebuild khi fingerprint/schema/adapter đổi; không lưu raw save bí mật vào cache mặc định.
- Dùng blocking/background jobs bounded (thread pool/channels), không spawn không giới hạn; cancellation, backpressure, progress coalescing, timeout, RAII; không giữ lock dài qua await. Chuẩn bị compile flags release hợp lý sau đo, không dùng unsafe tùy tiện.
- Không chạy memory scanning/live memory editor, tiến trình game, web server hoặc network service để đọc file khi game đã đóng.

## 4. Unified SaveSession — contracts và lifecycle

Định nghĩa một session service reusable được gọi từ shell, database, editor, player lab, tactical lab, mọi module. Các tên dưới đây là interface đề xuất (không phải source đã tồn tại); thống nhất với schema thực tế thay vì tạo hai bộ type.

| Command family | Input chính | Output và guard |
|---|---|---|
| open / inspect / cancel | native file picker path token, optional format inputs, request ID | header, edition/build, coverage, progress, cancellation; verify original fingerprint |
| active session / close / switch | session ID, revision | summary + release resources; prompt when dirty |
| list/query entities | session ID, revision, mode, typed query/filter/sort/cursor | bounded page, total/count as available, next cursor, mode-aware field provenance |
| get detail / related | entity kind + stable UID, mode | only allowed fields; pagination for related links |
| select managed club | session ID, club UID | global selected club; preserve Player Lab independent filter |
| analyze / solve / compare | session/revision, source scope, mode, typed assumptions | deterministic bounded result, coverage/limitations; stale result discarded |
| preview-edit / apply-edit | typed field IDs, entity IDs, pending value, expected revision | validation + semantic diff/transaction ID, no unavailable field synthesis |
| bulk / presets | explicit selection/field/ranges + expected revision | server-computed target preview, skip summary, explicit confirmation, reversible atomic draft |
| undo / redo / list changes | session ID, expected revision | sparse delta + revision + undo status |
| save preview / commit | certified capability, exact source revision, consent token tied to diff+path | durably verified commit or structured error + recovery state |
| save as / restore / export | native destination selection, scope validation | no arbitrary frontend filesystem access; explicit backup/restore |
| library / artifacts / settings | opt-in typed store/query | stable IDs/versioning, migrations + export/inspect/delete controls |

Security contract: renderer không tự cung cấp đường dẫn tùy ý để đọc/ghi, key hay raw buffer; native dialog chọn capability path; validate canonical file identity, symlink/reparse point, file type, mode, revision, size & resource bounds; chỉ cấp các command cần thiết, không broad FS/Shell permission. Production bundle local; no arbitrary IPC URL/remote code. Errors có machine-readable code và VI/EN copy.

### 4.1 Lifecycle và data identity

- `Closed → Opening → Ready → Dirty → Validating → Committing → Ready`, với Cancelled/Error/Stale/RecoveryRequired rõ ràng; một write transaction tại một thời điểm.
- Định danh stable logical career/session và UID nguồn theo verified build; fingerprint SHA-256 biểu thị revision của bytes, không dùng hàm băm mới để vô tình làm orphan mọi plan sau Ctrl+S.
- Khi native save commit: source revision mới, rebase draft cleared, history phù hợp với revision mới; không áp dụng undo từ file cũ vào revision khác. Plans/shortlists/scenarios giữ logical link an toàn, revalidation nếu source facts đổi. Không silently merge hai career khác nhau.
- Khi file bị game hoặc ứng dụng khác sửa, watcher + fingerprint/identity recheck trước write; hỏi reload/recovery, không ghi đè external modification. Nếu source thiếu/đổi path, cho chọn file khớp chính xác; không discard draft/undo vô cớ.
- Cancel open mới không thay active session cũ; kết quả job stale không thể set state. Đóng dirty có Save/Discard/Cancel với trạng thái writer đúng; nếu writer chưa certified có thể giữ draft ở chế độ cho phép hoặc export diff, không giả commit.
- Realism ↔ Editor không decode lại; native authorization chặn hidden/CA/PA, mutation, report/export/cache/history payload. UI phải clear modal, record stack và hidden fields khi về Realism; đừng leak qua dev logs, stale query, sort/count, optimizer hoặc staff advisor.
- Ngay khi update draft được chấp nhận, tabs đọc một revision authoritative; base và draft có label riêng; mode-independent roster/artifact digests không bị thay do projection.

## 5. Native File Reader / Writer: direct file edit nhưng an toàn

### 5.1 Reader và format migration

Port có thứ tự từ `packages/domain/src/fm2013-offline/{afe-container,binary-reader,game-db-parser,lang-db,validation,projection,index}.ts` và adapter/signature code hiện có. Không suy đoán format ngoài verified profile.

- Giữ detection 10 profile FM2013 AFE v4 đã ghi ledger, game_db 0x757–0x774 như coverage hiện có; standalone FMF chưa được nâng thành native support. Phân biệt container family và FMF directory structure bên trong AFE.
- Giữ compressed/uncompressed parsing theo verified fixture, recursive directory, strict consumption/EOF, length/size bounds, checked integer arithmetic, HMAC-SHA512 authentication theo verified signing context, crypto envelope và schema validation.
- Không nhúng embedded proprietary key; chỉ local authorized executable/context theo cơ chế đã có và review security. Không lấy key/data game từ web. Không log key/offset private.
- Preserve null/unknown vs numeric zero, signed PA code, field presence/metadata, units and source provenance. Optional `lang_db.dat` chỉ resolve name; tên từ external db vẫn read-only. Giữ player, staff, club, finance, team, stadium, nation, competition relations.
- Bounded stream/file-backed decode khi phù hợp, release stages/buffer sớm, decompression/output limits và cancellation; đừng nạp full source/cipher/plaintext thành nhiều bản copy.
- Rust output so sánh semantic result với TS decoder trên cùng fixture/corpus; compare field coverage, entity counts/UID order, signed ranges, missingness, source hashes, nested records; không dùng TS same-decoder as independent writer acceptance.

### 5.2 Direct Save transaction — bắt buộc

1. Người dùng mở file thực tế bằng native dialog; đọc dưới mode read-only, fingerprint và ghi rõ build/flags.
2. Dùng chung draft engine, validate field capability và diff. UI Ctrl+S hiển thị tên/đường dẫn, tổng thay đổi, backup destination; người dùng xác nhận cụ thể. Nếu preview-only, disabled hoặc preview rõ, không hiện success.
3. Native kiểm tra FM2013 đã đóng / file không bị writer khác giữ; xác nhận đúng path, identity, fingerprint, session revision và key/build, quyền, free space, journal state.
4. Tạo backup duy nhất (không overwrite backup cũ) và temporary candidate cùng volume, kiểm tra sao lưu; writer chỉ patch verified field/record/encoding. Giữ các member không thay đổi byte-for-byte nếu contract đòi hỏi, rebuild size/hash/signature đúng profile; không đổi variable-length fields khi chưa được chứng nhận.
5. Flush candidate và kiểm tra structural validation, semantic diff expected/unexpected, authentication, independent validation theo exact-build writer contract. Kiểm tra expected untouched records; hash backup khớp source revision. Recheck identity before replacement.
6. Replace bằng Windows native same-volume replacement, duy trì backup/recovery journal; xử lý rõ cả partial failure states, file lock, permission denied, disk full, process kill/power loss. Không giả định lỗi nào cũng để nguyên file nếu Windows đã chuyển một phần; kiểm tra destination/backup/temp thực tế và bảo toàn recovery.
7. Readback path thực, fingerprint revision, rebase session; chỉ báo success sau xác nhận durable result. Restore Original explicit confirmation, giữ bản hiện tại để recovery; không auto-delete backup/draft ngoài policy consent.
8. Nếu bất kỳ check fail: abort chưa ghi đè, hoặc recovery required nếu đã replace một phần; thông báo tiếng Việt/Anh, không dùng silent fallback.

**Field-specific certificate**: trước khi bật production writer, dùng bản sao career thực được ủy quyền cho đúng build, kiểm tra independently actual FM2013 load → đối chiếu changed/unchanged records → advance game → in-game save → exit/reopen → verify → restore. Chứng nhận theo field/record/build, gồm no-op, range boundaries, mass/preset, multi-entity, compressed/uncompressed nếu supported, crash recovery. Không lấy việc same-decoder reparse hoặc read API success làm chứng nhận game. Unsupported fields giữ draft/preview hoặc read-only đúng status; không unlock blanket. Native Save As cũng tuân thủ certification nếu ghi file game thật; vẫn có export report preview khi chưa đủ proof.

### 5.3 Save As và import/export

- Save As là chức năng bổ sung bắt buộc giữ, ghi ra path khác do user chọn (native dialog), không phải default workflow sau khi certified Ctrl+S.
- Giữ CSV/HTML/TSV Player Lab nhập tùy chọn, cả dataset import và native .fm source. CSV/JSON export cho shortlist, squad, tactical, development, match review, staff briefing: schema, encoding, filename sanitize, formula injection protection, VI/EN semantics, mode redaction.
- Giữ optional local historical capture import có giới hạn và provenance; không tự bật live editor, không phân phối proprietary artifacts.

## 6. Phạm vi 27 module (feature-preservation matrix)

Bảng dưới gồm behavior bắt buộc bảo toàn theo baseline và test nghiệm thu migration của từng module. Những phần chưa có sẽ tiếp tục theo catalogue và seven-phase plan ở mục 2, tuyệt đối không được loại khỏi backlog. Mỗi dòng chạy trên cùng source session, mode và revision phù hợp; mỗi module yêu cầu source/path/test evidence cụ thể. Tất cả đang In progress tại baseline, chưa được nâng status khi viết tài liệu.

| ID / module | Behavior đang có phải bảo toàn | Regression / acceptance bắt buộc khi cutover |
|---|---|---|
| MH-01 Save Manager & Reader | Unified SaveSession, persistent toolbar, 1 decode, library/multi-save, cancellation, exact-format inspection, optional static names | Native picker/open path, same UID counts & coverage; navigate mọi workspace không re-decode; cancel/stale/wrong format; switch 10 save sessions, inactive unload; original hash unchanged |
| MH-02 Database/Explorer | Player/staff/club/finance/team/stadium/nation/competition; search, filter, compare, source-aware fields; global managed club độc lập filter Player Lab | Query pagination/search/sort trả kết quả như baseline, stable tiebreak; related records; session-wide club change; Editor/Realism and null guards; large lists virtualized |
| MH-03 Advanced Save Editor | Player/Staff/Club/Stadium record editor, classic nav/modal, Mass Edit, presets, draft diff, Undo/Redo, Save As preview | Full field matrix mục 7; single and bulk invalid/unknown/unchanged; keyboard/VI; draft propagation across modules; certified direct Ctrl+S/Save As, backup/recovery only on authorized copies |
| MH-04 Development History | Optional historical snapshots, two observations, manual pair, source/visibility/compatibility guard | Import/list/compare with no same-player inference; hidden fields absent Realism; migrate saved snapshots and mode separation; no fabrication of multi-season chronology |
| MH-05 Data Integrity | SHA, verified adapter profiles, structural/auth checks, schema and names provenance | Golden fixtures, corruption/truncation/wrong build/key/size/overflow/reparse; no false acceptance; candidate vs independent validation; safe cache invalidation |
| MH-06 Player Intelligence/eCA | Role-fit, strength / attribute report, radar, verified Actual CA/PA only in Editor, RCA advisory + development | Role engine parity, known/missing attrs; role/duty selection; compare derived scores/units/labels; uncalibrated eCA not 1–200; model evidence and no hidden leaks |
| MH-07 Tactical Lab | A/B user-authored 2-phase pitch, keyboard/pointer/touch, instructions, local plans, four deterministic diagnostics, reversible adjustments and CSV | Preserve positions, inputs, isolated plan undo, finding-specific adjustments, source identity, complete-XI gate, reports; no native FM2013 tactic/outcome claim |
| MH-08 AI Tactical Advisor | Offline preview existing shape/partnership correction, cautions introduced/resolved, explicit apply and undo | Result ordering and stable finding IDs; no autowrite; incomplete XI unavailable; use shared diagnostic engine; no fictional AI outcome |
| MH-09 Role Intelligence | Role registry, role fit, flank/cover/pivot/congestion interactions, finding-targeted reversible correction | Unique eligible XI and exact rules, adjustment only specified slots/player, A/B undo independent, role missingness and VI/EN announcement; reuse canonical scoring |
| MH-10 Set Piece Intelligence | Six attacking/defending corner/free-kick/throw routines, observed evidence, manual specialist selection, distinct outfield assignments | All six routine views, no duplicate/ineligible role, manual override recompute only other roles when possible, invalid XI and absent attributes fail closed; no native routine writes |
| MH-11 Squad Planner 2.0 | 4-3-3 / 4-2-3-1, unique role-fit starting XI, eligibility, pin/exclusion, coverage and A/B plans | Differential whole-XI optimizer vs TS oracle, deterministic tie break, infeasible XI, saved plans/CSV, moving/pinning one player recomputes whole squad, no duplicate players |
| MH-12 Recruitment/Scouting | 50-entry opt-in shortlist, candidate & reference comparison, weighted coverage (65%), common-role comparison, club/slot needs, XI trial, export | Same-source & role verification; candidate vs incumbent delta only complete baseline; unknown/membership mismatch; preserve shortlist by career; reset stale inputs, no native transfers |
| MH-13 Transfer & Contracts | Selected-club runway, purchase/sale/renewal/loan/keep scenarios, explicit fees/wages, known/unknown terms | Calendar/boundary, incomplete wage/fee, loan-in can't sell, source-specific currency/weekly/expiry, visible XI scenario only; no invented deal data or mutations |
| MH-14 Youth Development | Observed age pipeline, role eligibility, incumbent fit, navigate Player Lab | Age from verified game date, preserve eligibility/coverage; missing age not zero; under-21 and custom threshold per existing rule; no growth/minutes inference |
| MH-15 Training/Performance | Observed attribute gap, team/individual priorities, user benchmark 1–20, role weights | Reuse development gap engine; complete XI validation, player link, totals/missingness; no fake workload/injury/condition or predictions |
| MH-16 Opposition Intelligence | Same-save club search, projected Realism opponent dossier, hypothetical XI/coverage | Selected opponent not active managed club overwrite, bounded search, shared optimizer, unknown observed tactics/events, mode redaction |
| MH-17 Matchday Manager | A/B active plan, temporary C for 1–3 manual absences, direct replacement or reorganization, user pins/exclusions | Preserve unaffected slots/pins as specified; incomplete XI explicit; C reset on changed context, A/B immutable; no fitness/registration fiction |
| MH-18 Post-Match Analysis | Manual observations, intended XI distinct, opponent/date and validated optional scores/shots/possession, source-labelled CSV | Both score fields together, bounded notes/numbers, explicit date (not guessed game date), unknown blank, no xG/PPDA/event maps without source; session-local notes behavior |
| MH-19 Club DNA/Philosophy | Manager-selected age/wage ceilings and role-fit goal | Keep preferences vs constraints, change recomputes retained roster only; missing wages conditional, no actual club policy claim |
| MH-20 Dressing Room/Leadership | Display Leadership/Teamwork observed; captain/vice distinct, current XI | Ordering and missing input exclusion; no hierarchy/morale/relationship inference; no writes |
| MH-21 Boardroom/Strategy | Role-fit goal, roster retention, contract review, current/scenario wage subtotal & missingness | Goal not native board; same input totals and limits, no future performance or board directive inference |
| MH-22 Finance | Observed cash/budget/wage fields, flat horizons, marginal scenario | Currency, negative/unknown values, large integer precision, weekly vs annual units; flat cost != forecast; shared finance model and no unexpected drafts |
| MH-23 Succession/Dynasty | 1/3/5-year calendar horizon, age/contract/loan/wage review, unique continuity XI, no growth | Expiry boundary/leap year, roster eligibility/pin reuse, unknown terms and incomplete lineup; A/B unchanged, no invented successors |
| MH-24 AI Sporting Director/Staff | Four offline deterministic perspectives: Assistant Manager, Head Scout, Development Coach, Sporting Director | Same evidence/navigation/metrics, no external service automatically, no hidden CA/PA or write permission, no fake LLM |
| MH-25 What-if Simulator | Explicit transaction assumptions, recompute finance/visible attribute XI | Baseline vs scenario immutable, correct deltas, insufficient data handling; no native mutation, use canonical optimizer/finance |
| MH-26 Dashboard/Reports | Source-aware selected-club staff briefing and CSV with four perspectives, overview/navigation | Matching source/build/date/plan/club/metric/units, accessible tables/report; no fake match-event/season review; preserve all existing exports |
| MH-27 Integration/Personalization | Opt-in local library/storage, app shell/settings, theme/language resources, role config where implemented, adapter contracts | Migrate user artifacts/preferences and privacy; offline installer/open path; future plugins scope remains in backlog, no unconstrained runtime plugin, all VI/EN resource keys unique |

## 7. Editor & Development detailed acceptance — không được thu gọn

Đây là bảo toàn functionality, không yêu cầu sao chép giao diện phần mềm bên thứ ba. Giữ ManagerHub UI/design system, sử dụng modal record editor và navigation hiện có.

### 7.1 Player Editor

- Read-only identity UID, name, DOB, age, nation, club, loan parent. Condition chưa verified, không tổng hợp từ morale.
- Các scalar draft thực tế từ `player-scalar-fields.ts`: `actualCa`, `potentialAbility`, `morale`, `marketValueGbp`, `homeReputation`, `currentReputation`, `worldReputation`, `heightCm`, `weightKg`, `intCaps`, `intGoals`, `weeklyWageGbp`, `squadNumber`, `leftFoot`, `rightFoot`.
- Preserve decoded technical/mental/physical/GK groups, hidden playing traits, personality, position familiarities, feet, aliases, verified contract expiry. Missing field not editable; raw nonpositive PA code shown separately, excluded PA editing and PA-dependent presets. No automatic PA raise.
- Retain read-only active club/join date, labels base vs draft, compact CA/PA/RCA + remaining potential when supported. RCA advisory until independent same-edition certification; auto-match CA checkbox must not mutate when unverified. No separate oversized CA workspace.
- Quick Edit, Classic Editor navigator, related players/clubs/staff, single draft across open record tabs, keyboard number entry/blur/Enter/Escape and accessible focus.
- Mass edit only selected fields/entities, explicit preview; disabling squadNumber bulk assignment retained, aliases not double-written, unavailable/unchanged skipped, no accidental change PA/morale for CA-only edit.
- Presets preview semantic before/after and confirm once, exclude unavailable PA/morale, preserve GK and unrelated fields; contract extension uses later of observed expiry/game date and valid calendar, no fabricated expiry. Undo/Redo whole confirmed transaction.

### 7.2 Staff Editor

- Profile/identity and job code read-only; distinct ability/reputation, contract, coaching, mental/specialist, coaching estimate sub-tabs.
- Six scalar fields `staffCa`, `staffPa`, three reputation fields, `weeklyWageGbp`; contract expiry when decoded, 18 decoded coaching/scouting attributes. Keep field bounds/availability shared with mass edit.
- Preserve nonconcrete PA, absence/null contracts/attributes.
- Nine reactive coaching estimate categories based on current draft; label formula as estimate, no verified native rating parity unless independent observation. No automatic write.

### 7.3 Club Editor

- Finances, profile, facilities, related players/staff/stadium, draft preset preview; shared record navigator; retain related-record 20-row paging and cap on open records.
- Nine scalar fields `balanceGbp`, `transferBudgetGbp`, `transferBudgetSeasonGbp`, `weeklyWageBudgetGbp`, `trainingFacilities`, `youthFacilities`, `youthCoaching`, `youthRecruitment`, `yearFounded`.
- Share bounds and availability with Mass Edit; unknown finance/facilities not fabricated. Preserve read-only club reputation, professional status, wage bill, identity and stadium.
- Preset raises only known below-target fields, no unknown/unchanged edits. Explicit preview/confirmation; unrelated club unchanged.

### 7.4 Stadium Editor

- Capacity and seating draft, invariant seating <= capacity; validator independent of UI, apply reductions in valid order.
- Read-only identity, owner, city, coordinates, explicit name provenance. External language db names not writable; correct diff labels.
- Shared undo/redo, native permission per field/build. Structural edits (e.g. variable length names) pending rather than enabled by blanket permission.

### 7.5 Advanced Draft transaction

- One field registry (stable field IDs, data kind, constraints, availability, presentation metadata, evidence-backed native write capability) per edition; domain validation canonical, no per-form copies of range rules.
- One sparse revision overlay. Store old/new changed fields grouped by transaction rather than full cumulative DB snapshots per edit; bounded memory + disk spill/journal when necessary. No silent truncation of Undo/Redo: checkpoint policy disclosed, preserve current required undo semantics and saved changes.
- Open modal / classic editor / quick edit / mass edit / preset / player detail share one draft. UI cancels local invalid input without reverting confirmed unrelated edits.
- Realism cannot call preview/apply/undo writer endpoints or obtain hidden fields; direct IPC forged request rejected. Mode switching and stale results clear unauthorized details.
- Differential tests for every field ID in registries, single & mass (where supported), nullable/unknown, bounds, signed/overflow, no-op, alias conflict, undo/redo nested values. Build explicit matrix per field: read-supported, draft-supported, certified-write-supported, independent game result, backup/restore. DO NOT assume read implies writable.

### 7.6 Role/RCA + Player Development V1/V2/V3

- Preserve per-edition role catalogue and separate positions, duty, familiarity, foot ratings, role requirement weight and visibility. No fallback to other editions. Use precise domain rounding/evidence.
- Preserve compact source/draft CA/PA, advisory RCA diagnostic and ability budget where allowed. No synthetic labeled CA corpus considered true game validation, no auto CA match unless certified; no silent increase PA.
- Development panel: role/duty target, current/after fit, prioritized weighted gaps, manual growth, locks, Plan A/B, save/load scenario library, JSON import/export, source-bound rebase (stale visible inputs rejected).
- V3 hypothetical allocation 1–40 explicit attribute increments, recompute weighted gap each unit, exclude unknown, locked, non-role, at-reference/already capped fields; exact preview and unused units; apply only to active hypothesis, not .fm. Allocation not CA budget/training prediction.
- A/B CSV includes source/build, edition, mode, model, assumptions before/after, locks, coverage and limitations. Editor can display advisory RCA source/draft values; Realism omits completely. Reuse CSV sanitization.
- Verify model test vectors, numeric tolerances declared when porting (integer/domain semantics exact; float tolerances explicit), stable tie ordering, malformed/cross-edition scenarios, locked attrs, source/revision changes, editor visibility, no unintended transaction. Preserve existing metrics/models and all open calibration requirements.


## 8. Source-to-target mapping — tránh bỏ sót khi chia task

Các tên path là nguồn hiện tại hoặc nhóm file hiện tại, không phải file Rust đã tồn tại. DEV phân công theo behavior/module, kiểm tra import graph thật. Không triển khai toàn bộ engine trong một PR.

| Source hiện tại (relative repo root) | Giữ behavior / port scope | Gate |
|---|---|---|
| `apps/web/src/App.tsx`, `features/save-session/ActiveSaveToolbar.tsx`, `WorkspaceAnimator.tsx`, `useDecodedSaveLibrary.ts` | Shell/session, native open/save status, active context, navigation, cancel | D1–D3 |
| `apps/web/src/decode-save-in-worker.ts`, `workers/save-decode.worker.ts`, `packages/domain/src/fm2013-offline/*` | Port reader authentication, parser/projection/validation, native async I/O and draft/writer | D2, D4–D5 |
| `packages/domain/src/{save,save-library,save-signature,save-compatibility}.ts` | Inspection, source/capability and identity | D2 |
| `features/save-library/{SaveInspector,SaveDatabaseExplorer}.tsx`, `PlayerWorkspace.tsx`, `features/player-lab/components/*` | Search/filter, details, related player reports; thin paged UI | D2–D3 |
| `packages/domain/src/fm2013-offline/editor-transactions.ts`, `features/save-session/*` | All editor tabs, registry, presets, mass edit, diff and undo/redo | D3–D5 |
| `packages/domain/src/{player-analysis,football-role-registry,ability-budget,rca-*,player-development,development-scenario-library,development-report}.ts` | Role/RCA/Development, move business calculations with differential tests | D3 |
| `features/{PlayerDevelopmentPanel,AbilityBudgetFields,DevelopmentPriorityPreview,DevelopmentScenarioLibrary,PlayerAttributeTable,RoleTargetSelector}.tsx` | Current development UX, scenario inputs, tables, seven-tier colors | D3 |
| `packages/domain/src/{squad-optimizer,squad-scenarios,squad-plan-library,squad-plan-report,tactical-state,tactical-diagnostics,tactical-advisor,role-interactions,tactical-scenarios,tactical-report,set-piece-planning}.ts` | Deterministic planner, tactics/advisor, set pieces and reports | D3 |
| `apps/web/src/SquadWorkspace.tsx`, `features/squad-planner/components/*`, `features/squad-planner/hooks/useSquadPlannerModel.ts` | Thin render, A/B & pitch interaction, pins, constraints, all existing sub-tabs | D3 |
| `packages/domain/src/{recruitment-preview,scout-*,club-planning,club-continuity}.ts`, `features/club-planning/*` | Needs/scouting, contracts, finance, youth, retention goals and succession | D3 |
| `packages/domain/src/{matchday,match-review,training-focus,staff-training,staff-briefing,fm2013-calendar-age,fm2013-date}.ts`, `features/matchday/*` | Complete XI, training, matchday, opposition, leadership, manual notes, date logic and briefing | D3 |
| `packages/domain/src/{historical-live-snapshot,historical-observation-comparison,archive*,live-session,live-snapshot,player-import,player-library,csv,local-content-hash}.ts` | Historical capture/projection, optional import/export and user libraries, not live-write | D2–D3 |
| `packages/storage/src/*`, `apps/web/src/use*Library.ts`, `historical-library-sync.ts` | Adapter migration; preserve browser user records and mode isolation, data retention | D3 |
| `apps/web/src/i18n/*`, `packages/ui`, `packages/motion`, CSS | Keep localization, UI semantics, keyboard, reduced motion, shared design tokens, existing labels | D1–D6 |
| `apps/web/src/download-content.ts`, current report generators | Route production exports to native picker with shared sanitize/encode; retain browser adapter during transition | D3 |
| `tests/e2e/*`, domain tests, Node research/CI tests | Preserve tests, add native coverage, exact source parity and performance gates | D0–D6 |

### 8.1 Algorithm port procedure (apply separately to each module)

1. Inventory current exported function, semantic input/output, edge cases, test suite, all consumers; use existing code as semantic baseline, not rewrite by memory.
2. Classify formula as confirmed, heuristic, estimated, unsupported; migrate provenance and limits together with formula.
3. Extract stable language-independent test vectors (synthetic and authorized real-derived minimal fields when permitted). Include input schema version, expected value/range/status and ordering. No private artifacts in production.
4. Implement Rust equivalent with checked integer types, explicit enum/Option/error, exact date/currency/range semantics, deterministic comparator/tie break; use one canonical model data file/config where relevant. Audit dependencies and license, reuse existing abstractions.
5. Run differential fixture suite TS vs Rust (including null, malformed, boundaries, cross-build, sparse data, duplicate IDs, large sets). If behavior intentionally improves bug, document reproducer and explicit expected changed behavior; do not silently alter baseline.
6. Expose bounded typed IPC result; migrate all consumers of that operation to Rust as a slice; keep old pure TS oracle in tests only when no production callers remain. Do not fallback silently to JS if native command fails.
7. Run old + new regression, memory profile, accessibility/VI/EN and source isolation. Remove obsolete production code only after cross-reference and proof; update ledger exact path/SHA/test. Next operation, not a big-bang rewrite.

## 9. Persisted user data, migration & recovery

Browser app hiện dùng IndexedDB. Old browser origin và Tauri WebView origin không mặc nhiên chia sẻ dữ liệu. Không tuyên bố preferences/plan/history đã chuyển sang desktop nếu chỉ đổi storage adapter.

### 9.1 Data migration inventory

- Existing decoded save metadata/cache (`managerhub-save-db` v1, 8-save capacity), source fingerprint, compatibility, provenance, mode. Cache bản gốc immutable; reject stale legacy cache chứa draft-projected records hoặc không có source provenance. Không auto-delete; guide rebuild from actual .fm. Raw .fm stay on disk.
- Existing `managerhub-local` store/version, opt-in player import/library, save inspection metadata, scout shortlists, squad plans/tactical scenarios, development scenario library, historical snapshot records/summaries (Realism/Editor separate), app prefs/language/theme and accepted saved settings. Inspect actual stores + local/sessionStorage keys and every getter/setter before deciding whether migration required. Temporary panel state/unsaved drafts preserved according to existing session and user-consent semantics, not silently persisted into a new database.
- Key each artifact by logical career/source context and schema/version; retain all revision fingerprints/provenance. Imported CSV dataset digest distinct from decoded native source. Validate foreign keys/UID and edition; do not mix source A/B or map ambiguous entities by name.
- Archive compatibility and JSON/CSV export/import remain available; preserve signed PA code and hidden data policy.

#### Inventory checkpoint — after native appearance preferences (D3)

Current source inspection (not a live user-data scan): the browser/storage adapters still own the following stores. Native app-global appearance preferences are implemented separately in `settings-v1/preferences.json`, not in the save database. The three browser preference keys (`mh-theme`, `mh-glass`, `mh-locale`) remain for the actual browser and explicit same-origin legacy copy; native saved preferences take precedence. Other existing same-origin scoped localStorage paths remain available to browser/export workflows and confirmed legacy import.

| Database / version | Store(s), bound | Owner / migration classification |
|---|---|---|
| `managerhub-local` v4 | `player-exports`, `player-export-summaries`; 20 saved exports | `packages/storage/src/index.ts`, `usePlayerLibrary.ts`. User-owned imported rosters, preserve IDs, dates, derived summaries and dataset digests; not native decoded save facts. |
| Same | `save-inspections`; 50 records | `save-inspections.ts`, `useSaveInspectionLibrary.ts`. User-selected source metadata only; do not restore it as evidence of a verified, accessible original. |
| Same | `historical-realism-snapshots`, `historical-realism-summaries`; 10 per mode | `historical-live-snapshots.ts`, `useHistoricalSnapshotLibrary.ts`, historical comparison/workspace direct getters. Redacted historical records remain mode-specific, immutable and source-bound. |
| Same | `historical-editor-snapshots`, `historical-editor-summaries`; 10 per mode | Same adapter and UI, atomic Editor/Realism sibling pair and source-SHA deduplication. Preserve older Realism bytes when adding the Editor projection; no hidden fields in Realism. |
| `managerhub-save-db` v1 | `save-db-records`, `save-db-summaries`; 8 decoded saves | `save-databases.ts`, `useDecodedSaveLibrary.ts`. Rebuild/cache classification: never migrate this browser payload as Rust authoritative facts or build a second native decoded database from it. Leave legacy records intact; require original hash match and native decode before session activation. |

Next storage slice: start with bounded user-owned metadata/player exports and a versioned archive preview/confirmation contract; then historical record pairs with independent validation, atomicity, per-mode queries and privacy isolation. Reuse the native private persistence/recovery boundary rather than granting arbitrary renderer filesystem access. Cross-origin migration, native file dialogs and backup/restore remain explicit unimplemented gates; no browser profile scraping.

### 9.2 Migration procedure

1. Read schema/records from legacy application using safe explicit user-owned export/bridge (do not scrape browser profile or import implicitly). Include every supported store/key and version; mode-specific schema/projection; summary/record counts.
2. User chooses import into Desktop; path scoped, validate schema and payload limits, checksum, source identity and compatibility; conflicts handled explicitly. Migration preview shows counts, rejects and unknown versions. Never trust raw data from export to bypass Realism.
3. Atomic native transaction, versioned migrations, migration idempotent (retry no duplicate), preserve timestamps/meaning and identifiers. New cache from verified original if old cache unsafe.
4. Compare before/after counts, IDs, values, user-visible artifact behavior; opens same plans/shortlists/scenarios/history, independently of browser; test restart and interruption. No silent discard. Report incompatible items with export-based recovery.
5. Leave legacy app/data intact during migration; provide backup/export. Deleting old records/files is separate explicit user action. Cache eviction never deletes user artifacts or original .fm. Retain privacy opt-in/clear operations and retention settings.

**Persistence ownership:** Rust owns versioned local storage; SQLite candidate backing index/structured artifact store with bounded cache, transactions, prepared queries and quotas. Optional private cache at local app data, not auto-uploaded/synced. File-access/token persistence least privilege. If no disk backing needed for a given fixture, choose bounded in-memory query path behind same repository rather than create unnecessary duplicated database. Validate SQL migration on upgrade/downgrade/recovery; keep user-facing backup/export independent of cache format.

## 10. UI / UX preservation contract

No product-scope overhaul in migration; native renderer may replace component implementation while preserving identity and all task paths. Maintain current ManagerHub visual identity; functional parity does not require exact reproduction of FMRTE's proprietary UI.

- All existing routes/workspaces/menus/entry points; global active save and managed club context visible from every workspace. Add native Open, Save Changes, Save As, Close, Recovery/Restore, Recent Files and keyboard shortcuts (Ctrl+O, Ctrl+S, Ctrl+Shift+S where appropriate). No requirement to attach .fm association if conflicts with game; optional safe association only.
- Retain compact Classic record navigation, Quick Edit modal, field groups, Mass Edit/preset preview, concise Player CA/PA/RCA, no oversized standalone calculator. Preserve original focus and selected entity on close; meaningful empty/disabled states.
- Long tabs divided into short sub-tabs (table first, not unnecessary nested workspaces). Render only current visible region; virtualize lists, page large tables, lazy load editor/component resources and translations. Keep entered assumptions if switching tabs in same context via compact state, not hidden huge mounts.
- Existing Be Vietnam Pro typography, design tokens, light/dark, 7-tier FM attribute colors and labels; do not change semantic rating thresholds, VI/EN translation behavior, numbers/date/currency units; preserve source/status/uncertainty chips. Keep meaningful existing charts, no decorative chart inflation, data missing not plotted as zero.
- Responsive desktop layout, keyboard, screen reader semantics, visible focus, reduced motion, high contrast; maintain WCAG 2.2 AA test suite. No GPU-heavy animation/motion for hidden panels, no unbounded blur/Glass while idle.
- Native file dialogs use user-selected path; progress/cancel works; clear unavailable/unsupported states, dirty indicator, error details, recovery options. UI never claims Save success when preview-only.
- Define desktop-specific journeys in usable installed app; web renderer unit/Playwright tests still useful but cannot replace native IPC/install/Windows UAT.
- Preserve supported keyboard/pointer/touch pitch behavior from browser implementation; test DPI/scaling, resize, minimum supported window width, dialogs and localization at 100/125/150% Windows scaling.

## 11. Performance, resource budgets and acceptance

Previous architecture audit identified inactive DB retention, mounted hidden workspaces, full-worker structured clone, repeated eager projections/index creation, duplicate binary buffers, cumulative undo retention, heavy main-thread search/optimizer, missing measured resource gate. All high-severity items must have disposition and tests; do not just port those problems to Rust.

| Workload | Stable incremental app memory target | Peak limit |
|---|---:|---:|
| Cold launch, no save after settle | 200 MiB | 350 MiB |
| 10,000 players + representative linked entities | 350 MiB | 600 MiB |
| 50,000 players + representative linked entities | 600 MiB | 1,024 MiB |
| 150,000 players + representative linked entities | 1,024 MiB | 1,536 MiB |
| Largest supported input | bounded adaptive backing store | 2,048 MiB hard ceiling proposed |

These are **proposed budgets** from the ADR, not measured Rust results. 4 GB is explicitly unacceptable. Never relax cap, restrict feature scope, or silently truncate data to get PASS. If dataset exceeds resources, spill to disk/adapt bounded execution; if impossible, fail explicitly with recovery path, investigate, and do not call that input supported.

### 11.1 Measurement protocol

- Native release build on a named representative Windows machine: CPU/RAM/storage/OS/WebView2 version/power profile, Tauri/Rust build config, exact commit SHA, fixture edition/build, entity counts, compression and file size. Use exact equivalent source/corpus for baseline and target; no compare cold Debug to warm Release.
- Measure whole process tree of the app (Rust host, dedicated WebView2 browser/renderer/GPU, helpers); private bytes/commit and working set with shared-memory accounting, CPU, I/O, disk cache/backup size, elapsed time/latency. Document metric definitions and baseline delta; don't use only JS heap or Rust allocator.
- Sample frequently enough to capture peak during startup/decode/mass edit/write/backup; record at least 10 cold/warm startup runs, repeated actions for p50/p95, fixed settle duration and idle sample window. Keep raw benchmark evidence outside production, summary Markdown exact SHA.
- p95 launch to interactive ≤ 1.5s after installer/runtime is present (first provisioning separate), warm navigation ≤ 150ms, input feedback ≤ 100ms, usual player search ≤ 250ms, normal single edit feedback ≤ 150ms, usual-club optimizer ≤ 500ms, mean idle CPU ≤ 1% after settle. These are proposed reference-machine targets; record actual conditions and slow large workloads.
- Cold decoder and writer: benchmark p50/p95 per corpus and data size, progress monotonic/appropriate stages, cancellation responsiveness, memory ceiling, file I/O; no arbitrary unrealistic timing promise without baseline. Regression threshold must be fixed before optimization, investigate any regression even if below absolute cap.
- Stress: 50 workspace/tab loops, 10 open→close/switch cycles across 3+ careers, 100–1000+ sequential edits and undo/redo, large import and bulk preview with cancellation, source replacement and repeated native saves (certified copies), 60-second idle after close. Require stable post-settle memory (proposed close return ≤ cold baseline + max(30 MiB, 10%) after bounded caches reclaimed), no leaked session references/tasks or monotonic trend. Measure cache hit/miss and disk quota; do not use process restart to hide leaks.
- Verify data completeness alongside benchmark: same record counts/field coverage across full database, deterministic results and identical available module behavior, query paging no silent filter/truncation. UI viewport bound != dataset cap.

### 11.2 Performance implementation rules

- Avoid `serde_json` of whole save/DB. Page DTO, typed numeric data, batch bounded lookups; no unbounded cached copies on IPC/renderer. Measure IPC overhead; native bytes not sent to UI unless an explicit bounded user export demands it.
- One native decoder and repository; in-place/shared immutable structures when safe, typed columns/interned small strings where actually beneficial. SQL selective indexes or in-memory indexes, no N+1 or unbounded materialization; prepared parameterized queries.
- Small sparse edit deltas/transactions and incremental invalidation. LRU byte budgets independent of number of saves, paging, stream output, disk spill state, retain user-visible undo/redo semantics.
- One worker pool/background scheduler; don't parallelize every function or duplicate huge buffers for threads. Cancel on scope change; release jobs/files/locks. No performance "fix" via hidden 4GB JS/Rust copies, always-on native loops or throttled artificial test.
- Keep current bundle budgets (450 KiB raw initial, 150 KiB gzip-sum, fonts 256 KiB; existing per-chunk checks). No unnecessary dependency/UI package. Build/installer footprint measured separately. Preserve animation quality only within measured budgets.

## 12. Verification strategy — exact-SHA release gates

### 12.1 Gate layers

| Layer | Required proof |
|---|---|
| Baseline snapshot | exact accepted SHA + module inventory + all current test files/cases and evidence statuses |
| Rust unit | format parser, bounds, schema, permissions, draft transaction, role/math/date/finance, optimizer and all migrated behavior |
| Differential | TS oracle vs Rust for each migrated pure op + decoder across compressed/uncompressed eligible profiles, explicit equality/tolerance/business invariants |
| Native contract | IPC DTO and errors, path capabilities, source/revision/mode checks, malformed input, concurrent/cancel/close, no hidden fields in Realism |
| Storage migration | legacy export/import, every opt-in user store, state integrity/restart, interrupted migration, idempotence, cache invalidation and no unsafe deletion |
| UI regression | Existing Playwright and tests preserved or equivalently ported with test mapping. Assert behavior, not only screen presence. Run browser/render suite and native app journeys separately |
| Accessibility/i18n | WCAG 2.2 AA axe tests and keyboard manual, dark/light, VI/EN keys/labels, display scaling/missing copy/no duplicate translation keys |
| Writer safety | Synthetic crash/fault injection then actual authorized copy exact-build field certification and independent FM load/advance/save/reopen/restore; unsupported readonly |
| Performance | Section 11 complete process-tree benchmarks + no duplicate full DB + profile evidence |
| Security/dependency | Least privilege caps, path/traversal/links/locked file/keys/logs, pinned lockfiles, audit dependencies, no remote asset/service required |
| Installer / release | Windows clean native build, offline smoke, install/uninstall/upgrade preserving user data, direct file open/save on certified copy, exact commit evidence |

Existing suites from baseline: Vitest, Node AFE/FM2013/research/CI provenance, Playwright `accessibility.spec.ts`, `historical-snapshots.spec.ts`, `offline-save-decoder.spec.ts`, `shell.spec.ts`. Preserve the behavioral coverage, not solely old numeric counts. Every retired test has mapping to an equivalent/stronger test and reviewer approval. Research tests remain isolated from runtime but not dropped just because code becomes Rust. Use existing shared synthetic fixture instead of inventing duplicate fixtures per feature. Real corpus stored only locally with permission.

### 12.2 Tests required for end-to-end migration

- **N01:** Fresh installed offline startup; no Node process/web server; window and language/theme. Record memory/CPU, inspect process tree.
- **N02:** Pick same FM2013 save, decode once, visit each available feature of all 27 modules, shared context, cancel/stale source behavior; no second file prompt or decode when navigating.
- **N03:** Browse all supported entity types; search, sort, page, filter, detail links; select managed club independent Player Lab filter; count/field provenance parity against baseline.
- **N04:** Editor/Realism transition with active edit modal, hidden fields, prior query/history/report cache; assert no unauthorized native IPC/query/export. Draft remains logically consistent and original unchanged.
- **N05:** Edit player/staff/club/stadium fields through individual and bulk/preset, no unrelated mutation; validate exact diff, Undo/Redo, modal focus, update dependent analysis only.
- **N06:** Role/RCA, Development V1–V3 scenarios A/B, locks, JSON/CSV, coverage, advisory-only policy; no native changes by planning operations.
- **N07:** Scout compare/shortlist, lineup pin/exclusion/rotation/coverage, tactical pitch A/B and plan-scoped undo, all six set pieces. Compare canonical deterministic output.
- **N08:** Contract/finance/youth/transfer scenario; opposition, Plan C, leadership; 1/3/5-year succession; training and post-match; four staff personas and reports. Preserve unknown states and navigation.
- **N09:** Import existing legacy artifacts then switch career, reopen desktop, switch modes, rebase post-approved save revision; no lost plan or cross-career contamination.
- **N10:** Corrupt/unknown build, malformed parser input, file larger than resource bound, cancel mid-decode, missing key/langdb, permission denied, safely report failure. Previous active session usable.
- **N11:** Certified exact-build test copies only: Ctrl+S to original selected filename, output validated independently in actual game, original backup restore verified; alternate Save As path distinct. Unsupported fields disabled/preview, no overwrite.
- **N12:** Fault injection before/during/after commit, disk full, locked by FM, file swapped/stale SHA, process termination, partial replace recovery; preserve original or recover verified backup; no false success.
- **N13:** Performance/stress defined section 11 + large mass edit/paging; every fixture complete, no unbounded history or duplicate DB; close resources.
- **N14:** Windows installer/upgrade/uninstall, no accidental deletion of careers/user data; Windows local CI exact SHA, no new external dependency/runtime service required.

### 12.3 Windows Local CI

**Owner-approved 2026-12-12 release scope (supersedes the combined-only release requirement):** retain all existing stage definitions and acceptance provenance. The normative GPUI release candidate profile is `release-native`; the independent Tauri transition/fallback profile is `release-legacy`. The historical combined `release` is retained unchanged for comparison/reproduction, not required to certify the GPUI candidate. `full` remains the identical shared 13-stage regression baseline.

| Profile | Required automated stages beyond shared full | Scope |
| --- | --- | --- |
| release-native | gpui-installed-package-smoke (locked native packaging, manifest/installer hashes, portable no-save smoke, exact-candidate QA install and installed no-save smoke) | GPUI candidate |
| release-legacy | desktop-package, desktop-smoke, stage-release | Tauri candidate only |
| release | desktop-package, desktop-smoke, gpui-package-smoke, stage-release | Historical combined profile |

Run native installed smoke only on a QA-owned Windows account with an unlocked desktop and no existing ManagerHub Native window, explicitly opting in with `MANAGERHUB_QA_INSTALL=1`. It installs/upgrades the newly built candidate via its exact NSIS installer and leaves that installation for interactive UAT; it never automatically uninstalls or deletes user data. Absent opt-in or any failed installation/smoke is a failed/incomplete native run, not a skipped pass. The portable and installed smoke both use the unchanged resource thresholds and validate exact payload hashes. Preserve the candidate receipt, both smoke JSON reports and stage log with the exact clean source identity.

All release profiles reject dirty source at entry and fail closed on changed/dirty source at exit. `acceptanceEligible` only denotes a successful, clean-source automated receipt for that profile. `productionAccepted` stays false. Installed FM2013 UAT, independent data and writer certification, upgrade/uninstall/recovery and applicable security/signing/license, endurance and resource gates still require separate evidence at the exact candidate and owner review. U44 and U39 remain open; U51 is still FAIL for legacy. Do not promote any D or L gate, delete regressions, weaken budgets or claim a legacy failure passed. Fast dev checks are not release evidence.

Proposed additional command families; determine exact paths/flags after workspace implementation, pin toolchain/deps:

```powershell
npm ci
npm run lint
npm run format:check
npm run typecheck
npm test
npm run build
npm run test:e2e
# After Cargo workspace exists:
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
# Add project-owned Tauri build/installer, native IPC and benchmark commands.
# Normative GPUI candidate (QA-owned Windows account only).
$env:MANAGERHUB_QA_INSTALL = "1"
node scripts/local-ci.mjs --profile release-native
Remove-Item Env:MANAGERHUB_QA_INSTALL
# Independent legacy release / historical combined comparison:
node scripts/local-ci.mjs --profile release-legacy
node scripts/local-ci.mjs --profile release
```

Do not simply duplicate all commands in wrapper if existing profile already calls them; use one canonical stage definition, include Rust tests/lint/format/contracts/build + native smoke + performance evidence, deterministic lockfiles, clean git state, exact SHA, platform/provenance and PASS/FAIL/SKIP reasons. A missing compiler/browser/game/Windows is BLOCKED for the corresponding gate, never PASS. CI job success does not itself certify real game writer. Do not re-enable costly remote GitHub Actions as default release substitute unless owner chooses. Logs/evidence in Markdown and excluded local artifacts, not production TS/Rust code.

## 13. Migration execution sequence — preserve the seven product phases

D0–D6 are **architecture migration gates**, orthogonal to the original seven phases. They do not replace or reset delivery plan, and phases not yet complete must continue after migration.

| Gate | Work packages | Required exit |
|---|---|---|
| D0 — Baseline + architecture decision | Update precise ADR and narrow conflicting repo instructions (do not create competing AGENTS); map 27 modules and test ID baseline; run Windows current app tests and performance baseline; establish Rust/Tauri toolchain | Exact-SHA source/remote sync, feature and test inventory, baseline report, approved resource metrics, no regression. No runtime changes claimed |
| D1 — Native shell | GPUI native offline UI rendering, native menus/dialog/status, direct typed session adapter, installer smoke; retain Tauri baseline | App launches Windows without Node server, UI preserved VI/EN/theme, no broken route; open path plumbing safe; writer disabled |
| D2 — Native reader/session & queries | Port exact-build reader and shared schema, optional names and auth, bounded decode, one session, API paged queries, active context; source/projection, stale cancellation | Differential across fixtures + source hash unchanged; MH-01/02/05 read parity; all tabs share source with one decode and memory pass. No full DB IPC |
| D3 — Domain engines + editing draft + data | Migrate repo/storage/legacy user data; port domain to Rust by dependency graph, editors & sparse history, role/RCA/development, allocator, suite optimizer/tactics/recruit/finance/matchday/AI/reports | All 27 module current behavior mapped and exercised; differential and native integration, artifacts preserved, no hidden fields leak, resource gate; old runtime code only removed after cutover |
| D4 — Safe native writer candidate | Transaction, permission, journal, backup, reparse/semantic diff, native replace/recovery; synthetic fixtures and disposable copies only | Fault injection + structural validation, no unverified direct save writes, field capability matrix and independent validation plan |
| D5 — Exact-build writer certification | Authorized real copies and independent FM2013 field/readback/load-advance-save-exit-reopen restore tests | Certified field/build lists, exact SHA, independent game validation. Enable only certified Ctrl+S and Save As paths with confirmation. Unsupported remains gated |
| D6 — Product integration/release | Complete remaining gaps against seven product phases/catalogue (no MVP), finish installer & upgrade, scoped native release plus retained legacy evidence, resource/UAT/rollback | All 27 module acceptance states honestly documented; no feature regressions, accepted capability exceptions explicit, security/performance pass, clean source and reproducible build. No release label before proof |

### 13.1 Recommended D3 internal order

1. Canonical contracts and common utilities: IDs, dates/units, unknown/provenance, visibility, schema/error, CSV/report.
2. Repository/query + native storage and migration, unified session lifecycle, editor registry and sparse draft/Undo/Redo.
3. Player intelligence/role catalogue, scouting, RCA and Development; keep unverified model advisory.
4. Shared lineup optimizer, scenarios & tactical state, geometry/role diagnostics, advisor/set pieces.
5. Recruitment slots, contracts/finance/transfer/youth; use shared optimizer.
6. Matchday/opposition/leadership, continuity, training/post-match, staff briefing/reports. Test user flow end-to-end.
7. Historical/source-separated history, export/import and all lifecycle regressions. Remove retired duplicate production paths after parity. Re-profile.

Work branches in small reviewable slices from latest accepted base; preserve active unrelated PRs and local changes. Do not blindly merge stalled research/pr123 or old experimental writer. No destructive branch/history cleanup. Keep working main buildable. Use feature flags only bounded transition (not dual runtime permanent); remove retired flags/paths after gate accepted. Each PR documents changed module IDs, moved behavior, test evidence and resource changes. User authorized Rust/desktop workflow, not blanket changes to any unrelated feature or unsafe save writes.

### 13.2 Cutover and rollback

- Keep existing web path as baseline/test and temporary migration fallback until equivalent desktop feature passed, not final required user workflow. Desktop primary after acceptance; remove obsolete web-only path only once no consumer/needed migration dependency remains.
- No mass delete of old web data/cache or backup. Export/import/rebuild verified. Roll back native application to last accepted binary and retain compatible data/backups until migrated state verified.
- Native direct write can be disabled per field/build without losing draft/analysis. Recovery critical path safe even if app rolled back. Do not "fix" unsafe writer by allowing save only with warning.
- No pipeline gate conditioned on lucky available environment without reporting. If D5 needs game runtime unavailable, record blocker and continue safe independent engineering work. Do not declare D5 complete or ship placeholder writer.

## 14. Required handoff / acceptance receipts

At start of each slice create/update a single canonical feature-preservation matrix entry (reuse existing acceptance ledger, do not spawn many permanent trackers):

```yaml
module: MH-xx
feature_id: stable-testable-behavior
baseline_sha: <exact SHA>
baseline_source: <path + function/component>
baseline_behavior: <what actually works>
candidate_sha: <exact SHA>
rust_owner: <crate/module>
ui_consumer: <path>
compatibility: <edition/build + read/draft/write flags>
old_tests: <test names>
replacement_or_added_tests: <test names>
parity: pending | passed | failed | blocked
runtime_memory_latency: <fixture/measurement/report or pending>
data_migration: <verified result or n/a>
mode_permissions: <evidence or pending>
known_limits: <honest outstanding gaps>
evidence: <Markdown/CI receipt, no private game artifact>
review: <reviewer/date>
```

### Definition of Done (every PR)

- [ ] Scope IDs and source baseline exact SHA verified; all modified behavior mapped.
- [ ] No removed/hidden feature, no fake output; known pending functions remain in catalogue/ledger.
- [ ] Domain logic/schema/validation/permissions share canonical owner; no duplicate engine or full DB.
- [ ] Existing tests preserved or mapped to meaningful equivalent + new Rust/IPC regression; lint/type/format/build pass.
- [ ] User state/schema and scenario identity preserved; unknown/missing/unsupported remain explicit; no hidden data leak.
- [ ] No original save mutation unless D5 certified and user expressly confirms selected path. Backup/recovery validated for certified writer.
- [ ] Before/after memory + timing on representative workload; no budget breach; no 4 GB.
- [ ] UI consistent, VI/EN, accessibility, keyboard/reduced motion. No unsolicited redesign.
- [ ] Git diff clean, no unnecessary dependency, raw evidence, save/game binaries, temporary logs or garbage files.
- [ ] Reviewer verifies exact head, reports PASS/FAIL/NOT RUN/BLOCKED and remaining debt, updates only relevant ledger, no acceptance inflation.

### Final release checklist

- [ ] All 27 modules and seven delivery phases remain in scope; audit coverage at module **and subfeature** level, no MVP cut.
- [ ] Installed Windows app, offline, Rust owns data; no Node/Electron/runtime browser upload/download dependency.
- [ ] Native local Open and Save Changes work without forced download; certified FM2013 direct write verified independently on copies, backup/restore safe.
- [ ] Decode once / one authoritative shared DB for whole app; all user records preserved, modes respected.
- [ ] Full process-tree RAM, CPU, latency, large dataset completeness and cleanup verified; cap enforced, 4 GB rejected.
- [ ] Windows exact-commit final release verification, original tests and new native checks; all relevant gates passed, installer smoke/upgrade and recovery accepted.
- [ ] Actual remaining unavailable fields/builds/models disclosed; no hidden certification claim.

## 15. Actionable DEV/Agent start prompt

> You are the Senior Rust Desktop Engineer responsible for migrating ManagerHub without functional regression. Read AGENTS.md, this contract, ADR and the canonical feature/acceptance docs. Inspect latest accepted main and real code/tests; record exact SHA. First run D0 inventory and baseline; do D1 native shell next, not a wholesale rewrite. Keep React UI and Rust-first target, all MH-01..MH-27 and seven product phases. Port functionality in the sequence D2–D3, with one native session/data owner, bounded query results, one canonical edition-aware domain engine, sparse draft transactions, tests and verified user-data migration. Preserve every feature, including editor, mass edit, presets, undo/redo, development, planner, scouting, tactical, club, finance, training, matchday and reporting. Native direct write only after D4–D5 evidence and user confirmation, with backups and recovery. Keep original save safe, unknown fields unknown, Realism isolation, no invented data. Enforce the resource budgets and exact-SHA Windows Local CI; no lost tests or duplicate code. Work in small reviewed branches and continue until each authorized gate is finished or an evidence-backed blocker is identified. Do not reopen resolved scope or claim completion on partial evidence. Report changed IDs/files/commit, exact commands and results, resource numbers, limitations, and remaining work. Keep research evidence in MD/non-runtime locations. DO NOT generate junk code, prototype-only routes, or finish after merely proposing the implementation plan.

## Appendix — Baseline scope and acceptance references

Không sao chép lại toàn bộ catalogue/ledger vào repository: hai tài liệu đó tiếp tục là nguồn canonical. Các liên kết SHA-pinned dưới đây giữ được snapshot traceability; mục 6 là checklist cụ thể dành riêng cho migration, không thay thế acceptance ledger.

- [Baseline commit](https://github.com/vitoo16/ManagerHub/commit/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1) (remote main confirmed).
- [Frozen 27-module catalogue at baseline](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/docs/product/01-full-feature-catalog.md) · [current catalogue](../product/01-full-feature-catalog.md).
- [Frozen acceptance ledger at baseline](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/docs/implementation/05-feature-acceptance-ledger.md) · [current ledger](05-feature-acceptance-ledger.md).
- [AGENTS.md](../../AGENTS.md) · [execution charter](00-execution-charter.md) · [seven-phase delivery plan](01-full-delivery-plan.md) · [latest baseline implementation batch](24-production-continuation-batch.md).
- [Rust desktop architecture ADR](25-rust-desktop-architecture-adr.md) · [Tech Lead architecture/performance audit](../engineering/architecture-performance-audit-2026-11-30.md).

**Scope of the documentation decision:** No native code, actual desktop build, Windows acceptance or .fm writes are claimed. Benchmarks/latencies are proposed acceptance budgets, not Rust results. Native tooling and actual measurements must be established in D0/D1.
