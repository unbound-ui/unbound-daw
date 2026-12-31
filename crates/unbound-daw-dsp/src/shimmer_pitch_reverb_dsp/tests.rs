use super::{
    ShimmerPitchReverb, ShimmerReverbConfig, ShimmerReverbError, abs_f32, exp_approx, hann_window,
    pow2_approx,
};

#[test]
fn default_config_is_valid() {
    let cfg = ShimmerReverbConfig::default();
    assert!(cfg.validate().is_ok());
    assert!(ShimmerPitchReverb::new(cfg).is_ok());
}

#[test]
fn rejects_invalid_sample_rate_with_chinese_error() {
    let mut cfg = ShimmerReverbConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = ShimmerPitchReverb::new(cfg);
    match err {
        Err(ShimmerReverbError::InvalidSampleRate { .. }) => {}
        _ => assert!(false),
    }
    let cfg_nan = ShimmerReverbConfig {
        sample_rate_hz: f32::NAN,
        ..ShimmerReverbConfig::default()
    };
    assert!(ShimmerPitchReverb::new(cfg_nan).is_err());
}

#[test]
fn rejects_invalid_parameters() {
    let bad_decay = ShimmerReverbConfig {
        decay: 1.2,
        ..ShimmerReverbConfig::default()
    };
    assert!(ShimmerPitchReverb::new(bad_decay).is_err());

    let bad_shimmer = ShimmerReverbConfig {
        shimmer_amount: -0.1,
        ..ShimmerReverbConfig::default()
    };
    assert!(ShimmerPitchReverb::new(bad_shimmer).is_err());

    let bad_grain = ShimmerReverbConfig {
        grain_size_samples: 8,
        ..ShimmerReverbConfig::default()
    };
    assert!(ShimmerPitchReverb::new(bad_grain).is_err());

    let bad_mix = ShimmerReverbConfig {
        mix: 1.5,
        ..ShimmerReverbConfig::default()
    };
    assert!(ShimmerPitchReverb::new(bad_mix).is_err());
}

#[test]
fn rejects_mismatched_buffer_lengths() {
    let cfg = ShimmerReverbConfig::default();
    let Ok(mut dsp) = ShimmerPitchReverb::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 4];
    let res = dsp.process_block(&mut left, &mut right);
    match res {
        Err(ShimmerReverbError::InvalidBufferLength {
            left_len: 8,
            right_len: 4,
        }) => {}
        _ => assert!(false),
    }
}

#[test]
fn dry_mix_passes_signal_through_cleanly() {
    let cfg = ShimmerReverbConfig {
        mix: 0.0,
        ..ShimmerReverbConfig::default()
    };
    let Ok(mut dsp) = ShimmerPitchReverb::new(cfg) else {
        assert!(false);
        return;
    };
    let (out_l, out_r) = dsp.process_sample(0.42, -0.37);
    assert!(abs_f32(out_l - 0.42) < 1.0e-6);
    assert!(abs_f32(out_r + 0.37) < 1.0e-6);
}

#[test]
fn impulse_produces_finite_decaying_tail_and_shimmer() {
    let cfg = ShimmerReverbConfig {
        sample_rate_hz: 48_000.0,
        decay: 0.72,
        damping: 0.45,
        shimmer_amount: 0.8,
        pitch_semitones: 12.0,
        grain_size_samples: 512,
        pre_delay_samples: 32,
        diffusion: 0.6,
        mod_rate_hz: 0.4,
        mod_depth_samples: 4.0,
        low_cut_hz: 120.0,
        mix: 1.0,
    };
    let Ok(mut dsp) = ShimmerPitchReverb::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    left[0] = 0.9;
    right[0] = 0.9;
    let Ok(_) = dsp.process_block(&mut left, &mut right) else {
        assert!(false);
        return;
    };

    let mut tail_energy = 0.0_f32;
    let mut all_finite = true;
    for _ in 0..80 {
        let mut bl = [0.0_f32; 256];
        let mut br = [0.0_f32; 256];
        let Ok(_) = dsp.process_block(&mut bl, &mut br) else {
            assert!(false);
            return;
        };
        for i in 0..256 {
            if !bl[i].is_finite() || !br[i].is_finite() {
                all_finite = false;
            }
            tail_energy += bl[i] * bl[i] + br[i] * br[i];
        }
    }
    assert!(all_finite);
    assert!(tail_energy > 1.0e-4);
    let tel = dsp.telemetry();
    assert!(tel.shimmer_peak > 0.0);
    assert!(tel.output_peak <= 2.5);
    assert_eq!(tel.processed_frames, 256 * 81);
}

#[test]
fn silence_and_reset_stay_clean() {
    let Ok(mut dsp) = ShimmerPitchReverb::new(ShimmerReverbConfig::default()) else {
        assert!(false);
        return;
    };
    let (l0, r0) = dsp.process_sample(0.5, -0.5);
    assert!(l0.is_finite() && r0.is_finite());

    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.saturated_samples, 0);
    assert!(abs_f32(tel.output_peak) < 1.0e-12);

    let (ls, rs) = dsp.process_sample(0.0, 0.0);
    assert!(abs_f32(ls) < 1.0e-12);
    assert!(abs_f32(rs) < 1.0e-12);
}

#[test]
fn math_helpers_are_accurate_and_bounded() {
    assert!(abs_f32(pow2_approx(0.0) - 1.0) < 1.0e-4);
    assert!(abs_f32(pow2_approx(1.0) - 2.0) < 1.0e-4);
    assert!(abs_f32(pow2_approx(-1.0) - 0.5) < 1.0e-4);
    assert!(abs_f32(exp_approx(0.0) - 1.0) < 1.0e-4);
    assert!(exp_approx(-10.0) > 0.0 && exp_approx(-10.0) < 0.01);
    assert!(abs_f32(hann_window(0.0)) < 1.0e-4);
    assert!(abs_f32(hann_window(0.5) - 1.0) < 1.0e-4);
    assert!(abs_f32(hann_window(0.25) + hann_window(0.75) - 1.0) < 1.0e-3);
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let Ok(mut dsp) = ShimmerPitchReverb::new(ShimmerReverbConfig::default()) else {
        assert!(false);
        return;
    };
    let (out_l, out_r) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert!(out_l.is_finite());
    assert!(out_r.is_finite());
}

#[test]
fn set_config_updates_parameters_safely() {
    let Ok(mut dsp) = ShimmerPitchReverb::new(ShimmerReverbConfig::default()) else {
        assert!(false);
        return;
    };
    let next = ShimmerReverbConfig {
        decay: 0.9,
        damping: 0.25,
        pitch_semitones: 7.0,
        ..ShimmerReverbConfig::default()
    };
    assert!(dsp.set_config(next).is_ok());
    assert_eq!(dsp.config(), next);
    let bad = ShimmerReverbConfig { decay: 5.0, ..next };
    assert!(dsp.set_config(bad).is_err());
    assert_eq!(dsp.config(), next);
}
