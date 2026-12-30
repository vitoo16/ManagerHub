//! Bounded player projection jobs and batch folding for live FM2013 observations.

#[cfg(windows)]
use crate::{CandidateKind, ObjectAnchor, ObservationMode, platform};
use crate::{
    CandidatePlayer, ContractObservation, LiveError, ObservationTicket, PlayerFields, check_cancel,
};
use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::time::Duration;
use std::time::Instant;

pub const MAX_PLAYER_PROJECTIONS: usize = 256;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBatchCoverage {
    pub requested: usize,
    pub processed: usize,
    pub rejected: usize,
}

impl PlayerBatchCoverage {
    pub fn unprocessed(self) -> usize {
        self.requested - self.processed - self.rejected
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerBatchFailure {
    pub error: LiveError,
    pub coverage: PlayerBatchCoverage,
}

// The transport limit applies per batch, never to the total requested cohort.
// The accumulator is returned only after every batch and final validation succeed.
pub(crate) fn fold_bounded_player_batches<T>(
    uids: &[u32],
    mut accumulator: T,
    cancel: &AtomicBool,
    mut consume: impl FnMut(&mut T, &[u32]) -> Result<(), LiveError>,
    validate_final: impl FnOnce() -> Result<(), LiveError>,
) -> Result<T, LiveError> {
    check_cancel(cancel)?;
    let mut previous = None;
    for batch in uids.chunks(MAX_PLAYER_PROJECTIONS) {
        check_cancel(cancel)?;
        for &uid in batch {
            if uid == 0 || previous.is_some_and(|last| last >= uid) {
                return Err(LiveError::MemoryUnavailable);
            }
            previous = Some(uid);
        }
        consume(&mut accumulator, batch)?;
        check_cancel(cancel)?;
    }
    validate_final()?;
    check_cancel(cancel)?;
    Ok(accumulator)
}

/// A request bound to one observation. The native locators stay in the reader.
pub struct PlayerProjectionJob {
    pub(crate) ticket: ObservationTicket,
    pub(crate) fields: PlayerFields,
    #[cfg(windows)]
    pub(crate) targets: Vec<(ObjectAnchor, CandidatePlayer)>,
    #[cfg(windows)]
    pub(crate) fm26_targets: Vec<(platform::fm26::memory::Fm26PlayerAnchor, CandidatePlayer)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProjection {
    pub(crate) ticket: ObservationTicket,
    fields: PlayerFields,
    rows: std::sync::Arc<[CandidatePlayer]>,
    sampled_at: Instant,
}

impl PlayerProjection {
    pub fn player(&self, uid: u32) -> Option<&CandidatePlayer> {
        self.rows
            .binary_search_by_key(&uid, CandidatePlayer::uid)
            .ok()
            .map(|index| &self.rows[index])
    }

    pub fn rows(&self) -> &[CandidatePlayer] {
        &self.rows
    }

    pub fn fields(&self) -> PlayerFields {
        self.fields
    }

    /// Counts requested field groups with a verified observation, including
    /// verified empty contract vectors and season containers with zero rows.
    pub fn field_coverage(&self) -> (usize, usize) {
        let mut present = 0;
        let mut expected = 0;
        for player in self.rows() {
            let editor = player.editor_values();
            for (field, known) in [
                (
                    PlayerFields::BIOGRAPHY,
                    editor
                        .is_some_and(|e| e.birth_date().is_some() || e.primary_nation().is_some()),
                ),
                (
                    PlayerFields::ABILITY,
                    editor.is_some_and(|e| e.ability().is_some() || e.vitals().is_some()),
                ),
                (PlayerFields::RATINGS, editor.is_some()),
                (
                    PlayerFields::PERSONALITY,
                    editor.is_some_and(|e| e.personality().is_some() || e.hidden().is_some()),
                ),
                (
                    PlayerFields::CONTRACTS,
                    editor.is_some_and(|e| {
                        !matches!(e.contracts(), ContractObservation::Unavailable)
                    }),
                ),
                (PlayerFields::SEASON, player.season_stats().is_some()),
                (PlayerFields::COMPETITIVE, player.season_stats().is_some()),
            ] {
                if self.fields.contains(field) {
                    expected += 1;
                    present += usize::from(known);
                }
            }
        }
        (present, expected)
    }

    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .rows
                .iter()
                .map(CandidatePlayer::retained_bytes)
                .sum::<usize>()
    }
}

impl PlayerProjectionJob {
    pub fn read(self, cancel: &AtomicBool) -> Result<PlayerProjection, LiveError> {
        self.read_cached(None, cancel)
    }

    /// Two independently bound, uncached reads for one editor draft. Matching
    /// content is a necessary check, not a game-owned revision or write permit.
    pub fn read_for_review(self, cancel: &AtomicBool) -> Result<PlayerProjection, LiveError> {
        check_cancel(cancel)?;
        #[cfg(windows)]
        {
            let basic = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
            let extended = basic.with(PlayerFields::PERSONALITY);
            let target_count = if self.ticket.edition() == crate::GameEdition::Fm2026 {
                self.fm26_targets.len()
            } else {
                self.targets.len()
            };
            if self.ticket.mode() != ObservationMode::EditorPreview
                || (self.fields != basic
                    && self.fields != extended
                    && self.fields != PlayerFields::ALL)
                || target_count != 1
            {
                return Err(LiveError::AccessDenied);
            }
            let first = platform::project_players(&self, false, cancel)?;
            let second = self.read(cancel)?;
            check_cancel(cancel)?;
            let ([before], [after]) = (first.as_ref(), second.rows()) else {
                return Err(LiveError::MemoryUnavailable);
            };
            if before.uid() != after.uid()
                || before.kind() != after.kind()
                || !matches!(
                    before.kind(),
                    CandidateKind::Player | CandidateKind::PlayerStaff
                )
            {
                return Err(LiveError::CareerChanged);
            }
            let (Some(a), Some(b)) = (before.editor_values(), after.editor_values()) else {
                return Err(LiveError::MemoryUnavailable);
            };
            if !a.same_review_inputs(b) {
                return Err(LiveError::MemoryUnavailable);
            }
            Ok(second)
        }
        #[cfg(not(windows))]
        Err(LiveError::UnsupportedPlatform)
    }

    /// Cached rows can be reused only as a whole batch for a matching ticket.
    pub fn read_cached(
        self,
        cached: Option<PlayerProjection>,
        cancel: &AtomicBool,
    ) -> Result<PlayerProjection, LiveError> {
        check_cancel(cancel)?;
        #[cfg(windows)]
        {
            let cached = cached.filter(|cached| {
                let uids_match = if self.ticket.edition() == crate::GameEdition::Fm2026 {
                    cached
                        .rows
                        .iter()
                        .map(CandidatePlayer::uid)
                        .eq(self.fm26_targets.iter().map(|(anchor, _)| anchor.uid))
                } else {
                    cached
                        .rows
                        .iter()
                        .map(CandidatePlayer::uid)
                        .eq(self.targets.iter().map(|(anchor, _)| anchor.uid))
                };
                cached.ticket == self.ticket
                    && cached.fields == self.fields
                    && cached.sampled_at.elapsed() < Duration::from_secs(5)
                    && uids_match
            });
            let sampled_at = Instant::now();
            let rows = platform::project_players(&self, cached.is_some(), cancel)?;
            Ok(cached.unwrap_or(PlayerProjection {
                ticket: self.ticket,
                fields: self.fields,
                rows,
                sampled_at,
            }))
        }
        #[cfg(not(windows))]
        {
            let _ = (self.ticket, self.fields, cached);
            Err(LiveError::UnsupportedPlatform)
        }
    }
}
