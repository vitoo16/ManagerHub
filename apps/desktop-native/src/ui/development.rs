//! Read-only A/B role development hypotheses. Domain engine owns every score and allocation.
use super::{AppView, DARK_TIERS, DraftEntity, LIGHT_TIERS, Request, colored_property, property};
use crate::workspace::{LibraryAction, LibraryChange, LibraryView};
mod library;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};
use managerhub_domain::{
    development::{MAX_POINTS, Scenario},
    roles::{RoleTarget, role_choices},
};
use managerhub_save_session::{AllocationRequest, SessionDevelopment};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(super) struct DevelopmentView {
    pub(super) uid: i32,
    player: String,
    scenarios: [Scenario; 2],
    active: usize,
    points: u8,
    page: usize,
    pub(super) result: Option<Box<SessionDevelopment>>,
    pub(super) library: Option<Box<LibraryView>>,
    library_name: Entity<InputState>,
    library_open: bool,
    selected_record: Option<String>,
    confirm_forget: bool,
    _library_subscription: Subscription,
}
const PAGE: usize = 10;

fn default_scenario() -> Scenario {
    Scenario {
        target: RoleTarget::new("MC", "central-midfielder", "support")
            .expect("Canonical default role"),
        benchmark: 16,
        overrides: BTreeMap::new(),
        locked: Vec::new(),
    }
}
pub(super) fn option_name(id: &str, vi: bool) -> String {
    static LABELS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    let titles = LABELS.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/role-labels-vi.json"))
            .expect("Native role labels")
    });
    if vi && let Some(label) = titles.get(id) {
        return label.clone();
    }
    role_choices()
        .find(|choice| choice.id == id)
        .map_or_else(|| id.into(), |role| role.title.into())
}
fn duty_name(duty: &str, vi: bool) -> &str {
    if !vi {
        return duty;
    }
    match duty {
        "defend" => "Phòng ngự",
        "support" => "Hỗ trợ",
        "attack" => "Tấn công",
        "stopper" => "Dập bóng",
        "cover" => "Bọc lót",
        _ => duty,
    }
}
fn choice(button: Button, selected: bool) -> Button {
    if selected {
        button.primary()
    } else {
        button.outline()
    }
}
fn num(value: Option<u8>) -> String {
    value.map_or_else(|| "—".into(), |n| n.to_string())
}

impl AppView {
    pub(super) fn open_development(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.inspection.as_ref().is_none_or(|i| i.roles.is_none()) {
            return;
        }
        let Ok(uid) = self.details.uid.parse::<i32>() else {
            return;
        };
        self.clear_preview();
        let library_name = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&library_name, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        self.development = Some(DevelopmentView {
            uid,
            player: self.details.name.clone(),
            scenarios: [default_scenario(), default_scenario()],
            active: 0,
            points: 10,
            page: 0,
            result: None,
            library: None,
            library_name,
            library_open: false,
            selected_record: None,
            confirm_forget: false,
            _library_subscription: subscription,
        });
        self.calculate_development(false, cx);
    }
    pub(super) fn calculate_development(&mut self, allocate: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(id) = self.id() else {
            return;
        };
        let Some(view) = self.development.as_mut() else {
            return;
        };
        let allocation = allocate.then(|| AllocationRequest {
            scenario: view.scenarios[view.active].clone(),
            points: view.points,
        });
        let request = Request::Development {
            id,
            uid: view.uid,
            scenarios: Box::new(view.scenarios.clone()),
            allocation,
        };
        view.result = None;
        self.start(request, cx);
    }
    fn change_scenario(&mut self, change: impl FnOnce(&mut Scenario), cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if let Some(view) = self.development.as_mut() {
            change(&mut view.scenarios[view.active]);
            self.calculate_development(false, cx);
        }
    }
    fn set_target(&mut self, target: RoleTarget, cx: &mut Context<Self>) {
        if let Some(view) = self.development.as_mut() {
            view.page = 0;
        }
        self.change_scenario(
            |scenario| {
                scenario.target = target;
                scenario.overrides.clear();
                scenario.locked.clear();
            },
            cx,
        );
    }
    pub(super) fn development_panel(
        &self,
        view: &DevelopmentView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let scenario = &view.scenarios[view.active];
        let positions: BTreeSet<_> = role_choices()
            .flat_map(|r| r.positions.iter().map(String::as_str))
            .collect();
        let role = role_choices()
            .find(|r| r.id == scenario.target.role_id())
            .expect("Validated role target");
        let unavailable = self.busy;
        let mut panel=div().id("development-scroll").flex_1().min_w_0().min_h_0().overflow_y_scroll()
            .flex().flex_col().gap_3().p_4()
            .child(div().flex().items_center().gap_3()
                .child(div().flex_1().text_xl().font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{} · {}",self.t("Player Development","Phát triển cầu thủ"),view.player)))
                .child(Button::new("dev-exit").outline().label(self.t("Back to player","Về hồ sơ cầu thủ")).disabled(unavailable)
                    .on_click(cx.listener(|this,_,_,cx| {this.development=None;this.error=None;cx.notify();}))))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("UID {} · {}",view.uid,self.t(
                "Manual what-if only. Not a prediction, feasible CA plan, or a change to the save.",
                "Chỉ là giả định thủ công. Không dự báo, không chứng minh khả thi theo CA và không sửa save."))))
            .child(div().flex().items_center().gap_2()
                .children([0,1].into_iter().map(|index|choice(
                    Button::new(("dev-scenario",index)).label(format!("{} {}",self.t("Scenario","Kịch bản"),if index==0 {"A"}else{"B"}))
                        .disabled(unavailable).on_click(cx.listener(move |this,_,_,cx| {
                            if let Some(view)=this.development.as_mut() {
                                view.active=index;view.page=0;
                                if let Some(result)=view.result.as_mut(){result.allocation=None;}
                            }
                            cx.notify();
                        })),view.active==index)))
                .child(Button::new("dev-reset").ghost().label(self.t("Reset scenario","Đặt lại kịch bản")).disabled(unavailable)
                    .on_click(cx.listener(|this,_,_,cx| {
                        if let Some(view)=this.development.as_mut(){view.page=0;}
                        this.change_scenario(|s|*s=default_scenario(),cx);
                    }))))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(self.t("Position","Vị trí")))
            .child(div().flex().flex_wrap().gap_1().children(positions.into_iter().enumerate().map(|(i,pos)|{
                choice(Button::new(("dev-pos",i)).small().label(pos).disabled(unavailable||scenario.target.position()==pos)
                    .on_click(cx.listener(move |this,_,_,cx| {
                        if let Some(next)=role_choices().find(|r|r.positions.iter().any(|p|p==pos))
                            .and_then(|r| r.duties.iter().find(|d|d.as_str()!="automatic").and_then(|d|RoleTarget::new(pos,r.id,d))) {
                            this.set_target(next,cx);
                        }
                    })),scenario.target.position()==pos)
            })))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(self.t("Role","Vai trò")))
            .child(div().flex().flex_wrap().gap_1().children(role_choices().filter(|r|r.positions.iter().any(|p|p==scenario.target.position())).enumerate().map(|(i,r)|{
                let target=r.duties.iter().find(|d|d.as_str()!="automatic").and_then(|d|RoleTarget::new(scenario.target.position(),r.id,d));
                choice(Button::new(("dev-role",i)).small().label(option_name(r.id,self.vi())).disabled(unavailable||target.is_none()||scenario.target.role_id()==r.id)
                    .on_click(cx.listener(move |this,_,_,cx| {if let Some(target)=target.clone(){this.set_target(target,cx);}})),scenario.target.role_id()==r.id)
            })))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(self.t("Duty","Nhiệm vụ")))
            .child(div().flex().flex_wrap().gap_1().children(role.duties.iter().filter(|d|d.as_str()!="automatic").enumerate().map(|(i,d)|{
                let target=RoleTarget::new(scenario.target.position(),scenario.target.role_id(),d);
                choice(Button::new(("dev-duty",i)).small().label(duty_name(d,self.vi()).to_owned()).disabled(unavailable||target.is_none()||scenario.target.duty()==d)
                    .on_click(cx.listener(move |this,_,_,cx|{if let Some(target)=target.clone(){this.set_target(target,cx);}})),scenario.target.duty()==d)
            })))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().child(format!("{} · {}/20",self.t("Reference attribute level","Chỉ số mục tiêu"),scenario.benchmark)))
                .child(Button::new("benchmark-minus").small().label("−").disabled(unavailable||scenario.benchmark<=1)
                    .on_click(cx.listener(|this,_,_,cx|this.change_scenario(|s|s.benchmark=s.benchmark.saturating_sub(1).max(1),cx))))
                .child(Button::new("benchmark-plus").small().label("+").disabled(unavailable||scenario.benchmark>=20)
                    .on_click(cx.listener(|this,_,_,cx|this.change_scenario(|s|s.benchmark=(s.benchmark+1).min(20),cx)))));
        panel = panel.child(self.development_library_panel(view, cx));
        panel = panel.child(
            self.report_button(
                "development-export",
                managerhub_save_session::ReportRequest::Development {
                    uid: view.uid,
                    scenarios: Box::new(view.scenarios.clone()),
                },
                view.result
                    .as_ref()
                    .is_none_or(|r| r.results.iter().any(|value| !value.rejected.is_empty())),
                cx,
            ),
        );
        let Some(result) = view.result.as_ref() else {
            return panel
                .child(div().text_sm().child(if self.busy {
                    self.t("Calculating…", "Đang tính…")
                } else {
                    self.t(
                        "No result; retry the calculation.",
                        "Chưa có kết quả; thử tính lại.",
                    )
                }))
                .child(
                    Button::new("dev-retry")
                        .label(self.t("Calculate", "Tính toán"))
                        .disabled(self.busy)
                        .on_click(
                            cx.listener(|this, _, _, cx| this.calculate_development(false, cx)),
                        ),
                );
        };
        let current = &result.results[view.active];
        let metrics =
            div()
                .flex()
                .gap_2()
                .children(result.results.iter().enumerate().map(|(i, r)| {
                    let s = &view.scenarios[i];
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .border_1()
                        .rounded(cx.theme().radius)
                        .border_color(cx.theme().border)
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                            "{} · {} · {} {}",
                            if i == 0 { "A" } else { "B" },
                            option_name(s.target.role_id(), self.vi()),
                            s.target.position(),
                            duty_name(s.target.duty(), self.vi())
                        )))
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{} → {}", num(r.before.score), num(r.after.score))),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{} · {:.0}% · {} {}",
                                    self.t("Role fit / coverage", "Điểm vai trò / độ phủ"),
                                    r.before.coverage * 100.,
                                    r.changes,
                                    self.t("changes", "thay đổi")
                                )),
                        )
                        .child(property(
                            self.t("Position familiarity", "Độ thuần thục vị trí")
                                .into(),
                            num(r.familiarity),
                            cx,
                        ))
                        .when_some(r.editor.as_ref(), |d, editor| {
                            d.child(property(
                                self.t(
                                    "Advisory RCA (not certified)",
                                    "RCA tham khảo (chưa chứng nhận)",
                                )
                                .into(),
                                format!(
                                    "{} → {}",
                                    editor
                                        .advisory_rca_before
                                        .map_or_else(|| "—".into(), |n| n.to_string()),
                                    editor
                                        .advisory_rca_after
                                        .map_or_else(|| "—".into(), |n| n.to_string())
                                ),
                                cx,
                            ))
                            .when(editor.advisory_exceeds_pa, |d| {
                                d.child(div().text_sm().text_color(cx.theme().danger).child(
                                    self.t("Advisory RCA exceeds PA", "RCA tham khảo vượt PA"),
                                ))
                            })
                        })
                }));
        panel=panel.child(metrics)
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(self.t("Priority = role importance × remaining gap. Missing attributes remain unknown.","Ưu tiên = tầm quan trọng vai trò × khoảng cách còn thiếu. Chỉ số không có vẫn là chưa biết.")))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().child(format!("{} · {} / {MAX_POINTS}",self.t("Allocation points","Điểm phân bổ"),view.points)))
                .child(Button::new("alloc-less").small().label("−").disabled(unavailable||view.points<=1)
                    .on_click(cx.listener(|this,_,_,cx| {if let Some(view)=this.development.as_mut(){view.points=view.points.saturating_sub(1).max(1);if let Some(r)=view.result.as_mut(){r.allocation=None;}}cx.notify();})))
                .child(Button::new("alloc-more").small().label("+").disabled(unavailable||view.points>=MAX_POINTS)
                    .on_click(cx.listener(|this,_,_,cx| {if let Some(view)=this.development.as_mut(){view.points=(view.points+1).min(MAX_POINTS);if let Some(r)=view.result.as_mut(){r.allocation=None;}}cx.notify();})))
                .child(Button::new("alloc-preview").primary().label(self.t("Preview allocation","Xem trước phân bổ")).disabled(unavailable||!current.rejected.is_empty())
                    .on_click(cx.listener(|this,_,_,cx|this.calculate_development(true,cx)))));
        if let Some(allocation) = result.allocation.as_ref() {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .p_3()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                        "{} {}/{} · {} {}",
                        self.t("Used", "Đã dùng"),
                        allocation.used,
                        view.points,
                        allocation.unused,
                        self.t("unused", "còn dư")
                    )))
                    .children(allocation.changes.iter().map(|change| {
                        property(
                            self.field_label(
                                DraftEntity::Player,
                                &format!("attributes.{}", change.key),
                            ),
                            format!("{} → {}", change.before, change.after),
                            cx,
                        )
                    }))
                    .child(
                        Button::new("alloc-apply")
                            .primary()
                            .label(self.t("Apply to scenario only", "Chỉ áp dụng vào kịch bản"))
                            .disabled(unavailable || allocation.changes.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let next = this
                                    .development
                                    .as_ref()
                                    .and_then(|v| v.result.as_ref())
                                    .and_then(|r| r.allocation.as_ref())
                                    .map(|a| a.scenario.clone());
                                if let Some(next) = next {
                                    this.change_scenario(|s| *s = next, cx);
                                }
                            })),
                    ),
            );
        }
        let end = (view.page + PAGE).min(current.rows.len());
        let start = view.page.min(end);
        panel = panel
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Attribute assumptions", "Giả định chỉ số")),
            )
            .children(current.rows[start..end].iter().map(|row| {
                let key = row.key;
                let original = row.current;
                let proposed = row.proposed;
                let color = original
                    .and_then(|v| super::attribute_tier(i64::from(v), false))
                    .map(|i| {
                        rgb(if self.dark {
                            DARK_TIERS[i]
                        } else {
                            LIGHT_TIERS[i]
                        })
                        .into()
                    });
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .py_1()
                    .child(div().flex_1().min_w_0().child(colored_property(
                        self.field_label(DraftEntity::Player, &format!("attributes.{key}")),
                        format!("{} → {}", num(original), num(proposed)),
                        color,
                        cx,
                    )))
                    .child(div().w_32().text_sm().child(format!(
                        "{} {} · {} × {}",
                        self.t("Priority", "Ưu tiên"),
                        row.priority.map_or_else(|| "—".into(), |v| v.to_string()),
                        row.weight,
                        num(row.gap)
                    )))
                    .when(current.editor.is_some(), |d| {
                        d.child(div().w_20().text_xs().child(format!(
                                "RCA {}",
                                row.rca_weight
                                    .map_or_else(|| "—".into(), |v| format!("{v:.2}"))
                            )))
                    })
                    .child(
                        Button::new(SharedString::from(format!("dev-dec-{key}")))
                            .small()
                            .label("−")
                            .disabled(
                                unavailable
                                    || row.locked
                                    || original.zip(proposed).is_none_or(|(a, b)| b <= a),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = proposed.filter(|v| Some(*v) > original) {
                                    this.change_scenario(
                                        |s| {
                                            let next = v - 1;
                                            if Some(next) == original {
                                                s.overrides.remove(key);
                                            } else {
                                                s.overrides.insert(key.into(), next);
                                            }
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("dev-inc-{key}")))
                            .small()
                            .label("+")
                            .disabled(unavailable || row.locked || proposed.is_none_or(|v| v >= 20))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(v) = proposed.filter(|v| *v < 20) {
                                    this.change_scenario(
                                        |s| {
                                            s.overrides.insert(key.into(), v + 1);
                                        },
                                        cx,
                                    );
                                }
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("dev-lock-{key}")))
                            .small()
                            .label(if row.locked {
                                self.t("Unlock", "Mở khóa")
                            } else {
                                self.t("Lock", "Khóa")
                            })
                            .disabled(unavailable || original.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_scenario(
                                    |s| {
                                        if s.locked.iter().any(|v| v == key) {
                                            s.locked.retain(|v| v != key);
                                        } else {
                                            s.overrides.remove(key);
                                            s.locked.push(key.into());
                                        }
                                    },
                                    cx,
                                )
                            })),
                    )
            }))
            .when(current.rows.len() > PAGE, |d| {
                d.child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("dev-prev")
                                .small()
                                .label(self.t("Previous", "Trước"))
                                .disabled(unavailable || start == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(view) = this.development.as_mut() {
                                        view.page = view.page.saturating_sub(PAGE);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(div().flex_1().child(format!(
                            "{}–{end} / {}",
                            start + 1,
                            current.rows.len()
                        )))
                        .child(
                            Button::new("dev-next")
                                .small()
                                .label(self.t("Next", "Sau"))
                                .disabled(unavailable || end >= current.rows.len())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(view) = this.development.as_mut() {
                                        view.page += PAGE;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            });
        panel
    }
}
