//! Manager-authored pitch diagnostics and independent reversible alternatives.
use crate::squad::{Formation, slots};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Low,
    Balanced,
    High,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Width {
    Narrow,
    Balanced,
    Wide,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instructions {
    pub width: Width,
    pub tempo: Level,
    pub pressing: Level,
    pub defensive_line: Level,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Placements {
    possession: BTreeMap<String, Point>,
    defending: BTreeMap<String, Point>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub formation: Formation,
    placements: Placements,
    pub instructions: Instructions,
}

impl Scenario {
    pub fn new(formation: Formation) -> Self {
        Self {
            formation,
            placements: Placements {
                possession: BTreeMap::new(),
                defending: BTreeMap::new(),
            },
            instructions: Instructions {
                width: Width::Balanced,
                tempo: Level::Balanced,
                pressing: Level::Balanced,
                defensive_line: Level::Balanced,
            },
        }
    }
    pub fn position(&self, attacking: bool, id: &str) -> Option<Point> {
        slots(self.formation)
            .iter()
            .any(|slot| slot.id == id)
            .then(|| self.point(attacking, id))
    }
    pub fn set_position(&mut self, attacking: bool, id: &str, point: Point) -> bool {
        if !(1..=19).contains(&point.x)
            || !(1..=19).contains(&point.y)
            || !slots(self.formation).iter().any(|slot| slot.id == id)
        {
            return false;
        }
        self.place(attacking, id, point);
        true
    }
    pub fn reset_position(&mut self, attacking: bool, id: &str) {
        let phase = if attacking {
            &mut self.placements.possession
        } else {
            &mut self.placements.defending
        };
        phase.remove(id);
    }

    pub fn valid(&self) -> bool {
        [&self.placements.possession, &self.placements.defending]
            .iter()
            .all(|phase| {
                phase.len() <= 11
                    && phase.iter().all(|(id, p)| {
                        slots(self.formation).iter().any(|s| &s.id == id)
                            && (1..=19).contains(&p.x)
                            && (1..=19).contains(&p.y)
                    })
            })
    }
    fn point(&self, attacking: bool, id: &str) -> Point {
        let phase = if attacking {
            &self.placements.possession
        } else {
            &self.placements.defending
        };
        phase.get(id).copied().unwrap_or_else(|| {
            let slot = slots(self.formation)
                .iter()
                .find(|s| s.id == id)
                .expect("canonical slot");
            Point {
                x: 2 + slot.column * 4,
                y: match slot.row {
                    -1 => 2,
                    0 if self.formation == Formation::FourTwoThreeOne => 6,
                    0 => 4,
                    1 => 10,
                    2 => 15,
                    _ => 19,
                },
            }
        })
    }
    fn place(&mut self, attacking: bool, id: &str, point: Point) {
        let phase = if attacking {
            &mut self.placements.possession
        } else {
            &mut self.placements.defending
        };
        phase.insert(id.to_owned(), point);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    IncompleteXi,
    HighLineLowPress,
    AdvancedFullbacksWithoutCover,
    OpenCentralChannel,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    IncompleteRoleEvidence,
    FlankAdvanceExposure,
    CentralCoverPartnership,
    UncoveredCentralPivot,
    CentralMidfieldCongestion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleFinding {
    pub id: Role,
    pub slot_ids: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Finding {
    Shape { id: Shape },
    Role { finding: RoleFinding },
}
impl Finding {
    fn key(&self) -> String {
        let id = match self {
            Self::Shape { id } => serde_json::json!(id),
            Self::Role { finding } => serde_json::json!(finding.id),
        };
        match self {
            Self::Shape { .. } => format!("shape:{}", id.as_str().expect("enum")),
            Self::Role { finding } => format!(
                "role:{}:{}",
                id.as_str().expect("enum"),
                finding.slot_ids.join(",")
            ),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub finding: Finding,
    pub adjusted: Scenario,
    pub caution_count: usize,
    pub resolved: Vec<String>,
    pub introduced: Vec<Finding>,
    pub target_resolved: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub complete: bool,
    pub shape: Vec<Shape>,
    pub roles: Vec<RoleFinding>,
    pub alternatives: Vec<Alternative>,
}

fn shape(s: &Scenario) -> Vec<Shape> {
    let mut out = vec![];
    let midfield = slots(s.formation)
        .iter()
        .filter(|slot| matches!(slot.position.as_str(), "CM" | "DM"))
        .collect::<Vec<_>>();
    let cover = |attack| {
        midfield.iter().any(|slot| {
            let p = s.point(attack, &slot.id);
            (7..=13).contains(&p.x) && p.y >= 12
        })
    };
    if s.instructions.defensive_line == Level::High && s.instructions.pressing == Level::Low {
        out.push(Shape::HighLineLowPress);
    }
    if ["lb", "rb"]
        .iter()
        .all(|id| i16::from(s.point(false, id).y) - i16::from(s.point(true, id).y) >= 4)
        && !cover(true)
    {
        out.push(Shape::AdvancedFullbacksWithoutCover);
    }
    if s.point(false, "rcb").x.abs_diff(s.point(false, "lcb").x) >= 10 && !cover(false) {
        out.push(Shape::OpenCentralChannel);
    }
    out
}
fn roles(s: &Scenario) -> Vec<RoleFinding> {
    let slots = slots(s.formation);
    let mut out = vec![];
    let mut advancing = vec![];
    let mut add = |id, ids: Vec<String>| out.push(RoleFinding { id, slot_ids: ids });
    for (back, wide) in [("lb", "lw"), ("rb", "rw")] {
        let assigned_roles = |id: &str, role| {
            slots
                .iter()
                .any(|slot| slot.id == id && slot.role_id == role)
        };
        if !assigned_roles(back, "wing-back") || !assigned_roles(wide, "winger") {
            continue;
        }
        let p = s.point(true, back);
        let w = s.point(true, wide);
        if i16::from(s.point(false, back).y) - i16::from(p.y) < 4
            || p.x.abs_diff(w.x) > 4
            || if wide == "lw" { w.x > 6 } else { w.x < 14 }
        {
            continue;
        }
        advancing.push(p.y);
        add(
            Role::FlankAdvanceExposure,
            vec![back.to_owned(), wide.to_owned()],
        );
    }
    let mids = slots
        .iter()
        .filter(|slot| matches!(slot.position.as_str(), "CM" | "DM"))
        .collect::<Vec<_>>();
    if let Some(mid) = mids.iter().find(|slot| {
        let p = s.point(true, &slot.id);
        (7..=13).contains(&p.x) && p.y >= 12 && advancing.iter().any(|depth| p.y > *depth)
    }) {
        add(Role::CentralCoverPartnership, vec![mid.id.clone()]);
    }
    if mids.len() >= 2
        && mids.iter().all(|slot| s.point(true, &slot.id).y <= 8)
        && !mids.iter().any(|slot| {
            let p = s.point(true, &slot.id);
            (7..=13).contains(&p.x) && p.y >= 11
        })
    {
        add(
            Role::UncoveredCentralPivot,
            mids.iter().map(|s| s.id.clone()).collect(),
        );
    }
    let central = slots
        .iter()
        .filter(|slot| matches!(slot.position.as_str(), "CM" | "DM" | "AM"))
        .collect::<Vec<_>>();
    for (i, a) in central.iter().enumerate() {
        for b in &central[i + 1..] {
            let p = s.point(true, &a.id);
            let q = s.point(true, &b.id);
            if (7..=13).contains(&p.x)
                && (7..=13).contains(&q.x)
                && p.y <= 9
                && q.y <= 9
                && p.x.abs_diff(q.x) <= 1
                && p.y.abs_diff(q.y) <= 1
            {
                add(
                    Role::CentralMidfieldCongestion,
                    vec![a.id.clone(), b.id.clone()],
                );
            }
        }
    }
    out
}
fn cautions(shape: &[Shape], roles: &[RoleFinding]) -> Vec<Finding> {
    shape
        .iter()
        .filter(|id| **id != Shape::IncompleteXi)
        .map(|id| Finding::Shape { id: *id })
        .chain(
            roles
                .iter()
                .filter(|f| {
                    matches!(
                        f.id,
                        Role::FlankAdvanceExposure
                            | Role::UncoveredCentralPivot
                            | Role::CentralMidfieldCongestion
                    )
                })
                .map(|f| Finding::Role { finding: f.clone() }),
        )
        .collect()
}
fn adjust(s: &Scenario, finding: &Finding) -> Scenario {
    let mut out = s.clone();
    match finding {
        Finding::Shape {
            id: Shape::HighLineLowPress,
        } => out.instructions.defensive_line = Level::Balanced,
        Finding::Shape {
            id: Shape::AdvancedFullbacksWithoutCover,
        } => {
            let mut p = s.point(true, "rb");
            p.y = s.point(false, "rb").y;
            out.place(true, "rb", p);
        }
        Finding::Shape {
            id: Shape::OpenCentralChannel,
        } => {
            let l = s.point(false, "lcb");
            let mut r = s.point(false, "rcb");
            r.x = (i16::from(l.x) + if r.x >= l.x { 9 } else { -9 }).clamp(1, 19) as u8;
            out.place(false, "rcb", r);
        }
        Finding::Role {
            finding:
                RoleFinding {
                    id: Role::FlankAdvanceExposure,
                    slot_ids,
                },
        } => {
            let id = &slot_ids[0];
            out.place(true, id, s.point(false, id));
        }
        Finding::Role {
            finding:
                RoleFinding {
                    id: Role::UncoveredCentralPivot,
                    ..
                },
        } => {
            let id = if s.formation == Formation::FourThreeThree {
                "cm"
            } else {
                "rdm"
            };
            out.place(
                true,
                id,
                Point {
                    x: s.point(false, id).x.clamp(7, 13),
                    y: 12,
                },
            );
        }
        Finding::Role {
            finding:
                RoleFinding {
                    id: Role::CentralMidfieldCongestion,
                    slot_ids,
                },
        } => {
            let id = &slot_ids[1];
            let mut p = s.point(true, id);
            p.y += 3;
            out.place(true, id, p);
        }
        _ => {}
    }
    out
}

/// Count the very same cautions without simulating each alternative adjustment.
pub fn caution_count(s: &Scenario, complete: bool) -> Option<usize> {
    (complete && s.valid()).then(|| cautions(&shape(s), &roles(s)).len())
}

/// Only an independently validated complete XI permits geometry and role warnings.
pub fn analyze(s: &Scenario, complete: bool) -> Option<Report> {
    if !s.valid() {
        return None;
    }
    if !complete {
        return Some(Report {
            complete,
            shape: vec![Shape::IncompleteXi],
            roles: vec![RoleFinding {
                id: Role::IncompleteRoleEvidence,
                slot_ids: vec![],
            }],
            alternatives: vec![],
        });
    }
    let shape_report = shape(s);
    let role_report = roles(s);
    let baseline = cautions(&shape_report, &role_report);
    let mut alternatives = baseline
        .iter()
        .map(|finding| {
            let adjusted = adjust(s, finding);
            let after = cautions(&shape(&adjusted), &roles(&adjusted));
            Alternative {
                finding: finding.clone(),
                adjusted,
                caution_count: after.len(),
                resolved: baseline
                    .iter()
                    .filter(|f| !after.contains(f))
                    .map(Finding::key)
                    .collect(),
                introduced: after
                    .iter()
                    .filter(|f| !baseline.contains(f))
                    .cloned()
                    .collect(),
                target_resolved: !after.contains(finding),
            }
        })
        .collect::<Vec<_>>();
    alternatives.sort_by(|a, b| {
        a.introduced
            .len()
            .cmp(&b.introduced.len())
            .then(b.resolved.len().cmp(&a.resolved.len()))
            .then(a.finding.key().cmp(&b.finding.key()))
    });
    Some(Report {
        complete,
        shape: shape_report,
        roles: role_report,
        alternatives,
    })
}
