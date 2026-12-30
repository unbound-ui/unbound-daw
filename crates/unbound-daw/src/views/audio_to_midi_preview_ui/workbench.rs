use std::f32::consts::TAU;

use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DirtyFlags,
    EventOutcome, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_to_midi_preview_ui::copy::{
    COPY_ACC_HARMONY_DOCK_CANVAS, COPY_ACC_WORKBENCH_ROOT, COPY_BTN_TOGGLE_DOCK_CLOSED,
    COPY_BTN_TOGGLE_DOCK_OPEN, COPY_LABEL_VOICE_LEADING, COPY_SECTION_CHORD_PADS,
    COPY_SECTION_CIRCLE_OF_FIFTHS, COPY_SECTION_HARMONY_DOCK, COPY_WORKBENCH_SUBTITLE,
    COPY_WORKBENCH_TITLE,
};
use crate::views::audio_to_midi_preview_ui::midi_preview_panel::{
    build_midi_preview_panel, count_preview_overlay_primitives,
};
use crate::views::audio_to_midi_preview_ui::preview_state::{
    AudioToMidiPreviewAction, AudioToMidiPreviewState, AudioToMidiViewportMetrics,
    KEY_HARMONY_DOCK_CANVAS, KEY_HARMONY_DOCK_PANEL, KEY_TOGGLE_DOCK_BTN, KEY_WORKBENCH_BODY,
    KEY_WORKBENCH_ROOT, KEY_WORKBENCH_TOP_BAR, WORKBENCH_CHORD_PAD_COUNT, preview_ui_key,
};

const FIFTHS_MAJOR_LABELS: [&str; 12] = [
    "C", "G", "D", "A", "E", "B", "Gb", "Db", "Ab", "Eb", "Bb", "F",
];

pub fn build_harmony_dock_canvas_commands(
    state: &AudioToMidiPreviewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let roles = state.color_roles();
    let palette = roles.palette;
    let w = canvas_size.x.max(280.0);
    let h = canvas_size.y.max(320.0);
    let mut cmds = Vec::with_capacity(220);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, 8.0, w - 20.0, 16.0),
        COPY_SECTION_CHORD_PADS,
        11.0,
        palette.text.primary.to_draw2d(),
    ));

    let pad_area_x = 10.0;
    let pad_area_y = 28.0;
    let pad_area_w = w - 20.0;
    let pad_area_h = (h * 0.46).clamp(140.0, 224.0);
    let gap = 5.0;
    let cols = 4usize;
    let rows = 4usize;
    let cell_w = (pad_area_w - gap * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = (pad_area_h - gap * (rows as f32 - 1.0)) / rows as f32;

    for (idx, pad) in state
        .workbench_pads
        .iter()
        .take(WORKBENCH_CHORD_PAD_COUNT)
        .enumerate()
    {
        let col = idx % cols;
        let row = idx / cols;
        let x = pad_area_x + col as f32 * (cell_w + gap);
        let y = pad_area_y + row as f32 * (cell_h + gap);
        let selected = state.workbench_selected_pad == idx;
        let (accent, soft) = roles.chord_role_colors(pad.role);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, cell_w, cell_h),
            radii: [5.0; 4],
            fill: soft.to_draw2d(),
            stroke: if selected {
                palette.border.focus_ring.to_draw2d()
            } else {
                accent.to_draw2d()
            },
            stroke_width: if selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x + 2.0, y + 2.0, (cell_w - 4.0).max(4.0), 3.0),
            fill: accent.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(x + 4.0, y + 7.0, (cell_w - 8.0).max(12.0), 15.0),
            pad.symbol.clone(),
            if compact { 10.0 } else { 11.5 },
            palette.text.primary.to_draw2d(),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(x + 4.0, y + cell_h - 15.0, (cell_w - 8.0).max(12.0), 13.0),
            format!("{}·{}", pad.roman_numeral, pad.play_badge.label()),
            8.5,
            palette.text.secondary.to_draw2d(),
        ));
    }

    let circle_section_y = pad_area_y + pad_area_h + 10.0;
    let circle_section_h = (h - circle_section_y - 10.0).max(120.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(10.0, circle_section_y, w - 20.0, circle_section_h),
        radii: [6.0; 4],
        fill: palette.surface.base.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(18.0, circle_section_y + 6.0, w - 36.0, 15.0),
        COPY_SECTION_CIRCLE_OF_FIFTHS,
        10.5,
        palette.text.primary.to_draw2d(),
    ));

    let cx = w * 0.5;
    let cy = circle_section_y + 24.0 + (circle_section_h - 32.0) * 0.5;
    let outer_r = ((circle_section_h - 46.0) * 0.44).clamp(36.0, 74.0);
    let inner_r = outer_r * 0.62;

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: outer_r,
        fill: Draw2dColor::Token(Token::NONE),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.2,
        opacity: 0.8,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: inner_r,
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.divider.to_draw2d(),
        stroke_width: 1.0,
        opacity: 0.9,
    });

    let active_idx = state.active_key_fifths_index % 12;
    let mut voice_pts = Vec::with_capacity(4);
    let active_steps = [
        active_idx,
        (active_idx + 1) % 12,
        (active_idx + 11) % 12,
        (active_idx + 3) % 12,
    ];

    for (idx, label) in FIFTHS_MAJOR_LABELS.iter().copied().enumerate() {
        let angle = -std::f32::consts::FRAC_PI_2 + (idx as f32 / 12.0) * TAU;
        let nx = cx + outer_r * angle.cos();
        let ny = cy + outer_r * angle.sin();
        let is_tonic = idx == active_idx;
        let is_diatonic = is_tonic || idx == (active_idx + 1) % 12 || idx == (active_idx + 11) % 12;

        if active_steps.contains(&idx) {
            voice_pts.push(Vec2::new(
                cx + inner_r * 0.78 * angle.cos(),
                cy + inner_r * 0.78 * angle.sin(),
            ));
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(nx, ny),
            radius: if is_tonic { 11.0 } else { 8.5 },
            fill: if is_tonic {
                palette.accent.primary.to_draw2d()
            } else if is_diatonic {
                palette.accent.soft.to_draw2d()
            } else {
                palette.surface.raised.to_draw2d()
            },
            stroke: if is_diatonic {
                palette.accent.primary.to_draw2d()
            } else {
                palette.border.subtle.to_draw2d()
            },
            stroke_width: if is_tonic { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(nx - 8.0, ny - 6.0, 18.0, 12.0),
            label,
            if compact { 8.5 } else { 9.0 },
            if is_tonic {
                palette.text.on_accent.to_draw2d()
            } else {
                palette.text.primary.to_draw2d()
            },
        ));
    }

    if voice_pts.len() >= 3 {
        cmds.push(Draw2dCommand::Polyline {
            points: voice_pts,
            color: palette.status.success.to_draw2d(),
            width: 1.8,
            closed: true,
            opacity: 0.9,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 42.0, cy - 8.0, 84.0, 16.0),
        state.key_signature_label.clone(),
        9.5,
        palette.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            18.0,
            circle_section_y + circle_section_h - 18.0,
            w - 36.0,
            14.0,
        ),
        format!(
            "{} · 已选垫片 #{}",
            COPY_LABEL_VOICE_LEADING,
            state.workbench_selected_pad + 1
        ),
        9.0,
        palette.text.secondary.to_draw2d(),
    ));

    cmds
}

pub fn count_workbench_total_primitives(
    state: &AudioToMidiPreviewState,
    metrics: AudioToMidiViewportMetrics,
) -> usize {
    let preview_count = count_preview_overlay_primitives(state, metrics);
    if state.workbench_harmony_dock_open {
        let dock_count = build_harmony_dock_canvas_commands(
            state,
            metrics.harmony_dock_canvas_size,
            metrics.compact,
        )
        .len();
        preview_count + dock_count
    } else {
        preview_count
    }
}

pub fn build_audio_to_midi_workbench_view(
    state: &AudioToMidiPreviewState,
    metrics: AudioToMidiViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_WORKBENCH_ROOT, root_desc, |root| {
        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(8.0);
        root.container(KEY_WORKBENCH_TOP_BAR, top_desc, |bar| {
            bar.text(
                preview_ui_key("a2m_workbench_title"),
                COPY_WORKBENCH_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 15.5 }),
            );
            bar.badge(
                preview_ui_key("a2m_workbench_subtitle"),
                BadgeDesc::label(COPY_WORKBENCH_SUBTITLE),
            );
            bar.badge(
                preview_ui_key("a2m_workbench_clip"),
                BadgeDesc::label(format!(
                    "{} · {:.1} 拍/分",
                    state.source_clip_name,
                    state.bpm_milli as f32 / 1000.0
                )),
            );
            bar.badge(
                preview_ui_key("a2m_workbench_status"),
                BadgeDesc::label(state.status_notice.clone()),
            );

            let dock_btn_label = if state.workbench_harmony_dock_open {
                COPY_BTN_TOGGLE_DOCK_OPEN
            } else {
                COPY_BTN_TOGGLE_DOCK_CLOSED
            };
            let dock_btn = ButtonDesc::new(Rect::ZERO, dock_btn_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(dock_btn_label);
            bar.button_action(
                KEY_TOGGLE_DOCK_BTN,
                dock_btn,
                AudioToMidiPreviewAction::ToggleWorkbenchHarmonyDock,
            );
        });

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(KEY_WORKBENCH_BODY, body_desc, |row| {
            build_midi_preview_panel(state, metrics, row);

            if state.workbench_harmony_dock_open {
                let dock_panel_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(metrics.harmony_dock_canvas_size.x + 16.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                    .gap(6.0);
                row.container(KEY_HARMONY_DOCK_PANEL, dock_panel_desc, |dock| {
                    dock.text(
                        preview_ui_key("a2m_harmony_dock_title"),
                        COPY_SECTION_HARMONY_DOCK,
                        TextStyle::sized(13.0),
                    );
                    let dock_cmds = build_harmony_dock_canvas_commands(
                        state,
                        metrics.harmony_dock_canvas_size,
                        metrics.compact,
                    );
                    dock.canvas_draw_list(
                        KEY_HARMONY_DOCK_CANVAS,
                        Some(metrics.harmony_dock_canvas_size),
                        dock_cmds,
                    );
                    dock.declare_semantic(
                        KEY_HARMONY_DOCK_CANVAS,
                        Role::Group,
                        COPY_ACC_HARMONY_DOCK_CANVAS,
                    );
                });
            }
        });

        root.declare_semantic(KEY_WORKBENCH_ROOT, Role::Group, COPY_ACC_WORKBENCH_ROOT);
    });
}

pub struct AudioToMidiWorkbenchHarnessApp {
    pub initial_state: AudioToMidiPreviewState,
    pub metrics: AudioToMidiViewportMetrics,
}

impl AudioToMidiWorkbenchHarnessApp {
    pub fn new(state: AudioToMidiPreviewState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: AudioToMidiViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for AudioToMidiWorkbenchHarnessApp {
    type State = AudioToMidiPreviewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AudioToMidiPreviewAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_audio_to_midi_workbench_view(state, self.metrics, builder);
    }
}
