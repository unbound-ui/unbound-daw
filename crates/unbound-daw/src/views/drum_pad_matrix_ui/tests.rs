use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_pad_matrix_ui::{
    DRUM_PAD_MATRIX_MAX_PRIMITIVES, DrumPadMatrixAction, DrumPadMatrixColors,
    DrumPadMatrixHitTarget, DrumPadMatrixViewState, DrumPadTileViewModel,
    DrumSlicePreviewViewModel, MAX_SLICE_MARKERS, PAD_BANK_COUNT, PADS_PER_BANK, PadBank,
    PadRoundRobinMode, UI_COPY_CATALOG, format_choke_badge, format_decay_ms, format_layer_count,
    format_pitch_semitones, format_transient_attack, hit_test_drum_pad_matrix,
    render_drum_pad_matrix, resolve_pointer_down_action, resolve_slice_drag_action,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn make_full_load_fixture() -> (
    DrumPadMatrixViewState,
    [DrumPadTileViewModel; PADS_PER_BANK],
    DrumSlicePreviewViewModel,
) {
    let state = DrumPadMatrixViewState {
        selected_pad: 3,
        hovered_pad: Some(5),
        dragging_slice: Some(4),
        ..DrumPadMatrixViewState::default()
    };

    let pads = std::array::from_fn(|i| DrumPadTileViewModel {
        pad_index: i as u8,
        label: format!("鼓组 {:02}", i + 1),
        velocity_norm: 0.45 + (i as f32 / 15.0) * 0.55,
        meter_peak: 0.35 + (i as f32 / 15.0) * 0.64,
        choke_group: ((i % 4) + 1) as u8,
        layer_count: ((i % 5) + 1) as u8,
        muted: i % 5 == 0,
        soloed: i % 7 == 0,
        triggered: true,
    });

    let peaks = (0..512)
        .map(|i| {
            let phase = (i as f32) * 0.17;
            (phase.sin().abs() * 0.85 + 0.12).clamp(0.0, 1.0)
        })
        .collect();
    let slice_positions_norm = (0..MAX_SLICE_MARKERS)
        .map(|i| (i as f32) / (MAX_SLICE_MARKERS as f32))
        .collect();

    let slice_preview = DrumSlicePreviewViewModel {
        peaks,
        slice_positions_norm,
        selected_slice: Some(2),
        source_bpm_text: "128.0 拍/分".to_string(),
    };

    (state, pads, slice_preview)
}

fn rect_center(r: Rect) -> Vec2 {
    Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5)
}

#[test]
fn full_load_primitive_budget_within_1250_across_all_themes_and_viewports() {
    let (state, pads, slice_preview) = make_full_load_fixture();
    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 760.0, 640.0),
        Rect::new(16.0, 24.0, 1600.0, 900.0),
    ];

    for theme_id in DawThemeId::ALL {
        for viewport in viewports {
            let mut out = Vec::new();
            let metrics =
                render_drum_pad_matrix(&state, &pads, &slice_preview, theme_id, viewport, &mut out);
            assert!(
                metrics.primitive_count > 120,
                "full load render should emit substantive primitives"
            );
            assert_eq!(out.len(), metrics.primitive_count);
            assert!(
                metrics.primitive_count <= DRUM_PAD_MATRIX_MAX_PRIMITIVES,
                "theme={theme_id:?} primitives={} exceeded {}",
                metrics.primitive_count,
                DRUM_PAD_MATRIX_MAX_PRIMITIVES
            );
            assert_eq!(metrics.slice_count, MAX_SLICE_MARKERS);
        }
    }
}

#[test]
fn all_four_themes_wcag_contrast_and_distinct_tokens() {
    let mut distinct_canvas = BTreeSet::new();
    for theme_id in DawThemeId::ALL {
        let colors = DrumPadMatrixColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        distinct_canvas.insert(colors.canvas_bg.to_rgba_array());

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio,
            "theme={theme_id:?} text_primary on canvas_bg below {min_text_ratio}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio,
            "theme={theme_id:?} text_primary on panel_bg below {min_text_ratio}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio,
            "theme={theme_id:?} text_primary on card_bg below {min_text_ratio}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "theme={theme_id:?} lcd_digits on lcd_bg below 4.5"
        );
        assert!(
            contrast_ratio(colors.focus_ring, colors.panel_bg) >= 3.0,
            "theme={theme_id:?} focus_ring on panel_bg below 3.0"
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0,
            "theme={theme_id:?} text_on_accent on accent_primary below 3.0"
        );
    }
    assert!(distinct_canvas.len() >= 3);
}

#[test]
fn hit_test_covers_banks_pads_badges_slices_buttons_and_quick_params() {
    let (state, pads, slice_preview) = make_full_load_fixture();
    let mut out = Vec::new();
    let metrics = render_drum_pad_matrix(
        &state,
        &pads,
        &slice_preview,
        DawThemeId::Dark,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        &mut out,
    );

    assert_eq!(hit_test_drum_pad_matrix(&metrics, -10.0, -10.0), None);
    assert_eq!(hit_test_drum_pad_matrix(&metrics, f32::NAN, 100.0), None);

    for bank in 0..PAD_BANK_COUNT {
        let p = rect_center(metrics.bank_tab_rects[bank]);
        assert_eq!(
            hit_test_drum_pad_matrix(&metrics, p.x, p.y),
            Some(DrumPadMatrixHitTarget::BankTab(bank as u8))
        );
    }

    for i in 0..PADS_PER_BANK {
        let mute_p = rect_center(metrics.pad_mute_rects[i]);
        assert_eq!(
            hit_test_drum_pad_matrix(&metrics, mute_p.x, mute_p.y),
            Some(DrumPadMatrixHitTarget::PadMuteBadge(i as u8))
        );

        let solo_p = rect_center(metrics.pad_solo_rects[i]);
        assert_eq!(
            hit_test_drum_pad_matrix(&metrics, solo_p.x, solo_p.y),
            Some(DrumPadMatrixHitTarget::PadSoloBadge(i as u8))
        );

        if let Some(choke_r) = metrics.pad_choke_rects[i] {
            let choke_p = rect_center(choke_r);
            assert_eq!(
                hit_test_drum_pad_matrix(&metrics, choke_p.x, choke_p.y),
                Some(DrumPadMatrixHitTarget::PadChokeBadge(i as u8))
            );
        }

        let pad_r = metrics.pad_rects[i];
        let tile_p = Vec2::new(pad_r.origin.x + pad_r.size.x * 0.5, pad_r.origin.y + 12.0);
        assert_eq!(
            hit_test_drum_pad_matrix(&metrics, tile_p.x, tile_p.y),
            Some(DrumPadMatrixHitTarget::PadTile(i as u8))
        );
    }

    for i in 0..MAX_SLICE_MARKERS {
        assert!(metrics.slice_handle_rects[i].is_some());
        if let Some(handle_r) = metrics.slice_handle_rects[i] {
            let hp = rect_center(handle_r);
            assert_eq!(
                hit_test_drum_pad_matrix(&metrics, hp.x, hp.y),
                Some(DrumPadMatrixHitTarget::SliceMarkerHandle(i as u8))
            );
        }
    }

    let wave_p = Vec2::new(
        metrics.waveform_rect.origin.x + metrics.waveform_rect.size.x * 0.5,
        metrics.waveform_rect.origin.y + metrics.waveform_rect.size.y * 0.7,
    );
    assert_eq!(
        hit_test_drum_pad_matrix(&metrics, wave_p.x, wave_p.y),
        Some(DrumPadMatrixHitTarget::WaveformArea)
    );

    let auto_p = rect_center(metrics.auto_slice_btn_rect);
    assert_eq!(
        hit_test_drum_pad_matrix(&metrics, auto_p.x, auto_p.y),
        Some(DrumPadMatrixHitTarget::AutoSliceButton)
    );
    let map_p = rect_center(metrics.map_pads_btn_rect);
    assert_eq!(
        hit_test_drum_pad_matrix(&metrics, map_p.x, map_p.y),
        Some(DrumPadMatrixHitTarget::MapTo16PadsButton)
    );
    let export_p = rect_center(metrics.export_midi_btn_rect);
    assert_eq!(
        hit_test_drum_pad_matrix(&metrics, export_p.x, export_p.y),
        Some(DrumPadMatrixHitTarget::ExportMidiButton)
    );

    let expected_params = [
        DrumPadMatrixHitTarget::QuickParamPitch,
        DrumPadMatrixHitTarget::QuickParamDecay,
        DrumPadMatrixHitTarget::QuickParamTransient,
        DrumPadMatrixHitTarget::QuickParamChoke,
        DrumPadMatrixHitTarget::QuickParamRoundRobin,
    ];
    for (idx, expected) in expected_params.iter().enumerate() {
        let pp = rect_center(metrics.quick_param_rects[idx]);
        assert_eq!(
            hit_test_drum_pad_matrix(&metrics, pp.x, pp.y),
            Some(*expected)
        );
    }
}

#[test]
fn pointer_actions_and_slice_drag_update_state_cleanly() {
    let (mut state, pads, slice_preview) = make_full_load_fixture();
    state.dragging_slice = None;

    let mut out = Vec::new();
    let metrics = render_drum_pad_matrix(
        &state,
        &pads,
        &slice_preview,
        DawThemeId::WarmAnalog,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        &mut out,
    );

    let bank_c_action =
        resolve_pointer_down_action(&state, &metrics, rect_center(metrics.bank_tab_rects[2]));
    assert_eq!(bank_c_action, Some(DrumPadMatrixAction::SelectBank(2)));
    if let Some(action) = bank_c_action {
        state.apply_action(&action);
    }
    assert_eq!(state.active_bank, PadBank::BankC);

    let pad_r = metrics.pad_rects[7];
    let pad_action = resolve_pointer_down_action(
        &state,
        &metrics,
        Vec2::new(pad_r.origin.x + pad_r.size.x * 0.5, pad_r.origin.y + 10.0),
    );
    assert!(matches!(
        pad_action,
        Some(DrumPadMatrixAction::TriggerPad {
            pad_index: 7,
            velocity
        }) if velocity >= 80
    ));
    if let Some(action) = pad_action {
        state.apply_action(&action);
    }
    assert_eq!(state.selected_pad, 7);

    state.begin_slice_drag(3);
    let drag_x = metrics.waveform_rect.origin.x + metrics.waveform_rect.size.x * 0.625;
    let drag_action = resolve_slice_drag_action(&state, &metrics, drag_x);
    assert!(matches!(
        drag_action,
        Some(DrumPadMatrixAction::MoveSliceMarker {
            slice_index: 3,
            norm_pos
        }) if (norm_pos - 0.625).abs() < 0.01
    ));
    if let Some(action) = drag_action {
        state.apply_action(&action);
    }
    assert!(state.status_message.contains("切片 4"));
    state.end_slice_drag();
    assert_eq!(state.dragging_slice, None);

    state.apply_action(&DrumPadMatrixAction::SetChokeGroup {
        pad_index: 7,
        group: 5,
    });
    assert_eq!(state.quick_params[7].choke_group, 5);

    state.apply_action(&DrumPadMatrixAction::CyclePadRoundRobin { pad_index: 7 });
    assert_eq!(
        state.quick_params[7].round_robin_mode,
        PadRoundRobinMode::Cycle
    );

    state.apply_action(&DrumPadMatrixAction::AutoSliceLoop);
    assert!(state.status_message.contains("自动瞬态切片"));
    state.apply_action(&DrumPadMatrixAction::MapSlicesTo16Pads);
    assert!(state.status_message.contains("16 个打击垫"));
    state.apply_action(&DrumPadMatrixAction::ExportSliceMidi);
    assert!(state.status_message.contains("MIDI 律动"));
}

#[test]
fn ui_copy_is_simplified_chinese_without_internal_leaks() {
    let forbidden = [
        "DRUM-W4",
        "DRUM-W",
        "#549",
        "crate::",
        "TODO",
        "FIXME",
        "Draw2d",
        "Choke",
        "Round-Robin",
        "Velocity",
    ];
    for text in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
        for bad in forbidden {
            assert!(
                !text.contains(bad),
                "copy `{text}` leaked forbidden token `{bad}`"
            );
        }
    }

    assert_eq!(format_choke_badge(0), "关闭");
    assert_eq!(format_choke_badge(2), "互斥 2");
    assert_eq!(format_layer_count(3), "3 层");
    assert_eq!(format_pitch_semitones(2), "+2 半音");
    assert_eq!(format_decay_ms(320), "320 毫秒");
    assert_eq!(format_transient_attack(-10), "-10%");

    let (state, pads, slice_preview) = make_full_load_fixture();
    let mut out = Vec::new();
    let _ = render_drum_pad_matrix(
        &state,
        &pads,
        &slice_preview,
        DawThemeId::Light,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        &mut out,
    );
    let text_count = out
        .iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Text { .. }))
        .count();
    assert!(text_count >= 40);
}
