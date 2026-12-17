//! Versioned, address-free season column preferences. This catalogue defines
//! desired public presentation fields, not a claim about the live decoder.
use crate::{
    SessionError,
    artifacts::{lock_catalogue, persist_record, read_record},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

const FILE: &str = "live-stats-layouts.json";
const LOCK: &str = "live-stats-layouts.lock";
const MAX_BYTES: usize = 4096;
pub const MAX_COLUMNS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatKind {
    Player,
    Staff,
    Club,
    Stadium,
}

impl StatKind {
    const fn mask(self) -> u8 {
        match self {
            Self::Player => 1,
            Self::Staff => 2,
            Self::Club => 4,
            Self::Stadium => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    Season,
    ClubTeam,
    Competition,
    Apps,
    Starts,
    SubstituteApps,
    Minutes,
    Goals,
    Assists,
    AverageRating,
    PlayerOfMatch,
    YellowCards,
    RedCards,
    CleanSheets,
    GoalsConceded,
    Saves,
    MatchesManaged,
    ManagerWins,
    ManagerDraws,
    ManagerLosses,
    WinRate,
    Matches,
    Wins,
    Draws,
    Losses,
    GoalsFor,
    GoalsAgainst,
    GoalDifference,
    Points,
    Position,
    HomeAttendance,
    AverageAttendance,
    HostedMatches,
    TotalAttendance,
    PeakAttendance,
    Occupancy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Scope,
    General,
    Attack,
    Discipline,
    Goalkeeping,
    Results,
    Attendance,
}

impl Category {
    pub fn label(self, vi: bool) -> &'static str {
        let (en, local) = match self {
            Self::Scope => ("Scope", "Phạm vi"),
            Self::General => ("General", "Tổng quát"),
            Self::Attack => ("Attacking", "Tấn công"),
            Self::Discipline => ("Discipline", "Kỷ luật"),
            Self::Goalkeeping => ("Goalkeeping", "Thủ môn"),
            Self::Results => ("Results", "Kết quả"),
            Self::Attendance => ("Attendance", "Khán giả"),
        };
        if vi { local } else { en }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MetricSpec {
    pub metric: Metric,
    kinds: u8,
    pub category: Category,
    pub en: &'static str,
    pub vi: &'static str,
    pub unit_en: &'static str,
    pub unit_vi: &'static str,
}

impl MetricSpec {
    pub fn label(&self, vi: bool) -> &'static str {
        if vi { self.vi } else { self.en }
    }
    pub fn unit(&self, vi: bool) -> &'static str {
        if vi { self.unit_vi } else { self.unit_en }
    }
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.en.to_lowercase().contains(&query)
            || self.vi.to_lowercase().contains(&query)
            || self.category.label(false).to_lowercase().contains(&query)
            || self.category.label(true).to_lowercase().contains(&query)
    }
}

const P: u8 = 1;
const S: u8 = 2;
const C: u8 = 4;
const G: u8 = 8;
macro_rules! metric {
    ($id:ident, $kinds:expr, $category:ident, $en:literal, $vi:literal, $unit:literal, $local_unit:literal) => {
        MetricSpec {
            metric: Metric::$id,
            kinds: $kinds,
            category: Category::$category,
            en: $en,
            vi: $vi,
            unit_en: $unit,
            unit_vi: $local_unit,
        }
    };
}
const CATALOGUE: &[MetricSpec] = &[
    metric!(Season, P | S | C | G, Scope, "Season", "Mùa giải", "", ""),
    metric!(
        ClubTeam,
        P | S | G,
        Scope,
        "Club / team",
        "CLB / đội",
        "",
        ""
    ),
    metric!(
        Competition,
        P | S | C | G,
        Scope,
        "Competition",
        "Giải đấu",
        "",
        ""
    ),
    metric!(
        Apps,
        P,
        General,
        "Appearances",
        "Số trận ra sân",
        "matches",
        "trận"
    ),
    metric!(Starts, P, General, "Starts", "Đá chính", "matches", "trận"),
    metric!(
        SubstituteApps,
        P,
        General,
        "Substitute appearances",
        "Vào sân thay người",
        "matches",
        "trận"
    ),
    metric!(Minutes, P, General, "Minutes", "Số phút", "min", "phút"),
    metric!(Goals, P, Attack, "Goals", "Bàn thắng", "goals", "bàn"),
    metric!(Assists, P, Attack, "Assists", "Kiến tạo", "assists", "lần"),
    metric!(
        AverageRating,
        P,
        General,
        "Average rating",
        "Điểm trung bình",
        "rating",
        "điểm"
    ),
    metric!(
        PlayerOfMatch,
        P,
        General,
        "Player of the match",
        "Cầu thủ xuất sắc trận",
        "awards",
        "lần"
    ),
    metric!(
        YellowCards,
        P,
        Discipline,
        "Yellow cards",
        "Thẻ vàng",
        "cards",
        "thẻ"
    ),
    metric!(
        RedCards,
        P,
        Discipline,
        "Red cards",
        "Thẻ đỏ",
        "cards",
        "thẻ"
    ),
    metric!(
        CleanSheets,
        P,
        Goalkeeping,
        "Clean sheets",
        "Giữ sạch lưới",
        "matches",
        "trận"
    ),
    metric!(
        GoalsConceded,
        P,
        Goalkeeping,
        "Goals conceded",
        "Bàn thua",
        "goals",
        "bàn"
    ),
    metric!(Saves, P, Goalkeeping, "Saves", "Cứu thua", "saves", "lần"),
    metric!(
        MatchesManaged,
        S,
        Results,
        "Matches managed",
        "Trận chỉ đạo",
        "matches",
        "trận"
    ),
    metric!(
        ManagerWins,
        S,
        Results,
        "Manager wins",
        "Trận thắng (HLV)",
        "matches",
        "trận"
    ),
    metric!(
        ManagerDraws,
        S,
        Results,
        "Manager draws",
        "Trận hòa (HLV)",
        "matches",
        "trận"
    ),
    metric!(
        ManagerLosses,
        S,
        Results,
        "Manager losses",
        "Trận thua (HLV)",
        "matches",
        "trận"
    ),
    metric!(WinRate, S, Results, "Win rate", "Tỷ lệ thắng", "%", "%"),
    metric!(Matches, C, Results, "Played", "Số trận", "matches", "trận"),
    metric!(Wins, C, Results, "Wins", "Thắng", "matches", "trận"),
    metric!(Draws, C, Results, "Draws", "Hòa", "matches", "trận"),
    metric!(Losses, C, Results, "Losses", "Thua", "matches", "trận"),
    metric!(
        GoalsFor,
        C,
        Results,
        "Goals for",
        "Bàn thắng",
        "goals",
        "bàn"
    ),
    metric!(
        GoalsAgainst,
        C,
        Results,
        "Goals against",
        "Bàn thua",
        "goals",
        "bàn"
    ),
    metric!(
        GoalDifference,
        C,
        Results,
        "Goal difference",
        "Hiệu số",
        "goals",
        "bàn"
    ),
    metric!(Points, C, Results, "Points", "Điểm", "points", "điểm"),
    metric!(
        Position,
        C,
        Results,
        "League position",
        "Hạng",
        "rank",
        "hạng"
    ),
    metric!(
        HomeAttendance,
        C,
        Attendance,
        "Home attendance",
        "Tổng khán giả sân nhà",
        "people",
        "người"
    ),
    metric!(
        AverageAttendance,
        C | G,
        Attendance,
        "Average attendance",
        "Khán giả trung bình",
        "people/match",
        "người/trận"
    ),
    metric!(
        HostedMatches,
        G,
        General,
        "Hosted matches",
        "Số trận tổ chức",
        "matches",
        "trận"
    ),
    metric!(
        TotalAttendance,
        G,
        Attendance,
        "Total attendance",
        "Tổng lượt khán giả",
        "people",
        "người"
    ),
    metric!(
        PeakAttendance,
        G,
        Attendance,
        "Peak attendance",
        "Khán giả cao nhất",
        "people",
        "người"
    ),
    metric!(
        Occupancy,
        G,
        Attendance,
        "Occupancy",
        "Tỷ lệ lấp đầy",
        "%",
        "%"
    ),
];

pub fn catalogue(kind: StatKind) -> impl Iterator<Item = &'static MetricSpec> {
    CATALOGUE
        .iter()
        .filter(move |spec| spec.kinds & kind.mask() != 0)
}

pub fn spec(kind: StatKind, metric: Metric) -> Option<&'static MetricSpec> {
    catalogue(kind).find(|spec| spec.metric == metric)
}

pub fn defaults(kind: StatKind) -> Vec<Metric> {
    use Metric::*;
    match kind {
        StatKind::Player => vec![
            Season,
            ClubTeam,
            Competition,
            Apps,
            Minutes,
            Goals,
            Assists,
            AverageRating,
        ],
        StatKind::Staff => vec![
            Season,
            ClubTeam,
            Competition,
            MatchesManaged,
            ManagerWins,
            ManagerDraws,
            ManagerLosses,
            WinRate,
        ],
        StatKind::Club => vec![
            Season,
            Competition,
            Matches,
            Wins,
            Draws,
            Losses,
            GoalsFor,
            GoalsAgainst,
            Points,
            Position,
        ],
        StatKind::Stadium => vec![
            Season,
            ClubTeam,
            Competition,
            HostedMatches,
            AverageAttendance,
            PeakAttendance,
        ],
    }
}

pub fn validate_columns(kind: StatKind, columns: &[Metric]) -> bool {
    !columns.is_empty()
        && columns.len() <= MAX_COLUMNS
        && columns.iter().copied().collect::<HashSet<_>>().len() == columns.len()
        && columns.iter().all(|metric| spec(kind, *metric).is_some())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
enum Schema {
    #[serde(rename = "managerhub.liveStatsLayouts.v1")]
    V1,
}

/// Persist only stable metric identifiers and order, never source or live data.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layouts {
    schema: Schema,
    player: Vec<Metric>,
    staff: Vec<Metric>,
    club: Vec<Metric>,
    stadium: Vec<Metric>,
}

impl Default for Layouts {
    fn default() -> Self {
        Self {
            schema: Schema::V1,
            player: defaults(StatKind::Player),
            staff: defaults(StatKind::Staff),
            club: defaults(StatKind::Club),
            stadium: defaults(StatKind::Stadium),
        }
    }
}

impl Layouts {
    pub fn columns(&self, kind: StatKind) -> &[Metric] {
        match kind {
            StatKind::Player => &self.player,
            StatKind::Staff => &self.staff,
            StatKind::Club => &self.club,
            StatKind::Stadium => &self.stadium,
        }
    }
    pub fn replace(&mut self, kind: StatKind, columns: Vec<Metric>) -> Result<(), SessionError> {
        if !validate_columns(kind, &columns) {
            return Err(SessionError::InvalidQuery);
        }
        match kind {
            StatKind::Player => self.player = columns,
            StatKind::Staff => self.staff = columns,
            StatKind::Club => self.club = columns,
            StatKind::Stadium => self.stadium = columns,
        }
        Ok(())
    }
    fn valid(&self) -> bool {
        [
            StatKind::Player,
            StatKind::Staff,
            StatKind::Club,
            StatKind::Stadium,
        ]
        .into_iter()
        .all(|kind| validate_columns(kind, self.columns(kind)))
    }
}

/// A dialog-local draft. Dropping it cancels all changes; only a validated
/// replacement can enter the persisted settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnsDraft {
    kind: StatKind,
    columns: Vec<Metric>,
}

impl ColumnsDraft {
    pub fn new(layouts: &Layouts, kind: StatKind) -> Self {
        Self {
            kind,
            columns: layouts.columns(kind).to_vec(),
        }
    }
    pub fn kind(&self) -> StatKind {
        self.kind
    }
    pub fn columns(&self) -> &[Metric] {
        &self.columns
    }
    pub fn add(&mut self, metric: Metric) -> bool {
        if self.columns.len() >= MAX_COLUMNS
            || self.columns.contains(&metric)
            || spec(self.kind, metric).is_none()
        {
            return false;
        }
        self.columns.push(metric);
        true
    }
    pub fn remove(&mut self, metric: Metric) -> bool {
        if self.columns.len() <= 1 {
            return false;
        }
        let Some(index) = self.columns.iter().position(|m| *m == metric) else {
            return false;
        };
        self.columns.remove(index);
        true
    }
    pub fn move_column(&mut self, metric: Metric, earlier: bool) -> bool {
        let Some(index) = self.columns.iter().position(|m| *m == metric) else {
            return false;
        };
        let next = if earlier {
            index.checked_sub(1)
        } else {
            index.checked_add(1)
        };
        let Some(next) = next.filter(|i| *i < self.columns.len()) else {
            return false;
        };
        self.columns.swap(index, next);
        true
    }
    pub fn reset(&mut self) {
        self.columns = defaults(self.kind);
    }
    pub fn apply(self, mut layouts: Layouts) -> Result<Layouts, SessionError> {
        layouts.replace(self.kind, self.columns)?;
        Ok(layouts)
    }
}

pub fn read(root: &Path) -> Result<Option<Layouts>, SessionError> {
    let Some(raw) = read_record(root, &root.join(FILE), MAX_BYTES)? else {
        return Ok(None);
    };
    let value: Layouts = serde_json::from_str(&raw).map_err(|_| SessionError::InvalidQuery)?;
    if !value.valid() {
        return Err(SessionError::InvalidQuery);
    }
    Ok(Some(value))
}

/// Same cross-process lock and atomic record discipline as appearance settings.
pub fn write(
    root: &Path,
    expected: Option<Layouts>,
    value: Layouts,
) -> Result<Layouts, SessionError> {
    if !value.valid() {
        return Err(SessionError::InvalidQuery);
    }
    let _lock = lock_catalogue(root, LOCK)?;
    if read(root)? != expected {
        return Err(SessionError::StorageConflict);
    }
    if expected.as_ref() == Some(&value) {
        return Ok(value);
    }
    let raw = serde_json::to_string(&value).map_err(|_| SessionError::InvalidQuery)?;
    if raw.len() > MAX_BYTES {
        return Err(SessionError::InvalidQuery);
    }
    persist_record(root, &root.join(FILE), &raw, expected.is_none())?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn defaults_and_type_boundaries() {
        let mut layouts = Layouts::default();
        assert!(layouts.valid());
        assert!(layouts.columns(StatKind::Player).contains(&Metric::Goals));
        assert!(layouts.columns(StatKind::Player).contains(&Metric::Assists));
        assert!(spec(StatKind::Staff, Metric::Goals).is_none());
        assert!(spec(StatKind::Stadium, Metric::ManagerWins).is_none());
        assert!(spec(StatKind::Club, Metric::Assists).is_none());
        assert!(
            spec(StatKind::Player, Metric::Assists)
                .unwrap()
                .matches("KIẾN TẠO")
        );
        assert!(
            spec(StatKind::Player, Metric::Assists)
                .unwrap()
                .matches("attacking")
        );
        assert!(
            layouts
                .replace(StatKind::Player, vec![Metric::Goals, Metric::Goals])
                .is_err()
        );
        assert!(layouts.replace(StatKind::Player, vec![]).is_err());
        assert!(
            layouts
                .replace(StatKind::Club, vec![Metric::Goals])
                .is_err()
        );
        assert!(
            layouts
                .replace(StatKind::Player, vec![Metric::Apps; MAX_COLUMNS + 1])
                .is_err()
        );
        layouts
            .replace(StatKind::Player, vec![Metric::Assists, Metric::Goals])
            .unwrap();
        assert_eq!(
            layouts.columns(StatKind::Player),
            &[Metric::Assists, Metric::Goals]
        );
        assert_eq!(
            layouts.columns(StatKind::Club),
            defaults(StatKind::Club).as_slice()
        );
    }

    #[test]
    fn draft_cancel_reorder_reset_and_apply() {
        let original = Layouts::default();
        let mut draft = ColumnsDraft::new(&original, StatKind::Player);
        assert!(!draft.add(Metric::ManagerWins));
        assert!(!draft.add(Metric::Goals));
        assert!(draft.add(Metric::YellowCards));
        assert!(draft.move_column(Metric::YellowCards, true));
        assert!(!draft.move_column(Metric::Season, true));
        assert!(draft.remove(Metric::Assists));
        assert!(
            original
                .columns(StatKind::Player)
                .contains(&Metric::Assists)
        );
        let edited = draft.clone().apply(original.clone()).unwrap();
        assert!(!edited.columns(StatKind::Player).contains(&Metric::Assists));
        assert_eq!(
            edited.columns(StatKind::Staff),
            original.columns(StatKind::Staff)
        );
        draft.reset();
        assert_eq!(draft.apply(original.clone()).unwrap(), original);
    }

    #[test]
    fn persistence_revision_and_corrupt_record_preservation() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("settings-v1");
        let original = Layouts::default();
        assert_eq!(read(&root).unwrap(), None);
        assert!(!root.exists());
        assert_eq!(write(&root, None, original.clone()).unwrap(), original);
        let mut changed = original.clone();
        changed
            .replace(StatKind::Player, vec![Metric::Goals, Metric::Assists])
            .unwrap();
        assert_eq!(
            write(&root, None, changed.clone()),
            Err(SessionError::StorageConflict)
        );
        assert_eq!(
            write(&root, Some(original.clone()), changed.clone()).unwrap(),
            changed
        );
        assert_eq!(read(&root).unwrap(), Some(changed.clone()));
        assert_eq!(
            write(&root, Some(original.clone()), original.clone()),
            Err(SessionError::StorageConflict)
        );
        let raw = fs::read_to_string(root.join(FILE)).unwrap();
        assert!(!raw.contains("uid"));
        assert!(!raw.contains("value"));
        for bad in [
            raw.replace(
                "managerhub.liveStatsLayouts.v1",
                "managerhub.liveStatsLayouts.v2",
            ),
            raw.replace("\"goals\",\"assists\"", "\"goals\",\"goals\""),
            raw.replace("\"goals\",\"assists\"", "\"managerWins\""),
            raw.replace("\"goals\",\"assists\"", "\"actualCa\""),
            raw.replace("\"goals\",\"assists\"", ""),
            "x".repeat(MAX_BYTES + 1),
        ] {
            fs::write(root.join(FILE), &bad).unwrap();
            assert_eq!(read(&root), Err(SessionError::InvalidQuery));
            assert_eq!(
                write(&root, None, original.clone()),
                Err(SessionError::InvalidQuery)
            );
            assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), bad);
        }
    }
}
