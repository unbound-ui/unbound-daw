use super::{
    BandGateConfig, BandIndex, CrossoverConfig, DetectorMode, DynamicMultibandGateDsp, GateError,
    GateState, MultibandGateConfig,
};

const TEST_SR: f32 = 48_000.0;
const TEST_TAU: f32 = core::f32::consts::TAU;

fn make_sine(freq_hz: f32, amp: f32, len: usize, sample_rate: f32) -> [f32; 2048] {
    let mut buf = [0.0_f32; 2048];
    let limit = if len > buf.len() { buf.len() } else { len };
    for (i, slot) in buf.iter_mut().take(limit).enumerate() {
        let phase = TEST_TAU * freq_hz * (i as f32) / sample_rate;
        *slot = sine_approx(phase) * amp;
    }
    buf
}

fn sine_approx(radians: f32) -> f32 {
    let (s, _) = super::sin_cos_f64(radians as f64);
    s as f32
}

fn rms_slice(data: &[f32]) -> f32 {
    if data.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for &s in data {
        acc += (s as f64) * (s as f64);
    }
    super::sqrt_f64(acc / (data.len() as f64)) as f32
}

#[test]
fn rejects_invalid_sample_rate_and_crossover() {
    let mut cfg = MultibandGateConfig::default_config();
    assert_eq!(
        DynamicMultibandGateDsp::new(1_000.0, cfg).err(),
        Some(GateError::InvalidSampleRate)
    );
    assert_eq!(
        DynamicMultibandGateDsp::new(f32::NAN, cfg).err(),
        Some(GateError::InvalidSampleRate)
    );
    cfg.crossover = CrossoverConfig {
        low_mid_hz: 1_000.0,
        mid_high_hz: 1_100.0,
    };
    assert_eq!(
        DynamicMultibandGateDsp::new(TEST_SR, cfg).err(),
        Some(GateError::InvalidCrossoverOrder)
    );
    cfg.crossover = CrossoverConfig {
        low_mid_hz: 10.0,
        mid_high_hz: 2_000.0,
    };
    assert_eq!(
        DynamicMultibandGateDsp::new(TEST_SR, cfg).err(),
        Some(GateError::InvalidCrossoverFrequency)
    );
    assert!(
        GateError::InvalidCrossoverOrder
            .message_zh()
            .contains("分频点")
    );
}

#[test]
fn rejects_invalid_band_parameters_with_chinese_errors() {
    let mut bad = BandGateConfig::default_for_band(BandIndex::Low);
    bad.open_threshold_db = 3.0;
    assert_eq!(bad.validate(), Err(GateError::InvalidThreshold));
    assert!(GateError::InvalidThreshold.message_zh().contains("阈值"));

    bad = BandGateConfig::default_for_band(BandIndex::Mid);
    bad.hysteresis_db = 30.0;
    assert_eq!(bad.validate(), Err(GateError::InvalidHysteresis));

    bad = BandGateConfig::default_for_band(BandIndex::High);
    bad.ratio = 0.5;
    assert_eq!(bad.validate(), Err(GateError::InvalidRatio));

    bad = BandGateConfig::default_for_band(BandIndex::High);
    bad.release_ms = 0.0;
    assert_eq!(bad.validate(), Err(GateError::InvalidRelease));
}

#[test]
fn lr4_crossover_sums_to_flat_unity_when_bands_disabled() -> Result<(), GateError> {
    let mut cfg = MultibandGateConfig::default_config();
    for band in &mut cfg.bands {
        band.enabled = false;
        band.makeup_gain_db = 0.0;
    }
    let mut dsp = DynamicMultibandGateDsp::new(TEST_SR, cfg)?;
    let freqs = [60.0_f32, 200.0, 800.0, 2_500.0, 8_000.0];
    for &freq in &freqs {
        dsp.reset();
        let mut out_sq = 0.0_f64;
        let warmup = 4_800_usize;
        let measure = 4_800_usize;
        let total = warmup + measure;
        for i in 0..total {
            let phase = TEST_TAU * freq * (i as f32) / TEST_SR;
            let sample = sine_approx(phase) * 0.5;
            let out = dsp.process_sample(sample);
            if i >= warmup {
                out_sq += (out as f64) * (out as f64);
            }
        }
        let out_rms = super::sqrt_f64(out_sq / (measure as f64)) as f32;
        let expected_rms = 0.5 * (core::f32::consts::FRAC_1_SQRT_2);
        let diff = (out_rms - expected_rms).abs();
        assert!(
            diff < 0.002,
            "freq={freq} out_rms={out_rms} expected={expected_rms}"
        );
    }
    Ok(())
}

#[test]
fn gate_attenuates_quiet_signal_and_opens_for_loud_signal() -> Result<(), GateError> {
    let mut cfg = MultibandGateConfig::default_config();
    for band in &mut cfg.bands {
        band.open_threshold_db = -24.0;
        band.hysteresis_db = 6.0;
        band.ratio = 12.0;
        band.range_db = -48.0;
        band.attack_ms = 0.5;
        band.hold_ms = 10.0;
        band.release_ms = 20.0;
    }
    let mut dsp = DynamicMultibandGateDsp::new(TEST_SR, cfg)?;

    let quiet = make_sine(1_000.0, 0.01, 2048, TEST_SR);
    let mut quiet_out = quiet;
    dsp.process_mono_block(&mut quiet_out);
    let quiet_in_rms = rms_slice(&quiet[1024..2048]);
    let quiet_out_rms = rms_slice(&quiet_out[1024..2048]);
    assert!(quiet_out_rms < quiet_in_rms * 0.25);

    let loud = make_sine(1_000.0, 0.5, 2048, TEST_SR);
    let mut loud_out = loud;
    dsp.process_mono_block(&mut loud_out);
    let loud_in_rms = rms_slice(&loud[1024..2048]);
    let loud_out_rms = rms_slice(&loud_out[1024..2048]);
    assert!(loud_out_rms > loud_in_rms * 0.8);
    assert_eq!(dsp.telemetry().bands[1].state, GateState::Open);
    Ok(())
}

#[test]
fn hysteresis_keeps_gate_open_between_close_and_open_thresholds() -> Result<(), GateError> {
    let mut cfg = MultibandGateConfig::default_config();
    let mid_cfg = BandGateConfig {
        enabled: true,
        solo: true,
        open_threshold_db: -20.0,
        hysteresis_db: 10.0,
        ratio: 10.0,
        knee_db: 0.0,
        range_db: -60.0,
        attack_ms: 0.2,
        hold_ms: 0.0,
        release_ms: 15.0,
        makeup_gain_db: 0.0,
        detector_mode: DetectorMode::Rms,
        rms_window_ms: 5.0,
    };
    cfg.bands[1] = mid_cfg;
    let mut dsp = DynamicMultibandGateDsp::new(TEST_SR, cfg)?;

    let loud = make_sine(1_000.0, 0.5, 2048, TEST_SR);
    let mut out = loud;
    dsp.process_mono_block(&mut out);
    assert_eq!(dsp.telemetry().bands[1].state, GateState::Open);

    let mid_level = make_sine(1_000.0, 0.08, 2048, TEST_SR);
    let mut mid_out = mid_level;
    dsp.process_mono_block(&mut mid_out);
    assert_eq!(dsp.telemetry().bands[1].state, GateState::Open);

    let below_close = make_sine(1_000.0, 0.01, 2048, TEST_SR);
    let mut low_out = below_close;
    dsp.process_mono_block(&mut low_out);
    let state_after = dsp.telemetry().bands[1].state;
    assert!(state_after == GateState::Release || state_after == GateState::Closed);
    Ok(())
}

#[test]
fn stereo_link_and_channel_length_validation() -> Result<(), GateError> {
    let mut cfg = MultibandGateConfig::default_config();
    cfg.stereo_link = true;
    for band in &mut cfg.bands {
        band.open_threshold_db = -20.0;
        band.hysteresis_db = 4.0;
        band.attack_ms = 0.5;
        band.hold_ms = 5.0;
        band.release_ms = 20.0;
    }
    let mut dsp = DynamicMultibandGateDsp::new(TEST_SR, cfg)?;
    let mut left = [0.5_f32; 128];
    let mut right = [0.001_f32; 127];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut right),
        Err(GateError::ChannelLengthMismatch)
    );

    let mut right_ok = [0.01_f32; 128];
    dsp.process_stereo_block(&mut left, &mut right_ok)?;
    let telemetry = dsp.telemetry();
    assert!(telemetry.output_peak_linear.is_finite());
    assert!(telemetry.output_peak_linear > 0.0);
    Ok(())
}

#[test]
fn sanitizes_non_finite_inputs_and_supports_bypass() -> Result<(), GateError> {
    let mut cfg = MultibandGateConfig::default_config();
    let mut dsp = DynamicMultibandGateDsp::new(TEST_SR, cfg)?;
    let out_nan = dsp.process_sample(f32::NAN);
    let out_inf = dsp.process_sample(f32::INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());

    cfg.bypass = true;
    dsp.set_config(cfg)?;
    let pass = dsp.process_sample(0.25);
    assert!((pass - 0.25).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn core_math_helpers_match_reference_accuracy() {
    let e_val = super::exp_f64(1.0);
    assert!((e_val - core::f64::consts::E).abs() < 1.0e-10);
    let ln_e = super::ln_f64(core::f64::consts::E);
    assert!((ln_e - 1.0).abs() < 1.0e-10);
    let db = super::linear_to_db_safe(0.1);
    assert!((db + 20.0).abs() < 1.0e-9);
    let sq = super::sqrt_f64(2.0);
    assert!((sq - core::f64::consts::SQRT_2).abs() < 1.0e-12);
}
