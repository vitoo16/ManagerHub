//! Passing transaction model for synthetic fixtures. A native backend would
//! first need to establish an independent career, load generation and revision.

use std::num::NonZeroU32;

use super::CandidateKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Passing(u8);

impl Passing {
    fn new(value: u8) -> Result<Self, Rejection> {
        (1..=20)
            .contains(&value)
            .then_some(Self(value))
            .ok_or(Rejection::OutOfRange)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PlayerTarget {
    process_id: NonZeroU32,
    process_creation_ticks: u64,
    career_id: u64,
    load_generation: u64,
    player_uid: NonZeroU32,
    player_incarnation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Observation {
    image_digest: [u8; 32],
    x86: bool,
    editor: bool,
    safe_to_edit: bool,
    target: PlayerTarget,
    kind: CandidateKind,
    revision: u64,
    passing: Passing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Rejection {
    ConsentRequired,
    OutOfRange,
    NoChange,
    UnsupportedBuild,
    UnsupportedClass,
    ReadOnly,
    UnsafeState,
    StaleTarget,
    StaleValue,
    Unavailable,
}

#[derive(Debug, Eq, PartialEq)]
struct PassingPreview {
    target: PlayerTarget,
    revision: u64,
    old: Passing,
    new: Passing,
}

impl PassingPreview {
    fn confirm(self, approved: bool) -> Result<ConfirmedPassingEdit, Rejection> {
        if !approved {
            return Err(Rejection::ConsentRequired);
        }
        if self.old == self.new {
            return Err(Rejection::NoChange);
        }
        Ok(ConfirmedPassingEdit(self))
    }
}

#[derive(Debug, Eq, PartialEq)]
struct ConfirmedPassingEdit(PassingPreview);

#[derive(Debug, Eq, PartialEq)]
struct AppliedPassingEdit {
    target: PlayerTarget,
    revision: u64,
    before: Passing,
    after: Passing,
}

impl AppliedPassingEdit {
    fn compensation_preview(&self) -> PassingPreview {
        PassingPreview {
            target: self.target,
            revision: self.revision,
            old: self.after,
            new: self.before,
        }
    }
}

enum WriteOutcome {
    Rejected(Rejection),
    ReportedBytes(usize),
    Unknown,
}

trait PassingMemory {
    /// Observe the selected field from memory, including on the post-write call.
    fn observe_passing(&mut self, uid: NonZeroU32) -> Result<Observation, Rejection>;

    /// Recheck the entire observation at the mutation boundary. Reject only
    /// when the backend can prove it did not attempt a write.
    fn write_passing(&mut self, expected: Observation, new: Passing) -> WriteOutcome;
}

#[derive(Debug, Eq, PartialEq)]
enum Readback {
    Observed { revision: u64, value: Passing },
    Unavailable(Rejection),
}

#[derive(Debug, Eq, PartialEq)]
enum ApplyError {
    Rejected(Rejection),
    Unverified {
        bytes_written: Option<usize>,
        readback: Readback,
    },
}

struct PassingTransaction {
    supported_digest: [u8; 32],
}

impl PassingTransaction {
    fn verify(&self, state: Observation, target: PlayerTarget) -> Result<Observation, Rejection> {
        if !state.x86 || state.image_digest != self.supported_digest {
            return Err(Rejection::UnsupportedBuild);
        }
        if !state.editor {
            return Err(Rejection::ReadOnly);
        }
        if !state.safe_to_edit {
            return Err(Rejection::UnsafeState);
        }
        if state.target != target {
            return Err(Rejection::StaleTarget);
        }
        if state.kind != CandidateKind::Player {
            return Err(Rejection::UnsupportedClass);
        }
        Ok(state)
    }

    fn apply(
        &self,
        memory: &mut impl PassingMemory,
        edit: ConfirmedPassingEdit,
    ) -> Result<AppliedPassingEdit, ApplyError> {
        let edit = edit.0;
        let before = memory
            .observe_passing(edit.target.player_uid)
            .and_then(|state| self.verify(state, edit.target))
            .map_err(ApplyError::Rejected)?;
        if before.revision != edit.revision || before.passing != edit.old {
            return Err(ApplyError::Rejected(Rejection::StaleValue));
        }

        let bytes_written = match memory.write_passing(before, edit.new) {
            WriteOutcome::Rejected(error) => return Err(ApplyError::Rejected(error)),
            WriteOutcome::ReportedBytes(bytes) => Some(bytes),
            WriteOutcome::Unknown => None,
        };
        let readback = match memory
            .observe_passing(edit.target.player_uid)
            .and_then(|state| self.verify(state, edit.target))
        {
            Ok(state) => Readback::Observed {
                revision: state.revision,
                value: state.passing,
            },
            Err(error) => Readback::Unavailable(error),
        };
        match readback {
            Readback::Observed { revision, value }
                if bytes_written == Some(1) && value == edit.new && revision > edit.revision =>
            {
                Ok(AppliedPassingEdit {
                    target: edit.target,
                    revision,
                    before: edit.old,
                    after: value,
                })
            }
            _ => Err(ApplyError::Unverified {
                bytes_written,
                readback,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Default)]
    enum Fault {
        #[default]
        None,
        ChangeBeforeWrite,
        ShortWrite,
        UnknownAfterWrite,
        WrongReadback,
        UnavailableReadback,
        SwitchCareerAfterWrite,
    }

    struct Fixture {
        state: Observation,
        unrelated_player: Passing,
        reads: usize,
        writes: usize,
        fault: Fault,
    }

    impl Fixture {
        fn preview(&self) -> PassingPreview {
            PassingPreview {
                target: self.state.target,
                revision: self.state.revision,
                old: self.state.passing,
                new: Passing::new(17).unwrap(),
            }
        }
    }

    impl PassingMemory for Fixture {
        fn observe_passing(&mut self, _uid: NonZeroU32) -> Result<Observation, Rejection> {
            self.reads += 1;
            if self.writes > 0 && matches!(self.fault, Fault::UnavailableReadback) {
                return Err(Rejection::Unavailable);
            }
            Ok(self.state)
        }

        fn write_passing(&mut self, expected: Observation, new: Passing) -> WriteOutcome {
            if matches!(self.fault, Fault::ChangeBeforeWrite) {
                self.state.revision += 1;
            }
            if self.state != expected {
                return WriteOutcome::Rejected(Rejection::StaleValue);
            }
            self.writes += 1;
            match self.fault {
                Fault::ShortWrite => return WriteOutcome::ReportedBytes(0),
                Fault::WrongReadback => return WriteOutcome::ReportedBytes(1),
                _ => {}
            }
            self.state.passing = new;
            self.state.revision += 1;
            match self.fault {
                Fault::UnknownAfterWrite => WriteOutcome::Unknown,
                Fault::SwitchCareerAfterWrite => {
                    self.state.target.load_generation += 1;
                    WriteOutcome::ReportedBytes(1)
                }
                _ => WriteOutcome::ReportedBytes(1),
            }
        }
    }

    fn fixture() -> (PassingTransaction, Fixture) {
        let image_digest = [0x5a; 32];
        (
            PassingTransaction {
                supported_digest: image_digest,
            },
            Fixture {
                state: Observation {
                    image_digest,
                    x86: true,
                    editor: true,
                    safe_to_edit: true,
                    target: PlayerTarget {
                        process_id: NonZeroU32::new(220).unwrap(),
                        process_creation_ticks: 10,
                        career_id: 20,
                        load_generation: 30,
                        player_uid: NonZeroU32::new(110).unwrap(),
                        player_incarnation: 40,
                    },
                    kind: CandidateKind::Player,
                    revision: 50,
                    passing: Passing::new(16).unwrap(),
                },
                unrelated_player: Passing::new(9).unwrap(),
                reads: 0,
                writes: 0,
                fault: Fault::None,
            },
        )
    }

    #[test]
    fn preview_requires_consent_a_change_and_a_valid_rating() {
        let (_, fixture) = fixture();
        assert_eq!(
            fixture.preview().confirm(false),
            Err(Rejection::ConsentRequired)
        );
        let mut no_change = fixture.preview();
        no_change.new = no_change.old;
        assert_eq!(no_change.confirm(true), Err(Rejection::NoChange));
        assert_eq!(Passing::new(0), Err(Rejection::OutOfRange));
        assert_eq!(Passing::new(21), Err(Rejection::OutOfRange));
        assert_eq!(fixture.writes, 0);
    }

    #[test]
    fn apply_and_confirmed_compensation_verify_each_write() {
        let (transaction, mut fixture) = fixture();
        let confirmed = fixture.preview().confirm(true).unwrap();
        let applied = transaction.apply(&mut fixture, confirmed).unwrap();
        assert_eq!(fixture.state.passing, Passing(17));
        assert_eq!((fixture.reads, fixture.writes), (2, 1));
        assert_eq!(fixture.unrelated_player, Passing(9));
        let inverse = applied.compensation_preview().confirm(true).unwrap();
        transaction.apply(&mut fixture, inverse).unwrap();
        assert_eq!(fixture.state.passing, Passing(16));
        assert_eq!((fixture.reads, fixture.writes), (4, 2));
        assert_eq!(fixture.unrelated_player, Passing(9));
    }

    #[test]
    fn wrong_build_public_mode_and_game_activity_reject_before_writing() {
        let (transaction, mut fixture) = fixture();
        fixture.state.image_digest[0] ^= 1;
        let confirmed = fixture.preview().confirm(true).unwrap();
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::UnsupportedBuild))
        );
        fixture.state.image_digest = transaction.supported_digest;
        fixture.state.x86 = false;
        let confirmed = fixture.preview().confirm(true).unwrap();
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::UnsupportedBuild))
        );
        fixture.state.x86 = true;
        fixture.state.editor = false;
        let confirmed = fixture.preview().confirm(true).unwrap();
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::ReadOnly))
        );
        fixture.state.editor = true;
        fixture.state.safe_to_edit = false;
        let confirmed = fixture.preview().confirm(true).unwrap();
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::UnsafeState))
        );
        assert_eq!(fixture.writes, 0);
    }

    #[test]
    fn recycled_process_reloaded_career_and_replaced_player_reject() {
        let change_target: [fn(&mut PlayerTarget); 5] = [
            |target| target.process_creation_ticks += 1,
            |target| target.career_id += 1,
            |target| target.load_generation += 1,
            |target| target.player_uid = NonZeroU32::new(111).unwrap(),
            |target| target.player_incarnation += 1,
        ];
        for change in change_target {
            let (transaction, mut fixture) = fixture();
            let confirmed = fixture.preview().confirm(true).unwrap();
            change(&mut fixture.state.target);
            assert_eq!(
                transaction.apply(&mut fixture, confirmed),
                Err(ApplyError::Rejected(Rejection::StaleTarget))
            );
            assert_eq!(fixture.writes, 0);
        }
    }

    #[test]
    fn player_staff_rejects_an_ordinary_player_edit() {
        let (transaction, mut fixture) = fixture();
        let confirmed = fixture.preview().confirm(true).unwrap();
        fixture.state.kind = CandidateKind::PlayerStaff;
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::UnsupportedClass))
        );
        assert_eq!(fixture.writes, 0);
    }

    #[test]
    fn stale_revision_expected_value_and_final_guard_prevent_writes() {
        let (transaction, mut fixture) = fixture();
        let confirmed = fixture.preview().confirm(true).unwrap();
        fixture.state.revision += 1;
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::StaleValue))
        );
        let confirmed = fixture.preview().confirm(true).unwrap();
        fixture.state.passing = Passing(15);
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::StaleValue))
        );
        fixture.fault = Fault::ChangeBeforeWrite;
        let confirmed = fixture.preview().confirm(true).unwrap();
        assert_eq!(
            transaction.apply(&mut fixture, confirmed),
            Err(ApplyError::Rejected(Rejection::StaleValue))
        );
        assert_eq!(fixture.writes, 0);
    }

    #[test]
    fn ambiguous_writes_report_byte_count_and_independent_readback_once() {
        let cases = [
            (
                Fault::ShortWrite,
                Some(0),
                Readback::Observed {
                    revision: 50,
                    value: Passing(16),
                },
            ),
            (
                Fault::UnknownAfterWrite,
                None,
                Readback::Observed {
                    revision: 51,
                    value: Passing(17),
                },
            ),
            (
                Fault::WrongReadback,
                Some(1),
                Readback::Observed {
                    revision: 50,
                    value: Passing(16),
                },
            ),
            (
                Fault::UnavailableReadback,
                Some(1),
                Readback::Unavailable(Rejection::Unavailable),
            ),
            (
                Fault::SwitchCareerAfterWrite,
                Some(1),
                Readback::Unavailable(Rejection::StaleTarget),
            ),
        ];
        for (fault, bytes_written, readback) in cases {
            let (transaction, mut fixture) = fixture();
            fixture.fault = fault;
            let confirmed = fixture.preview().confirm(true).unwrap();
            assert_eq!(
                transaction.apply(&mut fixture, confirmed),
                Err(ApplyError::Unverified {
                    bytes_written,
                    readback
                })
            );
            assert_eq!((fixture.reads, fixture.writes), (2, 1));
            assert_eq!(fixture.unrelated_player, Passing(9));
        }
    }

    #[test]
    fn compensation_rejects_a_later_snapshot_even_when_the_value_matches() {
        let (transaction, mut fixture) = fixture();
        let confirmed = fixture.preview().confirm(true).unwrap();
        let applied = transaction.apply(&mut fixture, confirmed).unwrap();
        let inverse = applied.compensation_preview().confirm(true).unwrap();
        fixture.state.revision += 1;
        assert_eq!(
            transaction.apply(&mut fixture, inverse),
            Err(ApplyError::Rejected(Rejection::StaleValue))
        );
        assert_eq!(fixture.state.passing, Passing(17));
        assert_eq!(fixture.writes, 1);
    }
}
