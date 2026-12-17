//! Presentation metadata and typed input parsing for the native draft editor.
//! The field registry and all transaction admission rules remain in Rust core.
use managerhub_domain::drafts::{DraftEntity, DraftKey, DraftValue, registry};
use managerhub_save_session::{BatchRequest, BatchScope, MassField};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Group {
    Ability,
    Profile,
    Contract,
    Positions,
    Technical,
    Mental,
    Physical,
    Goalkeeping,
    Hidden,
    Personality,
    Coaching,
    Specialist,
    Finances,
    Facilities,
    Capacities,
    Other,
}

impl Group {
    pub(crate) fn label(self, vi: bool) -> &'static str {
        let (en, translated) = match self {
            Self::Ability => ("Ability", "Năng lực"),
            Self::Profile => ("Profile", "Hồ sơ"),
            Self::Contract => ("Contract", "Hợp đồng"),
            Self::Positions => ("Positions & feet", "Vị trí và chân"),
            Self::Technical => ("Technical", "Kỹ thuật"),
            Self::Mental => ("Mental", "Tinh thần"),
            Self::Physical => ("Physical", "Thể chất"),
            Self::Goalkeeping => ("Goalkeeping", "Thủ môn"),
            Self::Hidden => ("Hidden playing", "Chỉ số thi đấu ẩn"),
            Self::Personality => ("Personality", "Tính cách"),
            Self::Coaching => ("Coaching", "Huấn luyện"),
            Self::Specialist => ("Specialist", "Chuyên môn"),
            Self::Finances => ("Finances", "Tài chính"),
            Self::Facilities => ("Facilities", "Cơ sở vật chất"),
            Self::Capacities => ("Capacities", "Sức chứa"),
            Self::Other => ("Other", "Khác"),
        };
        if vi { translated } else { en }
    }
}

#[derive(Deserialize)]
struct FieldText {
    en: String,
    vi: String,
    group: Group,
}
type Labels = BTreeMap<DraftEntity, BTreeMap<String, FieldText>>;
fn catalogue() -> &'static Labels {
    static LABELS: OnceLock<Labels> = OnceLock::new();
    LABELS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/draft-labels.json"))
            .expect("Embedded native editor labels must be valid")
    })
}
fn text(kind: DraftEntity, field: &str) -> Option<&'static FieldText> {
    let key = DraftKey::resolve(kind, 0, field)?;
    catalogue().get(&kind)?.get(key.field)
}
pub(crate) fn field_label(kind: DraftEntity, field: &str, vi: bool) -> String {
    text(kind, field).map_or_else(
        || field.into(),
        |label| if vi { &label.vi } else { &label.en }.clone(),
    )
}
pub(crate) fn group(kind: DraftEntity, field: &str) -> Group {
    text(kind, field).map_or(Group::Other, |label| label.group)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MassMode {
    #[default]
    Quick,
    Player,
    Staff,
    Club,
}
impl MassMode {
    pub(crate) fn kind(self) -> DraftEntity {
        match self {
            Self::Quick | Self::Player => DraftEntity::Player,
            Self::Staff => DraftEntity::Staff,
            Self::Club => DraftEntity::Club,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputError {
    Scope,
    Search,
    Club,
    Age,
    Field,
    Value,
}

pub(crate) struct MassInput<'a> {
    pub mode: MassMode,
    pub all: bool,
    pub search: &'a str,
    pub club: &'a str,
    pub age: &'a str,
    pub ca: &'a str,
    pub morale: &'a str,
    pub field: Option<&'a str>,
    pub value: &'a str,
}

impl MassInput<'_> {
    /// UI form admission: parse whole numbers, require explicit scope, and use the
    /// same canonical ranges as the core. The session still validates every request.
    pub(crate) fn request(&self) -> Result<BatchRequest, InputError> {
        let kind = self.mode.kind();
        let search = if self.all { "" } else { self.search.trim() };
        if search.len() > 512 {
            return Err(InputError::Search);
        }
        let club_uid = if self.all || kind == DraftEntity::Club || self.club.trim().is_empty() {
            None
        } else {
            Some(
                self.club
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| InputError::Club)?,
            )
        };
        if !self.all && search.is_empty() && club_uid.is_none() {
            return Err(InputError::Scope);
        }
        let maximum_age = if kind == DraftEntity::Player && !self.age.trim().is_empty() {
            let age = self
                .age
                .trim()
                .parse::<u16>()
                .map_err(|_| InputError::Age)?;
            if !(14..=99).contains(&age) {
                return Err(InputError::Age);
            }
            Some(age)
        } else {
            None
        };
        let mut fields = Vec::new();
        let mut push = |field: &str, raw: &str| -> Result<(), InputError> {
            let spec = registry(kind)
                .get(field)
                .filter(|spec| spec.mass_editable())
                .ok_or(InputError::Field)?;
            let value = raw.trim().parse::<i32>().map_err(|_| InputError::Value)?;
            if !spec.valid(&DraftValue::Number(value)) {
                return Err(InputError::Value);
            }
            fields.push(MassField {
                field: field.into(),
                value,
            });
            Ok(())
        };
        if self.mode == MassMode::Quick {
            for (field, raw) in [("actualCa", self.ca), ("morale", self.morale)] {
                if !raw.trim().is_empty() {
                    push(field, raw)?;
                }
            }
            if fields.is_empty() {
                return Err(InputError::Value);
            }
        } else {
            push(self.field.ok_or(InputError::Field)?, self.value)?;
        }
        Ok(BatchRequest::Mass {
            kind,
            scope: BatchScope {
                all: self.all,
                search: search.into(),
                club_uid,
                maximum_age,
            },
            fields,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_canonical_editor_fields_have_explicit_localized_labels_and_groups() {
        for kind in [
            DraftEntity::Player,
            DraftEntity::Staff,
            DraftEntity::Club,
            DraftEntity::Stadium,
        ] {
            for (field, spec) in registry(kind) {
                let canonical = DraftKey::resolve(kind, 0, field).unwrap();
                let label = text(kind, field).unwrap();
                assert!(!label.en.is_empty() && !label.vi.is_empty());
                assert_ne!(label.group, Group::Other);
                assert!(
                    !label.group.label(true).is_empty() && !label.group.label(false).is_empty()
                );
                assert_eq!(
                    field_label(kind, field, false),
                    field_label(kind, canonical.field, false)
                );
                assert_eq!(group(kind, field), label.group);
                if spec.mass_editable() {
                    assert!(spec.range().is_some());
                }
            }
            assert_eq!(
                catalogue()[&kind].len(),
                registry(kind)
                    .values()
                    .filter(|spec| spec.canonical())
                    .count()
            );
        }
    }
    fn input() -> MassInput<'static> {
        MassInput {
            mode: MassMode::Quick,
            all: false,
            search: "",
            club: "",
            age: "",
            ca: "155",
            morale: "",
            field: None,
            value: "",
        }
    }
    #[test]
    fn mass_form_requires_scope_and_does_not_add_implicit_fields() {
        let mut form = input();
        assert!(matches!(form.request(), Err(InputError::Scope)));
        form.club = "42";
        form.age = "24";
        let BatchRequest::Mass { scope, fields, .. } = form.request().unwrap() else {
            panic!("mass")
        };
        assert_eq!(scope.club_uid, Some(42));
        assert_eq!(scope.maximum_age, Some(24));
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].field, "actualCa");
        form.morale = "21";
        assert!(matches!(form.request(), Err(InputError::Value)));
        form.morale = "20";
        form.all = true;
        form.search = "old";
        let BatchRequest::Mass { scope, fields, .. } = form.request().unwrap() else {
            panic!("mass")
        };
        assert!(scope.all && scope.search.is_empty() && scope.club_uid.is_none());
        assert_eq!(fields.len(), 2);
        form.age = "13";
        assert!(matches!(form.request(), Err(InputError::Age)));
    }
    #[test]
    fn registry_limits_and_non_mass_fields_are_rejected() {
        let mut form = input();
        form.mode = MassMode::Player;
        form.search = "player";
        form.field = Some("squadNumber");
        form.value = "15";
        assert!(matches!(form.request(), Err(InputError::Field)));
        form.field = Some("attributes.punching"); // alias, not independently editable
        assert!(matches!(form.request(), Err(InputError::Field)));
        form.field = Some("actualCa");
        form.value = "201";
        assert!(matches!(form.request(), Err(InputError::Value)));
        form.mode = MassMode::Staff;
        form.field = Some("staffCa");
        form.value = "200";
        assert!(form.request().is_ok());
        form.mode = MassMode::Club;
        form.field = Some("balanceGbp");
        form.value = "-127";
        form.club = "ignored";
        let BatchRequest::Mass { scope, fields, .. } = form.request().unwrap() else {
            panic!("mass")
        };
        assert!(scope.club_uid.is_none());
        assert_eq!(fields[0].value, -127);
    }
}
