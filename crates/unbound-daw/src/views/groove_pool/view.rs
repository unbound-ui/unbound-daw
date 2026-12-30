use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::groove_pool::{
    GroovePoolState, GrooveTemplate, MAX_TIMING_OFFSET_TICKS, clip_groove_binding,
    groove_pool_with_factory, load_project_groove_pool,
};
use unbound_daw_core::id::ClipId;
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::groove_pool::copy::{
    COPY_GROOVE_ACC_CANVAS, COPY_GROOVE_ACC_ROOT, COPY_GROOVE_BIND, COPY_GROOVE_COMMIT,
    COPY_GROOVE_DURATION, COPY_GROOVE_HUMANIZE_OFF, COPY_GROOVE_HUMANIZE_ON, COPY_GROOVE_NO_CLIP,
    COPY_GROOVE_SUBTITLE, COPY_GROOVE_TIMING, COPY_GROOVE_TITLE, COPY_GROOVE_UNBIND,
    COPY_GROOVE_VELOCITY, format_percent_ratio, groove_grid_label,
};
use crate::views::groove_pool::state::GroovePoolViewState;
use crate::views::groove_pool::types::{
    GroovePoolAction, KEY_GROOVE_POOL_BIND_BTN, KEY_GROOVE_POOL_CANVAS, KEY_GROOVE_POOL_COMMIT_BTN,
    KEY_GROOVE_POOL_DUR_DEC_BTN, KEY_GROOVE_POOL_DUR_INC_BTN, KEY_GROOVE_POOL_HUMANIZE_BTN,
    KEY_GROOVE_POOL_ROOT, KEY_GROOVE_POOL_TIMING_DEC_BTN, KEY_GROOVE_POOL_TIMING_INC_BTN,
    KEY_GROOVE_POOL_UNBIND_BTN, KEY_GROOVE_POOL_VEL_DEC_BTN, KEY_GROOVE_POOL_VEL_INC_BTN,
    groove_indexed_key, groove_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_groove_canvas_commands(
    template: Option<&GrooveTemplate>,
    timing_amount: f64,
    canvas_w: f32,
    canvas_h: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(240.0);
    let h = canvas_h.max(44.0);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([242, 246, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 64, 84, 255])
    } else {
        Draw2dColor::Rgba([204, 214, 226, 255])
    };
    let center_line = if dark {
        Draw2dColor::Rgba([90, 104, 128, 170])
    } else {
        Draw2dColor::Rgba([148, 163, 184, 190])
    };
    let bar_fill = if dark {
        Draw2dColor::Rgba([56, 189, 248, 235])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 235])
    };

    let mut cmds = Vec::with_capacity(48);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let mid_y = h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(8.0, mid_y),
        end: Vec2::new(w - 8.0, mid_y),
        color: center_line,
        width: 1.0,
        opacity: 0.85,
    });

    if let Some(tpl) = template {
        let steps = tpl.step_count().max(1);
        let usable_w = (w - 24.0).max(80.0);
        let step_w = usable_w / (steps as f32);
        let max_offset = MAX_TIMING_OFFSET_TICKS.max(1) as f64;
        for step in 0..steps {
            let cx = 12.0 + step_w * (step as f32 + 0.5);
            let pt = tpl.points.get(step);
            let offset_norm = pt
                .map(|p| {
                    (p.timing_offset_ticks as f64 * timing_amount / max_offset).clamp(-1.0, 1.0)
                })
                .unwrap_or(0.0) as f32;
            let bar_h = (offset_norm.abs() * (h * 0.38)).max(3.0);
            let y = if offset_norm >= 0.0 {
                mid_y - bar_h
            } else {
                mid_y
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    cx - (step_w * 0.28).max(2.0),
                    y,
                    (step_w * 0.56).max(4.0),
                    bar_h,
                ),
                fill: bar_fill,
                stroke: border,
                stroke_width: 0.8,
                opacity: 0.92,
            });
        }
    }

    cmds
}

pub fn build_groove_pool_panel(
    project: &Project,
    selected_clip_id: Option<ClipId>,
    state: &GroovePoolViewState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let pool: GroovePoolState = load_project_groove_pool(project)
        .ok()
        .filter(|p| !p.templates.is_empty())
        .unwrap_or_else(groove_pool_with_factory);
    let active_binding =
        selected_clip_id.and_then(|cid| clip_groove_binding(project, cid).ok().flatten());
    let selected_id = state
        .selected_groove_id
        .as_ref()
        .or_else(|| active_binding.as_ref().map(|b| &b.groove_id))
        .or_else(|| pool.templates.keys().next());
    let selected_tpl = selected_id.and_then(|id| pool.templates.get(id));
    let dark = is_dark_theme(state.theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(360.0)))
        .height(Dim::px(height_px.max(140.0)))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(6.0);

    view.container(KEY_GROOVE_POOL_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(groove_key("daw_groove_header"), header_desc, |row| {
            row.text(
                groove_key("daw_groove_title"),
                COPY_GROOVE_TITLE,
                TextStyle::sized(14.0),
            );
            row.text(
                groove_key("daw_groove_subtitle"),
                COPY_GROOVE_SUBTITLE,
                TextStyle::sized(11.0),
            );
            row.badge(
                groove_key("daw_groove_status_badge"),
                BadgeDesc::label(if selected_clip_id.is_some() {
                    state.status_message.clone()
                } else {
                    COPY_GROOVE_NO_CLIP.to_string()
                }),
            );
        });

        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(groove_key("daw_groove_controls"), controls_desc, |row| {
            row.button_action(
                KEY_GROOVE_POOL_TIMING_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_TIMING} -"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepTimingAmount(-0.10),
            );
            row.badge(
                groove_key("daw_groove_timing_val"),
                BadgeDesc::label(format_percent_ratio(state.timing_amount)),
            );
            row.button_action(
                KEY_GROOVE_POOL_TIMING_INC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_TIMING} +"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepTimingAmount(0.10),
            );
            row.button_action(
                KEY_GROOVE_POOL_VEL_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_VELOCITY} -"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepVelocityAmount(-0.10),
            );
            row.badge(
                groove_key("daw_groove_vel_val"),
                BadgeDesc::label(format_percent_ratio(state.velocity_amount)),
            );
            row.button_action(
                KEY_GROOVE_POOL_VEL_INC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_VELOCITY} +"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepVelocityAmount(0.10),
            );
            row.button_action(
                KEY_GROOVE_POOL_DUR_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_DURATION} -"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepDurationAmount(-0.10),
            );
            row.button_action(
                KEY_GROOVE_POOL_DUR_INC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_GROOVE_DURATION} +"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::StepDurationAmount(0.10),
            );
            row.button_action(
                KEY_GROOVE_POOL_HUMANIZE_BTN,
                ButtonDesc::toggle_button(
                    if state.humanize_enabled {
                        COPY_GROOVE_HUMANIZE_ON
                    } else {
                        COPY_GROOVE_HUMANIZE_OFF
                    },
                    state.humanize_enabled,
                )
                .compact(),
                GroovePoolAction::ToggleHumanize,
            );
            if let Some(gid) = selected_id {
                row.button_action(
                    KEY_GROOVE_POOL_BIND_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_GROOVE_BIND)
                        .with_variant(ButtonVariant::Primary)
                        .compact(),
                    GroovePoolAction::BindToSelectedClip(gid.clone()),
                );
            }
            row.button_action(
                KEY_GROOVE_POOL_UNBIND_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_GROOVE_UNBIND)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::UnbindSelectedClip,
            );
            row.button_action(
                KEY_GROOVE_POOL_COMMIT_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_GROOVE_COMMIT)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                GroovePoolAction::CommitToSelectedClip,
            );
        });

        let canvas_w = (width_px - 24.0).max(240.0);
        let canvas_h = 48.0;
        let cmds = build_groove_canvas_commands(
            selected_tpl,
            state.timing_amount,
            canvas_w,
            canvas_h,
            dark,
        );
        panel.canvas_draw_list(
            KEY_GROOVE_POOL_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_GROOVE_POOL_CANVAS, Role::Canvas, COPY_GROOVE_ACC_CANVAS);

        let list_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(groove_key("daw_groove_preset_row"), list_desc, |row| {
            for (idx, tpl) in pool.templates.values().take(6).enumerate() {
                let is_sel = selected_id == Some(&tpl.id);
                let label = format!("{} · {}", tpl.name.as_str(), groove_grid_label(tpl.grid));
                row.button_action(
                    groove_indexed_key("daw_groove_tpl_btn", idx as u64 + 1),
                    ButtonDesc::toggle_button(label, is_sel).compact(),
                    GroovePoolAction::SelectTemplate(tpl.id.clone()),
                );
            }
        });
    });
    view.declare_semantic(KEY_GROOVE_POOL_ROOT, Role::Group, COPY_GROOVE_ACC_ROOT);
}
