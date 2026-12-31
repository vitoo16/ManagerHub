//! Exact-build FM2026 (`26.3.2+2329565`) profile loader and structural validator.

use crate::{AttributeDefinition, LiveError, PositionDefinition};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};

pub(crate) const SUPPORTED_FM26_BUILD: &str = "26.3.2+2329565";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fm26Roots {
    pub current_date_rva: u32,
    pub matchday_manager_rva: u32,
    pub active_human_rva: u32,
    pub person_table_rva: u32,
    pub club_table_rva: u32,
    pub stadium_table_rva: u32,
    pub nation_table_rva: u32,
    pub comp_table_rva: u32,
    pub team_table_rva: u32,
    pub game_db_record_table_rva: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fm26Vtables {
    pub actual_player_base_rva: u32,
    pub actual_player_person_rva: u32,
    pub dual_base_rva: u32,
    pub dual_person_rva: u32,
    pub staff_person_rva: u32,
    pub human_person_rva: u32,
    pub club_rva: u32,
    pub stadium_rva: u32,
    pub nation_rva: u32,
    pub comp_rva: u32,
    pub team_rva: u32,
    pub full_contract_rva: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fm26Profile {
    pub build: String,
    pub host_binary_sha256: String,
    pub game_plugin_sha256: String,
    pub game_plugin_image_size: u32,
    pub roots: Fm26Roots,
    pub vtables: Fm26Vtables,
    pub attributes: Vec<AttributeDefinition>,
    pub positions: Vec<PositionDefinition>,
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn fm26_profile() -> Result<&'static Fm26Profile, LiveError> {
    static CACHED: OnceLock<Result<Fm26Profile, LiveError>> = OnceLock::new();
    CACHED
        .get_or_init(load_fm26_profile)
        .as_ref()
        .map_err(|err| *err)
}

fn load_fm26_profile() -> Result<Fm26Profile, LiveError> {
    let profile: Fm26Profile = serde_json::from_str(include_str!(
        "../../../../../packages/domain/src/fm2026-live-profile.json"
    ))
    .map_err(|_| LiveError::UnsupportedBuild)?;

    if profile.build != SUPPORTED_FM26_BUILD
        || !is_hex64(&profile.host_binary_sha256)
        || !is_hex64(&profile.game_plugin_sha256)
        || profile.game_plugin_image_size < 64 * 1024 * 1024
        || profile.attributes.len() != 49
        || profile.positions.len() != 15
    {
        return Err(LiveError::UnsupportedBuild);
    }

    let img = profile.game_plugin_image_size;
    let rvas = [
        profile.roots.current_date_rva,
        profile.roots.matchday_manager_rva,
        profile.roots.active_human_rva,
        profile.roots.person_table_rva,
        profile.roots.club_table_rva,
        profile.roots.stadium_table_rva,
        profile.roots.nation_table_rva,
        profile.roots.comp_table_rva,
        profile.roots.team_table_rva,
        profile.roots.game_db_record_table_rva,
        profile.vtables.actual_player_base_rva,
        profile.vtables.actual_player_person_rva,
        profile.vtables.dual_base_rva,
        profile.vtables.dual_person_rva,
        profile.vtables.staff_person_rva,
        profile.vtables.human_person_rva,
        profile.vtables.club_rva,
        profile.vtables.stadium_rva,
        profile.vtables.nation_rva,
        profile.vtables.comp_rva,
        profile.vtables.team_rva,
        profile.vtables.full_contract_rva,
    ];
    if rvas
        .iter()
        .any(|&rva| rva == 0 || !rva.is_multiple_of(8) || rva.saturating_add(8) > img)
    {
        return Err(LiveError::UnsupportedBuild);
    }

    let attr_offsets: BTreeSet<u32> = profile.attributes.iter().map(|a| a.offset).collect();
    let pos_offsets: BTreeSet<u32> = profile.positions.iter().map(|p| p.offset).collect();
    if attr_offsets.len() != 49
        || pos_offsets.len() != 15
        || !attr_offsets.iter().all(|o| (351..=404).contains(o))
        || !pos_offsets.iter().all(|o| (336..=350).contains(o))
    {
        return Err(LiveError::UnsupportedBuild);
    }

    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fm26_profile_loads_and_validates() {
        let p = fm26_profile().expect("FM26 profile must load cleanly");
        assert_eq!(p.build, SUPPORTED_FM26_BUILD);
        assert_eq!(p.attributes.len(), 49);
        assert_eq!(p.positions.len(), 15);
        assert_eq!(p.roots.current_date_rva, 0x04DF_3C18);
        assert_eq!(p.roots.matchday_manager_rva, 0x04E3_5E18);
        assert_eq!(p.roots.person_table_rva, 0x04E4_95E0);
        assert_eq!(p.vtables.actual_player_person_rva, 0x0450_9D68);
    }
}
