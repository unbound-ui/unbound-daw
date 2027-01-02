use super::*;

fn abs_diff(a: f32, b: f32) -> f32 {
    if a >= b { a - b } else { b - a }
}

#[test]
fn default_config_is_valid() {
    let cfg = RingModConfig::default();
    assert!(cfg.validate().is_ok());
    let rm = RingModulator::new(cfg);
    assert!(rm.is_ok());
}

#[test]
fn validation_rejects_invalid_params() {
    let mut cfg = RingModConfig::default();
    cfg.sample_rate = 0.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidSampleRate));
    assert_eq!(
        RingModError::InvalidSampleRate.as_str(),
        "采样率必须为有限正数且不超过 384000 Hz"
    );

    cfg = RingModConfig::default();
    cfg.carrier_freq_hz = 24_000.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidCarrierFreq));

    cfg = RingModConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidMix));

    cfg = RingModConfig::default();
    cfg.carrier_depth = -0.1;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidCarrierDepth));

    cfg = RingModConfig::default();
    cfg.output_gain = 10.0;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidOutputGain));

    cfg = RingModConfig::default();
    cfg.stereo_phase_offset = 1.5;
    assert_eq!(cfg.validate(), Err(RingModError::InvalidStereoPhaseOffset));
}

#[test]
fn dry_mix_bypasses_modulation() -> Result<(), RingModError> {
    let cfg = RingModConfig {
        mix: 0.0,
        output_gain: 1.0,
        oversample: OversampleMode::Off,
        ..RingModConfig::default()
    };
    let mut rm = RingModulator::new(cfg)?;
    let input = [0.1_f32, -0.5, 0.75, 0.0, -0.25];
    let mut output = [0.0_f32; 5];
    rm.process_mono_block(&input, &mut output)?;
    for idx in 0..input.len() {
        assert!(abs_diff(input[idx], output[idx]) < 1e-6);
    }
    Ok(())
}

#[test]
fn zero_depth_acts_as_unity_carrier() -> Result<(), RingModError> {
    let cfg = RingModConfig {
        mix: 1.0,
        carrier_depth: 0.0,
        oversample: OversampleMode::Off,
        ..RingModConfig::default()
    };
    let mut rm = RingModulator::new(cfg)?;
    let out = rm.process_sample(0.6);
    assert!(abs_diff(out, 0.6) < 1e-6);
    Ok(())
}

#[test]
fn carrier_waveforms_stay_bounded() {
    let modes = [
        CarrierWaveform::Sine,
        CarrierWaveform::Triangle,
        CarrierWaveform::Sawtooth,
        CarrierWaveform::Square,
    ];
    for wf in modes {
        for i in 0..1024 {
            let phase = (i as f64) / 1024.0;
            let val = sample_carrier(phase, wf);
            assert!(val.is_finite());
            assert!(val >= -1.000_1 && val <= 1.000_1);
        }
    }
}

#[test]
fn sine_accuracy_matches_std() {
    let mut max_err = 0.0_f32;
    for i in 0..1000 {
        let p = (i as f64) / 1000.0;
        let reference = (p * core::f64::consts::TAU).sin() as f32;
        let actual = sin_turns(p);
        let err = abs_diff(reference, actual);
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err < 1e-5);
}

#[test]
fn halfband_dc_gain_is_near_unity() -> Result<(), RingModError> {
    let cfg = RingModConfig {
        carrier_freq_hz: 0.0,
        carrier_depth: 0.0,
        mix: 1.0,
        output_gain: 1.0,
        oversample: OversampleMode::X2,
        ..RingModConfig::default()
    };
    let mut rm = RingModulator::new(cfg)?;
    let mut last = 0.0_f32;
    for _ in 0..64 {
        last = rm.process_sample(1.0);
    }
    assert!(abs_diff(last, 1.0) < 1e-4);
    Ok(())
}

#[test]
fn stereo_phase_offset_separates_channels() -> Result<(), RingModError> {
    let cfg = RingModConfig {
        sample_rate: 48_000.0,
        carrier_freq_hz: 1_000.0,
        waveform: CarrierWaveform::Sine,
        stereo_phase_offset: 0.25,
        oversample: OversampleMode::Off,
        ..RingModConfig::default()
    };
    let mut rm = RingModulator::new(cfg)?;
    let (l, r) = rm.process_stereo_sample(1.0, 1.0);
    assert!(abs_diff(l, 0.0) < 1e-5);
    assert!(abs_diff(r, 1.0) < 1e-5);
    Ok(())
}

#[test]
fn ring_mod_generates_sum_and_difference_energy() -> Result<(), RingModError> {
    let sr = 48_000.0_f32;
    let fin = 1_000.0_f64;
    let fc = 300.0_f32;
    let cfg = RingModConfig {
        sample_rate: sr,
        carrier_freq_hz: fc,
        waveform: CarrierWaveform::Sine,
        mix: 1.0,
        carrier_depth: 1.0,
        output_gain: 1.0,
        oversample: OversampleMode::X2,
        ..RingModConfig::default()
    };
    let mut rm = RingModulator::new(cfg)?;
    let n = 4800_usize;
    let mut out = [0.0_f32; 4800];
    for i in 0..n {
        let t = (i as f64) / (sr as f64);
        let x = (core::f64::consts::TAU * fin * t).sin() as f32;
        out[i] = rm.process_sample(x);
    }

    let corr_energy = |freq: f64| -> f32 {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for i in 1440..n {
            let angle = core::f64::consts::TAU * freq * (i as f64) / (sr as f64);
            re += (out[i] as f64) * angle.cos();
            im += (out[i] as f64) * angle.sin();
        }
        ((re * re + im * im) as f32).sqrt()
    };

    let e_diff = corr_energy(700.0);
    let e_sum = corr_energy(1300.0);
    let e_carrier = corr_energy(1000.0);
    assert!(e_diff > 500.0);
    assert!(e_sum > 500.0);
    assert!(e_carrier < 5.0);
    Ok(())
}

#[test]
fn latency_matches_oversample_mode() -> Result<(), RingModError> {
    let mut rm = RingModulator::new(RingModConfig::default())?;
    assert_eq!(rm.latency_samples(), 7);
    rm.set_oversample(OversampleMode::Off);
    assert_eq!(rm.latency_samples(), 0);
    Ok(())
}

#[test]
fn block_validation_and_reset() -> Result<(), RingModError> {
    let mut rm = RingModulator::new(RingModConfig::default())?;
    let mut short_out = [0.0_f32; 2];
    assert_eq!(
        rm.process_mono_block(&[0.0, 0.1, 0.2], &mut short_out),
        Err(RingModError::InvalidBufferLength)
    );
    let mut bad_out = [0.0_f32; 2];
    assert_eq!(
        rm.process_mono_block(&[0.0, f32::NAN], &mut bad_out),
        Err(RingModError::InvalidSample)
    );
    let _ = rm.process_sample(0.5);
    rm.reset();
    assert_eq!(rm.carrier_phase(), (0.0, 0.0));
    Ok(())
}

#[test]
fn stereo_block_length_mismatch_errors() -> Result<(), RingModError> {
    let mut rm = RingModulator::new(RingModConfig::default())?;
    let mut out_l = [0.0_f32; 2];
    let mut out_r = [0.0_f32; 1];
    assert_eq!(
        rm.process_stereo_block(&[0.1, 0.2], &[0.1, 0.2], &mut out_l, &mut out_r),
        Err(RingModError::InvalidBufferLength)
    );
    Ok(())
}
