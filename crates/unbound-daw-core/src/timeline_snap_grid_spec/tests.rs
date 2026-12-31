use super::*;

fn default_config() -> TimelineConfig {
    TimelineConfig {
        ppq: 960,
        bpm: 120.0,
        sample_rate: 48_000,
        time_signature: TimeSignature::FOUR_FOUR,
        min_tick: 0,
        max_tick: 1_000_000,
    }
}

#[test]
fn note_divisions_cover_whole_to_128_with_dotted_and_triplet() {
    let ppq = 960u64;
    assert_eq!(
        NoteDivision::straight(NoteDenominator::Whole).ticks(ppq),
        Ok(3840)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::Half).ticks(ppq),
        Ok(1920)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::Quarter).ticks(ppq),
        Ok(960)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::Eighth).ticks(ppq),
        Ok(480)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::Sixteenth).ticks(ppq),
        Ok(240)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::ThirtySecond).ticks(ppq),
        Ok(120)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::SixtyFourth).ticks(ppq),
        Ok(60)
    );
    assert_eq!(
        NoteDivision::straight(NoteDenominator::OneTwentyEighth).ticks(ppq),
        Ok(30)
    );

    assert_eq!(
        NoteDivision::dotted(NoteDenominator::Quarter).ticks(ppq),
        Ok(1440)
    );
    assert_eq!(
        NoteDivision::dotted(NoteDenominator::Eighth).ticks(ppq),
        Ok(720)
    );
    assert_eq!(
        NoteDivision::dotted(NoteDenominator::OneTwentyEighth).ticks(ppq),
        Ok(45)
    );

    assert_eq!(
        NoteDivision::triplet(NoteDenominator::Quarter).ticks(ppq),
        Ok(640)
    );
    assert_eq!(
        NoteDivision::triplet(NoteDenominator::Eighth).ticks(ppq),
        Ok(320)
    );
    assert_eq!(
        NoteDivision::triplet(NoteDenominator::Sixteenth).ticks(ppq),
        Ok(160)
    );
    assert_eq!(
        NoteDivision::triplet(NoteDenominator::OneTwentyEighth).ticks(ppq),
        Ok(20)
    );

    let ladder = NoteDivision::standard_ladder();
    assert_eq!(ladder.len(), 24);
    assert_eq!(NoteDenominator::Whole.as_u32(), 1);
    assert_eq!(NoteDenominator::OneTwentyEighth.label(), "一百二十八分音符");
    assert_eq!(NoteModifier::Dotted.label(), "附点");
    assert_eq!(NoteModifier::Triplet.label(), "三连音");
    assert_eq!(NoteModifier::Straight.label(), "常规");
    assert!((NoteDivision::dotted(NoteDenominator::Quarter).beats_f64() - 1.5).abs() < 1e-9);
}

#[test]
fn absolute_and_relative_snap_modes() {
    let config = default_config();
    let abs_opts = SnapOptions {
        mode: SnapMode::Musical(NoteDivision::straight(NoteDenominator::Quarter)),
        anchor_mode: SnapAnchorMode::Absolute,
        rounding: SnapRounding::Nearest,
        strength: 1.0,
        boundary_policy: BoundaryPolicy::ClampDelta,
    };

    let abs_res = snap_tick(&config, &abs_opts, 137, 1100);
    assert_eq!(
        abs_res,
        Ok(SnapResult {
            target_tick: 960,
            delta_ticks: 823,
            snapped_grid_tick: 960,
            preserved_offset_ticks: 0,
            clamped: false,
        })
    );

    let floor_opts = SnapOptions {
        rounding: SnapRounding::Floor,
        ..abs_opts
    };
    assert_eq!(
        snap_tick(&config, &floor_opts, 0, 1919).map(|r| r.target_tick),
        Ok(960)
    );

    let ceil_opts = SnapOptions {
        rounding: SnapRounding::Ceil,
        ..abs_opts
    };
    assert_eq!(
        snap_tick(&config, &ceil_opts, 0, 961).map(|r| r.target_tick),
        Ok(1920)
    );

    let rel_opts = SnapOptions {
        anchor_mode: SnapAnchorMode::Relative,
        ..abs_opts
    };
    let rel_res = snap_tick(&config, &rel_opts, 137, 1120);
    assert_eq!(
        rel_res,
        Ok(SnapResult {
            target_tick: 1097,
            delta_ticks: 960,
            snapped_grid_tick: 960,
            preserved_offset_ticks: 137,
            clamped: false,
        })
    );

    let partial_opts = SnapOptions {
        strength: 0.5,
        ..abs_opts
    };
    assert_eq!(
        snap_tick(&config, &partial_opts, 0, 1160).map(|r| r.target_tick),
        Ok(1060)
    );

    let off_opts = SnapOptions {
        mode: SnapMode::Off,
        ..abs_opts
    };
    assert_eq!(
        snap_tick(&config, &off_opts, 10, 555).map(|r| r.target_tick),
        Ok(555)
    );
}

#[test]
fn multi_mode_bar_beat_timecode_frame_and_samples() {
    let config = default_config();
    let three_four = TimeSignature::new(3, 4);
    assert_eq!(
        config.grid_step_ticks(SnapMode::Bar(three_four)),
        Ok(Some(2880))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Beat(three_four)),
        Ok(Some(960))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::TimecodeMs(500)),
        Ok(Some(960))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Frame(FrameRate::FPS_24)),
        Ok(Some(80))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Frame(FrameRate::FPS_25)),
        Ok(Some(77))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Frame(FrameRate::FPS_30)),
        Ok(Some(64))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Frame(FrameRate::FPS_60)),
        Ok(Some(32))
    );
    assert_eq!(
        config.grid_step_ticks(SnapMode::Samples(24_000)),
        Ok(Some(960))
    );

    assert!(FrameRate::FPS_23_976.validate().is_ok());
    assert!(FrameRate::FPS_29_97_NDF.validate().is_ok());
    assert!(FrameRate::FPS_29_97_DF.validate().is_ok());
    assert!(FrameRate::FPS_50.validate().is_ok());
    assert!(FrameRate::FPS_59_94.validate().is_ok());

    let tc = ticks_to_timecode(&config, 1920, FrameRate::FPS_24);
    assert_eq!(tc, Ok(Timecode::new(0, 0, 1, 0)));
    assert_eq!(
        timecode_to_ticks(&config, Timecode::new(0, 0, 1, 0), FrameRate::FPS_24),
        Ok(1920)
    );
    assert_eq!(
        timecode_to_ticks(&config, Timecode::new(0, 61, 0, 0), FrameRate::FPS_24),
        Err(SnapGridError::InvalidTimecode)
    );
}

#[test]
fn selection_coordinated_snap_preserves_spacing_and_clamps_bounds() {
    let config = TimelineConfig {
        min_tick: 0,
        max_tick: 5000,
        ..default_config()
    };
    let events = [
        TimelineEvent::new(1, 200, 700),
        TimelineEvent::new(2, 1000, 1600),
    ];
    let clamp_opts = SnapOptions {
        mode: SnapMode::Musical(NoteDivision::straight(NoteDenominator::Quarter)),
        anchor_mode: SnapAnchorMode::Absolute,
        rounding: SnapRounding::Nearest,
        strength: 1.0,
        boundary_policy: BoundaryPolicy::ClampDelta,
    };

    let low = snap_selection(&config, &clamp_opts, &events, 1, 0);
    assert!(low.is_ok());
    if let Ok(res) = low {
        assert!(res.clamped);
        assert_eq!(res.applied_delta_ticks, -200);
        assert_eq!(res.events[0], TimelineEvent::new(1, 0, 500));
        assert_eq!(res.events[1], TimelineEvent::new(2, 800, 1400));
        assert_eq!(res.events[0].duration(), Ok(500));
    }

    let high = snap_selection(&config, &clamp_opts, &events, 0, 4800);
    assert!(high.is_ok());
    if let Ok(res) = high {
        assert!(res.clamped);
        assert_eq!(res.applied_delta_ticks, 3400);
        assert_eq!(res.events[0], TimelineEvent::new(1, 3600, 4100));
        assert_eq!(res.events[1], TimelineEvent::new(2, 4400, 5000));
    }

    let reject_opts = SnapOptions {
        boundary_policy: BoundaryPolicy::Reject,
        ..clamp_opts
    };
    assert_eq!(
        snap_selection(&config, &reject_opts, &events, 1, 0),
        Err(SnapGridError::EventOutOfBounds)
    );
}

#[test]
fn adaptive_grid_density_selects_readable_spacing() {
    let config = default_config();
    let ladder = NoteDivision::standard_ladder();

    let tight_zoom = ZoomDensityConfig {
        pixels_per_tick: 0.05,
        min_spacing_px: 16.0,
        max_spacing_px: 96.0,
    };
    let choice = select_adaptive_musical_grid(&config, &tight_zoom, &ladder);
    assert!(choice.is_ok());
    if let Ok(c) = choice {
        assert!(!c.used_fallback);
        assert!(c.spacing_px >= 16.0 && c.spacing_px <= 96.0);
    }

    let extreme_zoom_out = ZoomDensityConfig {
        pixels_per_tick: 0.001,
        min_spacing_px: 24.0,
        max_spacing_px: 80.0,
    };
    let fallback = select_adaptive_musical_grid(&config, &extreme_zoom_out, &ladder);
    assert!(fallback.is_ok());
    if let Ok(c) = fallback {
        assert!(c.used_fallback);
        assert_eq!(
            c.mode,
            SnapMode::Musical(NoteDivision::dotted(NoteDenominator::Whole))
        );
    }

    let tc_candidates = [10u64, 50, 100, 250, 500, 1000];
    let tc_zoom = ZoomDensityConfig {
        pixels_per_tick: 0.1,
        min_spacing_px: 40.0,
        max_spacing_px: 120.0,
    };
    let tc_choice = select_adaptive_timecode_grid(&config, &tc_zoom, &tc_candidates);
    assert!(tc_choice.is_ok());
    if let Ok(c) = tc_choice {
        assert!(!c.used_fallback);
        assert_eq!(c.mode, SnapMode::TimecodeMs(250));
    }
}

#[test]
fn error_paths_return_simplified_chinese_messages() {
    let bad_ppq = TimelineConfig {
        ppq: 0,
        ..default_config()
    };
    assert_eq!(bad_ppq.validate(), Err(SnapGridError::InvalidPpq));
    assert!(!SnapGridError::InvalidPpq.to_string().is_empty());

    let bad_sig = TimeSignature::new(4, 3);
    assert_eq!(bad_sig.validate(), Err(SnapGridError::InvalidTimeSignature));

    let bad_opts = SnapOptions {
        mode: SnapMode::Off,
        anchor_mode: SnapAnchorMode::Absolute,
        rounding: SnapRounding::Nearest,
        strength: 1.5,
        boundary_policy: BoundaryPolicy::Reject,
    };
    assert_eq!(bad_opts.validate(), Err(SnapGridError::InvalidSnapStrength));

    let config = default_config();
    assert_eq!(
        snap_selection(
            &config,
            &SnapOptions {
                strength: 1.0,
                ..bad_opts
            },
            &[],
            0,
            0
        ),
        Err(SnapGridError::InvalidSelection)
    );
    assert_eq!(
        snap_selection(
            &config,
            &SnapOptions {
                strength: 1.0,
                ..bad_opts
            },
            &[TimelineEvent::new(1, 0, 10)],
            2,
            0
        ),
        Err(SnapGridError::InvalidAnchorIndex)
    );
    assert_eq!(
        TimelineEvent::new(1, 100, 50).validate(),
        Err(SnapGridError::InvalidEventRange)
    );
    assert_eq!(
        ZoomDensityConfig {
            pixels_per_tick: 0.0,
            min_spacing_px: 10.0,
            max_spacing_px: 20.0,
        }
        .validate(),
        Err(SnapGridError::InvalidZoom)
    );
    assert_eq!(
        ZoomDensityConfig {
            pixels_per_tick: 1.0,
            min_spacing_px: 50.0,
            max_spacing_px: 20.0,
        }
        .validate(),
        Err(SnapGridError::InvalidDensityThreshold)
    );
}
