#[path = "../src/adr_cue_beep_rt_dsp/mod.rs"]
mod adr_cue_beep_rt_dsp;

use core::f64::consts::{PI, TAU};

use assert_no_alloc::assert_no_alloc;

use adr_cue_beep_rt_dsp::{
    AdrBeepConfig, AdrCueBeepGenerator, AdrDspError, CueBeepKind, DEFAULT_BEEP_DURATION_MS,
    DEFAULT_BEEP_FREQ_HZ, LipSyncAlignDelay, MAX_ALIGN_DELAY_SAMPLES, PreRollMuteEnvelope,
    types::{MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, Q15_ONE, flush_denormal_f32},
};

fn reference_envelope_at(elapsed: u64, duration: u64, ramp: u64) -> f64 {
    if ramp == 0 || duration <= 1 {
        return 1.0;
    }
    if elapsed < ramp {
        let t = (elapsed as f64) / (ramp as f64);
        return 0.5 - 0.5 * (PI * t).cos();
    }
    let remaining = duration - 1 - elapsed;
    if remaining < ramp {
        let t = (remaining as f64) / (ramp as f64);
        return 0.5 - 0.5 * (PI * t).cos();
    }
    1.0
}

fn reference_beep_samples(
    sample_rate_hz: f32,
    freq_hz: f32,
    duration_ms: f32,
    gain_linear: f32,
    ramp_ms: f32,
    out: &mut [f32],
) {
    let duration = ((f64::from(duration_ms) * 0.001) * f64::from(sample_rate_hz))
        .round()
        .max(1.0) as u64;
    let ramp = ((f64::from(ramp_ms) * 0.001) * f64::from(sample_rate_hz)).round() as u64;
    let active_ramp = ramp.min(duration / 2);
    let phase_inc = TAU * f64::from(freq_hz) / f64::from(sample_rate_hz);
    let gain = f64::from(gain_linear);
    let mut phase = 0.0_f64;

    for (idx, sample) in out.iter_mut().enumerate() {
        let elapsed = idx as u64;
        if elapsed >= duration {
            *sample = 0.0;
            continue;
        }
        let env = reference_envelope_at(elapsed, duration, active_ramp);
        *sample = flush_denormal_f32((phase.sin() * env * gain) as f32);
        phase += phase_inc;
        if phase >= TAU {
            phase -= TAU;
        }
    }
}

#[test]
fn cue_beep_phase_and_envelope_match_reference_for_all_kinds() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: 1_000.0,
        beep_duration_ms: 50.0,
        gain_linear: 0.75,
        ramp_ms: 5.0,
    };
    let cases = [
        (CueBeepKind::Countdown, 1_000.0_f32),
        (CueBeepKind::RecordIn, 1_500.0_f32),
        (CueBeepKind::TwoPop, DEFAULT_BEEP_FREQ_HZ),
    ];

    for (kind, expected_freq) in cases {
        let mut gen = AdrCueBeepGenerator::new(cfg)?;
        let mut actual = [0.0_f32; 2600];
        let mut expected = [0.0_f32; 2600];

        gen.trigger(kind);
        gen.render_add(&mut actual);
        assert!(!gen.is_playing());

        reference_beep_samples(
            cfg.sample_rate_hz,
            expected_freq,
            cfg.beep_duration_ms,
            cfg.gain_linear,
            cfg.ramp_ms,
            &mut expected,
        );

        assert!(actual[0].abs() <= 1.0e-7);
        assert!(actual[2399].abs() <= 1.0e-7);
        assert!(actual[2400..].iter().all(|&s| s == 0.0));

        let mut max_err = 0.0_f32;
        for (&a, &e) in actual.iter().zip(expected.iter()) {
            let err = (a - e).abs();
            if err > max_err {
                max_err = err;
            }
        }
        assert!(max_err <= 1.0e-6);
    }
    Ok(())
}

#[test]
fn cue_beep_record_in_and_two_pop_clamp_near_nyquist() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig {
        sample_rate_hz: 8_000.0,
        tone_freq_hz: 3_500.0,
        beep_duration_ms: 20.0,
        gain_linear: 0.6,
        ramp_ms: 0.0,
    };
    let mut gen = AdrCueBeepGenerator::new(cfg)?;
    let mut actual = [0.0_f32; 160];
    let mut expected = [0.0_f32; 160];

    gen.trigger(CueBeepKind::RecordIn);
    gen.render_add(&mut actual);
    reference_beep_samples(8_000.0, 3_600.0, 20.0, 0.6, 0.0, &mut expected);

    for (&a, &e) in actual.iter().zip(expected.iter()) {
        assert!((a - e).abs() <= 1.0e-6);
    }

    let mut gen_two_pop = AdrCueBeepGenerator::new(AdrBeepConfig {
        sample_rate_hz: 8_000.0,
        tone_freq_hz: 2_000.0,
        beep_duration_ms: 20.0,
        gain_linear: 0.5,
        ramp_ms: 0.0,
    })?;
    let mut two_pop_actual = [0.0_f32; 160];
    let mut two_pop_expected = [0.0_f32; 160];
    gen_two_pop.trigger(CueBeepKind::TwoPop);
    gen_two_pop.render_add(&mut two_pop_actual);
    reference_beep_samples(8_000.0, 1_000.0, 20.0, 0.5, 0.0, &mut two_pop_expected);

    for (&a, &e) in two_pop_actual.iter().zip(two_pop_expected.iter()) {
        assert!((a - e).abs() <= 1.0e-6);
    }
    Ok(())
}

#[test]
fn cue_beep_peak_precision_and_gain_clamping() -> Result<(), AdrDspError> {
    let over_gain = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: DEFAULT_BEEP_FREQ_HZ,
        beep_duration_ms: DEFAULT_BEEP_DURATION_MS,
        gain_linear: 9.5,
        ramp_ms: 2.0,
    };
    let mut gen = AdrCueBeepGenerator::new(over_gain)?;
    let mut buf = [0.0_f32; 2500];
    gen.trigger(CueBeepKind::Countdown);
    gen.render_add(&mut buf);

    let peak = buf.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
    assert!((peak - 4.0).abs() <= 1.0e-4);

    let neg_gain = AdrBeepConfig {
        gain_linear: -2.0,
        ..AdrBeepConfig::default()
    };
    let mut gen_neg = AdrCueBeepGenerator::new(neg_gain)?;
    let mut zero_buf = [0.0_f32; 512];
    gen_neg.trigger(CueBeepKind::Countdown);
    gen_neg.render_add(&mut zero_buf);
    assert!(zero_buf.iter().all(|&s| s == 0.0));
    Ok(())
}

#[test]
fn cue_beep_chunked_matches_single_and_retrigger_resets_phase() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig::default();
    let mut single = AdrCueBeepGenerator::new(cfg)?;
    let mut chunked = AdrCueBeepGenerator::new(cfg)?;

    let mut out_single = [0.0_f32; 2600];
    single.trigger(CueBeepKind::Countdown);
    single.render_add(&mut out_single);

    let mut out_chunked = [0.0_f32; 2600];
    chunked.trigger(CueBeepKind::Countdown);
    let mut offset = 0_usize;
    let sizes = [17_usize, 64, 128, 193, 256, 512];
    let mut step_idx = 0_usize;
    while offset < out_chunked.len() {
        let len = sizes[step_idx % sizes.len()].min(out_chunked.len() - offset);
        assert_no_alloc(|| {
            chunked.render_add(&mut out_chunked[offset..offset + len]);
        });
        offset += len;
        step_idx += 1;
    }

    assert_eq!(out_single, out_chunked);
    assert!(!chunked.is_playing());

    let mut inactive_buf = [0.33_f32; 64];
    chunked.render_add(&mut inactive_buf);
    assert!(inactive_buf.iter().all(|&s| (s - 0.33).abs() <= 1.0e-7));

    let mut retrigger_gen = AdrCueBeepGenerator::new(cfg)?;
    let mut first_part = [0.0_f32; 300];
    retrigger_gen.trigger(CueBeepKind::Countdown);
    retrigger_gen.render_add(&mut first_part);
    assert!(retrigger_gen.is_playing());

    let mut restarted = [0.0_f32; 2400];
    retrigger_gen.trigger(CueBeepKind::Countdown);
    retrigger_gen.render_add(&mut restarted);
    assert!(!retrigger_gen.is_playing());
    assert!(restarted[0].abs() <= 1.0e-7);
    assert_eq!(&restarted[..], &out_single[..2400]);
    Ok(())
}

#[test]
fn cue_beep_sanitizes_non_finite_config_and_accumulator_inputs() -> Result<(), AdrDspError> {
    let bad_gains = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for gain_linear in bad_gains {
        let cfg = AdrBeepConfig {
            gain_linear,
            ramp_ms: f32::NAN,
            ..AdrBeepConfig::default()
        };
        let mut gen = AdrCueBeepGenerator::new(cfg)?;
        let mut buf = [0.0_f32; 128];
        gen.trigger(CueBeepKind::Countdown);
        gen.render_add(&mut buf);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    let bad_ramps = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for ramp_ms in bad_ramps {
        let cfg = AdrBeepConfig {
            gain_linear: 0.5,
            ramp_ms,
            ..AdrBeepConfig::default()
        };
        let mut gen = AdrCueBeepGenerator::new(cfg)?;
        let mut buf = [0.0_f32; 128];
        gen.trigger(CueBeepKind::Countdown);
        gen.render_add(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite()));
        assert!(buf.iter().any(|&s| s.abs() > 0.1));
    }

    let mut gen = AdrCueBeepGenerator::new(AdrBeepConfig::default())?;
    let mut dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35_f32,
        -1.0e-38_f32,
        f32::MIN_POSITIVE * 0.5,
        0.25_f32,
    ];
    gen.trigger(CueBeepKind::Countdown);
    gen.render_add(&mut dirty);
    assert!(dirty.iter().all(|s| s.is_finite()));
    assert_eq!(dirty[0], 0.0);
    assert_eq!(dirty[1], 0.0);
    assert_eq!(dirty[2], 0.0);
    assert!(dirty[6] >= 0.25);
    Ok(())
}

#[test]
fn gate_env_linear_ramp_monotonic_anti_pop_and_mid_ramp_reversal() -> Result<(), AdrDspError> {
    let sample_rate = 48_000.0_f32;
    let ramp_ms = 5.0_f32;
    let expected_step = 1.0_f32 / 240.0_f32;
    let mut gate = PreRollMuteEnvelope::new(sample_rate, ramp_ms)?;

    let mut first_half = [1.0_f32; 120];
    gate.set_muted(true);
    assert_no_alloc(|| {
        gate.process_in_place(&mut first_half);
    });

    for pair in first_half.windows(2) {
        let diff = pair[0] - pair[1];
        assert!(diff >= 0.0);
        assert!(diff <= expected_step + 1.0e-5);
    }

    let mid_state = gate.state();
    assert!(mid_state.active);
    assert!(mid_state.duck_gain_q15 > 16_000 && mid_state.duck_gain_q15 < 16_800);

    let mut reversal = [1.0_f32; 200];
    gate.set_muted(false);
    assert_no_alloc(|| {
        gate.process_in_place(&mut reversal);
    });
    assert!((reversal[0] - first_half[119]).abs() <= expected_step + 1.0e-5);
    for pair in reversal.windows(2) {
        let diff = pair[1] - pair[0];
        assert!(diff >= 0.0);
        assert!(diff <= expected_step + 1.0e-5);
    }
    assert!((reversal[199] - 1.0).abs() <= 1.0e-5);
    assert!(!gate.state().active);
    assert_eq!(gate.state().duck_gain_q15, Q15_ONE);

    let mut full_mute = [1.0_f32; 300];
    gate.set_muted(true);
    gate.process_in_place(&mut full_mute);
    assert_eq!(full_mute[299], 0.0);
    assert!(gate.state().active);
    assert_eq!(gate.state().duck_gain_q15, 0);
    Ok(())
}

#[test]
fn gate_env_zero_ramp_and_non_finite_sanitization() -> Result<(), AdrDspError> {
    let mut gate = PreRollMuteEnvelope::new(48_000.0, 0.0)?;
    let mut buf = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35_f32,
        -1.0e-40_f32,
        0.5_f32,
        -0.75_f32,
    ];
    gate.process_in_place(&mut buf);
    assert_eq!(buf[0], 0.0);
    assert_eq!(buf[1], 0.0);
    assert_eq!(buf[2], 0.0);
    assert_eq!(buf[3], 0.0);
    assert_eq!(buf[4], 0.0);
    assert!((buf[5] - 0.5).abs() <= 1.0e-6);
    assert!((buf[6] + 0.75).abs() <= 1.0e-6);

    gate.set_muted(true);
    let mut mute_step = [1.0_f32; 4];
    gate.process_in_place(&mut mute_step);
    assert!(mute_step.iter().all(|&s| s == 0.0));

    gate.set_muted(false);
    let mut unmute_step = [f32::NAN, 0.8_f32, f32::INFINITY, -0.4_f32];
    gate.process_in_place(&mut unmute_step);
    assert_eq!(unmute_step[0], 0.0);
    assert!((unmute_step[1] - 0.8).abs() <= 1.0e-6);
    assert_eq!(unmute_step[2], 0.0);
    assert!((unmute_step[3] + 0.4).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn flush_denormal_helper_enforces_threshold_and_finiteness() {
    assert_eq!(flush_denormal_f32(f32::NAN), 0.0);
    assert_eq!(flush_denormal_f32(f32::INFINITY), 0.0);
    assert_eq!(flush_denormal_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(flush_denormal_f32(9.9e-31_f32), 0.0);
    assert_eq!(flush_denormal_f32(-9.9e-31_f32), 0.0);
    assert_eq!(flush_denormal_f32(f32::MIN_POSITIVE * 0.5), 0.0);
    assert_eq!(flush_denormal_f32(0.0_f32), 0.0);
    assert_eq!(flush_denormal_f32(-0.0_f32), 0.0);
    assert_eq!(flush_denormal_f32(1.0e-30_f32), 1.0e-30_f32);
    assert_eq!(flush_denormal_f32(-0.25_f32), -0.25_f32);
}

#[test]
fn parameter_boundaries_and_empty_buffers() -> Result<(), AdrDspError> {
    let valid_min_sr = AdrBeepConfig {
        sample_rate_hz: MIN_SAMPLE_RATE_HZ,
        tone_freq_hz: 1_000.0,
        beep_duration_ms: 0.001,
        gain_linear: 0.5,
        ramp_ms: 0.0,
    };
    let mut min_gen = AdrCueBeepGenerator::new(valid_min_sr)?;
    let mut empty: [f32; 0] = [];
    min_gen.trigger(CueBeepKind::Countdown);
    min_gen.render_add(&mut empty);
    assert!(min_gen.is_playing());
    let mut one = [0.0_f32; 1];
    min_gen.render_add(&mut one);
    assert!(!min_gen.is_playing());

    let valid_max_sr = AdrBeepConfig {
        sample_rate_hz: MAX_SAMPLE_RATE_HZ,
        tone_freq_hz: MAX_SAMPLE_RATE_HZ * 0.5 - 1.0,
        beep_duration_ms: 1.0,
        gain_linear: 1.0,
        ramp_ms: 0.1,
    };
    assert!(AdrCueBeepGenerator::new(valid_max_sr).is_ok());

    for sr in [
        MIN_SAMPLE_RATE_HZ - 0.5,
        MAX_SAMPLE_RATE_HZ + 1.0,
        0.0,
        -48_000.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let cfg = AdrBeepConfig {
            sample_rate_hz: sr,
            ..AdrBeepConfig::default()
        };
        assert_eq!(
            AdrCueBeepGenerator::new(cfg).err(),
            Some(AdrDspError::InvalidSampleRate)
        );
        assert_eq!(
            PreRollMuteEnvelope::new(sr, 5.0).err(),
            Some(AdrDspError::InvalidSampleRate)
        );
    }

    for freq in [
        0.0,
        -100.0,
        24_000.0,
        24_001.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let cfg = AdrBeepConfig {
            sample_rate_hz: 48_000.0,
            tone_freq_hz: freq,
            ..AdrBeepConfig::default()
        };
        assert_eq!(
            AdrCueBeepGenerator::new(cfg).err(),
            Some(AdrDspError::InvalidToneFrequency)
        );
    }

    for dur in [0.0, -5.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let cfg = AdrBeepConfig {
            beep_duration_ms: dur,
            ..AdrBeepConfig::default()
        };
        assert_eq!(
            AdrCueBeepGenerator::new(cfg).err(),
            Some(AdrDspError::InvalidDuration)
        );
    }

    for ramp in [-0.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            PreRollMuteEnvelope::new(48_000.0, ramp).err(),
            Some(AdrDspError::InvalidDuration)
        );
    }

    assert!(LipSyncAlignDelay::new(0).is_ok());
    assert!(LipSyncAlignDelay::new(MAX_ALIGN_DELAY_SAMPLES).is_ok());
    assert_eq!(
        LipSyncAlignDelay::new(MAX_ALIGN_DELAY_SAMPLES + 1).err(),
        Some(AdrDspError::DelayOutOfRange {
            max: MAX_ALIGN_DELAY_SAMPLES,
        })
    );
    assert_eq!(
        LipSyncAlignDelay::new(usize::MAX).err(),
        Some(AdrDspError::DelayOutOfRange {
            max: MAX_ALIGN_DELAY_SAMPLES,
        })
    );

    let mut gate = PreRollMuteEnvelope::new(48_000.0, 5.0)?;
    gate.process_in_place(&mut empty);
    let mut delay = LipSyncAlignDelay::new(64)?;
    delay.process_in_place(&mut empty);

    let err_msg = AdrDspError::DelayOutOfRange {
        max: MAX_ALIGN_DELAY_SAMPLES,
    }
    .to_string();
    assert!(err_msg.contains(&MAX_ALIGN_DELAY_SAMPLES.to_string()));
    assert!(!AdrDspError::InvalidSampleRate.to_string().is_empty());
    assert!(!AdrDspError::InvalidToneFrequency.to_string().is_empty());
    assert!(!AdrDspError::InvalidDuration.to_string().is_empty());
    Ok(())
}

#[test]
fn align_delay_impulse_latency_ring_wrap_and_sanitization() -> Result<(), AdrDspError> {
    let mut delay = LipSyncAlignDelay::new(0)?;
    let mut dirty_zero = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-35_f32, 0.9_f32];
    delay.process_in_place(&mut dirty_zero);
    assert_eq!(dirty_zero[0], 0.0);
    assert_eq!(dirty_zero[1], 0.0);
    assert_eq!(dirty_zero[2], 0.0);
    assert_eq!(dirty_zero[3], 0.0);
    assert!((dirty_zero[4] - 0.9).abs() <= 1.0e-7);

    delay.reset();
    let target_delay = 25_usize;
    delay.set_delay_samples(target_delay)?;
    let mut advance = [0.0_f32; 128];
    let mut written = 0_usize;
    let prefill = MAX_ALIGN_DELAY_SAMPLES - 10;
    while written < prefill {
        let len = advance.len().min(prefill - written);
        delay.process_in_place(&mut advance[..len]);
        written += len;
    }

    let mut impulse_stream = [0.0_f32; 64];
    impulse_stream[0] = 1.0;
    impulse_stream[1] = f32::NAN;
    impulse_stream[2] = f32::INFINITY;
    impulse_stream[3] = 1.0e-36_f32;
    impulse_stream[4] = -0.5;
    assert_no_alloc(|| {
        delay.process_in_place(&mut impulse_stream);
    });

    for (idx, &sample) in impulse_stream.iter().enumerate() {
        if idx == target_delay {
            assert_eq!(sample, 1.0);
        } else if idx == target_delay + 4 {
            assert_eq!(sample, -0.5);
        } else {
            assert_eq!(sample, 0.0);
        }
    }

    delay.set_delay_samples(0)?;
    let mut direct = [0.75_f32, -0.25_f32];
    delay.process_in_place(&mut direct);
    assert_eq!(direct, [0.75, -0.25]);
    Ok(())
}

#[test]
fn align_delay_chunked_streaming_impulse_precision() -> Result<(), AdrDspError> {
    let latency = 4_096_usize;
    let mut delay = LipSyncAlignDelay::new(latency)?;
    let total = 4_300_usize;
    let mut output = vec![0.0_f32; total];
    output[11] = 1.0;

    let chunk_sizes = [13_usize, 64, 197, 512];
    let mut pos = 0_usize;
    let mut i = 0_usize;
    while pos < total {
        let len = chunk_sizes[i % chunk_sizes.len()].min(total - pos);
        assert_no_alloc(|| {
            delay.process_in_place(&mut output[pos..pos + len]);
        });
        pos += len;
        i += 1;
    }

    for (idx, &sample) in output.iter().enumerate() {
        if idx == 11 + latency {
            assert_eq!(sample, 1.0);
        } else {
            assert_eq!(sample, 0.0);
        }
    }
    Ok(())
}

#[test]
fn end_to_end_rt_chain_zero_alloc_and_exact_delay() -> Result<(), AdrDspError> {
    let cfg = AdrBeepConfig {
        sample_rate_hz: 48_000.0,
        tone_freq_hz: 1_000.0,
        beep_duration_ms: 20.0,
        gain_linear: 0.5,
        ramp_ms: 2.0,
    };
    let delay_samples = 64_usize;
    let mut gen = AdrCueBeepGenerator::new(cfg)?;
    let mut gate = PreRollMuteEnvelope::new(cfg.sample_rate_hz, 5.0)?;
    let mut delay = LipSyncAlignDelay::new(delay_samples)?;

    let mut dry_ref = [0.0_f32; 1200];
    gen.trigger(CueBeepKind::RecordIn);
    gen.render_add(&mut dry_ref);

    let mut wet = [0.0_f32; 1200];
    gen.trigger(CueBeepKind::RecordIn);
    assert_no_alloc(|| {
        for block in wet.chunks_mut(128) {
            gen.render_add(block);
            gate.process_in_place(block);
            delay.process_in_place(block);
        }
    });

    assert!(wet.iter().all(|s| s.is_finite()));
    assert!(wet[..delay_samples].iter().all(|&s| s == 0.0));
    for idx in 0..(dry_ref.len() - delay_samples) {
        assert!((wet[idx + delay_samples] - dry_ref[idx]).abs() <= 1.0e-6);
    }

    gate.set_muted(true);
    let mut muted_tail = [0.5_f32; 512];
    assert_no_alloc(|| {
        gate.process_in_place(&mut muted_tail);
        delay.process_in_place(&mut muted_tail);
    });
    assert!(muted_tail.iter().all(|s| s.is_finite()));
    assert_eq!(muted_tail[muted_tail.len() - 1], 0.0);
    Ok(())
}
