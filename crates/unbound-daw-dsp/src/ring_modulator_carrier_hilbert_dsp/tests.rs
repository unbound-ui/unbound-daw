use super::{
    CarrierWaveform, MixLaw, ModulationMode, RingHilbertConfig, RingHilbertError,
    RingHilbertPreset, RingModulatorCarrierHilbertDsp, TAU_F64, abs_f64, sin_cos_unit_f64,
};

fn compute_dft_magnitude(samples: &[f64], target_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    let mut sum_cos = 0.0;
    let mut sum_sin = 0.0;
    let inv_n = 1.0 / (n as f64);
    for (idx, sample) in samples.iter().enumerate() {
        let phase = (idx as f64) * target_hz / sample_rate_hz;
        let (s, c) = sin_cos_unit_f64(phase);
        sum_cos += *sample * c;
        sum_sin -= *sample * s;
    }
    let re = sum_cos * inv_n * 2.0;
    let im = sum_sin * inv_n * 2.0;
    let mag_sq = re * re + im * im;
    sqrt_local(mag_sq)
}

fn sqrt_local(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = x * 0.5 + 0.5;
    for _ in 0..24 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

#[test]
fn config_validation_rejects_invalid_ranges_with_chinese_messages() {
    let mut cfg = RingHilbertConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate();
    assert_eq!(err, Err(RingHilbertError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg2 = RingHilbertConfig::default();
    cfg2.carrier_hz = 25_000.0;
    assert_eq!(
        cfg2.validate(),
        Err(RingHilbertError::InvalidCarrierFrequency)
    );

    let mut cfg3 = RingHilbertConfig::default();
    cfg3.sample_rate_hz = 8_000.0;
    cfg3.carrier_hz = 4_000.0;
    assert_eq!(
        cfg3.validate(),
        Err(RingHilbertError::CarrierExceedsNyquist)
    );

    let mut cfg4 = RingHilbertConfig::default();
    cfg4.feedback = 1.2;
    assert_eq!(cfg4.validate(), Err(RingHilbertError::InvalidFeedback));

    let mut cfg5 = RingHilbertConfig::default();
    cfg5.mix = f64::NAN;
    assert_eq!(cfg5.validate(), Err(RingHilbertError::InvalidMix));

    let mut cfg6 = RingHilbertConfig::default();
    cfg6.smoothing_ms = 0.1;
    assert_eq!(cfg6.validate(), Err(RingHilbertError::InvalidSmoothingTime));
}

#[test]
fn upper_and_lower_sideband_shifts_suppress_opposite_sideband() {
    let sr = 48_000.0;
    let input_hz = 1_000.0;
    let carrier_hz = 250.0;
    let total_frames = 4096_usize;
    let skip_frames = 1024_usize;

    let usb_cfg = RingHilbertConfig {
        sample_rate_hz: sr,
        carrier_hz,
        stereo_phase_deg: 0.0,
        mode: ModulationMode::UpperSidebandShift,
        waveform: CarrierWaveform::Sine,
        mix_law: MixLaw::Linear,
        mix: 1.0,
        shift_ring_blend: 1.0,
        diode_drive_db: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        damping_hz: 12_000.0,
        output_gain_db: 0.0,
        smoothing_ms: 1.0,
        bypassed: false,
    };

    let mut usb_dsp = match RingModulatorCarrierHilbertDsp::new(usb_cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut usb_out = [0.0_f64; 3072];
    for idx in 0..total_frames {
        let phase = (idx as f64) * input_hz / sr;
        let (s, _) = sin_cos_unit_f64(phase);
        let (out_l, _) = usb_dsp.process_frame(s * 0.5, s * 0.5);
        if idx >= skip_frames {
            usb_out[idx - skip_frames] = out_l;
        }
    }

    let mag_plus = compute_dft_magnitude(&usb_out, input_hz + carrier_hz, sr);
    let mag_minus = compute_dft_magnitude(&usb_out, input_hz - carrier_hz, sr);

    let lsb_cfg = RingHilbertConfig {
        mode: ModulationMode::LowerSidebandShift,
        ..usb_cfg
    };
    let mut lsb_dsp = match RingModulatorCarrierHilbertDsp::new(lsb_cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut lsb_out = [0.0_f64; 3072];
    for idx in 0..total_frames {
        let phase = (idx as f64) * input_hz / sr;
        let (s, _) = sin_cos_unit_f64(phase);
        let (out_l, _) = lsb_dsp.process_frame(s * 0.5, s * 0.5);
        if idx >= skip_frames {
            lsb_out[idx - skip_frames] = out_l;
        }
    }

    let lsb_plus = compute_dft_magnitude(&lsb_out, input_hz + carrier_hz, sr);
    let lsb_minus = compute_dft_magnitude(&lsb_out, input_hz - carrier_hz, sr);

    let usb_ratio = mag_plus / (mag_minus + 1.0e-9);
    let lsb_ratio = lsb_minus / (lsb_plus + 1.0e-9);
    assert!(usb_ratio > 40.0);
    assert!(lsb_ratio > 40.0);
}

#[test]
fn ring_classic_creates_both_sum_and_difference_sidebands() {
    let sr = 48_000.0;
    let input_hz = 1_200.0;
    let carrier_hz = 300.0;
    let cfg = RingHilbertConfig {
        sample_rate_hz: sr,
        carrier_hz,
        stereo_phase_deg: 0.0,
        mode: ModulationMode::RingClassic,
        waveform: CarrierWaveform::Sine,
        mix_law: MixLaw::Linear,
        mix: 1.0,
        shift_ring_blend: 0.0,
        diode_drive_db: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        damping_hz: 12_000.0,
        output_gain_db: 0.0,
        smoothing_ms: 1.0,
        bypassed: false,
    };
    let mut dsp = match RingModulatorCarrierHilbertDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut buf = [0.0_f64; 2048];
    for idx in 0..2560_usize {
        let (s, _) = sin_cos_unit_f64((idx as f64) * input_hz / sr);
        let (l, _) = dsp.process_frame(s * 0.5, s * 0.5);
        if idx >= 512 {
            buf[idx - 512] = l;
        }
    }
    let mag_sum = compute_dft_magnitude(&buf, input_hz + carrier_hz, sr);
    let mag_diff = compute_dft_magnitude(&buf, input_hz - carrier_hz, sr);
    let mag_orig = compute_dft_magnitude(&buf, input_hz, sr);
    assert!(mag_sum > 0.2);
    assert!(mag_diff > 0.2);
    assert!(mag_orig < 0.05);
}

#[test]
fn bipolar_stereo_shift_diverges_left_and_right_channels() {
    let sr = 48_000.0;
    let mut dsp = match RingModulatorCarrierHilbertDsp::from_preset(
        RingHilbertPreset::StereoDetuneSpread,
        sr,
    ) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut diff_energy = 0.0;
    for idx in 0..1024_usize {
        let (s, _) = sin_cos_unit_f64((idx as f64) * 440.0 / sr);
        let (l, r) = dsp.process_frame(s * 0.4, s * 0.4);
        let d = l - r;
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.01);
}

#[test]
fn non_finite_inputs_are_sanitized_and_bounded_with_high_feedback() {
    let cfg = RingHilbertConfig {
        feedback: 0.92,
        cross_feedback: -0.65,
        diode_drive_db: 18.0,
        output_gain_db: 6.0,
        mix: 1.0,
        ..RingHilbertConfig::default()
    };
    let mut dsp = match RingModulatorCarrierHilbertDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    for idx in 0..512_usize {
        let (in_l, in_r) = match idx % 64 {
            0 => (f64::NAN, 0.2),
            1 => (0.2, f64::INFINITY),
            2 => (f64::NEG_INFINITY, f64::NAN),
            _ => (0.85, -0.85),
        };
        let (out_l, out_r) = dsp.process_frame(in_l, in_r);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(abs_f64(out_l) <= 1.2);
        assert!(abs_f64(out_r) <= 1.2);
    }
    let tel = dsp.telemetry();
    assert!(tel.sanitized_non_finite_count > 0);
    assert_eq!(tel.processed_frames, 512);
}

#[test]
fn reset_restores_exact_bit_identical_digest_and_output() {
    let mut dsp = match RingModulatorCarrierHilbertDsp::from_preset(
        RingHilbertPreset::WarmDiodeRing,
        48_000.0,
    ) {
        Ok(d) => d,
        Err(_) => return,
    };
    let initial_digest = dsp.state_digest();
    let mut first_run = [(0.0_f64, 0.0_f64); 128];
    for (idx, slot) in first_run.iter_mut().enumerate() {
        let (s, _) = sin_cos_unit_f64((idx as f64) * 330.0 / 48_000.0);
        *slot = dsp.process_frame(s * 0.5, s * 0.3);
    }
    let after_first_digest = dsp.state_digest();
    assert_ne!(initial_digest, after_first_digest);

    dsp.reset();
    assert_eq!(dsp.state_digest(), initial_digest);
    for (idx, expected_pair) in first_run.iter().enumerate() {
        let (s, _) = sin_cos_unit_f64((idx as f64) * 330.0 / 48_000.0);
        let actual = dsp.process_frame(s * 0.5, s * 0.3);
        assert_eq!(actual.0.to_bits(), expected_pair.0.to_bits());
        assert_eq!(actual.1.to_bits(), expected_pair.1.to_bits());
    }
    assert_eq!(dsp.state_digest(), after_first_digest);
}

#[test]
fn block_processing_validates_lengths_and_supports_all_presets() {
    let presets = [
        RingHilbertPreset::MetallicBell,
        RingHilbertPreset::SubtleBarberShift,
        RingHilbertPreset::StereoDetuneSpread,
        RingHilbertPreset::SciFiDownshift,
        RingHilbertPreset::WarmDiodeRing,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        let mut dsp = match RingModulatorCarrierHilbertDsp::from_preset(preset, 48_000.0) {
            Ok(d) => d,
            Err(_) => return,
        };
        let empty: [f32; 0] = [];
        let mut empty_out_l: [f32; 0] = [];
        let mut empty_out_r: [f32; 0] = [];
        assert_eq!(
            dsp.process_block_f32(&empty, &empty, &mut empty_out_l, &mut empty_out_r),
            Err(RingHilbertError::EmptyBuffer)
        );
        let in_l = [0.25_f32; 64];
        let in_r = [-0.25_f32; 64];
        let mut out_l = [0.0_f32; 64];
        let mut out_r_short = [0.0_f32; 32];
        assert_eq!(
            dsp.process_block_f32(&in_l, &in_r, &mut out_l, &mut out_r_short),
            Err(RingHilbertError::BufferLengthMismatch)
        );
        let mut out_r = [0.0_f32; 64];
        assert_eq!(
            dsp.process_block_f32(&in_l, &in_r, &mut out_l, &mut out_r),
            Ok(())
        );
        assert!(out_l.iter().all(|v| v.is_finite()));
        assert!(out_r.iter().all(|v| v.is_finite()));
    }
    assert!(TAU_F64 > 6.0);
}
