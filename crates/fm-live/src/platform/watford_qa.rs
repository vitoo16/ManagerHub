//! Opt-in Windows tests and supervised debug QA only. This interlock recognizes one supervised
//! Watford fixture layout. It cannot authorize a production operation.
use super::*;
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetDC, GetPixel, ReleaseDC},
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, IsWindowEnabled, LASTINPUTINFO},
        WindowsAndMessaging::{
            GUITHREADINFO, GetClientRect, GetForegroundWindow, GetGUIThreadInfo,
            GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindowVisible,
        },
    },
};

#[derive(PartialEq, Eq, Debug)]
enum Scene {
    Dashboard,
    Modal,
    Unknown,
}

#[allow(unsafe_code)]
fn scene(pid: u32) -> Result<(Scene, u32), &'static str> {
    let mut owner = 0;
    let mut rect = RECT::default();
    let mut gui = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: No events sent. Valid output structures with exact ABI sizes.
    // Borrow the foreground HWND and release its client DC on the same thread.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return Err("no foreground window");
        }
        let thread = GetWindowThreadProcessId(hwnd, &mut owner);
        if thread == 0
            || owner != pid
            || IsIconic(hwnd) != 0
            || IsWindowVisible(hwnd) == 0
            || IsHungAppWindow(hwnd) != 0
            || IsWindowEnabled(hwnd) == 0
            || GetGUIThreadInfo(thread, &mut gui) == 0
            || gui.hwndActive != hwnd
            || gui.hwndFocus != hwnd
            || !gui.hwndCapture.is_null()
            || gui.flags != 0
            || GetClientRect(hwnd, &mut rect) == 0
            || GetLastInputInfo(&mut input) == 0
        {
            return Err("foreground, focus or input check failed");
        }
        if rect.right != 1920 || rect.bottom != 1009 {
            return Err("unsupported client layout");
        }
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return Err("client DC unavailable");
        }
        // No images retained. Restrict to fixed client points on the QA fixture.
        let colors = [
            (500, 58),
            (1200, 58),
            (1784, 15),
            (1898, 15),
            (700, 291),
            (1210, 291),
            (1180, 432),
            (50, 300),
            (240, 570),
            (1820, 291),
        ]
        .map(|(x, y)| GetPixel(dc, x, y));
        if ReleaseDC(hwnd, dc) == 0
            || colors.contains(&u32::MAX)
            || GetForegroundWindow() != hwnd
            || GetWindowThreadProcessId(hwnd, &mut owner) != thread
            || owner != pid
        {
            return Err("client surface unavailable or changed");
        }
        let state = classify(colors.map(|c| {
            let [r, g, b, _] = c.to_le_bytes();
            [r, g, b]
        }));
        Ok((state, input.dwTime))
    }
}

fn classify(c: [[u8; 3]; 10]) -> Scene {
    let dim = c[..2]
        .iter()
        .all(|&[r, g, b]| (90..=140).contains(&r) && g < 40 && b < 40);
    if dim && c[4..6].iter().flatten().all(|&v| v < 90) && c[6].iter().all(|&v| v > 220) {
        return Scene::Modal;
    }
    if c[..2].iter().all(|&[r, g, b]| r > 205 && g < 70 && b < 70)
        && c[2..4]
            .iter()
            .all(|&[r, g, b]| r < 95 && g > 65 && b > 110 && b > g)
        && c[4..8].iter().flatten().all(|&v| v > 180)
        && matches!(c[8], [180..=255, 145..=240, 0..=80])
        && c[9].iter().all(|&v| v > 180)
    {
        Scene::Dashboard
    } else {
        Scene::Unknown
    }
}

#[cfg(test)]
fn observe_fixture() -> Box<Observation> {
    assert_eq!(std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(), Ok("1"));
    let Admission::Observed(obs) =
        discover_with_mode(ObservationMode::EditorPreview, &AtomicBool::new(false))
    else {
        panic!("missing QA session")
    };
    assert_eq!(obs.candidate_game_date().to_string(), "2012-07-17");
    assert_eq!(obs.roster().players().len(), 5087);
    obs
}

#[test]
#[ignore = "operator verifies the Watford QA scene in the foreground"]
fn watford_scene_check() {
    let obs = observe_fixture();
    let expected = match std::env::var("MANAGERHUB_QA_SCENE").as_deref() {
        Ok("modal") => Scene::Modal,
        Ok("dashboard") => Scene::Dashboard,
        _ => panic!("specify modal or dashboard"),
    };
    for _ in 0..3 {
        let (state, _) = scene(obs.pid()).unwrap();
        println!("scene={state:?}");
        assert_eq!(state, expected);
        std::thread::sleep(Duration::from_millis(150));
    }
}

// A single named field on one fixed player in the disposable QA career.
// No address, layout or process identifier is supplied by the caller.
const UID: u32 = 66;
static STOP: AtomicBool = AtomicBool::new(false);
const EXPECTED_EXE: &str = "df45cde67cb7361867e7afc9808dacab8bf53bd972f48145f6f881ff55d08871";

#[derive(PartialEq, Eq, Clone)]
struct Version {
    inputs: [u8; 69],
    ability: AbilitySummary,
    control: CandidatePlayer,
}

struct Trial {
    obs: Box<Observation>,
    anchor: ObjectAnchor,
    control_uid: u32,
    input: u32,
}

impl Trial {
    #[cfg(test)]
    fn bind() -> Self {
        Self::from_observation(observe_fixture())
    }

    fn from_observation(obs: Box<Observation>) -> Self {
        assert_eq!(profile().unwrap().binary_sha256, EXPECTED_EXE);
        let (Scene::Dashboard, input) = scene(obs.pid()).unwrap() else {
            panic!("requires visible dashboard")
        };
        let mut targets = obs.locations.iter().filter(|a| a.uid == UID);
        let anchor = *targets.next().unwrap();
        assert!(targets.next().is_none());
        let row = obs.roster().player(UID).unwrap();
        assert_eq!(row.kind(), CandidateKind::Player);
        assert_eq!(row.name(), "Massimo Ambrosini");
        assert_eq!(anchor.base.checked_add(356), Some(anchor.person));
        let control_uid = obs
            .roster()
            .players()
            .iter()
            .find(|p| p.uid() != UID && p.kind() == CandidateKind::Player)
            .unwrap()
            .uid();
        Self {
            obs,
            anchor,
            control_uid,
            input,
        }
    }

    fn dashboard(&self) {
        assert!(!self.obs.ticket().expired());
        assert_eq!(
            scene(self.obs.pid()).unwrap(),
            (Scene::Dashboard, self.input),
            "operator input, focus or surface changed"
        );
    }

    fn validate(&self, process: &OwnedHandle) {
        let ticket = self.obs.ticket();
        assert_eq!(
            check_bound_observation(process, ticket, &STOP),
            Ok(ticket.date())
        );
        assert!(verify_object_anchor(
            &mut |addr, bytes| read_remote(process, addr, bytes),
            &self.anchor
        ));
    }

    fn offset(&self) -> u32 {
        profile()
            .unwrap()
            .attributes
            .iter()
            .find_map(AttributeDefinition::qa_passing_offset)
            .unwrap()
    }

    fn inputs(&self, process: &OwnedHandle) -> [u8; 69] {
        let mut buf = [0; 69];
        assert!(read_remote(
            process,
            self.anchor.attr.checked_add(32).unwrap(),
            &mut buf
        ));
        buf
    }

    // Use the normal review path with independent read-only handles as well as
    // the exact encoded bytes. Keep other attributes and a second player fixed.
    fn version(&self, process: &OwnedHandle, raw: u8) -> Version {
        self.dashboard();
        self.validate(process);
        let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
        let inputs = self.inputs(process);
        let projection = self
            .obs
            .prepare_players(&[UID], fields)
            .unwrap()
            .read_for_review(&STOP)
            .unwrap();
        let player = projection.player(UID).unwrap();
        let values = player.editor_values().unwrap();
        assert_eq!(values.qa_passing, Some(raw));
        assert_eq!(inputs[(self.offset() - 32) as usize], raw);
        // Read the entire private block independently, then compare every
        // typed rating and position with the result from the normal reader.
        for (field, value) in self.obs.roster().ratings_for(player).unwrap() {
            let stored = inputs[field.qa_slot().unwrap()];
            assert!(stored <= 100);
            assert_eq!(value, ((stored + 2) / 5).max(1));
        }
        for (field, value) in self.obs.roster().familiarity_for(player).unwrap() {
            assert_eq!(value, inputs[field.qa_slot().unwrap()]);
        }
        let ability = values.ability().unwrap();
        let control = self
            .obs
            .prepare_players(&[self.control_uid], fields)
            .unwrap()
            .read(&STOP)
            .unwrap();
        let control = control.player(self.control_uid).unwrap().clone();
        assert!(control.editor_values().unwrap().qa_passing.is_some());
        assert!(inputs == self.inputs(process));
        self.validate(process);
        self.dashboard();
        Version {
            inputs,
            ability,
            control,
        }
    }

    // Bind operator confirmation to this observation and input epoch, without
    // printing any native addresses. Never use this as a production revision.
    fn challenge(&self, version: &Version, editor: bool, inspect: bool) -> String {
        let mut hash = Sha256::new();
        let ticket = self.obs.ticket();
        // Editor confirmation requires switching windows. Bind the enrollment
        // to the observation and pin the input epoch anew at the FM handoff.
        if editor {
            #[cfg(all(debug_assertions, feature = "watford-qa"))]
            if editor::ratings_requested() {
                hash.update(b"single-rating-restore");
            }
            hash.update(b"watford-editor-14-15-14");
            if inspect {
                hash.update(b"inspect-in-fm-before-restore");
            }
        }
        hash.update(ticket.candidate.creation_ticks.unwrap().to_le_bytes());
        let roots = ticket.incarnation.roots;
        for v in [
            self.obs.pid(),
            if editor { 0 } else { self.input },
            ticket.career_marker.0.get(),
            ticket.career_marker.1.get(),
            roots.database_ptr,
            roots.database_names_begin,
            roots.database_summary_ptr,
            roots.comp_manager_ptr,
            roots.load_utility_ptr,
            roots.save_utility_ptr,
            self.anchor.attr,
            self.anchor.base,
            self.anchor.sid,
        ] {
            hash.update(v.to_le_bytes());
        }
        for a in &ticket.incarnation.anchors {
            hash.update(a.uid.to_le_bytes());
            hash.update(a.person.to_le_bytes());
        }
        hash.update(version.inputs);
        hash.update(version.ability.current_ability.to_le_bytes());
        hash.update(version.ability.potential_ability.to_le_bytes());
        format!("{:x}", hash.finalize())
    }
}

#[test]
#[ignore = "read-only enrollment after operator loads the verified MH195-QA-B copy"]
fn watford_enroll() {
    let obs = observe_fixture();
    // Wait only for the read-only handoff. Never retry a transfer. A modal
    // or an unrecognized foreground scene fails the entire enrollment.
    let start = Instant::now();
    loop {
        match scene(obs.pid()) {
            Ok((Scene::Dashboard, _)) => break,
            Err("foreground, focus or input check failed")
                if start.elapsed() < Duration::from_secs(15) =>
            {
                std::thread::sleep(Duration::from_millis(200));
            }
            other => panic!("Watford handoff unavailable: {other:?}"),
        }
    }
    let trial = Trial::from_observation(obs);
    let process = open(trial.obs.pid(), true).unwrap();
    let baseline = trial.version(&process, 70);
    std::thread::sleep(Duration::from_millis(800));
    assert!(baseline == trial.version(&process, 70));
    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    if editor::ratings_requested() {
        let layout = profile().unwrap();
        let fields = layout
            .attributes
            .iter()
            .map(|f| {
                let raw = baseline.inputs[f.qa_slot().unwrap()];
                (f.key().to_owned(), ((raw + 2) / 5).max(1))
            })
            .chain(layout.positions.iter().map(|f| {
                (
                    format!("pos:{}", f.native_code()),
                    baseline.inputs[f.qa_slot().unwrap()],
                )
            }));
        let mut ready = 0;
        for (key, old) in fields {
            let next = if old < 20 { old + 1 } else { 19 };
            if let Some(plan) = Change::plan(&baseline.inputs, &key, old.into(), next.into()) {
                assert_eq!(plan.transition(Step::Restore).1, baseline.inputs[plan.slot]);
                ready += 1;
            }
        }
        println!("Read-only field plans eligible={ready} of 64. No writes.");
    }
    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    println!(
        "watford-editor-session={}",
        trial.challenge(&baseline, true, editor::inspection_requested())
    );
    if std::env::var("MANAGERHUB_QA_OPERATION").as_deref() == Ok(REMAINING_OPERATION) {
        let plans = remaining_plans(&baseline);
        println!(
            "watford-remaining-session={}",
            remaining_challenge(&trial, &baseline, &plans)
        );
        return;
    }
    println!(
        "watford-session={} passing=14 raw=70 stable-control=true",
        trial.challenge(&baseline, false, false)
    );
}

#[derive(Clone, Copy)]
enum Step {
    Apply,
    Restore,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Change {
    slot: usize,
    original: u8,
    proposed: u8,
}

impl Change {
    #[cfg(test)]
    fn passing() -> Self {
        Self {
            slot: 22,
            original: 70,
            proposed: 75,
        }
    }

    #[cfg(any(test, all(debug_assertions, feature = "watford-qa")))]
    fn plan(inputs: &[u8; 69], key: &str, before: i32, next: i32) -> Option<Self> {
        if before == next {
            return None;
        }
        let layout = profile().ok()?;
        let (slot, scale, min) = if let Some(code) = key.strip_prefix("pos:") {
            let field = layout.positions.iter().find(|d| d.native_code() == code)?;
            (field.qa_slot()?, 1, 0)
        } else {
            let field = layout.attributes.iter().find(|d| d.key() == key)?;
            (field.qa_slot()?, 5, 1)
        };
        if !(min..=20).contains(&before) || !(min..=20).contains(&next) {
            return None;
        }
        let original = *inputs.get(slot)?;
        // Preserve unrounded values on undo. A zero rating is not evidence
        // for a known value of one. Never normalize an unknown field.
        let displayed = if scale == 5 {
            if !(1..=100).contains(&original) {
                return None;
            }
            ((original + 2) / 5).max(1)
        } else {
            original
        };
        if i32::from(displayed) != before {
            return None;
        }
        Some(Self {
            slot,
            original,
            proposed: u8::try_from(next * scale).ok()?,
        })
    }

    fn transition(self, step: Step) -> (u8, u8) {
        match step {
            Step::Apply => (self.original, self.proposed),
            Step::Restore => (self.proposed, self.original),
        }
    }
}

#[test]
fn watford_plans_only_named_fields_and_restores_unrounded_input() {
    let layout = profile().unwrap();
    let mut inputs = [69; 69];
    inputs[..15].fill(0);
    let mut slots = std::collections::BTreeSet::new();
    for field in &layout.attributes {
        let change = Change::plan(&inputs, field.key(), 14, 15).unwrap();
        assert!(slots.insert(change.slot));
        assert_eq!(change.transition(Step::Apply), (69, 75));
        assert_eq!(change.transition(Step::Restore), (75, 69));
    }
    for field in &layout.positions {
        let change = Change::plan(&inputs, &format!("pos:{}", field.native_code()), 0, 1).unwrap();
        assert!(slots.insert(change.slot));
        assert_eq!(change.transition(Step::Restore), (1, 0));
    }
    assert_eq!(slots.len(), 64);
    for key in [
        "CA",
        "PA",
        "pos:unknown",
        "hidden",
        "pos:",
        "22",
        "passing ",
    ] {
        assert!(Change::plan(&inputs, key, 14, 15).is_none());
    }
    for (before, next) in [(14, 21), (14, 0), (14, 14), (13, 15)] {
        assert!(Change::plan(&inputs, "passing", before, next).is_none());
    }
    inputs[22] = 0;
    assert!(Change::plan(&inputs, "passing", 1, 2).is_none());
}

fn fixture_lock() -> File {
    let path =
        PathBuf::from(std::env::var_os("MANAGERHUB_QA_GAMES").unwrap()).join("MH195-QA-B.fm");
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap();
    assert_eq!(file.metadata().unwrap().len(), 19_512_952);
    let mut hash = Sha256::new();
    assert_eq!(std::io::copy(&mut file, &mut hash).unwrap(), 19_512_952);
    assert_eq!(
        format!("{:x}", hash.finalize()),
        "679dcfbfd848ad65a7a29043dfb77adf3f2276b002aaef47e46585245bc3d5ab"
    );
    file
}

impl Trial {
    #[allow(unsafe_code)]
    fn transition(
        &self,
        process: &OwnedHandle,
        prior: &Version,
        change: Change,
        step: Step,
        cancel: &AtomicBool,
    ) -> Version {
        use windows_sys::Win32::System::{
            Diagnostics::Debug::WriteProcessMemory,
            Memory::MEM_PRIVATE,
            Threading::{PROCESS_VM_OPERATION, PROCESS_VM_WRITE},
        };
        let (old, new) = change.transition(step);
        assert_eq!(prior.inputs[change.slot], old);
        let passing_slot = (self.offset() - 32) as usize;
        assert!(
            self.version(process, prior.inputs[passing_slot]) == *prior,
            "stale contents, stop"
        );
        let offset = 32 + u32::try_from(change.slot).unwrap();
        let address = self.anchor.attr.checked_add(offset).unwrap();
        let mut expected = prior.clone();
        expected.inputs[(offset - 32) as usize] = new;
        // SAFETY: non-inherited handle, restricted to the previously admitted
        // game PID. Independently re-bind the handle before using it.
        let transfer = owned(unsafe {
            OpenProcess(
                SYNCHRONIZE
                    | PROCESS_QUERY_INFORMATION
                    | PROCESS_VM_READ
                    | PROCESS_VM_OPERATION
                    | PROCESS_VM_WRITE,
                0,
                self.obs.pid(),
            )
        })
        .unwrap();
        self.validate(&transfer);
        let region = query_region(&transfer, address as usize).unwrap();
        assert_eq!(region.State, MEM_COMMIT);
        assert_eq!(region.Type, MEM_PRIVATE);
        assert_eq!(region.Protect, PAGE_READWRITE);
        let start = region.BaseAddress as usize;
        let end = start.checked_add(region.RegionSize).unwrap();
        assert!(start <= address as usize && (address as usize) < end);
        self.dashboard();
        self.validate(&transfer);
        assert!(self.inputs(&transfer) == prior.inputs, "late conflict");
        assert!(!cancel.load(Ordering::Acquire), "cancelled before transfer");
        let mut transferred = 0usize;
        // SAFETY: exact one-byte stack source, initialized count, checked
        // non-executable private destination on the bound handle. No retries,
        // no page changes. A competing game update is still possible.
        let ok = unsafe {
            WriteProcessMemory(
                transfer.as_raw_handle(),
                address as usize as *const _,
                std::ptr::from_ref(&new).cast(),
                size_of::<u8>(),
                &mut transferred,
            )
        };
        drop(transfer);
        println!(
            "raw {old} -> {new}, OS success={} transferred={transferred}",
            ok != 0
        );
        let observed = self.version(process, expected.inputs[passing_slot]);
        assert!(
            ok != 0 && transferred == 1 && observed == expected,
            "uncertain transfer or unexpected changes, stop"
        );
        println!("Verified one field. Other bytes, ability and control unchanged.");
        observed
    }
}

#[test]
#[ignore = "supervised one-shot Watford B QA only. Requires separate read-only enrollment and consent"]
fn watford_passing_roundtrip() {
    assert_eq!(
        std::env::var("MANAGERHUB_QA_OPERATION").as_deref(),
        Ok("MH195-QA-B/66/14-15-14")
    );
    let consent = std::env::var("MANAGERHUB_QA_SESSION").unwrap();
    let _lock = fixture_lock();
    let trial = Trial::bind();
    let process = open(trial.obs.pid(), true).unwrap();
    let _image = verified_file(&trial.obs.ticket().image_path, profile().unwrap(), &STOP).unwrap();
    let baseline = trial.version(&process, 70);
    assert!(
        trial.challenge(&baseline, false, false) == consent,
        "not the enrolled session"
    );
    std::thread::sleep(Duration::from_millis(800));
    let applied = trial.transition(&process, &baseline, Change::passing(), Step::Apply, &STOP);
    let restored = trial.transition(&process, &applied, Change::passing(), Step::Restore, &STOP);
    assert!(restored == baseline);
    std::thread::sleep(Duration::from_millis(600));
    assert!(trial.version(&process, 70) == baseline);
}

// The owner authorized this exact set on the disposable Watford copy.
// This is a supervised test, never a production bulk-edit endpoint.
#[cfg(test)]
const REMAINING_OPERATION: &str = "MH195-QA-B/66/remaining63-restore";

#[cfg(test)]
fn remaining_plans(baseline: &Version) -> Vec<(String, Change)> {
    let layout = profile().unwrap();
    let mut plans = Vec::new();
    let mut slots = std::collections::BTreeSet::new();
    let mut add = |key: String, old: u8| {
        let next = if old == 20 {
            19
        } else {
            old.checked_add(1).unwrap()
        };
        let change = Change::plan(&baseline.inputs, &key, old.into(), next.into()).unwrap();
        assert_ne!(change.slot, Change::passing().slot);
        assert!(slots.insert(change.slot));
        plans.push((key, change));
    };
    for field in &layout.attributes {
        if field.key() == "passing" {
            continue;
        }
        let raw = baseline.inputs[field.qa_slot().unwrap()];
        add(field.key().into(), ((raw + 2) / 5).max(1));
    }
    for field in &layout.positions {
        add(
            format!("pos:{}", field.native_code()),
            baseline.inputs[field.qa_slot().unwrap()],
        );
    }
    assert_eq!(plans.len(), 63);
    plans
}

#[cfg(test)]
fn remaining_challenge(trial: &Trial, baseline: &Version, plans: &[(String, Change)]) -> String {
    let mut hash = Sha256::new();
    hash.update(REMAINING_OPERATION);
    hash.update(trial.challenge(baseline, false, false));
    for (key, change) in plans {
        hash.update(key.as_bytes());
        hash.update([
            0,
            u8::try_from(change.slot).unwrap(),
            change.original,
            change.proposed,
        ]);
    }
    format!("{:x}", hash.finalize())
}

#[test]
#[ignore = "operator-authorized remaining 63 fields on MH195-QA-B only, restore after each"]
fn watford_remaining_roundtrips() {
    assert_eq!(
        std::env::var("MANAGERHUB_QA_OPERATION").as_deref(),
        Ok(REMAINING_OPERATION)
    );
    let consent = std::env::var("MANAGERHUB_QA_REMAINING_SESSION").unwrap();
    let _lock = fixture_lock();
    let trial = Trial::bind();
    let process = open(trial.obs.pid(), true).unwrap();
    let _image = verified_file(&trial.obs.ticket().image_path, profile().unwrap(), &STOP).unwrap();
    let baseline = trial.version(&process, 70);
    let plans = remaining_plans(&baseline);
    assert!(
        remaining_challenge(&trial, &baseline, &plans) == consent,
        "enrollment changed"
    );
    std::thread::sleep(Duration::from_millis(800));
    for (i, (key, change)) in plans.iter().enumerate() {
        assert!(
            !trial
                .obs
                .ticket()
                .expired_at(Instant::now() + Duration::from_secs(12))
        );
        assert!(trial.version(&process, 70) == baseline);
        println!("START {} {key}", i + 1);
        let applied = trial.transition(&process, &baseline, *change, Step::Apply, &STOP);
        let restored = trial.transition(&process, &applied, *change, Step::Restore, &STOP);
        assert!(restored == baseline);
        std::thread::sleep(Duration::from_millis(600));
        assert!(trial.version(&process, 70) == baseline);
        println!("RESTORED {} {key}", i + 1);
    }
    assert!(trial.version(&process, 70) == baseline);
    println!("COMPLETE restored=63 passing=14 controls=unchanged");
}

#[test]
fn ambiguous_surfaces_never_match_the_fixture_dashboard() {
    let mut colors = [[235, 235, 235]; 10];
    colors[..2].fill([230, 25, 25]);
    colors[2..4].fill([45, 90, 140]);
    colors[8] = [230, 185, 0];
    assert_eq!(classify(colors), Scene::Dashboard);
    for i in 0..colors.len() {
        let mut masked = colors;
        masked[i] = [0, 0, 0];
        assert_ne!(classify(masked), Scene::Dashboard);
    }
    colors[..2].fill([115, 12, 12]);
    colors[4..6].fill([48, 48, 48]);
    assert_eq!(classify(colors), Scene::Modal);
    assert_eq!(classify([[0, 0, 0]; 10]), Scene::Unknown);
}

#[cfg(all(debug_assertions, feature = "watford-qa"))]
mod editor {
    use super::*;

    // A refresh creates a new Review in GPUI but cannot renew consent.
    static USED: AtomicBool = AtomicBool::new(false);

    /// A single-use QA review, neither a generic edit nor a production capability.
    pub struct WatfordReview {
        ticket: ObservationTicket,
        issued: Instant,
        before: EditorValues,
        inspect: bool,
        key: String,
        old: i32,
        next: i32,
    }

    pub(super) fn ratings_requested() -> bool {
        std::env::var("MANAGERHUB_QA_OPERATION").as_deref()
            == Ok("MH195-QA-B/66/single-rating-restore")
    }

    pub(super) fn inspection_requested() -> bool {
        std::env::var("MANAGERHUB_QA_OPERATION").as_deref() == Ok("MH195-QA-B/66/14-inspect15-14")
    }

    // Only a return to the same idle dashboard can release compensation.
    // A non-dashboard observation never provides transfer authority.
    #[derive(Default)]
    struct Inspection {
        away: bool,
        quiet: Option<(u32, Duration)>,
    }

    impl Inspection {
        fn returning(
            &mut self,
            sample: Option<(Scene, u32)>,
            elapsed: Duration,
            stop: bool,
        ) -> bool {
            let epoch = match sample {
                Some((Scene::Dashboard, epoch)) => epoch,
                other => {
                    self.away |= matches!(other, Some((Scene::Unknown, _)));
                    self.quiet = None;
                    return false;
                }
            };
            let (prior, since) = *self.quiet.get_or_insert((epoch, elapsed));
            if epoch != prior {
                self.quiet = Some((epoch, elapsed));
                return false;
            }
            (stop
                || (self.away && elapsed >= Duration::from_secs(5))
                || elapsed >= Duration::from_secs(50))
                && elapsed.saturating_sub(since) >= Duration::from_millis(1600)
        }
    }

    #[test]
    fn inspection_requires_a_stable_dashboard_before_restoration() {
        let mut s = Inspection::default();
        let home = |epoch| Some((Scene::Dashboard, epoch));
        let sec = Duration::from_secs;
        assert!(!s.returning(home(1), sec(0), false));
        assert!(!s.returning(home(1), sec(10), false));
        assert!(!s.returning(Some((Scene::Unknown, 2)), sec(11), false));
        assert!(!s.returning(Some((Scene::Modal, 3)), sec(12), true));
        assert!(!s.returning(home(4), sec(13), false));
        assert!(!s.returning(home(5), sec(15), false));
        assert!(!s.returning(None, sec(17), true));
        assert!(!s.returning(home(5), sec(18), false));
        assert!(s.returning(home(5), sec(20), false));
        let mut idle = Inspection::default();
        assert!(!idle.returning(home(1), sec(0), false));
        assert!(!idle.returning(home(1), sec(49), false));
        assert!(idle.returning(home(1), sec(50), false));
    }

    fn wait_for_home(trial: &mut Trial, cancel: &AtomicBool) -> Result<(), LiveError> {
        let start = Instant::now();
        let mut inspection = Inspection::default();
        println!("QA inspection ready. Return to Watford home within 45 seconds. Do not save.");
        while start.elapsed() < Duration::from_secs(60) && !trial.obs.ticket().expired() {
            let sample = scene(trial.obs.pid()).ok();
            if matches!(sample, Some((Scene::Modal, _))) {
                return Err(LiveError::OsFailure);
            }
            let epoch = sample.as_ref().map(|(_, e)| *e);
            if inspection.returning(sample, start.elapsed(), cancel.load(Ordering::Acquire)) {
                trial.input = epoch.ok_or(LiveError::OsFailure)?;
                // transition() rechecks the entire expected post-image, original
                // ticket, anchor and control before acquiring any transfer handle.
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(160));
        }
        Err(LiveError::OsFailure)
    }

    fn requested_trial(uid: u32, before: i32, next: i32) -> bool {
        (uid, before, next) == (UID, 14, 15)
    }

    #[cfg(test)]
    #[test]
    fn qa_editor_accepts_only_the_authorized_change() {
        assert!(requested_trial(66, 14, 15));
        for (uid, old, new) in [
            (67, 14, 15),
            (66, 13, 15),
            (66, 14, 16),
            (66, 15, 14),
            (66, 14, 14),
        ] {
            assert!(!requested_trial(uid, old, new));
        }
    }

    impl WatfordReview {
        pub fn inspect_in_fm(&self) -> bool {
            self.inspect
        }

        pub fn edit(&self) -> (&str, i32, i32) {
            (&self.key, self.old, self.next)
        }

        pub fn prepare(
            obs: &Observation,
            uid: u32,
            key: &str,
            before: i32,
            next: i32,
        ) -> Option<Self> {
            let rating_mode = ratings_requested();
            if USED.load(Ordering::Acquire)
                || uid != UID
                || before == next
                || (!rating_mode && (key != "passing" || !requested_trial(uid, before, next)))
                || obs.ticket().expired()
                || obs.ticket().mode() != ObservationMode::EditorPreview
                || obs.candidate_game_date() != NaiveDate::from_ymd_opt(2012, 7, 17)?
                || obs.roster().players().len() != 5087
                || (!rating_mode
                    && !inspection_requested()
                    && std::env::var("MANAGERHUB_QA_OPERATION").as_deref()
                        != Ok("MH195-QA-B/66/14-15-14"))
                || std::env::var("MANAGERHUB_QA_EDITOR_SESSION").ok()?.len() != 64
                || std::env::var_os("MANAGERHUB_QA_GAMES").is_none()
            {
                return None;
            }
            let player = obs.roster().player(uid)?;
            let values = player.editor_values()?;
            let displayed = if let Some(code) = key.strip_prefix("pos:") {
                obs.roster()
                    .familiarity_for(player)?
                    .find(|(f, _)| f.native_code() == code)?
                    .1
            } else {
                obs.roster()
                    .ratings_for(player)?
                    .find(|(f, _)| f.key() == key)?
                    .1
            };
            let range = if key.starts_with("pos:") {
                0..=20
            } else {
                1..=20
            };
            if !range.contains(&next)
                || !range.contains(&before)
                || before != i32::from(displayed)
                || player.kind() != CandidateKind::Player
                || values.qa_passing != Some(70)
                || values.ability().is_none()
            {
                return None;
            }
            Some(Self {
                ticket: obs.ticket().clone(),
                issued: Instant::now(),
                before: values.clone(),
                inspect: inspection_requested(),
                key: key.into(),
                old: before,
                next,
            })
        }

        pub fn current(&self, obs: &Observation) -> bool {
            self.ticket == *obs.ticket()
                && !self.ticket.expired()
                && self.issued.elapsed() < Duration::from_secs(30)
                && !USED.load(Ordering::Acquire)
                && !self.ticket.expired_at(
                    Instant::now() + Duration::from_secs(if self.inspect { 70 } else { 10 }),
                )
        }

        /// Caller has explicitly confirmed both transfers. Any ambiguous result
        /// requires discarding the disposable session, never an automatic retry.
        pub fn confirm_and_restore(
            self,
            obs: Box<Observation>,
            cancel: &AtomicBool,
        ) -> Result<(), LiveError> {
            if !self.current(&obs) {
                return Err(LiveError::CareerChanged);
            }
            let key = std::env::var("MANAGERHUB_QA_EDITOR_SESSION")
                .map_err(|_| LiveError::AccessDenied)?;
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(12) {
                check_cancel(cancel)?;
                match scene(obs.pid()) {
                    Ok((Scene::Dashboard, _)) => break,
                    Ok(_) => return Err(LiveError::AccessDenied),
                    Err(_) => std::thread::sleep(Duration::from_millis(120)),
                }
            }
            if started.elapsed() >= Duration::from_secs(12) || !self.current(&obs) {
                return Err(LiveError::AccessDenied);
            }
            check_cancel(cancel)?;
            // Contain assertion failures in the pre-existing supervised trial.
            // Never unwind through the UI or infer a successful rollback.
            std::panic::catch_unwind(move || {
                let _lock = fixture_lock();
                let mut trial = Trial::from_observation(obs);
                let process = open(trial.obs.pid(), true).unwrap();
                let _image =
                    verified_file(&trial.obs.ticket().image_path, profile().unwrap(), cancel)
                        .unwrap();
                let baseline = trial.version(&process, 70);
                if trial.challenge(&baseline, true, self.inspect) != key {
                    return Err(LiveError::CareerChanged);
                }
                let change = Change::plan(&baseline.inputs, &self.key, self.old, self.next)
                    .ok_or(LiveError::CareerChanged)?;
                let current = trial
                    .obs
                    .prepare_players(&[UID], PlayerFields::RATINGS.with(PlayerFields::ABILITY))
                    .ok_or(LiveError::MemoryUnavailable)?
                    .read_for_review(cancel)?;
                let values = current
                    .player(UID)
                    .and_then(CandidatePlayer::editor_values)
                    .ok_or(LiveError::MemoryUnavailable)?;
                if !values.same_review_inputs(&self.before) {
                    return Err(LiveError::CareerChanged);
                }
                std::thread::sleep(Duration::from_millis(800));
                check_cancel(cancel)?;
                if !self.current(&trial.obs) {
                    return Err(LiveError::CareerChanged);
                }
                if USED.swap(true, Ordering::AcqRel) {
                    return Err(LiveError::AccessDenied);
                }
                let applied = trial.transition(&process, &baseline, change, Step::Apply, cancel);
                // After a verified change the paired restoration is mandatory,
                // independently rechecked even if the view has been dismissed.
                if self.inspect {
                    wait_for_home(&mut trial, cancel)?;
                }
                let restored = trial.transition(&process, &applied, change, Step::Restore, &STOP);
                assert!(restored == baseline);
                std::thread::sleep(Duration::from_millis(600));
                assert!(trial.version(&process, 70) == baseline);
                Ok(())
            })
            .unwrap_or(Err(LiveError::OsFailure))
        }
    }
}
#[cfg(all(debug_assertions, feature = "watford-qa"))]
pub use editor::WatfordReview;
