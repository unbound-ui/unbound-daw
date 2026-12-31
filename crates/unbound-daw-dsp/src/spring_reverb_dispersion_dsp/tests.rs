use super::{
    SpringReverbConfig, SpringReverbDispersionDsp, SpringReverbError, SpringReverbTelemetry,
};

fn build_valid_processor() -> Result<SpringReverbDispersionDsp, SpringReverbError> {
    SpringReverbDispersionDsp::new(SpringReverbConfig::default())
}

#[test]
fn default_config_is_valid_and_reports_chinese_errors() {
    let cfg = SpringReverbConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    let bad_sr = SpringReverbConfig {
        sample_rate_hz: 1_000.0,
        ..cfg
    };
    let err = bad_sr.validate().err();
    assert_eq!(err, Some(SpringReverbError::InvalidSampleRate));
    assert!(!SpringReverbError::InvalidSampleRate.as_str_zh().is_empty());

    let bad_stages = SpringReverbConfig {
        stage_count: 64,
        ..cfg
    };
    assert_eq!(
        bad_stages.validate(),
        Err(SpringReverbError::InvalidStageCount)
    );

    let bad_nan = SpringReverbConfig {
        dispersion: f32::NAN,
        ..cfg
    };
    assert_eq!(
        bad_nan.validate(),
        Err(SpringReverbError::NonFiniteParameter)
    );

    let bad_hp = SpringReverbConfig {
        highpass_hz: 10.0,
        ..cfg
    };
    assert_eq!(
        bad_hp.validate(),
        Err(SpringReverbError::InvalidHighpassFrequency)
    );

    let bad_lp = SpringReverbConfig {
        damping_hz: 100.0,
        ..cfg
    };
    assert_eq!(
        bad_lp.validate(),
        Err(SpringReverbError::InvalidDampingFrequency)
    );

    let bad_decay = SpringReverbConfig {
        decay_seconds: 20.0,
        ..cfg
    };
    assert_eq!(
        bad_decay.validate(),
        Err(SpringReverbError::InvalidDecaySeconds)
    );

    let bad_disp = SpringReverbConfig {
        dispersion: 0.99,
        ..cfg
    };
    assert_eq!(
        bad_disp.validate(),
        Err(SpringReverbError::InvalidDispersionAmount)
    );

    let bad_pre = SpringReverbConfig {
        pre_delay_ms: 120.0,
        ..cfg
    };
    assert_eq!(
        bad_pre.validate(),
        Err(SpringReverbError::InvalidPreDelayMs)
    );

    let bad_mix = SpringReverbConfig { mix: 1.5, ..cfg };
    assert_eq!(bad_mix.validate(), Err(SpringReverbError::InvalidMix));

    let bad_width = SpringReverbConfig { width: -0.1, ..cfg };
    assert_eq!(bad_width.validate(), Err(SpringReverbError::InvalidWidth));

    let bad_drive = SpringReverbConfig { drive: 2.0, ..cfg };
    assert_eq!(bad_drive.validate(), Err(SpringReverbError::InvalidDrive));

    let bad_cross = SpringReverbConfig {
        cross_coupling: 0.99,
        ..cfg
    };
    assert_eq!(
        bad_cross.validate(),
        Err(SpringReverbError::InvalidCrossCoupling)
    );

    let bad_mod = SpringReverbConfig {
        mod_rate_hz: 10.0,
        ..cfg
    };
    assert_eq!(
        bad_mod.validate(),
        Err(SpringReverbError::InvalidModulation)
    );

    let bad_smooth = SpringReverbConfig {
        smoothing_ms: 0.1,
        ..cfg
    };
    assert_eq!(
        bad_smooth.validate(),
        Err(SpringReverbError::InvalidSmoothingMs)
    );

    let bad_gain = SpringReverbConfig {
        output_gain: 3.0,
        ..cfg
    };
    assert_eq!(
        bad_gain.validate(),
        Err(SpringReverbError::InvalidOutputGain)
    );
}

#[test]
fn impulse_produces_dispersed_stereo_tail_and_decays() {
    let cfg = SpringReverbConfig {
        mix: 1.0,
        pre_delay_ms: 0.0,
        decay_seconds: 0.5,
        stage_count: 16,
        dispersion: 0.65,
        ..SpringReverbConfig::default()
    };
    let mut dsp = match SpringReverbDispersionDsp::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.as_str_zh(), "");
            return;
        }
    };
    let mut peak_early = 0.0_f32;
    let mut peak_mid = 0.0_f32;
    let mut peak_late = 0.0_f32;
    let mut stereo_diff = 0.0_f32;
    let mut n = 0_usize;
    while n < 48_000 {
        let x = if n == 0 { 1.0 } else { 0.0 };
        let (l, r) = dsp.process_stereo_sample(x, x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        let mag = if l.abs() >= r.abs() { l.abs() } else { r.abs() };
        if n < 2_000 {
            if mag > peak_early {
                peak_early = mag;
            }
        } else if n < 12_000 {
            if mag > peak_mid {
                peak_mid = mag;
            }
        } else if n >= 36_000 && mag > peak_late {
            peak_late = mag;
        }
        stereo_diff += (l - r).abs();
        n += 1;
    }
    assert!(peak_early > 0.05);
    assert!(peak_mid > 0.001);
    assert!(peak_late < peak_early);
    assert!(stereo_diff > 0.1);
}

#[test]
fn nan_inf_and_denormals_are_sanitized_cleanly() {
    let mut dsp = match build_valid_processor() {
        Ok(v) => v,
        Err(_) => return,
    };
    let inputs = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        -1.0e-28,
        25.0,
        -25.0,
        0.0,
    ];
    for &x in &inputs {
        let (l, r) = dsp.process_stereo_sample(x, x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() <= 4.0);
        assert!(r.abs() <= 4.0);
    }
    let tel: SpringReverbTelemetry = dsp.telemetry();
    assert!(tel.sanitized_event_count >= 5);
    dsp.reset_telemetry();
    assert_eq!(dsp.telemetry().sanitized_event_count, 0);
}

#[test]
fn dry_only_mix_preserves_input_and_setters_validate() {
    let mut dsp = match SpringReverbDispersionDsp::with_sample_rate(48_000.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(dsp.stage_count(), 16);
    assert_eq!(dsp.set_mix(0.0), Ok(()));
    assert_eq!(dsp.set_output_gain(1.0), Ok(()));
    assert_eq!(dsp.set_decay_seconds(1.5), Ok(()));
    assert_eq!(dsp.set_damping_hz(4_000.0), Ok(()));
    assert_eq!(dsp.set_dispersion(0.5), Ok(()));
    assert_eq!(dsp.set_highpass_hz(80.0), Ok(()));
    assert_eq!(dsp.set_width(0.8), Ok(()));
    assert_eq!(dsp.set_drive(0.0), Ok(()));
    dsp.snap_smoothers();

    assert_eq!(dsp.set_mix(2.0), Err(SpringReverbError::InvalidMix));
    assert_eq!(
        dsp.set_decay_seconds(f32::NAN),
        Err(SpringReverbError::NonFiniteParameter)
    );
    assert_eq!(
        dsp.set_damping_hz(50.0),
        Err(SpringReverbError::InvalidDampingFrequency)
    );
    assert_eq!(
        dsp.set_dispersion(0.95),
        Err(SpringReverbError::InvalidDispersionAmount)
    );
    assert_eq!(
        dsp.set_highpass_hz(5.0),
        Err(SpringReverbError::InvalidHighpassFrequency)
    );
    assert_eq!(dsp.set_width(1.5), Err(SpringReverbError::InvalidWidth));
    assert_eq!(dsp.set_drive(-0.2), Err(SpringReverbError::InvalidDrive));
    assert_eq!(
        dsp.set_output_gain(5.0),
        Err(SpringReverbError::InvalidOutputGain)
    );

    let (l, r) = dsp.process_stereo_sample(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-5);
    assert!((r + 0.5).abs() < 1.0e-5);
    assert!((dsp.config().mix - 0.0).abs() < 1.0e-6);
}

#[test]
fn buffer_processing_and_error_guards_work() {
    let mut dsp = match build_valid_processor() {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut left = [0.5_f32; 64];
    let mut right = [0.5_f32; 32];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right),
        Err(SpringReverbError::BufferLengthMismatch)
    );
    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        dsp.process_stereo_in_place(&mut empty_l, &mut empty_r),
        Err(SpringReverbError::ChannelBufferTooShort)
    );

    let in_l = [0.2_f32; 64];
    let in_r = [-0.2_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    assert_eq!(
        dsp.process_stereo_buffers(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert_eq!(
        dsp.process_stereo_buffers(&in_l, &in_r, &mut out_l[..32], &mut out_r),
        Err(SpringReverbError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp.process_stereo_buffers(
            &empty_l,
            &empty_r,
            &mut empty_l.clone(),
            &mut empty_r.clone()
        ),
        Err(SpringReverbError::ChannelBufferTooShort)
    );

    let mut mono = [0.0_f32; 128];
    mono[0] = 0.8;
    dsp.process_mono_in_place(&mut mono);
    for s in mono {
        assert!(s.is_finite());
    }
    assert!(dsp.telemetry().input_peak >= 0.2);

    let updated = SpringReverbConfig {
        sample_rate_hz: 96_000.0,
        stage_count: 24,
        ..SpringReverbConfig::default()
    };
    assert_eq!(dsp.set_config(updated), Ok(()));
    assert_eq!(dsp.stage_count(), 24);
    dsp.reset();
    assert!(!dsp.telemetry().is_tail_active);
}
