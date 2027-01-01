use super::{DattorroPlateReverb, PlateReverbConfig, PlateReverbError};

fn first_nonzero_frame(reverb: &mut DattorroPlateReverb, max_frames: usize) -> Option<usize> {
    for i in 0..max_frames {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = reverb.process_sample(inp, inp);
        if l.abs() > 1.0e-7 || r.abs() > 1.0e-7 {
            return Some(i);
        }
    }
    None
}

fn measure_hf_tail_energy(
    reverb: &mut DattorroPlateReverb,
    start_frame: usize,
    total_frames: usize,
) -> f32 {
    let mut prev_l = 0.0_f32;
    let mut prev_r = 0.0_f32;
    let mut diff_energy = 0.0_f32;
    for i in 0..total_frames {
        let inp = if i < 64 {
            if i % 2 == 0 { 0.8 } else { -0.8 }
        } else {
            0.0
        };
        let (l, r) = reverb.process_sample(inp, inp);
        if i >= start_frame {
            let dl = l - prev_l;
            let dr = r - prev_r;
            diff_energy += dl * dl + dr * dr;
        }
        prev_l = l;
        prev_r = r;
    }
    diff_energy
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = PlateReverbConfig::classic_plate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    let err = DattorroPlateReverb::new(cfg).err();
    assert_eq!(err, Some(PlateReverbError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut bad_pre = PlateReverbConfig::classic_plate(48_000.0);
    bad_pre.pre_delay_ms = 120.0;
    assert_eq!(
        DattorroPlateReverb::new(bad_pre).err(),
        Some(PlateReverbError::InvalidPreDelay)
    );

    let mut bad_decay = PlateReverbConfig::classic_plate(48_000.0);
    bad_decay.decay = 1.05;
    assert_eq!(
        DattorroPlateReverb::new(bad_decay).err(),
        Some(PlateReverbError::InvalidDecay)
    );

    let mut bad_damp = PlateReverbConfig::classic_plate(48_000.0);
    bad_damp.damping = f32::NAN;
    assert_eq!(
        DattorroPlateReverb::new(bad_damp).err(),
        Some(PlateReverbError::InvalidDamping)
    );

    let mut bad_mod = PlateReverbConfig::classic_plate(48_000.0);
    bad_mod.mod_depth_samples = 40.0;
    assert_eq!(
        DattorroPlateReverb::new(bad_mod).err(),
        Some(PlateReverbError::InvalidModDepth)
    );

    let mut bad_gain = PlateReverbConfig::classic_plate(48_000.0);
    bad_gain.output_gain = -0.1;
    assert_eq!(
        DattorroPlateReverb::new(bad_gain).err(),
        Some(PlateReverbError::InvalidOutputGain)
    );
}

#[test]
fn pre_delay_delays_wet_impulse_response() {
    let mut cfg0 = PlateReverbConfig::classic_plate(48_000.0);
    cfg0.mix = 1.0;
    cfg0.pre_delay_ms = 0.0;
    let mut r0 = match DattorroPlateReverb::new(cfg0) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut cfg25 = cfg0;
    cfg25.pre_delay_ms = 25.0;
    let mut r25 = match DattorroPlateReverb::new(cfg25) {
        Ok(v) => v,
        Err(_) => return,
    };

    let first0 = first_nonzero_frame(&mut r0, 8_000);
    let first25 = first_nonzero_frame(&mut r25, 8_000);
    assert!(first0.is_some());
    assert!(first25.is_some());
    if let (Some(a), Some(b)) = (first0, first25) {
        let delta = b.saturating_sub(a);
        let target_pre_delay_samples = 1_200usize;
        assert!(delta >= target_pre_delay_samples - 8 && delta <= target_pre_delay_samples + 8);
    }
}

#[test]
fn higher_damping_reduces_high_frequency_tail_energy() {
    let mut bright_cfg = PlateReverbConfig::bright_vocal_plate(48_000.0);
    bright_cfg.mix = 1.0;
    bright_cfg.pre_delay_ms = 0.0;
    bright_cfg.bandwidth = 0.99;
    bright_cfg.decay = 0.85;
    bright_cfg.damping = 0.02;

    let mut dark_cfg = bright_cfg;
    dark_cfg.damping = 0.72;

    let mut bright = match DattorroPlateReverb::new(bright_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut dark = match DattorroPlateReverb::new(dark_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let bright_hf = measure_hf_tail_energy(&mut bright, 12_000, 40_000);
    let dark_hf = measure_hf_tail_energy(&mut dark, 12_000, 40_000);
    assert!(bright_hf > 0.0);
    assert!(dark_hf > 0.0);
    assert!(bright_hf > dark_hf * 1.5);
}

#[test]
fn modulation_changes_tail_and_stereo_channels_decorrelate() {
    let mut static_cfg = PlateReverbConfig::dark_ambient_plate(48_000.0);
    static_cfg.mix = 1.0;
    static_cfg.pre_delay_ms = 0.0;
    static_cfg.mod_depth_samples = 0.0;
    static_cfg.mod_rate_hz = 0.0;

    let mut mod_cfg = static_cfg;
    mod_cfg.mod_depth_samples = 14.0;
    mod_cfg.mod_rate_hz = 1.2;

    let mut static_rev = match DattorroPlateReverb::new(static_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut mod_rev = match DattorroPlateReverb::new(mod_cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut mod_diff = 0.0_f32;
    let mut stereo_diff = 0.0_f32;
    for i in 0..16_000 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (sl, sr) = static_rev.process_sample(inp, inp);
        let (ml, mr) = mod_rev.process_sample(inp, inp);
        mod_diff += (ml - sl).abs() + (mr - sr).abs();
        stereo_diff += (ml - mr).abs();
    }
    assert!(mod_diff > 1.0e-3);
    assert!(stereo_diff > 1.0e-2);
}

#[test]
fn reset_restores_bit_exact_initial_state() {
    let cfg = PlateReverbConfig::classic_plate(44_100.0);
    let mut rev = match DattorroPlateReverb::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut first_pass = [(0.0_f32, 0.0_f32); 512];
    for (i, slot) in first_pass.iter_mut().enumerate() {
        let x = if i == 0 { 0.9 } else { 0.0 };
        *slot = rev.process_sample(x, -x * 0.5);
    }

    rev.reset();
    assert_eq!(rev.telemetry().processed_frames, 0);
    assert_eq!(rev.telemetry().non_finite_sanitized, 0);
    assert_eq!(rev.telemetry().denormals_flushed, 0);

    for (i, prev) in first_pass.iter().enumerate() {
        let x = if i == 0 { 0.9 } else { 0.0 };
        let cur = rev.process_sample(x, -x * 0.5);
        assert_eq!(cur.0.to_bits(), prev.0.to_bits());
        assert_eq!(cur.1.to_bits(), prev.1.to_bits());
    }
}

#[test]
fn non_finite_and_denormal_samples_are_sanitized() {
    let cfg = PlateReverbConfig::classic_plate(48_000.0);
    let mut rev = match DattorroPlateReverb::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let (l1, r1) = rev.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = rev.process_sample(f32::NEG_INFINITY, 1.0e-30);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    assert!(rev.telemetry().non_finite_sanitized >= 3);
    assert!(rev.telemetry().denormals_flushed >= 1);
}

#[test]
fn block_interleaved_and_bypass_interfaces_match() {
    let cfg = PlateReverbConfig::classic_plate(48_000.0);
    let mut rev_a = match DattorroPlateReverb::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut rev_b = match DattorroPlateReverb::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let in_l = [0.5_f32, -0.25, 0.125, 0.0, 0.3, -0.1, 0.0, 0.2];
    let in_r = [0.25_f32, 0.5, -0.125, 0.1, -0.2, 0.4, 0.0, -0.3];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    let mut interleaved = [0.0_f32; 16];
    for i in 0..8 {
        interleaved[i * 2] = in_l[i];
        interleaved[i * 2 + 1] = in_r[i];
    }

    assert!(
        rev_a
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(rev_b.process_interleaved_in_place(&mut interleaved).is_ok());
    for i in 0..8 {
        assert_eq!(out_l[i].to_bits(), interleaved[i * 2].to_bits());
        assert_eq!(out_r[i].to_bits(), interleaved[i * 2 + 1].to_bits());
    }

    let mut short_out = [0.0_f32; 4];
    assert_eq!(
        rev_a
            .process_block(&in_l, &in_r, &mut short_out, &mut out_r)
            .err(),
        Some(PlateReverbError::LengthMismatch)
    );
    let mut odd = [0.0_f32; 3];
    assert_eq!(
        rev_b.process_interleaved_in_place(&mut odd).err(),
        Some(PlateReverbError::LengthMismatch)
    );

    let mut bypass_cfg = cfg;
    bypass_cfg.bypass = true;
    assert!(rev_a.set_config(bypass_cfg).is_ok());
    let (bl, br) = rev_a.process_sample(0.42, -0.73);
    assert_eq!(bl.to_bits(), 0.42_f32.to_bits());
    assert_eq!(br.to_bits(), (-0.73_f32).to_bits());
}
