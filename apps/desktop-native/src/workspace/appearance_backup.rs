use super::{Response, Workspace};
use managerhub_save_session::{
    SessionError,
    file_export::ExportSlot,
    preferences::{
        Preferences,
        backup::{self, ReviewedAppearance},
    },
};
use std::path::PathBuf;

pub(crate) enum AppearanceAction {
    Export {
        expected: Option<Preferences>,
        path: PathBuf,
    },
    Review {
        expected: Option<Preferences>,
        path: PathBuf,
    },
    Confirm(ReviewedAppearance),
}

pub(crate) enum AppearanceResult {
    Exported,
    Reviewed(ReviewedAppearance),
    Restored(Preferences),
}

impl Workspace {
    pub(super) fn appearance_backup(
        &self,
        action: AppearanceAction,
    ) -> Result<Response, SessionError> {
        let root = self.preferences_root()?;
        let result = match action {
            AppearanceAction::Export { expected, path } => {
                let raw = backup::export(&root, expected)?;
                let mut slot = ExportSlot::default();
                let receipt = slot.begin(
                    &path,
                    "json",
                    raw.len(),
                    root.parent().ok_or(SessionError::InvalidPath)?,
                )?;
                slot.append(&receipt, raw.as_bytes())?;
                slot.finish(&receipt)?;
                AppearanceResult::Exported
            }
            AppearanceAction::Review { expected, path } => {
                AppearanceResult::Reviewed(backup::review(&root, expected, &path)?)
            }
            AppearanceAction::Confirm(reviewed) => {
                AppearanceResult::Restored(backup::confirm(&root, reviewed)?)
            }
        };
        Ok(Response::AppearanceBackup(result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Request;
    use managerhub_save_session::preferences::{DEFAULT, Glass, Locale, Theme};
    use std::{fs, path::Path, process::Command, sync::atomic::AtomicBool};

    #[test]
    fn native_appearance_backup_roundtrips_browser_without_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("private");
        let mut workspace = Workspace {
            artifact_root: Some(private.join("artifacts")),
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let native = dir.path().join("native.json");
        let browser = dir.path().join("browser.json");
        let mut run = |action| workspace.execute(Request::AppearanceBackup(action), &cancel);
        assert!(matches!(
            run(AppearanceAction::Export {
                expected: None,
                path: native.clone()
            })
            .unwrap(),
            Response::AppearanceBackup(AppearanceResult::Exported)
        ));
        assert!(!private.exists());
        let original = fs::read(&native).unwrap();
        assert!(
            run(AppearanceAction::Export {
                expected: None,
                path: native.clone()
            })
            .is_err()
        );
        assert_eq!(fs::read(&native).unwrap(), original);
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .args(["tests/native/validate-appearance-backup-ipc.mjs"])
                .arg(&native)
                .arg(&browser)
                .status()
                .unwrap()
                .success()
        );
        let Response::AppearanceBackup(AppearanceResult::Reviewed(review)) =
            run(AppearanceAction::Review {
                expected: None,
                path: browser.clone(),
            })
            .unwrap()
        else {
            panic!("expected review")
        };
        let changed = Preferences {
            theme: Theme::Light,
            locale: Locale::Vi,
            glass: Glass::Off,
            ..DEFAULT
        };
        assert_eq!(review.current(), DEFAULT);
        assert_eq!(review.incoming(), changed);
        assert!(!private.exists());
        fs::remove_file(browser).unwrap();
        assert!(
            matches!(run(AppearanceAction::Confirm(review)).unwrap(), Response::AppearanceBackup(AppearanceResult::Restored(value)) if value == changed)
        );
        assert!(
            run(AppearanceAction::Export {
                expected: Some(changed),
                path: private.join("settings-v1").join("forbidden.json")
            })
            .is_err()
        );
        let mut reopened = Workspace {
            artifact_root: Some(private.join("artifacts")),
            ..Default::default()
        };
        assert!(
            matches!(reopened.execute(Request::ReadPreferences, &cancel).unwrap(), Response::Preferences(Some(value)) if value == changed)
        );
        assert_eq!(fs::read(native).unwrap(), original);
    }
}
