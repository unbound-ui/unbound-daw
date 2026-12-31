use super::{
    HaasDelayedSide, HaasMode, HaasPolarity, HaasWidenerConfig, HaasWidenerError,
    HaasWidenerProcessor, max_delay_capacity, max_delay_ms, max_sample_rate_hz, max_width,
    min_sample_rate_hz, min_width,
};

fn build_proc(cfg: HaasWidenerConfig) -> Result<HaasWidenerProcessor, HaasWidenerError> {
    HaasWidenerProcessor::new(cfg)
}

fn is_approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_helpers_and_default_config_valid() -> Result<(), HaasWidenerError> {
    assert!(min_sample_rate_hz() < max_sample_rate_hz());
    assert!(max_delay_ms() > 0.0);
    assert!(max_delay_capacity() >= 4096);
    assert!(min_width() < max_width());
    let cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.validate()?;
    let proc = build_proc(cfg)?;
    assert!(proc.effective_delay_samples() > 500.0);
    Ok(())
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut bad = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(
        HaasWidenerProcessor::new(bad).err(),
        Some(HaasWidenerError::InvalidSampleRate)
    );
    assert!(
        HaasWidenerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_delay = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_delay.delay_ms = 60.0;
    assert_eq!(bad_delay.validate(), Err(HaasWidenerError::InvalidDelayMs));
    assert!(
        HaasWidenerError::InvalidDelayMs
            .message_zh()
            .contains("延迟")
    );

    let mut bad_width = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_width.width = 3.0;
    assert_eq!(bad_width.validate(), Err(HaasWidenerError::InvalidWidth));
    assert!(HaasWidenerError::InvalidWidth.message_zh().contains("宽度"));

    let mut bad_mix = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_mix.mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(HaasWidenerError::InvalidMix));

    let mut bad_trim = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_trim.delayed_trim_db = 24.0;
    assert_eq!(bad_trim.validate(), Err(HaasWidenerError::InvalidTrimDb));

    let mut bad_bass = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_bass.mono_bass_cutoff_hz = 900.0;
    assert_eq!(
        bad_bass.validate(),
        Err(HaasWidenerError::InvalidMonoCutoffHz)
    );

    let mut bad_lpf = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    bad_lpf.delayed_lpf_cutoff_hz = 25_000.0;
    assert_eq!(
        bad_lpf.validate(),
        Err(HaasWidenerError::InvalidLpfCutoffHz)
    );
}

#[test]
fn test_mix_zero_is_bit_transparent_for_normal_input() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.mix = 0.0;
    let mut proc = build_proc(cfg)?;
    let (ol, or) = proc.process_frame(0.25, -0.5);
    assert!(is_approx(ol, 0.25, 1e-6));
    assert!(is_approx(or, -0.5, 1e-6));
    Ok(())
}

#[test]
fn test_direct_haas_delay_impulse_right_channel() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.delay_ms = 5.0;
    cfg.mono_bass_enabled = false;
    cfg.mode = HaasMode::Direct;
    cfg.delayed_side = HaasDelayedSide::Right;
    cfg.delayed_lpf_cutoff_hz = 20_000.0;
    cfg.width = 1.0;
    cfg.mix = 1.0;
    let mut proc = build_proc(cfg)?;

    let (l0, r0) = proc.process_frame(1.0, 1.0);
    assert!(l0 > 0.9);
    assert!(r0.abs() < 1e-4);

    let mut peak_r = 0.0f32;
    let mut peak_idx = 0usize;
    let mut i = 1usize;
    while i < 400 {
        let (_, r) = proc.process_frame(0.0, 0.0);
        if r.abs() > peak_r {
            peak_r = r.abs();
            peak_idx = i;
        }
        i += 1;
    }
    assert!(peak_r > 0.4);
    assert!(peak_idx >= 235 && peak_idx <= 245);
    Ok(())
}

#[test]
fn test_left_and_dual_delayed_modes() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.delay_ms = 4.0;
    cfg.mono_bass_enabled = false;
    cfg.mode = HaasMode::Direct;
    cfg.delayed_side = HaasDelayedSide::Left;
    cfg.delayed_lpf_cutoff_hz = 20_000.0;
    let mut proc_l = build_proc(cfg)?;
    let (l0, r0) = proc_l.process_frame(1.0, 1.0);
    assert!(l0.abs() < 1e-4);
    assert!(r0 > 0.9);

    cfg.delayed_side = HaasDelayedSide::Dual;
    let mut proc_d = build_proc(cfg)?;
    let (dl0, dr0) = proc_d.process_frame(1.0, 1.0);
    assert!(dl0.abs() < 1e-4);
    assert!(dr0.abs() < 1e-4);
    Ok(())
}

#[test]
fn test_width_zero_collapses_to_mono() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.width = 0.0;
    cfg.delay_ms = 10.0;
    let mut proc = build_proc(cfg)?;
    let mut i = 0usize;
    while i < 256 {
        let x = ((i as f32) * 0.13) % 0.8 - 0.4;
        let (ol, or) = proc.process_frame(x, -x * 0.5);
        assert!(is_approx(ol, or, 1e-5));
        i += 1;
    }
    Ok(())
}

#[test]
fn test_mid_side_safe_preserves_mid_energy() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.mono_bass_enabled = false;
    cfg.mode = HaasMode::MidSideSafe;
    cfg.delay_ms = 8.0;
    cfg.width = 1.0;
    let mut proc = build_proc(cfg)?;
    let (l0, r0) = proc.process_frame(0.6, 0.6);
    let mid_out = 0.5 * (l0 + r0);
    assert!(is_approx(mid_out, 0.6, 1e-4));
    Ok(())
}

#[test]
fn test_invert_polarity_flips_delayed_tap() -> Result<(), HaasWidenerError> {
    let mut cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    cfg.mono_bass_enabled = false;
    cfg.mode = HaasMode::Direct;
    cfg.delay_ms = 2.0;
    cfg.delayed_lpf_cutoff_hz = 20_000.0;
    cfg.polarity = HaasPolarity::Normal;
    let mut proc_norm = build_proc(cfg)?;

    cfg.polarity = HaasPolarity::InvertDelayed;
    let mut proc_inv = build_proc(cfg)?;

    let mut i = 0usize;
    let mut saw_diff = false;
    while i < 150 {
        let s = if i == 0 { 1.0 } else { 0.0 };
        let (_, rn) = proc_norm.process_frame(s, s);
        let (_, ri) = proc_inv.process_frame(s, s);
        if rn.abs() > 0.2 {
            assert!(is_approx(rn, -ri, 1e-5));
            saw_diff = true;
        }
        i += 1;
    }
    assert!(saw_diff);
    Ok(())
}

#[test]
fn test_buffer_apis_and_length_mismatch() -> Result<(), HaasWidenerError> {
    let cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    let mut proc = build_proc(cfg)?;
    let mut l = [0.1f32, 0.2, 0.3];
    let mut r = [0.1f32, 0.2];
    assert_eq!(
        proc.process_stereo(&mut l, &mut r),
        Err(HaasWidenerError::BufferLengthMismatch)
    );
    let mut odd = [0.1f32, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved(&mut odd),
        Err(HaasWidenerError::BufferLengthMismatch)
    );

    let mut ok_l = [0.2f32; 64];
    let mut ok_r = [0.2f32; 64];
    proc.process_stereo(&mut ok_l, &mut ok_r)?;
    let mut ok_inter = [0.2f32; 64];
    proc.process_interleaved(&mut ok_inter)?;
    assert_eq!(proc.telemetry().processed_frames, 96);
    Ok(())
}

#[test]
fn test_nan_inf_sanitization_and_reset() -> Result<(), HaasWidenerError> {
    let cfg = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    let mut proc = build_proc(cfg)?;
    let (ol, or) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite() && or.is_finite());
    assert_eq!(proc.telemetry().non_finite_sanitized_count, 2);

    let (ol2, or2) = proc.process_frame(f32::NEG_INFINITY, 0.25);
    assert!(ol2.is_finite() && or2.is_finite());
    assert_eq!(proc.telemetry().non_finite_sanitized_count, 3);

    proc.reset();
    assert_eq!(proc.telemetry().non_finite_sanitized_count, 0);
    assert_eq!(proc.telemetry().processed_frames, 0);
    Ok(())
}

#[test]
fn test_set_config_sample_rate_change() -> Result<(), HaasWidenerError> {
    let cfg48 = HaasWidenerConfig::default_for_sample_rate(48_000.0);
    let mut proc = build_proc(cfg48)?;
    let mut cfg96 = HaasWidenerConfig::default_for_sample_rate(96_000.0);
    cfg96.delay_ms = 10.0;
    proc.set_config(cfg96)?;
    assert!(is_approx(proc.effective_delay_samples() as f32, 960.0, 1.0));
    Ok(())
}
