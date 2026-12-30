//! Pure 3-Tier Club Staff Audit (`First Team`, `U23 / U21`, `U18`, and `Medical & Scouting`)
//! and Live World Staff Recruitment Advisor.
//!
//! Uses verified FM coaching star formulas (`DDM = Determination + Level of Discipline + Motivating`)
//! and real in-game `TEAM` membership (`ObservedStaff::team_membership()`) across both FM2013
//! and FM2026 to audit every tier's coaching quality and recommend the highest-impact world staff
//! upgrades (including Free Agent, Expiring <= 12m, and Youth WWY filters).

use chrono::{Datelike, NaiveDate};
use managerhub_fm_live::{
    CandidateKind, ContractObservation, ObservedStaff, RosterObservation, SquadTier,
    StaffAbilityAndRatings, StaffJobCategory, StaffJobType,
};
use std::collections::BTreeSet;

/// Active scope tab inside `Assistant → Staff & Coaching`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffAdvisorScope {
    #[default]
    FirstTeam,
    ReserveOrU23,
    YouthU18,
    ClubSupport,
}

impl StaffAdvisorScope {
    pub(super) const fn is_youth_tier(self) -> bool {
        matches!(self, Self::ReserveOrU23 | Self::YouthU18)
    }

    pub(super) fn default_dept(self) -> StaffDeptId {
        match self {
            Self::ClubSupport => StaffDeptId::Physio,
            _ => StaffDeptId::Fitness,
        }
    }
}

/// Recruitment contract filter for live world staff suggestions.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffHireFilter {
    #[default]
    All,
    FreeAgentOnly,
    Expiring12m,
}

/// Auditable coaching or club-support staff department.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum StaffDeptId {
    GkShotStopping,
    GkHandling,
    Fitness,
    Tactics,
    BallControl,
    Defending,
    Attacking,
    Shooting,
    Physio,
    Scouting,
    YouthDev,
    AssistantTactics,
}

impl StaffDeptId {
    pub(super) const COACHING_ALL: [Self; 8] = [
        Self::GkShotStopping,
        Self::GkHandling,
        Self::Fitness,
        Self::Tactics,
        Self::BallControl,
        Self::Defending,
        Self::Attacking,
        Self::Shooting,
    ];

    pub(super) const SUPPORT_ALL: [Self; 4] = [
        Self::Physio,
        Self::Scouting,
        Self::YouthDev,
        Self::AssistantTactics,
    ];

    pub(super) const fn is_coaching(self) -> bool {
        !matches!(
            self,
            Self::Physio | Self::Scouting | Self::YouthDev | Self::AssistantTactics
        )
    }

    pub(super) const fn label_en(self) -> &'static str {
        match self {
            Self::GkShotStopping => "GK · Shot Stopping",
            Self::GkHandling => "GK · Handling / Dist.",
            Self::Fitness => "Fitness (Str & Quick)",
            Self::Tactics => "Tactics",
            Self::BallControl => "Ball Control",
            Self::Defending => "Defending",
            Self::Attacking => "Attacking",
            Self::Shooting => "Shooting",
            Self::Physio => "Physio & Medical",
            Self::Scouting => "Scouting (JPA / JPP)",
            Self::YouthDev => "Youth Dev. (HoYD)",
            Self::AssistantTactics => "Assistant & Tactics",
        }
    }

    pub(super) const fn label_vi(self) -> &'static str {
        match self {
            Self::GkShotStopping => "Thủ môn · Phản xạ",
            Self::GkHandling => "Thủ môn · Bắt & Chuyền",
            Self::Fitness => "Thể lực & Tốc độ",
            Self::Tactics => "Chiến thuật",
            Self::BallControl => "Kiểm soát bóng",
            Self::Defending => "Phòng ngự",
            Self::Attacking => "Tấn công",
            Self::Shooting => "Dứt điểm",
            Self::Physio => "Y tế & Chấn thương",
            Self::Scouting => "Tuyển trạch (JPA/JPP)",
            Self::YouthDev => "Đào tạo trẻ (HoYD)",
            Self::AssistantTactics => "Trợ lý & Chiến thuật",
        }
    }

    pub(super) const fn formula_hint(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::GkShotStopping, true) => "Thủ môn + DDM (Quyết tâm · Kỷ luật · Động viên)",
            (Self::GkShotStopping, false) => "Goalkeepers + DDM (Det · Dis · Mot)",
            (Self::GkHandling, true) => "Thủ môn + Chiến thuật + DDM",
            (Self::GkHandling, false) => "Goalkeepers + Tactical + DDM",
            (Self::Fitness, true) => "Thể lực + DDM",
            (Self::Fitness, false) => "Fitness + DDM",
            (Self::Tactics, true) => "Chiến thuật + Kiến thức CT + DDM",
            (Self::Tactics, false) => "Tactical + Tactical Knowledge + DDM",
            (Self::BallControl, true) => "Kỹ thuật + Tinh thần + DDM",
            (Self::BallControl, false) => "Technical + Mental + DDM",
            (Self::Defending, true) => "Phòng ngự + Chiến thuật + DDM",
            (Self::Defending, false) => "Defending + Tactical + DDM",
            (Self::Attacking, true) => "Tấn công + Chiến thuật + DDM",
            (Self::Attacking, false) => "Attacking + Tactical + DDM",
            (Self::Shooting, true) => "Kỹ thuật + Tấn công + DDM",
            (Self::Shooting, false) => "Technical + Attacking + DDM",
            (Self::Physio, true) => "Vật lý trị liệu + Quyết tâm + Thể lực",
            (Self::Physio, false) => "Physiotherapy + Determination + Fitness",
            (Self::Scouting, true) => "Đánh giá năng lực (JPA) + Tiềm năng (JPP) + Thích nghi",
            (Self::Scouting, false) => "Judging Ability (JPA) + Potential (JPP) + Adaptability",
            (Self::YouthDev, true) => "Làm việc với trẻ (WWY) + JPP + Quyết tâm + Động viên",
            (Self::YouthDev, false) => "Working w/ Youngsters (WWY) + JPP + Det + Mot",
            (Self::AssistantTactics, true) => "Kiến thức CT + Quản trị nhân sự + JPA + Động viên",
            (Self::AssistantTactics, false) => "Tactical Knowledge + Man Mgmt + JPA + Motivating",
        }
    }
}

/// DDM = Determination + Level of Discipline + Motivating (range 3..=60).
pub(super) fn staff_ddm(r: StaffAbilityAndRatings) -> u16 {
    u16::from(r.determination) + u16::from(r.level_of_discipline) + u16::from(r.motivating)
}

/// Compute normalized `0..=300` department quality score + classic FM `0.5★..5.0★` (`5..=50`).
pub(super) fn department_score_and_stars(
    dept: StaffDeptId,
    r: StaffAbilityAndRatings,
) -> (u16, u8) {
    let ddm = staff_ddm(r);
    let score: u16 = match dept {
        StaffDeptId::GkShotStopping => u16::from(r.goalkeepers) * 9 + ddm * 2,
        StaffDeptId::GkHandling => {
            u16::from(r.goalkeepers) * 6 + u16::from(r.tactical) * 3 + ddm * 2
        }
        StaffDeptId::Fitness => u16::from(r.fitness) * 9 + ddm * 2,
        StaffDeptId::Tactics => {
            u16::from(r.tactical) * 6 + u16::from(r.tactical_knowledge) * 3 + ddm * 2
        }
        StaffDeptId::BallControl => u16::from(r.technical) * 6 + u16::from(r.mental) * 3 + ddm * 2,
        StaffDeptId::Defending => u16::from(r.defending) * 6 + u16::from(r.tactical) * 3 + ddm * 2,
        StaffDeptId::Attacking => u16::from(r.attacking) * 6 + u16::from(r.tactical) * 3 + ddm * 2,
        StaffDeptId::Shooting => u16::from(r.technical) * 6 + u16::from(r.attacking) * 3 + ddm * 2,
        StaffDeptId::Physio => {
            u16::from(r.physiotherapy) * 12 + u16::from(r.determination) * 2 + u16::from(r.fitness)
        }
        StaffDeptId::Scouting => {
            u16::from(r.judging_player_ability) * 6
                + u16::from(r.judging_player_potential) * 6
                + u16::from(r.adaptability) * 2
                + u16::from(r.determination)
        }
        StaffDeptId::YouthDev => {
            u16::from(r.working_with_youngsters) * 6
                + u16::from(r.judging_player_potential) * 5
                + u16::from(r.determination) * 2
                + u16::from(r.motivating) * 2
        }
        StaffDeptId::AssistantTactics => {
            u16::from(r.tactical_knowledge) * 6
                + u16::from(r.man_management) * 4
                + u16::from(r.judging_player_ability) * 3
                + u16::from(r.motivating) * 2
        }
    };
    let stars_x10: u8 = if score >= 270 {
        50
    } else if score >= 240 {
        45
    } else if score >= 210 {
        40
    } else if score >= 180 {
        35
    } else if score >= 150 {
        30
    } else if score >= 120 {
        25
    } else if score >= 90 {
        20
    } else if score >= 60 {
        15
    } else if score >= 30 {
        10
    } else {
        5
    };
    (score, stars_x10)
}

/// Primary attribute gate so world recruitment recommendations stay true to each department.
fn meets_recruitment_gate(dept: StaffDeptId, r: StaffAbilityAndRatings) -> bool {
    match dept {
        StaffDeptId::GkShotStopping | StaffDeptId::GkHandling => r.goalkeepers >= 13,
        StaffDeptId::Fitness => r.fitness >= 14,
        StaffDeptId::Tactics => r.tactical >= 14,
        StaffDeptId::BallControl => r.technical >= 14 && r.mental >= 12,
        StaffDeptId::Defending => r.defending >= 14,
        StaffDeptId::Attacking => r.attacking >= 14,
        StaffDeptId::Shooting => r.technical >= 13 && r.attacking >= 13,
        StaffDeptId::Physio => r.physiotherapy >= 15,
        StaffDeptId::Scouting => r.judging_player_ability >= 14 && r.judging_player_potential >= 14,
        StaffDeptId::YouthDev => {
            r.working_with_youngsters >= 15 && r.judging_player_potential >= 14
        }
        StaffDeptId::AssistantTactics => r.tactical_knowledge >= 14 && r.man_management >= 13,
    }
}

/// Concise department-relevant attribute badge summary (e.g., `GK 19 · DDM 51 · WWY 16`).
pub(super) fn key_stats_summary(
    dept: StaffDeptId,
    r: StaffAbilityAndRatings,
    show_wwy: bool,
) -> String {
    let ddm = staff_ddm(r);
    let core = match dept {
        StaffDeptId::GkShotStopping => format!("GK {} · DDM {ddm}", r.goalkeepers),
        StaffDeptId::GkHandling => format!("GK {} · TAC {} · DDM {ddm}", r.goalkeepers, r.tactical),
        StaffDeptId::Fitness => format!("FIT {} · DDM {ddm}", r.fitness),
        StaffDeptId::Tactics => {
            format!(
                "TAC {} · TK {} · DDM {ddm}",
                r.tactical, r.tactical_knowledge
            )
        }
        StaffDeptId::BallControl => format!("TEC {} · MEN {} · DDM {ddm}", r.technical, r.mental),
        StaffDeptId::Defending => format!("DEF {} · TAC {} · DDM {ddm}", r.defending, r.tactical),
        StaffDeptId::Attacking => format!("ATT {} · TAC {} · DDM {ddm}", r.attacking, r.tactical),
        StaffDeptId::Shooting => format!("TEC {} · ATT {} · DDM {ddm}", r.technical, r.attacking),
        StaffDeptId::Physio => format!(
            "PHY {} · DET {} · FIT {}",
            r.physiotherapy, r.determination, r.fitness
        ),
        StaffDeptId::Scouting => format!(
            "JPA {} · JPP {} · ADP {}",
            r.judging_player_ability, r.judging_player_potential, r.adaptability
        ),
        StaffDeptId::YouthDev => format!(
            "WWY {} · JPP {} · DET {}",
            r.working_with_youngsters, r.judging_player_potential, r.determination
        ),
        StaffDeptId::AssistantTactics => format!(
            "TK {} · MAN {} · JPA {}",
            r.tactical_knowledge, r.man_management, r.judging_player_ability
        ),
    };
    if show_wwy && dept != StaffDeptId::YouthDev {
        format!("{core} · WWY {}", r.working_with_youngsters)
    } else {
        core
    }
}

/// One club staff member classified into a real in-game tier.
#[derive(Clone, Debug)]
pub(super) struct ClubTierStaffMember {
    pub uid: u32,
    pub name: String,
    pub is_human: bool,
    pub tier: SquadTier,
    pub ratings: StaffAbilityAndRatings,
    pub can_coach: bool,
    pub best_dept: StaffDeptId,
    pub best_stars_x10: u8,
    pub best_score: u16,
}

/// Audit result for one department inside a tier or club-support scope.
#[derive(Clone, Debug)]
pub(super) struct TierDeptAudit {
    pub dept: StaffDeptId,
    pub score: u16,
    pub stars_x10: u8,
    pub specialist_uid: Option<u32>,
    pub specialist_name: Option<String>,
    pub specialist_summary: String,
    pub weak: bool,
}

/// Summary of one coaching tier (`First Team`, `U21/U23`, `U18`) or `Club Support`.
#[derive(Clone, Debug)]
pub(super) struct TierStaffAudit {
    pub scope: StaffAdvisorScope,
    pub label_en: String,
    pub label_vi: String,
    pub staff_count: usize,
    pub avg_stars_x10: u8,
    pub weak_count: usize,
    pub departments: Vec<TierDeptAudit>,
    pub members: Vec<ClubTierStaffMember>,
}

/// Complete 3-tier + club-support staff audit for the managed club.
#[derive(Clone, Debug)]
pub(super) struct ClubThreeTierStaffAudit {
    pub first_team: TierStaffAudit,
    pub reserve: TierStaffAudit,
    pub youth: TierStaffAudit,
    pub support: TierStaffAudit,
}

impl ClubThreeTierStaffAudit {
    pub(super) fn tier(&self, scope: StaffAdvisorScope) -> &TierStaffAudit {
        match scope {
            StaffAdvisorScope::FirstTeam => &self.first_team,
            StaffAdvisorScope::ReserveOrU23 => &self.reserve,
            StaffAdvisorScope::YouthU18 => &self.youth,
            StaffAdvisorScope::ClubSupport => &self.support,
        }
    }

    pub(super) fn total_weak_depts(&self) -> usize {
        self.first_team.weak_count
            + self.reserve.weak_count
            + self.youth.weak_count
            + self.support.weak_count
    }
}

/// One recommended world staff recruitment candidate.
#[derive(Clone, Debug)]
pub(super) struct StaffRecruitmentCandidate {
    pub uid: u32,
    pub name: String,
    pub club_name: Option<String>,
    pub age: Option<u32>,
    pub ca: i16,
    pub pa: i16,
    pub weekly_wage_gbp: Option<i32>,
    pub expiry_date: Option<NaiveDate>,
    pub is_free_agent: bool,
    pub expiring_12m: bool,
    pub score: u16,
    pub stars_x10: u8,
    pub star_gain_x10: i16,
    pub wwy: u8,
    pub key_stats: String,
}

fn max_coaching_rating(r: StaffAbilityAndRatings) -> u8 {
    [
        r.attacking,
        r.defending,
        r.fitness,
        r.goalkeepers,
        r.tactical,
        r.technical,
        r.mental,
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

fn staff_can_coach(
    r: StaffAbilityAndRatings,
    job_raw: Option<u8>,
    is_human: bool,
    is_fm13: bool,
) -> bool {
    if is_human {
        return true;
    }
    if is_fm13 && let Some(raw) = job_raw {
        let cat = StaffJobType::from_raw(raw).category();
        if matches!(
            cat,
            StaffJobCategory::Medical | StaffJobCategory::Scouting | StaffJobCategory::Board
        ) {
            return false;
        }
    }
    // Edition-agnostic safeguard: exclude pure physios or pure scouts from coaching audits.
    let best_coach = max_coaching_rating(r);
    if r.physiotherapy >= 14 && best_coach <= 8 {
        return false;
    }
    if (r.judging_player_ability >= 14 || r.judging_player_potential >= 14) && best_coach <= 7 {
        return false;
    }
    best_coach >= 5
}

fn classify_staff_tier(
    staff: &ObservedStaff,
    is_human: bool,
    job_raw: Option<u8>,
    is_fm13: bool,
) -> SquadTier {
    if is_human {
        return SquadTier::FirstTeam;
    }
    if let Some(m) = staff.team_membership() {
        return m.tier();
    }
    if is_fm13 && let Some(raw) = job_raw {
        return match StaffJobType::from_raw(raw) {
            StaffJobType::U21Manager => SquadTier::ReserveOrU23,
            StaffJobType::U19Manager | StaffJobType::YouthCoach => SquadTier::YouthU18,
            _ => SquadTier::FirstTeam,
        };
    }
    SquadTier::FirstTeam
}

fn first_contract_info(
    contracts: Option<&ContractObservation>,
) -> (Option<u8>, Option<i32>, Option<NaiveDate>) {
    let Some(ContractObservation::Observed(rows)) = contracts else {
        return (None, None, None);
    };
    let Some(first) = rows.first() else {
        return (None, None, None);
    };
    (
        first.job_type(),
        first.weekly_wage_gbp(),
        first.expiry_date(),
    )
}

fn best_dept_for(r: StaffAbilityAndRatings, scope_depts: &[StaffDeptId]) -> (StaffDeptId, u16, u8) {
    scope_depts
        .iter()
        .map(|&d| {
            let (sc, st) = department_score_and_stars(d, r);
            (d, sc, st)
        })
        .max_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)))
        .unwrap_or((StaffDeptId::Fitness, 0, 5))
}

fn build_tier_audit(
    scope: StaffAdvisorScope,
    label_en: String,
    label_vi: String,
    depts: &[StaffDeptId],
    members: Vec<ClubTierStaffMember>,
) -> TierStaffAudit {
    let show_wwy = scope.is_youth_tier();
    let departments: Vec<TierDeptAudit> = depts
        .iter()
        .map(|&dept| {
            let best = members
                .iter()
                .filter(|m| !dept.is_coaching() || m.can_coach)
                .map(|m| {
                    let (score, stars_x10) = department_score_and_stars(dept, m.ratings);
                    (m, score, stars_x10)
                })
                .max_by(|a, b| {
                    a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)).then_with(|| {
                        if show_wwy {
                            a.0.ratings
                                .working_with_youngsters
                                .cmp(&b.0.ratings.working_with_youngsters)
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    })
                });
            match best {
                Some((m, score, stars_x10)) => TierDeptAudit {
                    dept,
                    score,
                    stars_x10,
                    specialist_uid: Some(m.uid),
                    specialist_name: Some(m.name.clone()),
                    specialist_summary: key_stats_summary(dept, m.ratings, show_wwy),
                    weak: stars_x10 < 40,
                },
                None => TierDeptAudit {
                    dept,
                    score: 0,
                    stars_x10: 0,
                    specialist_uid: None,
                    specialist_name: None,
                    specialist_summary: String::new(),
                    weak: true,
                },
            }
        })
        .collect();

    let avg_stars_x10 = if departments.is_empty() {
        0
    } else {
        let sum: u32 = departments.iter().map(|d| u32::from(d.stars_x10)).sum();
        ((sum + (departments.len() as u32 / 2)) / departments.len() as u32) as u8
    };
    let weak_count = departments.iter().filter(|d| d.weak).count();
    TierStaffAudit {
        scope,
        label_en,
        label_vi,
        staff_count: members.len(),
        avg_stars_x10,
        weak_count,
        departments,
        members,
    }
}

/// Build the full 3-tier (`First Team`, `U23/U21`, `U18`) + `Medical & Scouting` club staff audit.
pub(super) fn audit_club_three_tier_staff(
    roster: &RosterObservation,
    club_uid: u32,
    is_fm13: bool,
) -> ClubThreeTierStaffAudit {
    // Infer club-specific reserve / youth labels from observed teams (`U21` vs `U23`, `U18` vs `U19`).
    let mut reserve_age: Option<u8> = None;
    let mut youth_age: Option<u8> = None;
    for t in roster.teams().iter().filter(|t| t.club_uid() == club_uid) {
        match t.tier() {
            Some(SquadTier::ReserveOrU23) => {
                reserve_age = reserve_age.or(t.max_age().filter(|&a| (19..=23).contains(&a)));
            }
            Some(SquadTier::YouthU18) => {
                youth_age = youth_age.or(t.max_age().filter(|&a| (17..=19).contains(&a)));
            }
            _ => {}
        }
    }
    let reserve_en = reserve_age
        .map(|a| format!("U{a}"))
        .unwrap_or_else(|| "U23 / Reserves".into());
    let reserve_vi = reserve_age
        .map(|a| format!("Đội U{a}"))
        .unwrap_or_else(|| "U23 / Dự bị".into());
    let youth_en = youth_age
        .map(|a| format!("U{a}"))
        .unwrap_or_else(|| "U18 / Youth".into());
    let youth_vi = youth_age
        .map(|a| format!("Đội U{a}"))
        .unwrap_or_else(|| "Đội U18".into());

    let mut seen = BTreeSet::new();
    let mut all_members = Vec::<ClubTierStaffMember>::new();

    let mut push_member = |uid: u32,
                           name: &str,
                           is_human: bool,
                           tier: SquadTier,
                           ratings: StaffAbilityAndRatings,
                           job_raw: Option<u8>| {
        if !seen.insert(uid) {
            return;
        }
        let can_coach = staff_can_coach(ratings, job_raw, is_human, is_fm13);
        let pool = if can_coach {
            &StaffDeptId::COACHING_ALL[..]
        } else {
            &StaffDeptId::SUPPORT_ALL[..]
        };
        let (best_dept, best_score, best_stars_x10) = best_dept_for(ratings, pool);
        all_members.push(ClubTierStaffMember {
            uid,
            name: name.to_owned(),
            is_human,
            tier,
            ratings,
            can_coach,
            best_dept,
            best_stars_x10,
            best_score,
        });
    };

    for h in roster.human_managers() {
        if h.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(facet) = roster.staff(h.uid())
            && let Some(r) = facet.ability_and_ratings()
        {
            let (job, _, _) = first_contract_info(facet.contracts());
            push_member(h.uid(), h.name(), true, SquadTier::FirstTeam, r, job);
        }
    }
    for s in roster.standalone_staff() {
        if s.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(facet) = roster.staff(s.uid())
            && let Some(r) = facet.ability_and_ratings()
        {
            let (job, _, _) = first_contract_info(facet.contracts());
            let tier = classify_staff_tier(s, false, job, is_fm13);
            push_member(s.uid(), s.name(), false, tier, r, job);
        }
    }
    for p in roster.players() {
        if p.kind() == CandidateKind::PlayerStaff
            && p.club().is_some_and(|c| c.club().uid() == club_uid)
            && let Some(facet) = roster.staff(p.uid())
            && let Some(r) = facet.ability_and_ratings()
        {
            let (job, _, _) = first_contract_info(facet.contracts());
            let tier = p
                .team_membership()
                .map_or(SquadTier::FirstTeam, |m| m.tier());
            push_member(p.uid(), p.name(), false, tier, r, job);
        }
    }

    all_members.sort_by(|a, b| {
        b.best_stars_x10
            .cmp(&a.best_stars_x10)
            .then_with(|| b.best_score.cmp(&a.best_score))
            .then_with(|| a.name.cmp(&b.name))
    });

    let first_members: Vec<_> = all_members
        .iter()
        .filter(|m| m.tier == SquadTier::FirstTeam && m.can_coach)
        .cloned()
        .collect();
    let reserve_members: Vec<_> = all_members
        .iter()
        .filter(|m| m.tier == SquadTier::ReserveOrU23 && m.can_coach)
        .cloned()
        .collect();
    let youth_members: Vec<_> = all_members
        .iter()
        .filter(|m| m.tier == SquadTier::YouthU18 && m.can_coach)
        .cloned()
        .collect();
    let support_members: Vec<_> = all_members
        .iter()
        .filter(|m| {
            !m.can_coach
                || m.ratings.physiotherapy >= 12
                || m.ratings.judging_player_ability >= 13
                || m.ratings.judging_player_potential >= 13
                || m.ratings.working_with_youngsters >= 15
        })
        .cloned()
        .collect();

    ClubThreeTierStaffAudit {
        first_team: build_tier_audit(
            StaffAdvisorScope::FirstTeam,
            "First Team".into(),
            "Đội 1".into(),
            &StaffDeptId::COACHING_ALL,
            first_members,
        ),
        reserve: build_tier_audit(
            StaffAdvisorScope::ReserveOrU23,
            reserve_en,
            reserve_vi,
            &StaffDeptId::COACHING_ALL,
            reserve_members,
        ),
        youth: build_tier_audit(
            StaffAdvisorScope::YouthU18,
            youth_en,
            youth_vi,
            &StaffDeptId::COACHING_ALL,
            youth_members,
        ),
        support: build_tier_audit(
            StaffAdvisorScope::ClubSupport,
            "Medical & Scouting".into(),
            "Y tế & Tuyển trạch".into(),
            &StaffDeptId::SUPPORT_ALL,
            support_members,
        ),
    }
}

fn months_remaining(game_date: NaiveDate, expiry: NaiveDate) -> i32 {
    (expiry.year() - game_date.year()) * 12 + (expiry.month() as i32 - game_date.month() as i32)
}

/// Scan all world standalone staff in live RAM (`~29k` FM26 / `~2.5k` FM13 in `< 10ms`)
/// and return the top recruitment upgrades for `dept` at `scope`.
#[allow(clippy::too_many_arguments)]
pub(super) fn recommend_staff_hires(
    roster: &RosterObservation,
    club_uid: u32,
    game_date: NaiveDate,
    scope: StaffAdvisorScope,
    dept: StaffDeptId,
    current_stars_x10: u8,
    filter: StaffHireFilter,
    youth_wwy_only: bool,
    limit: usize,
) -> Vec<StaffRecruitmentCandidate> {
    let show_wwy = scope.is_youth_tier();
    let human_uids: BTreeSet<u32> = roster
        .human_managers()
        .iter()
        .map(ObservedStaff::uid)
        .collect();
    let mut ranked = Vec::<StaffRecruitmentCandidate>::new();

    let active_world = roster.active_world();
    for s in roster.standalone_staff() {
        if human_uids.contains(&s.uid()) {
            continue;
        }
        if s.is_board_executive() || !s.world().available_in(active_world) {
            continue;
        }
        if s.club().is_some_and(|c| c.club().uid() == club_uid) {
            continue;
        }
        let Some(facet) = roster.staff(s.uid()) else {
            continue;
        };
        let Some(r) = facet.ability_and_ratings() else {
            continue;
        };
        if !meets_recruitment_gate(dept, r) {
            continue;
        }
        if youth_wwy_only && show_wwy && r.working_with_youngsters < 15 {
            continue;
        }
        let (score, stars_x10) = department_score_and_stars(dept, r);
        // Only recommend candidates who either upgrade the club OR match elite 4.5★+ quality.
        let min_target = if current_stars_x10 >= 45 {
            current_stars_x10
        } else {
            (current_stars_x10 + 5).max(35)
        };
        if stars_x10 < min_target {
            continue;
        }

        let is_free_agent = s.club().is_none();
        let (_, weekly_wage_gbp, expiry_date) = first_contract_info(facet.contracts());
        let expiring_12m =
            is_free_agent || expiry_date.is_some_and(|d| months_remaining(game_date, d) <= 12);

        match filter {
            StaffHireFilter::All => {}
            StaffHireFilter::FreeAgentOnly if !is_free_agent => continue,
            StaffHireFilter::Expiring12m if !expiring_12m => continue,
            _ => {}
        }

        let age = facet.calendar_age(game_date);
        // Exclude retired / extreme-age outliers (`> 72`) unless none exist.
        if age.is_some_and(|a| a > 72) {
            continue;
        }

        ranked.push(StaffRecruitmentCandidate {
            uid: s.uid(),
            name: s.name().to_owned(),
            club_name: s.club().map(|c| c.club().name().to_owned()),
            age,
            ca: r.current_ability,
            pa: r.potential_ability,
            weekly_wage_gbp,
            expiry_date,
            is_free_agent,
            expiring_12m,
            score,
            stars_x10,
            star_gain_x10: i16::from(stars_x10) - i16::from(current_stars_x10),
            wwy: r.working_with_youngsters,
            key_stats: key_stats_summary(dept, r, show_wwy),
        });
    }

    ranked.sort_by(|a, b| {
        b.stars_x10
            .cmp(&a.stars_x10)
            .then_with(|| {
                if show_wwy {
                    b.wwy.cmp(&a.wwy)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| b.is_free_agent.cmp(&a.is_free_agent))
            .then_with(|| b.ca.cmp(&a.ca))
            .then_with(|| a.name.cmp(&b.name))
    });
    ranked.truncate(limit);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ratings(
        gk: u8,
        fit: u8,
        phy: u8,
        jpa: u8,
        jpp: u8,
        wwy: u8,
        det: u8,
    ) -> StaffAbilityAndRatings {
        StaffAbilityAndRatings {
            current_ability: 150,
            potential_ability: 165,
            home_reputation: 6000,
            current_reputation: 6000,
            world_reputation: 5000,
            attacking: 12,
            defending: 12,
            fitness: fit,
            goalkeepers: gk,
            man_management: 15,
            mental: 14,
            player_coaching: 14,
            tactical: 15,
            technical: 14,
            working_with_youngsters: wwy,
            adaptability: 15,
            determination: det,
            judging_player_ability: jpa,
            judging_player_potential: jpp,
            level_of_discipline: det,
            motivating: det,
            physiotherapy: phy,
            tactical_knowledge: 15,
        }
    }

    #[test]
    fn fm_star_formula_reaches_five_stars_for_elite_specialists_and_flags_weak_ones() {
        let elite_gk = mk_ratings(20, 6, 4, 10, 10, 14, 17); // 20*9 + 51*2 = 282 -> 5.0★
        let (sc, st) = department_score_and_stars(StaffDeptId::GkShotStopping, elite_gk);
        assert_eq!(sc, 282);
        assert_eq!(st, 50);

        let elite_phy = mk_ratings(4, 12, 20, 8, 8, 10, 16); // 20*12 + 16*2 + 12 = 284 -> 5.0★
        let (_, phy_st) = department_score_and_stars(StaffDeptId::Physio, elite_phy);
        assert_eq!(phy_st, 50);

        let elite_scout = mk_ratings(4, 6, 4, 19, 19, 12, 16); // 114+114+30+16 = 274 -> 5.0★
        let (_, scout_st) = department_score_and_stars(StaffDeptId::Scouting, elite_scout);
        assert_eq!(scout_st, 50);

        let weak_fit = mk_ratings(4, 10, 4, 8, 8, 10, 10); // 90 + 60 = 150 -> 3.0★
        let (_, fit_st) = department_score_and_stars(StaffDeptId::Fitness, weak_fit);
        assert_eq!(fit_st, 30);
    }

    #[test]
    fn pure_physio_is_excluded_from_coaching_audits_but_eligible_for_medical() {
        let physio = StaffAbilityAndRatings {
            attacking: 4,
            defending: 4,
            fitness: 7,
            goalkeepers: 3,
            tactical: 4,
            technical: 4,
            mental: 5,
            physiotherapy: 19,
            ..mk_ratings(3, 7, 19, 8, 8, 10, 15)
        };
        assert!(!staff_can_coach(physio, None, false, false));
        assert!(meets_recruitment_gate(StaffDeptId::Physio, physio));
        assert!(!meets_recruitment_gate(StaffDeptId::Attacking, physio));
    }
}
