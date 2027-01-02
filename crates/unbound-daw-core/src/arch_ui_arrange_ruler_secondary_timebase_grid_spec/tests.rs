use super::{
    GridDivision, RulerDisplayConfig, RulerLane, RulerTimebaseError, RulerViewport, SmpteFrameRate,
    SmpteTimecodeValue, TickLevel, TimeSignature, TimebaseKind, TimelineMeterMap,
    build_default_presets, build_render_plan, resolve_preset, snap_tick,
};

fn four_four() -> TimeSignature {
    match TimeSignature::new(4, 4) {
        Ok(sig) => sig,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    }
}

fn three_four() -> TimeSignature {
    match TimeSignature::new(3, 4) {
        Ok(sig) => sig,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    }
}

fn six_eight() -> TimeSignature {
    match TimeSignature::new(6, 8) {
        Ok(sig) => sig,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    }
}

#[test]
fn time_signature_validation_and_math() {
    let sig44 = four_four();
    assert_eq!(sig44.numerator(), 4);
    assert_eq!(sig44.denominator(), 4);
    assert_eq!(sig44.ticks_per_beat(480), 480);
    assert_eq!(sig44.ticks_per_bar(480), 1920);
    assert!(!sig44.is_compound());
    assert_eq!(sig44.format_label(), "4/4");

    let sig68 = six_eight();
    assert_eq!(sig68.ticks_per_beat(480), 240);
    assert_eq!(sig68.ticks_per_bar(480), 1440);
    assert!(sig68.is_compound());
    assert_eq!(sig68.format_label(), "6/8");

    let bad_zero = TimeSignature::new(0, 4);
    assert!(matches!(
        bad_zero,
        Err(RulerTimebaseError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(
        bad_zero
            .err()
            .is_some_and(|e| e.to_string().contains("拍号无效"))
    );

    let bad_den = TimeSignature::new(4, 3);
    assert!(matches!(
        bad_den,
        Err(RulerTimebaseError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
}

#[test]
fn meter_map_validation_and_roundtrip_seconds() {
    let err_ppq = TimelineMeterMap::new(10, 48_000, four_four(), 120.0);
    assert!(matches!(
        err_ppq,
        Err(RulerTimebaseError::InvalidPpq { ppq: 10 })
    ));
    let err_sr = TimelineMeterMap::new(480, 100, four_four(), 120.0);
    assert!(matches!(
        err_sr,
        Err(RulerTimebaseError::InvalidSampleRate { sample_rate: 100 })
    ));
    let err_bpm = TimelineMeterMap::new(480, 48_000, four_four(), f64::NAN);
    assert!(matches!(
        err_bpm,
        Err(RulerTimebaseError::InvalidTempoBpm { .. })
    ));

    let mut meter = match TimelineMeterMap::new(480, 48_000, four_four(), 120.0) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let s1 = meter.tick_to_seconds(1920).ok();
    assert_eq!(s1, Some(2.0));
    assert_eq!(meter.seconds_to_tick(2.0).ok(), Some(1920));
    assert_eq!(meter.tick_to_samples(1920).ok(), Some(96_000));
    assert_eq!(meter.samples_to_tick(96_000).ok(), Some(1920));

    assert!(meter.insert_tempo(1920, 60.0).is_ok());
    let s2 = meter.tick_to_seconds(3840).ok().unwrap_or(0.0);
    assert!((s2 - 6.0).abs() < 1e-6);
    assert_eq!(meter.seconds_to_tick(6.0).ok(), Some(3840));
    assert!(matches!(
        meter.remove_tempo(0),
        Err(RulerTimebaseError::CannotRemoveInitialEvent { kind: "速度" })
    ));
    assert!(matches!(
        meter.remove_time_signature(0),
        Err(RulerTimebaseError::CannotRemoveInitialEvent { kind: "拍号" })
    ));
}

#[test]
fn meter_switches_compute_exact_bar_beat_tick() {
    let mut meter = match TimelineMeterMap::new(480, 48_000, four_four(), 120.0) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    assert!(meter.insert_time_signature(1920, three_four()).is_ok());
    assert!(meter.insert_time_signature(4800, six_eight()).is_ok());

    let b1 = meter.tick_to_bar_beat_tick(0).ok();
    assert_eq!(b1.map(|x| x.format_full()), Some("1.1.000".to_string()));
    let b2 = meter.tick_to_bar_beat_tick(1920).ok();
    assert_eq!(b2.map(|x| x.format_full()), Some("2.1.000".to_string()));
    let b3 = meter.tick_to_bar_beat_tick(3360).ok();
    assert_eq!(b3.map(|x| x.format_full()), Some("3.1.000".to_string()));
    let b4 = meter.tick_to_bar_beat_tick(4800).ok();
    assert_eq!(b4.map(|x| x.format_full()), Some("4.1.000".to_string()));
    let b5 = meter.tick_to_bar_beat_tick(6240).ok();
    assert_eq!(b5.map(|x| x.format_full()), Some("5.1.000".to_string()));

    assert_eq!(meter.bar_to_tick(1).ok(), Some(0));
    assert_eq!(meter.bar_to_tick(2).ok(), Some(1920));
    assert_eq!(meter.bar_to_tick(3).ok(), Some(3360));
    assert_eq!(meter.bar_to_tick(4).ok(), Some(4800));
    assert_eq!(meter.bar_to_tick(5).ok(), Some(6240));
}

#[test]
fn smpte_non_drop_and_drop_frame_formatting() {
    let ndf = SmpteTimecodeValue::from_seconds(60.0, SmpteFrameRate::Fps25);
    assert_eq!(ndf.format_label(), "00:01:00:00");
    assert!(!ndf.drop_frame);

    let df_start = SmpteTimecodeValue::from_seconds(0.0, SmpteFrameRate::Fps2997Drop);
    assert_eq!(df_start.format_label(), "00:00:00;00");
    assert!(df_start.drop_frame);

    let df_one_min = SmpteTimecodeValue::from_seconds(60.06, SmpteFrameRate::Fps2997Drop);
    assert!(df_one_min.format_label().contains(';'));
    assert_eq!(SmpteFrameRate::Fps2997Drop.nominal_fps(), 30);
    assert_eq!(SmpteFrameRate::Fps2997Drop.label(), "29.97 DF");
}

#[test]
fn display_config_validation_rejects_conflicts_and_bad_heights() {
    let mut cfg = RulerDisplayConfig::default();
    assert!(cfg.validate().is_ok());
    assert!((cfg.total_height_px() - 42.0).abs() < 1e-4);

    cfg.secondary_timebase = Some(TimebaseKind::BarsBeats);
    assert!(matches!(
        cfg.validate(),
        Err(RulerTimebaseError::PrimarySecondaryConflict {
            timebase: TimebaseKind::BarsBeats
        })
    ));

    cfg.secondary_timebase = None;
    cfg.primary_lane_height_px = 10.0;
    assert!(matches!(
        cfg.validate(),
        Err(RulerTimebaseError::InvalidLaneHeight { .. })
    ));

    let compact = resolve_preset("compact_bars").ok();
    assert!(compact.is_some());
    assert_eq!(compact.as_ref().map(|c| c.total_height_px()), Some(22.0));
    assert!(matches!(
        resolve_preset(""),
        Err(RulerTimebaseError::EmptyPresetName)
    ));
    assert!(matches!(
        resolve_preset("missing"),
        Err(RulerTimebaseError::UnknownPreset { .. })
    ));
    assert!(build_default_presets().len() >= 5);
}

#[test]
fn build_render_plan_dual_lane_with_meter_badges_and_collisions() {
    let mut meter = match TimelineMeterMap::new(480, 48_000, four_four(), 120.0) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    assert!(meter.insert_time_signature(1920, three_four()).is_ok());
    assert!(meter.insert_time_signature(2400, six_eight()).is_ok());
    assert!(meter.insert_tempo(1920, 140.0).is_ok());

    let viewport = match RulerViewport::new(0, 7680, 1000.0) {
        Ok(vp) => vp,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let mut cfg = RulerDisplayConfig::default();
    cfg.min_badge_spacing_px = 120.0;

    let plan = match build_render_plan(&meter, &viewport, &cfg) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    assert!(!plan.primary_marks.is_empty());
    assert!(!plan.secondary_marks.is_empty());
    assert!(
        plan.primary_marks
            .iter()
            .all(|m| m.lane == RulerLane::Primary)
    );
    assert!(
        plan.secondary_marks
            .iter()
            .all(|m| m.lane == RulerLane::Secondary)
    );
    assert!(
        plan.primary_marks
            .iter()
            .any(|m| m.level == TickLevel::Major)
    );
    assert_eq!(plan.visible_meter_changes, 3);
    assert_eq!(plan.visible_tempo_changes, 2);
    assert_eq!(plan.meter_badges.len(), 3);
    assert!(plan.meter_badges[2].collides_with_prev);

    let summary = plan.to_summary_map();
    assert_eq!(
        summary.get("visible_meter_changes").map(String::as_str),
        Some("3")
    );
    assert_eq!(
        summary.get("total_height_px").map(String::as_str),
        Some("42.0")
    );
}

#[test]
fn render_plan_sample_and_smpte_secondary_lanes_and_snapping() {
    let meter = match TimelineMeterMap::new(480, 48_000, four_four(), 120.0) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let viewport = match RulerViewport::new(0, 7680, 800.0) {
        Ok(vp) => vp,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let cfg_post = match resolve_preset("post_production") {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let plan_post = build_render_plan(&meter, &viewport, &cfg_post).ok();
    assert!(
        plan_post
            .as_ref()
            .is_some_and(|p| !p.primary_marks.is_empty())
    );
    assert!(
        plan_post
            .as_ref()
            .is_some_and(|p| p.primary_marks.iter().any(|m| m.label.is_some()))
    );

    let cfg_sample = match resolve_preset("sample_accurate") {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    let plan_sample = build_render_plan(&meter, &viewport, &cfg_sample).ok();
    assert!(plan_sample.as_ref().is_some_and(|p| {
        p.primary_marks
            .iter()
            .any(|m| m.label.as_ref().is_some_and(|s| s.ends_with('s')))
    }));

    let mut cfg_snap = RulerDisplayConfig::default();
    cfg_snap.division = GridDivision::Quarter;
    let snapped_on = snap_tick(&meter, 510, &viewport, &cfg_snap, true).ok();
    assert_eq!(snapped_on, Some(480));
    let snapped_off = snap_tick(&meter, 510, &viewport, &cfg_snap, false).ok();
    assert_eq!(snapped_off, Some(510));
}

#[test]
fn viewport_coordinate_roundtrip_and_errors() {
    assert!(matches!(
        RulerViewport::new(100, 100, 500.0),
        Err(RulerTimebaseError::InvalidViewportRange {
            start_tick: 100,
            end_tick: 100
        })
    ));
    assert!(matches!(
        RulerViewport::new(0, 100, 0.0),
        Err(RulerTimebaseError::InvalidPixelWidth { width_px: 0.0 })
    ));
    let vp = match RulerViewport::new(960, 4800, 960.0) {
        Ok(v) => v,
        Err(err) => {
            eprintln!("{err}");
            std::process::abort();
        }
    };
    assert_eq!(vp.span_ticks(), 3840);
    assert!((vp.tick_to_px(960) - 0.0).abs() < 1e-6);
    assert!((vp.tick_to_px(4800) - 960.0).abs() < 1e-6);
    assert_eq!(vp.px_to_tick(480.0), 2880);
    assert_eq!(vp.px_to_tick(-10.0), 960);
    assert_eq!(vp.px_to_tick(9999.0), 4800);
}
