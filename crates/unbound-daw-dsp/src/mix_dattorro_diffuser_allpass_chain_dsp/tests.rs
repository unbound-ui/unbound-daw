use super::*;

#[test]
fn config_default_is_valid_and_scales_delays() {
    let cfg = DattorroDiffuserConfig::default();
    assert!(cfg.validate().is_ok());
    let delays_48k = cfg.compute_stage_delays(0);
    assert_eq!(delays_48k, [229, 173, 611, 447]);

    let mut cfg_ref = cfg;
    cfg_ref.sample_rate_hz = 29761.0;
    assert_eq!(cfg_ref.compute_stage_delays(0), [142, 107, 379, 277]);
}

#[test]
fn config_validation_rejects_invalid_values_with_zh_messages() {
    let mut cfg = DattorroDiffuserConfig::default();
    cfg.sample_rate_hz = 4000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(DattorroDiffuserError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.as_str_zh().contains("采样率"));
    }

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.pre_delay_ms = 50.0;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidPreDelay)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.bandwidth = 0.0;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidBandwidth)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.diffusion_1 = 0.99;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidDiffusionStage1)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.diffusion_2 = -0.1;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidDiffusionStage2)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.mix = 1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidMix)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.output_gain = 5.0;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidOutputGain)
    );

    let mut cfg = DattorroDiffuserConfig::default();
    cfg.stereo_offset_samples = 100;
    assert_eq!(
        cfg.validate().err(),
        Some(DattorroDiffuserError::InvalidStereoOffset)
    );
}

#[test]
fn allpass_chain_preserves_impulse_energy_when_full_bandwidth() {
    let cfg = DattorroDiffuserConfig {
        sample_rate_hz: 29761.0,
        pre_delay_ms: 0.0,
        bandwidth: 1.0,
        diffusion_1: 0.75,
        diffusion_2: 0.625,
        mix: 1.0,
        output_gain: 1.0,
        stereo_offset_samples: 0,
        bypassed: false,
    };
    let chain_res = DattorroDiffuserChain::new(cfg);
    assert!(chain_res.is_ok());
    let mut chain = match chain_res {
        Ok(c) => c,
        Err(_) => return,
    };

    let total_len = 8192;
    let mut energy_out = 0.0_f64;
    let mut non_zero_count = 0usize;
    let mut idx = 0;
    while idx < total_len {
        let input = if idx == 0 { 1.0 } else { 0.0 };
        let y = chain.process_sample(input);
        assert!(y.is_finite());
        if y.abs() > 1.0e-5 {
            non_zero_count += 1;
        }
        energy_out += (y as f64) * (y as f64);
        idx += 1;
    }

    assert!((energy_out - 1.0).abs() < 0.01);
    assert!(non_zero_count > 100);
}

#[test]
fn bandwidth_prefilter_attenuates_high_frequency_energy() {
    let cfg_open = DattorroDiffuserConfig {
        sample_rate_hz: 48000.0,
        bandwidth: 1.0,
        ..DattorroDiffuserConfig::default()
    };
    let cfg_dark = DattorroDiffuserConfig {
        sample_rate_hz: 48000.0,
        bandwidth: 0.15,
        ..DattorroDiffuserConfig::default()
    };

    let (mut open_chain, mut dark_chain) = match (
        DattorroDiffuserChain::new(cfg_open),
        DattorroDiffuserChain::new(cfg_dark),
    ) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };

    let mut energy_open = 0.0_f64;
    let mut energy_dark = 0.0_f64;
    let mut idx = 0;
    while idx < 2048 {
        let nyquist = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let y_open = open_chain.process_sample(nyquist);
        let y_dark = dark_chain.process_sample(nyquist);
        energy_open += (y_open as f64) * (y_open as f64);
        energy_dark += (y_dark as f64) * (y_dark as f64);
        idx += 1;
    }

    assert!(energy_dark < energy_open * 0.25);
}

#[test]
fn bypass_and_non_finite_sanitization_work() {
    let cfg = DattorroDiffuserConfig {
        bypassed: true,
        ..DattorroDiffuserConfig::default()
    };
    let mut chain = match DattorroDiffuserChain::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };

    let out = chain.process_sample(0.42);
    assert!((out - 0.42).abs() < 1.0e-6);

    let out_nan = chain.process_sample(f32::NAN);
    let out_inf = chain.process_sample(f32::INFINITY);
    assert_eq!(out_nan, 0.0);
    assert_eq!(out_inf, 0.0);

    let telem = chain.telemetry();
    assert_eq!(telem.processed_frames, 3);
    assert_eq!(telem.non_finite_replaced_count, 2);
}

#[test]
fn stereo_processor_decorrelates_channels_and_validates_buffers() {
    let cfg = DattorroDiffuserConfig {
        sample_rate_hz: 48000.0,
        stereo_offset_samples: 13,
        ..DattorroDiffuserConfig::default()
    };
    let mut stereo = match DattorroDiffuserStereo::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };

    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    left[0] = 1.0;
    right[0] = 1.0;
    assert!(stereo.process_stereo_block(&mut left, &mut right).is_ok());

    let mut diff_energy = 0.0_f64;
    let mut idx = 0;
    while idx < left.len() {
        let d = (left[idx] - right[idx]) as f64;
        diff_energy += d * d;
        idx += 1;
    }
    assert!(diff_energy > 0.1);

    let mut empty_l = [0.0_f32; 0];
    let mut empty_r = [0.0_f32; 0];
    let mut short = [0.0_f32; 4];
    assert_eq!(
        stereo
            .process_stereo_block(&mut empty_l, &mut empty_r)
            .err(),
        Some(DattorroDiffuserError::EmptyBuffer)
    );
    assert_eq!(
        stereo.process_stereo_block(&mut left, &mut short).err(),
        Some(DattorroDiffuserError::ChannelLengthMismatch)
    );
}

#[test]
fn reset_and_update_config_restore_clean_state() {
    let cfg = DattorroDiffuserConfig::default();
    let mut chain = match DattorroDiffuserChain::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut buf = [0.5_f32; 64];
    assert!(chain.process_block(&mut buf).is_ok());
    assert_eq!(chain.telemetry().processed_frames, 64);

    chain.reset();
    assert_eq!(chain.telemetry().processed_frames, 0);
    assert_eq!(chain.telemetry().peak_in, 0.0);
    assert_eq!(chain.telemetry().peak_out, 0.0);

    let mut new_cfg = cfg;
    new_cfg.pre_delay_ms = 10.0;
    assert!(chain.update_config(new_cfg).is_ok());
    assert_eq!(chain.telemetry().pre_delay_samples, 480);
    assert!(chain.total_allpass_delay_samples() > 1000);
}
