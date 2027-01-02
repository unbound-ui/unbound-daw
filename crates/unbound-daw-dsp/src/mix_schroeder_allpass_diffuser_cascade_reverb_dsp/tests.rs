use super::{
    AllpassDiffuserCascade, AllpassStage, DampedFeedbackComb, OnePoleDamper,
    SchroederAllpassReverb, SchroederReverbConfig, SchroederReverbError,
};

#[test]
fn single_allpass_preserves_impulse_energy() {
    let stage_res = AllpassStage::<64>::new(17, 0.65);
    assert!(stage_res.is_ok());
    let mut stage = match stage_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let mut energy = 0.0_f64;
    let mut idx = 0;
    while idx < 4096 {
        let input = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
        let y = stage.process_sample(input);
        assert!(y.is_finite());
        energy += (y as f64) * (y as f64);
        idx += 1;
    }
    assert!((energy - 1.0).abs() < 1.0e-4);
}

#[test]
fn four_stage_prime_allpass_cascade_diffuses_and_conserves_energy() {
    let cascade_res = AllpassDiffuserCascade::new([113, 197, 337, 521], 0.625);
    assert!(cascade_res.is_ok());
    let mut cascade = match cascade_res {
        Ok(c) => c,
        Err(_) => return,
    };

    let mut energy = 0.0_f64;
    let mut peak = 0.0_f32;
    let mut active_samples = 0_usize;
    let mut idx = 0;
    while idx < 24_000 {
        let input = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
        let y = cascade.process_sample(input);
        assert!(y.is_finite());
        energy += (y as f64) * (y as f64);
        let a = y.abs();
        if a > peak {
            peak = a;
        }
        if a > 1.0e-4 {
            active_samples += 1;
        }
        idx += 1;
    }
    assert!((energy - 1.0).abs() < 1.0e-2);
    assert!(peak < 0.75);
    assert!(active_samples > 64);
}

#[test]
fn one_pole_damper_attenuates_nyquist_more_than_dc() {
    let damper_res = OnePoleDamper::new(0.75);
    assert!(damper_res.is_ok());
    let mut dc_damper = match damper_res {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut hf_damper = dc_damper.clone();

    let mut dc_out = 0.0_f32;
    let mut hf_abs_sum = 0.0_f32;
    let mut idx = 0;
    while idx < 256 {
        dc_out = dc_damper.process_sample(1.0);
        let alt = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let hf_y = hf_damper.process_sample(alt);
        if idx >= 128 {
            hf_abs_sum += hf_y.abs();
        }
        idx += 1;
    }
    let hf_avg_abs = hf_abs_sum / 128.0;
    assert!((dc_out - 1.0).abs() < 1.0e-3);
    assert!(hf_avg_abs < 0.25);
}

#[test]
fn damped_feedback_comb_tail_responds_to_feedback_and_damping() {
    let short_res = DampedFeedbackComb::<2048>::new(251, 0.45, 0.2);
    let long_res = DampedFeedbackComb::<2048>::new(251, 0.85, 0.2);
    let damped_res = DampedFeedbackComb::<2048>::new(251, 0.85, 0.8);
    assert!(short_res.is_ok() && long_res.is_ok() && damped_res.is_ok());
    let (mut short_comb, mut long_comb, mut damped_comb) = match (short_res, long_res, damped_res) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => return,
    };

    let mut short_energy = 0.0_f64;
    let mut long_energy = 0.0_f64;
    let mut damped_hf_energy = 0.0_f64;
    let mut bright_hf_energy = 0.0_f64;

    let mut idx = 0;
    while idx < 6000 {
        let burst = if idx < 32 {
            if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 }
        } else {
            0.0_f32
        };
        let s = short_comb.process_sample(burst);
        let l = long_comb.process_sample(burst);
        let d = damped_comb.process_sample(burst);
        if idx >= 1000 {
            short_energy += (s as f64) * (s as f64);
            long_energy += (l as f64) * (l as f64);
            bright_hf_energy += (l as f64) * (l as f64);
            damped_hf_energy += (d as f64) * (d as f64);
        }
        idx += 1;
    }

    assert!(long_energy > short_energy * 5.0);
    assert!(damped_hf_energy < bright_hf_energy * 0.5);
}

#[test]
fn stereo_decorrelation_creates_distinct_left_right_tails() {
    let mut cfg = SchroederReverbConfig::default();
    cfg.dry_mix = 0.0;
    cfg.wet_mix = 1.0;
    cfg.stereo_decorrelation_samples = 29;
    let rev_res = SchroederAllpassReverb::new(cfg);
    assert!(rev_res.is_ok());
    let mut rev = match rev_res {
        Ok(r) => r,
        Err(_) => return,
    };

    let mut diff_energy = 0.0_f64;
    let mut idx = 0;
    while idx < 4096 {
        let x = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
        let (l, r) = rev.process_sample_stereo(x, x);
        let diff = (l - r) as f64;
        diff_energy += diff * diff;
        idx += 1;
    }
    assert!(diff_energy > 1.0e-3);

    let mut sym_cfg = cfg;
    sym_cfg.stereo_decorrelation_samples = 0;
    let sym_res = SchroederAllpassReverb::new(sym_cfg);
    assert!(sym_res.is_ok());
    let mut sym = match sym_res {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut sym_diff = 0.0_f32;
    let mut k = 0;
    while k < 4096 {
        let x = if k == 0 { 1.0_f32 } else { 0.0_f32 };
        let (l, r) = sym.process_sample_stereo(x, x);
        let d = (l - r).abs();
        if d > sym_diff {
            sym_diff = d;
        }
        k += 1;
    }
    assert!(sym_diff == 0.0);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let cfg = SchroederReverbConfig::default();
    let rev_res = SchroederAllpassReverb::new(cfg);
    assert!(rev_res.is_ok());
    let mut rev = match rev_res {
        Ok(r) => r,
        Err(_) => return,
    };

    let bad_inputs = [
        (f32::NAN, 0.5_f32),
        (f32::INFINITY, f32::NEG_INFINITY),
        (0.25_f32, f32::NAN),
    ];
    let mut idx = 0;
    while idx < bad_inputs.len() {
        let (l, r) = rev.process_sample_stereo(bad_inputs[idx].0, bad_inputs[idx].1);
        assert!(l.is_finite());
        assert!(r.is_finite());
        idx += 1;
    }
    assert_eq!(rev.diagnostics().non_finite_inputs_sanitized, 4);

    let mut n = 0;
    while n < 2048 {
        let x = if n == 0 { 0.5_f32 } else { 0.0_f32 };
        let (l, r) = rev.process_sample_stereo(x, x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        n += 1;
    }
}

#[test]
fn reset_clears_all_delay_and_filter_state() {
    let mut cfg = SchroederReverbConfig::default();
    cfg.dry_mix = 0.0;
    cfg.wet_mix = 1.0;
    let fresh_res = SchroederAllpassReverb::new(cfg);
    let active_res = SchroederAllpassReverb::new(cfg);
    assert!(fresh_res.is_ok() && active_res.is_ok());
    let (mut fresh, mut active) = match (fresh_res, active_res) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };

    let mut idx = 0;
    while idx < 3000 {
        let x = if idx < 64 { 0.7_f32 } else { 0.0_f32 };
        let _ = active.process_sample_stereo(x, -x);
        idx += 1;
    }
    assert!(active.diagnostics().processed_frames == 3000);

    active.reset();
    assert_eq!(active.diagnostics().processed_frames, 0);
    assert_eq!(active.diagnostics().non_finite_inputs_sanitized, 0);
    assert_eq!(active.diagnostics().peak_output_abs, 0.0);

    let mut k = 0;
    while k < 2048 {
        let (l, r) = active.process_sample_stereo(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
        k += 1;
    }

    active.reset();
    let mut m = 0;
    while m < 2048 {
        let x = if m == 0 { 0.8_f32 } else { 0.0_f32 };
        let a = active.process_sample_stereo(x, x * 0.5);
        let b = fresh.process_sample_stereo(x, x * 0.5);
        assert_eq!(a, b);
        m += 1;
    }
}

#[test]
fn pre_delay_shifts_wet_onset() {
    let mut cfg = SchroederReverbConfig::default();
    cfg.dry_mix = 0.0;
    cfg.wet_mix = 1.0;
    cfg.pre_delay_samples = 64;
    let rev_res = SchroederAllpassReverb::new(cfg);
    assert!(rev_res.is_ok());
    let mut rev = match rev_res {
        Ok(r) => r,
        Err(_) => return,
    };

    let mut idx = 0;
    while idx < 64 {
        let x = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
        let (l, r) = rev.process_sample_stereo(x, x);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
        idx += 1;
    }
}

#[test]
fn block_processing_matches_sample_processing_and_checks_length() {
    let cfg = SchroederReverbConfig::default();
    let a_res = SchroederAllpassReverb::new(cfg);
    let b_res = SchroederAllpassReverb::new(cfg);
    assert!(a_res.is_ok() && b_res.is_ok());
    let (mut sample_rev, mut block_rev) = match (a_res, b_res) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };

    let mut left_block = [0.0_f32; 512];
    let mut right_block = [0.0_f32; 512];
    left_block[0] = 1.0;
    right_block[0] = -0.5;
    left_block[120] = 0.4;
    right_block[120] = 0.3;

    let mut left_ref = left_block;
    let mut right_ref = right_block;
    let mut idx = 0;
    while idx < 512 {
        let (l, r) = sample_rev.process_sample_stereo(left_ref[idx], right_ref[idx]);
        left_ref[idx] = l;
        right_ref[idx] = r;
        idx += 1;
    }

    let ok = block_rev.process_block_stereo(&mut left_block, &mut right_block);
    assert!(ok.is_ok());
    assert_eq!(left_block, left_ref);
    assert_eq!(right_block, right_ref);

    let mut short_right = [0.0_f32; 16];
    let mismatch = block_rev.process_block_stereo(&mut left_block, &mut short_right);
    assert_eq!(mismatch, Err(SchroederReverbError::BufferLengthMismatch));
}

#[test]
fn validation_errors_report_simplified_chinese_messages() {
    let mut bad_sr = SchroederReverbConfig::default();
    bad_sr.sample_rate_hz = 0.0;
    assert_eq!(
        SchroederAllpassReverb::new(bad_sr).err(),
        Some(SchroederReverbError::InvalidSampleRate)
    );

    let mut bad_diff = SchroederReverbConfig::default();
    bad_diff.input_diffusion = 0.99;
    assert_eq!(
        SchroederAllpassReverb::new(bad_diff).err(),
        Some(SchroederReverbError::InvalidDiffusion)
    );

    let mut bad_fb = SchroederReverbConfig::default();
    bad_fb.decay_feedback = 1.0;
    assert_eq!(
        SchroederAllpassReverb::new(bad_fb).err(),
        Some(SchroederReverbError::InvalidDecayFeedback)
    );

    let mut bad_damp = SchroederReverbConfig::default();
    bad_damp.damping = -0.1;
    assert_eq!(
        SchroederAllpassReverb::new(bad_damp).err(),
        Some(SchroederReverbError::InvalidDamping)
    );

    let mut bad_offset = SchroederReverbConfig::default();
    bad_offset.stereo_decorrelation_samples = SchroederReverbConfig::max_stereo_offset() + 1;
    assert_eq!(
        SchroederAllpassReverb::new(bad_offset).err(),
        Some(SchroederReverbError::InvalidStereoOffset)
    );

    let cutoff_err = SchroederReverbConfig::damping_from_cutoff_hz(48_000.0, 30_000.0);
    assert_eq!(cutoff_err, Err(SchroederReverbError::InvalidDampingCutoff));

    let all_errors = [
        SchroederReverbError::InvalidSampleRate,
        SchroederReverbError::InvalidDiffusion,
        SchroederReverbError::InvalidDecayFeedback,
        SchroederReverbError::InvalidDamping,
        SchroederReverbError::InvalidDampingCutoff,
        SchroederReverbError::InvalidMix,
        SchroederReverbError::InvalidGain,
        SchroederReverbError::InvalidStereoOffset,
        SchroederReverbError::InvalidPreDelay,
        SchroederReverbError::InvalidStageDelay,
        SchroederReverbError::InvalidCombDelay,
        SchroederReverbError::BufferLengthMismatch,
    ];
    let mut idx = 0;
    while idx < all_errors.len() {
        let msg = all_errors[idx].as_str();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }
}

#[test]
fn runtime_setters_update_parameters_safely() {
    let cfg = SchroederReverbConfig::default();
    let rev_res = SchroederAllpassReverb::new(cfg);
    assert!(rev_res.is_ok());
    let mut rev = match rev_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(rev.set_diffusion(0.5, 0.45).is_ok());
    assert!(rev.set_decay_feedback(0.82).is_ok());
    assert!(rev.set_damping(0.4).is_ok());
    assert!(rev.set_damping_cutoff_hz(6_000.0).is_ok());
    assert!(rev.set_mix(0.6, 0.4).is_ok());
    assert!(rev.set_stereo_decorrelation(19).is_ok());
    assert!(rev.set_pre_delay_samples(32).is_ok());

    let mut mono = [0.0_f32; 128];
    mono[0] = 0.75;
    rev.process_block_mono(&mut mono);
    assert!(mono[0].is_finite());
    assert!(rev.diagnostics().processed_frames == 128);
}
