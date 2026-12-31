use super::{
    ChannelLinkMode, DetectorMode, EnvelopeFilterConfig, EnvelopeFilterError,
    EnvelopeFollowerFilterDsp, FilterMode, FilterPreset, TriggerSource,
};

const PI: f64 = core::f64::consts::PI;

fn sin_approx(phase: f64) -> f64 {
    let tau = 2.0 * PI;
    let turns = (phase / tau) as i64 as f64;
    let mut x = phase - turns * tau;
    if x > PI {
        x -= tau;
    } else if x < -PI {
        x += tau;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let reduced = if ax > PI * 0.5 { PI - ax } else { ax };
    let r2 = reduced * reduced;
    let s = reduced
        * (1.0
            - r2 / 6.0
                * (1.0 - r2 / 20.0 * (1.0 - r2 / 42.0 * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0)))));
    sign * s
}

fn measure_rms_f64(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in samples {
        sum += s * s;
    }
    let mean = sum / (samples.len() as f64);
    let mut y = if mean > 0.0 { mean } else { return 0.0 };
    for _ in 0..20 {
        y = 0.5 * (y + mean / y);
    }
    y
}

fn build_dsp(cfg: EnvelopeFilterConfig) -> EnvelopeFollowerFilterDsp {
    match EnvelopeFollowerFilterDsp::new(cfg) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化滤波器失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 1_000.0;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidSampleRate));
    assert!(
        !EnvelopeFilterError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.base_cutoff_hz = 30_000.0;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidCutoffRange));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.min_cutoff_hz = 2_000.0;
    cfg.max_cutoff_hz = 500.0;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidCutoffRange));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.resonance = 1.05;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidResonance));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.attack_ms = 0.0;
    assert_eq!(
        cfg.validate(),
        Err(EnvelopeFilterError::InvalidEnvelopeTime)
    );

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.sensitivity = -0.1;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidSensitivity));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.mod_depth_octaves = 10.0;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidModDepth));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.drive_db = 30.0;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidDrive));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.dry_wet = 1.5;
    assert_eq!(cfg.validate(), Err(EnvelopeFilterError::InvalidDryWet));

    cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.sidechain_hpf_hz = 24_000.0;
    assert_eq!(
        cfg.validate(),
        Err(EnvelopeFilterError::InvalidSidechainHpf)
    );
}

#[test]
fn presets_and_labels_are_valid_and_chinese() {
    let presets = [
        FilterPreset::FunkAutoWah,
        FilterPreset::SynthSubSweep,
        FilterPreset::VocalFormantGate,
        FilterPreset::DrumPunchFilter,
        FilterPreset::GentleDynamicTone,
    ];
    for preset in presets {
        let cfg = preset.to_config(48_000.0);
        assert!(cfg.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
        assert!(!cfg.mode.label_zh().is_empty());
        assert!(!cfg.detector_mode.label_zh().is_empty());
        assert!(!cfg.trigger_source.label_zh().is_empty());
        assert!(!cfg.link_mode.label_zh().is_empty());
        let dsp = build_dsp(cfg);
        assert!(!dsp.is_bypassed());
    }
}

#[test]
fn lowpass_attenuates_high_frequency_when_envelope_low() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.mode = FilterMode::LowPass;
    cfg.base_cutoff_hz = 250.0;
    cfg.resonance = 0.25;
    cfg.sensitivity = 0.0;
    cfg.mod_depth_octaves = 0.0;
    cfg.dry_wet = 1.0;

    let mut dsp = build_dsp(cfg);
    let mut low_out = [0.0_f64; 1024];
    let mut high_out = [0.0_f64; 1024];
    for i in 0..1024 {
        let t = (i as f64) / 48_000.0;
        let x_low = 0.5 * sin_approx(2.0 * PI * 100.0 * t);
        low_out[i] = dsp.process_sample_mono(x_low, 0.0);
    }
    dsp.reset();
    for i in 0..1024 {
        let t = (i as f64) / 48_000.0;
        let x_high = 0.5 * sin_approx(2.0 * PI * 6_000.0 * t);
        high_out[i] = dsp.process_sample_mono(x_high, 0.0);
    }
    let rms_low = measure_rms_f64(&low_out[256..]);
    let rms_high = measure_rms_f64(&high_out[256..]);
    assert!(rms_low > rms_high * 8.0);
}

#[test]
fn lowpass24_attenuates_more_steeply_than_lowpass12() {
    let mut cfg12 = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg12.mode = FilterMode::LowPass;
    cfg12.base_cutoff_hz = 300.0;
    cfg12.resonance = 0.2;
    cfg12.sensitivity = 0.0;
    cfg12.mod_depth_octaves = 0.0;

    let mut cfg24 = cfg12;
    cfg24.mode = FilterMode::LowPass24;

    let mut dsp12 = build_dsp(cfg12);
    let mut dsp24 = build_dsp(cfg24);
    let mut out12 = [0.0_f64; 1024];
    let mut out24 = [0.0_f64; 1024];

    for i in 0..1024 {
        let t = (i as f64) / 48_000.0;
        let x = 0.5 * sin_approx(2.0 * PI * 3_000.0 * t);
        out12[i] = dsp12.process_sample_mono(x, 0.0);
        out24[i] = dsp24.process_sample_mono(x, 0.0);
    }
    assert!(measure_rms_f64(&out24[256..]) < measure_rms_f64(&out12[256..]) * 0.25);
}

#[test]
fn envelope_opens_cutoff_on_loud_transient_and_closes_on_silence() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.mode = FilterMode::LowPass;
    cfg.detector_mode = DetectorMode::Peak;
    cfg.base_cutoff_hz = 200.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 30.0;
    cfg.sensitivity = 4.0;
    cfg.mod_depth_octaves = 4.0;
    cfg.sidechain_hpf_hz = 0.0;

    let mut dsp = build_dsp(cfg);
    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.8, 0.0);
    }
    let open_cutoff = dsp.telemetry().current_cutoff_left_hz;
    assert!(open_cutoff > 1_600.0);

    for _ in 0..10_000 {
        let _ = dsp.process_sample_mono(0.0, 0.0);
    }
    let closed_cutoff = dsp.telemetry().current_cutoff_left_hz;
    assert!(closed_cutoff < 260.0);
}

#[test]
fn external_sidechain_drives_cutoff_independently_of_audio() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.trigger_source = TriggerSource::ExternalSidechain;
    cfg.base_cutoff_hz = 200.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 100.0;
    cfg.sensitivity = 3.0;
    cfg.mod_depth_octaves = 5.0;
    cfg.sidechain_hpf_hz = 0.0;

    let mut dsp = build_dsp(cfg);
    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.01, 0.0);
    }
    let idle_cutoff = dsp.telemetry().current_cutoff_left_hz;

    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.01, 0.9);
    }
    let triggered_cutoff = dsp.telemetry().current_cutoff_left_hz;
    assert!(triggered_cutoff > idle_cutoff * 4.0);
}

#[test]
fn stereo_link_and_dual_mono_behave_distinctly() {
    let mut cfg_linked = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg_linked.link_mode = ChannelLinkMode::LinkedStereo;
    cfg_linked.base_cutoff_hz = 200.0;
    cfg_linked.attack_ms = 2.0;
    cfg_linked.sensitivity = 4.0;
    cfg_linked.mod_depth_octaves = 4.0;
    cfg_linked.sidechain_hpf_hz = 0.0;

    let mut dsp_linked = build_dsp(cfg_linked);
    for _ in 0..400 {
        let _ = dsp_linked.process_frame_stereo(0.8, 0.0, 0.0, 0.0);
    }
    let t_linked = dsp_linked.telemetry();
    assert!((t_linked.current_cutoff_left_hz - t_linked.current_cutoff_right_hz).abs() < 1.0e-9);

    let mut cfg_dual = cfg_linked;
    cfg_dual.link_mode = ChannelLinkMode::DualMono;
    let mut dsp_dual = build_dsp(cfg_dual);
    for _ in 0..400 {
        let _ = dsp_dual.process_frame_stereo(0.8, 0.0, 0.0, 0.0);
    }
    let t_dual = dsp_dual.telemetry();
    assert!(t_dual.current_cutoff_left_hz > t_dual.current_cutoff_right_hz * 4.0);
}

#[test]
fn bypass_and_nan_inf_sanitization_keep_outputs_finite() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.drive_db = 12.0;
    let mut dsp = build_dsp(cfg);

    dsp.set_bypassed(true);
    let y = dsp.process_sample_mono(0.42, 0.0);
    assert!((y - 0.42).abs() < 1.0e-12);
    dsp.set_bypassed(false);

    let bad_inputs = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.5, -0.5, 0.0];
    for x in bad_inputs {
        let out = dsp.process_sample_mono(x, f64::NAN);
        assert!(out.is_finite());
    }
    let (ol, or) = dsp.process_frame_stereo(f64::INFINITY, f64::NAN, f64::NEG_INFINITY, f64::NAN);
    assert!(ol.is_finite());
    assert!(or.is_finite());
}

#[test]
fn highpass_bandpass_notch_and_f32_block_processing_work() {
    let modes = [
        FilterMode::LowPass,
        FilterMode::HighPass,
        FilterMode::BandPass,
        FilterMode::Notch,
        FilterMode::LowPass24,
    ];
    for mode in modes {
        let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
        cfg.mode = mode;
        cfg.detector_mode = DetectorMode::Rms;
        cfg.base_cutoff_hz = 1_000.0;
        let mut dsp = build_dsp(cfg);
        let mut left = [0.25_f32; 128];
        let mut right = [-0.25_f32; 128];
        dsp.process_stereo_f32_in_place(&mut left, &mut right, None, None);
        for s in left.iter().chain(right.iter()) {
            assert!(s.is_finite());
        }
        assert_eq!(dsp.telemetry().processed_frames, 128);
        dsp.reset_telemetry();
        assert_eq!(dsp.telemetry().processed_frames, 0);
    }
}

#[test]
fn negative_mod_depth_closes_cutoff_on_loud_input() {
    let mut cfg = EnvelopeFilterConfig::default_for_rate(48_000.0);
    cfg.base_cutoff_hz = 4_000.0;
    cfg.mod_depth_octaves = -4.0;
    cfg.attack_ms = 2.0;
    cfg.sensitivity = 4.0;
    cfg.sidechain_hpf_hz = 0.0;

    let mut dsp = build_dsp(cfg);
    for _ in 0..400 {
        let _ = dsp.process_sample_mono(0.8, 0.0);
    }
    assert!(dsp.telemetry().current_cutoff_left_hz < 1_000.0);
}
