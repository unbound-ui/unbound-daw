use super::{
    GradientMode, GradientSpec, GroupId, GroupRole, HslColor, PaletteError, RgbColor, TextPolarity,
    TrackColorPaletteManager, TrackColorSource, TrackId, build_gradient_palette,
    enforce_contrast_background, interpolate_hue, select_high_contrast_text,
};

#[test]
fn rgb_hex_and_hsl_roundtrip_preserve_color() {
    let original = RgbColor::from_hex(0x3b82f6);
    assert_eq!(original.to_hex(), 0x3b82f6);
    let hsl = HslColor::from_rgb(original);
    let back = hsl.to_rgb();
    assert!((original.r as i16 - back.r as i16).abs() <= 1);
    assert!((original.g as i16 - back.g as i16).abs() <= 1);
    assert!((original.b as i16 - back.b as i16).abs() <= 1);
}

#[test]
fn hsl_validation_rejects_non_finite_and_out_of_range() {
    assert_eq!(
        HslColor::new(f64::NAN, 0.5, 0.5),
        Err(PaletteError::NonFiniteParameter("色相角"))
    );
    assert_eq!(
        HslColor::new(120.0, 1.5, 0.5),
        Err(PaletteError::OutOfRangeValue { field: "饱和度" })
    );
    assert_eq!(
        HslColor::new(120.0, 0.5, -0.1),
        Err(PaletteError::OutOfRangeValue { field: "亮度" })
    );
    let wrapped = HslColor::new(-30.0, 0.5, 0.5);
    assert!(wrapped.is_ok());
    if let Ok(color) = wrapped {
        assert!((color.hue_deg - 330.0).abs() < 1e-9);
    }
}

#[test]
fn hue_interpolation_supports_shortest_wrap() {
    let mid = interpolate_hue(350.0, 10.0, 0.5, true);
    assert!(mid < 1e-6 || (mid - 360.0).abs() < 1e-6);
    let linear_mid = interpolate_hue(350.0, 10.0, 0.5, false);
    assert!((linear_mid - 180.0).abs() < 1e-6);
}

#[test]
fn build_gradient_palette_covers_all_modes() {
    let start = match HslColor::new(200.0, 0.7, 0.45) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let end = match HslColor::new(320.0, 0.7, 0.55) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    for mode in [
        GradientMode::LinearHueRamp,
        GradientMode::HueAndLightnessWave,
        GradientMode::ComplementaryPairs,
        GradientMode::AnalogousCluster,
    ] {
        let spec = GradientSpec {
            start_hsl: start,
            end_hsl: end,
            mode,
            step_count: 6,
            wrap_hue: true,
        };
        let result = build_gradient_palette(&spec);
        assert!(result.is_ok());
        if let Ok(stops) = result {
            assert_eq!(stops.len(), 6);
        }
    }
    let invalid = GradientSpec {
        start_hsl: start,
        end_hsl: end,
        mode: GradientMode::LinearHueRamp,
        step_count: 0,
        wrap_hue: true,
    };
    assert_eq!(
        build_gradient_palette(&invalid),
        Err(PaletteError::InvalidStepCount)
    );
}

#[test]
fn high_contrast_text_inverts_for_dark_and_light_backgrounds() {
    let dark_eval = select_high_contrast_text(RgbColor::new(15, 23, 42), 4.5);
    assert_eq!(dark_eval.polarity, TextPolarity::LightInk);
    assert!(dark_eval.meets_wcag_aa);
    assert!(dark_eval.meets_wcag_aaa);

    let light_eval = select_high_contrast_text(RgbColor::new(241, 245, 249), 4.5);
    assert_eq!(light_eval.polarity, TextPolarity::DarkInk);
    assert!(light_eval.meets_wcag_aa);
    assert!(light_eval.meets_wcag_aaa);

    let mid_grey = enforce_contrast_background(RgbColor::new(128, 128, 128), 7.0);
    assert!(mid_grey.is_ok());
    if let Ok(eval) = mid_grey {
        assert!(eval.ratio >= 7.0);
    }
}

#[test]
fn group_inheritance_and_manual_override_refresh_correctly() {
    let mut mgr = TrackColorPaletteManager::new();
    let base_hsl = match HslColor::new(210.0, 0.75, 0.42) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(
        mgr.register_group(GroupId(10), GroupRole::Vocal, base_hsl, true, 0.16)
            .is_ok()
    );
    assert!(mgr.register_track(TrackId(1), Some(GroupId(10))).is_ok());
    assert!(mgr.register_track(TrackId(2), Some(GroupId(10))).is_ok());
    assert!(mgr.register_track(TrackId(3), Some(GroupId(10))).is_ok());

    assert!(
        mgr.set_track_manual_color(TrackId(2), RgbColor::new(220, 38, 38))
            .is_ok()
    );
    let updated_base = match HslColor::new(140.0, 0.70, 0.36) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let summary = mgr.set_group_color(GroupId(10), updated_base);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.updated_tracks, 2);
        assert_eq!(s.skipped_manual_overrides, 1);
    }
    if let Some(t2) = mgr.track(TrackId(2)) {
        assert_eq!(t2.source, TrackColorSource::ManualOverride);
    }
    if let Some(t1) = mgr.track(TrackId(1)) {
        assert!(matches!(
            t1.source,
            TrackColorSource::InheritedFromGroup {
                group_id: GroupId(10),
                ..
            }
        ));
        assert!(t1.contrast_ratio >= 4.5);
    }
    assert!(mgr.clear_track_manual_override(TrackId(2)).is_ok());
    if let Some(t2) = mgr.track(TrackId(2)) {
        assert!(matches!(
            t2.source,
            TrackColorSource::InheritedFromGroup { .. }
        ));
    }
}

#[test]
fn reparent_preset_and_undo_restore_state() {
    let mut mgr = TrackColorPaletteManager::new();
    let g1_hsl = match HslColor::new(25.0, 0.80, 0.45) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(
        mgr.register_group(GroupId(1), GroupRole::Drum, g1_hsl, true, 0.12)
            .is_ok()
    );
    assert!(mgr.register_track(TrackId(100), None).is_ok());
    assert!(mgr.register_track(TrackId(101), None).is_ok());
    let before_rev = mgr.revision();
    assert!(mgr.reparent_track(TrackId(100), Some(GroupId(1))).is_ok());
    assert!(mgr.revision() > before_rev);
    let undo_res = mgr.undo();
    assert_eq!(undo_res, Ok(before_rev));
    if let Some(t) = mgr.track(TrackId(100)) {
        assert_eq!(t.group_id, None);
    }

    assert_eq!(mgr.preset_ids().len(), 3);
    let preset_res = mgr.apply_preset("high_contrast_stage", true);
    assert!(preset_res.is_ok());
    assert_eq!(mgr.active_preset_id(), "high_contrast_stage");
    let stats = mgr.stats();
    assert_eq!(stats.total_tracks, 2);
    assert_eq!(stats.total_groups, 1);
    assert_eq!(stats.auto_gradient_tracks, 2);
    for id in [TrackId(100), TrackId(101)] {
        if let Some(t) = mgr.track(id) {
            assert!(t.contrast_ratio >= 7.0);
        }
    }
}
