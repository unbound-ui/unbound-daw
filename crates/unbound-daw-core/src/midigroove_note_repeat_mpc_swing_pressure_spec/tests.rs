use super::*;

fn pad(channel: u8, note: u8) -> PadKey {
    PadKey { channel, note }
}

#[test]
fn canonical_accessors_match_expected_bounds() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(min_bpm_milli(), 20_000);
    assert_eq!(max_bpm_milli(), 400_000);
    assert_eq!(min_swing_permille(), 500);
    assert_eq!(max_swing_permille(), 750);
    assert_eq!(min_gate_permille(), 50);
    assert_eq!(max_gate_permille(), 1_000);
    assert!(max_tracked_pads() >= 32);
    assert!(max_repeat_events_per_block() >= 256);
    assert_eq!(snapshot_schema_version(), 1);
}

#[test]
fn repeat_rates_cover_quarter_to_sixty_fourth_triplet() {
    let all = RepeatRate::all();
    assert_eq!(all.len(), 12);
    assert_eq!(all[0], RepeatRate::Quarter);
    assert_eq!(all[11], RepeatRate::SixtyFourthTriplet);

    let expected_ticks = [
        (RepeatRate::Quarter, 960),
        (RepeatRate::QuarterTriplet, 640),
        (RepeatRate::Eighth, 480),
        (RepeatRate::EighthDotted, 720),
        (RepeatRate::EighthTriplet, 320),
        (RepeatRate::Sixteenth, 240),
        (RepeatRate::SixteenthDotted, 360),
        (RepeatRate::SixteenthTriplet, 160),
        (RepeatRate::ThirtySecond, 120),
        (RepeatRate::ThirtySecondTriplet, 80),
        (RepeatRate::SixtyFourth, 60),
        (RepeatRate::SixtyFourthTriplet, 40),
    ];

    for (rate, ticks) in expected_ticks {
        let got = rate.step_ticks(960);
        assert_eq!(got, Ok(ticks));
        let parsed = RepeatRate::from_short_code(rate.short_code());
        assert_eq!(parsed, Ok(rate));
        assert!(!rate.label_zh().is_empty());
    }
}

#[test]
fn repeat_rate_navigation_and_flags() {
    let mut r = RepeatRate::Quarter;
    let mut visited = 0usize;
    while r != RepeatRate::SixtyFourthTriplet {
        let next = r.next_faster();
        assert_ne!(next, r);
        assert_eq!(next.next_slower(), r);
        r = next;
        visited += 1;
    }
    assert_eq!(visited, 11);
    assert_eq!(
        RepeatRate::SixtyFourthTriplet.next_faster(),
        RepeatRate::SixtyFourthTriplet
    );
    assert_eq!(RepeatRate::Quarter.next_slower(), RepeatRate::Quarter);

    assert!(RepeatRate::SixteenthTriplet.is_triplet());
    assert!(RepeatRate::SixtyFourthTriplet.is_triplet());
    assert!(!RepeatRate::Sixteenth.is_triplet());
    assert!(RepeatRate::EighthDotted.is_dotted());
    assert!(RepeatRate::SixteenthDotted.is_dotted());
    assert!(RepeatRate::Sixteenth.supports_mpc_swing());
    assert!(!RepeatRate::SixteenthTriplet.supports_mpc_swing());
    assert!(RepeatRate::from_short_code("1/128").is_err());
}

#[test]
fn time_signature_and_tick_sample_round_trip() {
    let ts44 = TimeSignatureSpec::new(4, 4);
    assert!(ts44.is_ok());
    let ts = ts44.as_ref().ok().copied().unwrap_or_default();
    assert_eq!(ts.ticks_per_beat(960), Ok(960));
    assert_eq!(ts.ticks_per_bar(960), Ok(3_840));

    let ts68 = TimeSignatureSpec::new(6, 8);
    assert!(ts68.is_ok());
    let t68 = ts68.as_ref().ok().copied().unwrap_or_default();
    assert_eq!(t68.ticks_per_beat(960), Ok(480));
    assert_eq!(t68.ticks_per_bar(960), Ok(2_880));

    assert!(TimeSignatureSpec::new(0, 4).is_err());
    assert!(TimeSignatureSpec::new(4, 3).is_err());

    let conv = TickSampleConverter::new(960, 120_000, 48_000);
    assert!(conv.is_ok());
    let c = match conv {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(c.ticks_to_samples(960), Ok(24_000));
    assert_eq!(c.samples_to_ticks(24_000), Ok(960));
    assert_eq!(c.step_duration_micros(RepeatRate::Sixteenth), Ok(125_000));
    assert_eq!(
        c.repeats_per_minute_milli(RepeatRate::Sixteenth),
        Ok(480_000)
    );

    for tick in [0_u64, 40, 60, 120, 240, 480, 960, 3_840, 15_360] {
        let s = c.ticks_to_samples(tick);
        assert!(s.is_ok());
        let rt = c.samples_to_ticks(s.unwrap_or_default());
        assert!(rt.is_ok());
        let diff = tick.abs_diff(rt.unwrap_or_default());
        assert!(diff <= 1);
    }
}

#[test]
fn mpc_swing_grid_offsets_and_presets() {
    for preset in SwingGridPreset::all() {
        let spec = MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, preset);
        assert!(spec.is_ok());
        assert!(!preset.label_zh().is_empty());
    }

    let straight =
        MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, SwingGridPreset::Straight50);
    assert!(straight.is_ok());
    let s50 = straight.unwrap_or_default();
    assert_eq!(s50.swing_offset_ticks(0), Ok(0));
    assert_eq!(s50.swing_offset_ticks(1), Ok(0));
    assert_eq!(s50.resolve_step_tick(1), Ok(240));

    let s60 = MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, SwingGridPreset::Mpc60)
        .unwrap_or_default();
    assert_eq!(s60.swing_offset_ticks(0), Ok(0));
    assert_eq!(s60.swing_offset_ticks(1), Ok(48));
    assert_eq!(s60.resolve_step_tick(1), Ok(288));

    let s75 = MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, SwingGridPreset::MaxSwing75)
        .unwrap_or_default();
    assert_eq!(s75.swing_offset_ticks(1), Ok(120));
    assert_eq!(s75.resolve_step_tick(1), Ok(360));

    let triplet =
        MpcSwingGridSpec::from_preset(RepeatRate::SixteenthTriplet, SwingGridPreset::MaxSwing75)
            .unwrap_or_default();
    assert_eq!(triplet.swing_offset_ticks(1), Ok(0));

    let half_strength = MpcSwingGridSpec {
        strength_permille: 500,
        ..s75
    };
    assert_eq!(half_strength.swing_offset_ticks(1), Ok(60));
}

#[test]
fn mpc_swing_bar_grid_quantize_and_detection() {
    let spec = MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, SwingGridPreset::Mpc60)
        .unwrap_or_default();
    let grid = spec.generate_bar_grid(0, TimeSignatureSpec::default());
    assert!(grid.is_ok());
    let points = grid.unwrap_or_default();
    assert_eq!(points.len(), 16);
    assert_eq!(points[0].swung_tick, 0);
    assert_eq!(points[1].swung_tick, 288);
    assert_eq!(points[1].offset_ticks, 48);
    assert!(points[1].is_odd_step);

    let q_full = spec.quantize_tick_to_grid(275, 1_000);
    assert_eq!(q_full, Ok(288));
    let q_zero = spec.quantize_tick_to_grid(275, 0);
    assert_eq!(q_zero, Ok(275));

    let detected = detect_effective_swing_permille(0, 288, 480);
    assert_eq!(detected, Ok(600));
    assert!(detect_effective_swing_permille(100, 100, 480).is_err());
    assert!(detect_effective_swing_permille(0, 500, 480).is_err());
}

#[test]
fn invalid_swing_and_gate_bounds_return_chinese_errors() {
    let bad_swing = MpcSwingGridSpec {
        swing_permille: 499,
        ..MpcSwingGridSpec::default()
    };
    let err_msg = match bad_swing.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_msg.contains("摇摆"));

    let bad_swing_hi = MpcSwingGridSpec {
        swing_permille: 751,
        ..MpcSwingGridSpec::default()
    };
    assert!(bad_swing_hi.validate().is_err());

    let bad_gate = GateModeSpec {
        gate_permille: 10,
        ..GateModeSpec::default()
    };
    let gate_err = match bad_gate.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(gate_err.contains("门限"));
}

#[test]
fn aftertouch_sources_curves_and_deadzone() {
    let spec_ch = PressureMappingSpec {
        source_mode: AftertouchSourceMode::ChannelOnly,
        ..PressureMappingSpec::default()
    };
    assert_eq!(spec_ch.combine_sources(90, 20), 90);

    let spec_po = PressureMappingSpec {
        source_mode: AftertouchSourceMode::PolyphonicOnly,
        ..PressureMappingSpec::default()
    };
    assert_eq!(spec_po.combine_sources(90, 20), 20);

    let spec_max = PressureMappingSpec {
        source_mode: AftertouchSourceMode::HybridMax,
        ..PressureMappingSpec::default()
    };
    assert_eq!(spec_max.combine_sources(90, 110), 110);

    let spec_blend = PressureMappingSpec {
        source_mode: AftertouchSourceMode::HybridBlend {
            poly_weight_permille: 750,
        },
        ..PressureMappingSpec::default()
    };
    assert_eq!(spec_blend.combine_sources(40, 120), 100);

    let spec_dz = PressureMappingSpec {
        deadzone_low: 10,
        deadzone_high: 110,
        ..PressureMappingSpec::default()
    };
    assert_eq!(spec_dz.normalize_raw_pressure(5), 0);
    assert_eq!(spec_dz.normalize_raw_pressure(60), 500);
    assert_eq!(spec_dz.normalize_raw_pressure(120), 1_000);

    assert_eq!(PressureCurve::Linear.apply_permille(500), 500);
    assert_eq!(PressureCurve::InvertedLinear.apply_permille(250), 750);
    assert_eq!(PressureCurve::SCurve.apply_permille(0), 0);
    assert_eq!(PressureCurve::SCurve.apply_permille(500), 500);
    assert_eq!(PressureCurve::SCurve.apply_permille(1_000), 1_000);
    assert_eq!(
        PressureCurve::HardStep { threshold: 64 }.apply_permille(400),
        0
    );
    assert_eq!(
        PressureCurve::HardStep { threshold: 64 }.apply_permille(600),
        1_000
    );
    assert!(PressureCurve::Logarithmic.apply_permille(500) > 500);
    assert!(
        PressureCurve::Exponential {
            curvature_milli: 2_000
        }
        .apply_permille(500)
            < 500
    );
}

#[test]
fn pressure_tracker_slew_and_peak_hold() {
    let mut tracker = PressureTrackerState::default();
    let k = pad(0, 36);
    let spec = PressureMappingSpec {
        source_mode: AftertouchSourceMode::PolyphonicOnly,
        slew_attack_permille: 500,
        slew_release_permille: 500,
        peak_hold_steps: 2,
        ..PressureMappingSpec::default()
    };

    assert!(tracker.set_poly_pressure(k, 127).is_ok());
    let (_, s1) = tracker.step_smoothed_permille(k, &spec);
    assert_eq!(s1, 1_000);

    assert!(tracker.set_poly_pressure(k, 0).is_ok());
    let (_, s2) = tracker.step_smoothed_permille(k, &spec);
    assert_eq!(s2, 1_000);
    let (_, s3) = tracker.step_smoothed_permille(k, &spec);
    assert_eq!(s3, 1_000);
    let (_, s4) = tracker.step_smoothed_permille(k, &spec);
    assert_eq!(s4, 500);
}

#[test]
fn humanize_is_deterministic_and_bounded() {
    let spec = HumanizeSpec {
        enabled: true,
        seed: 42,
        timing_jitter_ticks: 18,
        velocity_jitter: 12,
        gate_jitter_permille: 80,
    };
    assert!(spec.validate().is_ok());
    let k = pad(1, 38);
    let a = spec.sample_offsets(k, 5);
    let b = spec.sample_offsets(k, 5);
    assert_eq!(a, b);
    assert!((-18..=18).contains(&a.0));
    assert!((-12..=12).contains(&a.1));
    assert!((-80..=80).contains(&a.2));

    let off = HumanizeSpec {
        enabled: false,
        ..spec
    };
    assert_eq!(off.sample_offsets(k, 5), (0, 0, 0));
}

#[test]
fn engine_momentary_and_swing_velocity_mapping() {
    let cfg = NoteRepeatEngineConfig {
        active_rate: RepeatRate::Sixteenth,
        swing_spec: MpcSwingGridSpec::from_preset(RepeatRate::Sixteenth, SwingGridPreset::Mpc60)
            .unwrap_or_default(),
        pressure_spec: PressureMappingSpec {
            source_mode: AftertouchSourceMode::PolyphonicOnly,
            base_velocity_weight_permille: 0,
            pressure_weight_permille: 1_000,
            min_velocity: 20,
            max_velocity: 120,
            ..PressureMappingSpec::default()
        },
        gate_spec: GateModeSpec {
            gate_permille: 500,
            ..GateModeSpec::default()
        },
        trigger_mode: RepeatTriggerMode::Momentary,
        ..NoteRepeatEngineConfig::default()
    };

    let mut engine = match NoteRepeatEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let k = pad(0, 42);
    assert!(engine.pad_on(k, 80, 0).is_ok());
    assert!(engine.set_poly_pressure(k, 127).is_ok());

    let block = engine.process_tick_window(0, 960);
    assert!(block.is_ok());
    let res = match block {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(audit_block_monotonicity(&res.events));

    let note_ons: Vec<&RepeatNoteEvent> = res
        .events
        .iter()
        .filter(|e| e.kind == RepeatNoteEventKind::NoteOn)
        .collect();
    assert_eq!(note_ons.len(), 4);
    assert_eq!(note_ons[0].tick, 0);
    assert_eq!(note_ons[1].tick, 288);
    assert_eq!(note_ons[1].swing_offset_ticks, 48);
    assert_eq!(note_ons[2].tick, 480);
    assert_eq!(note_ons[3].tick, 768);
    assert_eq!(note_ons[0].velocity, 120);
    assert_eq!(note_ons[0].gate_duration_ticks, 120);

    assert!(engine.pad_off(k, 960).is_ok());
    assert!(engine.active_pad_keys().is_empty());
}

#[test]
fn engine_latch_toggle_and_timed_burst_modes() {
    let mut cfg = NoteRepeatEngineConfig::default();
    cfg.trigger_mode = RepeatTriggerMode::Latch;
    let mut engine = match NoteRepeatEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let k = pad(0, 36);
    assert!(engine.pad_on(k, 100, 0).is_ok());
    assert_eq!(engine.pad_off(k, 100), Ok(None));
    assert!(engine.active_pad_keys().contains(&k));

    let rel = engine.release_all_latched(240);
    assert!(rel.is_ok());
    assert!(engine.active_pad_keys().is_empty());

    assert!(
        engine
            .set_trigger_mode(RepeatTriggerMode::TimedBurst { max_repeats: 3 })
            .is_ok()
    );
    assert!(engine.pad_on(k, 90, 0).is_ok());
    let b = engine.process_tick_window(0, 2_000);
    assert!(b.is_ok());
    let ons = b
        .map(|r| {
            r.events
                .into_iter()
                .filter(|e| e.kind == RepeatNoteEventKind::NoteOn)
                .count()
        })
        .unwrap_or(0);
    assert_eq!(ons, 3);
    assert!(engine.active_pad_keys().is_empty());
}

#[test]
fn engine_realtime_rate_switch_and_choke_group() {
    let mut engine = match NoteRepeatEngine::new(NoteRepeatEngineConfig::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let open_hat = pad(0, 46);
    let closed_hat = pad(0, 42);
    assert!(engine.set_choke_group(open_hat, 1).is_ok());
    assert!(engine.set_choke_group(closed_hat, 1).is_ok());
    assert!(engine.pad_on(open_hat, 100, 0).is_ok());

    let p = engine.request_rate_switch(
        RepeatRate::ThirtySecond,
        RateSwitchTimingMode::NextBeatBoundary,
        100,
    );
    assert!(p.is_ok());
    assert_eq!(p.map(|v| v.effective_tick), Ok(960));

    let b = engine.process_tick_window(0, 1_440);
    assert!(b.is_ok());
    let res = match b {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(res.rate_switches_applied, 1);
    assert_eq!(res.active_rate_at_end, RepeatRate::ThirtySecond);
    assert_eq!(engine.rate_history().len(), 1);
    assert!(audit_block_monotonicity(&res.events));

    let choke_events = engine.pad_on(closed_hat, 110, 1_440);
    assert!(choke_events.is_ok());
    assert!(
        engine
            .pad_state(open_hat)
            .map(|s| !s.active)
            .unwrap_or(false)
    );
    assert!(
        engine
            .pad_state(closed_hat)
            .map(|s| s.active)
            .unwrap_or(false)
    );
}

#[test]
fn snapshot_restore_presets_and_diagnostics() {
    for preset in NoteRepeatPresetId::all() {
        let cfg = preset.build_config();
        assert!(cfg.is_ok());
        assert_eq!(NoteRepeatPresetId::from_code(preset.code()), Ok(preset));
        assert!(!preset.label_zh().is_empty());
    }

    let cfg = NoteRepeatPresetId::ClassicBoomBap
        .build_config()
        .unwrap_or_default();
    let mut engine = match NoteRepeatEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let k = pad(0, 38);
    assert!(engine.pad_on(k, 96, 0).is_ok());
    let _ = engine.process_tick_window(0, 960);

    let snap = engine.capture_snapshot();
    let mut restored = match NoteRepeatEngine::new(NoteRepeatEngineConfig::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(restored.restore_snapshot(snap.clone()).is_ok());
    assert_eq!(restored.active_rate(), RepeatRate::Sixteenth);
    assert_eq!(restored.diagnostics().swing_permille, 600);

    let mut bad_snap = snap;
    bad_snap.schema_version = 99;
    assert!(restored.restore_snapshot(bad_snap).is_err());

    let summary = export_diagnostics_summary_zh(&restored.diagnostics());
    assert!(summary.contains("速率:"));
    assert!(summary.contains("摇摆: 60.0%"));
    assert!(summary.contains("门限: 72.0%"));

    let table = build_rate_comparison_table(960, 120_000, 48_000);
    assert!(table.is_ok());
    assert_eq!(table.map(|t| t.len()), Ok(12));
}
