//! Tactical pitch drag-and-drop canvas, instruction controls, and set-piece panels.
use super::*;

impl AppView {
    pub(super) fn pitch(&self, view: &TacticalView, cx: &mut Context<Self>) -> impl IntoElement {
        let plan = &view.scenarios[view.active];
        let green = rgb(0x204e3c);
        let line = rgb(0x719b83);
        let bounds = std::rc::Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
        let measured = bounds.clone();
        div()
            .id("tactical-pitch")
            .on_drop(cx.listener(move |this, drag: &PitchDrag, window, cx| {
                if this.busy
                    || !this.squad_controls.tactical_visible
                    || this.id().as_ref() != Some(&drag.selection_id)
                {
                    return;
                }
                let Some(view) = this.squad_controls.tactical.as_mut() else {
                    return;
                };
                if view.active != drag.plan || view.attacking != drag.attacking || view.set_piece {
                    return;
                }
                let Some(bounds) = bounds.get() else {
                    return;
                };
                let mouse = window.mouse_position();
                if !bounds.contains(&mouse) {
                    return;
                }
                let point = Point {
                    x: (f32::from(mouse.x - bounds.origin.x) / 20.)
                        .round()
                        .clamp(1., 19.) as u8,
                    y: (f32::from(mouse.y - bounds.origin.y) / 20.)
                        .round()
                        .clamp(1., 19.) as u8,
                };
                view.selected_slot = drag.slot.clone();
                this.change_tactical(
                    |s| {
                        s.set_position(drag.attacking, &drag.slot, point);
                    },
                    cx,
                );
            }))
            .child(
                canvas(
                    move |bounds, _, _| measured.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .relative()
            .w(px(420.))
            .h(px(400.))
            .flex_none()
            .bg(green)
            .border_1()
            .border_color(line)
            .rounded(cx.theme().radius)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(200.))
                    .h(px(1.))
                    .bg(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(170.))
                    .top(px(160.))
                    .w(px(80.))
                    .h(px(80.))
                    .rounded_full()
                    .border_1()
                    .border_color(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(120.))
                    .top_0()
                    .w(px(180.))
                    .h(px(62.))
                    .border_1()
                    .border_color(line),
            )
            .child(
                div()
                    .absolute()
                    .left(px(120.))
                    .bottom_0()
                    .w(px(180.))
                    .h(px(62.))
                    .border_1()
                    .border_color(line),
            )
            .children(
                slots(plan.formation)
                    .iter()
                    .enumerate()
                    .map(|(index, slot)| {
                        let p = plan
                            .position(view.attacking, &slot.id)
                            .expect("canonical slot");
                        let id = slot.id.clone();
                        div()
                            .id(("pitch-drag", index))
                            .when(!self.busy, |d| {
                                d.on_drag(
                                    PitchDrag {
                                        selection_id: self.id().unwrap_or_default(),
                                        plan: view.active,
                                        attacking: view.attacking,
                                        slot: slot.id.clone(),
                                        label: slot.label().into(),
                                    },
                                    |drag, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.new(|_| drag.clone())
                                    },
                                )
                            })
                            .absolute()
                            .left(px(f32::from(p.x) * 20. - 10.))
                            .top(px(f32::from(p.y) * 20. - 10.))
                            .child(choice(
                                Button::new(("pitch-slot", index))
                                    .small()
                                    .label(slot.label().to_owned())
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(v) = this.squad_controls.tactical.as_mut() {
                                            v.selected_slot = id.clone();
                                        }
                                        cx.notify();
                                    })),
                                view.selected_slot == slot.id,
                            ))
                    }),
            )
    }
    pub(super) fn tactical_controls(
        &self,
        view: &TacticalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let plan = &view.scenarios[view.active];
        let point = plan
            .position(view.attacking, &view.selected_slot)
            .expect("selected canonical slot");
        let mut panel = div()
            .flex_1()
            .min_w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} · {}",
                    view.selected_slot.to_uppercase(),
                    view.names[view.active]
                        .get(&view.selected_slot)
                        .map(String::as_str)
                        .unwrap_or("—")
                )))
            .child(div().flex().flex_wrap().gap_1().children(
                slots(plan.formation).iter().enumerate().map(|(i, slot)| {
                    let id = slot.id.clone();
                    choice(
                        Button::new(("tac-slot-choice", i))
                            .small()
                            .label(slot.label().to_owned())
                            .disabled(self.busy || view.selected_slot == slot.id)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.selected_slot = id.clone();
                                }
                                cx.notify();
                            })),
                        view.selected_slot == slot.id,
                    )
                }),
            ))
            .child(div().text_sm().child(format!(
                "{} X{} Y{}",
                self.t("Position", "Tọa độ"),
                point.x,
                point.y
            )))
            .child(
                div().flex().gap_1().flex_wrap().children(
                    [(-1, 0, "←"), (1, 0, "→"), (0, -1, "↑"), (0, 1, "↓")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (dx, dy, label))| {
                            Button::new(("pitch-nudge", i))
                                .small()
                                .label(label)
                                .disabled(
                                    self.busy
                                        || (dx < 0 && point.x == 1)
                                        || (dx > 0 && point.x == 19)
                                        || (dy < 0 && point.y == 1)
                                        || (dy > 0 && point.y == 19),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.adjust_point(dx, dy, cx)
                                    }),
                                )
                        }),
                ),
            )
            .child(
                Button::new("pitch-reset")
                    .small()
                    .outline()
                    .label(self.t("Reset selected position", "Đặt lại vị trí đang chọn"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(v) = this.squad_controls.tactical.as_ref() {
                            let phase = v.attacking;
                            let id = v.selected_slot.clone();
                            this.change_tactical(|s| s.reset_position(phase, &id), cx);
                        }
                    })),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Width", "Chiều rộng")),
            )
            .child(
                div().flex().flex_wrap().gap_1().children(
                    [Width::Narrow, Width::Balanced, Width::Wide]
                        .into_iter()
                        .enumerate()
                        .map(|(i, width)| {
                            choice(
                                Button::new(("tac-width", i))
                                    .small()
                                    .label(width_label(width, self.vi()))
                                    .disabled(self.busy || plan.instructions.width == width)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.change_tactical(|s| s.instructions.width = width, cx)
                                    })),
                                plan.instructions.width == width,
                            )
                        }),
                ),
            );
        for (idx, label, current) in [
            (0, self.t("Tempo", "Nhịp độ"), plan.instructions.tempo),
            (1, self.t("Pressing", "Áp sát"), plan.instructions.pressing),
            (
                2,
                self.t("Defensive line", "Hàng phòng ngự"),
                plan.instructions.defensive_line,
            ),
        ] {
            panel = panel
                .child(div().font_weight(FontWeight::MEDIUM).child(label))
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        [Level::Low, Level::Balanced, Level::High]
                            .into_iter()
                            .enumerate()
                            .map(|(i, level)| {
                                choice(
                                    Button::new(("tac-level", idx * 3 + i))
                                        .small()
                                        .label(level_label(level, self.vi()))
                                        .disabled(self.busy || current == level)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.change_tactical(
                                                |s| match idx {
                                                    0 => s.instructions.tempo = level,
                                                    1 => s.instructions.pressing = level,
                                                    _ => s.instructions.defensive_line = level,
                                                },
                                                cx,
                                            )
                                        })),
                                    current == level,
                                )
                            }),
                    ),
                );
        }
        panel
    }
    pub(super) fn set_piece_panel(
        &self,
        view: &TacticalView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel=div().flex().flex_col().gap_2()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Three distinct outfield specialists, based only on complete observed role evidence. Preferences reset if the player leaves the XI.","Ba cầu thủ ngoài thủ môn khác nhau; chỉ dùng dữ liệu vai trò đầy đủ. Bỏ ưu tiên khi cầu thủ rời XI.")))
            .child(div().flex().flex_wrap().gap_2().children(routine_choices().enumerate().map(|(index,(id,label))|choice(
                Button::new(("sp-routine",index)).label(routine_label(id,label,self.vi())).disabled(self.busy||view.routine==id)
                    .on_click(cx.listener(move|this,_,_,cx|{if let Some(v)=this.squad_controls.tactical.as_mut(){v.routine=id.into();v.role_index=0;}this.calculate_tactical(cx);})),view.routine==id))));
        let Some(result) = view.pieces.as_ref() else {
            return panel.child(
                Button::new("sp-retry")
                    .label(self.t("Calculate specialists", "Tính cầu thủ chuyên trách"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.calculate_tactical(cx))),
            );
        };
        let Some(report) = result.report() else {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(self.t("Complete XI required.", "Cần đủ XI hợp lệ.")),
            );
        };
        panel =
            panel
                .child(div().text_sm().child(if report.complete {
                    self.t("All specialist roles assigned", "Đã phân công đủ vai trò")
                } else {
                    self.t(
                        "Missing specialist assignments",
                        "Còn vai trò chưa phân công",
                    )
                }))
                .child(div().flex().gap_2().flex_wrap().children(
                    report.roles.iter().enumerate().map(|(i, role)| {
                        let assigned = role
                            .assignment_id
                            .as_ref()
                            .and_then(|id| role.candidates.iter().find(|c| &c.player_id == id));
                        choice(
                            Button::new(("sp-role", i))
                                .label(format!(
                                    "{} · {}",
                                    specialist_label(role.role_id, self.vi()),
                                    assigned.map_or("—", |p| p.name.as_str())
                                ))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.squad_controls.tactical.as_mut() {
                                        v.role_index = i;
                                    }
                                    cx.notify();
                                })),
                            view.role_index == i,
                        )
                    }),
                ));
        let role = &report.roles[view.role_index];
        let role_id = role.role_id;
        panel = panel.child(
            Button::new("sp-auto")
                .outline()
                .label(self.t("Automatic choice", "Tự động chọn"))
                .disabled(self.busy || !result.preferences().contains_key(role_id))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(v) = this.squad_controls.tactical.as_mut() {
                        v.preferences[v.active]
                            .entry(v.routine.clone())
                            .or_default()
                            .remove(role_id);
                    }
                    this.calculate_tactical(cx);
                })),
        );
        for candidate in &role.candidates {
            let player = candidate.player_id.clone();
            let assigned = role.assignment_id.as_ref() == Some(&player);
            let preferred = result.preferences().get(role_id) == Some(&player);
            let taken = result
                .preferences()
                .iter()
                .any(|(id, p)| id != role_id && p == &player);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(if assigned {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .child(format!(
                                        "{} · {}{}",
                                        candidate.name,
                                        candidate.score,
                                        if assigned {
                                            self.t(" · assigned", " · đã chọn")
                                        } else {
                                            ""
                                        }
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(
                                        candidate
                                            .evidence
                                            .iter()
                                            .map(|e| {
                                                format!(
                                                    "{} {} × {}",
                                                    self.field_label(
                                                        DraftEntity::Player,
                                                        &format!("attributes.{}", e.attribute())
                                                    ),
                                                    e.value(),
                                                    e.weight()
                                                )
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" · "),
                                    ),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("sp-prefer-{player}")))
                            .small()
                            .outline()
                            .label(if preferred {
                                self.t("Preferred", "Ưu tiên")
                            } else {
                                self.t("Prefer", "Chọn ưu tiên")
                            })
                            .disabled(self.busy || taken || preferred)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = this.squad_controls.tactical.as_mut() {
                                    v.preferences[v.active]
                                        .entry(v.routine.clone())
                                        .or_default()
                                        .insert(role_id.into(), player.clone());
                                }
                                this.calculate_tactical(cx);
                            })),
                    ),
            );
        }
        panel
    }
}
