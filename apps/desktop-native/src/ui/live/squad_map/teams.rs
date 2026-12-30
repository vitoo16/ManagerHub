//! Per-club real squad partitioning (`First Team` | `U23 / U21 / Reserves` | `U18 / U19` | `All`)
//! decoded strictly from live FM2013/FM2026 `TEAM` membership (`PlayerTeamMembership`).

use super::*;
use managerhub_fm_live::{ObservedClub, RosterObservation, SquadTier};

/// Active squad-tier tab inside every Club's Squad view (applies to BOTH Tactical Map & Squad List).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::ui::live) enum SquadTierTab {
    #[default]
    FirstTeam,
    ReserveOrU23,
    YouthU18,
    All,
}

/// Partition of a club's observed players into real in-game teams (`First Team`, `U23/U21/Reserves`, `U18/U19`, `All`).
pub(in crate::ui::live) struct ClubSquadPartition {
    pub first_team_uids: Vec<u32>,
    pub reserve_uids: Vec<u32>,
    pub youth_uids: Vec<u32>,
    pub all_uids: Vec<u32>,
    pub reserve_label: &'static str,
    pub youth_label: &'static str,
    pub has_real_team_split: bool,
}

impl ClubSquadPartition {
    pub(in crate::ui::live) fn build(
        roster: &RosterObservation,
        club: &ObservedClub,
        vi: bool,
    ) -> Self {
        let mut first_team_uids = Vec::new();
        let mut reserve_uids = Vec::new();
        let mut youth_uids = Vec::new();
        let mut all_uids = Vec::with_capacity(club.player_uids().len());
        let mut reserve_label: Option<&'static str> = None;
        let mut youth_label: Option<&'static str> = None;
        let mut decoded_count = 0usize;

        for &uid in club.player_uids() {
            let Some(p) = roster.player(uid) else {
                continue;
            };
            all_uids.push(uid);
            if let Some(m) = p.team_membership() {
                decoded_count += 1;
                match m.tier() {
                    SquadTier::FirstTeam => first_team_uids.push(uid),
                    SquadTier::ReserveOrU23 => {
                        if reserve_label.is_none() {
                            reserve_label = Some(m.short_label(vi));
                        }
                        reserve_uids.push(uid);
                    }
                    SquadTier::YouthU18 => {
                        if youth_label.is_none() {
                            youth_label = Some(m.short_label(vi));
                        }
                        youth_uids.push(uid);
                    }
                }
            }
        }

        // Also inspect club's `ObservedTeam` records to preserve authentic empty-team labels (e.g. U21/U18).
        let club_uid = club.club().uid();
        if reserve_label.is_none() || youth_label.is_none() {
            for t in roster.teams().iter().filter(|t| t.club_uid() == club_uid) {
                let Some(tt) = t.team_type() else { continue };
                let probe = managerhub_fm_live::PlayerTeamMembership {
                    team_uid: t.uid(),
                    team_type: tt,
                    max_age: t.max_age(),
                };
                match probe.tier() {
                    SquadTier::ReserveOrU23 if reserve_label.is_none() => {
                        reserve_label = Some(probe.short_label(vi));
                    }
                    SquadTier::YouthU18 if youth_label.is_none() => {
                        youth_label = Some(probe.short_label(vi));
                    }
                    _ => {}
                }
            }
        }

        let has_real_team_split = decoded_count > 0;
        Self {
            first_team_uids,
            reserve_uids,
            youth_uids,
            all_uids,
            reserve_label: reserve_label.unwrap_or(if vi {
                "U23 / Dự bị"
            } else {
                "U23 / Reserves"
            }),
            youth_label: youth_label.unwrap_or("U18"),
            has_real_team_split,
        }
    }

    /// Resolves the active tab cleanly: prefers `FirstTeam` when real team membership exists,
    /// falling back to `All` only if no team membership was decoded for this club.
    pub(in crate::ui::live) fn resolve_tab(&self, requested: SquadTierTab) -> SquadTierTab {
        if !self.has_real_team_split {
            return SquadTierTab::All;
        }
        if requested == SquadTierTab::FirstTeam && self.first_team_uids.is_empty() {
            return SquadTierTab::All;
        }
        requested
    }

    pub(in crate::ui::live) fn uids_for(&self, tab: SquadTierTab) -> &[u32] {
        match tab {
            SquadTierTab::FirstTeam => &self.first_team_uids,
            SquadTierTab::ReserveOrU23 => &self.reserve_uids,
            SquadTierTab::YouthU18 => &self.youth_uids,
            SquadTierTab::All => &self.all_uids,
        }
    }
}

impl AppView {
    /// Renders the First Team / U23-U21-Reserves / U18-U19 / All squad-tier tabs
    /// at the top of EVERY club's Squad workspace (shared by Tactical Map & Squad List).
    pub(in crate::ui::live) fn render_squad_tier_tabs(
        &self,
        club_uid: u32,
        partition: &ClubSquadPartition,
        active_tier: SquadTierTab,
        is_personal_view: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let tabs: [(SquadTierTab, String, usize); 4] = [
            (
                SquadTierTab::FirstTeam,
                self.t("First Team", "Đội 1").to_owned(),
                partition.first_team_uids.len(),
            ),
            (
                SquadTierTab::ReserveOrU23,
                partition.reserve_label.to_owned(),
                partition.reserve_uids.len(),
            ),
            (
                SquadTierTab::YouthU18,
                partition.youth_label.to_owned(),
                partition.youth_uids.len(),
            ),
            (
                SquadTierTab::All,
                self.t("All Squads", "Tất cả").to_owned(),
                partition.all_uids.len(),
            ),
        ];

        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .pb_1()
            .border_b_1()
            .border_color(cx.theme().border);

        let mut tab_row = div().flex().flex_wrap().items_center().gap_1();
        for (idx, (tier, label, count)) in tabs.into_iter().enumerate() {
            // If no real team split exists for this club, only show All Squads honestly.
            if !partition.has_real_team_split && tier != SquadTierTab::All {
                continue;
            }
            let active = active_tier == tier;
            tab_row = tab_row.child(
                Button::new(("squad-tier-tab", (club_uid as usize) * 8 + idx))
                    .xsmall()
                    .label(format!("{label} ({count})"))
                    .map(|b| if active { b.primary() } else { b.outline() })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.live.squad_map.selected_tiers.insert(club_uid, tier);
                        this.live.personal_squad_selected.clear();
                        if is_personal_view {
                            this.live.personal_squad_offset = 0;
                        } else {
                            this.live.club_players_offset = 0;
                        }
                        cx.notify();
                    })),
            );
        }

        let provenance = if partition.has_real_team_split {
            self.t(
                "Real in-game squad split (First Team / U23-U21 / U18)",
                "Phân đội thật từ game (Đội 1 / U23-U21 / U18)",
            )
        } else {
            self.t(
                "Combined club players (no team-tier split decoded for this club)",
                "Tổng hợp cầu thủ CLB (chưa có phân tầng đội riêng cho CLB này)",
            )
        };

        bar = bar.child(tab_row).child(
            div()
                .text_size(px(10.5))
                .text_color(cx.theme().muted_foreground)
                .child(provenance),
        );
        bar
    }
}
