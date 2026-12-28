use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::sampler_matrix::canvas::build_key_velocity_matrix_commands;
use crate::views::sampler_matrix::copy::{
    COPY_ACC_CYCLE_CHOKE, COPY_ACC_CYCLE_RR, COPY_ACC_LOOP_TOGGLE, COPY_ACC_MATRIX_CANVAS,
    COPY_ACC_MODE_DRUM, COPY_ACC_MODE_MULTI, COPY_ACC_REDO, COPY_ACC_RESET_ZONE, COPY_ACC_UNDO,
    COPY_BTN_ADSR_ATTACK_INC, COPY_BTN_ADSR_DECAY_INC, COPY_BTN_ADSR_RELEASE_INC,
    COPY_BTN_ADSR_SUSTAIN_INC, COPY_BTN_CYCLE_CHOKE, COPY_BTN_CYCLE_RR, COPY_BTN_FRAME_END_DEC,
    COPY_BTN_FRAME_START_INC, COPY_BTN_KEY_MAX_DEC, COPY_BTN_KEY_MAX_INC, COPY_BTN_KEY_MIN_DEC,
    COPY_BTN_KEY_MIN_INC, COPY_BTN_PITCH_CENT_DEC, COPY_BTN_PITCH_CENT_INC,
    COPY_BTN_PITCH_SEMI_DEC, COPY_BTN_PITCH_SEMI_INC, COPY_BTN_REDO, COPY_BTN_RESET_ZONE,
    COPY_BTN_UNDO, COPY_BTN_VEL_MAX_DEC, COPY_BTN_VEL_MAX_INC, COPY_BTN_VEL_MIN_DEC,
    COPY_BTN_VEL_MIN_INC, COPY_EMPTY_SELECTION_HINT, COPY_LABEL_LOOP_OFF, COPY_LABEL_LOOP_ON,
    COPY_MODE_DRUM_PAD_16, COPY_MODE_MULTI_SAMPLER, COPY_PANEL_TITLE, format_choke_badge,
    format_filter_envelope, format_frame_range, format_key_range, format_loop_range,
    format_pad_caption, format_pitch_tune, format_round_robin_badge, format_velocity_range,
};
use crate::views::sampler_matrix::state::SamplerMatrixViewState;
use crate::views::sampler_matrix::types::{
    KEY_SAMPLER_ADSR_ATTACK_INC_BTN, KEY_SAMPLER_ADSR_DECAY_INC_BTN,
    KEY_SAMPLER_ADSR_RELEASE_INC_BTN, KEY_SAMPLER_ADSR_SUSTAIN_INC_BTN,
    KEY_SAMPLER_CHOKE_CYCLE_BTN, KEY_SAMPLER_FRAME_END_DEC_BTN, KEY_SAMPLER_FRAME_START_INC_BTN,
    KEY_SAMPLER_INSPECTOR, KEY_SAMPLER_KEY_MAX_DEC_BTN, KEY_SAMPLER_KEY_MAX_INC_BTN,
    KEY_SAMPLER_KEY_MIN_DEC_BTN, KEY_SAMPLER_KEY_MIN_INC_BTN, KEY_SAMPLER_LOOP_TOGGLE_BTN,
    KEY_SAMPLER_MATRIX_CANVAS, KEY_SAMPLER_MODE_DRUM_BTN, KEY_SAMPLER_MODE_MULTI_BTN,
    KEY_SAMPLER_NOTICE_ROW, KEY_SAMPLER_PAD_GRID, KEY_SAMPLER_PITCH_CENT_DEC_BTN,
    KEY_SAMPLER_PITCH_CENT_INC_BTN, KEY_SAMPLER_PITCH_SEMI_DEC_BTN, KEY_SAMPLER_PITCH_SEMI_INC_BTN,
    KEY_SAMPLER_REDO_BTN, KEY_SAMPLER_RESET_ZONE_BTN, KEY_SAMPLER_ROOT, KEY_SAMPLER_RR_CYCLE_BTN,
    KEY_SAMPLER_TOOLBAR, KEY_SAMPLER_UNDO_BTN, KEY_SAMPLER_VEL_MAX_DEC_BTN,
    KEY_SAMPLER_VEL_MAX_INC_BTN, KEY_SAMPLER_VEL_MIN_DEC_BTN, KEY_SAMPLER_VEL_MIN_INC_BTN,
    KEY_SAMPLER_ZONE_LIST, SamplerMatrixAction, SamplerMatrixMode, SamplerZoneEntry,
    sampler_pad_key, sampler_zone_row_key,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy)]
pub struct SamplerMatrixViewProps {
    pub canvas_size: Vec2,
}

impl Default for SamplerMatrixViewProps {
    fn default() -> Self {
        Self {
            canvas_size: Vec2::new(760.0, 150.0),
        }
    }
}

pub fn build_sampler_matrix_panel(
    state: &SamplerMatrixViewState,
    props: &SamplerMatrixViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let compact = state.is_compact_viewport();
    let surface = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .fill(surface.raw())
        .gap(6.0);

    view.container(KEY_SAMPLER_ROOT, root_desc, |root| {
        build_toolbar(state, compact, root);
        build_notice_row(state, compact, root);

        match state.mode {
            SamplerMatrixMode::MultiSampler => {
                build_multi_sampler_area(state, props, compact, root)
            }
            SamplerMatrixMode::DrumPad16 => build_drum_pad_grid(state, compact, root),
        }

        build_inspector(state, compact, root);
    });
}

fn build_toolbar(state: &SamplerMatrixViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_SAMPLER_TOOLBAR, row_desc, |bar| {
        bar.text(
            ui_key!("daw_sampler_matrix_title"),
            COPY_PANEL_TITLE,
            TextStyle::sized(if compact { 12.0 } else { 13.0 }),
        );

        let is_multi = state.mode == SamplerMatrixMode::MultiSampler;
        bar.button_action(
            KEY_SAMPLER_MODE_MULTI_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_MODE_MULTI_SAMPLER)
                .with_variant(if is_multi {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::SwitchMode(SamplerMatrixMode::MultiSampler),
        );
        bar.declare_semantic(
            KEY_SAMPLER_MODE_MULTI_BTN,
            Role::Button,
            COPY_ACC_MODE_MULTI,
        );

        bar.button_action(
            KEY_SAMPLER_MODE_DRUM_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_MODE_DRUM_PAD_16)
                .with_variant(if !is_multi {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::SwitchMode(SamplerMatrixMode::DrumPad16),
        );
        bar.declare_semantic(KEY_SAMPLER_MODE_DRUM_BTN, Role::Button, COPY_ACC_MODE_DRUM);

        bar.button_action(
            KEY_SAMPLER_RESET_ZONE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_ZONE)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::ResetSelectedZone,
        );
        bar.declare_semantic(
            KEY_SAMPLER_RESET_ZONE_BTN,
            Role::Button,
            COPY_ACC_RESET_ZONE,
        );

        bar.button_action(
            KEY_SAMPLER_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if state.can_undo() {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::Undo,
        );
        bar.declare_semantic(KEY_SAMPLER_UNDO_BTN, Role::Button, COPY_ACC_UNDO);

        bar.button_action(
            KEY_SAMPLER_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if state.can_redo() {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::Redo,
        );
        bar.declare_semantic(KEY_SAMPLER_REDO_BTN, Role::Button, COPY_ACC_REDO);
    });
}

fn build_notice_row(state: &SamplerMatrixViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_SAMPLER_NOTICE_ROW, row_desc, |row| {
        row.badge(
            ui_key!("daw_sampler_matrix_status_badge"),
            BadgeDesc::label(state.status_notice.clone()),
        );
        if let Some(warning) = &state.validation_warning {
            row.badge(
                ui_key!("daw_sampler_matrix_warning_badge"),
                BadgeDesc::label(warning.clone()),
            );
        }
    });
}

fn build_multi_sampler_area(
    state: &SamplerMatrixViewState,
    props: &SamplerMatrixViewProps,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let canvas_w = props.canvas_size.x.max(240.0);
    let canvas_h = props.canvas_size.y.max(96.0);
    let cmds = build_key_velocity_matrix_commands(state, Vec2::new(canvas_w, canvas_h));
    root.canvas_draw_list(
        KEY_SAMPLER_MATRIX_CANVAS,
        Some(Vec2::new(canvas_w, canvas_h)),
        cmds,
    );
    root.declare_semantic(
        KEY_SAMPLER_MATRIX_CANVAS,
        Role::Canvas,
        COPY_ACC_MATRIX_CANVAS,
    );

    let list_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });
    let visible_limit = if compact { 6 } else { 8 };

    root.container(KEY_SAMPLER_ZONE_LIST, list_desc, |row| {
        for zone in state.zones.iter().take(visible_limit) {
            let selected = state.selected_zone_id == Some(zone.zone_id);
            let label = format!("{} ({}–{})", zone.slice_name, zone.vel_min, zone.vel_max);
            row.button_action(
                sampler_zone_row_key(zone.zone_id),
                ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                SamplerMatrixAction::SelectZone(zone.zone_id),
            );
        }
    });
}

fn build_drum_pad_grid(state: &SamplerMatrixViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let grid_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_SAMPLER_PAD_GRID, grid_desc, |grid| {
        for row_idx in 0..4_u8 {
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(if compact { 4.0 } else { 6.0 });
            grid.container(
                ui_key!("daw_sampler_matrix_pad_row").wrapping_add(u64::from(row_idx) + 1),
                row_desc,
                |row| {
                    for col_idx in 0..4_u8 {
                        let pad = row_idx * 4 + col_idx;
                        let zone = state.zone_for_pad(pad);
                        let slice_name = zone.map_or("空槽位", |z| z.slice_name.as_str());
                        let caption = format_pad_caption(pad, slice_name);
                        let is_selected = state.selected_pad_index == pad;
                        let is_triggered =
                            zone.is_some_and(|z| state.last_triggered_zone_id == Some(z.zone_id));
                        let variant = if is_selected || is_triggered {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        };
                        row.button_action(
                            sampler_pad_key(pad),
                            ButtonDesc::new(Rect::ZERO, caption)
                                .with_variant(variant)
                                .compact(),
                            SamplerMatrixAction::TriggerPad(pad),
                        );
                    }
                },
            );
        }
    });
}

fn build_inspector(state: &SamplerMatrixViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let inspector_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_SAMPLER_INSPECTOR, inspector_desc, |panel| {
        let Some(zone) = state.selected_zone() else {
            panel.text(
                ui_key!("daw_sampler_matrix_empty_hint"),
                COPY_EMPTY_SELECTION_HINT,
                TextStyle::sized(12.0),
            );
            return;
        };

        build_inspector_summary_row(zone, compact, panel);
        build_inspector_range_controls(compact, panel);
        build_inspector_tune_and_envelope_controls(zone, compact, panel);
        build_inspector_group_controls(zone, compact, panel);
    });
}

fn build_inspector_summary_row(
    zone: &SamplerZoneEntry,
    compact: bool,
    panel: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    panel.container(ui_key!("daw_sampler_matrix_summary_row"), row_desc, |row| {
        row.badge(
            ui_key!("daw_sampler_matrix_slice_badge"),
            BadgeDesc::label(zone.slice_name.clone()),
        );
        row.badge(
            ui_key!("daw_sampler_matrix_key_badge"),
            BadgeDesc::label(format_key_range(zone.key_min, zone.key_max)),
        );
        row.badge(
            ui_key!("daw_sampler_matrix_vel_badge"),
            BadgeDesc::label(format_velocity_range(zone.vel_min, zone.vel_max)),
        );
        row.badge(
            ui_key!("daw_sampler_matrix_frame_badge"),
            BadgeDesc::label(format_frame_range(zone.start_frame, zone.end_frame)),
        );
        row.badge(
            ui_key!("daw_sampler_matrix_loop_badge"),
            BadgeDesc::label(format_loop_range(zone.loop_range)),
        );
    });
}

fn build_inspector_range_controls(compact: bool, panel: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    panel.container(ui_key!("daw_sampler_matrix_range_row"), row_desc, |row| {
        row.button_action(
            KEY_SAMPLER_KEY_MIN_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_KEY_MIN_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepKeyMin(-1),
        );
        row.button_action(
            KEY_SAMPLER_KEY_MIN_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_KEY_MIN_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepKeyMin(1),
        );
        row.button_action(
            KEY_SAMPLER_KEY_MAX_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_KEY_MAX_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepKeyMax(-1),
        );
        row.button_action(
            KEY_SAMPLER_KEY_MAX_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_KEY_MAX_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepKeyMax(1),
        );
        row.button_action(
            KEY_SAMPLER_VEL_MIN_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_VEL_MIN_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepVelMin(-8),
        );
        row.button_action(
            KEY_SAMPLER_VEL_MIN_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_VEL_MIN_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepVelMin(8),
        );
        row.button_action(
            KEY_SAMPLER_VEL_MAX_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_VEL_MAX_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepVelMax(-8),
        );
        row.button_action(
            KEY_SAMPLER_VEL_MAX_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_VEL_MAX_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepVelMax(8),
        );
    });
}

fn build_inspector_tune_and_envelope_controls(
    zone: &SamplerZoneEntry,
    compact: bool,
    panel: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    panel.container(ui_key!("daw_sampler_matrix_tune_row"), row_desc, |row| {
        row.badge(
            ui_key!("daw_sampler_matrix_pitch_badge"),
            BadgeDesc::label(format_pitch_tune(zone.pitch_tune)),
        );
        row.button_action(
            KEY_SAMPLER_PITCH_SEMI_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_PITCH_SEMI_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepPitchSemitones(-1),
        );
        row.button_action(
            KEY_SAMPLER_PITCH_SEMI_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_PITCH_SEMI_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepPitchSemitones(1),
        );
        row.button_action(
            KEY_SAMPLER_PITCH_CENT_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_PITCH_CENT_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepPitchCents(-5),
        );
        row.button_action(
            KEY_SAMPLER_PITCH_CENT_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_PITCH_CENT_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepPitchCents(5),
        );
        row.button_action(
            KEY_SAMPLER_FRAME_START_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_FRAME_START_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepStartFrame(1_200),
        );
        row.button_action(
            KEY_SAMPLER_FRAME_END_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_FRAME_END_DEC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepEndFrame(-1_200),
        );
        row.button_action(
            KEY_SAMPLER_LOOP_TOGGLE_BTN,
            ButtonDesc::new(
                Rect::ZERO,
                if zone.loop_range.enabled {
                    COPY_LABEL_LOOP_ON
                } else {
                    COPY_LABEL_LOOP_OFF
                },
            )
            .with_variant(if zone.loop_range.enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact(),
            SamplerMatrixAction::ToggleLoop,
        );
        row.declare_semantic(
            KEY_SAMPLER_LOOP_TOGGLE_BTN,
            Role::Button,
            COPY_ACC_LOOP_TOGGLE,
        );
    });

    let env_row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    panel.container(ui_key!("daw_sampler_matrix_env_row"), env_row_desc, |row| {
        row.badge(
            ui_key!("daw_sampler_matrix_env_badge"),
            BadgeDesc::label(format_filter_envelope(zone.filter_adsr)),
        );
        row.button_action(
            KEY_SAMPLER_ADSR_ATTACK_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ADSR_ATTACK_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepFilterAttackMs(5.0),
        );
        row.button_action(
            KEY_SAMPLER_ADSR_DECAY_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ADSR_DECAY_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepFilterDecayMs(20.0),
        );
        row.button_action(
            KEY_SAMPLER_ADSR_SUSTAIN_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ADSR_SUSTAIN_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepFilterSustain(0.10),
        );
        row.button_action(
            KEY_SAMPLER_ADSR_RELEASE_INC_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ADSR_RELEASE_INC)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            SamplerMatrixAction::StepFilterReleaseMs(30.0),
        );
    });
}

fn build_inspector_group_controls(
    zone: &SamplerZoneEntry,
    compact: bool,
    panel: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    panel.container(ui_key!("daw_sampler_matrix_group_row"), row_desc, |row| {
        row.badge(
            ui_key!("daw_sampler_matrix_rr_badge"),
            BadgeDesc::label(format_round_robin_badge(zone.round_robin)),
        );
        row.button_action(
            KEY_SAMPLER_RR_CYCLE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_RR)
                .with_variant(if zone.round_robin.is_some() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::CycleRoundRobinGroup,
        );
        row.declare_semantic(KEY_SAMPLER_RR_CYCLE_BTN, Role::Button, COPY_ACC_CYCLE_RR);

        row.badge(
            ui_key!("daw_sampler_matrix_choke_badge"),
            BadgeDesc::label(format_choke_badge(zone.choke_group)),
        );
        row.button_action(
            KEY_SAMPLER_CHOKE_CYCLE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_CHOKE)
                .with_variant(if zone.choke_group.is_some() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            SamplerMatrixAction::CycleChokeGroup,
        );
        row.declare_semantic(
            KEY_SAMPLER_CHOKE_CYCLE_BTN,
            Role::Button,
            COPY_ACC_CYCLE_CHOKE,
        );
    });
}
