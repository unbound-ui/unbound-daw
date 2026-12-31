use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_step_sequencer_ui::{
    DrumStepSequencerAction, DrumStepSequencerHitTarget, DrumStepSequencerTheme,
    DrumStepSequencerViewState, EuclideanParamKind, EuclideanVisualMode, MAX_PRIMITIVES_PER_FRAME,
    StepCellViewModel, StepLaneRowViewModel, StepSubLaneMode, compute_euclidean_pattern,
    hit_test_drum_step_sequencer, map_sub_lane_pointer_y_to_value, map_swing_pointer_x_to_bp,
    render_drum_step_sequencer,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn default_viewport() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 720.0)
}

#[test]
fn step_count_switching_and_paging_cover_16_32_64() {
    let mut state = DrumStepSequencerViewState::default();
    assert_eq!(state.visible_step_count, 16);
    assert_eq!(state.page_count(), 1);
    assert_eq!(state.page_step_offset(), 0);

    state.apply_action(&DrumStepSequencerAction::SetStepCount(32));
    assert_eq!(state.visible_step_count, 32);
    assert_eq!(state.page_count(), 2);
    state.apply_action(&DrumStepSequencerAction::SetPageIndex(1));
    assert_eq!(state.page_step_offset(), 16);

    state.apply_action(&DrumStepSequencerAction::SetStepCount(64));
    assert_eq!(state.visible_step_count, 64);
    assert_eq!(state.page_count(), 4);
    state.apply_action(&DrumStepSequencerAction::SetPageIndex(3));
    assert_eq!(state.page_step_offset(), 48);

    state.apply_action(&DrumStepSequencerAction::SetStepCount(16));
    assert_eq!(state.page_index, 0);
    assert_eq!(state.page_step_offset(), 0);
}

#[test]
fn full_load_primitive_budget_stays_within_1100_across_all_modes_and_themes() {
    let mut rows = StepLaneRowViewModel::demo_kit(64);
    for row in &mut rows {
        row.euclidean_pulses = Some((16, 7, 2));
        for cell in &mut row.steps {
            cell.active = true;
            cell.velocity = 110;
            cell.probability = 80;
            cell.ratchet = 2;
            cell.micro_timing_ms = 12;
        }
    }

    for theme_id in DawThemeId::ALL {
        for euclidean_mode in [EuclideanVisualMode::Circular, EuclideanVisualMode::Linear] {
            for sub_lane in StepSubLaneMode::ALL {
                let state = DrumStepSequencerViewState {
                    visible_step_count: 64,
                    page_index: 2,
                    active_sub_lane: sub_lane,
                    euclidean_mode,
                    selected_pad_row: 0,
                    playhead_step: Some(36),
                };
                let mut cmds = Vec::new();
                let metrics = render_drum_step_sequencer(
                    &state,
                    &rows,
                    1250,
                    "经典十六分摇摆",
                    theme_id,
                    default_viewport(),
                    &mut cmds,
                );
                assert_eq!(metrics.rendered_row_count, 16);
                assert_eq!(metrics.primitive_count, cmds.len());
                assert!(
                    metrics.primitive_count <= MAX_PRIMITIVES_PER_FRAME,
                    "theme={theme_id:?} mode={euclidean_mode:?} sub_lane={sub_lane:?} count={}",
                    metrics.primitive_count
                );
            }
        }
    }
}

#[test]
fn hit_test_resolves_toolbar_matrix_euclidean_and_sub_lane_targets() -> Result<(), &'static str> {
    let rows = StepLaneRowViewModel::demo_kit(32);
    let state = DrumStepSequencerViewState {
        visible_step_count: 32,
        page_index: 1,
        active_sub_lane: StepSubLaneMode::Probability,
        euclidean_mode: EuclideanVisualMode::Circular,
        selected_pad_row: 0,
        playhead_step: Some(18),
    };
    let mut cmds = Vec::new();
    let metrics = render_drum_step_sequencer(
        &state,
        &rows,
        500,
        "复古放克",
        DawThemeId::Dark,
        default_viewport(),
        &mut cmds,
    );

    let find_center =
        |pred: &dyn Fn(&DrumStepSequencerHitTarget) -> bool| -> Result<(f32, f32), &'static str> {
            let region = metrics
                .hit_regions
                .iter()
                .find(|r| pred(&r.target))
                .ok_or("expected hit region")?;
            Ok((
                region.rect.origin.x + region.rect.size.x * 0.5,
                region.rect.origin.y + region.rect.size.y * 0.5,
            ))
        };

    let (x, y) = find_center(&|t| *t == DrumStepSequencerHitTarget::StepCountButton(64))?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::StepCountButton(64))
    );

    let (x, y) = find_center(&|t| *t == DrumStepSequencerHitTarget::BakeMidiButton)?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::BakeMidiButton)
    );

    let (x, y) = find_center(&|t| *t == DrumStepSequencerHitTarget::EuclideanModeToggle)?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::EuclideanModeToggle)
    );

    let (x, y) = find_center(&|t| {
        *t == DrumStepSequencerHitTarget::EuclideanStepper {
            param: EuclideanParamKind::Pulses,
            delta: 1,
        }
    })?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::EuclideanStepper {
            param: EuclideanParamKind::Pulses,
            delta: 1,
        })
    );

    let (x, y) = find_center(&|t| {
        *t == DrumStepSequencerHitTarget::StepCell {
            pad_index: 0,
            step_index: 16,
        }
    })?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::StepCell {
            pad_index: 0,
            step_index: 16,
        })
    );

    let (x, y) = find_center(&|t| {
        *t == DrumStepSequencerHitTarget::SubLaneModeTab(StepSubLaneMode::Ratchet)
    })?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::SubLaneModeTab(
            StepSubLaneMode::Ratchet
        ))
    );

    let (x, y) = find_center(&|t| {
        *t == DrumStepSequencerHitTarget::SubLaneBar {
            pad_index: 0,
            step_index: 16,
        }
    })?;
    assert_eq!(
        hit_test_drum_step_sequencer(&metrics, x, y),
        Some(DrumStepSequencerHitTarget::SubLaneBar {
            pad_index: 0,
            step_index: 16,
        })
    );

    assert_eq!(hit_test_drum_step_sequencer(&metrics, f32::NAN, 10.0), None);
    Ok(())
}

#[test]
fn euclidean_bjorklund_patterns_and_rotation_are_deterministic() {
    let p_16_4 = compute_euclidean_pattern(16, 4, 0);
    assert_eq!(p_16_4.len(), 16);
    assert_eq!(p_16_4.iter().filter(|&&b| b).count(), 4);

    let p_8_3 = compute_euclidean_pattern(8, 3, 0);
    assert_eq!(p_8_3.len(), 8);
    assert_eq!(p_8_3.iter().filter(|&&b| b).count(), 3);

    let p_8_3_rot = compute_euclidean_pattern(8, 3, 2);
    assert_eq!(p_8_3_rot.iter().filter(|&&b| b).count(), 3);
    assert_ne!(p_8_3, p_8_3_rot);

    let p_zero = compute_euclidean_pattern(16, 0, 0);
    assert!(p_zero.iter().all(|&b| !b));

    let p_full = compute_euclidean_pattern(16, 16, 0);
    assert!(p_full.iter().all(|&b| b));
}

#[test]
fn sub_lane_and_swing_pointer_mapping_clamp_cleanly() {
    let plot = Rect::new(100.0, 400.0, 640.0, 100.0);
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 400.0, StepSubLaneMode::Velocity),
        127
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 500.0, StepSubLaneMode::Velocity),
        1
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 450.0, StepSubLaneMode::Probability),
        50
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 400.0, StepSubLaneMode::Ratchet),
        8
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 450.0, StepSubLaneMode::MicroTiming),
        0
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 400.0, StepSubLaneMode::MicroTiming),
        50
    );
    assert_eq!(
        map_sub_lane_pointer_y_to_value(plot, 500.0, StepSubLaneMode::MicroTiming),
        -50
    );

    let slider = Rect::new(200.0, 10.0, 100.0, 16.0);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 200.0), -5000);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 250.0), 0);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 300.0), 5000);

    let mut cell = StepCellViewModel::default();
    cell.set_sub_lane_value(StepSubLaneMode::Velocity, 200);
    assert_eq!(cell.velocity, 127);
    cell.set_sub_lane_value(StepSubLaneMode::Ratchet, 99);
    assert_eq!(cell.ratchet, 8);
    cell.set_sub_lane_value(StepSubLaneMode::MicroTiming, -999);
    assert_eq!(cell.micro_timing_ms, -50);
}

#[test]
fn four_themes_satisfy_wcag_contrast_and_chinese_ui_copy() {
    for theme_id in DawThemeId::ALL {
        let theme = DrumStepSequencerTheme::for_theme(theme_id);
        let text_ratio = contrast_ratio(theme.text_primary, theme.panel_bg);
        let min_text = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(
            text_ratio >= min_text,
            "theme={theme_id:?} text_primary vs panel_bg ratio={text_ratio:.2} < {min_text}"
        );
    }

    let rows = StepLaneRowViewModel::demo_kit(16);
    let state = DrumStepSequencerViewState::default();
    let mut cmds = Vec::new();
    let _ = render_drum_step_sequencer(
        &state,
        &rows,
        0,
        "",
        DawThemeId::Dark,
        default_viewport(),
        &mut cmds,
    );

    let mut saw_chinese_copy = false;
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            assert!(!text.contains("DRUM-W5"));
            assert!(!text.contains("Issue"));
            assert!(!text.contains("Velocity"));
            assert!(!text.contains("Probability"));
            if text.contains("烘焙至乐曲轨") || text.contains("欧几里得脉冲") {
                saw_chinese_copy = true;
            }
        }
    }
    assert!(saw_chinese_copy);
}
