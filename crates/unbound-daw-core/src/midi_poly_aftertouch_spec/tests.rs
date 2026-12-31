use super::{
    CURVE_LUT_POINTS, ChannelPressureFallbackMode, PolyAftertouchError, PolyAftertouchProcessor,
    PressureCurveConfig, PressureCurveKind, midi_byte_to_normalized, normalized_to_midi_byte,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn deadzone_and_ceiling_clamping_work() -> Result<(), PolyAftertouchError> {
    let cfg = PressureCurveConfig::new(PressureCurveKind::Linear, 0.1, 0.9, 0.85, 0.0, 0.0)?;
    assert_eq!(cfg.map_normalized(0.0)?, 0.0);
    assert_eq!(cfg.map_normalized(0.05)?, 0.0);
    assert_eq!(cfg.map_normalized(0.1)?, 0.0);
    assert!(approx_eq(cfg.map_normalized(0.5)?, 0.425, 1e-9));
    assert!(approx_eq(cfg.map_normalized(0.9)?, 0.85, 1e-9));
    assert!(approx_eq(cfg.map_normalized(1.0)?, 0.85, 1e-9));
    Ok(())
}

#[test]
fn curve_shapes_are_monotonic_and_bounded() -> Result<(), PolyAftertouchError> {
    let curves = [
        PressureCurveKind::Linear,
        PressureCurveKind::Convex { exponent: 2.2 },
        PressureCurveKind::Concave { exponent: 2.2 },
        PressureCurveKind::SCurve { steepness: 2.0 },
    ];
    for curve in curves {
        let cfg = PressureCurveConfig::new(curve, 0.02, 0.98, 1.0, 5.0, 20.0)?;
        let lut = cfg.build_lut()?;
        assert_eq!(lut.len(), CURVE_LUT_POINTS);
        let mut prev = 0.0;
        for sample in lut {
            assert!((0.0..=1.0).contains(&sample));
            assert!(sample + 1e-12 >= prev);
            prev = sample;
        }
    }
    Ok(())
}

#[test]
fn convex_concave_and_scurve_midpoint_behavior() -> Result<(), PolyAftertouchError> {
    let linear = PressureCurveKind::Linear.shape(0.5)?;
    let convex = PressureCurveKind::Convex { exponent: 2.0 }.shape(0.5)?;
    let concave = PressureCurveKind::Concave { exponent: 2.0 }.shape(0.5)?;
    let scurve = PressureCurveKind::SCurve { steepness: 2.0 }.shape(0.5)?;
    assert!(approx_eq(linear, 0.5, 1e-12));
    assert!(convex < linear);
    assert!(concave > linear);
    assert!(approx_eq(scurve, 0.5, 1e-12));
    Ok(())
}

#[test]
fn independent_note_envelopes_smooth_separately() -> Result<(), PolyAftertouchError> {
    let cfg = PressureCurveConfig::new(PressureCurveKind::Linear, 0.0, 1.0, 1.0, 10.0, 50.0)?;
    let mut proc = PolyAftertouchProcessor::new(0, cfg)?;
    proc.set_note_pressure(60, 1.0)?;
    proc.advance(10.0)?;
    let c4_after_attack = proc.note_pressure(60)?;
    assert!(c4_after_attack > 0.6 && c4_after_attack < 0.7);
    assert_eq!(proc.note_pressure(64)?, 0.0);

    proc.set_note_pressure(64, 0.5)?;
    proc.note_off(60)?;
    proc.advance(10.0)?;
    let c4_releasing = proc.note_pressure(60)?;
    let e4_attacking = proc.note_pressure(64)?;
    assert!(c4_releasing < c4_after_attack && c4_releasing > 0.0);
    assert!(e4_attacking > 0.3 && e4_attacking < 0.35);

    for _ in 0..80 {
        proc.advance(10.0)?;
    }
    assert_eq!(proc.note_pressure(60)?, 0.0);
    assert!(approx_eq(proc.note_pressure(64)?, 0.5, 1e-3));
    Ok(())
}

#[test]
fn fallback_channel_pressure_aggregation_modes() -> Result<(), PolyAftertouchError> {
    let cfg = PressureCurveConfig::new(PressureCurveKind::Linear, 0.0, 1.0, 1.0, 0.0, 0.0)?;
    let mut proc = PolyAftertouchProcessor::new(2, cfg)?;
    proc.set_note_pressure(60, 0.8)?;
    proc.set_note_pressure(64, 0.2)?;
    proc.advance(0.0)?;

    assert!(approx_eq(
        proc.channel_pressure(ChannelPressureFallbackMode::Max),
        0.8,
        1e-12
    ));
    assert!(approx_eq(
        proc.channel_pressure(ChannelPressureFallbackMode::Average),
        0.5,
        1e-12
    ));
    assert!(approx_eq(
        proc.channel_pressure(ChannelPressureFallbackMode::LastUpdated),
        0.2,
        1e-12
    ));
    assert!(approx_eq(
        proc.channel_pressure(ChannelPressureFallbackMode::WeightedLatest),
        0.2 * 0.7 + 0.8 * 0.3,
        1e-12
    ));
    assert_eq!(
        proc.channel_pressure_midi(ChannelPressureFallbackMode::Max),
        102
    );
    Ok(())
}

#[test]
fn deterministic_snapshots_produce_identical_fingerprints() -> Result<(), PolyAftertouchError> {
    let cfg = PressureCurveConfig::new(
        PressureCurveKind::SCurve { steepness: 1.8 },
        0.02,
        0.95,
        0.9,
        8.0,
        35.0,
    )?;

    let run = || -> Result<u64, PolyAftertouchError> {
        let mut proc = PolyAftertouchProcessor::new(1, cfg)?;
        proc.set_note_pressure_midi(67, 90)?;
        proc.set_note_pressure_midi(60, 110)?;
        proc.set_note_pressure_midi(64, 45)?;
        proc.advance(5.0)?;
        proc.set_note_pressure_midi(64, 120)?;
        proc.note_off(67)?;
        proc.advance(12.0)?;
        let snap = proc.snapshot(ChannelPressureFallbackMode::WeightedLatest);
        assert_eq!(snap.notes.len(), 3);
        assert_eq!(snap.notes[0].note, 60);
        assert_eq!(snap.notes[1].note, 64);
        assert_eq!(snap.notes[2].note, 67);
        assert_eq!(snap.active_note_count, 2);
        Ok(snap.fingerprint())
    };

    assert_eq!(run()?, run()?);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_validated() {
    let cfg = PressureCurveConfig::default();
    let bad_channel = PolyAftertouchProcessor::new(16, cfg);
    assert!(matches!(
        bad_channel,
        Err(PolyAftertouchError::InvalidChannel { channel: 16 })
    ));
    if let Err(err) = bad_channel {
        assert!(err.to_string().contains("无效的 MIDI 通道"));
    }

    let bad_deadzone = PressureCurveConfig::new(PressureCurveKind::Linear, 1.0, 1.0, 1.0, 0.0, 0.0);
    assert!(matches!(
        bad_deadzone,
        Err(PolyAftertouchError::InvalidDeadzone { .. })
    ));
    if let Err(err) = bad_deadzone {
        assert!(err.to_string().contains("死区阈值"));
    }

    let bad_ceiling = PressureCurveConfig::new(PressureCurveKind::Linear, 0.5, 0.4, 1.0, 0.0, 0.0);
    assert!(matches!(
        bad_ceiling,
        Err(PolyAftertouchError::InvalidInputCeiling { .. })
    ));
    if let Err(err) = bad_ceiling {
        assert!(err.to_string().contains("输入上限钳位值"));
    }

    let bad_midi = midi_byte_to_normalized(128);
    assert!(matches!(
        bad_midi,
        Err(PolyAftertouchError::InvalidPressureByte { value: 128 })
    ));
    if let Err(err) = bad_midi {
        assert!(err.to_string().contains("触后压力字节值"));
    }

    let bad_norm = normalized_to_midi_byte(f64::NAN);
    assert!(matches!(
        bad_norm,
        Err(PolyAftertouchError::InvalidNormalizedPressure { .. })
    ));
    if let Err(err) = bad_norm {
        assert!(err.to_string().contains("归一化压力值"));
    }
}
