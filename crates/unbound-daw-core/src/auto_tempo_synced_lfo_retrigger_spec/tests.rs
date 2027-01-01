use super::{
    LfoRetriggerConfig, LfoRetriggerEngine, LfoRetriggerError, LfoRetriggerReason, LfoWaveform,
    PhaseOffsetSpec, PolarityMode, RetriggerMode, SmoothingSpec, TempoSyncDivision,
};

fn assert_close(actual: f64, target: f64, tolerance: f64) {
    assert!(
        (actual - target).abs() <= tolerance,
        "实际值 {} 与期望值 {} 超出容差 {}",
        actual,
        target,
        tolerance
    );
}

#[test]
fn tempo_sync_division_frequencies_and_periods() {
    let bpm = 120.0;
    let sr = 48000.0;
    assert_close(
        match TempoSyncDivision::Quarter.frequency_hz(bpm) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        2.0,
        1e-12,
    );
    assert_close(
        match TempoSyncDivision::Eighth.frequency_hz(bpm) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        4.0,
        1e-12,
    );
    assert_close(TempoSyncDivision::QuarterDotted.beats(), 1.5, 1e-12);
    assert_close(TempoSyncDivision::QuarterTriplet.beats(), 2.0 / 3.0, 1e-12);
    assert_close(
        match TempoSyncDivision::Quarter.period_samples(bpm, sr) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        24000.0,
        1e-9,
    );
    assert_close(
        match TempoSyncDivision::Bar4.period_seconds(bpm) {
            Ok(v) => v,
            Err(_) => -1.0,
        },
        8.0,
        1e-12,
    );
    for div in TempoSyncDivision::all() {
        assert!(!div.label_zh().is_empty());
        assert!(div.beats() > 0.0);
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = LfoRetriggerConfig::default();
    cfg.depth = 1.5;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(LfoRetriggerError::InvalidDepth(_))));
    let msg = match err {
        Some(e) => e.message_zh(),
        None => String::new(),
    };
    assert!(msg.contains("调制深度无效"));

    let bad_bpm = TempoSyncDivision::Quarter.frequency_hz(0.0).err();
    assert!(matches!(bad_bpm, Some(LfoRetriggerError::InvalidBpm(_))));
    assert!(match bad_bpm {
        Some(e) => e.message_zh().contains("速度参数无效"),
        None => false,
    });

    let bad_sr = LfoRetriggerEngine::new(LfoRetriggerConfig::default(), 100.0, 120.0).err();
    assert!(matches!(
        bad_sr,
        Some(LfoRetriggerError::InvalidSampleRate(_))
    ));

    let bad_phase = PhaseOffsetSpec::new(400.0).err();
    assert!(matches!(
        bad_phase,
        Some(LfoRetriggerError::InvalidPhaseDegrees(_))
    ));

    let bad_smooth = SmoothingSpec::new(-5.0).err();
    assert!(matches!(
        bad_smooth,
        Some(LfoRetriggerError::InvalidSmoothingMs(_))
    ));

    let mut bad_duty = LfoRetriggerConfig::default();
    bad_duty.duty_cycle = 0.01;
    assert!(matches!(
        bad_duty.validate().err(),
        Some(LfoRetriggerError::InvalidDutyCycle(_))
    ));

    let mut bad_bpb = LfoRetriggerConfig::default();
    bad_bpb.beats_per_bar = 0;
    assert!(matches!(
        bad_bpb.validate().err(),
        Some(LfoRetriggerError::InvalidBeatsPerBar(_))
    ));
}

#[test]
fn waveforms_respect_polarity_invert_and_depth() {
    let sr = 4000.0;
    let bpm = 60.0;
    for &waveform in LfoWaveform::all() {
        assert!(!waveform.label_zh().is_empty());
        let cfg = LfoRetriggerConfig {
            waveform,
            division: TempoSyncDivision::Quarter,
            retrigger_mode: RetriggerMode::FreeRun,
            polarity: PolarityMode::Bipolar,
            depth: 0.75,
            bias: 0.0,
            ..LfoRetriggerConfig::default()
        };
        let mut engine = match LfoRetriggerEngine::new(cfg, sr, bpm) {
            Ok(e) => e,
            Err(e) => {
                assert!(false, "初始化失败: {}", e);
                return;
            }
        };
        let (samples, _) = match engine.render_block(0.0, 4000, None) {
            Ok(out) => out,
            Err(e) => {
                assert!(false, "渲染失败: {}", e);
                return;
            }
        };
        for s in samples {
            assert!(s.is_finite());
            assert!(s >= -0.750001 && s <= 0.750001);
        }
    }

    let uni_cfg = LfoRetriggerConfig {
        waveform: LfoWaveform::Square,
        duty_cycle: 0.5,
        polarity: PolarityMode::Unipolar,
        invert: true,
        depth: 1.0,
        ..LfoRetriggerConfig::default()
    };
    let mut uni_engine = match LfoRetriggerEngine::new(uni_cfg, sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let first = match uni_engine.advance_sample(0.0) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_close(first, 0.0, 1e-12);
}

#[test]
fn transport_sync_and_bar_boundary_retrigger_events() {
    let sr = 4000.0;
    let bpm = 120.0;
    let cfg = LfoRetriggerConfig {
        waveform: LfoWaveform::SawUp,
        division: TempoSyncDivision::Quarter,
        retrigger_mode: RetriggerMode::BarBoundary,
        phase_offset: PhaseOffsetSpec { degrees: 90.0 },
        beats_per_bar: 4,
        ..LfoRetriggerConfig::default()
    };
    let mut engine = match LfoRetriggerEngine::new(cfg, sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let (_, schedule) = match engine.render_block(0.0, 16000, None) {
        Ok(out) => out,
        Err(e) => {
            assert!(false, "渲染失败: {}", e);
            return;
        }
    };
    assert_eq!(
        schedule.count_for_reason(LfoRetriggerReason::BarCrossing),
        1
    );
    assert_close(schedule.events[0].target_phase, 0.25, 1e-12);
}

#[test]
fn loop_wrap_triggers_and_resets_phase() {
    let sr = 2000.0;
    let bpm = 120.0;
    let cfg = LfoRetriggerConfig {
        waveform: LfoWaveform::SawUp,
        division: TempoSyncDivision::Half,
        retrigger_mode: RetriggerMode::TransportSync,
        phase_offset: PhaseOffsetSpec { degrees: 0.0 },
        ..LfoRetriggerConfig::default()
    };
    let mut engine = match LfoRetriggerEngine::new(cfg, sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let (_, schedule) = match engine.render_block(0.0, 4500, Some((0.0, 4.0))) {
        Ok(out) => out,
        Err(e) => {
            assert!(false, "渲染失败: {}", e);
            return;
        }
    };
    assert_eq!(
        schedule.count_for_reason(LfoRetriggerReason::TransportStart),
        1
    );
    assert!(schedule.count_for_reason(LfoRetriggerReason::LoopWrap) >= 1);
}

#[test]
fn external_note_and_manual_retrigger_deterministic_fingerprint() {
    let sr = 4000.0;
    let bpm = 120.0;
    let cfg = LfoRetriggerConfig {
        waveform: LfoWaveform::SampleAndHold,
        retrigger_mode: RetriggerMode::NoteOn,
        seed: 42,
        ..LfoRetriggerConfig::default()
    };
    let triggers = [
        (0, LfoRetriggerReason::NoteTrigger),
        (1000, LfoRetriggerReason::NoteTrigger),
        (2000, LfoRetriggerReason::ManualTrigger),
    ];

    let mut a = match LfoRetriggerEngine::new(cfg.clone(), sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut b = match LfoRetriggerEngine::new(cfg, sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let (out_a, sched_a) = match a.render_with_external_triggers(0.0, 3000, &triggers) {
        Ok(out) => out,
        Err(e) => {
            assert!(false, "渲染失败: {}", e);
            return;
        }
    };
    let (out_b, sched_b) = match b.render_with_external_triggers(0.0, 3000, &triggers) {
        Ok(out) => out,
        Err(e) => {
            assert!(false, "渲染失败: {}", e);
            return;
        }
    };

    assert_eq!(out_a, out_b);
    assert_eq!(sched_a.total_count(), 3);
    assert_eq!(sched_a.fingerprint(), sched_b.fingerprint());
    assert_eq!(a.state_fingerprint(), b.state_fingerprint());
    assert_eq!(a.state().retrigger_count, 3);
    assert_close(out_a[0], out_a[1000], 1e-12);
    assert_close(out_a[0], out_a[2000], 1e-12);
}

#[test]
fn smoothing_reduces_step_discontinuity() {
    let sr = 4000.0;
    let bpm = 60.0;
    let cfg = LfoRetriggerConfig {
        waveform: LfoWaveform::Square,
        duty_cycle: 0.5,
        smoothing: SmoothingSpec { time_ms: 50.0 },
        retrigger_mode: RetriggerMode::FreeRun,
        ..LfoRetriggerConfig::default()
    };
    let mut engine = match LfoRetriggerEngine::new(cfg, sr, bpm) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let (samples, _) = match engine.render_block(0.0, 400, None) {
        Ok(out) => out,
        Err(e) => {
            assert!(false, "渲染失败: {}", e);
            return;
        }
    };
    assert!(samples[0] < 0.2);
    assert!(samples[399] > samples[0]);
    assert!(samples[399] < 1.0);
}

#[test]
fn enum_display_labels_are_simplified_chinese_only() {
    for w in LfoWaveform::all() {
        assert!(!w.label_zh().is_empty());
        assert!(w.label_zh().chars().all(|c| !c.is_ascii_alphabetic()));
    }
    for d in TempoSyncDivision::all() {
        assert!(!d.label_zh().is_empty());
        assert!(d.label_zh().chars().all(|c| !c.is_ascii_alphabetic()));
    }
    let modes = [
        RetriggerMode::FreeRun,
        RetriggerMode::TransportSync,
        RetriggerMode::BarBoundary,
        RetriggerMode::NoteOn,
        RetriggerMode::TransientGate,
        RetriggerMode::ManualReset,
    ];
    for m in modes {
        assert!(m.label_zh().chars().all(|c| !c.is_ascii_alphabetic()));
    }
    let pols = [PolarityMode::Bipolar, PolarityMode::Unipolar];
    for p in pols {
        assert!(p.label_zh().chars().all(|c| !c.is_ascii_alphabetic()));
    }
    let reasons = [
        LfoRetriggerReason::TransportStart,
        LfoRetriggerReason::LoopWrap,
        LfoRetriggerReason::BarCrossing,
        LfoRetriggerReason::NoteTrigger,
        LfoRetriggerReason::TransientTrigger,
        LfoRetriggerReason::ManualTrigger,
    ];
    for r in reasons {
        assert!(r.label_zh().chars().all(|c| !c.is_ascii_alphabetic()));
    }
}
