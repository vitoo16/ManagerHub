//! Lightweight UTF-8 BOM CSV exporter for **Dynamic CA – Seasonal Performance Adjustment**.
//!
//! Exports only the user-selected players (or current squad / filtered scout list) with all
//! seasonal evaluation columns:
//! `UID, Player, Club, Position, BestRole, Age, CA, PA, Apps, Minutes, Goals, Assists, G_A,
//!  AvgRating, League_Apps, League_Goals, League_Assists, League_AvgRating`.

use super::*;
use std::path::PathBuf;

const CSV_HEADER: &str = "UID,Player,Club,Position,BestRole,Age,CA,PA,Apps,Minutes,Goals,Assists,G_A,AvgRating,League_Apps,League_Goals,League_Assists,League_AvgRating";

fn escape_csv(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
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
    let mut csv = String::with_capacity(uids.len().saturating_mul(110) + 256);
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
        let apps = comp.map_or_else(|| "0".to_owned(), |c| c.appearances().to_string());
        let minutes = comp
            .filter(|c| c.minutes > 0)
            .map_or_else(String::new, |c| c.minutes.to_string());
        let goals = comp.map_or(0, |c| c.goals);
        let assists = comp.map_or(0, |c| c.assists);
        let g_a = format!("{goals}/{assists}");
        let avg_rating = comp
            .and_then(|c| c.average_rating())
            .map_or_else(String::new, |r| format!("{r:.2}"));

        let league = player.season_stats().and_then(|s| s.league);
        let l_apps = league.map_or_else(String::new, |l| l.appearances().to_string());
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
            minutes,
            goals.to_string(),
            assists.to_string(),
            g_a,
            avg_rating,
            l_apps,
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
    fn csv_header_has_all_18_dynamic_ca_columns() {
        assert_eq!(CSV_HEADER.split(',').count(), 18);
        assert!(CSV_HEADER.contains("G_A"));
        assert!(CSV_HEADER.contains("AvgRating"));
        assert!(CSV_HEADER.contains("League_Goals"));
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
