//! Source-bound Live Club workflows (MH-07/10/11/13/14/18/22).
mod render;
mod squad;
mod summary;
#[cfg(test)]
mod tests;

pub(super) use squad::{SetPieceRoutineSummary, native_pos_to_exact_squad_slot, set_pieces_for_xi};
pub(super) use summary::{ClubAnalysis, ClubAnalyticalResult, read_club_summary};
