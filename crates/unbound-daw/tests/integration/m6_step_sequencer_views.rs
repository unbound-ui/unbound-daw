use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::views::step_sequencer::*;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

struct StepSequencerHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
}

struct StepSequencerHarnessState {
    sequencer: StepSequencerViewState,
    received_actions: Vec<StepSequencerUiAction>,
}

impl Application for StepSequencerHarnessApp {
    type State = StepSequencerHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        StepSequencerHarnessState {
            sequencer: StepSequencerViewState::with_viewport(
                self.viewport_width,
                self.scale_factor,
                self.initial_theme,
            ),
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.sequencer.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<StepSequencerUiAction>(ctx) {
            state.received_actions.push(action.clone());
            if state.sequencer.apply_action(&action) {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let grid_w = (self.viewport_width - 24.0).max(240.0);
        let props = StepSequencerViewProps {
            grid_canvas_size: Vec2::new(grid_w, 176.0),
            sublane_canvas_size: Vec2::new(grid_w, 92.0),
        };
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(760.0))
            .gap(6.0);
        view.container(ui_key!("daw_m6_step_seq_test_root"), root_desc, |col| {
            build_step_sequencer_panel(&state.sequencer, &props, col);
        });
    }
}

fn bits_to_string(bits: &[bool]) -> String {
    bits.iter().map(|&b| if b { 'x' } else { '.' }).collect()
}

#[test]
fn euclidean_bjorklund_classic_rhythms_and_rotations_parity() {
    let mut out = [false; MAX_STEP_COUNT];

    let len_3_8 = generate_euclidean_pattern(8, 3, 0, &mut out);
    assert_eq!(len_3_8, 8);
    assert_eq!(bits_to_string(&out[..len_3_8]), "x..x..x.");

    let len_5_8 = generate_euclidean_pattern(8, 5, 0, &mut out);
    assert_eq!(len_5_8, 8);
    assert_eq!(bits_to_string(&out[..len_5_8]), "x.xx.xx.");

    let len_5_16 = generate_euclidean_pattern(16, 5, 0, &mut out);
    assert_eq!(len_5_16, 16);
    assert_eq!(bits_to_string(&out[..len_5_16]), "x..x..x..x..x...");

    let len_7_16 = generate_euclidean_pattern(16, 7, 0, &mut out);
    assert_eq!(len_7_16, 16);
    assert_eq!(bits_to_string(&out[..len_7_16]), "x..x.x.x..x.x.x.");

    let len_0 = generate_euclidean_pattern(16, 0, 3, &mut out);
    assert_eq!(len_0, 16);
    assert!(out[..16].iter().all(|&b| !b));

    let len_full = generate_euclidean_pattern(16, 16, 5, &mut out);
    assert_eq!(len_full, 16);
    assert!(out[..16].iter().all(|&b| b));

    for (steps, pulses) in [(8, 3), (8, 5), (16, 5), (16, 7), (32, 11), (64, 19)] {
        for rotation in [0, 1, 2, 5, steps - 1, steps + 3] {
            let mut preview_state = StepSequencerViewState::default();
            preview_state.apply_action(&StepSequencerUiAction::SetLaneStepCount {
                lane_index: 0,
                step_count: steps as u8,
            });
            preview_state.apply_action(&StepSequencerUiAction::SetEuclideanParams {
                steps,
                pulses,
                rotation,
            });

            let mut offline_state = StepSequencerViewState::default();
            offline_state.apply_action(&StepSequencerUiAction::SetLaneStepCount {
                lane_index: 0,
                step_count: steps as u8,
            });
            assert!(offline_state.batch_apply_euclidean(0, steps, pulses, rotation));

            let mut direct_buf = [false; MAX_STEP_COUNT];
            let direct_len = generate_euclidean_pattern(steps, pulses, rotation, &mut direct_buf);
            assert_eq!(direct_len, steps);
            assert_eq!(preview_state.euclidean.preview_len, steps);

            for idx in 0..steps {
                let preview_bit = preview_state.euclidean.preview_buffer[idx];
                let offline_bit = offline_state.lanes[0].steps[idx].active;
                assert_eq!(preview_bit, direct_buf[idx]);
                assert_eq!(offline_bit, direct_buf[idx]);
            }

            let pulse_sum: usize = direct_buf[..steps].iter().filter(|&&b| b).count();
            assert_eq!(pulse_sum, pulses);
        }
    }
}

#[test]
fn quick_fill_and_shift_realtime_preview_vs_offline_batch_parity() {
    let presets = [
        QuickFillPreset::Every2Steps,
        QuickFillPreset::FourOnFloor,
        QuickFillPreset::BackbeatSnare,
        QuickFillPreset::Invert,
        QuickFillPreset::ShiftLeft,
        QuickFillPreset::ShiftRight,
        QuickFillPreset::Clear,
    ];

    for lane_len in [8_u8, 12, 16, 32, 64] {
        for preset in presets {
            let mut interactive = StepSequencerViewState::default();
            interactive.apply_action(&StepSequencerUiAction::SetLaneStepCount {
                lane_index: 0,
                step_count: lane_len,
            });
            let mut offline = interactive.clone();

            let mut preview_mask = [false; MAX_STEP_COUNT];
            let preview_len = interactive.preview_quick_fill_mask(0, preset, &mut preview_mask);
            assert_eq!(preview_len, usize::from(lane_len));

            assert!(
                interactive.apply_action(&StepSequencerUiAction::ApplyQuickFill {
                    lane_index: 0,
                    preset,
                })
            );
            assert!(interactive.take_dirty());

            assert!(offline.batch_apply_quick_fill(0, preset));
            assert!(offline.take_dirty());

            for idx in 0..usize::from(lane_len) {
                assert_eq!(interactive.lanes[0].steps[idx].active, preview_mask[idx]);
                assert_eq!(offline.lanes[0].steps[idx].active, preview_mask[idx]);
            }
        }
    }
}

#[test]
fn grid_polyrhythm_hit_test_playhead_and_reused_draw_buffers() {
    let mut state = StepSequencerViewState::default();
    state.apply_action(&StepSequencerUiAction::SetResolution(
        StepSequencerResolution::Steps64,
    ));
    state.apply_action(&StepSequencerUiAction::SetPage(1));
    assert_eq!(state.visible_step_range(), (16, 32));

    state.apply_action(&StepSequencerUiAction::SetLaneStepCount {
        lane_index: 0,
        step_count: 20,
    });
    state.apply_action(&StepSequencerUiAction::SetPlayheadStep(Some(18)));
    assert!(state.take_dirty());

    let canvas_size = Vec2::new(720.0, 176.0);
    let metrics = StepGridMetrics::compute(canvas_size, 16, state.lanes.len());
    let rect_in_bounds = metrics.step_cell_rect(0, 2);
    let hit_in = state
        .hit_test_grid(
            Vec2::new(
                rect_in_bounds.origin.x + rect_in_bounds.width() * 0.5,
                rect_in_bounds.origin.y + rect_in_bounds.height() * 0.5,
            ),
            canvas_size,
        )
        .expect("in-bounds hit");
    assert_eq!(hit_in.lane_index, 0);
    assert_eq!(hit_in.step_index, 18);
    assert!(hit_in.within_lane_length);

    let rect_tail = metrics.step_cell_rect(0, 6);
    let hit_tail = state
        .hit_test_grid(
            Vec2::new(
                rect_tail.origin.x + rect_tail.width() * 0.5,
                rect_tail.origin.y + rect_tail.height() * 0.5,
            ),
            canvas_size,
        )
        .expect("tail hit");
    assert_eq!(hit_tail.step_index, 22);
    assert!(!hit_tail.within_lane_length);
    assert!(
        state
            .handle_grid_click(
                Vec2::new(
                    rect_tail.origin.x + rect_tail.width() * 0.5,
                    rect_tail.origin.y + rect_tail.height() * 0.5,
                ),
                canvas_size,
            )
            .is_none()
    );

    let clicked = state.handle_grid_click(
        Vec2::new(
            rect_in_bounds.origin.x + rect_in_bounds.width() * 0.5,
            rect_in_bounds.origin.y + rect_in_bounds.height() * 0.5,
        ),
        canvas_size,
    );
    assert_eq!(
        clicked,
        Some(StepSequencerUiAction::ToggleStep {
            lane_index: 0,
            step_index: 18,
        })
    );
    assert!(state.lanes[0].steps[18].active);
    assert!(state.take_dirty());

    let mut grid_buf = Vec::with_capacity(256);
    let initial_cap = grid_buf.capacity();
    build_step_grid_commands(&state, canvas_size, &mut grid_buf);
    assert!(!grid_buf.is_empty());
    assert!(
        grid_buf
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
    );
    let first_len = grid_buf.len();
    build_step_grid_commands(&state, canvas_size, &mut grid_buf);
    assert_eq!(grid_buf.len(), first_len);
    assert_eq!(grid_buf.capacity(), initial_cap);
}

#[test]
fn sublanes_all_five_modes_drag_reset_and_bipolar_rendering() {
    let mut state = StepSequencerViewState::default();
    let sub_size = Vec2::new(720.0, 92.0);
    let metrics = SublaneMetrics::compute(sub_size, 16);
    let col0 = metrics.column_rect(0);
    let high_pos = Vec2::new(col0.origin.x + col0.width() * 0.5, col0.origin.y + 4.0);
    let low_pos = Vec2::new(
        col0.origin.x + col0.width() * 0.5,
        col0.origin.y + col0.height() - 4.0,
    );

    let mut sub_buf = Vec::with_capacity(128);
    let initial_cap = sub_buf.capacity();

    for kind in StepSublaneKind::all() {
        assert!(state.apply_action(&StepSequencerUiAction::SelectSublane(kind)));
        let drag_action = state
            .handle_sublane_drag(high_pos, sub_size)
            .expect("drag high");
        assert!(matches!(
            drag_action,
            StepSequencerUiAction::SetStepParam {
                lane_index: 0,
                step_index: 0,
                ..
            }
        ));
        assert!(state.take_dirty());

        let high_cell = state.lanes[0].steps[0];
        let high_norm = cell_param_to_normalized(high_cell, kind);
        assert!(high_norm > 0.75);

        state
            .handle_sublane_drag(low_pos, sub_size)
            .expect("drag low");
        let low_cell = state.lanes[0].steps[0];
        let low_norm = cell_param_to_normalized(low_cell, kind);
        assert!(low_norm < 0.25);

        build_sublane_commands(&state, sub_size, &mut sub_buf);
        assert_eq!(sub_buf.capacity(), initial_cap);
        let has_center_line = sub_buf
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Line { .. }));
        assert_eq!(has_center_line, kind.is_bipolar());

        let reset_action = state
            .handle_sublane_double_click(high_pos, sub_size)
            .expect("double click reset");
        assert_eq!(
            reset_action,
            StepSequencerUiAction::ResetStepParam {
                lane_index: 0,
                step_index: 0,
                sublane: kind,
            }
        );
        assert!(state.take_dirty());
    }

    assert_eq!(state.lanes[0].steps[0].velocity, DEFAULT_STEP_VELOCITY);
    assert_eq!(state.lanes[0].steps[0].ratchet_count, DEFAULT_RATCHET_COUNT);
    assert_eq!(
        state.lanes[0].steps[0].micro_timing_ticks,
        DEFAULT_MICRO_TIMING_TICKS
    );
    assert_eq!(state.lanes[0].steps[0].pitch_offset, DEFAULT_PITCH_OFFSET);
}

#[test]
fn interactive_runtime_dark_light_themes_and_wide_narrow_viewports() {
    for (theme, width) in [
        (ThemeKind::Dark, 1280.0_f32),
        (ThemeKind::Light, 1280.0_f32),
        (ThemeKind::Dark, 640.0_f32),
        (ThemeKind::Light, 640.0_f32),
    ] {
        let mut runtime = AppRuntime::new(
            StepSequencerHarnessApp {
                initial_theme: theme,
                viewport_width: width,
                scale_factor: 1.5,
            },
            Vec2::new(width, 760.0),
        );

        let initial_frame = runtime.frame(1.0 / 60.0);
        assert!(initial_frame.primitives > 0);

        let click_keys = [
            KEY_STEP_SEQ_RES_32_BTN,
            step_seq_page_key(1),
            KEY_STEP_SEQ_EUCLIDEAN_TOGGLE_BTN,
            KEY_STEP_SEQ_EUC_PULSES_INC_BTN,
            KEY_STEP_SEQ_EUC_ROT_INC_BTN,
            KEY_STEP_SEQ_EUC_APPLY_BTN,
            KEY_STEP_SEQ_SUBLANE_MICRO_BTN,
            KEY_STEP_SEQ_FILL_FOUR_FLOOR_BTN,
            step_seq_lane_mute_key(0),
            step_seq_lane_solo_key(1),
            step_seq_lane_len_dec_key(0),
            KEY_STEP_SEQ_CONVERT_MIDI_BTN,
        ];

        for key in click_keys {
            runtime.dispatch(AppEvent::Click {
                node: key,
                pos: Vec2::ZERO,
                count: 1,
            });
            let frame = runtime.frame(1.0 / 60.0);
            assert!(frame.primitives > 0);
        }

        let state = runtime.state();
        assert_eq!(state.sequencer.resolution, StepSequencerResolution::Steps32);
        assert_eq!(state.sequencer.current_page, 1);
        assert!(state.sequencer.euclidean.expanded);
        assert_eq!(state.sequencer.active_sublane, StepSublaneKind::MicroTiming);
        assert!(state.sequencer.lanes[0].mute);
        assert!(state.sequencer.lanes[1].solo);
        assert_eq!(state.sequencer.lanes[0].step_count, 15);
        assert_eq!(state.sequencer.converted_midi_count, 1);
        assert_eq!(state.received_actions.len(), click_keys.len());
    }

    assert_ne!(
        step_grid_background_color(true),
        step_grid_background_color(false)
    );
    assert_ne!(
        step_beat_group_fill_color(0, true),
        step_beat_group_fill_color(1, true)
    );
    assert_ne!(
        sublane_accent_color(StepSublaneKind::Velocity, true),
        sublane_accent_color(StepSublaneKind::Velocity, false)
    );
}

#[test]
fn step_sequencer_ui_copy_is_pure_natural_chinese_without_jargon() {
    let banned = "ADR,MCP,RPC,SHA-256,DSP,Epoch,Wave,Bridge,Issue,PR,DTO,PPQ,Vulkan,FFI,unbound-ui,Revision,TransactionBus,LockFree,PatchGraph,ViewBuilder,MIDI,Bjorklund";
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "UI 文案缺少中文字符: {entry}"
        );
        for term in banned.split(',') {
            assert!(!entry.contains(term), "UI 文案包含禁止术语 {term}: {entry}");
        }
    }
}
