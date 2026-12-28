//! Background Scout indexer (computing Best Role Fit, Bargain Score, Mentality, Foot) and
//! safe CSV shortlist exporter.

use super::super::*;
use super::filters::{attr_index_by_key, compact_role_duty, position_pitch_order};
use super::{
    FootFilter, PlayerViewMode, ScoutRow, compute_bargain_score, escape_csv_cell, pos_bit,
};
use crate::live_review::model_key;
use managerhub_domain::roles::{self, RoleTarget};
use managerhub_fm_live::PlayerFields;
use std::collections::BTreeMap;

pub(in crate::ui::live) fn best_role_for_position(
    pos: &str,
    attr_map: &BTreeMap<&str, u8>,
) -> (String, String, Option<u8>) {
    let mut best_title = String::new();
    let mut best_duty_label = String::new();
    let mut best_score: Option<u8> = None;
    for choice in roles::role_choices() {
        if !choice.positions.iter().any(|p| p == pos) {
            continue;
        }
        for duty in choice.duties {
            if duty == "automatic" {
                continue;
            }
            if let Some(target) = RoleTarget::new(pos, choice.id, duty)
                && let Some(res) =
                    roles::score_duty("FM2013", &target, |k| attr_map.get(k).copied())
                && let Some(s) = res.score
                && best_score.is_none_or(|cur| s > cur)
            {
                best_score = Some(s);
                best_title = choice.title.to_owned();
                best_duty_label = compact_role_duty(choice.title, duty);
            }
        }
    }
    (best_title, best_duty_label, best_score)
}

impl AppView {
    /// Starts or ensures the bounded background Scout index for the active FM2013 generation.
    pub(in crate::ui) fn ensure_scout_index(&mut self, cx: &mut Context<Self>) {
        let needed = (self.live.object == LiveObject::Player
            && self.live.player_view_mode == PlayerViewMode::ScoutTable)
            || self.live.object == LiveObject::Assistant;
        if !needed || self.live.scout_table.scanning {
            return;
        }
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let generation = obs.ticket().generation();
        if obs.ticket().expired()
            || obs.roster().mode() != ObservationMode::EditorPreview
            || self.live.scout_table.scanned_generation == Some(generation)
        {
            return;
        }
        let mut uids: Vec<u32> = obs.roster().players().iter().map(|p| p.uid()).collect();
        uids.sort_unstable();
        uids.dedup();
        let total = uids.len();
        if total == 0 {
            self.live.scout_table.scanned_generation = Some(generation);
            return;
        }
        self.live.scout_table.cancel_scan();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        self.live.scout_table.scan_cancel = Some(cancel.clone());
        self.live.scout_table.scanned_count = progress.clone();
        self.live.scout_table.total_count = total;
        self.live.scout_table.scanning = true;
        self.live.scout_table.error = None;

        let obs_clone = (**obs).clone();
        let game_date = obs_clone.candidate_game_date();
        let cutoff = game_date
            .checked_add_months(chrono::Months::new(12))
            .unwrap_or(game_date);

        cx.spawn(async move |this, cx| {
            let cancel_bg = cancel.clone();
            let result = cx
                .background_spawn(async move {
                    let fields = PlayerFields::BIOGRAPHY
                        .with(PlayerFields::ABILITY)
                        .with(PlayerFields::RATINGS)
                        .with(PlayerFields::PERSONALITY)
                        .with(PlayerFields::CONTRACTS)
                        .with(PlayerFields::COMPETITIVE);
                    let roster = obs_clone.roster();
                    obs_clone.fold_player_projections(
                        &uids,
                        fields,
                        Vec::with_capacity(total),
                        &cancel_bg,
                        |acc, proj| {
                            for p in proj.rows() {
                                let ev = p.editor_values();
                                let ability = ev.and_then(|e| e.ability());
                                let dyn_info = ev.and_then(|e| e.dynamic());
                                let pers = ev.and_then(|e| e.personality());
                                let age = ev
                                    .and_then(|e| e.calendar_age(game_date))
                                    .and_then(|a| u8::try_from(a).ok());
                                let mut best_pos = "—".to_owned();
                                let mut best_val = 0u8;
                                let mut pos_mask = 0u16;
                                let mut pos_natural_mask = 0u16;
                                if let Some(fam) = roster.familiarity_for(p) {
                                    for (def, v) in fam {
                                        let bit = pos_bit(def.native_code());
                                        if v >= 15 {
                                            pos_mask |= bit;
                                        }
                                        if v >= 18 {
                                            pos_natural_mask |= bit;
                                        }
                                        if v > best_val {
                                            best_val = v;
                                            best_pos = def.native_code().to_owned();
                                        }
                                    }
                                    if pos_mask == 0 && best_val > 0 {
                                        pos_mask |= pos_bit(&best_pos);
                                    }
                                }
                                let mut left_foot = 0u8;
                                let mut right_foot = 0u8;
                                let mut attrs_arr = [0u8; 49];
                                let attr_map: BTreeMap<&str, u8> = roster
                                    .ratings_for(p)
                                    .map(|iter| {
                                        iter.map(|(def, val)| {
                                            match def.key() {
                                                "leftFoot" => left_foot = val,
                                                "rightFoot" => right_foot = val,
                                                _ => {}
                                            }
                                            if let Some(idx) = attr_index_by_key(def.key()) {
                                                attrs_arr[idx] = val;
                                            }
                                            (model_key(def.key()), val)
                                        })
                                        .collect()
                                    })
                                    .unwrap_or_default();
                                let foot = if left_foot >= 15 && right_foot >= 15 {
                                    FootFilter::Both
                                } else if left_foot > right_foot {
                                    FootFilter::Left
                                } else {
                                    FootFilter::Right
                                };
                                let (best_role_label, best_role_duty, best_fit) =
                                    if best_pos != "—" && !attr_map.is_empty() {
                                        best_role_for_position(&best_pos, &attr_map)
                                    } else {
                                        (String::new(), String::new(), None)
                                    };
                                let pro_mentality = pers.is_some_and(|pr| {
                                    pr.professionalism >= 15
                                        && pr.ambition >= 13
                                        && pr.controversy <= 8
                                });
                                let club_uid = p.club().map(|c| c.club().uid());
                                let club = p
                                    .club()
                                    .map(|c| c.club().name().to_owned())
                                    .unwrap_or_default();
                                let primary_contract = ev.and_then(|e| match e.contracts() {
                                    ContractObservation::Observed(rows) => rows.first(),
                                    _ => None,
                                });
                                let weekly_wage_gbp =
                                    primary_contract.and_then(|c| c.weekly_wage_gbp());
                                let squad_status = primary_contract.and_then(|c| c.team_status());
                                let expiry_date = primary_contract
                                    .and_then(|c| c.expiry_date())
                                    .filter(|d| !contract_date_is_unset(*d));
                                let contract_months_left = expiry_date.map(|d| {
                                    let days = (d - game_date).num_days();
                                    ((days + 15) / 30).max(0) as i32
                                });
                                let is_free_agent = p.club().is_none();
                                let expiring_within_12m =
                                    is_free_agent || expiry_date.is_some_and(|d| d <= cutoff);
                                let ppm_mask = ev
                                    .and_then(|e| e.vitals())
                                    .map(|v| v.preferred_moves)
                                    .unwrap_or(0);
                                let ca = ability.map(|a| a.current_ability);
                                let pa = ability.map(|a| a.potential_ability);
                                let value_gbp = dyn_info.map(|d| d.market_value_gbp);
                                let bargain_score = compute_bargain_score(
                                    age,
                                    ca,
                                    pa,
                                    value_gbp,
                                    expiring_within_12m,
                                    pro_mentality,
                                );
                                let comp = p.season_stats().and_then(|s| s.competitive);
                                let avg_x100 = comp
                                    .and_then(|c| c.average_rating())
                                    .map(|r| (r * 100.0).round().clamp(0.0, 1000.0) as u16);
                                let name = p.name().to_owned();
                                let best_pos_rank = position_pitch_order(&best_pos);
                                acc.push(ScoutRow {
                                    uid: p.uid(),
                                    name_lower: managerhub_domain::search_text::fold_search_text(
                                        &name,
                                    ),
                                    name,
                                    club_uid,
                                    club_lower: managerhub_domain::search_text::fold_search_text(
                                        &club,
                                    ),
                                    club,
                                    best_pos,
                                    best_pos_rank,
                                    pos_mask,
                                    pos_natural_mask,
                                    best_role_label,
                                    best_role_duty,
                                    best_fit,
                                    bargain_score,
                                    pro_mentality,
                                    foot,
                                    age,
                                    ca,
                                    pa,
                                    value_gbp,
                                    weekly_wage_gbp,
                                    cond_pct: dyn_info
                                        .map(|d| (d.condition_x100.clamp(0, 10_000) / 100) as u8),
                                    goals: comp.map_or(0, |c| c.goals),
                                    assists: comp.map_or(0, |c| c.assists),
                                    avg_x100,
                                    expiring_within_12m,
                                    contract_months_left,
                                    is_free_agent,
                                    squad_status,
                                    attrs: attrs_arr,
                                    ppm_mask,
                                });
                            }
                            progress.fetch_add(proj.rows().len(), Ordering::Relaxed);
                            Ok(())
                        },
                    )
                })
                .await;

            let _ = this.update(cx, |this, cx| {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                this.live.scout_table.scanning = false;
                this.live.scout_table.scan_cancel = None;
                match result {
                    Ok(rows) => {
                        this.live.scout_table.rows = rows;
                        this.live.scout_table.scanned_generation = Some(generation);
                        this.live.scout_table.offset = 0;
                    }
                    Err(failure) => {
                        this.live.scout_table.error =
                            Some(this.live_error(failure.error).to_owned());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Exports filtered Scout Table rows (or Shortlist) to a formula-safe CSV in `Downloads`.
    pub(super) fn export_scout_csv(&mut self, row_indices: Vec<usize>, cx: &mut Context<Self>) {
        if row_indices.is_empty() {
            return;
        }
        let mut csv = String::from(
            "UID,Name,Pos,BestRole,Fit,Bargain,Age,Club,CA,PA,ValueGBP,CondPct,Goals,Assists,AvgRating,Expiring12m,ProMentality\n",
        );
        for idx in row_indices.iter().take(2_500) {
            if let Some(r) = self.live.scout_table.rows.get(*idx) {
                let line = [
                    r.uid.to_string(),
                    escape_csv_cell(&r.name),
                    escape_csv_cell(&r.best_pos),
                    escape_csv_cell(&r.best_role_label),
                    r.best_fit.map_or_else(String::new, |v| v.to_string()),
                    r.bargain_score.to_string(),
                    r.age.map_or_else(String::new, |v| v.to_string()),
                    escape_csv_cell(&r.club),
                    r.ca.map_or_else(String::new, |v| v.to_string()),
                    r.pa.map_or_else(String::new, |v| v.to_string()),
                    r.value_gbp.map_or_else(String::new, |v| v.to_string()),
                    r.cond_pct.map_or_else(String::new, |v| v.to_string()),
                    r.goals.to_string(),
                    r.assists.to_string(),
                    r.avg_x100
                        .map_or_else(String::new, |v| format!("{:.2}", f64::from(v) / 100.0)),
                    if r.expiring_within_12m { "Yes" } else { "No" }.to_owned(),
                    if r.pro_mentality { "Yes" } else { "No" }.to_owned(),
                ]
                .join(",");
                csv.push_str(&line);
                csv.push('\n');
            }
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let base_dir = std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .map(|p| p.join("Downloads"))
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let path = base_dir.join(format!("ManagerHub-Scout-{stamp}.csv"));
        match std::fs::write(&path, csv) {
            Ok(()) => {
                self.live.apply_notice = Some(format!(
                    "{} {} ({} {})",
                    self.t("Exported CSV to", "Đã xuất CSV tại"),
                    path.display(),
                    row_indices.len().min(2_500),
                    self.t("players", "cầu thủ")
                ));
            }
            Err(err) => {
                self.live.apply_notice = Some(format!(
                    "{}: {err}",
                    self.t("CSV export failed", "Xuất CSV thất bại")
                ));
            }
        }
        cx.notify();
    }
}
