use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(format!("预期成功但返回错误：{}", e)),
    }
}

fn default_latency_profile() -> HardwareLatencyProfile {
    HardwareLatencyProfile {
        adc_samples: 64,
        dac_samples: 64,
        safety_offset_samples: 32,
        resampler_lookahead_samples: 32,
        time_stretch_latency_samples: 1024,
    }
}

fn default_clock_config(policy: BeatLockTimebasePolicy) -> TimebaseClockConfig {
    TimebaseClockConfig {
        sample_rate_hz: 48_000,
        nominal_bpm: 120.0,
        ppq: 960,
        policy,
    }
}

#[test]
fn test_limits_and_unity_invariants() {
    let lim = varispeed_limits();
    assert!((lim.min_speed_ratio - 0.25).abs() < 1e-12);
    assert!((lim.max_speed_ratio - 4.0).abs() < 1e-12);
    assert!((lim.min_semitones + 24.0).abs() < 1e-12);
    assert!((lim.max_semitones - 24.0).abs() < 1e-12);
    assert_eq!(lim.q32_unit, 1_u64 << 32);

    let unity = CanonicalVarispeed::unity();
    assert!(unity.is_unity(1e-12));
    assert_eq!(unity.micro_cents_quantized, 0);
    assert_eq!(unity.speed_ppm_quantized, 1_000_000);
    assert_eq!(VarispeedUnit::Semitones.label_zh(), "半音偏移");
    assert_eq!(VarispeedUnit::Cents.label_zh(), "音分偏移");
    assert_eq!(VarispeedUnit::PercentDelta.label_zh(), "百分比变速增量");
    assert_eq!(VarispeedUnit::SpeedRatio.label_zh(), "速度倍率");
}

#[test]
fn test_lossless_representation_conversions_and_roundtrip() -> Result<(), String> {
    let tolerance = ConversionToleranceSpec::strict_default();
    let samples = [
        VarispeedRepresentation::Semitones(-24.0),
        VarispeedRepresentation::Semitones(-12.0),
        VarispeedRepresentation::Semitones(-7.0),
        VarispeedRepresentation::Semitones(0.0),
        VarispeedRepresentation::Semitones(5.5),
        VarispeedRepresentation::Semitones(12.0),
        VarispeedRepresentation::Semitones(24.0),
        VarispeedRepresentation::Cents(-1250.25),
        VarispeedRepresentation::Cents(33.333),
        VarispeedRepresentation::PercentDelta(-50.0),
        VarispeedRepresentation::PercentDelta(-6.0),
        VarispeedRepresentation::PercentDelta(6.0),
        VarispeedRepresentation::PercentDelta(100.0),
        VarispeedRepresentation::SpeedRatio(0.75),
        VarispeedRepresentation::SpeedRatio(1.25),
    ];

    for rep in samples {
        let report = must_ok(audit_lossless_roundtrip(rep, tolerance))?;
        assert!(report.passed);
        assert_eq!(report.source_unit, rep.unit());
        assert!(report.via_semitones_cent_error <= tolerance.max_cent_error);
        assert!(report.via_cents_ratio_error <= tolerance.max_ratio_error);
        assert!(report.via_percent_ratio_error <= tolerance.max_ratio_error);
        assert!(report.via_percent_delta_error <= tolerance.max_percent_error);
    }

    let up_octave = must_ok(CanonicalVarispeed::from_semitones(12.0))?;
    assert!((up_octave.speed_ratio - 2.0).abs() < 1e-12);
    assert!((up_octave.percent_delta - 100.0).abs() < 1e-10);
    assert_eq!(up_octave.micro_cents_quantized, 1_200_000);
    assert_eq!(up_octave.speed_ppm_quantized, 2_000_000);

    let down_octave = must_ok(up_octave.inverse())?;
    assert!((down_octave.speed_ratio - 0.5).abs() < 1e-12);
    assert!((down_octave.semitones + 12.0).abs() < 1e-12);
    assert!((down_octave.percent_delta + 50.0).abs() < 1e-10);

    let composed = must_ok(up_octave.compose(&down_octave))?;
    assert!(composed.is_unity(1e-12));

    let rep_back = up_octave.to_representation(VarispeedUnit::PercentDelta);
    assert_eq!(rep_back.unit(), VarispeedUnit::PercentDelta);
    Ok(())
}

#[test]
fn test_classic_tape_presets() -> Result<(), String> {
    let presets = [
        ClassicTapePreset::NominalUnity,
        ClassicTapePreset::HalfSpeedOctaveDown,
        ClassicTapePreset::DoubleSpeedOctaveUp,
        ClassicTapePreset::ReelToReelMinusSixPercent,
        ClassicTapePreset::ReelToReelPlusSixPercent,
        ClassicTapePreset::PalFilmSpeedup,
        ClassicTapePreset::NtscPullDown,
        ClassicTapePreset::NtscPullUp,
    ];

    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        let canonical = must_ok(preset.to_canonical())?;
        let step = must_ok(canonical.step_q32())?;
        assert!(step > 0);
    }

    let pal = must_ok(ClassicTapePreset::PalFilmSpeedup.to_canonical())?;
    assert!((pal.speed_ratio - (25.0 / 24.0)).abs() < 1e-12);
    assert!((pal.cents - 70.67242686428305).abs() < 1e-6);

    let ntsc_down = must_ok(ClassicTapePreset::NtscPullDown.to_canonical())?;
    let ntsc_up = must_ok(ClassicTapePreset::NtscPullUp.to_canonical())?;
    let round = must_ok(ntsc_down.compose(&ntsc_up))?;
    assert!(round.is_unity(1e-12));
    Ok(())
}

#[test]
fn test_mode_matrix_guard_and_domains() -> Result<(), String> {
    let vs = must_ok(CanonicalVarispeed::from_semitones(-2.0))?;
    let strict_cfg = ModeMatrixConfig {
        varispeed: vs,
        independent_detune_cents: 150.0,
        resampler_quality: ResamplerQualityTier::MasteringSinc64,
        stretch_algorithm: TimeStretchAlgorithmClass::HybridElasticPro,
        formant_policy: FormantPreservationPolicy::FollowTapePhysics,
        strict_raw_tape_guard: true,
    };

    let matrix = must_ok(VarispeedModeMatrix::build(&strict_cfg))?;
    assert_eq!(matrix.rejected_count(), 2);
    assert_eq!(matrix.cell_count(), 33);
    assert!(matrix.is_rejected(
        VarispeedMode::SpeedOnlyTimeStretch,
        TrackDomain::AudioTapeRaw
    ));
    assert!(matrix.is_rejected(
        VarispeedMode::PitchLockedDetuneOverride,
        TrackDomain::AudioTapeRaw
    ));

    let elastic_speed = match matrix.get(
        VarispeedMode::SpeedOnlyTimeStretch,
        TrackDomain::AudioElastic,
    ) {
        Some(c) => c,
        None => return Err("缺少弹性音频纯变速矩阵单元".to_string()),
    };
    assert!(elastic_speed.uses_time_stretch);
    assert!(!elastic_speed.uses_tape_resampler);
    assert!(elastic_speed.effective_pitch_cents.abs() < 1e-12);
    assert_eq!(elastic_speed.algorithmic_latency_samples, 1024);

    let elastic_tape = match matrix.get(
        VarispeedMode::TapeLinkedPitchSpeed,
        TrackDomain::AudioElastic,
    ) {
        Some(c) => c,
        None => return Err("缺少弹性音频磁带联动矩阵单元".to_string()),
    };
    assert!(!elastic_tape.uses_time_stretch);
    assert!(elastic_tape.uses_tape_resampler);
    assert!((elastic_tape.effective_pitch_cents + 200.0).abs() < 1e-9);
    assert!((elastic_tape.formant_shift_cents + 200.0).abs() < 1e-9);
    assert_eq!(elastic_tape.algorithmic_latency_samples, 32);

    let midi_follow = match matrix.get(
        VarispeedMode::TapeLinkedMidiFollow,
        TrackDomain::MidiInstrument,
    ) {
        Some(c) => c,
        None => return Err("缺少 MIDI 联动矩阵单元".to_string()),
    };
    assert!((midi_follow.midi_pitch_bend_cents + 200.0).abs() < 1e-9);

    let tc_ref = match matrix.get(
        VarispeedMode::TapeLinkedPitchSpeed,
        TrackDomain::TimecodeReference,
    ) {
        Some(c) => c,
        None => return Err("缺少时间码参考轨矩阵单元".to_string()),
    };
    assert!((tc_ref.effective_speed_ratio - 1.0).abs() < 1e-12);

    assert_eq!(
        matrix.max_latency_for_mode(VarispeedMode::TapeLinkedPitchSpeed),
        32
    );
    assert_eq!(
        matrix.max_latency_for_mode(VarispeedMode::SpeedOnlyTimeStretch),
        1024
    );
    let live_domains =
        matrix.live_record_compatible_domains(VarispeedMode::PitchLockedDetuneOverride);
    assert!(!live_domains.contains(&TrackDomain::AudioElastic));
    assert!(live_domains.contains(&TrackDomain::MidiInstrument));

    let relaxed_cfg = ModeMatrixConfig {
        strict_raw_tape_guard: false,
        formant_policy: FormantPreservationPolicy::PreserveOriginalFormant,
        stretch_algorithm: TimeStretchAlgorithmClass::None,
        ..strict_cfg
    };
    let relaxed_matrix = must_ok(VarispeedModeMatrix::build(&relaxed_cfg))?;
    assert_eq!(relaxed_matrix.rejected_count(), 0);
    assert_eq!(relaxed_matrix.cell_count(), 35);
    let formant_preserved = match relaxed_matrix.get(
        VarispeedMode::TapeLinkedPitchSpeed,
        TrackDomain::AudioElastic,
    ) {
        Some(c) => c,
        None => return Err("缺少共振峰保留矩阵单元".to_string()),
    };
    assert!(formant_preserved.formant_shift_cents.abs() < 1e-12);
    Ok(())
}

#[test]
fn test_master_clock_long_run_precision_and_policies() -> Result<(), String> {
    let vs = must_ok(CanonicalVarispeed::from_percent_delta(6.0))?;
    let cfg = default_clock_config(BeatLockTimebasePolicy::LockToNominalGrid);
    let mut clock = must_ok(MasterClockAccumulator::new(cfg))?;

    for _ in 0..1000 {
        let snap = must_ok(clock.advance_block(480, &vs))?;
        assert!((snap.effective_bpm - 127.2).abs() < 1e-9);
    }

    assert_eq!(clock.host_sample_pos, 480_000);
    let target_tape = 480_000.0 * 1.06;
    assert!((clock.tape_position.as_f64() - target_tape).abs() < 1e-3);

    let target_ticks = must_ok(musical_ticks_for_host_frames(480_000, &cfg, &vs))?;
    assert!((clock.musical_tick_position.as_f64() - target_ticks).abs() < 1e-3);

    let wall_cfg = default_clock_config(BeatLockTimebasePolicy::LockToWallClockSeconds);
    let mut wall_clock = must_ok(MasterClockAccumulator::new(wall_cfg))?;
    let wall_snap = must_ok(wall_clock.advance_block(48_000, &vs))?;
    assert!((wall_snap.effective_bpm - 120.0).abs() < 1e-9);
    assert!((wall_snap.musical_tick_position.as_f64() - 1920.0).abs() < 1e-4);

    let hybrid_cfg = default_clock_config(BeatLockTimebasePolicy::HybridCueAnchor {
        anchor_interval_ticks: 960,
    });
    let mut hybrid_clock = must_ok(MasterClockAccumulator::new(hybrid_cfg))?;
    let hybrid_snap = must_ok(hybrid_clock.advance_block(48_000, &vs))?;
    assert!(hybrid_snap.anchor_relock_events >= 2);
    assert!(hybrid_clock.anchor_relock_count >= 2);
    assert!(hybrid_snap.anchor_drift_residual_ticks.abs() < 1e-3);
    Ok(())
}

#[test]
fn test_varispeed_ramp_integration_and_beat_grid_projection() -> Result<(), String> {
    let start = must_ok(CanonicalVarispeed::from_semitones(-12.0))?;
    let end = must_ok(CanonicalVarispeed::from_semitones(12.0))?;
    let cfg = default_clock_config(BeatLockTimebasePolicy::LockToNominalGrid);

    for curve in [
        VarispeedRampCurve::StepHold,
        VarispeedRampCurve::LinearSpeedRatio,
        VarispeedRampCurve::LinearSemitone,
    ] {
        let mut clock = must_ok(MasterClockAccumulator::new(cfg))?;
        let segment = VarispeedRampSegment {
            start,
            end,
            host_frames: 48_000,
            substeps: 480,
            curve,
        };
        let report = must_ok(clock.advance_ramp(&segment))?;
        assert_eq!(report.host_frames, 48_000);
        assert!(report.accumulated_tape_delta > 0.0);
        assert!(report.integration_error_samples < 0.05);
        assert!(report.accumulated_tick_delta > 0.0);
    }

    let half_speed = must_ok(CanonicalVarispeed::from_speed_ratio(0.5))?;
    let grid = must_ok(project_beat_grid_to_host_samples(
        0,
        960,
        5,
        &cfg,
        &half_speed,
    ))?;
    assert_eq!(grid.len(), 5);
    assert_eq!(grid[0].musical_tick, 0);
    assert!((grid[1].tape_sample - 24_000.0).abs() < 1e-6);
    assert!((grid[1].host_sample - 48_000.0).abs() < 1e-6);
    assert!((grid[1].wall_clock_seconds - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_record_playback_compensation_and_session_ledger() -> Result<(), String> {
    let half_speed = must_ok(CanonicalVarispeed::from_speed_ratio(0.5))?;
    let unity = CanonicalVarispeed::unity();
    let profile = default_latency_profile();

    let tape_take = RecordedTakeDescriptor {
        take_id: 101,
        sample_rate_hz: 48_000,
        host_punch_in_sample: 10_000,
        tape_punch_in: must_ok(FixedPointPosition::from_f64(5_000.0))?,
        captured_host_frames: 96_000,
        capture_mode: VarispeedMode::TapeLinkedPitchSpeed,
        capture_varispeed: half_speed,
        monitoring_mode: MonitoringPathMode::SoftwareTapeResampled,
        latency_profile: profile,
        requested_crossfade_samples: 128,
    };

    let plan_unity = must_ok(compute_record_playback_alignment(
        &tape_take,
        VarispeedMode::TapeLinkedPitchSpeed,
        &unity,
    ))?;
    assert_eq!(plan_unity.host_roundtrip_latency_samples, 192);
    assert!((plan_unity.tape_domain_latency_offset_samples - 96.0).abs() < 1e-9);
    assert!((plan_unity.aligned_timeline_start.as_f64() - 4_904.0).abs() < 1e-6);
    assert!((plan_unity.aligned_timeline_span_samples - 48_000.0).abs() < 1e-6);
    assert!((plan_unity.playback_resample_ratio - 2.0).abs() < 1e-12);
    assert!((plan_unity.playback_pitch_delta_cents - 1200.0).abs() < 1e-9);
    assert!(!plan_unity.requires_time_stretch_restore);
    assert_eq!(plan_unity.verdict, AlignmentVerdict::RequiresResampleRender);
    assert!(!plan_unity.verdict.label_zh().is_empty());

    let stretch_take = RecordedTakeDescriptor {
        take_id: 102,
        capture_mode: VarispeedMode::SpeedOnlyTimeStretch,
        monitoring_mode: MonitoringPathMode::SoftwarePitchPreserved,
        ..tape_take.clone()
    };
    let stretch_plan = must_ok(compute_record_playback_alignment(
        &stretch_take,
        VarispeedMode::SpeedOnlyTimeStretch,
        &unity,
    ))?;
    assert_eq!(stretch_plan.host_roundtrip_latency_samples, 1184);
    assert!(stretch_plan.playback_pitch_delta_cents.abs() < 1e-9);
    assert!(stretch_plan.requires_time_stretch_restore);

    let unity_take = RecordedTakeDescriptor {
        take_id: 103,
        host_punch_in_sample: 2_000,
        tape_punch_in: must_ok(FixedPointPosition::from_f64(2_000.0))?,
        captured_host_frames: 48_000,
        capture_mode: VarispeedMode::Bypass,
        capture_varispeed: unity,
        monitoring_mode: MonitoringPathMode::DirectHardwareZeroLatency,
        latency_profile: profile,
        requested_crossfade_samples: 64,
        sample_rate_hz: 48_000,
    };
    let exact_plan = must_ok(compute_record_playback_alignment(
        &unity_take,
        VarispeedMode::Bypass,
        &unity,
    ))?;
    assert_eq!(exact_plan.verdict, AlignmentVerdict::ExactAligned);

    let mut ledger = VarispeedSessionLedger::default();
    must_ok(ledger.register_take(tape_take))?;
    must_ok(ledger.register_take(stretch_take))?;
    must_ok(ledger.register_take(unity_take))?;
    assert_eq!(ledger.take_count(), 3);
    assert!(ledger.get_take(101).is_some());

    let summary = must_ok(ledger.summarize_alignment(VarispeedMode::TapeLinkedPitchSpeed, &unity))?;
    assert_eq!(summary.total_takes, 3);
    assert_eq!(summary.exact_aligned_count, 1);
    assert_eq!(summary.resample_render_required_count, 2);
    assert_eq!(summary.out_of_tolerance_count, 0);
    assert!((summary.max_abs_pitch_delta_cents - 1200.0).abs() < 1e-9);
    assert!(summary.earliest_timeline_start.is_some());

    let matrix_cfg = ModeMatrixConfig {
        varispeed: unity,
        independent_detune_cents: 0.0,
        resampler_quality: ResamplerQualityTier::BalancedHermite,
        stretch_algorithm: TimeStretchAlgorithmClass::WsolaTransient,
        formant_policy: FormantPreservationPolicy::FollowTapePhysics,
        strict_raw_tape_guard: true,
    };
    let clock_cfg = default_clock_config(BeatLockTimebasePolicy::LockToNominalGrid);
    let compliance = must_ok(evaluate_session_compliance(
        VarispeedRepresentation::SpeedRatio(1.0),
        VarispeedMode::TapeLinkedPitchSpeed,
        &matrix_cfg,
        &clock_cfg,
        &ledger,
    ))?;
    assert!(compliance.roundtrip_passed);
    assert_eq!(compliance.aligned_takes, 3);
    assert_eq!(compliance.out_of_tolerance_takes, 0);

    let removed = must_ok(ledger.remove_take(102))?;
    assert_eq!(removed.take_id, 102);
    assert_eq!(ledger.take_count(), 2);
    Ok(())
}

#[test]
fn test_error_branches_and_chinese_messages() {
    let err_nan = CanonicalVarispeed::from_speed_ratio(f64::NAN);
    assert!(matches!(
        err_nan,
        Err(VarispeedSpecError::NonFiniteValue(_))
    ));
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("非有限数值"));
    }

    let err_ratio = CanonicalVarispeed::from_speed_ratio(5.0);
    assert!(matches!(
        err_ratio,
        Err(VarispeedSpecError::OutOfRange {
            unit: VarispeedUnit::SpeedRatio,
            ..
        })
    ));
    if let Err(e) = err_ratio {
        assert!(e.to_string().contains("速度倍率"));
    }

    assert!(matches!(
        CanonicalVarispeed::from_semitones(30.0),
        Err(VarispeedSpecError::OutOfRange {
            unit: VarispeedUnit::Semitones,
            ..
        })
    ));
    assert!(matches!(
        CanonicalVarispeed::from_cents(-3000.0),
        Err(VarispeedSpecError::OutOfRange {
            unit: VarispeedUnit::Cents,
            ..
        })
    ));
    assert!(matches!(
        CanonicalVarispeed::from_percent_delta(-90.0),
        Err(VarispeedSpecError::OutOfRange {
            unit: VarispeedUnit::PercentDelta,
            ..
        })
    ));

    let bad_clock = TimebaseClockConfig {
        sample_rate_hz: 4000,
        nominal_bpm: 120.0,
        ppq: 960,
        policy: BeatLockTimebasePolicy::LockToNominalGrid,
    };
    assert!(matches!(
        MasterClockAccumulator::new(bad_clock),
        Err(VarispeedSpecError::InvalidSampleRate(4000))
    ));

    let bad_bpm = TimebaseClockConfig {
        sample_rate_hz: 48_000,
        nominal_bpm: 5.0,
        ppq: 960,
        policy: BeatLockTimebasePolicy::LockToNominalGrid,
    };
    assert!(matches!(
        MasterClockAccumulator::new(bad_bpm),
        Err(VarispeedSpecError::InvalidNominalBpm(_))
    ));

    let bad_ppq = TimebaseClockConfig {
        sample_rate_hz: 48_000,
        nominal_bpm: 120.0,
        ppq: 8,
        policy: BeatLockTimebasePolicy::LockToNominalGrid,
    };
    assert!(matches!(
        MasterClockAccumulator::new(bad_ppq),
        Err(VarispeedSpecError::InvalidPpq(8))
    ));

    let bad_anchor = TimebaseClockConfig {
        sample_rate_hz: 48_000,
        nominal_bpm: 120.0,
        ppq: 960,
        policy: BeatLockTimebasePolicy::HybridCueAnchor {
            anchor_interval_ticks: 0,
        },
    };
    assert!(matches!(
        MasterClockAccumulator::new(bad_anchor),
        Err(VarispeedSpecError::InvalidAnchorInterval(0))
    ));

    let mut ledger = VarispeedSessionLedger::new();
    assert!(matches!(
        ledger.remove_take(999),
        Err(VarispeedSpecError::TakeNotFound(999))
    ));

    let bad_take = RecordedTakeDescriptor {
        take_id: 1,
        sample_rate_hz: 48_000,
        host_punch_in_sample: 10,
        tape_punch_in: FixedPointPosition::zero(),
        captured_host_frames: 4096,
        capture_mode: VarispeedMode::Bypass,
        capture_varispeed: CanonicalVarispeed::unity(),
        monitoring_mode: MonitoringPathMode::DirectHardwareZeroLatency,
        latency_profile: default_latency_profile(),
        requested_crossfade_samples: 0,
    };
    assert!(matches!(
        ledger.register_take(bad_take),
        Err(VarispeedSpecError::NegativeCompensationWindow { .. })
    ));
}
