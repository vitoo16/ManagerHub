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

// This fixture has two and only two transitions. No arbitrary address, player,
// process, value or file is accepted from the caller.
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
        let passing = self
            .obs
            .roster()
            .ratings_for(player)
            .unwrap()
            .find(|(key, _)| key.key() == "passing")
            .unwrap()
            .1;
        assert_eq!(passing, raw / 5);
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
    let trial = Trial::bind();
    let process = open(trial.obs.pid(), true).unwrap();
    let baseline = trial.version(&process, 70);
    std::thread::sleep(Duration::from_millis(800));
    assert!(baseline == trial.version(&process, 70));
    #[cfg(all(debug_assertions, feature = "watford-qa"))]
    println!(
        "watford-editor-session={}",
        trial.challenge(&baseline, true, editor::inspection_requested())
    );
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
impl Step {
    fn transition(self) -> (u8, u8) {
        match self {
            Self::Apply => (70, 75),
            Self::Restore => (75, 70),
        }
    }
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
        step: Step,
        cancel: &AtomicBool,
    ) -> Version {
        use windows_sys::Win32::System::{
            Diagnostics::Debug::WriteProcessMemory,
            Memory::MEM_PRIVATE,
            Threading::{PROCESS_VM_OPERATION, PROCESS_VM_WRITE},
        };
        let (old, new) = step.transition();
        assert!(self.version(process, old) == *prior, "stale contents, stop");
        let offset = self.offset();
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
        let observed = self.version(process, new);
        assert!(
            ok != 0 && transferred == 1 && observed == expected,
            "uncertain transfer or unexpected changes, stop"
        );
        println!(
            "confirmed raw={new} passing={} other bytes, ability and control unchanged",
            new / 5
        );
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
    let applied = trial.transition(&process, &baseline, Step::Apply, &STOP);
    let restored = trial.transition(&process, &applied, Step::Restore, &STOP);
    assert!(restored == baseline);
    std::thread::sleep(Duration::from_millis(600));
    assert!(trial.version(&process, 70) == baseline);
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

    /// A single-use QA review, neither a generic edit nor a production capability.
    pub struct WatfordReview {
        ticket: ObservationTicket,
        issued: Instant,
        before: EditorValues,
        inspect: bool,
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

        pub fn prepare(obs: &Observation, uid: u32, before: i32, next: i32) -> Option<Self> {
            if !requested_trial(uid, before, next)
                || obs.ticket().expired()
                || obs.ticket().mode() != ObservationMode::EditorPreview
                || obs.candidate_game_date() != NaiveDate::from_ymd_opt(2012, 7, 17)?
                || obs.roster().players().len() != 5087
                || (!inspection_requested()
                    && std::env::var("MANAGERHUB_QA_OPERATION").as_deref()
                        != Ok("MH195-QA-B/66/14-15-14"))
                || std::env::var("MANAGERHUB_QA_EDITOR_SESSION").ok()?.len() != 64
                || std::env::var_os("MANAGERHUB_QA_GAMES").is_none()
            {
                return None;
            }
            let player = obs.roster().player(uid)?;
            let values = player.editor_values()?;
            if player.kind() != CandidateKind::Player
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
            })
        }

        pub fn current(&self, obs: &Observation) -> bool {
            self.ticket == *obs.ticket()
                && !self.ticket.expired()
                && self.issued.elapsed() < Duration::from_secs(30)
                && (!self.inspect
                    || !self
                        .ticket
                        .expired_at(Instant::now() + Duration::from_secs(70)))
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
                let applied = trial.transition(&process, &baseline, Step::Apply, cancel);
                // After a verified change the paired restoration is mandatory,
                // independently rechecked even if the view has been dismissed.
                if self.inspect {
                    wait_for_home(&mut trial, cancel)?;
                }
                let restored = trial.transition(&process, &applied, Step::Restore, &STOP);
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
