use unbound_ui::math::Rect;

use crate::views::spatial_object_panner_ui::copy::{
    UI_COPY_CATALOG, bed_layout_label, binaural_mode_label, view_mode_label,
};
use crate::views::spatial_object_panner_ui::render::SpatialObjectPannerView;
use crate::views::spatial_object_panner_ui::state::{
    BinauralDistanceMode, MAX_ATMOS_TOTAL_CHANNELS, MAX_PRIMARY_SPHERE_PRIMITIVES,
    MAX_SIDEBAR_PANEL_PRIMITIVES, MAX_TOTAL_PANNER_PRIMITIVES, ObjectPannerViewMode,
    SpatialObjectEntry, SpatialObjectPannerError, SpatialObjectPannerEvent,
    SpatialObjectPannerLayout, SpatialObjectPannerState, SpatialPannerTelemetry, UnifiedBedLayout,
    apply_panner_event, cartesian_to_spherical_unit, normalize_zero, spherical_to_cartesian_unit,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_state() -> SpatialObjectPannerState {
    let mut state = SpatialObjectPannerState::new(UnifiedBedLayout::Atmos916);
    let _ = state.insert_object(SpatialObjectEntry {
        object_id: 1,
        x: -0.45,
        y: 0.60,
        z: 0.35,
        spread: 0.25,
        gain_linear: 1.0,
        binaural_mode: BinauralDistanceMode::Mid,
        muted: false,
        color_slot: 2,
    });
    let _ = state.insert_object(SpatialObjectEntry {
        object_id: 2,
        x: 0.55,
        y: -0.35,
        z: 0.72,
        spread: 0.50,
        gain_linear: 0.85,
        binaural_mode: BinauralDistanceMode::Far,
        muted: true,
        color_slot: 5,
    });
    let mut rms = [0.0_f32; 16];
    rms[0] = 0.42;
    rms[1] = 0.58;
    rms[2] = 0.36;
    rms[10] = 0.74;
    rms[11] = 0.94;
    state.telemetry = SpatialPannerTelemetry {
        speaker_rms: rms,
        total_hoa_energy: 1.25,
        total_speaker_energy: 1.21,
        rt_block_micros: 410,
        budget_micros: 933,
        xrun_count: 0,
    };
    state
}

#[test]
fn test_coordinate_roundtrip_and_zero_normalization() {
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    let (x, y, z) = spherical_to_cartesian_unit(30.0, 45.0, 0.8);
    let (az, el, rad) = cartesian_to_spherical_unit(x, y, z);
    assert!((az - 30.0).abs() < 1e-6);
    assert!((el - 45.0).abs() < 1e-6);
    assert!((rad - 0.8).abs() < 1e-6);
    let (nx, ny, nz) = spherical_to_cartesian_unit(f64::NAN, f64::INFINITY, -1.0);
    assert_eq!(nx, 0.0);
    assert_eq!(ny, 0.0);
    assert_eq!(nz, 0.0);
}

#[test]
fn test_channel_budget_across_all_layouts() {
    for bed in UnifiedBedLayout::ALL {
        assert_eq!(
            bed.channel_count() + bed.max_dynamic_objects(),
            MAX_ATMOS_TOTAL_CHANNELS
        );
        assert_eq!(bed.speaker_anchors().len(), bed.channel_count());
    }
    let mut state = SpatialObjectPannerState::new(UnifiedBedLayout::Atmos712);
    for id in 0..118_u32 {
        let res = state.insert_object(SpatialObjectEntry {
            object_id: id,
            x: 0.0,
            y: 0.0,
            z: 0.5,
            spread: 0.0,
            gain_linear: 1.0,
            binaural_mode: BinauralDistanceMode::Off,
            muted: false,
            color_slot: id as usize,
        });
        assert!(res.is_ok());
    }
    let overflow = state.insert_object(SpatialObjectEntry {
        object_id: 999,
        x: 0.0,
        y: 0.0,
        z: 0.5,
        spread: 0.0,
        gain_linear: 1.0,
        binaural_mode: BinauralDistanceMode::Off,
        muted: false,
        color_slot: 0,
    });
    assert!(matches!(
        overflow,
        Err(SpatialObjectPannerError::ChannelBudgetExceeded { .. })
    ));
    let shrink = state.set_layout(UnifiedBedLayout::Atmos916);
    assert!(matches!(
        shrink,
        Err(SpatialObjectPannerError::ChannelBudgetExceeded { .. })
    ));
}

#[test]
fn test_binaural_crossfeed_interlock_and_events() {
    let mut state = sample_state();
    assert!(state.binaural_monitor_enabled);
    assert!(state.crossfeed_auto_bypassed);
    assert!(
        apply_panner_event(&mut state, SpatialObjectPannerEvent::ToggleBinauralMonitor).is_ok()
    );
    assert!(!state.binaural_monitor_enabled);
    assert!(!state.crossfeed_auto_bypassed);
    assert!(apply_panner_event(&mut state, SpatialObjectPannerEvent::ToggleMute(1)).is_ok());
    assert_eq!(state.objects.get(&1).map(|o| o.muted), Some(true));
    assert!(
        apply_panner_event(
            &mut state,
            SpatialObjectPannerEvent::SelectBinauralMode {
                object_id: 1,
                mode: BinauralDistanceMode::Near,
            },
        )
        .is_ok()
    );
    assert_eq!(
        state.objects.get(&1).map(|o| o.binaural_mode),
        Some(BinauralDistanceMode::Near)
    );
    let bad = apply_panner_event(
        &mut state,
        SpatialObjectPannerEvent::DragObjectPosition {
            object_id: 1,
            x: f64::NAN,
            y: 0.0,
            z: 0.0,
        },
    );
    assert!(matches!(
        bad,
        Err(SpatialObjectPannerError::NonFiniteCoordinate { .. })
    ));
}

#[test]
fn test_all_four_themes_render_within_budget() {
    let state = sample_state();
    let rect = Rect::new(0.0, 0.0, 960.0, 620.0);
    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let stats = SpatialObjectPannerView::render_for_theme(&mut cmds, rect, theme_id, &state);
        assert!(stats.total_primitives > 0);
        assert_eq!(stats.total_primitives, cmds.len());
        assert!(stats.primary_sphere_primitives <= MAX_PRIMARY_SPHERE_PRIMITIVES);
        assert!(stats.sidebar_panel_primitives <= MAX_SIDEBAR_PANEL_PRIMITIVES);
        assert!(stats.total_primitives <= MAX_TOTAL_PANNER_PRIMITIVES);
    }
}

#[test]
fn test_pointer_interactions_and_copy_catalog() {
    let mut state = sample_state();
    let rect = Rect::new(0.0, 0.0, 960.0, 620.0);
    let layout = SpatialObjectPannerLayout::compute(rect);
    let monitor_pt = [
        layout.monitor_toggle_rect.origin.x + 8.0,
        layout.monitor_toggle_rect.origin.y + 8.0,
    ];
    let events =
        SpatialObjectPannerView::handle_pointer_event(rect, monitor_pt, true, false, &mut state);
    assert_eq!(
        events,
        vec![SpatialObjectPannerEvent::ToggleBinauralMonitor]
    );

    let mode_pt = [
        layout.view_btn_rects[1].origin.x + 8.0,
        layout.view_btn_rects[1].origin.y + 8.0,
    ];
    let mode_events =
        SpatialObjectPannerView::handle_pointer_event(rect, mode_pt, true, false, &mut state);
    assert_eq!(
        mode_events,
        vec![SpatialObjectPannerEvent::SelectViewMode(
            ObjectPannerViewMode::Front
        )]
    );

    assert!(!UI_COPY_CATALOG.is_empty());
    for text in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
    }
    assert!(!view_mode_label(ObjectPannerViewMode::Side).is_empty());
    assert!(!bed_layout_label(UnifiedBedLayout::Atmos916).is_empty());
    assert!(!binaural_mode_label(BinauralDistanceMode::Far).is_empty());
    assert!(
        !SpatialObjectPannerError::ObjectMissing { object_id: 1 }
            .message_zh()
            .is_empty()
    );
}
