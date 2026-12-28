//! Live Player Template Clone (FMRTE-style Copy/Paste Player Attributes, Personality & Positions).
//!
//! Copies a player's observed 49 ratings, 15 position familiarities, 8 personality + 5 hidden
//! ratings, and CA/PA into an in-session template, then stages selective group pastes onto any
//! target player's draft (going through the exact same CAS + Undo `Ctrl+S` pipeline).

use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlayerTemplate {
    pub(super) source_uid: u32,
    pub(super) source_name: String,
    pub(super) ratings: BTreeMap<String, i32>,
    pub(super) positions: BTreeMap<String, i32>,
    pub(super) mental_hidden: BTreeMap<String, i32>,
    pub(super) ca: Option<i32>,
    pub(super) pa: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloneScope {
    Attributes,
    PersonalityAndHidden,
    Full,
}

/// Pure diff helper returning `(key, target_base, desired)` only for differing fields.
pub(super) fn diff_template_fields(
    desired: &BTreeMap<String, i32>,
    target_base: &BTreeMap<String, i32>,
    min: i32,
    max: i32,
) -> Vec<(String, i32, i32)> {
    desired
        .iter()
        .filter_map(|(k, &want)| {
            let &base = target_base.get(k)?;
            let clamped = want.clamp(min, max);
            (base != clamped).then(|| (k.clone(), base, clamped))
        })
        .collect()
}

fn capture_player_template(
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
) -> Option<PlayerTemplate> {
    let uid = player.uid();
    let ratings: BTreeMap<String, i32> = roster
        .ratings(uid)?
        .map(|(def, val)| (def.key().to_owned(), i32::from(val)))
        .collect();
    if ratings.is_empty() {
        return None;
    }
    let positions: BTreeMap<String, i32> = roster
        .familiarity(uid)
        .map(|iter| {
            iter.map(|(def, val)| (format!("pos:{}", def.native_code()), i32::from(val)))
                .collect()
        })
        .unwrap_or_default();
    let mut mental_hidden = BTreeMap::new();
    if let Some(ev) = player.editor_values() {
        if let Some(p) = ev.personality() {
            for (k, v) in [
                ("adaptability", p.adaptability),
                ("ambition", p.ambition),
                ("loyalty", p.loyalty),
                ("pressure", p.pressure),
                ("professionalism", p.professionalism),
                ("sportsmanship", p.sportsmanship),
                ("temperament", p.temperament),
                ("controversy", p.controversy),
            ] {
                mental_hidden.insert(k.to_owned(), i32::from(v));
            }
        }
        if let Some(h) = ev.hidden() {
            for (k, v) in [
                ("consistency", h.consistency),
                ("dirtiness", h.dirtiness),
                ("important_matches", h.important_matches),
                ("injury_proneness", h.injury_proneness),
                ("versatility", h.versatility),
            ] {
                mental_hidden.insert(k.to_owned(), i32::from(v));
            }
        }
    }
    let ability = player.editor_values().and_then(|e| e.ability());
    Some(PlayerTemplate {
        source_uid: uid,
        source_name: player.name().to_owned(),
        ratings,
        positions,
        mental_hidden,
        ca: ability
            .filter(|a| a.current_ability > 0)
            .map(|a| i32::from(a.current_ability)),
        pa: ability
            .filter(|a| a.potential_ability > 0)
            .map(|a| i32::from(a.potential_ability)),
    })
}

impl AppView {
    pub(super) fn copy_player_template(&mut self, uid: u32, cx: &mut Context<Self>) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let Some(player) = obs.roster().player(uid) else {
            return;
        };
        if let Some(tpl) = capture_player_template(obs.roster(), player) {
            let name = tpl.source_name.clone();
            let count = tpl.ratings.len();
            self.live.cloned_template = Some(tpl);
            self.live.apply_notice = Some(format!(
                "{} {name} ({count} {}) — {}",
                self.t("Copied template from", "Đã sao chép mẫu từ"),
                self.t("attributes", "chỉ số"),
                self.t(
                    "open another player to paste.",
                    "mở cầu thủ khác để dán mẫu."
                )
            ));
            cx.notify();
        }
    }

    pub(super) fn paste_player_template(
        &mut self,
        target_uid: u32,
        scope: CloneScope,
        cx: &mut Context<Self>,
    ) {
        let Some(tpl) = self.live.cloned_template.clone() else {
            return;
        };
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let Some(target) = obs.roster().player(target_uid) else {
            return;
        };
        let Some(target_tpl) = capture_player_template(obs.roster(), target) else {
            return;
        };

        let mut edits: Vec<(String, i32, i32)> = Vec::new();
        match scope {
            CloneScope::Attributes => {
                edits.extend(diff_template_fields(
                    &tpl.ratings,
                    &target_tpl.ratings,
                    1,
                    20,
                ));
            }
            CloneScope::PersonalityAndHidden => {
                edits.extend(diff_template_fields(
                    &tpl.mental_hidden,
                    &target_tpl.mental_hidden,
                    1,
                    20,
                ));
            }
            CloneScope::Full => {
                edits.extend(diff_template_fields(
                    &tpl.ratings,
                    &target_tpl.ratings,
                    1,
                    20,
                ));
                edits.extend(diff_template_fields(
                    &tpl.mental_hidden,
                    &target_tpl.mental_hidden,
                    1,
                    20,
                ));
                edits.extend(diff_template_fields(
                    &tpl.positions,
                    &target_tpl.positions,
                    1,
                    20,
                ));
                if let (Some(want_pa), Some(base_pa)) = (tpl.pa, target_tpl.pa)
                    && want_pa != base_pa
                {
                    edits.push(("PA".to_owned(), base_pa, want_pa.clamp(1, 200)));
                }
                if let (Some(want_ca), Some(base_ca)) = (tpl.ca, target_tpl.ca)
                    && want_ca != base_ca
                {
                    edits.push(("CA".to_owned(), base_ca, want_ca.clamp(1, 200)));
                }
            }
        }
        let changed = self.live.apply_player_quick_preset(target_uid, &edits);
        self.live.apply_notice = Some(if changed > 0 {
            format!(
                "{} {} ({changed} {}) — {}",
                self.t("Pasted template from", "Đã dán mẫu từ"),
                tpl.source_name,
                self.t("fields in draft", "trường vào bản nháp"),
                self.t(
                    "Press Ctrl+S to verify & apply.",
                    "Nhấn Ctrl+S để kiểm tra & ghi vào FM."
                )
            )
        } else {
            self.t(
                "Target player already matches the copied template.",
                "Cầu thủ đích đã trùng khớp với mẫu vừa sao chép.",
            )
            .to_owned()
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::diff_template_fields;
    use std::collections::BTreeMap;

    #[test]
    fn diff_template_fields_stages_only_changed_and_clamped_entries() {
        let mut src = BTreeMap::new();
        src.insert("passing".into(), 18);
        src.insert("pace".into(), 15);
        src.insert("finishing".into(), 25); // clamps to 20

        let mut dst = BTreeMap::new();
        dst.insert("passing".into(), 12);
        dst.insert("pace".into(), 15); // unchanged
        dst.insert("finishing".into(), 14);

        let edits = diff_template_fields(&src, &dst, 1, 20);
        assert_eq!(
            edits,
            vec![("finishing".into(), 14, 20), ("passing".into(), 12, 18)]
        );
    }
}
