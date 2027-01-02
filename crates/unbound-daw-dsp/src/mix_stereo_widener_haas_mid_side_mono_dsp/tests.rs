use super::*;

fn make_sine(sample_rate_hz: f32, freq_hz: f32, frames: usize, phase_rad: f32) -> [f32; 4096] {
    let mut out = [0.0; 4096];
    let count = if frames > 4096 { 4096 } else { frames };
    for (idx, slot) in out.iter_mut().take(count).enumerate() {
        let angle = TAU_F64 * (freq_hz as f64) * (idx as f64) / (sample_rate_hz as f64)
            + (phase_rad as f64);
        *slot = (sin_f64(angle) * 0.5) as f32;
    }
    out
}

#[test]
fn default_config_is_valid_and_labels_are_chinese() {
    let cfg = StereoWidenerConfig::default();
    assert!(cfg.validate().is_ok());
    assert!(StereoWidenerDsp::new(cfg).is_ok());
    assert_eq!(HaasDelayChannel::None.label_zh(), "禁用哈斯延迟");
    assert_eq!(HaasDelayChannel::Left.label_zh(), "延迟左声道");
    assert_eq!(HaasDelayChannel::Right.label_zh(), "延迟右声道");
    assert_eq!(
        StereoWidenerError::InvalidWidth.message_zh(),
        "展宽系数必须位于 0.0 到 2.5 之间"
    );
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let mut bad_sr = StereoWidenerConfig::default();
    bad_sr.sample_rate_hz = 100.0;
    assert_eq!(
        StereoWidenerDsp::new(bad_sr).err(),
        Some(StereoWidenerError::InvalidSampleRate)
    );

    let mut bad_width = StereoWidenerConfig::default();
    bad_width.width = 3.0;
    assert_eq!(
        StereoWidenerDsp::new(bad_width).err(),
        Some(StereoWidenerError::InvalidWidth)
    );

    let mut bad_cutoff = StereoWidenerConfig::default();
    bad_cutoff.mono_maker_cutoff_hz = 10.0;
    assert_eq!(
        StereoWidenerDsp::new(bad_cutoff).err(),
        Some(StereoWidenerError::InvalidMonoCutoff)
    );

    let mut bad_haas = StereoWidenerConfig::default();
    bad_haas.haas_delay_ms = 50.0;
    assert_eq!(
        StereoWidenerDsp::new(bad_haas).err(),
        Some(StereoWidenerError::InvalidHaasDelayMs)
    );

    let mut bad_mix = StereoWidenerConfig::default();
    bad_mix.haas_mix = 1.2;
    assert_eq!(
        StereoWidenerDsp::new(bad_mix).err(),
        Some(StereoWidenerError::InvalidHaasMix)
    );

    let mut bad_corr = StereoWidenerConfig::default();
    bad_corr.correlation_threshold = -1.5;
    assert_eq!(
        StereoWidenerDsp::new(bad_corr).err(),
        Some(StereoWidenerError::InvalidCorrelationThreshold)
    );

    let mut bad_smooth = StereoWidenerConfig::default();
    bad_smooth.attack_ms = 0.01;
    assert_eq!(
        StereoWidenerDsp::new(bad_smooth).err(),
        Some(StereoWidenerError::InvalidSmoothingMs)
    );

    let mut bad_db = StereoWidenerConfig::default();
    bad_db.output_trim_db = 20.0;
    assert_eq!(
        StereoWidenerDsp::new(bad_db).err(),
        Some(StereoWidenerError::InvalidTrimDb)
    );
}

#[test]
fn width_zero_collapses_stereo_to_mono() {
    let cfg = StereoWidenerConfig {
        width: 0.0,
        mono_maker_enabled: false,
        phase_guard_enabled: false,
        param_smoothing_ms: 0.5,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = make_sine(48_000.0, 440.0, 2048, 0.0);
    let mut right = make_sine(48_000.0, 660.0, 2048, 0.7);
    let res = dsp.process_stereo(&mut left[..2048], &mut right[..2048]);
    assert!(res.is_ok());
    for idx in 1024..2048 {
        assert!(abs_f32(left[idx] - right[idx]) < 1.0e-5);
    }
    let tel = dsp.telemetry();
    assert!(tel.output_correlation > 0.999);
    assert!(tel.output_side_rms < 1.0e-4);
}

#[test]
fn widening_scales_side_signal_energy() {
    let cfg = StereoWidenerConfig {
        width: 1.8,
        mono_maker_enabled: false,
        phase_guard_enabled: false,
        param_smoothing_ms: 0.5,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = make_sine(48_000.0, 880.0, 4096, 0.0);
    let mut right = make_sine(48_000.0, 880.0, 4096, 1.1);
    let res = dsp.process_stereo(&mut left, &mut right);
    assert!(res.is_ok());
    let tel = dsp.telemetry();
    assert!(tel.input_side_rms > 0.05);
    assert!(tel.output_side_rms > tel.input_side_rms * 1.5);
    assert!(abs_f32(tel.output_mid_rms - tel.input_mid_rms) < 0.05);
}

#[test]
fn mono_maker_collapses_low_frequency_side_energy() {
    let cfg = StereoWidenerConfig {
        width: 1.5,
        mono_maker_enabled: true,
        mono_maker_cutoff_hz: 200.0,
        phase_guard_enabled: false,
        param_smoothing_ms: 0.5,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp_low) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_high) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut low_l = make_sine(48_000.0, 55.0, 4096, 0.0);
    let mut low_r = make_sine(48_000.0, 55.0, 4096, 1.57);
    assert!(dsp_low.process_stereo(&mut low_l, &mut low_r).is_ok());
    let tel_low = dsp_low.telemetry();

    let mut high_l = make_sine(48_000.0, 2000.0, 4096, 0.0);
    let mut high_r = make_sine(48_000.0, 2000.0, 4096, 1.57);
    assert!(dsp_high.process_stereo(&mut high_l, &mut high_r).is_ok());
    let tel_high = dsp_high.telemetry();

    assert!(tel_low.output_side_rms < 0.03);
    assert!(tel_low.output_correlation > 0.95);
    assert!(tel_high.output_side_rms > tel_low.output_side_rms * 5.0);
}

#[test]
fn phase_guard_prevents_anti_phase_cancellation() {
    let cfg = StereoWidenerConfig {
        width: 1.6,
        mono_maker_enabled: false,
        phase_guard_enabled: true,
        correlation_threshold: 0.0,
        attack_ms: 1.0,
        release_ms: 50.0,
        correlation_window_ms: 10.0,
        param_smoothing_ms: 0.5,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = make_sine(48_000.0, 440.0, 4096, 0.0);
    let mut right = [0.0; 4096];
    for idx in 0..4096 {
        right[idx] = -left[idx];
    }
    let res = dsp.process_stereo(&mut left, &mut right);
    assert!(res.is_ok());
    let tel = dsp.telemetry();
    assert!(tel.input_correlation < -0.95);
    assert!(tel.phase_guard_active);
    assert!(tel.phase_guard_reduction > 0.9);
    assert!(tel.applied_side_gain < 0.15);
}

#[test]
fn haas_delay_creates_stereo_spread_from_mono() {
    let cfg = StereoWidenerConfig {
        width: 1.0,
        mono_maker_enabled: false,
        haas_delay_ms: 12.0,
        haas_mix: 1.0,
        haas_channel: HaasDelayChannel::Right,
        phase_guard_enabled: false,
        param_smoothing_ms: 0.5,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = make_sine(48_000.0, 500.0, 4096, 0.0);
    let mut right = left;
    let res = dsp.process_stereo(&mut left, &mut right);
    assert!(res.is_ok());
    let tel = dsp.telemetry();
    assert!(tel.output_side_rms > 0.05);
}

#[test]
fn bypass_and_non_finite_sanitization_work() {
    let cfg = StereoWidenerConfig {
        width: 2.0,
        bypass: true,
        ..StereoWidenerConfig::default()
    };
    let Ok(mut dsp) = StereoWidenerDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let (ol, or) = dsp.process_sample(0.25, -0.5);
    assert_eq!(ol, 0.25);
    assert_eq!(or, -0.5);
    let (sl, sr) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);
    let tel = dsp.telemetry();
    assert_eq!(tel.non_finite_sanitized_count, 2);
}

#[test]
fn interleaved_and_length_validation_errors() {
    let Ok(mut dsp) = StereoWidenerDsp::new(StereoWidenerConfig::default()) else {
        assert!(false);
        return;
    };
    let mut odd = [0.0; 3];
    assert_eq!(
        dsp.process_interleaved(&mut odd).err(),
        Some(StereoWidenerError::InvalidBufferSize)
    );
    let mut empty: [f32; 0] = [];
    assert_eq!(
        dsp.process_interleaved(&mut empty).err(),
        Some(StereoWidenerError::InvalidBufferSize)
    );
    let mut l = [0.0; 4];
    let mut r = [0.0; 5];
    assert_eq!(
        dsp.process_stereo(&mut l, &mut r).err(),
        Some(StereoWidenerError::InvalidOutputLength)
    );
    let mut inter = [0.1, 0.1, -0.2, -0.2, 0.3, 0.3];
    assert!(dsp.process_interleaved(&mut inter).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 3);
}

#[test]
fn dynamic_setters_and_reset_clear_state() {
    let Ok(mut dsp) = StereoWidenerDsp::new(StereoWidenerConfig::default()) else {
        assert!(false);
        return;
    };
    assert!(dsp.set_width(1.4).is_ok());
    assert!(dsp.set_mono_maker(true, 150.0).is_ok());
    assert!(dsp.set_haas(5.0, 0.5, HaasDelayChannel::Left).is_ok());
    assert!(dsp.set_phase_guard(true, 0.2).is_ok());
    dsp.set_bypass(false);
    let _ = dsp.process_sample(0.5, -0.3);
    assert_eq!(dsp.telemetry().processed_frames, 1);
    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.non_finite_sanitized_count, 0);
    assert_eq!(tel.peak_output, 0.0);
}
