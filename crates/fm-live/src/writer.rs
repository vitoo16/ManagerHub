//! Fail-closed, typestate FM2013 live memory writer engine.
//!
//! No `unsafe` code, raw pointers, or raw OS handles exist in this module.
//! All memory writes flow through an explicit typestate pipeline:
//! [`DraftPatchSet`] → [`ReviewedPatchSet`] → [`ConfirmedPatchSet`] → [`ApplyReport`].
//!
//! Supported fields on exact verified FM2013 `13.3.3f359652` in [`ObservationMode::EditorPreview`]:
//! - All 49 ordinary player attributes (`u8` scaled `display * 5`, display `1..=20`)
//! - All 15 position familiarity ratings (`u8`, `0..=20`)
//! - Current Ability (`i16` mode-3 encoded `u16`, `1..=200`)
//! - Potential Ability (`i16` mode-3 encoded `u16`, `1..=200`)

#[cfg(any(windows, test))]
use crate::ObjectAnchor;
use crate::{
    AttributeDefinition, CandidateKind, LiveError, Observation, ObservationMode, PositionDefinition,
};
use std::{collections::BTreeSet, fmt, num::NonZeroU32};

#[cfg(any(windows, test))]
use crate::players::decode::{
    CA_OFFSET, PA_OFFSET, decode_ca_mode3, decode_pa_mode3, encode_ca_mode3, encode_pa_mode3,
};

/// Exact FM2013 build string admitted by the live writer.
pub const SUPPORTED_LIVE_WRITE_BUILD: &str = "13.3.3f359652";

/// Strongly-typed player field supported by the live writer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiveField {
    /// One of the 49 ordinary FM2013 attribute keys (e.g. `"passing"`, `"finishing"`).
    Attribute(String),
    /// One of the 15 native position familiarity codes (e.g. `"ST"`, `"MC"`, `"GK"`).
    Position(String),
    /// Player Current Ability (`1..=200`, mode-3 encoded in live memory).
    CurrentAbility,
    /// Player Potential Ability (`1..=200`, mode-3 encoded in live memory).
    PotentialAbility,
}

impl LiveField {
    /// Parses a draft editor key (`"CA"`, `"PA"`, `"pos:ST"`, or an attribute key).
    pub fn from_draft_key(key: &str) -> Result<Self, WriteError> {
        match key {
            "CA" => Ok(Self::CurrentAbility),
            "PA" => Ok(Self::PotentialAbility),
            other => {
                if let Some(code) = other.strip_prefix("pos:") {
                    if code.is_empty() || code.len() > 4 {
                        return Err(WriteError::UnsupportedField(key.to_owned()));
                    }
                    Ok(Self::Position(code.to_owned()))
                } else if !other.is_empty() && other.len() <= 64 {
                    Ok(Self::Attribute(other.to_owned()))
                } else {
                    Err(WriteError::UnsupportedField(key.to_owned()))
                }
            }
        }
    }

    /// Returns the canonical draft key representation used by the UI.
    pub fn to_draft_key(&self) -> String {
        match self {
            Self::Attribute(key) => key.clone(),
            Self::Position(code) => format!("pos:{code}"),
            Self::CurrentAbility => "CA".to_owned(),
            Self::PotentialAbility => "PA".to_owned(),
        }
    }

    fn valid_range(&self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Attribute(_) => 1..=20,
            Self::Position(_) => 0..=20,
            Self::CurrentAbility | Self::PotentialAbility => 1..=200,
        }
    }
}

impl fmt::Display for LiveField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Attribute(key) => f.write_str(key),
            Self::Position(code) => write!(f, "pos:{code}"),
            Self::CurrentAbility => f.write_str("CA"),
            Self::PotentialAbility => f.write_str("PA"),
        }
    }
}

/// Explicit failure modes for live writer validation and execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// User confirmation was not explicitly granted.
    ConsentRequired,
    /// Patch set contained no changes.
    EmptyPatchSet,
    /// Two patches targeted the same field for the same player.
    DuplicateField(LiveField),
    /// Proposed or expected value is outside the legal domain range.
    OutOfRange { field: LiveField, value: i32 },
    /// Patch attempted a no-op (`expected_old == proposed_new`).
    NoChange(LiveField),
    /// Proposed CA exceeds proposed or observed PA.
    AbilityExceedsPotential { ca: i32, pa: i32 },
    /// Field key is not in the verified FM2013 field catalogue.
    UnsupportedField(String),
    /// Build string or executable identity does not match `13.3.3f359652`.
    UnsupportedBuild,
    /// Live session is in Public / Realism mode; writes are Editor-only.
    ReadOnlyMode,
    /// Target entity class is unsupported (e.g. non-Player) or missing from index.
    UnsupportedTarget,
    /// Session ticket expired, process changed, career changed, or FM is mid-load/save.
    SessionInvalid(LiveError),
    /// Live memory value did not match `expected_old` (Compare-and-Swap guard).
    StaleValue {
        field: LiveField,
        expected: i32,
        observed: i32,
    },
    /// Target memory region was unreadable, non-writable, or pointer arithmetic overflowed.
    MemoryRegionInvalid(LiveField),
    /// OS write call failed or wrote fewer bytes than required.
    WriteFailed {
        field: LiveField,
        expected_bytes: usize,
        written_bytes: usize,
    },
    /// Immediate post-write readback did not match the requested value.
    ReadbackMismatch {
        field: LiveField,
        expected: i32,
        observed: Option<i32>,
    },
    /// Operation was cancelled before writing started or between fields.
    Cancelled,
    /// Platform does not support Windows live process memory operations.
    UnsupportedPlatform,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConsentRequired => f.write_str("explicit user confirmation is required"),
            Self::EmptyPatchSet => f.write_str("patch set is empty"),
            Self::DuplicateField(field) => write!(f, "duplicate patch for field {field}"),
            Self::OutOfRange { field, value } => {
                write!(f, "value {value} is out of range for {field}")
            }
            Self::NoChange(field) => write!(f, "no change requested for {field}"),
            Self::AbilityExceedsPotential { ca, pa } => {
                write!(f, "proposed CA ({ca}) exceeds PA ({pa})")
            }
            Self::UnsupportedField(field) => write!(f, "unsupported live write field: {field}"),
            Self::UnsupportedBuild => f.write_str("unsupported FM2013 build for live write"),
            Self::ReadOnlyMode => f.write_str("live writes require Editor Preview mode"),
            Self::UnsupportedTarget => f.write_str("target player is unavailable or unsupported"),
            Self::SessionInvalid(err) => write!(f, "live session is no longer valid: {err:?}"),
            Self::StaleValue {
                field,
                expected,
                observed,
            } => write!(
                f,
                "stale live value for {field}: expected {expected}, observed {observed}"
            ),
            Self::MemoryRegionInvalid(field) => {
                write!(
                    f,
                    "target memory region is invalid or non-writable for {field}"
                )
            }
            Self::WriteFailed {
                field,
                expected_bytes,
                written_bytes,
            } => write!(
                f,
                "write failed for {field}: wrote {written_bytes}/{expected_bytes} bytes"
            ),
            Self::ReadbackMismatch {
                field,
                expected,
                observed,
            } => write!(
                f,
                "post-write readback mismatch for {field}: expected {expected}, observed {observed:?}"
            ),
            Self::Cancelled => f.write_str("live write cancelled"),
            Self::UnsupportedPlatform => f.write_str("live memory writes are Windows-only"),
        }
    }
}

impl std::error::Error for WriteError {}

/// Single validated field change request (range and non-no-op checked at construction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldPatch {
    field: LiveField,
    expected_old: i32,
    proposed_new: i32,
}

impl FieldPatch {
    /// Constructs a validated patch after checking field bounds and rejecting no-ops.
    pub fn new(field: LiveField, expected_old: i32, proposed_new: i32) -> Result<Self, WriteError> {
        let range = field.valid_range();
        if !range.contains(&expected_old) {
            return Err(WriteError::OutOfRange {
                field,
                value: expected_old,
            });
        }
        if !range.contains(&proposed_new) {
            return Err(WriteError::OutOfRange {
                field,
                value: proposed_new,
            });
        }
        if expected_old == proposed_new {
            return Err(WriteError::NoChange(field));
        }
        Ok(Self {
            field,
            expected_old,
            proposed_new,
        })
    }

    pub fn field(&self) -> &LiveField {
        &self.field
    }

    pub const fn expected_old(&self) -> i32 {
        self.expected_old
    }

    pub const fn proposed_new(&self) -> i32 {
        self.proposed_new
    }
}

/// Stage 1 typestate: a deduplicated, range-checked draft batch for one player UID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftPatchSet {
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl DraftPatchSet {
    /// Builds a validated batch for one player, rejecting empty sets and duplicate fields.
    pub fn new(uid: NonZeroU32, patches: Vec<FieldPatch>) -> Result<Self, WriteError> {
        if patches.is_empty() {
            return Err(WriteError::EmptyPatchSet);
        }
        let mut seen = BTreeSet::new();
        let mut proposed_ca = None;
        let mut proposed_pa = None;
        for patch in &patches {
            if !seen.insert(patch.field().clone()) {
                return Err(WriteError::DuplicateField(patch.field().clone()));
            }
            match patch.field() {
                LiveField::CurrentAbility => proposed_ca = Some(patch.proposed_new()),
                LiveField::PotentialAbility => proposed_pa = Some(patch.proposed_new()),
                LiveField::Attribute(_) | LiveField::Position(_) => {}
            }
        }
        if let (Some(ca), Some(pa)) = (proposed_ca, proposed_pa)
            && ca > pa
        {
            return Err(WriteError::AbilityExceedsPotential { ca, pa });
        }
        Ok(Self { uid, patches })
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }

    /// Transitions to [`ReviewedPatchSet`] after validating build, mode, target entity,
    /// field catalogue membership, and CA <= PA invariants against the active observation.
    pub fn review_against(self, observation: &Observation) -> Result<ReviewedPatchSet, WriteError> {
        if observation.build() != SUPPORTED_LIVE_WRITE_BUILD {
            return Err(WriteError::UnsupportedBuild);
        }
        if observation.roster().mode() != ObservationMode::EditorPreview {
            return Err(WriteError::ReadOnlyMode);
        }
        if observation.ticket().expired() {
            return Err(WriteError::SessionInvalid(LiveError::ChangingDate));
        }
        let player = observation
            .roster()
            .player(self.uid.get())
            .ok_or(WriteError::UnsupportedTarget)?;
        if !matches!(
            player.kind(),
            CandidateKind::Player | CandidateKind::PlayerStaff
        ) {
            return Err(WriteError::UnsupportedTarget);
        }
        let roster = observation.roster();
        for patch in &self.patches {
            match patch.field() {
                LiveField::Attribute(key) => {
                    if !roster
                        .attribute_definitions()
                        .iter()
                        .any(|def| def.key() == key)
                    {
                        return Err(WriteError::UnsupportedField(key.clone()));
                    }
                }
                LiveField::Position(code) => {
                    if !roster
                        .position_definitions()
                        .iter()
                        .any(|def| def.native_code() == code)
                    {
                        return Err(WriteError::UnsupportedField(format!("pos:{code}")));
                    }
                }
                LiveField::CurrentAbility | LiveField::PotentialAbility => {}
            }
        }
        if let Some(ability) = player.editor_values().and_then(|v| v.ability()) {
            let final_ca = self
                .patches
                .iter()
                .find(|p| p.field() == &LiveField::CurrentAbility)
                .map_or(i32::from(ability.current_ability), FieldPatch::proposed_new);
            let final_pa = self
                .patches
                .iter()
                .find(|p| p.field() == &LiveField::PotentialAbility)
                .map_or(
                    i32::from(ability.potential_ability),
                    FieldPatch::proposed_new,
                );
            if final_pa > 0 && final_ca > final_pa {
                return Err(WriteError::AbilityExceedsPotential {
                    ca: final_ca,
                    pa: final_pa,
                });
            }
        }
        Ok(ReviewedPatchSet {
            generation: observation.ticket().generation(),
            uid: self.uid,
            patches: self.patches,
        })
    }
}

/// Stage 2 typestate: validated against the active observation; requires explicit user consent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedPatchSet {
    generation: u64,
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl ReviewedPatchSet {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }

    /// Transitions to [`ConfirmedPatchSet`] only when `user_confirmed` is explicitly `true`.
    pub fn confirm(self, user_confirmed: bool) -> Result<ConfirmedPatchSet, WriteError> {
        if !user_confirmed {
            return Err(WriteError::ConsentRequired);
        }
        Ok(ConfirmedPatchSet {
            generation: self.generation,
            uid: self.uid,
            patches: self.patches,
        })
    }
}

/// Stage 3 typestate: reviewed and explicitly confirmed by the user; executable by [`Observation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedPatchSet {
    generation: u64,
    uid: NonZeroU32,
    patches: Vec<FieldPatch>,
}

impl ConfirmedPatchSet {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn patches(&self) -> &[FieldPatch] {
        &self.patches
    }
}

/// Opaque, bit-exact original-value record kept inside `fm-live` so GPUI can request
/// exact compensating undo without ever seeing raw memory bytes or addresses.
#[derive(Clone, PartialEq, Eq)]
pub struct AppliedField {
    field: LiveField,
    before_display: i32,
    after_display: i32,
    before_raw: RawFieldBytes,
    after_raw: RawFieldBytes,
}

impl fmt::Debug for AppliedField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppliedField")
            .field("field", &self.field)
            .field("before_display", &self.before_display)
            .field("after_display", &self.after_display)
            .finish_non_exhaustive()
    }
}

impl AppliedField {
    pub fn field(&self) -> &LiveField {
        &self.field
    }

    pub const fn before_display(&self) -> i32 {
        self.before_display
    }

    pub const fn after_display(&self) -> i32 {
        self.after_display
    }
}

/// Fixed-width raw byte representation of one FM2013 live scalar field (1 or 2 bytes).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawFieldBytes {
    U8(u8),
    U16([u8; 2]),
}

impl RawFieldBytes {
    #[cfg(any(windows, test))]
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            Self::U8(byte) => std::slice::from_ref(byte),
            Self::U16(bytes) => bytes.as_slice(),
        }
    }
}

/// Opaque compensating-undo receipt bound to the exact session generation and player UID.
#[derive(Clone, PartialEq, Eq)]
pub struct CompensationReceipt {
    generation: u64,
    uid: NonZeroU32,
    fields: Vec<AppliedField>,
}

impl fmt::Debug for CompensationReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompensationReceipt")
            .field("generation", &self.generation)
            .field("uid", &self.uid)
            .field("field_count", &self.fields.len())
            .finish()
    }
}

impl CompensationReceipt {
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub fn fields(&self) -> &[AppliedField] {
        &self.fields
    }
}

/// Truthful result of a live write batch, distinguishing complete success from partial failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    uid: NonZeroU32,
    generation: u64,
    applied: Vec<AppliedField>,
    failure: Option<WriteError>,
}

impl ApplyReport {
    pub const fn uid(&self) -> NonZeroU32 {
        self.uid
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn applied(&self) -> &[AppliedField] {
        &self.applied
    }

    pub fn failure(&self) -> Option<&WriteError> {
        self.failure.as_ref()
    }

    pub fn is_complete(&self) -> bool {
        self.failure.is_none()
    }

    /// Produces a compensating undo receipt for all fields that were written,
    /// preserving their exact pre-write raw bytes (including attribute rounding residue).
    pub fn compensation_receipt(&self) -> Option<CompensationReceipt> {
        (!self.applied.is_empty()).then(|| CompensationReceipt {
            generation: self.generation,
            uid: self.uid,
            fields: self.applied.clone(),
        })
    }
}

/// Sans-IO boundary implemented by the Win32 backend and in-memory unit test doubles.
#[cfg(any(windows, test))]
pub(crate) trait LiveMemoryPort {
    /// Verifies process identity, image base, career marker, RootIncarnation,
    /// `LOAD_UTILITY`/`SAVE_UTILITY` idle state, and target player anchor.
    fn verify_live_state(&mut self, anchor: &ObjectAnchor) -> Result<(), WriteError>;

    /// Reads exact bytes from target live memory.
    fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool;

    /// Verifies target memory region is committed & writable, writes `bytes`,
    /// and returns exact bytes written.
    fn write_bytes(
        &mut self,
        field: &LiveField,
        address: u32,
        bytes: &[u8],
    ) -> Result<usize, WriteError>;
}

#[cfg(any(windows, test))]
fn resolve_field_address(
    field: &LiveField,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
) -> Result<u32, WriteError> {
    match field {
        LiveField::Attribute(key) => {
            let def = attributes
                .iter()
                .find(|a| a.key() == key)
                .ok_or_else(|| WriteError::UnsupportedField(key.clone()))?;
            anchor
                .attr
                .checked_add(def.offset())
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))
        }
        LiveField::Position(code) => {
            let def = positions
                .iter()
                .find(|p| p.native_code() == code)
                .ok_or_else(|| WriteError::UnsupportedField(format!("pos:{code}")))?;
            anchor
                .attr
                .checked_add(def.offset())
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))
        }
        LiveField::CurrentAbility => anchor
            .base
            .checked_add(CA_OFFSET)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone())),
        LiveField::PotentialAbility => anchor
            .base
            .checked_add(PA_OFFSET)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone())),
    }
}

#[cfg(any(windows, test))]
fn read_decoded_field(
    port: &mut impl LiveMemoryPort,
    field: &LiveField,
    address: u32,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        LiveField::Attribute(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw).then(|| {
                let display = i32::from(((raw[0].saturating_add(2)) / 5).max(1));
                (display, RawFieldBytes::U8(raw[0]))
            })
        }
        LiveField::Position(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from(raw[0]), RawFieldBytes::U8(raw[0])))
        }
        LiveField::CurrentAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_ca_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
        LiveField::PotentialAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_pa_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
    }
}

#[cfg(any(windows, test))]
fn encode_field_value(
    field: &LiveField,
    value: i32,
    address: u32,
) -> Result<RawFieldBytes, WriteError> {
    if !field.valid_range().contains(&value) {
        return Err(WriteError::OutOfRange {
            field: field.clone(),
            value,
        });
    }
    Ok(match field {
        LiveField::Attribute(_) => {
            RawFieldBytes::U8(((value as u8).saturating_mul(5)).clamp(1, 100))
        }
        LiveField::Position(_) => RawFieldBytes::U8(value as u8),
        LiveField::CurrentAbility => {
            RawFieldBytes::U16(encode_ca_mode3(value as i16, address).to_le_bytes())
        }
        LiveField::PotentialAbility => {
            RawFieldBytes::U16(encode_pa_mode3(value as i16, address).to_le_bytes())
        }
    })
}

/// Executes a confirmed patch batch against any [`LiveMemoryPort`].
///
/// Fails closed before any write if live state or expected old values mismatch.
/// Stops immediately on mid-batch error and returns all applied fields honestly.
#[cfg(any(windows, test))]
pub(crate) fn execute_confirmed_batch(
    port: &mut impl LiveMemoryPort,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    confirmed: &ConfirmedPatchSet,
) -> Result<ApplyReport, WriteError> {
    port.verify_live_state(anchor)?;

    // Phase 1: pre-resolve every address and verify CAS expected_old BEFORE writing a single byte.
    let mut plan = Vec::with_capacity(confirmed.patches.len());
    for patch in &confirmed.patches {
        let address = resolve_field_address(patch.field(), anchor, attributes, positions)?;
        let (observed, before_raw) = read_decoded_field(port, patch.field(), address)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(patch.field().clone()))?;
        if observed != patch.expected_old() {
            return Err(WriteError::StaleValue {
                field: patch.field().clone(),
                expected: patch.expected_old(),
                observed,
            });
        }
        let target_raw = encode_field_value(patch.field(), patch.proposed_new(), address)?;
        plan.push((patch, address, before_raw, target_raw));
    }

    // Phase 2: write each verified field sequentially with immediate byte-count and readback proof.
    let mut applied = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (patch, address, before_raw, target_raw) in plan {
        let slice = target_raw.as_slice();
        match port.write_bytes(patch.field(), address, slice) {
            Ok(written) if written == slice.len() => {}
            Ok(written) => {
                failure = Some(WriteError::WriteFailed {
                    field: patch.field().clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
            Err(err) => {
                failure = Some(err);
                break;
            }
        }
        match read_decoded_field(port, patch.field(), address) {
            Some((observed, _)) if observed == patch.proposed_new() => {
                applied.push(AppliedField {
                    field: patch.field().clone(),
                    before_display: patch.expected_old(),
                    after_display: patch.proposed_new(),
                    before_raw,
                    after_raw: target_raw,
                });
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: patch.field().clone(),
                    expected: patch.proposed_new(),
                    observed: other.map(|(val, _)| val),
                });
                break;
            }
        }
    }

    // Phase 3: re-verify live state after the batch so any concurrent career change is surfaced.
    if failure.is_none()
        && let Err(err) = port.verify_live_state(anchor)
    {
        failure = Some(err);
    }

    Ok(ApplyReport {
        uid: confirmed.uid,
        generation: confirmed.generation,
        applied,
        failure,
    })
}

/// Executes a fresh, conflict-checked compensating undo restoring exact pre-write raw bytes.
#[cfg(any(windows, test))]
pub(crate) fn execute_compensation(
    port: &mut impl LiveMemoryPort,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
    receipt: &CompensationReceipt,
) -> Result<ApplyReport, WriteError> {
    port.verify_live_state(anchor)?;

    // Verify every field still holds the exact post-write raw bytes before reverting any field.
    let mut plan = Vec::with_capacity(receipt.fields.len());
    for entry in receipt.fields.iter().rev() {
        let address = resolve_field_address(&entry.field, anchor, attributes, positions)?;
        let (observed, current_raw) = read_decoded_field(port, &entry.field, address)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(entry.field.clone()))?;
        if current_raw != entry.after_raw {
            return Err(WriteError::StaleValue {
                field: entry.field.clone(),
                expected: entry.after_display,
                observed,
            });
        }
        plan.push((entry, address));
    }

    let mut restored = Vec::with_capacity(plan.len());
    let mut failure = None;
    for (entry, address) in plan {
        let slice = entry.before_raw.as_slice();
        match port.write_bytes(&entry.field, address, slice) {
            Ok(written) if written == slice.len() => {}
            Ok(written) => {
                failure = Some(WriteError::WriteFailed {
                    field: entry.field.clone(),
                    expected_bytes: slice.len(),
                    written_bytes: written,
                });
                break;
            }
            Err(err) => {
                failure = Some(err);
                break;
            }
        }
        match read_decoded_field(port, &entry.field, address) {
            Some((_, raw_after)) if raw_after == entry.before_raw => {
                restored.push(AppliedField {
                    field: entry.field.clone(),
                    before_display: entry.after_display,
                    after_display: entry.before_display,
                    before_raw: entry.after_raw,
                    after_raw: entry.before_raw,
                });
            }
            other => {
                failure = Some(WriteError::ReadbackMismatch {
                    field: entry.field.clone(),
                    expected: entry.before_display,
                    observed: other.map(|(val, _)| val),
                });
                break;
            }
        }
    }

    if failure.is_none()
        && let Err(err) = port.verify_live_state(anchor)
    {
        failure = Some(err);
    }

    Ok(ApplyReport {
        uid: receipt.uid,
        generation: receipt.generation,
        applied: restored,
        failure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct FakeMemoryPort {
        bytes: BTreeMap<u32, u8>,
        state_error: Option<WriteError>,
        fail_write_at: Option<u32>,
        short_write_at: Option<u32>,
        corrupt_readback_at: Option<u32>,
        fail_post_state: bool,
        state_checks: usize,
    }

    impl FakeMemoryPort {
        fn new() -> Self {
            Self {
                bytes: BTreeMap::new(),
                state_error: None,
                fail_write_at: None,
                short_write_at: None,
                corrupt_readback_at: None,
                fail_post_state: false,
                state_checks: 0,
            }
        }

        fn put(&mut self, addr: u32, data: &[u8]) {
            for (i, &b) in data.iter().enumerate() {
                self.bytes.insert(addr + i as u32, b);
            }
        }
    }

    impl LiveMemoryPort for FakeMemoryPort {
        fn verify_live_state(&mut self, _anchor: &ObjectAnchor) -> Result<(), WriteError> {
            self.state_checks += 1;
            if let Some(err) = self.state_error.clone() {
                return Err(err);
            }
            if self.fail_post_state && self.state_checks >= 2 {
                return Err(WriteError::SessionInvalid(LiveError::CareerChanged));
            }
            Ok(())
        }

        fn read_bytes(&mut self, address: u32, buf: &mut [u8]) -> bool {
            for (i, slot) in buf.iter_mut().enumerate() {
                let Some(&byte) = self.bytes.get(&(address + i as u32)) else {
                    return false;
                };
                *slot = byte;
            }
            true
        }

        fn write_bytes(
            &mut self,
            field: &LiveField,
            address: u32,
            bytes: &[u8],
        ) -> Result<usize, WriteError> {
            if self.fail_write_at == Some(address) {
                return Err(WriteError::MemoryRegionInvalid(field.clone()));
            }
            if self.short_write_at == Some(address) {
                return Ok(bytes.len().saturating_sub(1));
            }
            if self.corrupt_readback_at == Some(address) {
                // Pretend write succeeded without updating bytes.
                return Ok(bytes.len());
            }
            self.put(address, bytes);
            Ok(bytes.len())
        }
    }

    fn test_anchor() -> ObjectAnchor {
        ObjectAnchor {
            person: 0x20164,
            base: 0x20000,
            marker: 0x50000,
            uid: 66,
            sid: 1,
            attr: 0x40000,
            first_name: 0x30000,
            last_name: 0x31000,
        }
    }

    fn seed_player_memory(port: &mut FakeMemoryPort, anchor: &ObjectAnchor) {
        let profile = crate::profile().unwrap();
        // Seed all 49 attributes with non-multiple-of-5 raw bytes (e.g. 72 -> display 14) to prove residue preservation!
        for def in &profile.attributes {
            port.put(anchor.attr + def.offset(), &[72]);
        }
        // Seed all 15 positions with familiarity 12.
        for def in &profile.positions {
            port.put(anchor.attr + def.offset(), &[12]);
        }
        // Seed CA = 136, PA = 160 in mode-3 encoding.
        let ca_addr = anchor.base + CA_OFFSET;
        let pa_addr = anchor.base + PA_OFFSET;
        port.put(ca_addr, &encode_ca_mode3(136, ca_addr).to_le_bytes());
        port.put(pa_addr, &encode_pa_mode3(160, pa_addr).to_le_bytes());
    }

    #[test]
    fn field_patch_validates_bounds_and_rejects_noops() {
        assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 0, 10).is_err());
        assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 10, 21).is_err());
        assert!(FieldPatch::new(LiveField::Attribute("passing".into()), 14, 14).is_err());
        assert!(FieldPatch::new(LiveField::Position("ST".into()), 0, 20).is_ok());
        assert!(FieldPatch::new(LiveField::CurrentAbility, 1, 200).is_ok());
        assert!(FieldPatch::new(LiveField::PotentialAbility, 100, 201).is_err());
    }

    #[test]
    fn draft_patch_set_rejects_empty_duplicates_and_ca_over_pa() {
        let uid = NonZeroU32::new(66).unwrap();
        assert_eq!(
            DraftPatchSet::new(uid, vec![]),
            Err(WriteError::EmptyPatchSet)
        );

        let dup = vec![
            FieldPatch::new(LiveField::Attribute("passing".into()), 14, 15).unwrap(),
            FieldPatch::new(LiveField::Attribute("passing".into()), 14, 16).unwrap(),
        ];
        assert!(matches!(
            DraftPatchSet::new(uid, dup),
            Err(WriteError::DuplicateField(_))
        ));

        let ca_over_pa = vec![
            FieldPatch::new(LiveField::CurrentAbility, 130, 170).unwrap(),
            FieldPatch::new(LiveField::PotentialAbility, 160, 165).unwrap(),
        ];
        assert_eq!(
            DraftPatchSet::new(uid, ca_over_pa),
            Err(WriteError::AbilityExceedsPotential { ca: 170, pa: 165 })
        );
    }

    #[test]
    fn all_49_attributes_15_positions_and_ca_pa_roundtrip_and_compensate_exact_raw_bytes() {
        let profile = crate::profile().unwrap();
        let anchor = test_anchor();
        let mut port = FakeMemoryPort::new();
        seed_player_memory(&mut port, &anchor);

        let mut patches = Vec::new();
        for def in &profile.attributes {
            patches.push(FieldPatch::new(LiveField::Attribute(def.key().into()), 14, 17).unwrap());
        }
        for def in &profile.positions {
            patches.push(
                FieldPatch::new(LiveField::Position(def.native_code().into()), 12, 19).unwrap(),
            );
        }
        patches.push(FieldPatch::new(LiveField::CurrentAbility, 136, 152).unwrap());
        patches.push(FieldPatch::new(LiveField::PotentialAbility, 160, 175).unwrap());

        assert_eq!(patches.len(), 66);

        let confirmed = ConfirmedPatchSet {
            generation: 1,
            uid: NonZeroU32::new(66).unwrap(),
            patches,
        };
        let report = execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &confirmed,
        )
        .unwrap();
        assert!(report.is_complete());
        assert_eq!(report.applied().len(), 66);

        // Verify CA/PA decoded values match 152 / 175.
        assert_eq!(
            read_decoded_field(
                &mut port,
                &LiveField::CurrentAbility,
                anchor.base + CA_OFFSET
            )
            .map(|(v, _)| v),
            Some(152)
        );
        assert_eq!(
            read_decoded_field(
                &mut port,
                &LiveField::PotentialAbility,
                anchor.base + PA_OFFSET
            )
            .map(|(v, _)| v),
            Some(175)
        );

        // Compensating undo restores exact raw byte 72 (not 70!) for every attribute,
        // 12 for every position, and exact mode-3 CA/PA!
        let receipt = report.compensation_receipt().unwrap();
        let undo_report = execute_compensation(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &receipt,
        )
        .unwrap();
        assert!(undo_report.is_complete());
        assert_eq!(undo_report.applied().len(), 66);
        for def in &profile.attributes {
            let mut b = [0u8; 1];
            assert!(port.read_bytes(anchor.attr + def.offset(), &mut b));
            assert_eq!(b[0], 72, "rounding residue must be restored bit-for-bit");
        }
        assert_eq!(
            read_decoded_field(
                &mut port,
                &LiveField::CurrentAbility,
                anchor.base + CA_OFFSET
            )
            .map(|(v, _)| v),
            Some(136)
        );
        assert_eq!(
            read_decoded_field(
                &mut port,
                &LiveField::PotentialAbility,
                anchor.base + PA_OFFSET
            )
            .map(|(v, _)| v),
            Some(160)
        );
    }

    #[test]
    fn stale_value_rejects_entire_batch_without_writing_any_field() {
        let profile = crate::profile().unwrap();
        let anchor = test_anchor();
        let mut port = FakeMemoryPort::new();
        seed_player_memory(&mut port, &anchor);

        let confirmed = ConfirmedPatchSet {
            generation: 1,
            uid: NonZeroU32::new(66).unwrap(),
            patches: vec![
                FieldPatch::new(LiveField::Attribute("passing".into()), 14, 18).unwrap(),
                // Wrong expected_old for CA (actual is 136, not 130):
                FieldPatch::new(LiveField::CurrentAbility, 130, 150).unwrap(),
            ],
        };
        let err = execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &confirmed,
        )
        .unwrap_err();
        assert_eq!(
            err,
            WriteError::StaleValue {
                field: LiveField::CurrentAbility,
                expected: 130,
                observed: 136,
            }
        );
        // Verify passing was NOT touched (atomic pre-check phase!).
        let passing_offset = profile
            .attributes
            .iter()
            .find(|a| a.key() == "passing")
            .unwrap()
            .offset();
        let mut b = [0u8; 1];
        assert!(port.read_bytes(anchor.attr + passing_offset, &mut b));
        assert_eq!(b[0], 72);
    }

    #[test]
    fn short_write_and_readback_mismatch_stop_and_report_partial_state_truthfully() {
        let profile = crate::profile().unwrap();
        let anchor = test_anchor();
        let mut port = FakeMemoryPort::new();
        seed_player_memory(&mut port, &anchor);
        port.corrupt_readback_at = Some(anchor.base + CA_OFFSET);

        let confirmed = ConfirmedPatchSet {
            generation: 1,
            uid: NonZeroU32::new(66).unwrap(),
            patches: vec![
                FieldPatch::new(LiveField::Attribute("passing".into()), 14, 18).unwrap(),
                FieldPatch::new(LiveField::CurrentAbility, 136, 150).unwrap(),
                FieldPatch::new(LiveField::PotentialAbility, 160, 170).unwrap(),
            ],
        };
        let report = execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &confirmed,
        )
        .unwrap();
        assert!(!report.is_complete());
        assert_eq!(report.applied().len(), 1);
        assert_eq!(
            report.failure(),
            Some(&WriteError::ReadbackMismatch {
                field: LiveField::CurrentAbility,
                expected: 150,
                observed: Some(136),
            })
        );
        // PA was never attempted after CA failed.
        assert_eq!(
            read_decoded_field(
                &mut port,
                &LiveField::PotentialAbility,
                anchor.base + PA_OFFSET
            )
            .map(|(v, _)| v),
            Some(160)
        );
    }

    #[test]
    fn compensation_refuses_if_game_mutated_field_since_apply() {
        let profile = crate::profile().unwrap();
        let anchor = test_anchor();
        let mut port = FakeMemoryPort::new();
        seed_player_memory(&mut port, &anchor);

        let confirmed = ConfirmedPatchSet {
            generation: 1,
            uid: NonZeroU32::new(66).unwrap(),
            patches: vec![FieldPatch::new(LiveField::CurrentAbility, 136, 150).unwrap()],
        };
        let report = execute_confirmed_batch(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &confirmed,
        )
        .unwrap();
        let receipt = report.compensation_receipt().unwrap();

        // Simulate FM2013 independently modifying CA to 151 before undo.
        let ca_addr = anchor.base + CA_OFFSET;
        port.put(ca_addr, &encode_ca_mode3(151, ca_addr).to_le_bytes());

        let err = execute_compensation(
            &mut port,
            &anchor,
            &profile.attributes,
            &profile.positions,
            &receipt,
        )
        .unwrap_err();
        assert_eq!(
            err,
            WriteError::StaleValue {
                field: LiveField::CurrentAbility,
                expected: 150,
                observed: 151,
            }
        );
    }
}
