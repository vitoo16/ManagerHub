use managerhub_fm_save::{Archive, DecodeError, MAX_SAVE_BYTES, verify_game_db_hmac};
use managerhub_save_session::{SelectionSession, SessionError, inspect_selected_path};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
use tempfile::TempDir;

struct Fixtures {
    directory: TempDir,
    manifest: Value,
}

fn fixtures() -> Fixtures {
    let directory = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new("node")
        .current_dir(root)
        .arg("tests/native/generate-fixtures.mjs")
        .arg(directory.path())
        .status()
        .expect("Node is required for TypeScript/Rust differential tests");
    assert!(status.success());
    let manifest =
        serde_json::from_slice(&fs::read(directory.path().join("manifest.json")).unwrap()).unwrap();
    Fixtures {
        directory,
        manifest,
    }
}

impl Fixtures {
    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name).canonicalize().unwrap()
    }

    fn first(&self) -> PathBuf {
        self.path(self.manifest["fixtures"][0]["file"].as_str().unwrap())
    }
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn all_baseline_afe_profiles_match_oracle_for_container_and_member_bytes() {
    let fixtures = fixtures();
    let records = fixtures.manifest["fixtures"].as_array().unwrap();
    assert_eq!(records.len(), 21);
    let key: Vec<u8> = serde_json::from_value(fixtures.manifest["syntheticKey"].clone()).unwrap();
    for expected in records {
        let path = fixtures.path(expected["file"].as_str().unwrap());
        let bytes = fs::read(&path).unwrap();
        let mut cursor = Cursor::new(&bytes);
        let archive = Archive::read(&mut cursor, bytes.len() as u64).unwrap();
        assert_eq!(json!(archive.compressed()), expected["compressed"]);
        let members = expected["members"].as_array().unwrap();
        assert_eq!(archive.members().len(), members.len());
        for (actual, member) in archive.members().iter().zip(members) {
            assert_eq!(actual.path, member["path"].as_str().unwrap());
            assert_eq!(json!(actual.offset), member["offset"]);
            assert_eq!(json!(actual.stored_bytes), member["storedBytes"]);
            assert_eq!(
                json!(actual.uncompressed_bytes),
                member["uncompressedBytes"]
            );
            let decoded = archive
                .read_member(&mut cursor, &actual.path, 200 * 1024 * 1024)
                .unwrap()
                .unwrap();
            assert_eq!(hash(&decoded), member["sha256"].as_str().unwrap());
            if actual.path == "game_db.dat" {
                assert_eq!(verify_game_db_hmac(&decoded, &key), Ok(()));
                assert_eq!(
                    verify_game_db_hmac(&decoded, b"incorrect key"),
                    Err(DecodeError::TamperedChecksum)
                );
                let mut changed = decoded;
                changed[9] ^= 1;
                assert_eq!(
                    verify_game_db_hmac(&changed, &key),
                    Err(DecodeError::TamperedChecksum)
                );
            }
        }
        let summary = inspect_selected_path(&path, &AtomicBool::new(false)).unwrap();
        let value = serde_json::to_value(summary).unwrap();
        assert_eq!(value["sha256"], expected["sha256"]);
        assert_eq!(value["size"], expected["size"]);
        assert_eq!(value["compressed"], expected["compressed"]);
        assert_eq!(value["summary"], expected["summary"]);
        assert_eq!(value["memberCount"], members.len());
        assert_eq!(value["writeCapability"], false);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn malformed_bounds_and_consumption_are_rejected() {
    let fixtures = fixtures();
    let bytes = fs::read(fixtures.first()).unwrap();
    let mut wrong = bytes.clone();
    wrong[2] = b'x';
    assert_eq!(
        Archive::read(&mut Cursor::new(&wrong), wrong.len() as u64).unwrap_err(),
        DecodeError::InvalidSignature
    );
    let mut fmf = bytes.clone();
    fmf[2..6].copy_from_slice(b"fmf.");
    assert_eq!(
        Archive::read(&mut Cursor::new(&fmf), fmf.len() as u64).unwrap_err(),
        DecodeError::UnsupportedContainer
    );
    let mut bad_pointer = bytes.clone();
    bad_pointer[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        Archive::read(&mut Cursor::new(&bad_pointer), bad_pointer.len() as u64).unwrap_err(),
        DecodeError::CorruptDirectory
    );
    let mut extra = bytes.clone();
    extra.push(0);
    assert_eq!(
        Archive::read(&mut Cursor::new(&extra), extra.len() as u64).unwrap_err(),
        DecodeError::CorruptDirectory
    );
    assert!(
        Archive::read(
            &mut Cursor::new(&bytes[..bytes.len() - 1]),
            bytes.len() as u64 - 1
        )
        .is_err()
    );
    assert_eq!(
        Archive::read(&mut Cursor::new(&bytes), MAX_SAVE_BYTES + 1).unwrap_err(),
        DecodeError::SizeLimitExceeded
    );
    let mut bad_member = bytes.clone();
    bad_member[18] = 0;
    let archive = Archive::read(&mut Cursor::new(&bad_member), bad_member.len() as u64).unwrap();
    assert_eq!(
        archive.read_member(
            &mut Cursor::new(&bad_member),
            "save_game_summary.dat",
            1024 * 1024
        ),
        Err(DecodeError::CorruptMember)
    );
    assert_eq!(
        archive.read_member(&mut Cursor::new(&bytes), "game_db.dat", 1),
        Err(DecodeError::SizeLimitExceeded)
    );
}

#[test]
fn selection_is_read_only_revisioned_and_failure_preserves_current() {
    let fixtures = fixtures();
    let path = fixtures.first();
    let original = fs::read(&path).unwrap();
    let mut session = SelectionSession::default();
    let cancel = AtomicBool::new(false);
    let selected = session
        .select(inspect_selected_path(&path, &cancel).unwrap())
        .unwrap();
    let first = selected.id.clone();
    let wire_path = fixtures.directory.path().join("selection.json");
    fs::write(&wire_path, serde_json::to_vec(&selected).unwrap()).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/validate-ipc.mjs")
            .arg(wire_path)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        inspect_selected_path(&path, &AtomicBool::new(true)).unwrap_err(),
        SessionError::Cancelled
    );
    assert_eq!(session.selected().unwrap().id, first);
    let invalid = path.with_extension("txt");
    assert_eq!(
        inspect_selected_path(&invalid, &cancel).unwrap_err(),
        SessionError::InvalidPath
    );
    assert_eq!(session.selected().unwrap().id, first);
    let second = session
        .select(inspect_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .id
        .clone();
    assert_ne!(first, second);
    assert_eq!(session.close(&first), Err(SessionError::StaleSelection));
    session.close(&second).unwrap();
    assert!(session.selected().is_none());
    assert_eq!(fs::read(path).unwrap(), original);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link.fm");
    let fixtures = fixtures();
    std::os::unix::fs::symlink(fixtures.first(), &link).unwrap();
    assert_eq!(
        inspect_selected_path(&link, &AtomicBool::new(false)).unwrap_err(),
        SessionError::InvalidPath
    );
}
