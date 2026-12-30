//! Indexed player search and unified StaffFacet projections for RosterObservation.
use super::*;

pub(in crate::players) fn contains_ci(
    haystack: &str,
    needle_lower: &str,
    ascii_needle: bool,
) -> bool {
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
    pub(super) fn from_player(person: &'a CandidatePlayer, mode: ObservationMode) -> Option<Self> {
        (person.kind() == CandidateKind::PlayerStaff).then_some(Self {
            source: StaffSource::Dual(person),
            mode,
        })
    }

    pub(super) fn from_standalone(staff: &'a ObservedStaff, mode: ObservationMode) -> Self {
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

    /// Real in-game team assignment (`First Team` / `U23-U21-Reserves` / `U18-U19`),
    /// decoded directly from the staff member's contracted `TEAM` object.
    pub fn team_membership(self) -> Option<PlayerTeamMembership> {
        match self.source {
            StaffSource::Dual(p) => p.team_membership(),
            StaffSource::Standalone(s) => s.team_membership(),
        }
    }

    pub fn world(self) -> crate::FootballWorld {
        match self.source {
            StaffSource::Dual(p) => p.world(),
            StaffSource::Standalone(s) => s.world(),
        }
    }

    pub fn board_role(self) -> crate::StaffBoardRole {
        match self.source {
            StaffSource::Dual(_) => crate::StaffBoardRole::FootballStaff,
            StaffSource::Standalone(s) => s.board_role(),
        }
    }

    pub fn is_board_executive(self) -> bool {
        self.board_role().is_board_executive()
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

    pub fn roles(self) -> Option<crate::StaffRoles> {
        if self.mode != ObservationMode::EditorPreview {
            return None;
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values()?.staff_roles(),
            StaffSource::Standalone(s) => s.editor.as_ref()?.staff_roles,
        }
    }

    /// Spoken languages decoded from `person + 188` in Editor mode.
    pub fn spoken_languages(self) -> &'a [crate::SpokenLanguage] {
        if self.mode != ObservationMode::EditorPreview {
            return &[];
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values().map_or(&[], |e| e.spoken_languages()),
            StaffSource::Standalone(s) => s
                .editor
                .as_ref()
                .map_or(&[], |e| e.spoken_languages.as_slice()),
        }
    }

    /// Human-meaningful relations decoded from `*(person + 116)` in Editor mode.
    pub fn relations(self) -> &'a [crate::PersonRelation] {
        if self.mode != ObservationMode::EditorPreview {
            return &[];
        }
        match self.source {
            StaffSource::Dual(p) => p.editor_values().map_or(&[], |e| e.relations()),
            StaffSource::Standalone(s) => s.editor.as_ref().map_or(&[], |e| e.relations.as_slice()),
        }
    }

    /// Active primary contract job role decoded from `contract + 12`, if observed in Editor mode.
    pub fn job_type(self) -> Option<crate::StaffJobType> {
        let ContractObservation::Observed(rows) = self.contracts()? else {
            return None;
        };
        rows.first()
            .and_then(|c| c.job_type())
            .map(crate::StaffJobType::from_raw)
    }
}

pub struct StaffPage<'a> {
    pub rows: Vec<StaffFacet<'a>>,
    pub total: usize,
    pub offset: usize,
}
