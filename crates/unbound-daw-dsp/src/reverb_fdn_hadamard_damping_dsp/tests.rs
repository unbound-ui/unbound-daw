use super::{
    FDN_CHANNELS, FdnReverbConfig, FdnReverbError, HadamardFdnReverbDsp, fwht8_normalized,
    gcd_usize, loop_gain_for_rt60,
};

fn approx_eq_f32(a: f32, b: f32, tol: f32) -> bool {
    let diff = a - b;
    let abs_diff = if diff < 0.0 { -diff } else { diff };
    abs_diff <= tol
}

fn build_reverb(config: FdnReverbConfig) -> HadamardFdnReverbDsp {
    match HadamardFdnReverbDsp::new(config) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化失败: {}", err.message());
            loop {}
        }
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let bad_sr = FdnReverbConfig {
        sample_rate_hz: 4_000.0,
        ..FdnReverbConfig::default()
    };
    assert_eq!(bad_sr.validate(), Err(FdnReverbError::InvalidSampleRate));
    assert!(
        FdnReverbError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let bad_rt_low = FdnReverbConfig {
        rt60_low_s: 0.01,
        ..FdnReverbConfig::default()
    };
    assert_eq!(bad_rt_low.validate(), Err(FdnReverbError::InvalidRt60Low));
    assert!(FdnReverbError::InvalidRt60Low.message().contains("低频"));

    let bad_rt_high = FdnReverbConfig {
        rt60_high_s: 99.0,
        ..FdnReverbConfig::default()
    };
    assert_eq!(bad_rt_high.validate(), Err(FdnReverbError::InvalidRt60High));
    assert!(FdnReverbError::InvalidRt60High.message().contains("高频"));

    let bad_cutoff = FdnReverbConfig {
        damping_crossover_hz: 15_000.0,
        sample_rate_hz: 16_000.0,
        ..FdnReverbConfig::default()
    };
    assert_eq!(
        bad_cutoff.validate(),
        Err(FdnReverbError::InvalidDampingCutoff)
    );
    assert!(
        FdnReverbError::InvalidDampingCutoff
            .message()
            .contains("阻尼")
    );

    let bad_pre_delay = FdnReverbConfig {
        pre_delay_ms: 120.0,
        ..FdnReverbConfig::default()
    };
    assert_eq!(
        bad_pre_delay.validate(),
        Err(FdnReverbError::InvalidPreDelayMs)
    );
    assert!(
        FdnReverbError::InvalidPreDelayMs
            .message()
            .contains("预延迟")
    );

    let bad_wet = FdnReverbConfig {
        wet_mix: 1.5,
        ..FdnReverbConfig::default()
    };
    assert_eq!(bad_wet.validate(), Err(FdnReverbError::InvalidWetMix));
    assert!(FdnReverbError::InvalidWetMix.message().contains("干湿"));

    let bad_width = FdnReverbConfig {
        stereo_width: -0.2,
        ..FdnReverbConfig::default()
    };
    assert_eq!(
        bad_width.validate(),
        Err(FdnReverbError::InvalidStereoWidth)
    );
    assert!(
        FdnReverbError::InvalidStereoWidth
            .message()
            .contains("立体声")
    );
}

#[test]
fn hadamard_matrix_is_orthogonal_and_energy_preserving() {
    let mut vec = [0.2f32, -0.7, 0.5, 1.1, -0.3, 0.8, -0.9, 0.4];
    let mut energy_in = 0.0f32;
    let mut i = 0usize;
    while i < FDN_CHANNELS {
        energy_in += vec[i] * vec[i];
        i += 1;
    }

    let original = vec;
    fwht8_normalized(&mut vec);

    let mut energy_out = 0.0f32;
    i = 0;
    while i < FDN_CHANNELS {
        energy_out += vec[i] * vec[i];
        i += 1;
    }
    assert!(approx_eq_f32(energy_in, energy_out, 1.0e-4));

    fwht8_normalized(&mut vec);
    i = 0;
    while i < FDN_CHANNELS {
        assert!(approx_eq_f32(vec[i], original[i], 1.0e-4));
        i += 1;
    }
}

#[test]
fn coprime_delay_lengths_at_standard_sample_rates() {
    let rates = [44_100.0f32, 48_000.0, 96_000.0];
    let mut r = 0usize;
    while r < rates.len() {
        let cfg = FdnReverbConfig {
            sample_rate_hz: rates[r],
            ..FdnReverbConfig::default()
        };
        let rev = build_reverb(cfg);
        let lengths = rev.delay_lengths();
        let mut i = 0usize;
        while i < FDN_CHANNELS {
            let mut j = i + 1;
            while j < FDN_CHANNELS {
                assert_eq!(gcd_usize(lengths[i], lengths[j]), 1);
                j += 1;
            }
            i += 1;
        }
        r += 1;
    }
}

#[test]
fn rt60_gain_matches_minus_60db_decay_law() {
    let sr = 48_000.0f32;
    let delay = 2_400usize;
    let rt60 = 2.0f32;
    let g = loop_gain_for_rt60(delay, sr, rt60);
    let iterations = (sr * rt60) / (delay as f32);
    let mut decay = 1.0f64;
    let mut step = 0usize;
    while step < (iterations as usize) {
        decay *= g;
        step += 1;
    }
    assert!(decay > 0.00095 && decay < 0.00105);
}

#[test]
fn high_frequency_damping_attenuates_faster_than_low_frequency() {
    let cfg = FdnReverbConfig {
        sample_rate_hz: 48_000.0,
        rt60_low_s: 3.0,
        rt60_high_s: 0.4,
        damping_crossover_hz: 2_500.0,
        pre_delay_ms: 0.0,
        wet_mix: 1.0,
        stereo_width: 1.0,
    };
    let rev = build_reverb(cfg);
    let telemetry = rev.telemetry();
    let mut ch = 0usize;
    while ch < FDN_CHANNELS {
        assert!(telemetry.low_gains[ch] > telemetry.high_gains[ch]);
        assert!(telemetry.low_gains[ch] < 1.0);
        assert!(telemetry.high_gains[ch] > 0.0);
        ch += 1;
    }
}

#[test]
fn pre_delay_and_dry_wet_mix_behave_accurately() {
    let dry_cfg = FdnReverbConfig {
        pre_delay_ms: 0.0,
        wet_mix: 0.0,
        ..FdnReverbConfig::default()
    };
    let mut dry_rev = build_reverb(dry_cfg);
    let (dl, dr) = dry_rev.process_frame(0.75, -0.25);
    assert!(approx_eq_f32(dl, 0.75, 1.0e-6));
    assert!(approx_eq_f32(dr, -0.25, 1.0e-6));

    let pre_cfg = FdnReverbConfig {
        sample_rate_hz: 48_000.0,
        pre_delay_ms: 10.0,
        wet_mix: 1.0,
        ..FdnReverbConfig::default()
    };
    let mut pre_rev = build_reverb(pre_cfg);
    assert_eq!(pre_rev.telemetry().pre_delay_samples, 480);

    let mut frame = 0usize;
    let mut max_early = 0.0f32;
    while frame < 480 {
        let input = if frame == 0 { 1.0 } else { 0.0 };
        let (l, r) = pre_rev.process_frame(input, input);
        let al = if l < 0.0 { -l } else { l };
        let ar = if r < 0.0 { -r } else { r };
        if al > max_early {
            max_early = al;
        }
        if ar > max_early {
            max_early = ar;
        }
        frame += 1;
    }
    assert!(approx_eq_f32(max_early, 0.0, 1.0e-7));
}

#[test]
fn reverb_tail_stays_bounded_and_decays_after_impulse() {
    let cfg = FdnReverbConfig {
        sample_rate_hz: 48_000.0,
        rt60_low_s: 0.6,
        rt60_high_s: 0.3,
        damping_crossover_hz: 2_800.0,
        pre_delay_ms: 0.0,
        wet_mix: 1.0,
        stereo_width: 1.0,
    };
    let mut rev = build_reverb(cfg);

    let mut energy_early = 0.0f32;
    let mut energy_late = 0.0f32;
    let mut idx = 0usize;
    while idx < 24_000 {
        let sample = if idx == 0 { 0.8 } else { 0.0 };
        let (l, r) = rev.process_frame(sample, -sample);
        assert!(l.is_finite() && r.is_finite());
        let e = l * l + r * r;
        if idx >= 1_500 && idx < 6_000 {
            energy_early += e;
        }
        if idx >= 18_000 {
            energy_late += e;
        }
        idx += 1;
    }

    assert!(energy_early > 0.0);
    assert!(energy_late < energy_early * 0.2);
}

#[test]
fn sanitizes_nan_inf_and_denormals_and_resets_cleanly() {
    let mut rev = build_reverb(FdnReverbConfig::default());
    let (l1, r1) = rev.process_frame(f32::NAN, f32::INFINITY);
    let (l2, r2) = rev.process_frame(f32::NEG_INFINITY, 1.0e-35);
    assert!(approx_eq_f32(l1, 0.0, 1.0e-7));
    assert!(approx_eq_f32(r1, 0.0, 1.0e-7));
    assert!(approx_eq_f32(l2, 0.0, 1.0e-7));
    assert!(approx_eq_f32(r2, 0.0, 1.0e-7));
    assert!(rev.telemetry().sanitized_count >= 4);

    let mut f = 0usize;
    while f < 2_000 {
        let _ = rev.process_frame(0.5, -0.5);
        f += 1;
    }
    assert!(rev.telemetry().peak_output > 0.0);

    rev.reset();
    assert_eq!(rev.telemetry().peak_output, 0.0);
    assert_eq!(rev.telemetry().sanitized_count, 0);

    let (zl, zr) = rev.process_frame(0.0, 0.0);
    assert_eq!(zl, 0.0);
    assert_eq!(zr, 0.0);
}

#[test]
fn buffer_processing_rejects_mismatched_lengths() {
    let mut rev = build_reverb(FdnReverbConfig::default());
    let in_l = [0.1f32; 4];
    let in_r = [0.1f32; 3];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    let err = rev.process_stereo_buffers(&in_l, &in_r, &mut out_l, &mut out_r);
    assert_eq!(err, Err(FdnReverbError::BufferLengthMismatch));
}
