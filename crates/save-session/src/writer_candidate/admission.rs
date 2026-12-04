//! Pairs the fixture transaction with the actual native draft session; no host route.
use super::startup::{
    Reviewed,
    durable::{Catalogue, CatalogueCut, Unregistered},
};
use super::*;
use crate::{DraftEntity, SelectionSession, open_selected_path_with_identity};
use managerhub_domain::drafts::{DraftFieldChange, DraftValue};
use managerhub_fm_save::{
    Archive, MAX_GAME_DB_BYTES,
    candidate::{FinishingEdit, encode_finishing_fixture},
    parse_game_db_index, parse_summary,
};
use sha2::{Digest as _, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_FIXTURE_BYTES: u64 = 8 * 1024 * 1024;
// Process-local receipts are never serialized. Even another owner of the same
// fixture with matching session/revision IDs must not confirm this receipt.
static NEXT_RECEIPT: AtomicU64 = AtomicU64::new(1);

pub(super) fn verify_finishing_pair(
    before: &mut File,
    after: &mut File,
    verify_cancel: &AtomicBool,
    key: &[u8; 32],
    uid: i32,
    original_value: Option<u8>,
    value: u8,
) -> Result<()> {
    let a = Archive::read(before, before.metadata()?.len())?;
    let b = Archive::read(after, after.metadata()?.len())?;
    if a.compressed() != b.compressed()
        || !a
            .members()
            .iter()
            .map(|m| &m.path)
            .eq(b.members().iter().map(|m| &m.path))
    {
        return Err(SessionError::InvalidQuery);
    }
    let summary = a
        .read_member(before, "save_game_summary.dat", 1024 * 1024)?
        .ok_or(SessionError::InvalidQuery)?;
    if parse_summary(&summary)?.game_version != "13.3.3f359652" {
        return Err(SessionError::InvalidQuery);
    }
    for member in a.members().iter().filter(|m| m.path != "game_db.dat") {
        let old = a.read_member(before, &member.path, MAX_GAME_DB_BYTES)?;
        let new = b.read_member(after, &member.path, MAX_GAME_DB_BYTES)?;
        if old != new {
            return Err(SessionError::InvalidQuery);
        }
    }
    let original = a
        .read_member(before, "game_db.dat", MAX_GAME_DB_BYTES)?
        .ok_or(SessionError::InvalidQuery)?;
    let candidate = b
        .read_member(after, "game_db.dat", MAX_GAME_DB_BYTES)?
        .ok_or(SessionError::InvalidQuery)?;
    // Exact-build single-byte attribute patch, apart from the independently verified HMAC.
    if original.len() != candidate.len()
        || original.len() < 77
        || original[..original.len() - 64]
            .iter()
            .zip(&candidate[..candidate.len() - 64])
            .filter(|(x, y)| x != y)
            .count()
            != 1
    {
        return Err(SessionError::InvalidQuery);
    }
    let old = parse_game_db_index(&original, Some(key), verify_cancel)?;
    let new = parse_game_db_index(&candidate, Some(key), verify_cancel)?;
    let mut expected = old
        .public_player_attributes(uid)
        .ok_or(SessionError::InvalidQuery)?;
    let before_value = expected
        .insert("finishing", value)
        .ok_or(SessionError::InvalidQuery)?;
    if !(1..=20).contains(&before_value)
        || before_value == value
        || original_value.is_some_and(|original| original != before_value)
        || old.summary().game_db_version != 0x774
        || new.summary().game_db_version != 0x774
        || !old.summary().checksum_verified
        || !new.summary().checksum_verified
        || new.public_player_attributes(uid) != Some(expected)
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(())
}

/// All fields are part of the confirmation, not just an affirmative boolean.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Receipt {
    session: String,
    revision: String,
    token: u64,
    destination: PathBuf,
    backup: PathBuf,
    original: Digest,
    replacement: Digest,
    change: DraftFieldChange,
}

struct Pending {
    receipt: Receipt,
    candidate: Vec<u8>,
    edit: FinishingEdit,
}

/// Owns the session so separately created sessions with coincident revision IDs
/// cannot validate one another's drafts. The fixture is the only possible destination.
struct BoundFixture<'a> {
    catalogue: &'a Catalogue,
    fixture: &'a Fixture,
    session: SelectionSession,
    opened: Unregistered,
    key: [u8; 32],
    pending: Option<Pending>,
}

fn digest(bytes: &[u8]) -> Digest {
    Digest {
        size: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}

fn verify_receipt_pair(
    before: &mut File,
    after: &mut File,
    cancel: &AtomicBool,
    key: &[u8; 32],
    receipt: &Receipt,
    edit: FinishingEdit,
) -> Result<()> {
    for (file, expected) in [
        (&mut *before, &receipt.original),
        (&mut *after, &receipt.replacement),
    ] {
        if file.metadata()?.len() != expected.size
            || fingerprint(file, expected.size, cancel)? != expected.sha256
        {
            return Err(SessionError::SourceMismatch);
        }
    }
    verify_finishing_pair(
        before,
        after,
        cancel,
        key,
        edit.uid,
        Some(edit.expected),
        edit.value,
    )
}

impl<'a> BoundFixture<'a> {
    fn open(
        catalogue: &'a Catalogue,
        fixture: &'a Fixture,
        key: [u8; 32],
        cancel: &AtomicBool,
    ) -> Reviewed<Self> {
        let opened = catalogue.inspect_unregistered(fixture, cancel)?;
        if opened.source.digest.size > MAX_FIXTURE_BYTES {
            return Err(SessionError::StorageLimit.into());
        }
        let source = open_selected_path_with_identity(
            &fixture.path(SOURCE),
            cancel,
            Some(&opened.source.digest.sha256),
        )?;
        if source.source().size != opened.source.digest.size
            || catalogue.inspect_unregistered(fixture, cancel)? != opened
        {
            return Err(SessionError::SourceChanged.into());
        }
        let mut session = SelectionSession::default();
        session.select(source)?;
        Ok(Self {
            catalogue,
            fixture,
            session,
            opened,
            key,
            pending: None,
        })
    }

    fn admitted_change(&self, revision: &str) -> Result<(DraftFieldChange, FinishingEdit)> {
        let active = self.session.editor(revision)?;
        let source = &active.selection.source;
        if Path::new(&source.path) != self.fixture.path(SOURCE)
            || source.size != self.opened.source.digest.size
            || source.sha256 != self.opened.source.digest.sha256
        {
            return Err(SessionError::SourceMismatch);
        }
        if source.database.game_db_version != 0x774
            || source
                .summary
                .as_ref()
                .is_none_or(|s| s.game_version != "13.3.3f359652")
            // Test admission must never unlock the production gate.
            || source.write_capability
        {
            return Err(SessionError::InvalidQuery);
        }
        if active.preview.is_some() {
            return Err(SessionError::StalePreview);
        }
        let mut changes = active.drafts.current_changes();
        let change = changes.next().ok_or(SessionError::InvalidQuery)?;
        if changes.next().is_some()
            || change.key.kind != DraftEntity::Player
            || change.key.field != "attributes.finishing"
        {
            return Err(SessionError::InvalidQuery);
        }
        let (DraftValue::Number(original), DraftValue::Number(value)) =
            (&change.original, &change.value)
        else {
            return Err(SessionError::InvalidQuery);
        };
        let expected = u8::try_from(*original).map_err(|_| SessionError::InvalidQuery)?;
        let value = u8::try_from(*value).map_err(|_| SessionError::InvalidQuery)?;
        if !(1..=20).contains(&expected)
            || !(1..=20).contains(&value)
            || expected == value
            || active
                .index
                .public_player_attributes(change.key.uid)
                .and_then(|a| a.get("finishing").copied())
                != Some(expected)
        {
            return Err(SessionError::InvalidQuery);
        }
        Ok((
            change.clone(),
            FinishingEdit {
                uid: change.key.uid,
                expected,
                value,
            },
        ))
    }

    /// Build a candidate from the actual staged overlay; no caller-provided edit,
    /// destination, or candidate bytes and no candidate/journal/backup published yet.
    fn preview(
        &mut self,
        revision: &str,
        envelope: [u8; 32],
        cancel: &AtomicBool,
    ) -> Reviewed<Receipt> {
        self.pending = None;
        let (change, edit) = self.admitted_change(revision)?;
        check_cancel(cancel)?;
        let observed = self.catalogue.inspect_unregistered(self.fixture, cancel)?;
        if observed != self.opened {
            return Err(SessionError::SourceChanged.into());
        }
        let mut source = Vec::new();
        open_readonly(&self.fixture.path(SOURCE))?
            .take(MAX_FIXTURE_BYTES + 1)
            .read_to_end(&mut source)?;
        check_cancel(cancel)?;
        if digest(&source) != self.opened.source.digest
            || required(&self.fixture.path(SOURCE), cancel)? != self.opened.source
        {
            return Err(SessionError::SourceChanged.into());
        }
        let candidate = encode_finishing_fixture(&source, &self.key, edit, envelope, cancel)
            .map_err(SessionError::from)?;
        let replacement = digest(&candidate);
        self.fixture
            .require_space(replacement.size + self.opened.source.digest.size)?;
        if self.catalogue.inspect_unregistered(self.fixture, cancel)? != observed {
            return Err(SessionError::SourceChanged.into());
        }
        let token = NEXT_RECEIPT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| SessionError::IdExhausted)?;
        let receipt = Receipt {
            session: self.session.active(revision)?.selection.session_id.clone(),
            revision: revision.to_owned(),
            token,
            destination: self.fixture.path(SOURCE),
            backup: self.fixture.path(BACKUP),
            original: self.opened.source.digest.clone(),
            replacement,
            change,
        };
        self.pending = Some(Pending {
            receipt: receipt.clone(),
            candidate,
            edit,
        });
        Ok(receipt)
    }

    /// Consume a matching receipt exactly once. A stale or failed confirmation
    /// cannot be retried automatically; inspect the preserved fixture evidence.
    fn confirm(&mut self, receipt: &Receipt, cancel: &AtomicBool) -> Reviewed<Inspection> {
        self.confirm_with_checkpoint(receipt, cancel, |_| Ok(()))
    }

    fn confirm_with_checkpoint(
        &mut self,
        receipt: &Receipt,
        cancel: &AtomicBool,
        checkpoint: impl FnMut(CatalogueCut) -> Result<()>,
    ) -> Reviewed<Inspection> {
        let pending = self.pending.take().ok_or(SessionError::StalePreview)?;
        if pending.receipt != *receipt {
            return Err(SessionError::StalePreview.into());
        }
        let (change, _) = self.admitted_change(&receipt.revision)?;
        if change != receipt.change
            || self.session.active(&receipt.revision)?.selection.session_id != receipt.session
            || digest(&pending.candidate) != receipt.replacement
        {
            return Err(SessionError::StalePreview.into());
        }
        let edit = pending.edit;
        let key = &self.key;
        self.catalogue.commit_bytes(
            self.fixture,
            &self.opened,
            pending.candidate.as_slice(),
            |before, after, cancel| verify_receipt_pair(before, after, cancel, key, receipt, edit),
            cancel,
            checkpoint,
        )
    }
}

#[cfg(test)]
mod tests;
