//! Live Freeze System (FMRTE-style Freeze Attributes & Freeze Fitness) + Matchday Auto-Guard.
//!
//! Safety guarantees:
//! - Zero `unsafe` code. Every restoration uses `DraftPatchSet → review_against → confirm(true)
//!   → apply_patches` (full CAS + readback verification).
//! - Single-flight enforcement (`enforcing` flag) prevents concurrent memory writes.
//! - Cleared automatically on career switch or disconnect (`clear()`) so rules from Career A
//!   can never mutate Career B.
//! - Preserved across soft in-game date refreshes (`prepare_soft_refresh`) so frozen players
//!   and Matchday Auto-Guard automatically hold values across days.

use super::*;
use managerhub_fm_live::{
    PlayerFields,
    writer::{DraftPatchSet, FieldPatch, LiveField},
};
use std::collections::BTreeMap;
use std::num::NonZeroU32;

const MAX_GUARD_PLAYERS: usize = 60;
#[cfg(test)]
const GUARD_COND_THRESHOLD: i16 = 9_500;
#[cfg(test)]
const GUARD_SHARP_THRESHOLD: i16 = 9_500;
#[cfg(test)]
const GUARD_JADE_THRESHOLD: i16 = 50;
#[cfg(test)]
const GUARD_MORALE_THRESHOLD: u8 = 18;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FreezeEntry {
    pub(super) uid: u32,
    pub(super) name: String,
    pub(super) freeze_attributes: bool,
    pub(super) freeze_fitness: bool,
    /// Snapshot of locked attribute/CA/PA values captured when `freeze_attributes` was enabled.
    pub(super) locked_fields: BTreeMap<String, i32>,
}

#[derive(Default)]
pub(super) struct MatchdayGuard {
    pub(super) enabled: bool,
    pub(super) club_uid: Option<u32>,
    pub(super) club_name: String,
}

#[derive(Default)]
pub(super) struct FreezeState {
    pub(super) entries: BTreeMap<u32, FreezeEntry>,
    pub(super) guard: MatchdayGuard,
    pub(super) enforcing: bool,
    pub(super) total_restores: usize,
    pub(super) last_summary: Option<String>,
}

impl FreezeState {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.guard = MatchdayGuard::default();
        self.enforcing = false;
        self.total_restores = 0;
        self.last_summary = None;
    }

    pub(super) fn has_active_rules(&self) -> bool {
        !self.entries.is_empty() || (self.guard.enabled && self.guard.club_uid.is_some())
    }

    pub(super) fn is_attributes_frozen(&self, uid: u32) -> bool {
        self.entries.get(&uid).is_some_and(|e| e.freeze_attributes)
    }

    pub(super) fn is_fitness_frozen(&self, uid: u32) -> bool {
        self.entries.get(&uid).is_some_and(|e| e.freeze_fitness)
    }

    pub(super) fn toggle_attributes(
        &mut self,
        uid: u32,
        name: String,
        snapshot: BTreeMap<String, i32>,
    ) -> bool {
        if let Some(entry) = self.entries.get_mut(&uid) {
            if entry.freeze_attributes {
                entry.freeze_attributes = false;
                entry.locked_fields.clear();
                if !entry.freeze_fitness {
                    self.entries.remove(&uid);
                }
                return false;
            }
            entry.freeze_attributes = true;
            entry.locked_fields = snapshot;
            return true;
        }
        self.entries.insert(
            uid,
            FreezeEntry {
                uid,
                name,
                freeze_attributes: true,
                freeze_fitness: false,
                locked_fields: snapshot,
            },
        );
        true
    }

    pub(super) fn toggle_fitness(&mut self, uid: u32, name: String) -> bool {
        if let Some(entry) = self.entries.get_mut(&uid) {
            if entry.freeze_fitness {
                entry.freeze_fitness = false;
                if !entry.freeze_attributes {
                    self.entries.remove(&uid);
                }
                return false;
            }
            entry.freeze_fitness = true;
            return true;
        }
        self.entries.insert(
            uid,
            FreezeEntry {
                uid,
                name,
                freeze_attributes: false,
                freeze_fitness: true,
                locked_fields: BTreeMap::new(),
            },
        );
        true
    }

    pub(super) fn unfreeze(&mut self, uid: u32) {
        self.entries.remove(&uid);
    }

    pub(super) fn toggle_guard(&mut self, club_uid: u32, club_name: String) -> bool {
        if self.guard.enabled && self.guard.club_uid == Some(club_uid) {
            self.guard.enabled = false;
            false
        } else {
            self.guard.enabled = true;
            self.guard.club_uid = Some(club_uid);
            self.guard.club_name = club_name;
            true
        }
    }
}

/// Pure planner computing only the drifted attribute/CA/PA fields that need CAS restoration.
pub(super) fn plan_attribute_freeze_patches(
    locked: &BTreeMap<String, i32>,
    current: &BTreeMap<String, i32>,
) -> Vec<(String, i32, i32)> {
    locked
        .iter()
        .filter_map(|(key, &target)| {
            let &cur = current.get(key)?;
            (cur != target).then(|| (key.clone(), cur, target))
        })
        .collect()
}

/// Pure planner computing Fitness & Morale patches only when below the Matchday Guard threshold
/// (or non-peak when `strict` is true for explicit per-player Freeze Fitness).
#[cfg(test)]
pub(super) fn plan_fitness_patches(
    cond_x100: i16,
    sharp_x100: i16,
    jadedness: i16,
    morale: u8,
    strict: bool,
) -> Vec<(LiveField, i32, i32)> {
    let needs_heal = strict
        || cond_x100 < GUARD_COND_THRESHOLD
        || sharp_x100 < GUARD_SHARP_THRESHOLD
        || jadedness > GUARD_JADE_THRESHOLD
        || morale < GUARD_MORALE_THRESHOLD;
    if !needs_heal {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(4);
    if cond_x100 != 10_000 {
        out.push((LiveField::Condition, i32::from(cond_x100), 10_000));
    }
    if sharp_x100 != 10_000 {
        out.push((LiveField::MatchSharpness, i32::from(sharp_x100), 10_000));
    }
    if jadedness != 0 {
        out.push((LiveField::Jadedness, i32::from(jadedness), 0));
    }
    if morale != 20 {
        out.push((LiveField::Morale, i32::from(morale), 20));
    }
    out
}

fn snapshot_player_attributes(
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
) -> BTreeMap<String, i32> {
    let mut map = BTreeMap::new();
    if let Some(ratings) = roster.ratings(player.uid()) {
        for (def, val) in ratings {
            map.insert(def.key().to_owned(), i32::from(val));
        }
    }
    if let Some(ab) = player.editor_values().and_then(|e| e.ability()) {
        if ab.current_ability > 0 {
            map.insert("CA".to_owned(), i32::from(ab.current_ability));
        }
        if ab.potential_ability > 0 {
            map.insert("PA".to_owned(), i32::from(ab.potential_ability));
        }
    }
    map
}

fn live_player_attr_map(
    roster: &managerhub_fm_live::RosterObservation,
    row: &CandidatePlayer,
) -> BTreeMap<String, i32> {
    let mut map = BTreeMap::new();
    if let Some(ratings) = roster.ratings_for(row) {
        for (def, val) in ratings {
            map.insert(def.key().to_owned(), i32::from(val));
        }
    }
    if let Some(ab) = row.editor_values().and_then(|ev| ev.ability()) {
        if ab.current_ability > 0 {
            map.insert("CA".to_owned(), i32::from(ab.current_ability));
        }
        if ab.potential_ability > 0 {
            map.insert("PA".to_owned(), i32::from(ab.potential_ability));
        }
    }
    map
}

impl AppView {
    pub(super) fn toggle_freeze_player_attributes(&mut self, p_uid: u32, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let Some(player) = obs.roster().player(p_uid) else {
            return;
        };
        let name = player.name().to_owned();
        let snap = snapshot_player_attributes(obs.roster(), player);
        if snap.is_empty() && !self.live.freeze.is_attributes_frozen(p_uid) {
            return;
        }
        let field_count = snap.len();
        let now_frozen = self
            .live
            .freeze
            .toggle_attributes(p_uid, name.clone(), snap);
        self.live.apply_notice = Some(if now_frozen {
            format!(
                "{name} · {} ({field_count} {})",
                self.t("Attributes frozen", "Đã đóng băng chỉ số"),
                self.t("fields locked", "trường được giữ cố định")
            )
        } else {
            format!(
                "{name} · {}",
                self.t("Attributes unfrozen.", "Đã bỏ đóng băng chỉ số.")
            )
        });
        cx.notify();
    }

    pub(super) fn toggle_freeze_player_fitness(&mut self, p_uid: u32, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let Some(player) = obs.roster().player(p_uid) else {
            return;
        };
        let name = player.name().to_owned();
        let now_frozen = self.live.freeze.toggle_fitness(p_uid, name.clone());
        self.live.apply_notice = Some(if now_frozen {
            format!(
                "{name} · {}",
                self.t(
                    "Fitness & Morale frozen at 100% / 20.",
                    "Đã khóa Thể lực 100% & Tinh thần 20."
                )
            )
        } else {
            format!(
                "{name} · {}",
                self.t("Fitness freeze disabled.", "Đã tắt khóa thể lực.")
            )
        });
        cx.notify();
        if now_frozen {
            self.enforce_live_freezes(cx);
        }
    }

    /// Background single-flight enforcer invoked by the 5s watch loop (and when enabling Guard/Freeze).
    /// Reads current live values via `prepare_players` and CAS-writes ONLY drifted fields.
    pub(super) fn enforce_live_freezes(&mut self, cx: &mut Context<Self>) {
        if self.busy
            || self.live.review.pending()
            || self.live.freeze.enforcing
            || !self.live.freeze.has_active_rules()
        {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        if obs.ticket().expired() || obs.roster().mode() != ObservationMode::EditorPreview {
            return;
        }

        let entries: Vec<FreezeEntry> = self.live.freeze.entries.values().cloned().collect();
        let attr_uids: Vec<u32> = entries
            .iter()
            .filter(|e| e.freeze_attributes)
            .map(|e| e.uid)
            .collect();
        let strict_fitness_uids: Vec<u32> = entries
            .iter()
            .filter(|e| e.freeze_fitness)
            .map(|e| e.uid)
            .collect();
        let mut vital_uids: Vec<u32> = strict_fitness_uids.clone();
        let guard_club = self
            .live
            .freeze
            .guard
            .enabled
            .then_some(self.live.freeze.guard.club_uid)
            .flatten();
        if let Some(c_uid) = guard_club {
            for p in obs
                .roster()
                .players()
                .iter()
                .filter(|p| p.club().is_some_and(|c| c.club().uid() == c_uid))
                .take(MAX_GUARD_PLAYERS)
            {
                if !vital_uids.contains(&p.uid()) {
                    vital_uids.push(p.uid());
                }
            }
        }
        if vital_uids.is_empty() && attr_uids.is_empty() {
            return;
        }

        let obs_clone = (**obs).clone();
        let ticket = obs.ticket().clone();
        let worker = self.live.queries.worker.clone();
        self.live.freeze.enforcing = true;

        cx.spawn(async move |view, cx| {
            let entry_map: BTreeMap<u32, FreezeEntry> =
                entries.into_iter().map(|e| (e.uid, e)).collect();
            let result = cx
                .background_spawn(async move {
                    let _guard = worker.lock().ok()?;
                    let cancel = AtomicBool::new(false);
                    let mut players_restored = 0usize;
                    let mut fields_restored = 0usize;

                    // 1. Vacation-safe Matchday Guard & Fitness Freeze (works across day ticks).
                    if !vital_uids.is_empty()
                        && let Ok(report) = obs_clone.enforce_matchday_guard(
                            &vital_uids,
                            &strict_fitness_uids,
                            &cancel,
                        )
                    {
                        players_restored += report.players_restored;
                        fields_restored += report.fields_restored;
                    }

                    // 2. Attribute / CA / PA Freeze (same-date CAS path; skips calmly mid-tick).
                    if !attr_uids.is_empty()
                        && let Some(job) = obs_clone.prepare_players(&attr_uids, PlayerFields::ALL)
                        && let Ok(proj) = job.read(&cancel)
                    {
                        for row in proj.rows() {
                            let uid = row.uid();
                            let Some(nz_uid) = NonZeroU32::new(uid) else {
                                continue;
                            };
                            let Some(e) = entry_map.get(&uid) else {
                                continue;
                            };
                            if !e.freeze_attributes {
                                continue;
                            }
                            let cur_map = live_player_attr_map(obs_clone.roster(), row);
                            let mut patches: Vec<FieldPatch> = Vec::new();
                            for (key, old_v, target_v) in
                                plan_attribute_freeze_patches(&e.locked_fields, &cur_map)
                            {
                                if let Ok(lf) = LiveField::from_draft_key(&key)
                                    && let Ok(patch) = FieldPatch::new(lf, old_v, target_v)
                                {
                                    patches.push(patch);
                                }
                            }
                            if patches.is_empty() {
                                continue;
                            }
                            if let Ok(draft) = DraftPatchSet::new(nz_uid, patches)
                                && let Ok(reviewed) = draft.review_against(&obs_clone)
                                && let Ok(confirmed) = reviewed.confirm(true)
                                && let Ok(report) = obs_clone.apply_patches(&confirmed, &cancel)
                                && !report.applied().is_empty()
                            {
                                players_restored += 1;
                                fields_restored += report.applied().len();
                            }
                        }
                    }

                    Some((players_restored, fields_restored))
                })
                .await;

            let _ = view.update(cx, |this, cx| {
                this.live.freeze.enforcing = false;
                if !matches!(&this.live_admission, Some(Admission::Observed(o)) if o.ticket() == &ticket)
                {
                    return;
                }
                if let Some((players_n, fields_n)) = result
                    && fields_n > 0
                {
                    this.live.freeze.total_restores += fields_n;
                    this.live.freeze.last_summary = Some(format!(
                        "{} {fields_n} {} ({players_n} {})",
                        this.t("Auto-restored", "Tự khôi phục"),
                        this.t("fields", "trường"),
                        this.t("players", "cầu thủ")
                    ));
                    this.live.squad_cache_key = None;
                    if this.live.check_matched {
                        this.live.queries.clear();
                        this.sync_live_queries(cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Compact Active Freezes & Matchday Guard strip shown on the Personal Hub when active.
    pub(super) fn live_freeze_status_strip(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.live.freeze.has_active_rules() {
            return None;
        }
        let guard_on = self.live.freeze.guard.enabled;
        let entries: Vec<FreezeEntry> = self.live.freeze.entries.values().cloned().collect();
        let status_meta = self.live.freeze.last_summary.clone().unwrap_or_else(|| {
            self.t("Auto-refreshing every 5s", "Tự động cập nhật mỗi 5 giây")
                .to_owned()
        });

        Some(
            div()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(cx
                    .theme()
                    .primary
                    .opacity(if self.dark { 0.12 } else { 0.08 }))
                .border_1()
                .border_color(cx.theme().primary.opacity(0.45))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(format!(
                                            "{} ({})",
                                            self.t("ACTIVE FREEZES & GUARD", "ĐÓNG BĂNG & BẢO VỆ"),
                                            entries.len() + usize::from(guard_on)
                                        )),
                                )
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(status_meta),
                                ),
                        )
                        .child(
                            Button::new("freeze-clear-all")
                                .xsmall()
                                .ghost()
                                .label(self.t("Clear All", "Tắt tất cả"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.freeze.clear();
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .when(guard_on, |row| {
                            row.child(
                                Button::new("freeze-chip-guard")
                                    .xsmall()
                                    .primary()
                                    .label(format!(
                                        "{}: {} ×",
                                        self.t("Matchday Guard 100%", "Giữ 100% đội hình"),
                                        self.live.freeze.guard.club_name
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.live.freeze.guard.enabled = false;
                                        cx.notify();
                                    })),
                            )
                        })
                        .children(entries.into_iter().map(|e| {
                            let uid = e.uid;
                            let tag = match (e.freeze_attributes, e.freeze_fitness) {
                                (true, true) => self.t("Stats+Fit", "Chỉ số+TL"),
                                (true, false) => self.t("Stats", "Chỉ số"),
                                (false, true) => self.t("Fit 100%", "TL 100%"),
                                (false, false) => "",
                            };
                            Button::new(("freeze-chip", uid as usize))
                                .xsmall()
                                .outline()
                                .label(format!("{} · {tag} ×", e.name))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.live.freeze.unfreeze(uid);
                                    cx.notify();
                                }))
                        })),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{FreezeState, plan_attribute_freeze_patches, plan_fitness_patches};
    use managerhub_fm_live::writer::LiveField;
    use std::collections::BTreeMap;

    #[test]
    fn attribute_freeze_plans_only_drifted_fields() {
        let mut locked = BTreeMap::new();
        locked.insert("passing".into(), 16);
        locked.insert("pace".into(), 15);
        locked.insert("CA".into(), 145);

        let mut current = BTreeMap::new();
        current.insert("passing".into(), 16); // unchanged
        current.insert("pace".into(), 14); // declined
        current.insert("CA".into(), 142); // declined

        let patches = plan_attribute_freeze_patches(&locked, &current);
        assert_eq!(
            patches,
            vec![("CA".into(), 142, 145), ("pace".into(), 14, 15)]
        );
    }

    #[test]
    fn fitness_guard_respects_threshold_and_strict_mode() {
        // Above threshold (98% / 97% / 10 jade / 19 morale): guard skips, strict restores
        assert!(plan_fitness_patches(9_800, 9_700, 10, 19, false).is_empty());
        assert_eq!(plan_fitness_patches(9_800, 9_700, 10, 19, true).len(), 4);

        // Below threshold (91% cond): guard restores all non-peak fields
        let patches = plan_fitness_patches(9_100, 10_000, 0, 20, false);
        assert_eq!(patches, vec![(LiveField::Condition, 9_100, 10_000)]);
    }

    #[test]
    fn freeze_state_toggles_cleanly_and_clears() {
        let mut state = FreezeState::default();
        assert!(!state.has_active_rules());

        let mut snap = BTreeMap::new();
        snap.insert("passing".into(), 15);
        assert!(state.toggle_attributes(66, "Test".into(), snap));
        assert!(state.is_attributes_frozen(66));
        assert!(state.toggle_fitness(66, "Test".into()));
        assert!(state.is_fitness_frozen(66));

        // Turning off attributes keeps fitness entry
        assert!(!state.toggle_attributes(66, "Test".into(), BTreeMap::new()));
        assert!(!state.is_attributes_frozen(66));
        assert!(state.is_fitness_frozen(66));

        // Turning off fitness removes entry completely
        assert!(!state.toggle_fitness(66, "Test".into()));
        assert!(!state.has_active_rules());

        // Guard toggle
        assert!(state.toggle_guard(602, "Arsenal".into()));
        assert!(state.has_active_rules());
        state.clear();
        assert!(!state.has_active_rules());
    }
}
