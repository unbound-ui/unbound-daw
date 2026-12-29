use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::step_sequencer::copy::{
    COPY_ACC_CONVERT_MIDI, COPY_ACC_EUC_APPLY, COPY_ACC_EUCLIDEAN_TOGGLE, COPY_ACC_GRID_CANVAS,
    COPY_ACC_SUBLANE_CANVAS, COPY_ACC_SUBLANE_RESET, COPY_ACC_SUBLANE_TOGGLE,
    COPY_BTN_CONVERT_MIDI, COPY_BTN_EUCLIDEAN_CLOSE, COPY_BTN_EUCLIDEAN_OPEN,
    COPY_BTN_SUBLANE_COLLAPSE, COPY_BTN_SUBLANE_EXPAND, COPY_EUC_APPLY, COPY_EUC_PULSES_DEC,
    COPY_EUC_PULSES_INC, COPY_EUC_ROT_DEC, COPY_EUC_ROT_INC, COPY_EUC_STEPS_DEC,
    COPY_EUC_STEPS_INC, COPY_EUC_TITLE, COPY_FILL_BACKBEAT, COPY_FILL_CLEAR, COPY_FILL_EVERY_2,
    COPY_FILL_FOUR_FLOOR, COPY_FILL_INVERT, COPY_FILL_SHIFT_LEFT, COPY_FILL_SHIFT_RIGHT,
    COPY_LANE_LEN_DEC, COPY_LANE_LEN_INC, COPY_LANE_MUTE, COPY_LANE_SOLO, COPY_PANEL_TITLE,
    COPY_SUBLANE_RESET, COPY_SUBTITLE_DRUM_MODE, format_euclidean_summary, format_lane_step_count,
    format_page_label, format_pitch_label, format_sublane_reading, resolution_label, sublane_label,
};
use crate::views::step_sequencer::grid::step_grid_draw_commands;
use crate::views::step_sequencer::state::StepSequencerViewState;
use crate::views::step_sequencer::sublanes::sublane_draw_commands;
use crate::views::step_sequencer::types::{
    KEY_STEP_SEQ_CONVERT_MIDI_BTN, KEY_STEP_SEQ_EUC_APPLY_BTN, KEY_STEP_SEQ_EUC_PULSES_DEC_BTN,
    KEY_STEP_SEQ_EUC_PULSES_INC_BTN, KEY_STEP_SEQ_EUC_ROT_DEC_BTN, KEY_STEP_SEQ_EUC_ROT_INC_BTN,
    KEY_STEP_SEQ_EUC_STEPS_DEC_BTN, KEY_STEP_SEQ_EUC_STEPS_INC_BTN, KEY_STEP_SEQ_EUCLIDEAN_PANEL,
    KEY_STEP_SEQ_EUCLIDEAN_TOGGLE_BTN, KEY_STEP_SEQ_FILL_BACKBEAT_BTN, KEY_STEP_SEQ_FILL_CLEAR_BTN,
    KEY_STEP_SEQ_FILL_EVERY2_BTN, KEY_STEP_SEQ_FILL_FOUR_FLOOR_BTN, KEY_STEP_SEQ_FILL_INVERT_BTN,
    KEY_STEP_SEQ_GRID_CANVAS, KEY_STEP_SEQ_LANES_LIST, KEY_STEP_SEQ_QUICK_FILL_BAR,
    KEY_STEP_SEQ_RES_16_BTN, KEY_STEP_SEQ_RES_32_BTN, KEY_STEP_SEQ_RES_64_BTN, KEY_STEP_SEQ_ROOT,
    KEY_STEP_SEQ_SHIFT_LEFT_BTN, KEY_STEP_SEQ_SHIFT_RIGHT_BTN, KEY_STEP_SEQ_STATUS_ROW,
    KEY_STEP_SEQ_SUBLANE_CANVAS, KEY_STEP_SEQ_SUBLANE_MICRO_BTN, KEY_STEP_SEQ_SUBLANE_PANEL,
    KEY_STEP_SEQ_SUBLANE_PITCH_BTN, KEY_STEP_SEQ_SUBLANE_PROB_BTN,
    KEY_STEP_SEQ_SUBLANE_RATCHET_BTN, KEY_STEP_SEQ_SUBLANE_RESET_BTN,
    KEY_STEP_SEQ_SUBLANE_TOGGLE_BTN, KEY_STEP_SEQ_SUBLANE_VEL_BTN, KEY_STEP_SEQ_TOOLBAR,
    QuickFillPreset, StepSequencerResolution, StepSequencerUiAction, StepSublaneKind,
    step_seq_lane_len_dec_key, step_seq_lane_len_inc_key, step_seq_lane_mute_key,
    step_seq_lane_row_key, step_seq_lane_select_key, step_seq_lane_solo_key, step_seq_page_key,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy)]
pub struct StepSequencerViewProps {
    pub grid_canvas_size: Vec2,
    pub sublane_canvas_size: Vec2,
}

impl Default for StepSequencerViewProps {
    fn default() -> Self {
        Self {
            grid_canvas_size: Vec2::new(720.0, 176.0),
            sublane_canvas_size: Vec2::new(720.0, 92.0),
        }
    }
}

pub fn build_step_sequencer_panel(
    state: &StepSequencerViewState,
    props: &StepSequencerViewProps,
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

    view.container(KEY_STEP_SEQ_ROOT, root_desc, |root| {
        build_toolbar(state, compact, root);
        build_quick_fill_bar(state, compact, root);
        if state.euclidean.expanded {
            build_euclidean_panel(state, compact, root);
        }
        build_lanes_and_grid(state, props, compact, root);
        if state.sublane_expanded {
            build_sublane_panel(state, props, compact, root);
        }
        build_status_row(state, root);
        root.declare_semantic(KEY_STEP_SEQ_ROOT, Role::Group, COPY_PANEL_TITLE);
    });
}

fn build_toolbar(state: &StepSequencerViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_STEP_SEQ_TOOLBAR, row_desc, |bar| {
        bar.text(
            ui_key!("daw_step_seq_title"),
            COPY_PANEL_TITLE,
            TextStyle::sized(if compact { 12.0 } else { 13.0 }),
        );
        if !compact {
            bar.badge(
                ui_key!("daw_step_seq_subtitle"),
                BadgeDesc::label(COPY_SUBTITLE_DRUM_MODE),
            );
        }

        for res in StepSequencerResolution::all() {
            let key = match res {
                StepSequencerResolution::Steps16 => KEY_STEP_SEQ_RES_16_BTN,
                StepSequencerResolution::Steps32 => KEY_STEP_SEQ_RES_32_BTN,
                StepSequencerResolution::Steps64 => KEY_STEP_SEQ_RES_64_BTN,
            };
            let selected = state.resolution == res;
            bar.button_action(
                key,
                ButtonDesc::new(Rect::ZERO, resolution_label(res))
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                StepSequencerUiAction::SetResolution(res),
            );
        }

        let page_count = state.resolution.page_count();
        if page_count > 1 {
            for page in 0..page_count {
                let active = state.current_page == page;
                bar.button_action(
                    step_seq_page_key(page),
                    ButtonDesc::new(Rect::ZERO, format_page_label(page))
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    StepSequencerUiAction::SetPage(page),
                );
            }
        }

        bar.button_action(
            KEY_STEP_SEQ_EUCLIDEAN_TOGGLE_BTN,
            ButtonDesc::new(
                Rect::ZERO,
                if state.euclidean.expanded {
                    COPY_BTN_EUCLIDEAN_CLOSE
                } else {
                    COPY_BTN_EUCLIDEAN_OPEN
                },
            )
            .with_variant(if state.euclidean.expanded {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact(),
            StepSequencerUiAction::ToggleEuclideanPanel,
        );
        bar.declare_semantic(
            KEY_STEP_SEQ_EUCLIDEAN_TOGGLE_BTN,
            Role::Button,
            COPY_ACC_EUCLIDEAN_TOGGLE,
        );

        bar.button_action(
            KEY_STEP_SEQ_SUBLANE_TOGGLE_BTN,
            ButtonDesc::new(
                Rect::ZERO,
                if state.sublane_expanded {
                    COPY_BTN_SUBLANE_COLLAPSE
                } else {
                    COPY_BTN_SUBLANE_EXPAND
                },
            )
            .with_variant(if state.sublane_expanded {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact(),
            StepSequencerUiAction::ToggleSublanePanel,
        );
        bar.declare_semantic(
            KEY_STEP_SEQ_SUBLANE_TOGGLE_BTN,
            Role::Button,
            COPY_ACC_SUBLANE_TOGGLE,
        );

        bar.button_action(
            KEY_STEP_SEQ_CONVERT_MIDI_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_CONVERT_MIDI)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            StepSequencerUiAction::ConvertToMidiClip,
        );
        bar.declare_semantic(
            KEY_STEP_SEQ_CONVERT_MIDI_BTN,
            Role::Button,
            COPY_ACC_CONVERT_MIDI,
        );
    });
}

fn build_quick_fill_bar(state: &StepSequencerViewState, compact: bool, root: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    let lane_index = state.selected_lane_index;
    root.container(KEY_STEP_SEQ_QUICK_FILL_BAR, row_desc, |bar| {
        let core_items = [
            (
                KEY_STEP_SEQ_FILL_FOUR_FLOOR_BTN,
                COPY_FILL_FOUR_FLOOR,
                QuickFillPreset::FourOnFloor,
            ),
            (
                KEY_STEP_SEQ_FILL_BACKBEAT_BTN,
                COPY_FILL_BACKBEAT,
                QuickFillPreset::BackbeatSnare,
            ),
            (
                KEY_STEP_SEQ_FILL_EVERY2_BTN,
                COPY_FILL_EVERY_2,
                QuickFillPreset::Every2Steps,
            ),
            (
                KEY_STEP_SEQ_FILL_CLEAR_BTN,
                COPY_FILL_CLEAR,
                QuickFillPreset::Clear,
            ),
        ];
        for (key, label, preset) in core_items {
            bar.button_action(
                key,
                ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                StepSequencerUiAction::ApplyQuickFill { lane_index, preset },
            );
        }

        if !compact {
            let extra_items = [
                (
                    KEY_STEP_SEQ_FILL_INVERT_BTN,
                    COPY_FILL_INVERT,
                    QuickFillPreset::Invert,
                ),
                (
                    KEY_STEP_SEQ_SHIFT_LEFT_BTN,
                    COPY_FILL_SHIFT_LEFT,
                    QuickFillPreset::ShiftLeft,
                ),
                (
                    KEY_STEP_SEQ_SHIFT_RIGHT_BTN,
                    COPY_FILL_SHIFT_RIGHT,
                    QuickFillPreset::ShiftRight,
                ),
            ];
            for (key, label, preset) in extra_items {
                bar.button_action(
                    key,
                    ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    StepSequencerUiAction::ApplyQuickFill { lane_index, preset },
                );
            }
        }
    });
}

fn build_euclidean_panel(
    state: &StepSequencerViewState,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_STEP_SEQ_EUCLIDEAN_PANEL, panel_desc, |row| {
        row.text(
            ui_key!("daw_step_seq_euc_title"),
            COPY_EUC_TITLE,
            TextStyle::sized(12.0),
        );
        row.badge(
            ui_key!("daw_step_seq_euc_summary"),
            BadgeDesc::label(format_euclidean_summary(
                state.euclidean.steps,
                state.euclidean.pulses,
                state.euclidean.rotation,
            )),
        );

        let controls = [
            (
                KEY_STEP_SEQ_EUC_STEPS_DEC_BTN,
                COPY_EUC_STEPS_DEC,
                StepSequencerUiAction::AdjustEuclideanSteps(-1),
            ),
            (
                KEY_STEP_SEQ_EUC_STEPS_INC_BTN,
                COPY_EUC_STEPS_INC,
                StepSequencerUiAction::AdjustEuclideanSteps(1),
            ),
            (
                KEY_STEP_SEQ_EUC_PULSES_DEC_BTN,
                COPY_EUC_PULSES_DEC,
                StepSequencerUiAction::AdjustEuclideanPulses(-1),
            ),
            (
                KEY_STEP_SEQ_EUC_PULSES_INC_BTN,
                COPY_EUC_PULSES_INC,
                StepSequencerUiAction::AdjustEuclideanPulses(1),
            ),
            (
                KEY_STEP_SEQ_EUC_ROT_DEC_BTN,
                COPY_EUC_ROT_DEC,
                StepSequencerUiAction::AdjustEuclideanRotation(-1),
            ),
            (
                KEY_STEP_SEQ_EUC_ROT_INC_BTN,
                COPY_EUC_ROT_INC,
                StepSequencerUiAction::AdjustEuclideanRotation(1),
            ),
        ];

        for (key, label, action) in controls {
            row.button_action(
                key,
                ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                action,
            );
        }

        row.button_action(
            KEY_STEP_SEQ_EUC_APPLY_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_EUC_APPLY)
                .with_variant(ButtonVariant::Primary)
                .compact(),
            StepSequencerUiAction::ApplyEuclideanToLane {
                lane_index: state.selected_lane_index,
            },
        );
        row.declare_semantic(KEY_STEP_SEQ_EUC_APPLY_BTN, Role::Button, COPY_ACC_EUC_APPLY);
    });
}

fn build_lanes_and_grid(
    state: &StepSequencerViewState,
    props: &StepSequencerViewProps,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let lanes_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(4.0);

    root.container(KEY_STEP_SEQ_LANES_LIST, lanes_desc, |list| {
        for (lane_idx, lane) in state.lanes.iter().enumerate() {
            let selected = lane_idx == state.selected_lane_index;
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(if selected {
                    Token::ACCENT_SOFT.raw()
                } else {
                    Token::SURFACE_SUNKEN.raw()
                })
                .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
                .gap(if compact { 4.0 } else { 6.0 });

            list.container(step_seq_lane_row_key(lane_idx), row_desc, |row| {
                row.button_action(
                    step_seq_lane_select_key(lane_idx),
                    ButtonDesc::new(Rect::ZERO, lane.name.clone())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    StepSequencerUiAction::SelectLane {
                        lane_index: lane_idx,
                    },
                );

                row.button_action(
                    step_seq_lane_mute_key(lane_idx),
                    ButtonDesc::new(Rect::ZERO, COPY_LANE_MUTE)
                        .with_variant(if lane.mute {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    StepSequencerUiAction::ToggleLaneMute {
                        lane_index: lane_idx,
                    },
                );

                row.button_action(
                    step_seq_lane_solo_key(lane_idx),
                    ButtonDesc::new(Rect::ZERO, COPY_LANE_SOLO)
                        .with_variant(if lane.solo {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    StepSequencerUiAction::ToggleLaneSolo {
                        lane_index: lane_idx,
                    },
                );

                if !compact {
                    row.badge(
                        ui_key!("daw_step_seq_lane_pitch") ^ (lane_idx as u64 + 1),
                        BadgeDesc::label(format_pitch_label(lane.target_pitch)),
                    );
                }

                row.badge(
                    ui_key!("daw_step_seq_lane_len") ^ (lane_idx as u64 + 1),
                    BadgeDesc::label(format_lane_step_count(lane.step_count)),
                );

                row.button_action(
                    step_seq_lane_len_dec_key(lane_idx),
                    ButtonDesc::new(Rect::ZERO, COPY_LANE_LEN_DEC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    StepSequencerUiAction::AdjustLaneStepCount {
                        lane_index: lane_idx,
                        delta: -1,
                    },
                );

                row.button_action(
                    step_seq_lane_len_inc_key(lane_idx),
                    ButtonDesc::new(Rect::ZERO, COPY_LANE_LEN_INC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    StepSequencerUiAction::AdjustLaneStepCount {
                        lane_index: lane_idx,
                        delta: 1,
                    },
                );
            });
        }
    });

    let grid_w = props.grid_canvas_size.x.max(240.0);
    let grid_h = props.grid_canvas_size.y.max(96.0);
    let grid_cmds = step_grid_draw_commands(state, Vec2::new(grid_w, grid_h));
    root.canvas_draw_list(
        KEY_STEP_SEQ_GRID_CANVAS,
        Some(Vec2::new(grid_w, grid_h)),
        grid_cmds,
    );
    root.declare_semantic(KEY_STEP_SEQ_GRID_CANVAS, Role::Canvas, COPY_ACC_GRID_CANVAS);
}

fn build_sublane_panel(
    state: &StepSequencerViewState,
    props: &StepSequencerViewProps,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
        .gap(4.0);

    root.container(KEY_STEP_SEQ_SUBLANE_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if compact { 4.0 } else { 6.0 });

        panel.container(ui_key!("daw_step_seq_sublane_header"), header_desc, |row| {
            for kind in StepSublaneKind::all() {
                let key = match kind {
                    StepSublaneKind::Velocity => KEY_STEP_SEQ_SUBLANE_VEL_BTN,
                    StepSublaneKind::Probability => KEY_STEP_SEQ_SUBLANE_PROB_BTN,
                    StepSublaneKind::MicroTiming => KEY_STEP_SEQ_SUBLANE_MICRO_BTN,
                    StepSublaneKind::Ratchet => KEY_STEP_SEQ_SUBLANE_RATCHET_BTN,
                    StepSublaneKind::PitchOffset => KEY_STEP_SEQ_SUBLANE_PITCH_BTN,
                };
                row.button_action(
                    key,
                    ButtonDesc::new(Rect::ZERO, sublane_label(kind))
                        .with_variant(if state.active_sublane == kind {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    StepSequencerUiAction::SelectSublane(kind),
                );
            }

            if let Some(sel) = state.selected_step
                && let Some(lane) = state.lanes.get(sel.lane_index)
                && let Some(cell) = lane.step_at(sel.step_index)
            {
                row.badge(
                    ui_key!("daw_step_seq_sublane_reading"),
                    BadgeDesc::label(format_sublane_reading(
                        state.active_sublane,
                        cell.velocity,
                        cell.probability,
                        cell.micro_timing_ticks,
                        cell.ratchet_count,
                        cell.pitch_offset,
                    )),
                );

                row.button_action(
                    KEY_STEP_SEQ_SUBLANE_RESET_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_SUBLANE_RESET)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    StepSequencerUiAction::ResetStepParam {
                        lane_index: sel.lane_index,
                        step_index: sel.step_index,
                        sublane: state.active_sublane,
                    },
                );
                row.declare_semantic(
                    KEY_STEP_SEQ_SUBLANE_RESET_BTN,
                    Role::Button,
                    COPY_ACC_SUBLANE_RESET,
                );
            }
        });

        let sub_w = props.sublane_canvas_size.x.max(240.0);
        let sub_h = props.sublane_canvas_size.y.max(64.0);
        let sub_cmds = sublane_draw_commands(state, Vec2::new(sub_w, sub_h));
        panel.canvas_draw_list(
            KEY_STEP_SEQ_SUBLANE_CANVAS,
            Some(Vec2::new(sub_w, sub_h)),
            sub_cmds,
        );
        panel.declare_semantic(
            KEY_STEP_SEQ_SUBLANE_CANVAS,
            Role::Canvas,
            COPY_ACC_SUBLANE_CANVAS,
        );
    });
}

fn build_status_row(state: &StepSequencerViewState, root: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    root.container(KEY_STEP_SEQ_STATUS_ROW, row_desc, |row| {
        row.text(
            ui_key!("daw_step_seq_status_text"),
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
}
