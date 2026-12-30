use unbound_daw::views::drum_step_sequencer_ui::copy::{
    COPY_BAKE_MIDI_BTN, COPY_DEFAULT_PAD_NAMES, COPY_EMPTY_ROWS, COPY_EUCLIDEAN_CIRCULAR,
    COPY_EUCLIDEAN_INACTIVE, COPY_EUCLIDEAN_LINEAR, COPY_EUCLIDEAN_PULSES_LABEL,
    COPY_EUCLIDEAN_ROTATION_LABEL, COPY_EUCLIDEAN_STEPS_LABEL, COPY_EUCLIDEAN_TITLE,
    COPY_GROOVE_NONE, COPY_GROOVE_PREFIX, COPY_MUTE_SHORT, COPY_PAGE_1, COPY_PAGE_2, COPY_PAGE_3,
    COPY_PAGE_4, COPY_SOLO_SHORT, COPY_STEPS_16, COPY_STEPS_32, COPY_STEPS_64,
    COPY_SUBLANE_MICRO_TIMING, COPY_SUBLANE_PROBABILITY, COPY_SUBLANE_RATCHET,
    COPY_SUBLANE_VELOCITY, COPY_SWING_LABEL, COPY_VIEW_TITLE, format_euclidean_summary,
    format_groove_chip, format_ratchet_badge, format_swing_percent, page_label,
};
use unbound_daw::views::drum_step_sequencer_ui::{
    DrumStepSequencerAction, DrumStepSequencerHitTarget, DrumStepSequencerLayoutMetrics,
    DrumStepSequencerTheme, DrumStepSequencerViewState, EuclideanParamKind, EuclideanVisualMode,
    MAX_PRIMITIVES_PER_FRAME, MAX_STEP_COUNT, MAX_VISIBLE_ROWS, StepCellViewModel,
    StepLaneRowViewModel, StepSubLaneMode, blend_rgba8, compute_drum_step_sequencer_geometry,
    compute_euclidean_pattern, hit_test_drum_step_sequencer, map_sub_lane_pointer_y_to_value,
    map_swing_pointer_x_to_bp, normalize_step_count, render_drum_step_sequencer,
};
use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

fn standard_viewport() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 720.0)
}

fn compact_viewport() -> Rect {
    Rect::new(0.0, 0.0, 800.0, 600.0)
}

fn build_full_load_rows(row_count: usize, step_count: u8) -> Vec<StepLaneRowViewModel> {
    let total_steps = usize::from(normalize_step_count(step_count));
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let name = COPY_DEFAULT_PAD_NAMES[idx % COPY_DEFAULT_PAD_NAMES.len()];
        let mut steps = Vec::with_capacity(total_steps);
        for step_idx in 0..total_steps {
            steps.push(StepCellViewModel {
                active: true,
                velocity: 110,
                probability: 80,
                ratchet: if step_idx % 4 == 3 { 4 } else { 2 },
                micro_timing_ms: if step_idx % 2 == 0 { 12 } else { -18 },
            });
        }
        rows.push(StepLaneRowViewModel {
            pad_index: idx as u8,
            pad_name: name.to_string(),
            steps,
            euclidean_pulses: Some((16, 7, 2)),
            muted: idx % 7 == 5,
            soloed: idx % 9 == 4,
        });
    }
    rows
}

fn assert_hit_center(
    metrics: &DrumStepSequencerLayoutMetrics,
    target: DrumStepSequencerHitTarget,
) {
    let matched = metrics.hit_regions.iter().find(|r| r.target == target);
    assert!(matched.is_some(), "missing hit region for target={target:?}");
    if let Some(region) = matched {
        let cx = region.rect.origin.x + region.rect.size.x * 0.5;
        let cy = region.rect.origin.y + region.rect.size.y * 0.5;
        assert_eq!(hit_test_drum_step_sequencer(metrics, cx, cy), Some(target));
    }
}

fn assert_no_internal_leaks(text: &str) {
    let forbidden = [
        "DRUM-W5",
        "Issue",
        "ADR-",
        "crates/",
        "TODO",
        "FIXME",
        "Velocity",
        "Probability",
        "Ratchet",
        "MicroTiming",
        "Euclidean",
    ];
    for token in forbidden {
        assert!(
            !text.contains(token),
            "forbidden token {token:?} leaked in UI copy {text:?}"
        );
    }
}

#[test]
fn full_load_16x64_primitive_budget_stays_within_1100_across_themes_modes_and_pages() {
    assert_eq!(MAX_VISIBLE_ROWS, 16);
    assert_eq!(MAX_STEP_COUNT, 64);
    assert_eq!(MAX_PRIMITIVES_PER_FRAME, 1100);

    let rows = build_full_load_rows(16, 64);
    for theme_id in DawThemeId::ALL {
        for euclidean_mode in [EuclideanVisualMode::Circular, EuclideanVisualMode::Linear] {
            for sub_lane in StepSubLaneMode::ALL {
                for page_index in 0..4_u8 {
                    let state = DrumStepSequencerViewState {
                        visible_step_count: 64,
                        page_index,
                        active_sub_lane: sub_lane,
                        euclidean_mode,
                        selected_pad_row: page_index * 4,
                        playhead_step: Some(page_index * 16 + 5),
                    };
                    let mut cmds = Vec::new();
                    let metrics = render_drum_step_sequencer(
                        &state,
                        &rows,
                        1250,
                        "经典十六分摇摆",
                        theme_id,
                        standard_viewport(),
                        &mut cmds,
                    );
                    assert_eq!(metrics.rendered_row_count, 16);
                    assert_eq!(metrics.primitive_count, cmds.len());
                    assert!(
                        metrics.primitive_count <= MAX_PRIMITIVES_PER_FRAME,
                        "theme={theme_id:?} mode={euclidean_mode:?} sub_lane={sub_lane:?} page={page_index} count={}",
                        metrics.primitive_count
                    );
                }
            }
        }
    }

    let oversized_rows = build_full_load_rows(20, 64);
    let state = DrumStepSequencerViewState {
        visible_step_count: 64,
        page_index: 3,
        active_sub_lane: StepSubLaneMode::MicroTiming,
        euclidean_mode: EuclideanVisualMode::Circular,
        selected_pad_row: 0,
        playhead_step: Some(63),
    };
    let mut cmds = Vec::new();
    let metrics = render_drum_step_sequencer(
        &state,
        &oversized_rows,
        -2500,
        "重拍碎拍",
        DawThemeId::Dark,
        standard_viewport(),
        &mut cmds,
    );
    assert_eq!(metrics.rendered_row_count, MAX_VISIBLE_ROWS);
    assert_eq!(metrics.primitive_count, cmds.len());
    assert!(metrics.primitive_count <= MAX_PRIMITIVES_PER_FRAME);

    let mut empty_cmds = Vec::new();
    let empty_metrics = render_drum_step_sequencer(
        &DrumStepSequencerViewState::default(),
        &[],
        0,
        "",
        DawThemeId::Light,
        standard_viewport(),
        &mut empty_cmds,
    );
    assert_eq!(empty_metrics.rendered_row_count, 0);
    assert_eq!(empty_metrics.primitive_count, empty_cmds.len());
    assert!(empty_metrics.primitive_count <= MAX_PRIMITIVES_PER_FRAME);
    let saw_empty_hint = empty_cmds.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.contains(COPY_EMPTY_ROWS))
    });
    assert!(saw_empty_hint);
}

#[test]
fn four_themes_satisfy_wcag_contrast_and_blend_clamping() {
    for theme_id in DawThemeId::ALL {
        let theme = DrumStepSequencerTheme::for_theme(theme_id);
        assert_eq!(theme.theme_id, theme_id);

        let min_text = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        let panel_ratio = contrast_ratio(theme.text_primary, theme.panel_bg);
        assert!(
            panel_ratio >= min_text,
            "theme={theme_id:?} text_primary vs panel_bg ratio={panel_ratio:.2} < {min_text}"
        );

        let canvas_ratio = contrast_ratio(theme.text_primary, theme.canvas_bg);
        assert!(
            canvas_ratio >= min_text,
            "theme={theme_id:?} text_primary vs canvas_bg ratio={canvas_ratio:.2} < {min_text}"
        );

        let card_ratio = contrast_ratio(theme.text_primary, theme.card_bg);
        assert!(
            card_ratio >= min_text,
            "theme={theme_id:?} text_primary vs card_bg ratio={card_ratio:.2} < {min_text}"
        );

        let lcd_ratio = contrast_ratio(theme.lcd_digits, theme.lcd_bg);
        assert!(
            lcd_ratio >= 4.5,
            "theme={theme_id:?} lcd_digits vs lcd_bg ratio={lcd_ratio:.2} < 4.5"
        );

        assert_eq!(blend_rgba8(theme.panel_bg, theme.card_bg, 0.0), theme.panel_bg);
        assert_eq!(blend_rgba8(theme.panel_bg, theme.card_bg, 1.0), theme.card_bg);
        assert_eq!(blend_rgba8(theme.panel_bg, theme.card_bg, -2.0), theme.panel_bg);
        assert_eq!(blend_rgba8(theme.panel_bg, theme.card_bg, 3.0), theme.card_bg);
        assert_eq!(
            blend_rgba8(theme.panel_bg, theme.card_bg, f32::NAN),
            theme.panel_bg
        );
    }
}

#[test]
fn euclidean_mode_switching_and_bjorklund_distribution_are_deterministic() {
    let mut state = DrumStepSequencerViewState::default();
    assert_eq!(state.euclidean_mode, EuclideanVisualMode::Circular);
    assert_eq!(state.euclidean_mode.label(), COPY_EUCLIDEAN_CIRCULAR);

    state.apply_action(&DrumStepSequencerAction::ToggleEuclideanMode);
    assert_eq!(state.euclidean_mode, EuclideanVisualMode::Linear);
    assert_eq!(state.euclidean_mode.label(), COPY_EUCLIDEAN_LINEAR);

    state.apply_action(&DrumStepSequencerAction::ToggleEuclideanMode);
    assert_eq!(state.euclidean_mode, EuclideanVisualMode::Circular);

    let cases = [
        (16_u8, 4_u8, 0_u8),
        (16_u8, 7_u8, 0_u8),
        (16_u8, 7_u8, 3_u8),
        (8_u8, 3_u8, 0_u8),
        (8_u8, 3_u8, 2_u8),
        (16_u8, 0_u8, 0_u8),
        (16_u8, 16_u8, 0_u8),
        (64_u8, 13_u8, 5_u8),
    ];
    for (steps, pulses, rotation) in cases {
        let first = compute_euclidean_pattern(steps, pulses, rotation);
        let second = compute_euclidean_pattern(steps, pulses, rotation);
        assert_eq!(first, second);
        assert_eq!(first.len(), usize::from(steps));
        assert_eq!(
            first.iter().filter(|&&hit| hit).count(),
            usize::from(pulses)
        );
    }

    let base = compute_euclidean_pattern(8, 3, 0);
    let rotated = compute_euclidean_pattern(8, 3, 2);
    for (idx, &hit) in base.iter().enumerate() {
        assert_eq!(rotated[(idx + 2) % 8], hit);
    }

    let rows = StepLaneRowViewModel::demo_kit(16);
    for mode in [EuclideanVisualMode::Circular, EuclideanVisualMode::Linear] {
        let render_state = DrumStepSequencerViewState {
            euclidean_mode: mode,
            ..DrumStepSequencerViewState::default()
        };
        let mut cmds = Vec::new();
        let metrics = render_drum_step_sequencer(
            &render_state,
            &rows,
            0,
            "拉丁节奏",
            DawThemeId::WarmAnalog,
            standard_viewport(),
            &mut cmds,
        );
        assert_hit_center(&metrics, DrumStepSequencerHitTarget::EuclideanModeToggle);
        for param in [
            EuclideanParamKind::Steps,
            EuclideanParamKind::Pulses,
            EuclideanParamKind::Rotation,
        ] {
            for delta in [-1_i8, 1_i8] {
                assert_hit_center(
                    &metrics,
                    DrumStepSequencerHitTarget::EuclideanStepper { param, delta },
                );
            }
        }
        let saw_mode_label = cmds.iter().any(|cmd| {
            matches!(cmd, Draw2dCommand::Text { text, .. } if text.contains(mode.label()))
        });
        assert!(saw_mode_label);
    }
}

#[test]
fn chinese_ui_copy_and_formatters_have_no_internal_leaks() {
    let static_copies = [
        COPY_VIEW_TITLE,
        COPY_STEPS_16,
        COPY_STEPS_32,
        COPY_STEPS_64,
        COPY_PAGE_1,
        COPY_PAGE_2,
        COPY_PAGE_3,
        COPY_PAGE_4,
        COPY_GROOVE_PREFIX,
        COPY_GROOVE_NONE,
        COPY_SWING_LABEL,
        COPY_BAKE_MIDI_BTN,
        COPY_EUCLIDEAN_TITLE,
        COPY_EUCLIDEAN_CIRCULAR,
        COPY_EUCLIDEAN_LINEAR,
        COPY_EUCLIDEAN_STEPS_LABEL,
        COPY_EUCLIDEAN_PULSES_LABEL,
        COPY_EUCLIDEAN_ROTATION_LABEL,
        COPY_EUCLIDEAN_INACTIVE,
        COPY_SUBLANE_VELOCITY,
        COPY_SUBLANE_PROBABILITY,
        COPY_SUBLANE_RATCHET,
        COPY_SUBLANE_MICRO_TIMING,
        COPY_MUTE_SHORT,
        COPY_SOLO_SHORT,
        COPY_EMPTY_ROWS,
    ];
    for copy in static_copies {
        assert!(!copy.trim().is_empty());
        assert_no_internal_leaks(copy);
    }
    for name in COPY_DEFAULT_PAD_NAMES {
        assert!(!name.trim().is_empty());
        assert_no_internal_leaks(name);
    }

    assert_eq!(page_label(0), COPY_PAGE_1);
    assert_eq!(page_label(1), COPY_PAGE_2);
    assert_eq!(page_label(2), COPY_PAGE_3);
    assert_eq!(page_label(3), COPY_PAGE_4);
    assert_eq!(format_swing_percent(0), "0.0%");
    assert_eq!(format_swing_percent(1250), "+12.5%");
    assert_eq!(format_swing_percent(-2500), "-25.0%");
    assert_eq!(format_swing_percent(9999), "+50.0%");
    assert_eq!(format_swing_percent(-9999), "-50.0%");
    assert_eq!(format_groove_chip("   "), "律动：标准直拍");
    assert_eq!(format_groove_chip("复古放克"), "律动：复古放克");
    assert_eq!(format_euclidean_summary(16, 5, 2), "步 16 · 脉 5 · 旋 2");
    assert_eq!(format_ratchet_badge(1), "");
    assert_eq!(format_ratchet_badge(4), "4连");
    assert_eq!(format_ratchet_badge(8), "8连");

    let rows = StepLaneRowViewModel::demo_kit(64);
    let mut all_texts = Vec::new();
    for mode in [EuclideanVisualMode::Circular, EuclideanVisualMode::Linear] {
        for sub_lane in StepSubLaneMode::ALL {
            let state = DrumStepSequencerViewState {
                visible_step_count: 64,
                page_index: 0,
                active_sub_lane: sub_lane,
                euclidean_mode: mode,
                selected_pad_row: 0,
                playhead_step: Some(0),
            };
            let mut cmds = Vec::new();
            let _ = render_drum_step_sequencer(
                &state,
                &rows,
                500,
                "经典十六分摇摆",
                DawThemeId::Dark,
                standard_viewport(),
                &mut cmds,
            );
            for cmd in cmds {
                if let Draw2dCommand::Text { text, .. } = cmd {
                    assert_no_internal_leaks(&text);
                    all_texts.push(text);
                }
            }
        }
    }

    for expected in [
        COPY_STEPS_16,
        COPY_STEPS_32,
        COPY_STEPS_64,
        COPY_PAGE_1,
        COPY_BAKE_MIDI_BTN,
        COPY_EUCLIDEAN_TITLE,
        COPY_EUCLIDEAN_CIRCULAR,
        COPY_EUCLIDEAN_LINEAR,
        COPY_SUBLANE_VELOCITY,
        COPY_SUBLANE_PROBABILITY,
        COPY_SUBLANE_RATCHET,
        COPY_SUBLANE_MICRO_TIMING,
    ] {
        assert!(
            all_texts.iter().any(|t| t.contains(expected)),
            "missing expected Chinese UI copy {expected:?}"
        );
    }
}

#[test]
fn step_count_paging_geometry_and_pointer_mapping_work_end_to_end() {
    assert_eq!(normalize_step_count(8), 16);
    assert_eq!(normalize_step_count(24), 16);
    assert_eq!(normalize_step_count(25), 32);
    assert_eq!(normalize_step_count(48), 32);
    assert_eq!(normalize_step_count(49), 64);
    assert_eq!(normalize_step_count(120), 64);

    let mut state = DrumStepSequencerViewState::default();
    state.apply_action(&DrumStepSequencerAction::SetStepCount(64));
    state.apply_action(&DrumStepSequencerAction::SetPageIndex(3));
    state.playhead_step = Some(60);
    assert_eq!(state.page_count(), 4);
    assert_eq!(state.page_step_offset(), 48);

    state.apply_action(&DrumStepSequencerAction::SetStepCount(32));
    assert_eq!(state.page_count(), 2);
    assert_eq!(state.page_index, 1);
    assert_eq!(state.playhead_step, Some(28));

    state.apply_action(&DrumStepSequencerAction::SetStepCount(16));
    assert_eq!(state.page_count(), 1);
    assert_eq!(state.page_index, 0);
    assert_eq!(state.playhead_step, Some(12));

    let compact = compute_drum_step_sequencer_geometry(compact_viewport(), &state, 16);
    assert!(compact.toolbar.rect.size.x > 0.0);
    assert!(compact.matrix.rect.size.y > 0.0);
    assert!(compact.euclidean.rect.size.x > 0.0);
    assert!(compact.sub_lane.rect.size.y > 0.0);

    let rows = StepLaneRowViewModel::demo_kit(64);
    let render_state = DrumStepSequencerViewState {
        visible_step_count: 64,
        page_index: 2,
        active_sub_lane: StepSubLaneMode::Probability,
        euclidean_mode: EuclideanVisualMode::Circular,
        selected_pad_row: 0,
        playhead_step: Some(34),
    };
    let mut cmds = Vec::new();
    let metrics = render_drum_step_sequencer(
        &render_state,
        &rows,
        1000,
        "复古放克",
        DawThemeId::HighContrast,
        standard_viewport(),
        &mut cmds,
    );
    assert_hit_center(&metrics, DrumStepSequencerHitTarget::StepCountButton(16));
    assert_hit_center(&metrics, DrumStepSequencerHitTarget::StepCountButton(32));
    assert_hit_center(&metrics, DrumStepSequencerHitTarget::StepCountButton(64));
    assert_hit_center(&metrics, DrumStepSequencerHitTarget::PageTab(2));
    assert_hit_center(&metrics, DrumStepSequencerHitTarget::BakeMidiButton);
    assert_hit_center(
        &metrics,
        DrumStepSequencerHitTarget::StepCell {
            pad_index: 0,
            step_index: 32,
        },
    );
    assert_hit_center(
        &metrics,
        DrumStepSequencerHitTarget::SubLaneModeTab(StepSubLaneMode::Ratchet),
    );
    assert_hit_center(
        &metrics,
        DrumStepSequencerHitTarget::SubLaneBar {
            pad_index: 0,
            step_index: 32,
        },
    );
    assert_eq!(hit_test_drum_step_sequencer(&metrics, f32::NAN, 12.0), None);
    assert_eq!(hit_test_drum_step_sequencer(&metrics, -10.0, -10.0), None);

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
        map_sub_lane_pointer_y_to_value(plot, f32::NAN, StepSubLaneMode::Velocity),
        100
    );

    let slider = Rect::new(200.0, 10.0, 100.0, 16.0);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 200.0), -5000);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 250.0), 0);
    assert_eq!(map_swing_pointer_x_to_bp(slider, 300.0), 5000);
    assert_eq!(map_swing_pointer_x_to_bp(slider, f32::NAN), 0);

    let mut cell = StepCellViewModel::default();
    cell.set_sub_lane_value(StepSubLaneMode::Velocity, 200);
    assert_eq!(cell.velocity, 127);
    cell.set_sub_lane_value(StepSubLaneMode::Probability, -10);
    assert_eq!(cell.probability, 0);
    cell.set_sub_lane_value(StepSubLaneMode::Ratchet, 99);
    assert_eq!(cell.ratchet, 8);
    cell.set_sub_lane_value(StepSubLaneMode::MicroTiming, -999);
    assert_eq!(cell.micro_timing_ms, -50);
}
