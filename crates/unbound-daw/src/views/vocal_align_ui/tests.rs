use unbound_app::prelude::AppRuntime;
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_align_ui::copy::UI_COPY_CATALOG;
use crate::views::vocal_align_ui::model::{
    VocalAlignActionEffect, VocalAlignCompareMode, VocalAlignDubStripVm, VocalAlignOverlayInput,
    VocalAlignStateError, WarpCurvePoint,
};
use crate::views::vocal_align_ui::palette::VocalAlignPalette;
use crate::views::vocal_align_ui::render::{
    VocalAlignCanvas, VocalAlignHarnessApp, render_vocal_align_with_stats,
};
use crate::views::vocal_align_ui::state::{
    MAX_OFFSET_MS_MAX, MAX_OFFSET_MS_MIN, MIN_VISIBLE_FRAMES, VOCAL_ALIGN_MAX_PRIMITIVES,
    VocalAlignAction, VocalAlignLayout, VocalAlignUiState, apply_vocal_align_action,
};

fn build_synthetic_peaks(count: usize, phase_shift: f32) -> Vec<(f32, f32)> {
    let mut peaks = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU * 3.0 + phase_shift;
        let amp = (t.sin().abs() * 0.75 + 0.1).min(0.95);
        peaks.push((-amp * 0.85, amp));
    }
    peaks
}

fn build_synthetic_warp_curve(count: usize) -> Vec<WarpCurvePoint> {
    let mut points = Vec::with_capacity(count);
    let denom = count.saturating_sub(1).max(1) as f32;
    for i in 0..count {
        let ratio = i as f32 / denom;
        let wave = (ratio * std::f32::consts::TAU).sin();
        points.push(WarpCurvePoint {
            frame_ratio: ratio,
            stretch_ratio: 1.0 + wave * 0.12,
            pitch_shift_cents: wave * 28.0,
        });
    }
    points
}

fn build_loaded_state(dub_count: usize) -> VocalAlignUiState {
    let mut dub_tracks = Vec::with_capacity(dub_count);
    for idx in 0..dub_count {
        let mut bins = Vec::with_capacity(64);
        for b in 0..64 {
            let offset = match b % 5 {
                0 => 1.2,
                1 => 3.8,
                2 => 10.5,
                3 => 26.0,
                _ => 48.0,
            };
            bins.push(offset);
        }
        dub_tracks.push(VocalAlignDubStripVm {
            track_label: format!("叠唱人声 {}", idx + 1),
            raw_peaks: build_synthetic_peaks(96, idx as f32 * 0.4),
            aligned_peaks: build_synthetic_peaks(96, 0.0),
            offset_ms_bins: bins,
            warp_curve: build_synthetic_warp_curve(32),
            mean_residual_ms: 2.4 + idx as f32 * 0.3,
        });
    }

    VocalAlignUiState::from_overlay_input(
        VocalAlignOverlayInput {
            guide_track_name: "主唱参考轨".to_string(),
            guide_peaks: build_synthetic_peaks(96, 0.0),
            dub_tracks,
            total_frames: 48_000 * 4,
            visible_start_frame: 0,
            visible_end_frame: 48_000 * 4,
            sample_rate: 48_000,
            time_tightness: 0.8,
            pitch_tightness: 0.5,
            formant_preserve: 0.9,
            max_offset_ms: 120.0,
        },
        DawThemeId::Dark,
    )
}

#[test]
fn test_empty_state_renders_safely_without_fake_data() {
    let state = VocalAlignUiState::empty(48_000, DawThemeId::Dark);
    assert!(state.guide_track_name.is_empty());
    assert!(state.guide_peaks.is_empty());
    assert!(state.dub_tracks.is_empty());
    assert!(state.anchors.is_empty());

    let viewport = Rect::new(0.0, 0.0, 960.0, 480.0);
    let (cmds, stats) = render_vocal_align_with_stats(&state, viewport);
    assert!(!cmds.is_empty());
    assert!(stats.total_primitives <= VOCAL_ALIGN_MAX_PRIMITIVES);
    assert_eq!(stats.heatmap_primitives, 0);
    assert_eq!(stats.anchor_primitives, 0);
}

#[test]
fn test_add_and_remove_transient_anchor_lifecycle() {
    let mut state = build_loaded_state(2);
    let add_res = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::AddTransientAnchor {
            dub_track_index: 0,
            guide_frame: 48_000,
            dub_frame: 49_200,
        },
    );
    assert_eq!(add_res, Ok(VocalAlignActionEffect::StateUpdated));
    assert_eq!(state.anchors.len(), 1);
    let anchor_id = state.anchors[0].id;
    assert_eq!(state.selected_anchor_id, Some(anchor_id));
    assert!((state.anchors[0].offset_ms(48_000) - 25.0).abs() < 0.1);

    let remove_res = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::RemoveTransientAnchor { anchor_id },
    );
    assert_eq!(remove_res, Ok(VocalAlignActionEffect::StateUpdated));
    assert!(state.anchors.is_empty());
    assert_eq!(state.selected_anchor_id, None);
}

#[test]
fn test_duplicate_anchor_and_invalid_track_rejected() {
    let mut state = build_loaded_state(1);
    let invalid_track = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::AddTransientAnchor {
            dub_track_index: 3,
            guide_frame: 24_000,
            dub_frame: 24_100,
        },
    );
    assert_eq!(
        invalid_track,
        Err(VocalAlignStateError::InvalidDubTrackIndex { index: 3, count: 1 })
    );

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 24_000,
                dub_frame: 24_500,
            },
        )
        .is_ok()
    );
    let dup = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::AddTransientAnchor {
            dub_track_index: 0,
            guide_frame: 24_000,
            dub_frame: 24_900,
        },
    );
    assert_eq!(
        dup,
        Err(VocalAlignStateError::DuplicateAnchorPosition {
            dub_track_index: 0,
            guide_frame: 24_000,
        })
    );
}

#[test]
fn test_drag_transient_anchor_clamps_to_max_offset_and_respects_lock() {
    let mut state = build_loaded_state(1);
    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 48_000,
                dub_frame: 48_000,
            },
        )
        .is_ok()
    );
    let anchor_id = state.anchors[0].id;
    let max_delta = state.max_offset_frames();

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::DragTransientAnchor {
                anchor_id,
                new_dub_frame: 48_000 + max_delta * 3,
            },
        )
        .is_ok()
    );
    assert_eq!(state.anchors[0].dub_frame, 48_000 + max_delta);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::ToggleAnchorLock { anchor_id })
            .is_ok()
    );
    let locked_drag = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::DragTransientAnchor {
            anchor_id,
            new_dub_frame: 48_000,
        },
    );
    assert_eq!(
        locked_drag,
        Err(VocalAlignStateError::AnchorLocked { anchor_id })
    );

    let locked_remove = apply_vocal_align_action(
        &mut state,
        VocalAlignAction::RemoveTransientAnchor { anchor_id },
    );
    assert_eq!(
        locked_remove,
        Err(VocalAlignStateError::AnchorLocked { anchor_id })
    );
}

#[test]
fn test_zoom_and_scroll_viewport_bounds_clamping() {
    let mut state = build_loaded_state(1);
    let total = state.total_frames;

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::ZoomViewport {
                factor: 4.0,
                anchor_ratio: 0.5,
            },
        )
        .is_ok()
    );
    let zoomed_span = state.visible_span_frames();
    assert!(zoomed_span < total);
    assert!(zoomed_span >= MIN_VISIBLE_FRAMES);

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::ScrollViewport {
                delta_frames: (total as i64) * 2,
            },
        )
        .is_ok()
    );
    assert_eq!(state.visible_end_frame, total);
    assert_eq!(state.visible_span_frames(), zoomed_span);

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::ScrollViewport {
                delta_frames: -(total as i64) * 2,
            },
        )
        .is_ok()
    );
    assert_eq!(state.visible_start_frame, 0);
    assert_eq!(state.visible_span_frames(), zoomed_span);

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::SetViewportRange {
                start_frame: 10_000,
                end_frame: 10_010,
            },
        )
        .is_ok()
    );
    assert_eq!(state.visible_span_frames(), MIN_VISIBLE_FRAMES);
}

#[test]
fn test_tightness_and_formant_parameter_clamping_with_non_finite() {
    let mut state = build_loaded_state(1);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateTimeTightness(1.8)).is_ok()
    );
    assert!((state.time_tightness - 1.0).abs() < f32::EPSILON);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateTimeTightness(-0.4)).is_ok()
    );
    assert!(state.time_tightness.abs() < f32::EPSILON);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateTimeTightness(f32::NAN))
            .is_ok()
    );
    assert!(state.time_tightness.is_finite());

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdatePitchTightness(2.5)).is_ok()
    );
    assert!((state.pitch_tightness - 1.0).abs() < f32::EPSILON);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateFormantPreserve(-3.0)).is_ok()
    );
    assert!(state.formant_preserve.abs() < f32::EPSILON);
}

#[test]
fn test_max_offset_slider_clamping_reclamps_existing_anchors() {
    let mut state = build_loaded_state(1);
    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateMaxOffsetMs(900.0)).is_ok()
    );
    assert!((state.max_offset_ms - MAX_OFFSET_MS_MAX).abs() < f32::EPSILON);

    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 48_000,
                dub_frame: 48_000 + 12_000,
            },
        )
        .is_ok()
    );

    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::UpdateMaxOffsetMs(1.0)).is_ok());
    assert!((state.max_offset_ms - MAX_OFFSET_MS_MIN).abs() < f32::EPSILON);
    let expected_max_delta = state.max_offset_frames();
    assert_eq!(state.anchors[0].dub_frame, 48_000 + expected_max_delta);
}

#[test]
fn test_ab_compare_toggle_and_overlay_curve_switches() {
    let mut state = build_loaded_state(1);
    assert_eq!(state.compare_mode, VocalAlignCompareMode::Aligned);

    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::ToggleAbCompare).is_ok());
    assert_eq!(state.compare_mode, VocalAlignCompareMode::Original);

    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::ToggleAbCompare).is_ok());
    assert_eq!(state.compare_mode, VocalAlignCompareMode::Aligned);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::ToggleRawOverlay(false)).is_ok()
    );
    assert!(!state.show_raw_overlay);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::ToggleStretchCurve(false)).is_ok()
    );
    assert!(!state.show_stretch_curve);

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::TogglePitchCurve(false)).is_ok()
    );
    assert!(!state.show_pitch_curve);
}

#[test]
fn test_read_only_mode_blocks_mutations_allows_navigation_and_ab() {
    let mut state = build_loaded_state(2);
    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::SetReadOnly(true)).is_ok());

    assert_eq!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateTimeTightness(0.3)),
        Err(VocalAlignStateError::ReadOnlyMode)
    );
    assert_eq!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 24_000,
                dub_frame: 24_200,
            },
        ),
        Err(VocalAlignStateError::ReadOnlyMode)
    );
    assert_eq!(
        apply_vocal_align_action(&mut state, VocalAlignAction::RequestApply),
        Err(VocalAlignStateError::ReadOnlyMode)
    );
    assert_eq!(
        apply_vocal_align_action(&mut state, VocalAlignAction::TriggerAutoAlign),
        Err(VocalAlignStateError::ReadOnlyMode)
    );
    assert_eq!(
        apply_vocal_align_action(&mut state, VocalAlignAction::RequestUndo),
        Err(VocalAlignStateError::ReadOnlyMode)
    );

    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::ToggleAbCompare).is_ok());
    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::ZoomViewport {
                factor: 2.0,
                anchor_ratio: 0.5,
            },
        )
        .is_ok()
    );
    assert!(apply_vocal_align_action(&mut state, VocalAlignAction::SelectDubTrack(1)).is_ok());
}

#[test]
fn test_apply_commit_payload_and_undo_redo_roundtrip() {
    let mut state = build_loaded_state(1);
    let initial_tightness = state.time_tightness;

    assert!(
        apply_vocal_align_action(&mut state, VocalAlignAction::UpdateTimeTightness(0.45)).is_ok()
    );
    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 36_000,
                dub_frame: 36_600,
            },
        )
        .is_ok()
    );

    let apply_effect = apply_vocal_align_action(&mut state, VocalAlignAction::RequestApply);
    assert!(matches!(
        apply_effect,
        Ok(VocalAlignActionEffect::ApplyCommitted(_))
    ));
    if let Ok(VocalAlignActionEffect::ApplyCommitted(payload)) = apply_effect {
        assert!((payload.time_tightness - 0.45).abs() < f32::EPSILON);
        assert_eq!(payload.anchors.len(), 1);
        assert_eq!(payload.revision, state.revision);
    }

    let undo_one = apply_vocal_align_action(&mut state, VocalAlignAction::RequestUndo);
    assert!(matches!(
        undo_one,
        Ok(VocalAlignActionEffect::HistoryRestored(ref payload)) if !payload.is_redo
    ));
    assert!(state.anchors.is_empty());

    let undo_two = apply_vocal_align_action(&mut state, VocalAlignAction::RequestUndo);
    assert!(matches!(
        undo_two,
        Ok(VocalAlignActionEffect::HistoryRestored(ref payload)) if !payload.is_redo
    ));
    assert!((state.time_tightness - initial_tightness).abs() < f32::EPSILON);

    assert_eq!(
        apply_vocal_align_action(&mut state, VocalAlignAction::RequestUndo),
        Err(VocalAlignStateError::NoUndoAvailable)
    );

    let redo_one = apply_vocal_align_action(&mut state, VocalAlignAction::RequestRedo);
    assert!(matches!(
        redo_one,
        Ok(VocalAlignActionEffect::HistoryRestored(ref payload)) if payload.is_redo
    ));
    assert!((state.time_tightness - 0.45).abs() < f32::EPSILON);
}

#[test]
fn test_hit_test_toolbar_buttons_sliders_and_anchors() {
    let mut state = build_loaded_state(2);
    assert!(
        apply_vocal_align_action(
            &mut state,
            VocalAlignAction::AddTransientAnchor {
                dub_track_index: 0,
                guide_frame: 96_000,
                dub_frame: 96_000,
            },
        )
        .is_ok()
    );
    let anchor_id = state.anchors[0].id;
    let viewport = Rect::new(0.0, 0.0, 1024.0, 560.0);
    let layout = VocalAlignLayout::compute(viewport, state.dub_tracks.len());

    let center = |rect: Rect| {
        Vec2::new(
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        )
    };

    assert_eq!(
        VocalAlignCanvas::hit_test(&state, viewport, center(layout.btn_ab_toggle)),
        Some(VocalAlignAction::ToggleAbCompare)
    );
    assert_eq!(
        VocalAlignCanvas::hit_test(&state, viewport, center(layout.btn_apply)),
        Some(VocalAlignAction::RequestApply)
    );
    assert_eq!(
        VocalAlignCanvas::hit_test(&state, viewport, center(layout.btn_undo)),
        Some(VocalAlignAction::RequestUndo)
    );
    assert_eq!(
        VocalAlignCanvas::hit_test(&state, viewport, center(layout.btn_auto_align)),
        Some(VocalAlignAction::TriggerAutoAlign)
    );

    let slider_hit =
        VocalAlignCanvas::hit_test(&state, viewport, center(layout.slider_time_tightness));
    assert!(matches!(
        slider_hit,
        Some(VocalAlignAction::UpdateTimeTightness(v)) if (v - 0.5).abs() < 0.05
    ));

    let wf = layout.dub_strips[0].waveform_rect;
    let anchor_pt = Vec2::new(wf.origin.x + wf.size.x * 0.5, wf.origin.y + wf.size.y * 0.5);
    assert_eq!(
        VocalAlignCanvas::hit_test(&state, viewport, anchor_pt),
        Some(VocalAlignAction::SelectTransientAnchor(Some(anchor_id)))
    );
}

#[test]
fn test_full_load_primitive_budget_within_1250() {
    let mut state = build_loaded_state(4);
    for track_idx in 0..4 {
        for k in 0..4 {
            let frame = 24_000 + (k as u64) * 36_000;
            assert!(
                apply_vocal_align_action(
                    &mut state,
                    VocalAlignAction::AddTransientAnchor {
                        dub_track_index: track_idx,
                        guide_frame: frame,
                        dub_frame: frame + 600,
                    },
                )
                .is_ok()
            );
        }
    }

    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let (cmds, stats) = render_vocal_align_with_stats(&state, viewport);
    assert_eq!(cmds.len(), stats.total_primitives);
    assert!(stats.total_primitives <= VOCAL_ALIGN_MAX_PRIMITIVES);
    assert!(stats.waveform_primitives > 0);
    assert!(stats.heatmap_primitives > 0);
    assert!(stats.curve_primitives > 0);
    assert!(stats.anchor_primitives > 0);
}

#[test]
fn test_all_four_themes_render_with_distinct_tokens() {
    let state = build_loaded_state(2);
    let viewport = Rect::new(0.0, 0.0, 1024.0, 560.0);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut bg_colors = Vec::with_capacity(4);
    for theme in themes {
        let palette = VocalAlignPalette::for_theme(theme);
        bg_colors.push(palette.canvas_bg);
        let cmds = VocalAlignCanvas::build_draw_list(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= VOCAL_ALIGN_MAX_PRIMITIVES);
    }
    assert_ne!(bg_colors[0], bg_colors[1]);
    assert_ne!(bg_colors[0], bg_colors[3]);
}

#[test]
fn test_heatmap_five_tier_color_mapping() {
    let palette = VocalAlignPalette::for_theme(DawThemeId::Dark);
    assert_eq!(
        palette.heatmap_color_for_offset_ms(0.5),
        palette.heatmap_tiers[0]
    );
    assert_eq!(
        palette.heatmap_color_for_offset_ms(3.5),
        palette.heatmap_tiers[1]
    );
    assert_eq!(
        palette.heatmap_color_for_offset_ms(12.0),
        palette.heatmap_tiers[2]
    );
    assert_eq!(
        palette.heatmap_color_for_offset_ms(28.0),
        palette.heatmap_tiers[3]
    );
    assert_eq!(
        palette.heatmap_color_for_offset_ms(-55.0),
        palette.heatmap_tiers[4]
    );
    assert_eq!(
        palette.heatmap_color_for_offset_ms(f32::NAN),
        palette.heatmap_tiers[0]
    );
}

#[test]
fn test_ui_copy_catalog_simplified_chinese_zero_jargon() {
    let forbidden = [
        "ADR-", "VOCAL-W", "crate", "Draw2d", "TODO", "FIXME", "http:", "https:",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for token in forbidden {
            assert!(!entry.contains(token));
        }
    }
}

#[test]
fn test_view_builder_harness_app_renders_semantics() {
    let state = build_loaded_state(2);
    let app = VocalAlignHarnessApp::new(state, 1024.0, 560.0);
    let mut runtime = AppRuntime::new(app, Vec2::new(1024.0, 560.0));
    let frame = runtime.frame(0.0);
    assert!(frame.primitives > 0);
}
