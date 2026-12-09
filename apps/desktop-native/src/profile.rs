//! Presentation groups for the existing source-qualified entity projection.
//! No additional data source, visibility bypass or edit capability is created here.
use crate::workspace::attribute_tier;
use managerhub_save_session::ReadMode;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ProfileSection {
    Overview,
    Attributes,
    Positions,
    Contract,
    International,
    Roster,
    Finance,
    Facilities,
    Capacity,
    Location,
    Restricted,
}

impl ProfileSection {
    pub(crate) const ORDER: [Self; 11] = [
        Self::Overview,
        Self::Attributes,
        Self::Positions,
        Self::Contract,
        Self::International,
        Self::Roster,
        Self::Finance,
        Self::Facilities,
        Self::Capacity,
        Self::Location,
        Self::Restricted,
    ];
}

fn section_for(kind: &str, key: &str) -> ProfileSection {
    use ProfileSection::*;
    match (kind, key) {
        ("player" | "staff", "attributes") => Attributes,
        ("player", "positions" | "positionSummary" | "leftFoot" | "rightFoot") => Positions,
        ("player" | "staff", "contract")
        | ("player", "isLoanedIn" | "parentClubUid" | "parentClubName") => Contract,
        ("player", "intCaps" | "intGoals") => International,
        ("club", "playerCount" | "staffCount") => Roster,
        (
            "club",
            "financeType"
            | "balanceGbp"
            | "transferBudgetGbp"
            | "transferBudgetSeasonGbp"
            | "weeklyWageBillGbp"
            | "weeklyWageBudgetGbp",
        ) => Finance,
        (
            "club",
            "trainingFacilities" | "youthFacilities" | "youthCoaching" | "youthRecruitment",
        ) => Facilities,
        ("stadium", "capacity" | "seatingCapacity" | "expansionCapacity") => Capacity,
        ("stadium", "cityUid" | "cityName" | "latitude" | "longitude") => Location,
        (_, "private") => Restricted,
        _ => Overview,
    }
}

#[derive(Default)]
pub(crate) struct DetailRows {
    pub(crate) name: String,
    pub(crate) uid: String,
    groups: BTreeMap<ProfileSection, Vec<PropertyRow>>,
}

pub(crate) struct PropertyRow {
    key: String,
    value: Option<String>,
    pub(crate) tier: Option<usize>,
}

impl PropertyRow {
    pub(crate) fn label(&self, vietnamese: bool) -> String {
        let localized = match self.key.as_str() {
            "contract" => Some(("Contract details", "Chi tiết hợp đồng")),
            "contract.clubUid" => Some(("Employer UID", "UID CLB ký hợp đồng")),
            "contract.clubName" => Some(("Employer", "CLB ký hợp đồng")),
            "contract.weeklyWageGbp" => Some(("Weekly wage (GBP)", "Lương tuần (GBP)")),
            "contract.expiresAt" => Some(("Expiry date", "Ngày hết hạn")),
            "contract.joinedAt" => Some(("Joined date", "Ngày gia nhập")),
            "contract.isLoan" => Some(("Loan contract", "Hợp đồng mượn")),
            "contract.jobType" => Some(("Job type (source code)", "Loại công việc (mã nguồn)")),
            "contract.squadNumber" => Some(("Squad number", "Số áo")),
            "isLoanedIn" => Some(("On loan", "Đang được mượn")),
            "parentClubUid" => Some(("Parent club UID", "UID CLB chủ quản")),
            "parentClubName" => Some(("Parent club", "CLB chủ quản")),
            "positionSummary" => Some(("Playing positions", "Vị trí thi đấu")),
            "leftFoot" => Some(("Left foot", "Chân trái")),
            "rightFoot" => Some(("Right foot", "Chân phải")),
            "intCaps" => Some(("International caps", "Số trận đội tuyển")),
            "intGoals" => Some(("International goals", "Bàn thắng đội tuyển")),
            "playerCount" => Some(("Indexed players", "Cầu thủ trong chỉ mục")),
            "staffCount" => Some(("Indexed staff", "Nhân sự trong chỉ mục")),
            "financeType" => Some(("Finance coverage type", "Loại dữ liệu tài chính")),
            "balanceGbp" => Some(("Balance (GBP)", "Số dư (GBP)")),
            "transferBudgetGbp" => Some(("Transfer budget (GBP)", "Ngân sách chuyển nhượng (GBP)")),
            "transferBudgetSeasonGbp" => Some((
                "Season transfer budget (GBP)",
                "Ngân sách chuyển nhượng mùa (GBP)",
            )),
            "weeklyWageBillGbp" => Some(("Weekly wages (GBP)", "Tổng lương tuần (GBP)")),
            "weeklyWageBudgetGbp" => {
                Some(("Weekly wage budget (GBP)", "Ngân sách lương tuần (GBP)"))
            }
            "trainingFacilities" => Some(("Training facilities", "Cơ sở tập luyện")),
            "youthFacilities" => Some(("Youth facilities", "Cơ sở đào tạo trẻ")),
            "youthCoaching" => Some(("Youth coaching", "Huấn luyện trẻ")),
            "youthRecruitment" => Some(("Youth recruitment", "Tuyển trẻ")),
            "capacity" => Some(("Total capacity", "Tổng sức chứa")),
            "seatingCapacity" => Some(("Seated capacity", "Sức chứa ghế ngồi")),
            "expansionCapacity" => Some(("Expansion capacity", "Sức chứa mở rộng")),
            "cityUid" => Some(("City UID", "UID thành phố")),
            "cityName" => Some(("City", "Thành phố")),
            "latitude" => Some(("Latitude", "Vĩ độ")),
            "longitude" => Some(("Longitude", "Kinh độ")),
            _ => None,
        };
        if let Some((en, vi)) = localized {
            return (if vietnamese { vi } else { en }).into();
        }
        friendly(&self.key)
    }

    pub(crate) fn value(&self, vietnamese: bool) -> String {
        self.value.clone().unwrap_or_else(|| {
            (if vietnamese {
                "Chưa xác định"
            } else {
                "Unknown"
            })
            .into()
        })
    }
}

impl DetailRows {
    #[cfg(windows)]
    pub(crate) fn from_inspection(inspection: &crate::workspace::Inspection) -> Self {
        let data = serde_json::to_value(&inspection.detail.detail).unwrap_or(Value::Null);
        Self::from_projected(&data, inspection.detail.mode)
    }

    fn from_projected(data: &Value, mode: ReadMode) -> Self {
        let kind = data["kind"].as_str().unwrap_or("");
        let record = &data["record"];
        let identity = &record["identity"];
        let mut result = Self {
            name: identity["name"].as_str().unwrap_or("—").to_owned(),
            uid: identity["uid"].to_string(),
            ..Self::default()
        };
        if let Some(map) = record.as_object() {
            for (key, value) in map {
                if key == "identity" || (key == "private" && mode != ReadMode::Editor) {
                    continue;
                }
                let section = section_for(kind, key);
                collect_rows(key, value, result.groups.entry(section).or_default(), 0);
            }
        }
        result
    }

    pub(crate) fn rows(&self, section: ProfileSection) -> &[PropertyRow] {
        self.groups.get(&section).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn friendly(key: &str) -> String {
    let mut result = String::new();
    for (i, c) in key.chars().enumerate() {
        if c == '.' || c == '_' {
            result.push(' ');
            continue;
        }
        if c.is_ascii_uppercase() && i != 0 && !result.ends_with(' ') {
            result.push(' ');
        }
        if i == 0 {
            result.extend(c.to_uppercase());
        } else {
            result.push(c);
        }
    }
    result
}

fn collect_rows(key: &str, value: &Value, rows: &mut Vec<PropertyRow>, depth: usize) {
    if rows.len() >= 256 || depth > 5 {
        return;
    }
    match value {
        Value::Object(map) => {
            for (child, value) in map {
                collect_rows(&format!("{key}.{child}"), value, rows, depth + 1);
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                collect_rows(&format!("{key}.{}", index + 1), value, rows, depth + 1);
            }
        }
        _ => {
            let rating = key.starts_with("attributes.")
                || key.starts_with("positions.")
                || key.starts_with("private.hiddenPlaying.")
                || key.starts_with("private.personality.")
                || key == "leftFoot"
                || key == "rightFoot";
            let tier = if rating {
                value.as_i64().and_then(|v| attribute_tier(v, false))
            } else {
                None
            };
            let value = match value {
                Value::Null => None,
                Value::String(value) => Some(value.clone()),
                _ => Some(value.to_string()),
            };
            rows.push(PropertyRow {
                key: key.into(),
                value,
                tier,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn player_groups_do_not_confuse_international_totals_with_season_stats() {
        let data = json!({"kind":"player","record":{
            "identity":{"name":"Fixture", "uid":42}, "fullName":"Fixture",
            "attributes":{"finishing":15}, "positions":{"ST":20},
            "leftFoot":10, "positionSummary":"ST (C)",
            "intCaps":0, "intGoals":2, "contract":{"weeklyWageGbp":null,"expiresAt":"2015-06-30"},
            "private":{"actualCa":150}, "parentClubName":null
        }});
        let view = DetailRows::from_projected(&data, ReadMode::Realism);
        assert_eq!(view.name, "Fixture");
        assert_eq!(view.uid, "42");
        assert_eq!(view.rows(ProfileSection::Overview).len(), 1);
        assert_eq!(view.rows(ProfileSection::Attributes)[0].tier, Some(4));
        assert_eq!(view.rows(ProfileSection::Positions).len(), 3);
        assert_eq!(view.rows(ProfileSection::Contract).len(), 3);
        assert_eq!(
            view.rows(ProfileSection::International)[0].label(false),
            "International caps"
        );
        assert_eq!(
            view.rows(ProfileSection::International)[0].value(false),
            "0"
        );
        assert_eq!(
            view.rows(ProfileSection::International)[1].label(true),
            "Bàn thắng đội tuyển"
        );
        assert!(view.rows(ProfileSection::Restricted).is_empty());
        let wage = view
            .rows(ProfileSection::Contract)
            .iter()
            .find(|r| r.key == "contract.weeklyWageGbp")
            .unwrap();
        assert_eq!(wage.label(true), "Lương tuần (GBP)");
        assert_eq!(wage.value(true), "Chưa xác định");
        let editor = DetailRows::from_projected(&data, ReadMode::Editor);
        assert_eq!(editor.rows(ProfileSection::Restricted).len(), 1);
        assert_eq!(
            editor.rows(ProfileSection::Restricted)[0].value(false),
            "150"
        );
    }

    #[test]
    fn staff_club_and_stadium_offer_only_relevant_groups() {
        let staff = DetailRows::from_projected(
            &json!({"kind":"staff","record":{
                "identity":{"uid":1},"attributes":{"motivating":12},"contract":null,"isHuman":false
            }}),
            ReadMode::Realism,
        );
        assert_eq!(staff.rows(ProfileSection::Attributes).len(), 1);
        assert_eq!(
            staff.rows(ProfileSection::Contract)[0].value(false),
            "Unknown"
        );
        assert!(staff.rows(ProfileSection::Positions).is_empty());
        assert!(staff.rows(ProfileSection::International).is_empty());
        let club = DetailRows::from_projected(
            &json!({"kind":"club","record":{
                "identity":{"uid":2},"yearFounded":1900,"playerCount":0,"staffCount":1,
                "balanceGbp":0,"weeklyWageBudgetGbp":null,"trainingFacilities":15
            }}),
            ReadMode::Realism,
        );
        assert_eq!(club.rows(ProfileSection::Finance).len(), 2);
        assert_eq!(club.rows(ProfileSection::Finance)[0].value(false), "0");
        assert_eq!(club.rows(ProfileSection::Facilities).len(), 1);
        assert_eq!(club.rows(ProfileSection::Roster).len(), 2);
        assert!(club.rows(ProfileSection::Contract).is_empty());
        let stadium = DetailRows::from_projected(
            &json!({"kind":"stadium","record":{
                "identity":{"uid":3},"capacity":10000,"seatingCapacity":9000,"expansionCapacity":12000,
                "cityName":"Fixture city","latitude":null,"ownerClubName":"Fixture club"
            }}),
            ReadMode::Realism,
        );
        assert_eq!(stadium.rows(ProfileSection::Capacity).len(), 3);
        assert_eq!(stadium.rows(ProfileSection::Location).len(), 2);
        assert_eq!(stadium.rows(ProfileSection::Overview).len(), 1);
        assert!(stadium.rows(ProfileSection::Finance).is_empty());
        assert!(stadium.rows(ProfileSection::Attributes).is_empty());
        assert_eq!(ProfileSection::ORDER.len(), 11);
    }
}
