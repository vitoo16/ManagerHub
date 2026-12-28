//! Roster index, diagnostics, bounded search, and staff facets.
use super::model::*;
use crate::{ClubIndex, ObservationMode};
use chrono::{Datelike, NaiveDate};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FamilyDiagnostics {
    pub encountered: usize,
    pub accepted: usize,
    pub duplicates: usize,
    pub rejected: usize,
    pub limit_reached: bool,
    pub marker_unavailable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFamily {
    Player,
    PlayerStaff,
    StandaloneStaff,
    Team,
    Stadium,
    Nation,
    Competition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyCoverage {
    MarkerUnavailable,
    Partial,
    SelectedMappingsExhausted,
}

pub enum PlayerUidLookup<'a> {
    Observed(&'a CandidatePlayer),
    MissingFromPartialIndex,
    MissingFromSelectedMappings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GraphDiagnostics {
    pub player: FamilyDiagnostics,
    pub player_staff: FamilyDiagnostics,
    pub standalone_staff: FamilyDiagnostics,
    pub team: FamilyDiagnostics,
    pub stadium: FamilyDiagnostics,
    pub nation: FamilyDiagnostics,
    pub competition: FamilyDiagnostics,
    pub clubs_indexed: usize,
    pub clubs_conflicted: usize,
    pub player_links_unknown: usize,
    pub player_links_conflicted: usize,
    pub unresolved_player_clubs: usize,
    pub unresolved_staff_clubs: usize,
    pub unresolved_comp_nations: usize,
    pub comp_nation_targets_missing: usize,
    pub team_club_targets_missing: usize,
}

#[cfg(any(windows, test))]
pub(crate) fn insert_player_with_dedup<T>(
    records: &mut std::collections::BTreeMap<u32, (CandidatePlayer, T)>,
    duplicates: &mut std::collections::BTreeSet<u32>,
    diagnostics: &mut GraphDiagnostics,
    duplicate_total: &mut usize,
    record: CandidatePlayer,
    aux: T,
) {
    let uid = record.uid();
    let kind = record.kind();
    let bump = |diag: &mut GraphDiagnostics, k: CandidateKind| match k {
        CandidateKind::Player => diag.player.duplicates += 1,
        CandidateKind::PlayerStaff => diag.player_staff.duplicates += 1,
    };
    if duplicates.contains(&uid) {
        *duplicate_total += 1;
        bump(diagnostics, kind);
    } else if let Some((removed, _)) = records.remove(&uid) {
        // Attribute each colliding record to its own original family.
        duplicates.insert(uid);
        *duplicate_total += 2;
        bump(diagnostics, removed.kind());
        bump(diagnostics, kind);
    } else {
        records.insert(uid, (record, aux));
    }
}

impl GraphDiagnostics {
    /// Total unique person identities without double-counting dual PlayerStaff.
    pub fn unique_persons(&self) -> usize {
        self.player.accepted + self.player_staff.accepted + self.standalone_staff.accepted
    }

    pub fn any_limit_reached(&self) -> bool {
        self.player.limit_reached
            || self.player_staff.limit_reached
            || self.standalone_staff.limit_reached
            || self.team.limit_reached
            || self.stadium.limit_reached
            || self.nation.limit_reached
            || self.competition.limit_reached
    }
}

pub(super) fn contains_ci(haystack: &str, needle_lower: &str, ascii_needle: bool) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if ascii_needle && haystack.is_ascii() {
        let nb = needle_lower.as_bytes();
        let hb = haystack.as_bytes();
        return hb.len() >= nb.len() && hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(needle_lower)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterObservation {
    pub(crate) players: Arc<[CandidatePlayer]>,
    pub(crate) projection: Option<crate::PlayerProjection>,
    pub(crate) human_managers: Vec<ObservedStaff>,
    pub(crate) standalone_staff: Vec<ObservedStaff>,
    pub(crate) stadiums: Vec<ObservedStadium>,
    pub(crate) nations: Vec<ObservedNation>,
    pub(crate) competitions: Vec<ObservedCompetition>,
    pub(crate) teams: Vec<ObservedTeam>,
    pub(crate) clubs: ClubIndex,
    pub(crate) diagnostics: GraphDiagnostics,
    pub(crate) mode: ObservationMode,
    pub(crate) attributes: Vec<AttributeDefinition>,
    pub(crate) positions: Vec<PositionDefinition>,
    pub(crate) attempted_bytes: u64,
    pub(crate) matches: usize,
    pub(crate) rejected: usize,
    pub(crate) duplicate_records: usize,
    pub(crate) read_faults: usize,
    pub(crate) stop: ScanStop,
}

pub struct PlayerPage<'a> {
    pub rows: Vec<&'a CandidatePlayer>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlayerOrder {
    #[default]
    Uid,
    Name,
}

pub struct PlayerSearch {
    pub(super) source: Arc<[CandidatePlayer]>,
    pub(super) query: String,
    pub(super) family: Option<CandidateKind>,
    pub(super) order: PlayerOrder,
}

pub struct PlayerSearchResult {
    pub(super) source: Arc<[CandidatePlayer]>,
    // An unfiltered UID-ordered result pages directly into the canonical index.
    pub(super) matching: Option<Vec<u32>>,
}

impl PlayerSearch {
    pub fn run(
        self,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<PlayerSearchResult, crate::LiveError> {
        use crate::check_cancel;
        check_cancel(cancel)?;
        // Explicit UID queries use the sorted compact identity index directly. Bare
        // numeric queries retain their existing UID-or-name-substring semantics.
        if let Some(exact) = self.query.strip_prefix("uid:") {
            let matching = exact
                .trim()
                .parse::<u32>()
                .ok()
                .and_then(|uid| {
                    self.source
                        .binary_search_by_key(&uid, CandidatePlayer::uid)
                        .ok()
                })
                .filter(|&index| {
                    self.family
                        .is_none_or(|family| self.source[index].kind() == family)
                })
                .map_or_else(Vec::new, |index| vec![index as u32]);
            check_cancel(cancel)?;
            return Ok(PlayerSearchResult {
                source: self.source,
                matching: Some(matching),
            });
        }
        let mut matching = None;
        if !self.query.is_empty() || self.family.is_some() || self.order != PlayerOrder::Uid {
            let mut hits = Vec::new();
            let ascii = self.query.is_ascii();
            let uid = self.query.parse::<u32>().ok();
            for (index, records) in self.source.chunks(1024).enumerate() {
                check_cancel(cancel)?;
                hits.extend(records.iter().enumerate().filter_map(|(offset, player)| {
                    let matches = self.family.is_none_or(|family| player.kind() == family)
                        && (uid == Some(player.uid())
                            || contains_ci(player.name(), &self.query, ascii));
                    matches.then_some((index * 1024 + offset) as u32)
                }));
            }
            if self.order == PlayerOrder::Name {
                // Fold each hit once. The normalized sort keys live only for this query.
                let mut sortable = Vec::with_capacity(hits.len());
                for chunk in hits.chunks(1024) {
                    check_cancel(cancel)?;
                    sortable.extend(
                        chunk.iter().map(|&index| {
                            (self.source[index as usize].name().to_lowercase(), index)
                        }),
                    );
                }
                check_cancel(cancel)?;
                sortable.sort_unstable();
                check_cancel(cancel)?;
                hits = sortable.into_iter().map(|(_, index)| index).collect();
            }
            matching = Some(hits);
        }
        check_cancel(cancel)?;
        Ok(PlayerSearchResult {
            source: self.source,
            matching,
        })
    }
}

impl PlayerSearchResult {
    pub fn page<'a>(
        &self,
        roster: &'a RosterObservation,
        offset: usize,
        limit: usize,
    ) -> Option<PlayerPage<'a>> {
        if !Arc::ptr_eq(&self.source, &roster.players) || limit == 0 || limit > 100 {
            return None;
        }
        let total = self
            .matching
            .as_ref()
            .map_or(roster.players.len(), Vec::len);
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let end = offset.saturating_add(limit).min(total);
        let rows = match &self.matching {
            Some(matching) => matching[offset..end]
                .iter()
                .map(|&index| &roster.players[index as usize])
                .collect(),
            None => roster.players[offset..end].iter().collect(),
        };
        Some(PlayerPage {
            rows,
            total,
            offset,
        })
    }
}

#[derive(Clone, Copy)]
enum StaffSource<'a> {
    Dual(&'a CandidatePlayer),
    Standalone(&'a ObservedStaff),
}

/// Staff projection for either a standalone ACTUAL_NON_PLAYER or the staff
/// facet of a dual PlayerStaff person. No job, coaching, or staff CA/PA
/// inference is performed.
#[derive(Clone, Copy)]
pub struct StaffFacet<'a> {
    source: StaffSource<'a>,
    mode: ObservationMode,
}

impl<'a> StaffFacet<'a> {
    fn from_player(person: &'a CandidatePlayer, mode: ObservationMode) -> Option<Self> {
        (person.kind() == CandidateKind::PlayerStaff).then_some(Self {
            source: StaffSource::Dual(person),
            mode,
        })
    }

    fn from_standalone(staff: &'a ObservedStaff, mode: ObservationMode) -> Self {
        Self {
            source: StaffSource::Standalone(staff),
            mode,
        }
    }

    pub fn kind(self) -> StaffKind {
        match self.source {
            StaffSource::Dual(_) => StaffKind::PlayerStaff,
            StaffSource::Standalone(_) => StaffKind::Standalone,
        }
    }

    pub fn uid(self) -> u32 {
        match self.source {
            StaffSource::Dual(p) => p.uid(),
            StaffSource::Standalone(s) => s.uid(),
        }
    }

    pub fn name(self) -> &'a str {
        match self.source {
            StaffSource::Dual(p) => p.name(),
            StaffSource::Standalone(s) => s.name(),
        }
    }

    /// This link originates in the first contract vector slot; it has not been
    /// classified as a verified staff employer.
    pub fn club(self) -> Option<&'a ClubLink> {
        match self.source {
            StaffSource::Dual(p) => p.club(),
            StaffSource::Standalone(s) => s.club(),
        }
    }

    pub fn birth_date(self) -> Option<NaiveDate> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.birth_date(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.birth_date,
        }
    }

    pub fn calendar_age(self, as_of: NaiveDate) -> Option<u32> {
        let birth = self.birth_date()?;
        if as_of < birth {
            return None;
        }
        let before = (as_of.month(), as_of.day()) < (birth.month(), birth.day());
        u32::try_from(as_of.year() - birth.year() - if before { 1 } else { 0 }).ok()
    }

    pub fn primary_nation(self) -> Option<&'a LinkedObject> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.primary_nation(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.primary_nation.as_ref(),
        }
    }

    pub fn contracts(self) -> Option<&'a ContractObservation> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => Some(p.editor_values()?.contracts()),
            StaffSource::Standalone(s) => Some(&s.editor.as_ref()?.contracts),
        }
    }

    pub fn personality(self) -> Option<PersonalityAttributes> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.personality(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.personality,
        }
    }

    pub fn ability_and_ratings(self) -> Option<crate::StaffAbilityAndRatings> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.staff_data(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.staff_data,
        }
    }
}

pub struct StaffPage<'a> {
    pub rows: Vec<StaffFacet<'a>>,
    pub total: usize,
    pub offset: usize,
}

impl RosterObservation {
    pub fn mode(&self) -> ObservationMode {
        self.mode
    }

    pub fn attribute_definitions(&self) -> &[AttributeDefinition] {
        &self.attributes
    }

    pub fn position_definitions(&self) -> &[PositionDefinition] {
        &self.positions
    }

    pub fn diagnostics(&self) -> &GraphDiagnostics {
        &self.diagnostics
    }

    pub fn family_coverage(&self, family: ObjectFamily) -> FamilyCoverage {
        let diagnostics = match family {
            ObjectFamily::Player => &self.diagnostics.player,
            ObjectFamily::PlayerStaff => &self.diagnostics.player_staff,
            ObjectFamily::StandaloneStaff => &self.diagnostics.standalone_staff,
            ObjectFamily::Team => &self.diagnostics.team,
            ObjectFamily::Stadium => &self.diagnostics.stadium,
            ObjectFamily::Nation => &self.diagnostics.nation,
            ObjectFamily::Competition => &self.diagnostics.competition,
        };
        if diagnostics.marker_unavailable {
            FamilyCoverage::MarkerUnavailable
        } else if self.stop != ScanStop::SelectedMappingsExhausted
            || self.read_faults != 0
            || diagnostics.limit_reached
            || diagnostics.rejected != 0
            || diagnostics.duplicates != 0
        {
            FamilyCoverage::Partial
        } else {
            FamilyCoverage::SelectedMappingsExhausted
        }
    }

    pub fn lookup_player_uid(&self, uid: u32) -> PlayerUidLookup<'_> {
        if let Some(player) = self.player(uid) {
            PlayerUidLookup::Observed(player)
        } else if [ObjectFamily::Player, ObjectFamily::PlayerStaff]
            .into_iter()
            .all(|family| self.family_coverage(family) == FamilyCoverage::SelectedMappingsExhausted)
        {
            PlayerUidLookup::MissingFromSelectedMappings
        } else {
            PlayerUidLookup::MissingFromPartialIndex
        }
    }

    pub fn player(&self, uid: u32) -> Option<&CandidatePlayer> {
        if let Some(player) = self.projection.as_ref().and_then(|rows| rows.player(uid)) {
            return Some(player);
        }
        self.players
            .binary_search_by_key(&uid, CandidatePlayer::uid)
            .ok()
            .map(|i| &self.players[i])
    }

    pub fn prepare_player_search(
        &self,
        query: &str,
        family: Option<CandidateKind>,
        order: PlayerOrder,
    ) -> Option<PlayerSearch> {
        if query.len() > 512 {
            return None;
        }
        Some(PlayerSearch {
            source: Arc::clone(&self.players),
            query: query.trim().to_lowercase(),
            family,
            order,
        })
    }

    /// Snapshot-local convenience for one page. Reuse the query result to navigate.
    pub fn browse(&self, query: &str, offset: usize, limit: usize) -> Option<PlayerPage<'_>> {
        self.prepare_player_search(query, None, PlayerOrder::Uid)?
            .run(&std::sync::atomic::AtomicBool::new(false))
            .ok()?
            .page(self, offset, limit)
    }

    pub fn human_managers(&self) -> &[ObservedStaff] {
        &self.human_managers
    }

    pub fn staff(&self, uid: u32) -> Option<StaffFacet<'_>> {
        if let Some(player) = self.player(uid)
            && let Some(facet) = StaffFacet::from_player(player, self.mode)
        {
            return Some(facet);
        }
        if let Ok(i) = self
            .human_managers
            .binary_search_by_key(&uid, ObservedStaff::uid)
        {
            return Some(StaffFacet::from_standalone(
                &self.human_managers[i],
                self.mode,
            ));
        }
        self.standalone_staff
            .binary_search_by_key(&uid, ObservedStaff::uid)
            .ok()
            .map(|i| StaffFacet::from_standalone(&self.standalone_staff[i], self.mode))
    }

    pub fn staff_count(&self) -> usize {
        self.standalone_staff.len()
            + self
                .players
                .iter()
                .filter(|player| player.kind() == CandidateKind::PlayerStaff)
                .count()
    }

    pub fn standalone_staff(&self) -> &[ObservedStaff] {
        &self.standalone_staff
    }

    /// Paginate retained standalone Staff and dual PlayerStaff records in UID order
    /// via a sorted two-way merge without sorting on every call.
    pub fn browse_staff(&self, query: &str, offset: usize, limit: usize) -> Option<StaffPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |staff: StaffFacet<'_>| {
            query.is_empty() || uid == Some(staff.uid()) || contains_ci(staff.name(), &query, ascii)
        };
        let mut total = 0usize;
        for player in self.players.iter() {
            if let Some(staff) = StaffFacet::from_player(player, self.mode)
                && matches(staff)
            {
                total += 1;
            }
        }
        for staff in &self.standalone_staff {
            if matches(StaffFacet::from_standalone(staff, self.mode)) {
                total += 1;
            }
        }
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let mut dual_iter = self
            .players
            .iter()
            .filter_map(|p| StaffFacet::from_player(p, self.mode))
            .filter(|&s| matches(s))
            .peekable();
        let mut stand_iter = self
            .standalone_staff
            .iter()
            .map(|s| StaffFacet::from_standalone(s, self.mode))
            .filter(|&s| matches(s))
            .peekable();
        let mut rows = Vec::with_capacity(limit.min(total.saturating_sub(offset)));
        let mut seen = 0usize;
        while rows.len() < limit {
            let next = match (dual_iter.peek(), stand_iter.peek()) {
                (Some(d), Some(s)) if d.uid() <= s.uid() => dual_iter.next(),
                (Some(_), Some(_)) => stand_iter.next(),
                (Some(_), None) => dual_iter.next(),
                (None, Some(_)) => stand_iter.next(),
                (None, None) => None,
            };
            let Some(item) = next else {
                break;
            };
            if seen >= offset {
                rows.push(item);
            }
            seen += 1;
        }
        Some(StaffPage {
            rows,
            total,
            offset,
        })
    }

    pub fn stadiums(&self) -> &[ObservedStadium] {
        &self.stadiums
    }

    pub fn stadium(&self, uid: u32) -> Option<&ObservedStadium> {
        self.stadiums
            .binary_search_by_key(&uid, ObservedStadium::uid)
            .ok()
            .map(|i| &self.stadiums[i])
    }

    pub fn browse_stadiums(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<StadiumPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |stadium: &&ObservedStadium| {
            query.is_empty()
                || uid == Some(stadium.uid())
                || contains_ci(stadium.name(), &query, ascii)
        };
        let total = self.stadiums.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .stadiums
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(StadiumPage {
            rows,
            total,
            offset,
        })
    }

    pub fn nations(&self) -> &[ObservedNation] {
        &self.nations
    }

    pub fn nation(&self, uid: u32) -> Option<&ObservedNation> {
        self.nations
            .binary_search_by_key(&uid, ObservedNation::uid)
            .ok()
            .map(|i| &self.nations[i])
    }

    pub fn browse_nations(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<NationPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |nation: &&ObservedNation| {
            query.is_empty()
                || uid == Some(nation.uid())
                || contains_ci(nation.name(), &query, ascii)
        };
        let total = self.nations.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .nations
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(NationPage {
            rows,
            total,
            offset,
        })
    }

    pub fn competitions(&self) -> &[ObservedCompetition] {
        &self.competitions
    }

    pub fn competition(&self, uid: u32) -> Option<&ObservedCompetition> {
        self.competitions
            .binary_search_by_key(&uid, ObservedCompetition::uid)
            .ok()
            .map(|i| &self.competitions[i])
    }

    pub fn browse_competitions(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Option<CompetitionPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |comp: &&ObservedCompetition| {
            query.is_empty()
                || uid == Some(comp.uid())
                || contains_ci(comp.name(), &query, ascii)
                || comp
                    .short_name()
                    .is_some_and(|s| contains_ci(s, &query, ascii))
        };
        let total = self.competitions.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .competitions
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(CompetitionPage {
            rows,
            total,
            offset,
        })
    }

    pub fn teams(&self) -> &[ObservedTeam] {
        &self.teams
    }

    pub fn team(&self, uid: u32) -> Option<&ObservedTeam> {
        self.teams
            .binary_search_by_key(&uid, |team| team.uid())
            .ok()
            .map(|i| &self.teams[i])
    }

    pub fn club_teams(&self, club_uid: u32) -> Vec<ObservedTeam> {
        self.teams
            .iter()
            .copied()
            .filter(|team| team.club_uid() == club_uid)
            .collect()
    }

    pub fn browse_teams(&self, query: &str, offset: usize, limit: usize) -> Option<TeamPage<'_>> {
        if query.len() > 512 || limit == 0 || limit > 100 {
            return None;
        }
        let query = query.trim().to_lowercase();
        let ascii = query.is_ascii();
        let uid = query.parse::<u32>().ok();
        let matches = |team: &&ObservedTeam| {
            query.is_empty()
                || uid == Some(team.uid())
                || uid == Some(team.club_uid())
                || self
                    .clubs
                    .club(team.club_uid())
                    .is_some_and(|club| contains_ci(club.club().name(), &query, ascii))
        };
        let total = self.teams.iter().filter(matches).count();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = self
            .teams
            .iter()
            .filter(matches)
            .skip(offset)
            .take(limit)
            .collect();
        Some(TeamPage {
            rows,
            total,
            offset,
        })
    }

    pub fn ratings(&self, uid: u32) -> Option<impl Iterator<Item = (&AttributeDefinition, u8)>> {
        if self.mode != ObservationMode::EditorPreview
            || self
                .projection
                .as_ref()
                .is_some_and(|projection| !projection.fields().contains(PlayerFields::RATINGS))
        {
            return None;
        }
        self.ratings_for(self.player(uid)?)
    }

    pub fn familiarity(&self, uid: u32) -> Option<impl Iterator<Item = (&PositionDefinition, u8)>> {
        if self.mode != ObservationMode::EditorPreview
            || self
                .projection
                .as_ref()
                .is_some_and(|projection| !projection.fields().contains(PlayerFields::RATINGS))
        {
            return None;
        }
        self.familiarity_for(self.player(uid)?)
    }

    /// Label ratings on a row supplied by this roster or its bound projection batch.
    pub fn ratings_for<'a>(
        &'a self,
        player: &'a CandidatePlayer,
    ) -> Option<impl Iterator<Item = (&'a AttributeDefinition, u8)> + 'a> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        let values = player.editor_values()?;
        Some(self.attributes.iter().zip(values.ratings.iter().copied()))
    }

    /// Label position ratings without looking up an identity-only row.
    pub fn familiarity_for<'a>(
        &'a self,
        player: &'a CandidatePlayer,
    ) -> Option<impl Iterator<Item = (&'a PositionDefinition, u8)> + 'a> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        let values = player.editor_values()?;
        Some(self.positions.iter().zip(values.positions.iter().copied()))
    }

    pub fn clubs(&self) -> &ClubIndex {
        &self.clubs
    }

    /// Only links from the retained candidate cohort, never a full squad.
    pub fn club_players(&self, uid: u32, offset: usize, limit: usize) -> Option<PlayerPage<'_>> {
        if limit == 0 || limit > 100 {
            return None;
        }
        let club = self.clubs.club(uid)?;
        let total = club.player_uids().len();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        let rows = club
            .player_uids()
            .iter()
            .skip(offset)
            .take(limit)
            .map(|uid| self.player(*uid))
            .collect::<Option<Vec<_>>>()?;
        Some(PlayerPage {
            rows,
            total,
            offset,
        })
    }

    pub fn players(&self) -> &[CandidatePlayer] {
        &self.players
    }

    pub fn attempted_bytes(&self) -> u64 {
        self.attempted_bytes
    }

    pub fn matches(&self) -> usize {
        self.matches
    }

    pub fn rejected(&self) -> usize {
        self.rejected
    }

    pub fn duplicate_records(&self) -> usize {
        self.duplicate_records
    }

    pub fn read_faults(&self) -> usize {
        self.read_faults
    }

    pub fn stop(&self) -> ScanStop {
        self.stop
    }
}

#[cfg(feature = "test-fixtures")]
#[derive(Clone)]
pub struct SyntheticPlayerFixture {
    pub uid: u32,
    pub name: String,
    pub kind: CandidateKind,
    pub ratings: Vec<(&'static str, u8)>,
    pub positions: Vec<(&'static str, u8)>,
    pub ability: Option<AbilitySummary>,
    pub club: Option<(u32, String, ClubRelation)>,
    pub birth_date: Option<NaiveDate>,
    pub season_stats: Option<PlayerSeasonStats>,
    pub contracts: ContractObservation,
}

#[cfg(feature = "test-fixtures")]
impl Default for SyntheticPlayerFixture {
    fn default() -> Self {
        Self {
            uid: 1,
            name: "Synthetic Player".into(),
            kind: CandidateKind::Player,
            ratings: Vec::new(),
            positions: Vec::new(),
            ability: None,
            club: None,
            birth_date: None,
            season_stats: None,
            contracts: ContractObservation::Unavailable,
        }
    }
}

#[cfg(feature = "test-fixtures")]
impl ObservedContract {
    pub fn synthetic_for_tests(
        club: Option<(u32, &str)>,
        start_date: Option<NaiveDate>,
        expiry_date: Option<NaiveDate>,
        weekly_wage_gbp: Option<i32>,
    ) -> Self {
        Self {
            club: club.map(|(uid, name)| LinkedObject {
                uid,
                name: name.to_owned(),
            }),
            start_date,
            expiry_date,
            weekly_wage_gbp,
            squad_number: None,
            job_type: None,
            team_status: None,
            happiness: None,
            clauses: Vec::new(),
        }
    }
}

#[cfg(feature = "test-fixtures")]
impl RosterObservation {
    /// Synthetic test-only fixture backed by the canonical FM2013 live profile definitions.
    /// Respects `ObservationMode::Public` isolation identically to live decoding.
    pub fn synthetic_player_fixture(
        mode: ObservationMode,
        fixtures: Vec<SyntheticPlayerFixture>,
    ) -> Self {
        #[derive(serde::Deserialize)]
        struct ProfileDefs {
            attributes: Vec<AttributeDefinition>,
            positions: Vec<PositionDefinition>,
        }
        let defs: ProfileDefs = serde_json::from_str(include_str!(
            "../../../../packages/domain/src/fm2013-live-profile.json"
        ))
        .expect("embedded FM2013 live profile JSON must parse");
        let mut players: Vec<CandidatePlayer> = fixtures
            .into_iter()
            .map(|f| {
                let editor = (mode == ObservationMode::EditorPreview).then(|| {
                    let ratings: [u8; 49] = defs
                        .attributes
                        .iter()
                        .map(|def| {
                            f.ratings
                                .iter()
                                .find(|(k, _)| *k == def.key)
                                .map(|(_, v)| *v)
                                .unwrap_or(0)
                        })
                        .collect::<Vec<_>>()
                        .try_into()
                        .expect("FM2013 live profile has exactly 49 attributes");
                    let positions: [u8; 15] = defs
                        .positions
                        .iter()
                        .map(|def| {
                            f.positions
                                .iter()
                                .find(|(k, _)| *k == def.native_code)
                                .map(|(_, v)| *v)
                                .unwrap_or(0)
                        })
                        .collect::<Vec<_>>()
                        .try_into()
                        .expect("FM2013 live profile has exactly 15 positions");
                    Box::new(EditorValues {
                        ratings_fingerprint: None,
                        ratings,
                        positions,
                        ability: f.ability,
                        hidden: None,
                        personality: None,
                        vitals: None,
                        dynamic: None,
                        active_injuries: Vec::new(),
                        staff_data: None,
                        birth_date: f.birth_date,
                        primary_nation: None,
                        contracts: f.contracts,
                    })
                });
                CandidatePlayer {
                    uid: f.uid,
                    name: f.name,
                    kind: f.kind,
                    club: f.club.map(|(uid, name, relation)| ClubLink {
                        club: LinkedObject { uid, name },
                        relation,
                    }),
                    season_stats: f.season_stats.map(Box::new),
                    editor,
                }
            })
            .collect();
        players.sort_by_key(CandidatePlayer::uid);
        let mut diagnostics = GraphDiagnostics::default();
        for p in &players {
            if p.kind == CandidateKind::PlayerStaff {
                diagnostics.player_staff.encountered += 1;
                diagnostics.player_staff.accepted += 1;
            } else {
                diagnostics.player.encountered += 1;
                diagnostics.player.accepted += 1;
            }
        }
        let matches = players.len();
        let clubs = ClubIndex::build(&players);
        diagnostics.clubs_indexed = clubs.rows().len();
        diagnostics.clubs_conflicted = clubs.conflicted_club_uids();
        diagnostics.player_links_unknown = clubs.unknown_player_links();
        diagnostics.player_links_conflicted = clubs.conflicted_player_links();
        Self {
            players: players.into(),
            projection: None,
            human_managers: Vec::new(),
            standalone_staff: Vec::new(),
            stadiums: Vec::new(),
            nations: Vec::new(),
            competitions: Vec::new(),
            teams: Vec::new(),
            clubs,
            diagnostics,
            mode,
            attributes: defs.attributes,
            positions: defs.positions,
            attempted_bytes: 0,
            matches,
            rejected: 0,
            duplicate_records: 0,
            read_faults: 0,
            stop: ScanStop::SelectedMappingsExhausted,
        }
    }
}
