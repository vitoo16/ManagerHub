//! Studio-grade Player Hero Header Band:
//! - Left: Circular Facepack Portrait (`gpui::img` + initials fallback) + Large CA/PA badge block
//! - Center: Player Name + Copy + Positions + Club Logo link + Nation + Top 3 Best Roles (`%`)
//! - Right: Compact 8-axis GPU Attribute Radar (eliminating duplication in the Overview tab).

use super::super::*;
use crate::live_review::model_key;
use managerhub_domain::roles::{self, RoleTarget};
use std::collections::BTreeMap;

pub(super) struct TopRoleBadge {
    pub pos: String,
    pub label: String,
    pub score: u8,
}

/// Computes up to 3 highest-fit tactical roles across the player's best positions (respecting staged edits).
pub(super) fn compute_top_roles(
    edition: &str,
    roster: &managerhub_fm_live::RosterObservation,
    player: &CandidatePlayer,
    live: &LiveControls,
) -> Vec<TopRoleBadge> {
    let uid = player.uid();
    let Some(ratings) = roster.ratings(uid) else {
        return Vec::new();
    };
    let attr_map: BTreeMap<&str, u8> = ratings
        .map(|(def, val)| {
            let cur = live
                .draft_value(uid, def.key(), i32::from(val))
                .clamp(1, 20) as u8;
            (model_key(def.key()), cur)
        })
        .collect();
    if attr_map.is_empty() {
        return Vec::new();
    }

    let mut positions: Vec<(String, u8)> = roster
        .familiarity(uid)
        .map(|iter| {
            iter.filter(|(_, val)| *val >= 14)
                .map(|(def, val)| (def.native_code().to_owned(), val))
                .collect()
        })
        .unwrap_or_default();
    positions.sort_by_key(|a| std::cmp::Reverse(a.1));
    if positions.is_empty()
        && let Some((def, _)) = roster
            .familiarity(uid)
            .and_then(|iter| iter.max_by_key(|(_, v)| *v))
    {
        positions.push((def.native_code().to_owned(), 20));
    }
    positions.truncate(4);

    let mut best_by_role: BTreeMap<&'static str, TopRoleBadge> = BTreeMap::new();
    for (pos, fam) in &positions {
        // Weight natural positions slightly higher than secondary accomplished positions.
        let fam_bonus: i32 = if *fam >= 18 { 2 } else { 0 };
        for choice in roles::role_choices_for(edition) {
            if !choice.positions.iter().any(|p| p == pos) {
                continue;
            }
            for duty in choice.duties {
                if duty == "automatic" {
                    continue;
                }
                if let Some(target) = RoleTarget::new_for_edition(edition, pos, choice.id, duty)
                    && let Some(res) =
                        roles::score_duty(edition, &target, |k| attr_map.get(k).copied())
                    && let Some(score) = res.score
                {
                    let duty_short = match duty.as_str() {
                        "defend" => "D",
                        "support" => "S",
                        "attack" => "A",
                        "stopper" => "St",
                        "cover" => "Co",
                        _ => "",
                    };
                    let label = if duty_short.is_empty() {
                        choice.title.to_owned()
                    } else {
                        format!("{} ({duty_short})", choice.title)
                    };
                    let candidate_rank = i32::from(score) + fam_bonus;
                    let replace = best_by_role.get(choice.id).is_none_or(|cur| {
                        candidate_rank > i32::from(cur.score) || (score > cur.score)
                    });
                    if replace {
                        best_by_role.insert(
                            choice.id,
                            TopRoleBadge {
                                pos: pos.clone(),
                                label,
                                score,
                            },
                        );
                    }
                }
            }
        }
    }

    let mut ranked: Vec<TopRoleBadge> = best_by_role.into_values().collect();
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.label.cmp(&b.label)));
    ranked.truncate(3);
    ranked
}

impl AppView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn live_player_hero_band(
        &self,
        observation: &Observation,
        player: &CandidatePlayer,
        best_positions: Vec<(String, u8)>,
        club_name: Option<String>,
        club_uid_link: Option<u32>,
        nation_name: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let roster = observation.roster();
        let p_uid = player.uid();
        let editor = player.editor_values();
        let ability = editor.and_then(|v| v.ability());
        let ca_pa = ability.map(|a| {
            let ca = self
                .live
                .draft_value(p_uid, "ca", i32::from(a.current_ability));
            let pa = self
                .live
                .draft_value(p_uid, "pa", i32::from(a.potential_ability));
            (ca, pa)
        });
        let top_roles = compute_top_roles(
            observation.edition().short_name(),
            roster,
            player,
            &self.live,
        );
        let meta_report = roster.ratings(p_uid).and_then(|ratings| {
            let map: BTreeMap<&str, u8> = ratings
                .map(|(def, val)| {
                    let cur = self
                        .live
                        .draft_value(p_uid, def.key(), i32::from(val))
                        .clamp(1, 20) as u8;
                    (def.key(), cur)
                })
                .collect();
            let is_gk = best_positions.first().is_some_and(|(code, _)| code == "GK");
            let ca = ca_pa.map(|(c, _)| c as i16);
            managerhub_domain::meta_score::compute_meta_score(is_gk, ca, |k| map.get(k).copied())
        });
        let vi = self.vi();

        // Left block: Circular Facepack Avatar + Large CA / PA Studio Badge
        let left_identity = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .child(self.person_avatar(p_uid, player.name(), 58.0, cx))
            .when_some(ca_pa, |block, (ca, pa)| {
                let headroom = (pa - ca).max(0);
                let pa_accent: Hsla = if pa >= 170 {
                    rgb(0xf59e0b).into()
                } else if pa >= 150 {
                    cx.theme().primary
                } else {
                    cx.theme().foreground
                };
                block.child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(cx.theme().muted.opacity(0.65))
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(1.))
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(ca.to_string()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(pa_accent)
                                        .child(format!("/{pa}")),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if headroom >= 15 {
                                    cx.theme().primary
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .child(if headroom > 0 {
                                    format!("CA/PA · +{headroom}")
                                } else {
                                    "CA/PA · MAX".to_owned()
                                }),
                        ),
                )
            });

        // Center block: Name + Positions + Club/Nation + Top 3 Best Roles
        let center_info = div()
            .flex_1()
            .min_w(px(240.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id(("player-hdr-name", p_uid as usize))
                            .cursor_pointer()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.open_entity_context_menu(
                                        context_menu::ContextMenuTarget::Player(p_uid),
                                        ev,
                                        cx,
                                    );
                                }),
                            )
                            .child(player.name().to_owned()),
                    )
                    .child({
                        let copy_name = player.name().to_owned();
                        Button::new(("player-hdr-copy-name", p_uid as usize))
                            .xsmall()
                            .ghost()
                            .icon(IconName::Copy)
                            .tooltip(self.t(
                                "Copy player name (Right-click name for quick menu)",
                                "Sao chép tên cầu thủ (Chuột phải vào tên để mở menu nhanh)",
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text_with_notice(
                                    copy_name.clone(),
                                    "Copied name",
                                    "Đã sao chép tên",
                                    cx,
                                );
                            }))
                    })
                    .children(best_positions.into_iter().map(|(code, val)| {
                        div()
                            .px_2()
                            .py(px(2.))
                            .rounded_sm()
                            .bg(cx
                                .theme()
                                .primary
                                .opacity(if val == 20 { 0.24 } else { 0.14 }))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().primary)
                            .child(code)
                    }))
                    .when_some(club_name, |row, cname| {
                        if let Some(c_uid) = club_uid_link {
                            row.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(self.club_logo(c_uid, &cname, 18.0, cx))
                                    .child(
                                        Button::new("live-hero-club-pill")
                                            .xsmall()
                                            .outline()
                                            .label(format!("{cname} ↗"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.live.open_club(c_uid);
                                                cx.notify();
                                            })),
                                    ),
                            )
                        } else {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_sm()
                                    .bg(cx.theme().muted)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(cname),
                            )
                        }
                    })
                    .when_some(nation_name, |row, nat| {
                        row.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .bg(cx.theme().muted)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .child(nat),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!(
                                "#{p_uid}{}",
                                if player.kind() == CandidateKind::PlayerStaff {
                                    self.t(" · Player/Staff", " · Cầu thủ/NS")
                                } else {
                                    ""
                                }
                            )),
                    ),
            )
            .when(!top_roles.is_empty() || meta_report.is_some(), |col| {
                col.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .when_some(meta_report, |row, meta| {
                            let col_m: Hsla = match meta.tier {
                                managerhub_domain::meta_score::MetaTier::MetaMonster => {
                                    rgb(0xf59e0b).into()
                                }
                                managerhub_domain::meta_score::MetaTier::Overperformer => {
                                    cx.theme().primary
                                }
                                managerhub_domain::meta_score::MetaTier::CaBloat => {
                                    cx.theme().danger
                                }
                                managerhub_domain::meta_score::MetaTier::Balanced => {
                                    cx.theme().muted_foreground
                                }
                            };
                            let tier_lbl = if vi {
                                meta.tier.label_vi()
                            } else {
                                meta.tier.label_en()
                            };
                            let gap_str = meta
                                .efficiency_gap
                                .map(|g| format!(" ({g:+})"))
                                .unwrap_or_default();
                            row.child(
                                div()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(col_m.opacity(if self.dark { 0.20 } else { 0.13 }))
                                    .border_1()
                                    .border_color(col_m.opacity(0.5))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(col_m)
                                    .child(format!("Meta {}{gap_str} · {tier_lbl}", meta.score)),
                            )
                        })
                        .when(!top_roles.is_empty(), |row| {
                            row.child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Best Roles:", "Vai trò mạnh:")),
                            )
                        })
                        .children(top_roles.into_iter().enumerate().map(|(idx, r)| {
                            let is_top = idx == 0;
                            div()
                                .id(("hero-top-role", idx))
                                .cursor_pointer()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(if is_top {
                                    cx.theme()
                                        .primary
                                        .opacity(if self.dark { 0.22 } else { 0.14 })
                                } else {
                                    cx.theme().muted.opacity(0.65)
                                })
                                .border_1()
                                .border_color(if is_top {
                                    cx.theme().primary.opacity(0.55)
                                } else {
                                    cx.theme().border
                                })
                                .hover(|s| s.border_color(cx.theme().primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live.tab = LiveTab::Tactics;
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(11.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(cx.theme().primary)
                                        .child(r.pos),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .child(r.label),
                                )
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if r.score >= 75 {
                                            cx.theme().primary
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .child(format!("{}%", r.score)),
                                )
                        })),
                )
            });

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(320.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(left_identity)
                    .child(center_info),
            )
            .when_some(
                self.live_player_hero_radar(roster, player, cx),
                |row, radar| row.child(radar),
            )
    }
}
