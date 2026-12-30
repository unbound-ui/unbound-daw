use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_choir_stage_ui::copy::{
    COPY_AXIS_CENTER, COPY_AXIS_LEFT, COPY_AXIS_RIGHT, COPY_EMPTY_STAGE_HINT, COPY_LEAD_LABEL,
    COPY_RING_FAR, COPY_RING_MID, COPY_RING_NEAR, COPY_STAGE_SUBTITLE, COPY_STAGE_TITLE,
    COPY_VOICE_MUTED, COPY_VOICE_SOLO, format_selected_voice_summary,
};
use crate::views::vocal_choir_stage_ui::state::{
    MAX_CHOIR_VOICES, STAGE_DISC_MAX_PRIMITIVES, VocalChoirStageLayout, VocalChoirStageUiState,
};
use crate::views::vocal_choir_stage_ui::theme_bridge::VocalChoirStageColors;

pub fn push_stage_canvas_commands(
    state: &VocalChoirStageUiState,
    layout: &VocalChoirStageLayout,
    colors: &VocalChoirStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.stage_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.panel_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 12.0, 180.0, 18.0),
        COPY_STAGE_TITLE,
        13.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + 30.0,
            panel.size.x - 28.0,
            14.0,
        ),
        COPY_STAGE_SUBTITLE,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));

    let center = layout.stage_disc_center;
    let radius = layout.stage_disc_radius;
    let lead = layout.lead_center_pos();

    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: VocalChoirStageColors::draw2d(colors.plot_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_strong),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let ring_specs: [(f32, &str); 3] = [
        (0.75, COPY_RING_FAR),
        (0.50, COPY_RING_MID),
        (0.25, COPY_RING_NEAR),
    ];
    for (scale, label) in ring_specs {
        let r = radius * scale;
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: VocalChoirStageColors::draw2d(colors.plot_bg.with_alpha(0)),
            stroke: VocalChoirStageColors::draw2d(colors.grid_minor),
            stroke_width: 1.0,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x + 4.0, center.y - r + 2.0, 36.0, 12.0),
            label,
            9.0,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x - radius, center.y),
        end: Vec2::new(center.x + radius, center.y),
        color: VocalChoirStageColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x, center.y - radius),
        end: Vec2::new(center.x, center.y + radius),
        color: VocalChoirStageColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.65,
    });

    let diag = radius * std::f32::consts::FRAC_1_SQRT_2;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x - diag, center.y - diag),
        end: Vec2::new(center.x + diag, center.y + diag),
        color: VocalChoirStageColors::draw2d(colors.grid_minor),
        width: 0.8,
        opacity: 0.45,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x + diag, center.y - diag),
        end: Vec2::new(center.x - diag, center.y + diag),
        color: VocalChoirStageColors::draw2d(colors.grid_minor),
        width: 0.8,
        opacity: 0.45,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - radius + 4.0, center.y + 4.0, 44.0, 13.0),
        COPY_AXIS_LEFT,
        9.5,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x + radius - 46.0, center.y + 4.0, 44.0, 13.0),
        COPY_AXIS_RIGHT,
        9.5,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 16.0, center.y - radius + 4.0, 34.0, 13.0),
        COPY_AXIS_CENTER,
        9.5,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));

    let lead_pulse_r = 15.0 + state.lead_rms_norm.clamp(0.0, 1.0) * 11.0;
    cmds.push(Draw2dCommand::Circle {
        center: lead,
        radius: lead_pulse_r,
        fill: VocalChoirStageColors::draw2d(colors.lead_anchor.with_alpha(38)),
        stroke: VocalChoirStageColors::draw2d(colors.lead_anchor),
        stroke_width: 1.2,
        opacity: 0.72,
    });
    cmds.push(Draw2dCommand::Circle {
        center: lead,
        radius: 13.0,
        fill: VocalChoirStageColors::draw2d(colors.lead_anchor),
        stroke: VocalChoirStageColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lead.x - 14.0, lead.y - 6.0, 28.0, 13.0),
        COPY_LEAD_LABEL,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_on_accent),
    ));

    for voice in state.voices.iter().take(MAX_CHOIR_VOICES) {
        if !voice.enabled {
            continue;
        }
        let pos = layout.stage_point_for_voice(voice.pan_norm, voice.depth_norm);
        let is_selected = state.selected_voice_slot == Some(voice.slot);
        let base_accent = colors.voice_accent(usize::from(voice.slot));
        let node_color = if voice.muted {
            colors.text_disabled
        } else {
            base_accent
        };

        cmds.push(Draw2dCommand::Line {
            start: lead,
            end: pos,
            color: VocalChoirStageColors::draw2d(if is_selected {
                colors.accent_primary
            } else {
                node_color
            }),
            width: if is_selected { 1.8 } else { 1.0 },
            opacity: if is_selected { 0.85 } else { 0.35 },
        });

        let pulse_r = 16.0 + voice.rms_norm.clamp(0.0, 1.0) * 14.0;
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: pulse_r,
            fill: VocalChoirStageColors::draw2d(node_color.with_alpha(if voice.muted {
                18
            } else {
                44
            })),
            stroke: VocalChoirStageColors::draw2d(node_color),
            stroke_width: if is_selected { 1.5 } else { 1.0 },
            opacity: if voice.muted { 0.32 } else { 0.78 },
        });

        if is_selected {
            cmds.push(Draw2dCommand::Circle {
                center: pos,
                radius: 20.0,
                fill: VocalChoirStageColors::draw2d(colors.selection_fill.with_alpha(48)),
                stroke: VocalChoirStageColors::draw2d(colors.focus_ring),
                stroke_width: 2.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: 14.5,
            fill: VocalChoirStageColors::draw2d(node_color),
            stroke: VocalChoirStageColors::draw2d(if is_selected {
                colors.text_on_accent
            } else {
                colors.border_strong
            }),
            stroke_width: if is_selected { 1.8 } else { 1.1 },
            opacity: if voice.muted { 0.55 } else { 1.0 },
        });

        let badge = format!("{}{}", voice.slot + 1, voice.role_short);
        cmds.push(Draw2dCommand::text(
            Rect::new(pos.x - 14.0, pos.y - 6.0, 28.0, 13.0),
            badge,
            9.5,
            VocalChoirStageColors::draw2d(colors.text_on_accent),
        ));

        if voice.soloed || voice.muted {
            let status_text = if voice.muted {
                COPY_VOICE_MUTED
            } else {
                COPY_VOICE_SOLO
            };
            let tag_rect = Rect::new(pos.x - 16.0, pos.y + 16.0, 32.0, 13.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: tag_rect,
                radii: [4.0; 4],
                fill: VocalChoirStageColors::draw2d(if voice.muted {
                    colors.status_error_soft
                } else {
                    colors.status_warning_soft
                }),
                stroke: VocalChoirStageColors::draw2d(if voice.muted {
                    colors.status_error
                } else {
                    colors.status_warning
                }),
                stroke_width: 0.9,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(tag_rect.origin.x + 4.0, tag_rect.origin.y + 1.0, 24.0, 11.0),
                status_text,
                8.5,
                VocalChoirStageColors::draw2d(colors.text_primary),
            ));
        }
    }

    let footer = layout.stage_footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [6.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.card_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(selected) = state.selected_voice() {
        let line = format_selected_voice_summary(
            selected.slot,
            &selected.name_zh,
            selected.pan_norm,
            selected.depth_norm,
            selected.micro_delay_ms,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                footer.origin.x + 12.0,
                footer.origin.y + 10.0,
                footer.size.x - 24.0,
                16.0,
            ),
            line,
            11.0,
            VocalChoirStageColors::draw2d(colors.text_primary),
        ));
        let sub = format!(
            "当前电平时域峰值 {:.1} 分贝 · 音程 {:+} 半音",
            selected.rms_db.clamp(-96.0, 12.0),
            selected.interval_semitones
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                footer.origin.x + 12.0,
                footer.origin.y + 30.0,
                footer.size.x - 24.0,
                14.0,
            ),
            sub,
            10.0,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                footer.origin.x + 12.0,
                footer.origin.y + 19.0,
                footer.size.x - 24.0,
                18.0,
            ),
            COPY_EMPTY_STAGE_HINT,
            10.5,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > STAGE_DISC_MAX_PRIMITIVES {
        cmds.truncate(start_len + STAGE_DISC_MAX_PRIMITIVES);
        STAGE_DISC_MAX_PRIMITIVES
    } else {
        drawn
    }
}
