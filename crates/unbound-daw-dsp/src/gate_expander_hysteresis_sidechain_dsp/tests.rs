use super::*;

fn make_processor(config: GateExpanderConfig) -> GateExpanderProcessor {
    match GateExpanderProcessor::new(config) {
        Ok(processor) => processor,
        Err(err) => {
            assert_eq!(err.as_str(), "");
            GateExpanderProcessor::default()
        }
    }
}

fn sine_wave_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amp: f64) -> f32 {
    let phase = 2.0 * PI * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    (s * amp) as f32
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 0.0;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidSampleRate)
    );
    assert!(
        GateExpanderError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    let mut cfg = GateExpanderConfig::default();
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -10.0;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidCloseThreshold)
    );
    assert!(
        GateExpanderError::InvalidCloseThreshold
            .as_str()
            .contains("关闭阈值")
    );

    let mut cfg = GateExpanderConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidRatio)
    );

    let mut cfg = GateExpanderConfig::default();
    cfg.range_db = 3.0;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidRangeDb)
    );

    let mut cfg = GateExpanderConfig::default();
    cfg.sidechain_filter_mode = SidechainFilterMode::BandPass;
    cfg.sidechain_highpass_hz = 2_000.0;
    cfg.sidechain_lowpass_hz = 1_000.0;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidSidechainBandOrder)
    );

    let mut cfg = GateExpanderConfig::default();
    cfg.stereo_link_amount = 1.5;
    assert_eq!(
        GateExpanderProcessor::new(cfg).err(),
        Some(GateExpanderError::InvalidStereoLink)
    );
}

#[test]
fn core_math_helpers_match_expected_accuracy() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(-6.020_599_9) - 0.5).abs() < 1.0e-6);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-9);
    assert!((db_to_linear(-40.0) - 0.01).abs() < 1.0e-9);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-9);
    assert!((linear_to_db(0.1) - (-20.0)).abs() < 1.0e-7);
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - SQRT_2).abs() < 1.0e-12);
    let (s, c) = sin_cos_f64(PI / 6.0);
    assert!((s - 0.5).abs() < 1.0e-10);
    assert!((c - sqrt_f64(0.75)).abs() < 1.0e-10);
}

#[test]
fn downward_expander_ratio_and_range_clamping() {
    let g_above = downward_expander_gain_db(-10.0, -20.0, 4.0, -40.0);
    assert!((g_above - 0.0).abs() < 1.0e-9);

    let g_2to1 = downward_expander_gain_db(-30.0, -20.0, 2.0, -40.0);
    assert!((g_2to1 - (-10.0)).abs() < 1.0e-9);

    let g_4to1 = downward_expander_gain_db(-30.0, -20.0, 4.0, -40.0);
    assert!((g_4to1 - (-30.0)).abs() < 1.0e-9);

    let g_clamped = downward_expander_gain_db(-60.0, -20.0, 4.0, -40.0);
    assert!((g_clamped - (-40.0)).abs() < 1.0e-9);

    let g_unity_ratio = downward_expander_gain_db(-60.0, -20.0, 1.0, -40.0);
    assert!((g_unity_ratio - 0.0).abs() < 1.0e-9);
}

#[test]
fn hysteresis_state_machine_transitions_closed_attack_open_hold_release() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -30.0;
    cfg.ratio = 10.0;
    cfg.range_db = -36.0;
    cfg.attack_ms = 2.0;
    cfg.hold_ms = 10.0;
    cfg.release_ms = 20.0;
    cfg.detection_mode = DetectionMode::Peak;

    assert!((cfg.hysteresis_db() - 10.0).abs() < 1.0e-6);
    let mut proc = make_processor(cfg);
    assert_eq!(proc.telemetry().left_state, GateState::Closed);

    let mid_amp = db_to_linear(-25.0) as f32;
    for _ in 0..480 {
        let _ = proc.process_sample(mid_amp, mid_amp);
    }
    assert_eq!(proc.telemetry().left_state, GateState::Closed);

    let loud_amp = db_to_linear(-10.0) as f32;
    let _ = proc.process_sample(loud_amp, loud_amp);
    assert_eq!(proc.telemetry().left_state, GateState::Attack);

    for _ in 0..1_200 {
        let _ = proc.process_sample(loud_amp, loud_amp);
    }
    assert_eq!(proc.telemetry().left_state, GateState::Open);
    assert!((proc.telemetry().left_gain_linear - 1.0).abs() < 1.0e-4);

    for _ in 0..2_000 {
        let _ = proc.process_sample(mid_amp, mid_amp);
    }
    assert_eq!(proc.telemetry().left_state, GateState::Open);

    let mut saw_hold = false;
    let mut saw_release = false;
    let mut saw_closed = false;
    for _ in 0..24_000 {
        let _ = proc.process_sample(0.0, 0.0);
        match proc.telemetry().left_state {
            GateState::Hold => saw_hold = true,
            GateState::Release => saw_release = true,
            GateState::Closed => {
                if saw_release {
                    saw_closed = true;
                    break;
                }
            }
            GateState::Attack | GateState::Open => {}
        }
    }
    assert!(saw_hold);
    assert!(saw_release);
    assert!(saw_closed);
    assert!(proc.telemetry().left_gain_reduction_db >= cfg.range_db - 0.1);
}

#[test]
fn sidechain_biquad_filters_attenuate_out_of_band_frequencies() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.sidechain_highpass_hz = 300.0;
    cfg.sidechain_lowpass_hz = 3_000.0;
    cfg.sidechain_q = 0.707_106_77;

    cfg.sidechain_filter_mode = SidechainFilterMode::HighPass;
    let hp_proc = make_processor(cfg);
    assert!(hp_proc.sidechain_magnitude_response(50.0) < 0.05);
    assert!(hp_proc.sidechain_magnitude_response(2_000.0) > 0.95);

    cfg.sidechain_filter_mode = SidechainFilterMode::LowPass;
    let lp_proc = make_processor(cfg);
    assert!(lp_proc.sidechain_magnitude_response(200.0) > 0.95);
    assert!(lp_proc.sidechain_magnitude_response(12_000.0) < 0.1);

    cfg.sidechain_filter_mode = SidechainFilterMode::BandPass;
    let bp_proc = make_processor(cfg);
    assert!(bp_proc.sidechain_magnitude_response(50.0) < 0.05);
    assert!(bp_proc.sidechain_magnitude_response(1_000.0) > 0.90);
    assert!(bp_proc.sidechain_magnitude_response(12_000.0) < 0.1);
}

#[test]
fn sidechain_highpass_prevents_low_frequency_rumble_from_opening_gate() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.range_db = -40.0;
    cfg.attack_ms = 0.5;
    cfg.sidechain_filter_mode = SidechainFilterMode::HighPass;
    cfg.sidechain_highpass_hz = 500.0;
    cfg.sidechain_q = 0.707_106_77;

    let mut proc = make_processor(cfg);
    let amp = db_to_linear(-10.0);

    for i in 0..4_800 {
        let low = sine_wave_sample(40.0, 48_000.0, i, amp);
        let _ = proc.process_sample(low, low);
    }
    assert_eq!(proc.telemetry().left_state, GateState::Closed);

    for i in 0..4_800 {
        let high = sine_wave_sample(2_000.0, 48_000.0, i, amp);
        let _ = proc.process_sample(high, high);
    }
    assert_eq!(proc.telemetry().left_state, GateState::Open);
}

#[test]
fn sidechain_listen_outputs_filtered_key_signal_and_external_sidechain_drives_gate() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.open_threshold_db = -18.0;
    cfg.close_threshold_db = -24.0;
    cfg.attack_ms = 0.0;
    cfg.range_db = -40.0;
    cfg.sidechain_source = SidechainSource::External;
    cfg.sidechain_filter_mode = SidechainFilterMode::Bypass;
    cfg.sidechain_listen = true;

    let mut proc = make_processor(cfg);
    let (out_l, out_r) = proc.process_sample_with_sidechain(0.1, -0.1, 0.5, -0.25);
    assert!((out_l - 0.5).abs() < 1.0e-6);
    assert!((out_r - (-0.25)).abs() < 1.0e-6);

    cfg.sidechain_listen = false;
    assert!(proc.set_config(cfg).is_ok());
    proc.reset();

    let (gated_l, gated_r) = proc.process_sample_with_sidechain(0.8, 0.8, 0.0, 0.0);
    assert!(gated_l.abs() < 0.02);
    assert!(gated_r.abs() < 0.02);

    let (open_l, open_r) = proc.process_sample_with_sidechain(0.8, 0.8, 0.5, 0.5);
    assert!((open_l - 0.8).abs() < 1.0e-4);
    assert!((open_r - 0.8).abs() < 1.0e-4);
}

#[test]
fn stereo_link_modes_behave_as_expected() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.attack_ms = 0.0;
    cfg.range_db = -40.0;
    cfg.stereo_link_mode = StereoLinkMode::LinkedMax;

    let mut linked_proc = make_processor(cfg);
    let loud = db_to_linear(-6.0) as f32;
    let _ = linked_proc.process_sample(loud, 0.0);
    assert_eq!(linked_proc.telemetry().left_state, GateState::Open);
    assert_eq!(linked_proc.telemetry().right_state, GateState::Open);

    cfg.stereo_link_mode = StereoLinkMode::Independent;
    let mut indep_proc = make_processor(cfg);
    let _ = indep_proc.process_sample(loud, 0.0);
    assert_eq!(indep_proc.telemetry().left_state, GateState::Open);
    assert_eq!(indep_proc.telemetry().right_state, GateState::Closed);

    cfg.stereo_link_mode = StereoLinkMode::Weighted;
    cfg.stereo_link_amount = 0.5;
    let mut weighted_proc = make_processor(cfg);
    let _ = weighted_proc.process_sample(loud, 0.0);
    assert_eq!(weighted_proc.telemetry().left_state, GateState::Open);
    assert_eq!(weighted_proc.telemetry().right_state, GateState::Open);
}

#[test]
fn rms_detection_mode_and_block_processing_and_bypass() {
    let mut cfg = GateExpanderConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.detection_mode = DetectionMode::Rms;
    cfg.rms_window_ms = 5.0;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.attack_ms = 1.0;
    cfg.range_db = -30.0;

    let mut proc = make_processor(cfg);
    let mut left = [0.0f32; 512];
    let mut right = [0.0f32; 512];
    let amp = db_to_linear(-6.0);
    for i in 0..left.len() {
        let s = sine_wave_sample(1_000.0, 48_000.0, i, amp);
        left[i] = s;
        right[i] = s;
    }
    assert!(proc.process_block(&mut left, &mut right).is_ok());
    assert_eq!(proc.telemetry().left_state, GateState::Open);

    let mut short_right = [0.0f32; 16];
    assert_eq!(
        proc.process_block(&mut left, &mut short_right),
        Err(GateExpanderError::BufferLengthMismatch)
    );

    cfg.bypass = true;
    assert!(proc.set_config(cfg).is_ok());
    let (b_l, b_r) = proc.process_sample(0.123, -0.456);
    assert!((b_l - 0.123).abs() < 1.0e-6);
    assert!((b_r - (-0.456)).abs() < 1.0e-6);

    cfg.bypass = false;
    assert!(proc.set_config(cfg).is_ok());
    let (nan_l, nan_r) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(nan_l.is_finite());
    assert!(nan_r.is_finite());
}
