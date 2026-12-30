use assert_no_alloc::assert_no_alloc;

use super::{
    AdrBeepConfig, AdrCueBeepGenerator, AdrDspError, CueBeepKind, DEFAULT_BEEP_DURATION_MS,
    DEFAULT_BEEP_FREQ_HZ, LipSyncAlignDelay, MAX_ALIGN_DELAY_SAMPLES, PreRollMuteEnvelope,
};

#[test]
fn beep_gen_rejects_invalid_sample_rate() {
    let low_sr = AdrBeepConfig {
        sample_rate_hz: 1_000.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(low_sr).err(),
        Some(AdrDspError::InvalidSampleRate)
    );

    let nan_sr = AdrBeepConfig {
        sample_rate_hz: f32::NAN,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(nan_sr).err(),
        Some(AdrDspError::InvalidSampleRate)
    );

    let high_sr = AdrBeepConfig {
        sample_rate_hz: 500_000.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(high_sr).err(),
        Some(AdrDspError::InvalidSampleRate)
    );
}

#[test]
fn beep_gen_rejects_invalid_tone_frequency_and_nyquist() {
    let zero_freq = AdrBeepConfig {
        tone_freq_hz: 0.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(zero_freq).err(),
        Some(AdrDspError::InvalidToneFrequency)
    );

    let neg_freq = AdrBeepConfig {
        tone_freq_hz: -440.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(neg_freq).err(),
        Some(AdrDspError::InvalidToneFrequency)
    );

    let nyquist_freq = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: 24_000.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(nyquist_freq).err(),
        Some(AdrDspError::InvalidToneFrequency)
    );
}

#[test]
fn beep_gen_rejects_invalid_duration() {
    let zero_dur = AdrBeepConfig {
        beep_duration_ms: 0.0,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(zero_dur).err(),
        Some(AdrDspError::InvalidDuration)
    );

    let inf_dur = AdrBeepConfig {
        beep_duration_ms: f32::INFINITY,
        ..AdrBeepConfig::default()
    };
    assert_eq!(
        AdrCueBeepGenerator::new(inf_dur).err(),
        Some(AdrDspError::InvalidDuration)
    );
}

#[test]
fn beep_gen_render_add_zero_heap_alloc_and_peak_accuracy() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: DEFAULT_BEEP_FREQ_HZ,
        beep_duration_ms: DEFAULT_BEEP_DURATION_MS,
        gain_linear: 0.5,
        ramp_ms: 5.0,
    };
    let mut beep_gen = AdrCueBeepGenerator::new(cfg)?;
    let mut out = [0.0_f32; 4096];

    beep_gen.trigger(CueBeepKind::Countdown);
    assert!(beep_gen.is_playing());

    assert_no_alloc(|| {
        beep_gen.render_add(&mut out);
    });

    assert!(!beep_gen.is_playing());
    let mut peak = 0.0_f32;
    for &sample in &out {
        let abs = sample.abs();
        if abs > peak {
            peak = abs;
        }
    }
    assert!((peak - 0.5).abs() <= 1.0e-4);
    assert_eq!(out[3000], 0.0);
    Ok(())
}

#[test]
fn beep_gen_trigger_all_kinds_and_auto_stop() -> Result<(), AdrDspError> {
    let mut beep_gen = AdrCueBeepGenerator::new(AdrBeepConfig::default())?;
    let kinds = [
        CueBeepKind::Countdown,
        CueBeepKind::RecordIn,
        CueBeepKind::TwoPop,
    ];
    for kind in kinds {
        let mut buf = [0.0_f32; 3000];
        beep_gen.trigger(kind);
        assert!(beep_gen.is_playing());
        beep_gen.render_add(&mut buf);
        assert!(!beep_gen.is_playing());
        let energy: f32 = buf.iter().map(|s| s * s).sum();
        assert!(energy > 1.0);
    }
    Ok(())
}

#[test]
fn beep_gen_reset_stops_playback_immediately() -> Result<(), AdrDspError> {
    let mut beep_gen = AdrCueBeepGenerator::new(AdrBeepConfig::default())?;
    let mut buf = [0.0_f32; 512];
    beep_gen.trigger(CueBeepKind::TwoPop);
    assert!(beep_gen.is_playing());
    beep_gen.reset();
    assert!(!beep_gen.is_playing());
    beep_gen.render_add(&mut buf);
    assert!(buf.iter().all(|&s| s == 0.0));
    Ok(())
}

#[test]
fn beep_gen_render_add_accumulates_onto_existing_signal() -> Result<(), AdrDspError> {
    let mut beep_gen = AdrCueBeepGenerator::new(AdrBeepConfig::default())?;
    let mut buf = [0.25_f32; 512];
    beep_gen.trigger(CueBeepKind::Countdown);
    beep_gen.render_add(&mut buf);
    assert!((buf[0] - 0.25).abs() <= 1.0e-6);
    assert!(buf.iter().any(|&s| (s - 0.25).abs() > 0.1));
    Ok(())
}

#[test]
fn beep_gen_handles_short_duration_smaller_than_double_ramp() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: 1_000.0,
        beep_duration_ms: 2.0,
        gain_linear: 0.4,
        ramp_ms: 10.0,
    };
    let mut beep_gen = AdrCueBeepGenerator::new(cfg)?;
    let mut buf = [0.0_f32; 256];
    beep_gen.trigger(CueBeepKind::RecordIn);
    beep_gen.render_add(&mut buf);
    assert!(!beep_gen.is_playing());
    assert!(buf.iter().all(|s| s.is_finite()));
    Ok(())
}

#[test]
fn gate_env_rejects_invalid_sample_rate_and_negative_ramp() {
    assert_eq!(
        PreRollMuteEnvelope::new(0.0, 5.0).err(),
        Some(AdrDspError::InvalidSampleRate)
    );
    assert_eq!(
        PreRollMuteEnvelope::new(48_000.0, -1.0).err(),
        Some(AdrDspError::InvalidDuration)
    );
    assert_eq!(
        PreRollMuteEnvelope::new(48_000.0, f32::NAN).err(),
        Some(AdrDspError::InvalidDuration)
    );
}

#[test]
fn gate_env_mute_unmute_ramp_suppresses_clicks() -> Result<(), AdrDspError> {
    let mut gate = PreRollMuteEnvelope::new(48_000.0, 5.0)?;
    let mut buf = [1.0_f32; 1024];

    gate.set_muted(true);
    gate.process_in_place(&mut buf);

    let mut max_delta = 0.0_f32;
    for pair in buf.windows(2) {
        let delta = (pair[1] - pair[0]).abs();
        if delta > max_delta {
            max_delta = delta;
        }
    }
    assert!(max_delta <= 0.05);
    assert_eq!(buf[buf.len() - 1], 0.0);

    let mut unmute_buf = [1.0_f32; 1024];
    gate.set_muted(false);
    gate.process_in_place(&mut unmute_buf);

    let mut max_unmute_delta = 0.0_f32;
    for pair in unmute_buf.windows(2) {
        let delta = (pair[1] - pair[0]).abs();
        if delta > max_unmute_delta {
            max_unmute_delta = delta;
        }
    }
    assert!(max_unmute_delta <= 0.05);
    assert!((unmute_buf[unmute_buf.len() - 1] - 1.0).abs() <= 1.0e-5);
    Ok(())
}

#[test]
fn gate_env_state_q15_and_reset_behavior() -> Result<(), AdrDspError> {
    let mut gate = PreRollMuteEnvelope::new(48_000.0, 5.0)?;
    let initial = gate.state();
    assert!(!initial.active);
    assert_eq!(initial.duck_gain_q15, 32_768);

    gate.set_muted(true);
    let mut buf = [1.0_f32; 512];
    gate.process_in_place(&mut buf);
    let muted_state = gate.state();
    assert!(muted_state.active);
    assert_eq!(muted_state.duck_gain_q15, 0);

    gate.reset();
    let restored = gate.state();
    assert!(!restored.active);
    assert_eq!(restored.duck_gain_q15, 32_768);
    Ok(())
}

#[test]
fn gate_env_zero_alloc_hot_path() -> Result<(), AdrDspError> {
    let mut gate = PreRollMuteEnvelope::new(48_000.0, 5.0)?;
    let mut buf = [0.5_f32; 512];
    gate.set_muted(true);
    assert_no_alloc(|| {
        gate.process_in_place(&mut buf);
    });
    assert!(buf.iter().all(|s| s.is_finite()));
    Ok(())
}

#[test]
fn align_delay_rejects_out_of_range_on_new_and_set() -> Result<(), AdrDspError> {
    assert_eq!(
        LipSyncAlignDelay::new(MAX_ALIGN_DELAY_SAMPLES + 1).err(),
        Some(AdrDspError::DelayOutOfRange {
            max: MAX_ALIGN_DELAY_SAMPLES,
        })
    );
    let mut delay = LipSyncAlignDelay::new(16)?;
    assert_eq!(
        delay.set_delay_samples(MAX_ALIGN_DELAY_SAMPLES + 5),
        Err(AdrDspError::DelayOutOfRange {
            max: MAX_ALIGN_DELAY_SAMPLES,
        })
    );
    Ok(())
}

#[test]
fn align_delay_impulse_response_exact_for_zero_mid_and_max() -> Result<(), AdrDspError> {
    let mut zero_delay = LipSyncAlignDelay::new(0)?;
    let mut buf0 = [0.0_f32; 64];
    buf0[0] = 1.0;
    zero_delay.process_in_place(&mut buf0);
    assert_eq!(buf0[0], 1.0);
    assert!(buf0[1..].iter().all(|&s| s == 0.0));

    let target = 37_usize;
    let mut mid_delay = LipSyncAlignDelay::new(target)?;
    let mut buf_mid = [0.0_f32; 128];
    buf_mid[0] = 1.0;
    mid_delay.process_in_place(&mut buf_mid);
    for (idx, &sample) in buf_mid.iter().enumerate() {
        if idx == target {
            assert_eq!(sample, 1.0);
        } else {
            assert_eq!(sample, 0.0);
        }
    }

    let mut max_delay = LipSyncAlignDelay::new(MAX_ALIGN_DELAY_SAMPLES)?;
    let mut first = [0.0_f32; MAX_ALIGN_DELAY_SAMPLES];
    first[0] = 1.0;
    max_delay.process_in_place(&mut first);
    assert!(first.iter().all(|&s| s == 0.0));
    let mut second = [0.0_f32; 4];
    max_delay.process_in_place(&mut second);
    assert_eq!(second[0], 1.0);
    assert_eq!(second[1], 0.0);
    Ok(())
}

#[test]
fn align_delay_reset_and_zero_alloc_hot_path() -> Result<(), AdrDspError> {
    let mut delay = LipSyncAlignDelay::new(128)?;
    let mut buf = [0.0_f32; 64];
    buf[0] = 1.0;
    assert_no_alloc(|| {
        delay.process_in_place(&mut buf);
    });
    delay.reset();
    let mut after_reset = [0.0_f32; 256];
    delay.process_in_place(&mut after_reset);
    assert!(after_reset.iter().all(|&s| s == 0.0));
    Ok(())
}
