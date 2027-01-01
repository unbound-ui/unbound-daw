use core::f64::consts::PI;

use super::{
    BandConfig, BiquadCoeffs, DetectorMode, DynamicEqConfig, DynamicEqError, DynamicEqProcessor,
    DynamicMode, FilterShape, clamp_frequency_hz, compute_dynamic_gain_db, max_bands,
};

fn make_sine_sample(sample_index: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> f64 {
    let phase = 2.0 * PI * freq_hz * (sample_index as f64) / sample_rate_hz;
    amp * phase.sin()
}

fn measure_steady_rms(
    proc: &mut DynamicEqProcessor,
    freq_hz: f64,
    sample_rate_hz: f64,
    amp: f64,
    warmup_samples: usize,
    measure_samples: usize,
) -> f64 {
    let mut idx = 0;
    while idx < warmup_samples {
        let s = make_sine_sample(idx, freq_hz, sample_rate_hz, amp);
        let _ = proc.process_sample(s);
        idx += 1;
    }
    let mut acc = 0.0;
    let mut count = 0;
    while count < measure_samples {
        let s = make_sine_sample(idx, freq_hz, sample_rate_hz, amp);
        let y = proc.process_sample(s);
        acc += y * y;
        idx += 1;
        count += 1;
    }
    (acc / (measure_samples as f64)).sqrt()
}

#[test]
fn silence_stability_and_zero_drift() {
    let cfg = DynamicEqConfig::new(48_000.0, 4);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut block = [0.0_f64; 512];
    proc.process_block(&mut block);
    for sample in block {
        assert_eq!(sample, 0.0);
    }
    for idx in 0..4 {
        let Ok(state) = proc.band_state(idx) else {
            assert!(false);
            return;
        };
        assert_eq!(state.envelope_linear, 0.0);
        assert_eq!(state.dynamic_gain_db, 0.0);
        assert!(state.total_gain_db.is_finite());
    }
}

#[test]
fn zero_latency_impulse_peak_at_index_zero() {
    let cfg = DynamicEqConfig::new(48_000.0, 2);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(proc.latency_samples(), 0);
    let mut band = BandConfig::default_bell(1_000.0);
    band.static_gain_db = 6.0;
    band.range_db = 0.0;
    band.coeff_ramp_samples = 1;
    assert!(proc.set_band_config(0, band).is_ok());
    proc.reset();

    let first = proc.process_sample(1.0);
    let second = proc.process_sample(0.0);
    assert!(first.abs() > 0.5);
    assert!(first.abs() > second.abs());
}

#[test]
fn dynamic_compression_attenuates_loud_band_signal() {
    let sample_rate = 48_000.0;
    let cfg = DynamicEqConfig::new(sample_rate, 1);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut band = BandConfig::default_bell(1_000.0);
    band.static_gain_db = 0.0;
    band.dynamic_mode = DynamicMode::Compress;
    band.detector_mode = DetectorMode::Rms;
    band.threshold_db = -24.0;
    band.ratio = 4.0;
    band.knee_db = 4.0;
    band.range_db = 12.0;
    band.attack_ms = 2.0;
    band.release_ms = 40.0;
    assert!(proc.set_band_config(0, band).is_ok());

    let amp = 0.5;
    let input_rms = amp / 2.0_f64.sqrt();
    let out_rms = measure_steady_rms(&mut proc, 1_000.0, sample_rate, amp, 4_800, 2_400);
    assert!(out_rms < input_rms * 0.75);

    let Ok(state) = proc.band_state(0) else {
        assert!(false);
        return;
    };
    assert!(state.dynamic_gain_db < -3.0);
    assert!(state.dynamic_gain_db >= -12.0);
    assert!(state.envelope_db > -12.0);
}

#[test]
fn dynamic_expansion_boosts_loud_band_signal() {
    let sample_rate = 48_000.0;
    let cfg = DynamicEqConfig::new(sample_rate, 1);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut band = BandConfig::default_bell(2_000.0);
    band.static_gain_db = 0.0;
    band.dynamic_mode = DynamicMode::Expand;
    band.detector_mode = DetectorMode::Peak;
    band.threshold_db = -24.0;
    band.ratio = 4.0;
    band.knee_db = 2.0;
    band.range_db = 9.0;
    band.attack_ms = 1.0;
    band.release_ms = 30.0;
    assert!(proc.set_band_config(0, band).is_ok());

    let amp = 0.4;
    let input_rms = amp / 2.0_f64.sqrt();
    let out_rms = measure_steady_rms(&mut proc, 2_000.0, sample_rate, amp, 4_800, 2_400);
    assert!(out_rms > input_rms * 1.4);

    let Ok(state) = proc.band_state(0) else {
        assert!(false);
        return;
    };
    assert!(state.dynamic_gain_db > 3.0);
    assert!(state.dynamic_gain_db <= 9.0);
}

#[test]
fn soft_knee_and_range_clamping_math() {
    let below = compute_dynamic_gain_db(-40.0, -20.0, 4.0, 6.0, 10.0, DynamicMode::Compress);
    assert_eq!(below, 0.0);

    let at_thresh = compute_dynamic_gain_db(-20.0, -20.0, 4.0, 6.0, 10.0, DynamicMode::Compress);
    assert!(at_thresh < 0.0);
    assert!(at_thresh > -2.0);

    let clamped = compute_dynamic_gain_db(0.0, -20.0, 10.0, 0.0, 6.0, DynamicMode::Compress);
    assert!((clamped - (-6.0)).abs() < 1.0e-9);

    let expanded = compute_dynamic_gain_db(0.0, -20.0, 10.0, 0.0, 6.0, DynamicMode::Expand);
    assert!((expanded - 6.0).abs() < 1.0e-9);
}

#[test]
fn rbj_filter_shapes_frequency_response_accuracy() {
    let fs = 48_000.0;

    let bell = BiquadCoeffs::design_eq(FilterShape::Bell, 1_000.0, fs, 1.0, 6.0);
    assert!((bell.magnitude_db(1_000.0, fs) - 6.0).abs() < 0.05);
    assert!(bell.magnitude_db(20.0, fs).abs() < 0.2);

    let low_shelf = BiquadCoeffs::design_eq(FilterShape::LowShelf, 200.0, fs, 0.707, 6.0);
    assert!((low_shelf.magnitude_db(20.0, fs) - 6.0).abs() < 0.25);
    assert!(low_shelf.magnitude_db(12_000.0, fs).abs() < 0.15);

    let high_shelf = BiquadCoeffs::design_eq(FilterShape::HighShelf, 6_000.0, fs, 0.707, -6.0);
    assert!(high_shelf.magnitude_db(50.0, fs).abs() < 0.15);
    assert!((high_shelf.magnitude_db(18_000.0, fs) - (-6.0)).abs() < 0.6);
}

#[test]
fn extreme_frequency_clamping_and_validation() {
    assert_eq!(clamp_frequency_hz(1.0, 48_000.0), 10.0);
    assert_eq!(clamp_frequency_hz(99_000.0, 48_000.0), 21_600.0);
    assert_eq!(clamp_frequency_hz(f64::NAN, 48_000.0), 10.0);

    let bad_sr = DynamicEqConfig::new(1_000.0, 2);
    assert_eq!(
        DynamicEqProcessor::new(bad_sr).err(),
        Some(DynamicEqError::InvalidSampleRate)
    );
    let bad_bands = DynamicEqConfig::new(48_000.0, max_bands() + 1);
    assert_eq!(
        DynamicEqProcessor::new(bad_bands).err(),
        Some(DynamicEqError::InvalidBandCount)
    );

    let cfg = DynamicEqConfig::new(48_000.0, 1);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut bad_band = BandConfig::default_bell(1_000.0);
    bad_band.ratio = 0.5;
    assert_eq!(
        proc.set_band_config(0, bad_band),
        Err(DynamicEqError::InvalidRatio)
    );
    assert_eq!(
        proc.band_state(1).err(),
        Some(DynamicEqError::InvalidBandIndex)
    );
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::InvalidBandCount,
        DynamicEqError::InvalidBandIndex,
        DynamicEqError::InvalidFrequency,
        DynamicEqError::InvalidQFactor,
        DynamicEqError::InvalidGainDb,
        DynamicEqError::InvalidThresholdDb,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidKneeDb,
        DynamicEqError::InvalidRangeDb,
        DynamicEqError::InvalidTimeMs,
        DynamicEqError::InvalidRampSamples,
        DynamicEqError::BufferLengthMismatch,
    ];
    for err in errors {
        let rendered = format!("{err}");
        assert!(!rendered.is_empty());
        assert!(
            rendered
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn soft_bypass_transition_and_dry_passthrough() {
    let sample_rate = 48_000.0;
    let mut cfg = DynamicEqConfig::new(sample_rate, 1);
    cfg.bypass_ramp_ms = 2.0;
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut band = BandConfig::default_bell(1_000.0);
    band.static_gain_db = 12.0;
    band.range_db = 0.0;
    assert!(proc.set_band_config(0, band).is_ok());
    proc.reset();

    proc.set_bypass(true);
    assert!(proc.is_bypassed());
    let mid = proc.process_sample(0.5);
    assert!(proc.bypass_mix() > 0.0);
    assert!(proc.bypass_mix() < 1.0);
    assert!(mid.is_finite());

    for _ in 0..256 {
        let _ = proc.process_sample(0.25);
    }
    assert_eq!(proc.bypass_mix(), 1.0);
    let dry = proc.process_sample(0.375);
    assert!((dry - 0.375).abs() < 1.0e-12);
}

#[test]
fn nan_inf_and_denormal_protection() {
    let cfg = DynamicEqConfig::new(48_000.0, 2);
    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let bad_inputs = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-300,
        -1.0e-300,
        0.0,
        0.25,
    ];
    for input in bad_inputs {
        let out = proc.process_sample(input);
        assert!(out.is_finite());
    }
    let settled = proc.process_sample(0.25);
    assert!(settled.is_finite());
    assert!(settled.abs() > 0.0);
}

#[test]
fn external_sidechain_and_deterministic_replay() {
    let sample_rate = 48_000.0;
    let cfg = DynamicEqConfig::new(sample_rate, 2);
    let Ok(mut proc_a) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut proc_b) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut band = BandConfig::default_bell(1_000.0);
    band.threshold_db = -30.0;
    band.ratio = 5.0;
    band.range_db = 12.0;
    band.attack_ms = 1.0;
    band.release_ms = 20.0;
    assert!(proc_a.set_band_config(0, band).is_ok());
    assert!(proc_b.set_band_config(0, band).is_ok());

    let mut main_a = [0.0_f64; 512];
    let mut main_b = [0.0_f64; 512];
    let mut sidechain = [0.0_f64; 512];
    let mut idx = 0;
    while idx < 512 {
        let m = make_sine_sample(idx, 1_000.0, sample_rate, 0.05);
        let sc = make_sine_sample(idx, 1_000.0, sample_rate, 0.8);
        main_a[idx] = m;
        main_b[idx] = m;
        sidechain[idx] = sc;
        idx += 1;
    }

    assert!(
        proc_a
            .process_block_with_sidechain(&mut main_a, &sidechain)
            .is_ok()
    );
    assert!(
        proc_b
            .process_block_with_sidechain(&mut main_b, &sidechain)
            .is_ok()
    );
    assert_eq!(main_a, main_b);

    let mut short_sc = [0.0_f64; 10];
    assert_eq!(
        proc_a.process_block_with_sidechain(&mut main_a, &mut short_sc),
        Err(DynamicEqError::BufferLengthMismatch)
    );

    let Ok(mag_db) = proc_a.total_magnitude_db(1_000.0) else {
        assert!(false);
        return;
    };
    assert!(mag_db < -2.0);
    let Ok(band_mag_db) = proc_a.band_magnitude_db(0, 1_000.0) else {
        assert!(false);
        return;
    };
    assert!((band_mag_db - mag_db).abs() < 0.05);
}
