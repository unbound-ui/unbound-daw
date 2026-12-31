use std::collections::BTreeSet;
use std::f64::consts::TAU;

use unbound_daw_dsp::stretch::{
    ElasticStretchConfig, ElasticStretchEngine, TransientMarker, WarpMap, render_elastic_offline,
};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::comping_pro_view::{
    COMPING_PRO_MAX_PRIMITIVES, COMPING_PRO_MAX_WAVEFORM_BARS_PER_LANE, push_comping_pro_commands,
};
use super::{
    CompAlternativeSlot, CompLanePreview, CompSeamCurveUi, MonitorModeUi,
    RECORDING_STUDIO_MAX_PRIMITIVES, RecordingStudioAction, RecordingStudioColors,
    RecordingStudioLayout, RecordingStudioState, UI_COPY_CATALOG,
    build_recording_studio_canvas_commands_with_stats,
};

#[test]
fn all_four_themes_and_narrow_wide_viewports_under_1350_primitives_and_valid_geometry() {
    let viewports = [
        Rect::new(0.0, 0.0, 960.0, 640.0),
        Rect::new(0.0, 0.0, 1_440.0, 900.0),
    ];

    for theme in DawThemeId::ALL {
        let state = RecordingStudioState::showcase(theme);
        for bounds in viewports {
            let (cmds, stats) =
                build_recording_studio_canvas_commands_with_stats(&state, bounds, theme);
            assert!(!cmds.is_empty());
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives <= RECORDING_STUDIO_MAX_PRIMITIVES,
                "theme={theme:?} primitives={} > {}",
                stats.total_primitives,
                RECORDING_STUDIO_MAX_PRIMITIVES
            );

            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                        assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
                        assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
                        assert!(rect.size.x >= 0.0 && rect.size.y >= 0.0);
                        assert!(rect.origin.x >= bounds.origin.x - 1.0);
                        assert!(rect.origin.y >= bounds.origin.y - 1.0);
                        assert!(
                            rect.origin.x + rect.size.x <= bounds.origin.x + bounds.size.x + 1.0
                        );
                        assert!(
                            rect.origin.y + rect.size.y <= bounds.origin.y + bounds.size.y + 1.0
                        );
                    }
                    Draw2dCommand::Line {
                        start, end, width, ..
                    } => {
                        assert!(start.x.is_finite() && start.y.is_finite());
                        assert!(end.x.is_finite() && end.y.is_finite());
                        assert!(width.is_finite() && *width > 0.0);
                    }
                    Draw2dCommand::Circle { center, radius, .. } => {
                        assert!(center.x.is_finite() && center.y.is_finite());
                        assert!(radius.is_finite() && *radius > 0.0);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "TakeLaneGroupId",
        "rtrb",
        "PPQ",
        "WarpMap",
        "Schema",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        "NaN",
        "RFC",
        "ADR",
        "DSP",
        "StudioThemeTokens",
        "Rgba",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn zero_hardcoded_colors_in_recording_studio_sources() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("theme_bridge.rs"),
        include_str!("state.rs"),
        include_str!("punch_bar_view.rs"),
        include_str!("tuner_monitor_view.rs"),
        include_str!("comping_pro_view.rs"),
        include_str!("take_pool_view.rs"),
    ];
    for src in files {
        assert!(!src.contains("Rgba8::new("));
        assert!(!src.contains("Draw2dColor::rgba("));
        assert!(!src.contains("Draw2dColor::from_rgba("));
    }
}

#[test]
fn recording_studio_state_actions_and_e2e_rt_offline_parity() {
    let mut state = RecordingStudioState::showcase(DawThemeId::WarmAnalog);
    state.apply_action(RecordingStudioAction::SwitchCompAlternative(
        CompAlternativeSlot::B,
    ));
    assert_eq!(state.active_comp, CompAlternativeSlot::B);

    state.apply_action(RecordingStudioAction::SlidePrimarySeam { new_ratio: 0.52 });
    let regs = state
        .comp_alternatives
        .get(&CompAlternativeSlot::B)
        .unwrap();
    assert!((regs[0].end_ratio - 0.52).abs() < 1e-5);
    assert!((regs[1].start_ratio - 0.52).abs() < 1e-5);

    state.apply_action(RecordingStudioAction::SetMonitorMode(
        MonitorModeUi::HardwareDirectBypass,
    ));
    assert_eq!(
        state.tuner.monitor_mode,
        MonitorModeUi::HardwareDirectBypass
    );

    state.apply_action(RecordingStudioAction::SetSeamCurve(CompSeamCurveUi::SCurve));
    assert_eq!(state.seam_curve, CompSeamCurveUi::SCurve);

    state.apply_action(RecordingStudioAction::UndoLastTakeToTrash);
    assert!(state.take_pool.iter().any(|i| i.trashed));
    state.apply_action(RecordingStudioAction::RestorePoolAsset(103));
    assert!(state.take_pool.iter().all(|i| !i.trashed));

    state.apply_action(RecordingStudioAction::UndoLastTakeToTrash);
    state.apply_action(RecordingStudioAction::ArmOrConfirmPurgeTrash);
    assert!(state.purge_confirm_armed);
    state.apply_action(RecordingStudioAction::ArmOrConfirmPurgeTrash);
    assert!(!state.purge_confirm_armed);
    assert_eq!(state.take_pool.len(), 2);

    let sr = 48_000_u32;
    let src_len = 12_000_usize;
    let src_l: Vec<f32> = (0..src_len)
        .map(|i| (0.5 * (TAU * 440.0 * (i as f64) / f64::from(sr)).sin()) as f32)
        .collect();
    let src_r = src_l.clone();
    let cfg = ElasticStretchConfig::new(sr).unwrap();
    let warp_map = WarpMap::from_uniform_ratio(src_len, 1.15).unwrap();
    let transients = vec![TransientMarker {
        sample_frame: 4_000,
        strength: 0.9,
        hf_flux: 0.9,
    }];

    let (off_l, off_r) =
        render_elastic_offline(&src_l, &src_r, cfg, warp_map.clone(), &transients).unwrap();
    let mut engine = ElasticStretchEngine::new(cfg, warp_map, &transients).unwrap();
    let mut rt_l = vec![0.0_f32; off_l.len()];
    let mut rt_r = vec![0.0_f32; off_r.len()];
    let mut pos = 0;
    for &bs in [64_usize, 128, 256, 512].iter().cycle() {
        if pos >= off_l.len() {
            break;
        }
        let len = bs.min(off_l.len() - pos);
        engine.render_block(
            &src_l,
            &src_r,
            &mut rt_l[pos..pos + len],
            &mut rt_r[pos..pos + len],
        );
        pos += len;
    }
    let max_diff = rt_l
        .iter()
        .zip(off_l.iter())
        .fold(0.0_f32, |m, (&a, &b)| m.max((a - b).abs()));
    assert!(max_diff <= 1e-6, "max_diff={max_diff}");
}

#[test]
fn theme_bridge_uses_ssot_error_soft_and_comping_pro_respects_budget() {
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let colors = RecordingStudioColors::from_tokens(tokens);
        assert_eq!(colors.status_error_soft, tokens.status.error_soft);
    }

    let mut state = RecordingStudioState::showcase(DawThemeId::WarmAnalog);
    state.comp_lanes = (0..10)
        .map(|idx| CompLanePreview {
            take_number: idx as u32 + 1,
            label: format!("轨 {idx}"),
            peak_dbfs: -6.0,
            waveform_peaks: vec![0.6; 400],
        })
        .collect();
    let layout = RecordingStudioLayout::compute(Rect::new(0.0, 0.0, 1_440.0, 900.0));
    let colors = RecordingStudioColors::for_theme(DawThemeId::WarmAnalog);
    let mut cmds = Vec::new();
    let count = push_comping_pro_commands(&state, &layout, &colors, &mut cmds);
    assert_eq!(count, cmds.len());
    assert!(count <= COMPING_PRO_MAX_PRIMITIVES);

    let mut single_lane_state = RecordingStudioState::showcase(DawThemeId::Dark);
    single_lane_state.comp_lanes = vec![CompLanePreview {
        take_number: 1,
        label: "主唱轨".to_owned(),
        peak_dbfs: -4.5,
        waveform_peaks: vec![0.5; 500],
    }];
    single_lane_state.comp_alternatives.clear();
    let mut single_cmds = Vec::new();
    let single_count =
        push_comping_pro_commands(&single_lane_state, &layout, &colors, &mut single_cmds);
    let wave_lines = single_cmds
        .iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
        .count();
    assert!(single_count <= COMPING_PRO_MAX_PRIMITIVES);
    assert!(wave_lines <= COMPING_PRO_MAX_WAVEFORM_BARS_PER_LANE);

    assert!(!include_str!("theme_bridge.rs").contains("StudioThemePalette"));
    assert!(!include_str!("comping_pro_view.rs").contains("\"开\""));
    assert!(!include_str!("comping_pro_view.rs").contains("\"关\""));
}
