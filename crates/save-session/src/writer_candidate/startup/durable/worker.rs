//! Asynchronous lifecycle for the disposable catalogue; never a desktop command.
//! The worker owns reviews and disk authority. Reports contain only observed states.
use super::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel},
    },
    thread::{self, JoinHandle},
};

static NEXT_SCAN: AtomicU64 = AtomicU64::new(1);

/// Process-local, non-repeating scan/row identity. Not serialized or user consent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReviewId {
    generation: u64,
    row: usize,
}

/// Strip disk names and internal error details at the reporting boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocked {
    UnknownEntry,
    MissingLock,
    MissingRegistration,
    MissingTransaction,
    RegistrationMismatch,
    UnreviewedArtifacts,
    Invalid(SessionError),
}

impl From<Block> for Blocked {
    fn from(block: Block) -> Self {
        match block {
            Block::UnknownEntry => Self::UnknownEntry,
            Block::MissingLock => Self::MissingLock,
            Block::MissingRegistration => Self::MissingRegistration,
            Block::MissingTransaction => Self::MissingTransaction,
            Block::RegistrationMismatch => Self::RegistrationMismatch,
            Block::UnreviewedArtifacts(_) => Self::UnreviewedArtifacts,
            Block::Invalid(error) => Self::Invalid(error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Observation {
    state: std::result::Result<Recovery, Blocked>,
    review: Option<ReviewId>,
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Scanned(std::result::Result<Vec<Observation>, Blocked>),
    Restored(std::result::Result<Recovery, Blocked>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Scan,
    Restore,
}

struct Flight {
    kind: Kind,
    cancel: Arc<AtomicBool>,
}

enum Command {
    Scan(u64, Arc<AtomicBool>),
    ConfirmRestore(ReviewId, Arc<AtomicBool>),
}

/// Keep borrowed disk reviews entirely on the worker thread. Only recoverable
/// entries retain authority; blocked/observational rows release their handles.
struct Reviews<'a> {
    generation: u64,
    cancelled: Arc<AtomicBool>,
    eligible: Vec<Option<CatalogueReview<'a>>>,
}

impl<'a> Reviews<'a> {
    fn scan(
        catalogue: &'a Catalogue,
        generation: u64,
        cancelled: Arc<AtomicBool>,
    ) -> Reviewed<(Self, Vec<Observation>)> {
        let entries = catalogue.scan(&cancelled)?;
        check_cancel(&cancelled)?;
        let mut eligible = Vec::with_capacity(entries.len());
        let mut observations = Vec::with_capacity(entries.len());
        for (row, entry) in entries.into_iter().enumerate() {
            match entry.result {
                Ok(review) => {
                    let state = review.state();
                    let recoverable = matches!(
                        state,
                        Recovery::ReplacementBytesMatch | Recovery::RestoreAvailable
                    );
                    observations.push(Observation {
                        state: Ok(state),
                        review: recoverable.then_some(ReviewId { generation, row }),
                    });
                    eligible.push(recoverable.then_some(review));
                }
                Err(block) => {
                    observations.push(Observation {
                        state: Err(block.into()),
                        review: None,
                    });
                    eligible.push(None);
                }
            }
        }
        Ok((
            Self {
                generation,
                cancelled,
                eligible,
            },
            observations,
        ))
    }

    fn restore(self, id: ReviewId, cancel: &AtomicBool) -> Reviewed<Recovery> {
        if id.generation != self.generation || self.cancelled.load(Ordering::Acquire) {
            return Err(SessionError::StalePreview.into());
        }
        let review = self
            .eligible
            .into_iter()
            .nth(id.row)
            .flatten()
            .ok_or(SessionError::StalePreview)?;
        // The existing fresh catalogue/transaction-lock checks and restore
        // kernel own all mutation and post-replacement non-cancellable verification.
        review.restore(cancel).map(|inspection| inspection.state())
    }
}

fn run(catalogue: Catalogue, commands: Receiver<Command>, outcomes: SyncSender<Outcome>) {
    let mut reviews = None;
    while let Ok(command) = commands.recv() {
        let outcome = match command {
            Command::Scan(generation, cancelled) => {
                reviews = None;
                Outcome::Scanned(match Reviews::scan(&catalogue, generation, cancelled) {
                    Ok((new_reviews, report)) => {
                        reviews = Some(new_reviews);
                        Ok(report)
                    }
                    Err(block) => Err(block.into()),
                })
            }
            Command::ConfirmRestore(id, cancel) => {
                // Whatever the result, a confirmation consumes the entire scan.
                Outcome::Restored(
                    reviews
                        .take()
                        .ok_or(Block::Invalid(SessionError::StalePreview))
                        .and_then(|current| current.restore(id, &cancel))
                        .map_err(Blocked::from),
                )
            }
        };
        if outcomes.send(outcome).is_err() {
            break;
        }
    }
}

/// A single native owner, one in-flight request and bounded channels (capacity
/// one). Refresh is explicit, never automatically retried; no work while idle.
struct Worker {
    commands: Option<SyncSender<Command>>,
    outcomes: Option<Receiver<Outcome>>,
    thread: Option<JoinHandle<()>>,
    flight: Option<Flight>,
    current: Vec<ReviewId>,
}

impl Worker {
    /// The caller hands off an already verified fixture capability, not a path.
    fn start(catalogue: Catalogue) -> Result<Self> {
        let (send, commands) = sync_channel(1);
        let (outcomes, receive) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("managerhub-recovery".into())
            .spawn(move || run(catalogue, commands, outcomes))?;
        let mut worker = Self {
            commands: Some(send),
            outcomes: Some(receive),
            thread: Some(thread),
            flight: None,
            current: Vec::new(),
        };
        worker.refresh()?;
        Ok(worker)
    }

    fn submit(
        &mut self,
        kind: Kind,
        command: impl FnOnce(Arc<AtomicBool>) -> Command,
    ) -> Result<()> {
        if self.flight.is_some() {
            return Err(SessionError::Busy);
        }
        self.current.clear();
        let cancel = Arc::new(AtomicBool::new(false));
        let sender = self.commands.as_ref().ok_or(SessionError::Io)?;
        sender
            .try_send(command(cancel.clone()))
            .map_err(|error| match error {
                TrySendError::Full(_) => SessionError::Busy,
                TrySendError::Disconnected(_) => SessionError::Io,
            })?;
        self.flight = Some(Flight { kind, cancel });
        Ok(())
    }

    fn refresh(&mut self) -> Result<()> {
        if self.flight.is_some() {
            return Err(SessionError::Busy);
        }
        let generation = NEXT_SCAN
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| SessionError::IdExhausted)?;
        self.submit(Kind::Scan, |cancel| Command::Scan(generation, cancel))
    }

    fn confirm_restore(&mut self, id: ReviewId) -> Result<()> {
        if self.flight.is_some() {
            return Err(SessionError::Busy);
        }
        if !self.current.contains(&id) {
            return Err(SessionError::StalePreview);
        }
        self.submit(Kind::Restore, |cancel| Command::ConfirmRestore(id, cancel))
    }

    fn cancel(&self) -> bool {
        if let Some(flight) = &self.flight {
            flight.cancel.store(true, Ordering::Release);
            true
        } else {
            false
        }
    }

    /// Publish only once, from the current flight. A late cancel invalidates even
    /// a completed scan, but must not conceal a completed verified restoration.
    fn accept(&mut self, outcome: Outcome) -> Result<Outcome> {
        let flight = self.flight.take().ok_or(SessionError::Io)?;
        self.current.clear();
        match (&outcome, flight.kind) {
            (Outcome::Scanned(_), Kind::Scan) if flight.cancel.load(Ordering::Acquire) => {
                return Ok(Outcome::Scanned(Err(Blocked::Invalid(
                    SessionError::Cancelled,
                ))));
            }
            (Outcome::Scanned(Ok(report)), Kind::Scan) => {
                self.current
                    .extend(report.iter().filter_map(|entry| entry.review));
            }
            (Outcome::Scanned(Err(_)), Kind::Scan) | (Outcome::Restored(_), Kind::Restore) => (),
            _ => return Err(SessionError::Io),
        }
        Ok(outcome)
    }

    /// Does not wait for disk I/O or acquire the catalogue/transaction locks.
    fn poll(&mut self) -> Result<Option<Outcome>> {
        if self.flight.is_none() {
            return Ok(None);
        }
        match self.outcomes.as_ref().ok_or(SessionError::Io)?.try_recv() {
            Ok(outcome) => self.accept(outcome).map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                self.flight = None;
                self.current.clear();
                Err(SessionError::Io)
            }
        }
    }

    /// Nonblocking shutdown request; a pending restore outcome must be collected
    /// before ordinary shutdown. A UI owner would poll finished before dropping.
    fn request_shutdown(&mut self) -> Result<()> {
        if self
            .flight
            .as_ref()
            .is_some_and(|flight| flight.kind == Kind::Restore)
        {
            return Err(SessionError::Busy);
        }
        self.disconnect();
        Ok(())
    }

    fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    fn disconnect(&mut self) {
        self.cancel();
        self.current.clear();
        self.flight = None;
        self.commands.take();
        self.outcomes.take();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.disconnect();
        // Retain the join handle and never detach an I/O or restore job. Drop is
        // the blocking fallback (only after finished/on a shutdown worker); a
        // filesystem's blocking syscall cannot be cancelled synchronously.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
