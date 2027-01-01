//! Lightweight UTF-8 BOM CSV exporter for **Dynamic CA – Seasonal Performance Adjustment**.
//!
//! Exports only the user-selected players (or current squad / filtered scout list) with full
//! seasonal performance columns across all positions (attacking, passing, defending, goalkeeping,
//! and league breakdown).

use super::*;
use std::path::PathBuf;

const CSV_HEADER: &str = concat!(
    "UID,Player,Club,Position,BestRole,Age,CA,PA,",
    "Apps,Starts,Subs,Minutes,Goals,Assists,G_A,AvgRating,",
    "xG,np_xG,xA,Shots,ShotsOnTarget,SoT_Pct,Dribbles,KeyPasses,ProgressivePasses,",
    "PassesAtt,PassesCmp,Pass_Pct,CrossesAtt,CrossesCmp,Cross_Pct,",
    "TacklesAtt,TacklesWon,Tackle_Pct,Interceptions,Clearances,HeadersAtt,HeadersWon,",
    "FoulsMade,FoulsAgainst,Distance_km,",
    "CleanSheets,GoalsConceded,Saves,Save_Pct,xG_Prevented,",
    "PenTaken,PenScored,PoM,Yellow,Red,",
    "League_Apps,League_Minutes,League_Goals,League_Assists,League_AvgRating"
);

fn escape_csv(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn opt_pct(val: Option<f64>) -> String {
    val.map_or_else(String::new, |p| format!("{p:.1}"))
}

fn opt_x100(has: bool, raw: u16) -> String {
    if has {
        format!("{:.2}", f64::from(raw) / 100.0)
    } else {
        String::new()
    }
}

fn opt_i16_x100(has: bool, raw: i16) -> String {
    if has {
        format!("{:.2}", f64::from(raw) / 100.0)
    } else {
        String::new()
    }
}

fn opt_x10(has: bool, raw: u16) -> String {
    if has {
        format!("{:.1}", f64::from(raw) / 10.0)
    } else {
        String::new()
    }
}

fn opt_u16(has: bool, raw: u16) -> String {
    if has { raw.to_string() } else { String::new() }
}

fn sanitize_filename_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(32));
    for ch in raw.chars() {
        if out.len() >= 32 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "Selection".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Builds a compact, Excel-compatible UTF-8 BOM CSV string for the requested player UIDs.
pub(in crate::ui::live) fn build_dynamic_ca_csv(
    observation: &Observation,
    uids: &[u32],
    best_roles: Option<&std::collections::BTreeMap<u32, String>>,
) -> (String, usize) {
    let roster = observation.roster();
    let game_date = observation.ticket().date();
    // UTF-8 BOM ensures Excel opens Vietnamese / Unicode player names cleanly.
    let mut csv = String::with_capacity(uids.len().saturating_mul(240) + 512);
    csv.push('\u{FEFF}');
    csv.push_str(CSV_HEADER);
    csv.push('\n');

    let mut written = 0usize;
    for &uid in uids.iter().take(2_500) {
        let Some(player) = roster.player(uid) else {
            continue;
        };
        let club_name = player.club().map_or("", |c| c.club().name());
        let ev = player.editor_values();
        let best_pos = roster
            .familiarity_for(player)
            .and_then(|iter| {
                iter.max_by_key(|&(_, v)| v)
                    .filter(|&(_, v)| v >= 10)
                    .map(|(d, _)| d.native_code().to_owned())
            })
            .unwrap_or_default();
        let best_role = best_roles
            .and_then(|m| m.get(&uid))
            .cloned()
            .unwrap_or_default();
        let age = ev
            .and_then(|e| e.calendar_age(game_date))
            .map(|years| years.to_string())
            .unwrap_or_default();
        let (ca, pa) = ev
            .and_then(|e| e.ability())
            .map(|a| {
                (
                    a.current_ability.to_string(),
                    a.potential_ability.to_string(),
                )
            })
            .unwrap_or_default();

        let comp = player.season_stats().and_then(|s| s.competitive);
        let has_comp = comp.is_some();
        let c = comp.unwrap_or_default();
        let ext = c.extended;
        let has_ext = ext.has_extended;
        let is_gk = best_pos == "GK" || ext.saves > 0 || ext.xg_prevented_x100 != 0;

        let apps = c.appearances().to_string();
        let starts = opt_u16(has_comp, c.starts);
        let subs = opt_u16(has_comp, c.subs);
        let minutes = if c.minutes > 0 {
            c.minutes.to_string()
        } else {
            String::new()
        };
        let goals = c.goals;
        let assists = c.assists;
        let g_a = format!("{goals}/{assists}");
        let avg_rating = c
            .average_rating()
            .map_or_else(String::new, |r| format!("{r:.2}"));

        let league = player.season_stats().and_then(|s| s.league);
        let l_apps = league.map_or_else(String::new, |l| l.appearances().to_string());
        let l_minutes = league
            .filter(|l| l.minutes > 0)
            .map_or_else(String::new, |l| l.minutes.to_string());
        let l_goals = league.map_or_else(String::new, |l| l.goals.to_string());
        let l_assists = league.map_or_else(String::new, |l| l.assists.to_string());
        let l_avg = league
            .and_then(|l| l.average_rating())
            .map_or_else(String::new, |r| format!("{r:.2}"));

        let row = [
            uid.to_string(),
            escape_csv(player.name()),
            escape_csv(club_name),
            escape_csv(&best_pos),
            escape_csv(&best_role),
            age,
            ca,
            pa,
            apps,
            starts,
            subs,
            minutes,
            goals.to_string(),
            assists.to_string(),
            g_a,
            avg_rating,
            opt_x100(has_ext, ext.xg_x100),
            opt_x100(has_ext, ext.np_xg_x100),
            opt_x100(has_ext, ext.xa_x100),
            opt_u16(has_ext, ext.shots),
            opt_u16(has_ext, ext.shots_on_target),
            opt_pct(c.sot_pct()),
            opt_u16(has_ext, ext.dribbles),
            opt_u16(has_ext, ext.key_passes),
            opt_u16(has_ext, ext.progressive_passes),
            opt_u16(has_ext, ext.passes_attempted),
            opt_u16(has_ext, ext.passes_completed),
            opt_pct(c.pass_pct()),
            opt_u16(has_ext, ext.crosses_attempted),
            opt_u16(has_ext, ext.crosses_completed),
            opt_pct(c.cross_pct()),
            opt_u16(has_ext, ext.tackles_attempted),
            opt_u16(has_ext, ext.tackles_won),
            opt_pct(c.tackle_pct()),
            opt_u16(has_ext, ext.interceptions),
            opt_u16(has_ext, ext.clearances),
            opt_u16(has_ext && !is_gk, ext.headers_attempted),
            opt_u16(has_ext && !is_gk, ext.headers_won),
            opt_u16(has_ext, ext.fouls_made),
            opt_u16(has_ext, ext.fouls_against),
            opt_x10(has_ext, ext.distance_km_x10),
            opt_u16(has_comp && (is_gk || c.clean_sheets > 0), c.clean_sheets),
            opt_u16(
                has_comp && (is_gk || c.goals_conceded > 0),
                c.goals_conceded,
            ),
            opt_u16(has_ext && is_gk, ext.saves),
            opt_pct(c.save_pct()),
            opt_i16_x100(has_ext && is_gk, ext.xg_prevented_x100),
            opt_u16(has_comp, c.penalties_taken),
            opt_u16(has_comp, c.penalties_scored),
            opt_u16(has_comp, c.player_of_match),
            opt_u16(has_comp, c.yellow_cards),
            opt_u16(has_comp, c.red_cards),
            l_apps,
            l_minutes,
            l_goals,
            l_assists,
            l_avg,
        ]
        .join(",");
        csv.push_str(&row);
        csv.push('\n');
        written += 1;
    }

    (csv, written)
}

/// Writes the Dynamic CA CSV to the user's `Downloads` folder (falling back to temp dir).
pub(in crate::ui::live) fn export_dynamic_ca_csv_to_downloads(
    observation: &Observation,
    uids: &[u32],
    label: &str,
    best_roles: Option<&std::collections::BTreeMap<u32, String>>,
) -> Result<(PathBuf, usize), String> {
    let (csv, count) = build_dynamic_ca_csv(observation, uids, best_roles);
    if count == 0 {
        return Err("No players selected to export.".to_owned());
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let slug = sanitize_filename_segment(label);
    let base_dir = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Downloads"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let path = base_dir.join(format!("ManagerHub-DynamicCA-{slug}-{stamp}.csv"));
    std::fs::write(&path, csv).map_err(|e| e.to_string())?;
    Ok((path, count))
}

impl AppView {
    pub(in crate::ui::live) fn export_dynamic_ca_csv(
        &mut self,
        uids: Vec<u32>,
        label: String,
        cx: &mut Context<Self>,
    ) {
        let Some(Admission::Observed(obs)) = &self.live_admission else {
            return;
        };
        let roles = (!self.live.squad_roles.is_empty()).then_some(&self.live.squad_roles);
        match export_dynamic_ca_csv_to_downloads(obs, &uids, &label, roles) {
            Ok((path, count)) => {
                self.live.apply_notice = Some(format!(
                    "{} {} ({count} {})",
                    self.t("Exported Dynamic CA CSV:", "Đã xuất CSV Dynamic CA:"),
                    path.display(),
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

#[cfg(test)]
mod tests {
    use super::{CSV_HEADER, escape_csv, sanitize_filename_segment};

    #[test]
    fn csv_header_has_all_56_dynamic_ca_columns() {
        assert_eq!(CSV_HEADER.split(',').count(), 56);
        for col in [
            "G_A",
            "AvgRating",
            "xG",
            "np_xG",
            "xA",
            "KeyPasses",
            "ProgressivePasses",
            "TacklesWon",
            "Interceptions",
            "Clearances",
            "CleanSheets",
            "GoalsConceded",
            "Saves",
            "Save_Pct",
            "xG_Prevented",
            "League_Goals",
        ] {
            assert!(CSV_HEADER.contains(col), "missing column {col}");
        }
    }

    #[test]
    fn csv_escaping_and_slug_sanitize_cleanly() {
        assert_eq!(escape_csv("Bruno Fernandes"), "Bruno Fernandes");
        assert_eq!(escape_csv("A, \"B\""), "\"A, \"\"B\"\"\"");
        assert_eq!(
            sanitize_filename_segment("Manchester United"),
            "Manchester-United"
        );
        assert_eq!(sanitize_filename_segment("   "), "Selection");
    }
}
