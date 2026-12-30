//! FMRTE-Style Smart Query Shorthand Parser for Player & Staff Search Bars.
//!
//! Seamlessly mixes plain name/club text with structured shorthand tokens:
//! - Player examples: `ST pace>=16 pa>165 age<=21 exp<=12m val<=15m`, `DMC pro workrate>=15`,
//!   `GK reflexes>=16`, `uid:14229525`
//! - Staff examples: `ca>=150 att>=16 det>=15 free`, `jpa>=16 jpp>=16 exp<=12m`.
//!
//! Unrecognized tokens fall back cleanly to ordinary name/club text search.

use super::ScoutRow;
use super::filters::{ATTR_FILTER_CATALOG, attr_index_by_key};
use super::pos_bit;
use crate::ui::live::staff_table::filters::{STAFF_ATTR_CATALOG, staff_attr_index};
use managerhub_domain::search_text::fold_search_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum CmpOp {
    Gte,
    Gt,
    Lte,
    Lt,
    Eq,
}

impl CmpOp {
    pub(in crate::ui::live) fn matches_i32(self, actual: i32, target: i32) -> bool {
        match self {
            Self::Gte => actual >= target,
            Self::Gt => actual > target,
            Self::Lte => actual <= target,
            Self::Lt => actual < target,
            Self::Eq => actual == target,
        }
    }

    pub(in crate::ui::live) const fn symbol(self) -> &'static str {
        match self {
            Self::Gte => "≥",
            Self::Gt => ">",
            Self::Lte => "≤",
            Self::Lt => "<",
            Self::Eq => "=",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum PlayerQueryClause {
    Uid(u32),
    PosMask(u16, String),
    Ca(CmpOp, i16),
    Pa(CmpOp, i16),
    Age(CmpOp, u8),
    Fit(CmpOp, u8),
    Meta(CmpOp, u8),
    Gem(CmpOp, u8),
    ValueGbp(CmpOp, i32),
    WageGbp(CmpOp, i32),
    ContractMonths(CmpOp, i32),
    FreeAgent,
    ProMentality,
    Attr(usize, CmpOp, u8),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::live) struct ParsedPlayerQuery {
    pub text_folded: String,
    pub clauses: Vec<PlayerQueryClause>,
}

impl ParsedPlayerQuery {
    #[cfg(test)]
    pub(in crate::ui::live) fn has_smart_clauses(&self) -> bool {
        !self.clauses.is_empty()
    }

    pub(in crate::ui::live) fn matches(&self, row: &ScoutRow) -> bool {
        if !self.text_folded.is_empty()
            && !row.name_lower.contains(&self.text_folded)
            && !row.club_lower.contains(&self.text_folded)
            && !row
                .best_role_label
                .to_lowercase()
                .contains(&self.text_folded)
            && !row
                .best_role_duty
                .to_lowercase()
                .contains(&self.text_folded)
        {
            return false;
        }
        // Multiple position clauses OR together (`ST AML` matches ST or AML); all other clauses AND.
        let mut combined_pos_mask = 0u16;
        for c in &self.clauses {
            if let PlayerQueryClause::PosMask(mask, _) = c {
                combined_pos_mask |= *mask;
            }
        }
        if combined_pos_mask != 0 && (row.pos_mask & combined_pos_mask) == 0 {
            return false;
        }

        for c in &self.clauses {
            match *c {
                PlayerQueryClause::PosMask(_, _) => {}
                PlayerQueryClause::Uid(u) => {
                    if row.uid != u {
                        return false;
                    }
                }
                PlayerQueryClause::Ca(op, v) => {
                    if row
                        .ca
                        .is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v)))
                    {
                        return false;
                    }
                }
                PlayerQueryClause::Pa(op, v) => {
                    if row
                        .pa
                        .is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v)))
                    {
                        return false;
                    }
                }
                PlayerQueryClause::Age(op, v) => {
                    if row
                        .age
                        .is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v)))
                    {
                        return false;
                    }
                }
                PlayerQueryClause::Fit(op, v) => {
                    if row
                        .best_fit
                        .is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v)))
                    {
                        return false;
                    }
                }
                PlayerQueryClause::Meta(op, v) => {
                    if row
                        .meta_score
                        .is_none_or(|a| !op.matches_i32(i32::from(a), i32::from(v)))
                    {
                        return false;
                    }
                }
                PlayerQueryClause::Gem(op, v) => {
                    if !op.matches_i32(i32::from(row.bargain_score), i32::from(v)) {
                        return false;
                    }
                }
                PlayerQueryClause::ValueGbp(op, v) => {
                    if row.value_gbp.is_none_or(|a| !op.matches_i32(a, v)) {
                        return false;
                    }
                }
                PlayerQueryClause::WageGbp(op, v) => {
                    if row.weekly_wage_gbp.is_none_or(|a| !op.matches_i32(a, v)) {
                        return false;
                    }
                }
                PlayerQueryClause::ContractMonths(op, months) => {
                    let actual = if row.is_free_agent {
                        Some(0)
                    } else {
                        row.contract_months_left
                    };
                    if actual.is_none_or(|a| !op.matches_i32(a, months)) {
                        return false;
                    }
                }
                PlayerQueryClause::FreeAgent => {
                    if !row.is_free_agent {
                        return false;
                    }
                }
                PlayerQueryClause::ProMentality => {
                    if !row.pro_mentality {
                        return false;
                    }
                }
                PlayerQueryClause::Attr(idx, op, v) => {
                    let actual = row.attrs[idx];
                    if actual == 0 || !op.matches_i32(i32::from(actual), i32::from(v)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub(in crate::ui::live) fn preview_chips(&self, vi: bool) -> Vec<String> {
        self.clauses
            .iter()
            .map(|c| match c {
                PlayerQueryClause::Uid(u) => format!("UID #{u}"),
                PlayerQueryClause::PosMask(_, label) => {
                    format!("{}: {label}", if vi { "VT" } else { "Pos" })
                }
                PlayerQueryClause::Ca(op, v) => format!("CA {} {v}", op.symbol()),
                PlayerQueryClause::Pa(op, v) => format!("PA {} {v}", op.symbol()),
                PlayerQueryClause::Age(op, v) => {
                    format!("{} {} {v}", if vi { "Tuổi" } else { "Age" }, op.symbol())
                }
                PlayerQueryClause::Fit(op, v) => format!("Fit {} {v}", op.symbol()),
                PlayerQueryClause::Meta(op, v) => format!("Meta {} {v}", op.symbol()),
                PlayerQueryClause::Gem(op, v) => {
                    format!("{} {} {v}", if vi { "Hời" } else { "Gem" }, op.symbol())
                }
                PlayerQueryClause::ValueGbp(op, v) => {
                    format!(
                        "{} {} {}",
                        if vi { "Giá" } else { "Val" },
                        op.symbol(),
                        fmt_gbp_chip(*v)
                    )
                }
                PlayerQueryClause::WageGbp(op, v) => {
                    format!(
                        "{} {} {}",
                        if vi { "Lương" } else { "Wage" },
                        op.symbol(),
                        fmt_gbp_chip(*v)
                    )
                }
                PlayerQueryClause::ContractMonths(op, m) => {
                    format!("{} {} {m}m", if vi { "HĐ" } else { "Exp" }, op.symbol())
                }
                PlayerQueryClause::FreeAgent => if vi { "Tự do" } else { "Free Agent" }.to_owned(),
                PlayerQueryClause::ProMentality => {
                    if vi { "Chuyên nghiệp" } else { "Pro Mind" }.to_owned()
                }
                PlayerQueryClause::Attr(idx, op, v) => {
                    let d = &ATTR_FILTER_CATALOG[*idx];
                    format!("{} {} {v}", if vi { d.vi } else { d.en }, op.symbol())
                }
            })
            .collect()
    }
}

fn fmt_gbp_chip(v: i32) -> String {
    if v >= 1_000_000 {
        format!("£{:.1}M", f64::from(v) / 1_000_000.0)
    } else if v >= 1_000 {
        format!("£{}K", v / 1_000)
    } else {
        format!("£{v}")
    }
}

fn split_comparison(token: &str) -> Option<(&str, CmpOp, &str)> {
    for (pat, op) in [
        (">=", CmpOp::Gte),
        ("<=", CmpOp::Lte),
        (">", CmpOp::Gt),
        ("<", CmpOp::Lt),
        ("=", CmpOp::Eq),
    ] {
        if let Some(pos) = token.find(pat) {
            let lhs = token[..pos].trim();
            let rhs = token[pos + pat.len()..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some((lhs, op, rhs));
            }
        }
    }
    None
}

fn parse_money_token(raw: &str) -> Option<i32> {
    let s = raw
        .trim()
        .trim_start_matches(['£', '$', '€'])
        .to_ascii_lowercase();
    if let Some(n) = s.strip_suffix('m') {
        n.parse::<f64>()
            .ok()
            .map(|v| (v * 1_000_000.0).round() as i32)
    } else if let Some(n) = s.strip_suffix('k') {
        n.parse::<f64>().ok().map(|v| (v * 1_000.0).round() as i32)
    } else {
        s.parse::<i32>().ok()
    }
}

fn parse_months_token(raw: &str) -> Option<i32> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(n) = s.strip_suffix('y') {
        n.parse::<i32>().ok().map(|y| y * 12)
    } else if let Some(n) = s.strip_suffix('m') {
        n.parse::<i32>().ok()
    } else {
        s.parse::<i32>().ok()
    }
}

fn parse_pos_token(tok: &str) -> Option<(u16, &'static str)> {
    match tok.to_ascii_uppercase().as_str() {
        "GK" => Some((pos_bit("GK"), "GK")),
        "SW" => Some((pos_bit("SW"), "SW")),
        "DL" | "LB" => Some((pos_bit("DL"), "DL")),
        "DC" | "CB" => Some((pos_bit("DC"), "DC")),
        "DR" | "RB" => Some((pos_bit("DR"), "DR")),
        "WBL" => Some((pos_bit("WBL"), "WBL")),
        "WBR" => Some((pos_bit("WBR"), "WBR")),
        "DM" | "DMC" => Some((pos_bit("DM"), "DM")),
        "ML" => Some((pos_bit("ML"), "ML")),
        "MC" | "CM" => Some((pos_bit("MC"), "MC")),
        "MR" => Some((pos_bit("MR"), "MR")),
        "AML" | "LW" => Some((pos_bit("AML"), "AML")),
        "AMC" | "AM" => Some((pos_bit("AMC"), "AMC")),
        "AMR" | "RW" => Some((pos_bit("AMR"), "AMR")),
        "ST" | "CF" => Some((pos_bit("ST"), "ST")),
        _ => None,
    }
}

fn resolve_player_attr_alias(key_lower: &str) -> Option<usize> {
    let canonical = match key_lower {
        "pac" | "pace" => "pace",
        "acc" | "acceleration" => "acceleration",
        "agi" | "agility" => "agility",
        "bal" | "balance" => "balance",
        "jump" | "jumping" | "jumpingreach" => "jumping",
        "nat" | "natfit" | "naturalfitness" => "naturalFitness",
        "stam" | "stamina" => "stamina",
        "str" | "strength" => "strength",
        "fin" | "finishing" => "finishing",
        "drib" | "dribbling" => "dribbling",
        "pass" | "passing" => "passing",
        "cross" | "crossing" => "crossing",
        "ft" | "firsttouch" => "firstTouch",
        "head" | "heading" => "heading",
        "mark" | "marking" => "marking",
        "tack" | "tackling" => "tackling",
        "tech" | "technique" => "technique",
        "ls" | "longshots" => "longShots",
        "pen" | "penalties" => "penaltyTaking",
        "fk" | "freekicks" => "freekicks",
        "cor" | "corners" => "corners",
        "ant" | "anticipation" => "anticipation",
        "agg" | "aggression" => "aggression",
        "bra" | "bravery" => "bravery",
        "comp" | "composure" => "composure",
        "con" | "concentration" => "concentration",
        "vis" | "vision" | "creativity" => "creativity",
        "dec" | "decisions" => "decisions",
        "det" | "determination" => "determination",
        "fla" | "flair" => "flair",
        "ldr" | "lead" | "leadership" | "influence" => "influence",
        "otb" | "offtheball" => "offTheBall",
        "pos" | "positioning" => "positioning",
        "tw" | "teamwork" => "teamwork",
        "wr" | "workrate" => "workrate",
        "ref" | "reflexes" => "reflexes",
        "hand" | "handling" => "handling",
        "aer" | "aerial" | "aerialability" => "aerialAbility",
        "cmd" | "command" | "commandofarea" => "commandOfArea",
        "com" | "communication" => "communication",
        "one" | "1v1" | "oneonones" => "oneOnOnes",
        "kick" | "kicking" => "kicking",
        "thr" | "throwing" => "throwing",
        _ => "",
    };
    if !canonical.is_empty() {
        return attr_index_by_key(canonical);
    }
    ATTR_FILTER_CATALOG
        .iter()
        .position(|d| d.key.eq_ignore_ascii_case(key_lower))
}

/// Parses an FMRTE-style shorthand query string into plain search text + structured filter clauses.
pub(in crate::ui::live) fn parse_player_smart_query(raw: &str) -> ParsedPlayerQuery {
    let mut text_parts = Vec::new();
    let mut clauses = Vec::new();

    for token in raw.split_whitespace() {
        if let Some(uid_str) = token
            .strip_prefix("uid:")
            .or_else(|| token.strip_prefix("UID:"))
            && let Ok(u) = uid_str.parse::<u32>()
        {
            clauses.push(PlayerQueryClause::Uid(u));
            continue;
        }
        if let Some((lhs, op, rhs)) = split_comparison(token) {
            let k = lhs.to_ascii_lowercase();
            let parsed = match k.as_str() {
                "ca" => rhs
                    .parse::<i16>()
                    .ok()
                    .map(|v| PlayerQueryClause::Ca(op, v)),
                "pa" => rhs
                    .parse::<i16>()
                    .ok()
                    .map(|v| PlayerQueryClause::Pa(op, v)),
                "age" => rhs
                    .parse::<u8>()
                    .ok()
                    .map(|v| PlayerQueryClause::Age(op, v)),
                "fit" => rhs
                    .parse::<u8>()
                    .ok()
                    .map(|v| PlayerQueryClause::Fit(op, v)),
                "meta" => rhs
                    .parse::<u8>()
                    .ok()
                    .map(|v| PlayerQueryClause::Meta(op, v)),
                "gem" => rhs
                    .parse::<u8>()
                    .ok()
                    .map(|v| PlayerQueryClause::Gem(op, v)),
                "val" | "value" => {
                    parse_money_token(rhs).map(|v| PlayerQueryClause::ValueGbp(op, v))
                }
                "wage" => parse_money_token(rhs).map(|v| PlayerQueryClause::WageGbp(op, v)),
                "exp" | "contract" => {
                    parse_months_token(rhs).map(|m| PlayerQueryClause::ContractMonths(op, m))
                }
                _ => resolve_player_attr_alias(&k).and_then(|idx| {
                    rhs.parse::<u8>()
                        .ok()
                        .filter(|&v| v <= 20)
                        .map(|v| PlayerQueryClause::Attr(idx, op, v))
                }),
            };
            if let Some(cl) = parsed {
                clauses.push(cl);
                continue;
            }
        }

        // Standalone shorthand keywords only activate as clauses when unambiguous (`ST`, `DMC`, `free`, `pro`)
        // OR if the query already has another structured token (prevents breaking plain names like "Pro...").
        if let Some((bit, code)) = parse_pos_token(token) {
            clauses.push(PlayerQueryClause::PosMask(bit, code.to_owned()));
            continue;
        }
        if token.eq_ignore_ascii_case("free") {
            clauses.push(PlayerQueryClause::FreeAgent);
            continue;
        }
        if token.eq_ignore_ascii_case("pro") {
            clauses.push(PlayerQueryClause::ProMentality);
            continue;
        }
        text_parts.push(token);
    }

    ParsedPlayerQuery {
        text_folded: fold_search_text(&text_parts.join(" ")),
        clauses,
    }
}

/// Compact Staff Smart Query parser (`ca>=150 pa>=160 att>=16 det>=15 free exp<=12m`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::live) enum StaffQueryClause {
    Ca(CmpOp, i16),
    Pa(CmpOp, i16),
    Age(CmpOp, u32),
    WageGbp(CmpOp, i32),
    ContractMonths(CmpOp, i32),
    FreeAgent,
    Attr(usize, CmpOp, u8),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::live) struct ParsedStaffQuery {
    pub text_raw: String,
    pub clauses: Vec<StaffQueryClause>,
}

fn resolve_staff_attr_alias(k: &str) -> Option<usize> {
    let key = match k {
        "att" | "attacking" => "attacking",
        "def" | "defending" => "defending",
        "fit" | "fitness" => "fitness",
        "gk" | "goalkeepers" => "goalkeepers",
        "man" | "manmanagement" | "man_management" => "man_management",
        "men" | "mental" => "mental",
        "tac" | "tactical" => "tactical",
        "tec" | "technical" => "technical",
        "wwy" | "youngsters" | "working_with_youngsters" => "working_with_youngsters",
        "adp" | "adaptability" => "adaptability",
        "det" | "determination" => "determination",
        "jpa" | "judging_ability" => "judging_ability",
        "jpp" | "judging_potential" => "judging_potential",
        "dis" | "discipline" | "level_of_discipline" => "level_of_discipline",
        "mot" | "motivating" => "motivating",
        "phy" | "physio" | "physiotherapy" => "physiotherapy",
        "tk" | "tacticalknowledge" | "tactical_knowledge" => "tactical_knowledge",
        "pro" | "professionalism" | "p_professionalism" => "p_professionalism",
        _ => "",
    };
    if !key.is_empty() {
        return staff_attr_index(key);
    }
    STAFF_ATTR_CATALOG
        .iter()
        .position(|d| d.key.eq_ignore_ascii_case(k))
}

pub(in crate::ui::live) fn parse_staff_smart_query(raw: &str) -> ParsedStaffQuery {
    let mut text_parts = Vec::new();
    let mut clauses = Vec::new();
    for token in raw.split_whitespace() {
        if let Some((lhs, op, rhs)) = split_comparison(token) {
            let k = lhs.to_ascii_lowercase();
            let parsed = match k.as_str() {
                "ca" => rhs.parse::<i16>().ok().map(|v| StaffQueryClause::Ca(op, v)),
                "pa" => rhs.parse::<i16>().ok().map(|v| StaffQueryClause::Pa(op, v)),
                "age" => rhs
                    .parse::<u32>()
                    .ok()
                    .map(|v| StaffQueryClause::Age(op, v)),
                "wage" => parse_money_token(rhs).map(|v| StaffQueryClause::WageGbp(op, v)),
                "exp" | "contract" => {
                    parse_months_token(rhs).map(|m| StaffQueryClause::ContractMonths(op, m))
                }
                _ => resolve_staff_attr_alias(&k).and_then(|idx| {
                    rhs.parse::<u8>()
                        .ok()
                        .filter(|&v| v <= 20)
                        .map(|v| StaffQueryClause::Attr(idx, op, v))
                }),
            };
            if let Some(cl) = parsed {
                clauses.push(cl);
                continue;
            }
        }
        if token.eq_ignore_ascii_case("free") {
            clauses.push(StaffQueryClause::FreeAgent);
            continue;
        }
        text_parts.push(token);
    }
    ParsedStaffQuery {
        text_raw: text_parts.join(" "),
        clauses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fmrte_style_player_smart_query_and_preserves_plain_text() {
        let q = parse_player_smart_query("ST pace>=16 pa>165 age<=21 exp<=12m val<=15m");
        assert!(q.text_folded.is_empty());
        assert_eq!(q.clauses.len(), 6);
        assert!(matches!(q.clauses[0], PlayerQueryClause::PosMask(_, _)));
        assert!(matches!(
            q.clauses[1],
            PlayerQueryClause::Attr(_, CmpOp::Gte, 16)
        ));
        assert!(matches!(
            q.clauses[2],
            PlayerQueryClause::Pa(CmpOp::Gt, 165)
        ));
        assert!(matches!(
            q.clauses[3],
            PlayerQueryClause::Age(CmpOp::Lte, 21)
        ));
        assert!(matches!(
            q.clauses[4],
            PlayerQueryClause::ContractMonths(CmpOp::Lte, 12)
        ));
        assert!(matches!(
            q.clauses[5],
            PlayerQueryClause::ValueGbp(CmpOp::Lte, 15_000_000)
        ));

        let plain = parse_player_smart_query("Bruno Fernandes");
        assert!(!plain.has_smart_clauses());
        assert_eq!(plain.text_folded, "bruno fernandes");

        let uid_q = parse_player_smart_query("uid:14229525");
        assert_eq!(uid_q.clauses, vec![PlayerQueryClause::Uid(14_229_525)]);
    }

    #[test]
    fn parses_staff_smart_query_shorthand() {
        let q = parse_staff_smart_query("ca>=150 att>=16 jpa>=16 jpp>=16 wwy>=15 dis>=15 free");
        assert!(q.text_raw.is_empty(), "leftover text: {:?}", q.text_raw);
        assert_eq!(q.clauses.len(), 7);
    }
}
