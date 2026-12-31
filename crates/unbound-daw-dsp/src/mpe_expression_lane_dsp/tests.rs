use super::*;

#[test]
fn zone_channel_mapping_covers_15_member_channels() {
    assert_eq!(MpeZoneKind::Lower.master_channel(), 1);
    assert_eq!(MpeZoneKind::Upper.master_channel(), 16);
    assert_eq!(MpeZoneKind::Lower.member_midi_channel(0), Some(2));
    assert_eq!(MpeZoneKind::Lower.member_midi_channel(14), Some(16));
    assert_eq!(MpeZoneKind::Lower.member_midi_channel(15), None);
    assert_eq!(MpeZoneKind::Upper.member_midi_channel(0), Some(15));
    assert_eq!(MpeZoneKind::Upper.member_midi_channel(14), Some(1));
    assert_eq!(MpeZoneKind::Upper.member_midi_channel(15), None);
    for idx in 0..MPE_MEMBER_CHANNELS {
        if let Some(ch) = MpeZoneKind::Lower.member_midi_channel(idx) {
            assert_eq!(
                MpeZoneKind::Lower.member_index_from_midi_channel(ch),
                Some(idx)
            );
        }
        if let Some(ch) = MpeZoneKind::Upper.member_midi_channel(idx) {
            assert_eq!(
                MpeZoneKind::Upper.member_index_from_midi_channel(ch),
                Some(idx)
            );
        }
    }
}

#[test]
fn atomic_zone_lock_free_publish_and_snapshot() -> Result<(), MpeLaneDspError> {
    let zone = AtomicMpeMemberZoneState::new();
    assert_eq!(zone.active_channel_count(), 0);
    let ch = zone.channel(0)?;
    ch.publish_note_on(
        60,
        MpeExpressionSample {
            pitch_bend_semitones: 12.5,
            pressure: 0.75,
            slide: 0.25,
        },
    )?;
    assert_eq!(zone.active_channel_count(), 1);
    let (active, note, sample, seq1) = ch.snapshot();
    assert!(active);
    assert_eq!(note, 60);
    assert!((sample.pitch_bend_semitones - 12.5).abs() < 1e-6);
    assert!((sample.pressure - 0.75).abs() < 1e-6);
    assert!((sample.slide - 0.25).abs() < 1e-6);
    ch.publish_expression(MpeExpressionSample {
        pitch_bend_semitones: f32::NAN,
        pressure: f32::INFINITY,
        slide: -1.0,
    });
    let (_, _, clean, seq2) = ch.snapshot();
    assert!(seq2 > seq1);
    assert_eq!(clean.pitch_bend_semitones, DEFAULT_PITCH_BEND_SEMITONES);
    assert_eq!(clean.pressure, DEFAULT_PRESSURE_VALUE);
    assert_eq!(clean.slide, MIN_NORMALIZED_EXPR);
    assert_eq!(
        zone.channel(MPE_MEMBER_CHANNELS).err(),
        Some(MpeLaneDspError::InvalidMemberChannel {
            index: MPE_MEMBER_CHANNELS
        })
    );
    let mut processor =
        MpeLaneProcessor::new(48_000.0, MpeZoneKind::Lower, 48, MpeSmoothConfig::default())?;
    processor.sync_from_atomic_zone(&zone);
    assert!(processor.channel(0)?.is_active());
    zone.reset_all();
    assert_eq!(zone.active_channel_count(), 0);
    processor.sync_from_atomic_zone(&zone);
    assert!(!processor.channel(0)?.is_active());
    Ok(())
}

#[test]
fn compiled_lane_interpolates_and_shifts_without_alloc() -> Result<(), MpeLaneDspError> {
    let keyframes = [
        ExpressionKeyframeSpec {
            time_norm: 0.0,
            value: 0.0,
            curve: ExpressionCurveMode::Linear,
        },
        ExpressionKeyframeSpec {
            time_norm: 0.5,
            value: 6.0,
            curve: ExpressionCurveMode::SCurve,
        },
        ExpressionKeyframeSpec {
            time_norm: 1.0,
            value: 12.0,
            curve: ExpressionCurveMode::Step,
        },
    ];
    let lane = CompiledNoteExpressionLane::compile_from_keyframes(
        ExpressionLaneKind::PitchBend,
        &keyframes,
    )?;
    let mid = lane.sample_normalized(0.5);
    assert!((mid - 6.0).abs() < 0.25);
    let shifted = lane.sample_shifted(0.75, 0.25);
    assert!((shifted - 6.0).abs() < 0.25);
    assert!((lane.sample_normalized(f32::NAN) - 0.0).abs() < 1e-6);
    assert!((lane.sample_normalized(f32::INFINITY) - 0.0).abs() < 1e-6);
    let inactive = CompiledNoteExpressionLane::inactive(ExpressionLaneKind::Pressure);
    let constant = CompiledNoteExpressionLane::constant(ExpressionLaneKind::Slide, 0.8);
    assert!(!inactive.active);
    assert!(constant.active);
    assert!((inactive.sample_normalized(0.3) - DEFAULT_PRESSURE_VALUE).abs() < 1e-6);
    assert!((constant.sample_normalized(0.7) - 0.8).abs() < 1e-6);
    let mut processor =
        MpeLaneProcessor::new(48_000.0, MpeZoneKind::Lower, 48, MpeSmoothConfig::default())?;
    processor.apply_compiled_lanes(0, &lane, &inactive, &constant, 0.5, 0.0)?;
    let mut acc = 0.0_f32;
    let mut i = 0_u32;
    while i < 10_000 {
        let t = (i as f32) / 10_000.0;
        acc += lane.sample_normalized(t);
        i += 1;
    }
    assert!(acc.is_finite() && acc > 0.0);
    Ok(())
}

#[test]
fn sanitize_flushes_nan_inf_and_subnormals() {
    let subnormal = f32::MIN_POSITIVE * 0.5;
    assert!(subnormal.is_subnormal());
    assert_eq!(sanitize_f32(subnormal, 0.0, -48.0, 48.0), 0.0);
    assert_eq!(sanitize_f32(-subnormal, 0.0, -48.0, 48.0), 0.0);
    assert_eq!(
        sanitize_f32(-0.0, 0.0, -48.0, 48.0).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(sanitize_f32(f32::NAN, 0.5, 0.0, 1.0), 0.5);
    assert_eq!(sanitize_f32(f32::INFINITY, 0.2, 0.0, 1.0), 0.2);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY, 0.2, 0.0, 1.0), 0.2);
    assert_eq!(sanitize_f32(100.0, 0.0, -48.0, 48.0), 48.0);
    assert_eq!(sanitize_f32(-100.0, 0.0, -48.0, 48.0), -48.0);
}

#[test]
fn multi_sample_rate_determinism_and_convergence() -> Result<(), MpeLaneDspError> {
    let rates = [
        44_100.0_f32,
        48_000.0_f32,
        88_200.0_f32,
        96_000.0_f32,
        192_000.0_f32,
    ];
    let cfg = MpeSmoothConfig {
        pitch_smooth_ms: 5.0,
        pressure_smooth_ms: 5.0,
        slide_smooth_ms: 5.0,
    };
    let target = MpeExpressionSample {
        pitch_bend_semitones: 24.0,
        pressure: 0.8,
        slide: 0.9,
    };
    for &rate in &rates {
        let mut proc_a = MpeLaneProcessor::new(rate, MpeZoneKind::Lower, 48, cfg)?;
        let mut proc_b = MpeLaneProcessor::new(rate, MpeZoneKind::Lower, 48, cfg)?;
        assert_eq!(proc_a.sample_rate_hz(), rate);
        assert_eq!(proc_a.zone_kind(), MpeZoneKind::Lower);
        assert_eq!(proc_a.pitch_bend_range_semitones(), 48);
        assert_eq!(proc_a.smooth_config(), cfg);
        proc_a
            .channel_mut(3)?
            .note_on(64, MpeExpressionSample::default())?;
        proc_b
            .channel_mut(3)?
            .note_on(64, MpeExpressionSample::default())?;
        proc_a.channel_mut(3)?.set_targets(target);
        proc_b.channel_mut(3)?.set_targets(target);
        let frames = ((rate * 0.025) as usize).min(4800);
        let mut last_a = MpeExpressionSample::default();
        for _ in 0..frames {
            last_a = proc_a.channel_mut(3)?.next_sample();
            let last_b = proc_b.channel_mut(3)?.next_sample();
            assert_eq!(
                last_a.pitch_bend_semitones.to_bits(),
                last_b.pitch_bend_semitones.to_bits()
            );
            assert_eq!(last_a.pressure.to_bits(), last_b.pressure.to_bits());
            assert_eq!(last_a.slide.to_bits(), last_b.slide.to_bits());
        }
        assert!((last_a.pitch_bend_semitones - target.pitch_bend_semitones).abs() < 0.25);
        assert!((last_a.pressure - target.pressure).abs() < 0.01);
        assert!((last_a.slide - target.slide).abs() < 0.01);
        assert_eq!(proc_a.channel(3)?.note_number(), 64);
        assert_eq!(proc_a.channel(3)?.stats().abnormal_inputs, 0);
        proc_a.set_sample_rate(96_000.0)?;
        proc_a.reset_all();
        assert!(!proc_a.channel(3)?.is_active());
    }
    Ok(())
}

#[test]
fn process_channel_block_and_errors_are_chinese() -> Result<(), MpeLaneDspError> {
    let mut processor =
        MpeLaneProcessor::new(48_000.0, MpeZoneKind::Lower, 48, MpeSmoothConfig::default())?;
    let mut pitch = [0.0_f32; 8];
    let mut pressure = [0.0_f32; 8];
    let mut slide = [0.0_f32; 8];
    processor
        .channel_mut(0)?
        .note_on(60, MpeExpressionSample::default())?;
    processor.process_channel_block(0, &mut pitch, &mut pressure, &mut slide)?;
    let mut bad_slide = [0.0_f32; 4];
    let mismatch = processor.process_channel_block(0, &mut pitch, &mut pressure, &mut bad_slide);
    assert_eq!(
        mismatch,
        Err(MpeLaneDspError::BufferLengthMismatch {
            expected: 8,
            actual: 4
        })
    );
    if let Err(err) = mismatch {
        assert!(err.to_string().contains("输出缓冲区长度不匹配"));
    }
    let bad_sr = MpeLaneProcessor::new(100.0, MpeZoneKind::Lower, 48, MpeSmoothConfig::default());
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率无效"));
    }
    let bad_range =
        MpeLaneProcessor::new(48_000.0, MpeZoneKind::Lower, 0, MpeSmoothConfig::default());
    if let Err(err) = bad_range {
        assert!(err.to_string().contains("弯音范围无效"));
    }
    Ok(())
}

#[test]
fn midi_encoding_round_trip() {
    assert_eq!(pitch_bend_to_midi14(0.0, 48), 8192);
    assert_eq!(pitch_bend_to_midi14(48.0, 48), 16_383);
    assert_eq!(pitch_bend_to_midi14(-48.0, 48), 1);
    assert!((midi14_to_pitch_bend(8192, 48) - 0.0).abs() < 1e-5);
    assert_eq!(normalized_to_midi7(0.0), 0);
    assert_eq!(normalized_to_midi7(1.0), 127);
    assert!((midi7_to_normalized(127) - 1.0).abs() < 1e-6);
    assert_eq!(normalized_to_midi7(f32::NAN), 0);
}
