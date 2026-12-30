//! Live Editor draft preflight review, optional 1-click Quick Apply (still strictly CAS-guarded),
//! explicit confirmed live apply, and bit-exact compensating undo.

mod apply;
mod render;

use super::*;
use crate::live_review::{FieldReview, project_extended};
use managerhub_domain::rca::{self, AbilitySnapshot, DraftCa};
use managerhub_fm_live::writer::{CompensationReceipt, ReviewedPatchSet};

/// Pure fail-closed gate deciding whether Quick Apply may immediately chain into `confirm_live_apply`
/// after a fresh `read_for_review` pass completes.
pub(super) const fn should_auto_confirm_quick_apply(
    quick_apply: bool,
    unchanged: bool,
    valid_ability: bool,
    reviewed_ready: bool,
) -> bool {
    quick_apply && unchanged && valid_ability && reviewed_ready
}

#[derive(Default)]
pub(in crate::ui::live) struct Review {
    pub(in crate::ui::live) originals: std::collections::BTreeMap<(u32, String), i32>,
    pub(in crate::ui::live) history: crate::live_review::DraftHistory,
    pub(in crate::ui::live) quick_apply: bool,
    reviewed: Option<ReviewedPatchSet>,
    last_applied: Option<CompensationReceipt>,
    pending: Option<Arc<AtomicBool>>,
    checked: Option<(u32, Vec<FieldReview>)>,
    unverified: std::collections::BTreeSet<u32>,
}

impl Review {
    pub(in crate::ui::live) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::ui::live) fn unverified(&self, uid: u32) -> bool {
        self.unverified.contains(&uid)
    }

    fn complete(&mut self, uid: u32, rows: Vec<FieldReview>, inputs_match: bool) -> bool {
        let matched = inputs_match && !rows.is_empty() && rows.iter().all(FieldReview::matches);
        if matched {
            self.unverified.remove(&uid);
        } else {
            self.unverified.insert(uid);
        }
        self.checked = (!rows.is_empty()).then_some((uid, rows));
        matched
    }

    pub(in crate::ui::live) fn cancel(&mut self) {
        // Dismissing or editing a draft invalidates any pending review/apply handle.
        self.checked = None;
        self.reviewed = None;
        if let Some(token) = self.pending.take() {
            token.store(true, Ordering::Release);
        }
    }
}

impl LiveControls {
    pub(in crate::ui::live) fn draft_changed(&mut self) {
        self.review.cancel();
        self.apply_notice = None;
    }

    pub(in crate::ui::live) fn preview_ability(
        &self,
        obs: &Observation,
        player: &CandidatePlayer,
    ) -> Option<(AbilitySnapshot, DraftCa)> {
        let input = analysis::build_rca_input(obs.roster(), player)?;
        let uid = player.uid();
        if self.review.unverified(uid)
            || obs.ticket().expired()
            || obs.roster().mode() != ObservationMode::EditorPreview
            || self.draft_text_edits.keys().any(|(id, _)| *id == uid)
        {
            return None;
        }
        let draft = project_extended(
            uid,
            &input,
            player.editor_values(),
            &self.review.originals,
            &self.draft_edits,
        )?;
        Some(rca::inspect_edition_draft(
            &draft,
            obs.edition().short_name(),
            obs.build(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{FieldReview, Review, should_auto_confirm_quick_apply};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn review_blocks_stale_estimates_even_if_rounded_values_match() {
        let mut review = Review::default();
        let row = FieldReview {
            key: "passing".into(),
            original: Some(14),
            current: Some(14),
            draft: 15,
        };
        assert!(!review.complete(66, vec![row.clone()], false));
        review.cancel();
        assert!(review.checked.is_none());
        assert!(review.unverified(66));
        assert!(!review.unverified(67));
        assert!(review.complete(67, vec![row.clone()], true));
        assert!(review.unverified(66));
        assert!(review.complete(66, vec![row], true));
        assert!(!review.unverified(66));
        assert!(!review.complete(66, Vec::new(), false));
        assert!(review.unverified(66));
        assert!(review.checked.is_none());
    }

    #[test]
    fn cancelling_a_review_retains_the_expected_value() {
        let token = Arc::new(AtomicBool::new(false));
        let mut review = Review {
            pending: Some(token.clone()),
            ..Default::default()
        };
        review.originals.insert((42, "passing".into()), 12);
        review.cancel();
        assert!(token.load(Ordering::Acquire));
        assert!(!review.pending());
        assert_eq!(review.originals.len(), 1);
    }

    #[test]
    fn quick_apply_auto_confirms_only_when_enabled_unchanged_valid_and_reviewed() {
        assert!(should_auto_confirm_quick_apply(true, true, true, true));
        assert!(!should_auto_confirm_quick_apply(false, true, true, true));
        assert!(!should_auto_confirm_quick_apply(true, false, true, true));
        assert!(!should_auto_confirm_quick_apply(true, true, false, true));
        assert!(!should_auto_confirm_quick_apply(true, true, true, false));
    }
}
