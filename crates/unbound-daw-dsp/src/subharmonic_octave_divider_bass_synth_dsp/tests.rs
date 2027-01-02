use super::{
    PhaseLockState, SubharmonicDividerConfig, SubharmonicDividerError, SubharmonicOctaveDividerDsp,
    SubharmonicWaveform, abs_f64, db_to_linear, exp_f64, linear_to_db, ln_f64, sin_cos_f64,
    sqrt_f64,
};

const TEST_SR: f64 = 48_000.0;
const TEST_TAU: f64 = core::f64::consts::TAU;

fn goertzel_magnitude(samples: &[f64], sample_rate_hz: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TEST_TAU * target_hz / sample_rate_hz;
    let (_, cos_w) = sin_cos_f64(omega);
    let coeff = 2.0 * cos_w;
    let mut s_prev = 0.0;
    let mut s_prev2 = 0.0;
    let mut i = 0;
    while i < n {
        let s = samples[i] + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
        i += 1;
    }
    let power = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    let safe_power = if power > 0.0 { power } else { 0.0 };
    2.0 * sqrt_f64(safe_power) / (n as f64)
}

fn rms_level(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    let mut i = 0;
    while i < samples.len() {
        sum_sq += samples[i] * samples[i];
        i += 1;
    }
    sqrt_f64(sum_sq / (samples.len() as f64))
}

#[test]
fn config_validation_and_chinese_errors() {
    let base = SubharmonicDividerConfig::default();
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        bad_sr.validate(),
        Err(SubharmonicDividerError::InvalidSampleRate)
    );
    assert!(
        SubharmonicDividerError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut bad_band = base;
    bad_band.detect_low_hz = 200.0;
    bad_band.detect_high_hz = 120.0;
    assert_eq!(
        bad_band.validate(),
        Err(SubharmonicDividerError::InvalidDetectBand)
    );
    assert!(
        SubharmonicDividerError::InvalidDetectBand
            .message()
            .contains("频带")
    );

    let mut bad_hp = base;
    bad_hp.subsonic_hp_hz = 5.0;
    assert_eq!(
        bad_hp.validate(),
        Err(SubharmonicDividerError::InvalidSubsonicHighpass)
    );

    let mut bad_lp = base;
    bad_lp.sub_lowpass_hz = 20.0;
    assert_eq!(
        bad_lp.validate(),
        Err(SubharmonicDividerError::InvalidSubLowpass)
    );

    let mut bad_pll = base;
    bad_pll.pll_bandwidth_hz = 100.0;
    assert_eq!(
        bad_pll.validate(),
        Err(SubharmonicDividerError::InvalidPllBandwidth)
    );

    let mut bad_phase = base;
    bad_phase.phase_offset_deg = 220.0;
    assert_eq!(
        bad_phase.validate(),
        Err(SubharmonicDividerError::InvalidPhaseOffset)
    );

    let mut bad_env = base;
    bad_env.attack_ms = 0.0;
    assert_eq!(
        bad_env.validate(),
        Err(SubharmonicDividerError::InvalidEnvelopeTime)
    );

    let mut bad_gate = base;
    bad_gate.gate_threshold_db = 6.0;
    assert_eq!(
        bad_gate.validate(),
        Err(SubharmonicDividerError::InvalidGateThreshold)
    );

    let mut bad_gain = base;
    bad_gain.sub1_gain = -0.1;
    assert_eq!(
        bad_gain.validate(),
        Err(SubharmonicDividerError::InvalidMixGain)
    );

    let mut bad_drive = base;
    bad_drive.drive = 1.5;
    assert_eq!(
        bad_drive.validate(),
        Err(SubharmonicDividerError::InvalidDrive)
    );

    let mut bad_trim = base;
    bad_trim.output_trim_db = 18.0;
    assert_eq!(
        bad_trim.validate(),
        Err(SubharmonicDividerError::InvalidOutputTrim)
    );

    assert_eq!(SubharmonicWaveform::PureSine.label_zh(), "纯净正弦波");
    assert_eq!(SubharmonicWaveform::WarmTriangle.label_zh(), "温暖三角波");
    assert_eq!(SubharmonicWaveform::AnalogPulse.label_zh(), "模拟软脉冲");
    assert_eq!(PhaseLockState::Unlocked.label_zh(), "未锁定");
    assert_eq!(PhaseLockState::Acquiring.label_zh(), "捕获中");
    assert_eq!(PhaseLockState::Locked.label_zh(), "已锁定");
}

#[test]
fn core_math_primitives_accuracy() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(144.0) - 12.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-11);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-11);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-12);

    let (s_half, c_half) = sin_cos_f64(core::f64::consts::FRAC_PI_6);
    assert!(abs_f64(s_half - 0.5) < 1.0e-12);
    assert!(abs_f64(c_half - sqrt_f64(3.0) * 0.5) < 1.0e-12);

    let db_val = -12.0;
    let lin = db_to_linear(db_val);
    assert!(abs_f64(linear_to_db(lin) - db_val) < 1.0e-9);
}

#[test]
fn sub1_octave_divider_locks_and_synthesizes_half_frequency() {
    let cfg = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 1.0,
        sub2_gain: 0.0,
        drive: 0.0,
        detect_low_hz: 50.0,
        detect_high_hz: 240.0,
        subsonic_hp_hz: 20.0,
        sub_lowpass_hz: 160.0,
        ..SubharmonicDividerConfig::default()
    };

    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let fundamental_hz = 120.0;
    let mut tail = [0.0_f64; 4_800];
    let warmup = 9_600;
    let total = warmup + tail.len();
    let mut i = 0;
    while i < total {
        let phase = TEST_TAU * fundamental_hz * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let step = dsp.process_sample(x * 0.6);
        assert!(step.is_ok());
        let Ok(y) = step else {
            return;
        };
        if i >= warmup {
            tail[i - warmup] = y;
        }
        i += 1;
    }

    let tel = dsp.telemetry();
    assert!(dsp.is_locked());
    assert_eq!(tel.lock_state, PhaseLockState::Locked);
    assert!(abs_f64(tel.detected_fundamental_hz - 120.0) < 2.0);
    assert!(abs_f64(tel.sub1_frequency_hz - 60.0) < 1.0);
    assert!(tel.lock_confidence > 0.6);

    let mag_60 = goertzel_magnitude(&tail, TEST_SR, 60.0);
    let mag_120 = goertzel_magnitude(&tail, TEST_SR, 120.0);
    let mag_90 = goertzel_magnitude(&tail, TEST_SR, 90.0);
    assert!(mag_60 > 0.15);
    assert!(mag_60 > mag_120 * 5.0);
    assert!(mag_60 > mag_90 * 5.0);
}

#[test]
fn sub2_octave_divider_synthesizes_quarter_frequency() {
    let cfg = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 0.0,
        sub2_gain: 1.0,
        drive: 0.0,
        detect_low_hz: 60.0,
        detect_high_hz: 260.0,
        subsonic_hp_hz: 16.0,
        sub_lowpass_hz: 120.0,
        ..SubharmonicDividerConfig::default()
    };

    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let fundamental_hz = 160.0;
    let mut tail = [0.0_f64; 4_800];
    let warmup = 9_600;
    let total = warmup + tail.len();
    let mut i = 0;
    while i < total {
        let phase = TEST_TAU * fundamental_hz * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let step = dsp.process_sample(x * 0.6);
        assert!(step.is_ok());
        let Ok(y) = step else {
            return;
        };
        if i >= warmup {
            tail[i - warmup] = y;
        }
        i += 1;
    }

    let tel = dsp.telemetry();
    assert!(dsp.is_locked());
    assert!(abs_f64(tel.sub2_frequency_hz - 40.0) < 1.0);

    let mag_40 = goertzel_magnitude(&tail, TEST_SR, 40.0);
    let mag_80 = goertzel_magnitude(&tail, TEST_SR, 80.0);
    let mag_160 = goertzel_magnitude(&tail, TEST_SR, 160.0);
    assert!(mag_40 > 0.12);
    assert!(mag_40 > mag_80 * 4.0);
    assert!(mag_40 > mag_160 * 4.0);
}

#[test]
fn phase_offset_180_deg_inverts_subharmonic_polarity() {
    let cfg_zero = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 1.0,
        sub2_gain: 0.0,
        drive: 0.0,
        phase_offset_deg: 0.0,
        ..SubharmonicDividerConfig::default()
    };

    let cfg_inv = SubharmonicDividerConfig {
        phase_offset_deg: 180.0,
        ..cfg_zero
    };

    let created_zero = SubharmonicOctaveDividerDsp::new(cfg_zero);
    let created_inv = SubharmonicOctaveDividerDsp::new(cfg_inv);
    assert!(created_zero.is_ok());
    assert!(created_inv.is_ok());
    let (Ok(mut dsp_zero), Ok(mut dsp_inv)) = (created_zero, created_inv) else {
        return;
    };

    let mut sum_diff = 0.0;
    let mut sum_energy = 0.0;
    let mut i = 0;
    while i < 12_000 {
        let phase = TEST_TAU * 100.0 * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let r0 = dsp_zero.process_sample(x * 0.5);
        let r1 = dsp_inv.process_sample(x * 0.5);
        assert!(r0.is_ok());
        assert!(r1.is_ok());
        let (Ok(y0), Ok(y1)) = (r0, r1) else {
            return;
        };
        if i >= 6_000 {
            sum_diff += abs_f64(y0 + y1);
            sum_energy += abs_f64(y0);
        }
        i += 1;
    }

    assert!(sum_energy > 100.0);
    assert!(sum_diff < 1.0e-6);
}

#[test]
fn noise_gate_suppresses_low_level_floor_and_unlocks() {
    let cfg = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 1.0,
        sub2_gain: 0.5,
        gate_threshold_db: -30.0,
        ..SubharmonicDividerConfig::default()
    };

    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let quiet_amp = db_to_linear(-50.0);
    let mut tail = [0.0_f64; 2_400];
    let mut i = 0;
    while i < 7_200 {
        let phase = TEST_TAU * 110.0 * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let step = dsp.process_sample(x * quiet_amp);
        assert!(step.is_ok());
        let Ok(y) = step else {
            return;
        };
        if i >= 4_800 {
            tail[i - 4_800] = y;
        }
        i += 1;
    }

    let rms = rms_level(&tail);
    let tel = dsp.telemetry();
    assert!(rms < 1.0e-6);
    assert_eq!(tel.lock_state, PhaseLockState::Unlocked);
    assert!(tel.gate_openness < 1.0e-4);
}

#[test]
fn envelope_follower_tracks_burst_and_decays_in_silence() {
    let cfg = SubharmonicDividerConfig {
        dry_gain: 0.0,
        sub1_gain: 1.0,
        ..SubharmonicDividerConfig::preset_kick_punch(TEST_SR)
    };

    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let mut active_buf = [0.0_f64; 2_400];
    let mut silent_buf = [0.0_f64; 2_400];
    let mut i = 0;
    while i < 9_600 {
        let phase = TEST_TAU * 100.0 * (i as f64) / TEST_SR;
        let (s, _) = sin_cos_f64(phase);
        let step = dsp.process_sample(s * 0.7);
        assert!(step.is_ok());
        let Ok(y) = step else {
            return;
        };
        if i >= 7_200 {
            active_buf[i - 7_200] = y;
        }
        i += 1;
    }

    let mut j = 0;
    while j < 19_200 {
        let step = dsp.process_sample(0.0);
        assert!(step.is_ok());
        let Ok(y) = step else {
            return;
        };
        if j >= 16_800 {
            silent_buf[j - 16_800] = y;
        }
        j += 1;
    }

    let active_rms = rms_level(&active_buf);
    let silent_rms = rms_level(&silent_buf);
    assert!(active_rms > 0.15);
    assert!(silent_rms < active_rms * 0.01);
}

#[test]
fn waveform_and_warm_drive_produce_harmonic_overtones() {
    let cfg_sine = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 1.0,
        sub2_gain: 0.0,
        drive: 0.0,
        sub_lowpass_hz: 320.0,
        waveform: SubharmonicWaveform::PureSine,
        ..SubharmonicDividerConfig::default()
    };

    let cfg_pulse = SubharmonicDividerConfig {
        drive: 0.9,
        waveform: SubharmonicWaveform::AnalogPulse,
        ..cfg_sine
    };

    let created_sine = SubharmonicOctaveDividerDsp::new(cfg_sine);
    let created_pulse = SubharmonicOctaveDividerDsp::new(cfg_pulse);
    assert!(created_sine.is_ok());
    assert!(created_pulse.is_ok());
    let (Ok(mut dsp_sine), Ok(mut dsp_pulse)) = (created_sine, created_pulse) else {
        return;
    };

    let mut buf_sine = [0.0_f64; 4_800];
    let mut buf_pulse = [0.0_f64; 4_800];
    let warmup = 9_600;
    let mut i = 0;
    while i < warmup + 4_800 {
        let phase = TEST_TAU * 120.0 * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let rs = dsp_sine.process_sample(x * 0.7);
        let rp = dsp_pulse.process_sample(x * 0.7);
        assert!(rs.is_ok());
        assert!(rp.is_ok());
        let (Ok(ys), Ok(yp)) = (rs, rp) else {
            return;
        };
        if i >= warmup {
            buf_sine[i - warmup] = ys;
            buf_pulse[i - warmup] = yp;
        }
        i += 1;
    }

    let sine_3rd = goertzel_magnitude(&buf_sine, TEST_SR, 180.0);
    let pulse_3rd = goertzel_magnitude(&buf_pulse, TEST_SR, 180.0);
    assert!(pulse_3rd > sine_3rd * 5.0);
    assert!(pulse_3rd > 0.01);
}

#[test]
fn subsonic_highpass_attenuates_ultra_low_output() {
    let cfg_low_hp = SubharmonicDividerConfig {
        sample_rate_hz: TEST_SR,
        dry_gain: 0.0,
        sub1_gain: 0.0,
        sub2_gain: 1.0,
        drive: 0.0,
        detect_low_hz: 40.0,
        detect_high_hz: 200.0,
        subsonic_hp_hz: 12.0,
        sub_lowpass_hz: 140.0,
        ..SubharmonicDividerConfig::default()
    };

    let cfg_high_hp = SubharmonicDividerConfig {
        subsonic_hp_hz: 60.0,
        ..cfg_low_hp
    };

    let created_low = SubharmonicOctaveDividerDsp::new(cfg_low_hp);
    let created_high = SubharmonicOctaveDividerDsp::new(cfg_high_hp);
    assert!(created_low.is_ok());
    assert!(created_high.is_ok());
    let (Ok(mut dsp_low), Ok(mut dsp_high)) = (created_low, created_high) else {
        return;
    };

    let mut tail_low = [0.0_f64; 4_800];
    let mut tail_high = [0.0_f64; 4_800];
    let warmup = 9_600;
    let mut i = 0;
    while i < warmup + 4_800 {
        let phase = TEST_TAU * 100.0 * (i as f64) / TEST_SR;
        let (x, _) = sin_cos_f64(phase);
        let rl = dsp_low.process_sample(x * 0.6);
        let rh = dsp_high.process_sample(x * 0.6);
        assert!(rl.is_ok());
        assert!(rh.is_ok());
        let (Ok(yl), Ok(yh)) = (rl, rh) else {
            return;
        };
        if i >= warmup {
            tail_low[i - warmup] = yl;
            tail_high[i - warmup] = yh;
        }
        i += 1;
    }

    let mag_low = goertzel_magnitude(&tail_low, TEST_SR, 25.0);
    let mag_high = goertzel_magnitude(&tail_high, TEST_SR, 25.0);
    assert!(mag_low > mag_high * 4.0);
}

#[test]
fn stereo_processing_keeps_subharmonic_mono_coherent() {
    let cfg = SubharmonicDividerConfig {
        dry_gain: 0.0,
        sub1_gain: 1.0,
        sub2_gain: 0.3,
        ..SubharmonicDividerConfig::preset_bass_foundation(TEST_SR)
    };

    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let mut left = [0.0_f64; 1_024];
    let mut right = [0.0_f64; 1_024];
    let mut i = 0;
    while i < left.len() {
        let phase = TEST_TAU * 110.0 * (i as f64) / TEST_SR;
        let (s, _) = sin_cos_f64(phase);
        left[i] = s * 0.8;
        right[i] = s * 0.2;
        i += 1;
    }

    let res = dsp.process_stereo_block(&mut left, &mut right);
    assert!(res.is_ok());

    let mut max_lr_diff = 0.0;
    let mut j = 0;
    while j < left.len() {
        let d = abs_f64(left[j] - right[j]);
        if d > max_lr_diff {
            max_lr_diff = d;
        }
        j += 1;
    }
    assert!(max_lr_diff < 1.0e-12);

    let mut short = [0.0_f64; 16];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut short),
        Err(SubharmonicDividerError::BufferLengthMismatch)
    );
}

#[test]
fn non_finite_sanitization_and_strict_mode_rejection() {
    let cfg = SubharmonicDividerConfig::default();
    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let r_nan = dsp.process_sample(f64::NAN);
    let r_inf = dsp.process_sample(f64::INFINITY);
    let r_denorm = dsp.process_sample(1.0e-300);
    assert!(r_nan.is_ok());
    assert!(r_inf.is_ok());
    assert!(r_denorm.is_ok());
    let (Ok(y_nan), Ok(y_inf), Ok(y_denorm)) = (r_nan, r_inf, r_denorm) else {
        return;
    };
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(y_denorm.is_finite());
    assert_eq!(dsp.telemetry().sanitized_non_finite_count, 2);

    let strict_cfg = SubharmonicDividerConfig {
        strict_finite_input: true,
        ..cfg
    };
    assert!(dsp.update_config(strict_cfg).is_ok());
    assert_eq!(
        dsp.process_sample(f64::NEG_INFINITY),
        Err(SubharmonicDividerError::NonFiniteInput)
    );
    assert_eq!(
        dsp.process_stereo_sample(0.1, f64::NAN),
        Err(SubharmonicDividerError::NonFiniteInput)
    );
}

#[test]
fn reset_and_bypass_behave_deterministically() {
    let cfg = SubharmonicDividerConfig::preset_cinematic_sub(TEST_SR);
    let created = SubharmonicOctaveDividerDsp::new(cfg);
    assert!(created.is_ok());
    let Ok(mut dsp) = created else {
        return;
    };

    let mut input = [0.0_f64; 512];
    let mut i = 0;
    while i < input.len() {
        let phase = TEST_TAU * 90.0 * (i as f64) / TEST_SR;
        let (s, _) = sin_cos_f64(phase);
        input[i] = s * 0.5;
        i += 1;
    }

    let mut first = [0.0_f64; 512];
    let mut second = [0.0_f64; 512];
    assert!(dsp.process_block(&input, &mut first).is_ok());
    dsp.reset();
    assert_eq!(dsp.telemetry().processed_samples, 0);
    assert!(dsp.process_block(&input, &mut second).is_ok());

    let mut j = 0;
    while j < first.len() {
        assert_eq!(first[j].to_bits(), second[j].to_bits());
        j += 1;
    }

    let bypass_cfg = SubharmonicDividerConfig {
        bypass: true,
        ..cfg
    };
    assert!(dsp.update_config(bypass_cfg).is_ok());
    let mut inplace = input;
    assert!(dsp.process_block_in_place(&mut inplace).is_ok());
    let mut k = 0;
    while k < input.len() {
        assert!(abs_f64(inplace[k] - input[k]) < 1.0e-12);
        k += 1;
    }

    let mut wrong_len = [0.0_f64; 64];
    assert_eq!(
        dsp.process_block(&input, &mut wrong_len),
        Err(SubharmonicDividerError::BufferLengthMismatch)
    );
}
