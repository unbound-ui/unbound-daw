use super::*;

fn build_drum_burst(len: usize) -> ([f32; 4096], [f32; 4096]) {
    let mut left = [0.0f32; 4096];
    let mut right = [0.0f32; 4096];
    let n = if len > 4096 { 4096 } else { len };
    let mut i = 0;
    while i < n {
        let sample = if i >= 200 && i < 260 {
            let phase = ((i - 200) as f64) * 0.45;
            let osc = if (phase as i64) % 2 == 0 { 0.85 } else { -0.85 };
            osc as f32
        } else if i >= 260 && i < 1800 {
            let decay = exp_f64(-((i - 260) as f64) / 600.0);
            let sign = if ((i - 260) / 12) % 2 == 0 { 1.0 } else { -1.0 };
            (0.45 * decay * sign) as f32
        } else {
            0.0
        };
        left[i] = sample;
        right[i] = sample;
        i += 1;
    }
    (left, right)
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let base = TransientShaperConfig::default();
    assert!(base.validate().is_ok());

    assert_eq!(
        TransientShaperProcessor::new(4_000.0, base),
        Err(TransientShaperError::InvalidSampleRate)
    );
    assert_eq!(
        TransientShaperProcessor::new(f64::NAN, base),
        Err(TransientShaperError::InvalidSampleRate)
    );

    let mut bad_attack = base;
    bad_attack.attack_gain_db = 30.0;
    assert_eq!(
        bad_attack.validate(),
        Err(TransientShaperError::InvalidAttackGain)
    );

    let mut bad_slow = base;
    bad_slow.fast_attack_ms = 15.0;
    bad_slow.slow_attack_ms = 10.0;
    assert_eq!(
        bad_slow.validate(),
        Err(TransientShaperError::SlowEnvelopeNotSlower)
    );

    let mut bad_hp = base;
    bad_hp.detector_highpass_hz = 2_000.0;
    assert_eq!(
        bad_hp.validate(),
        Err(TransientShaperError::InvalidDetectorHighpass)
    );

    let err_msg = TransientShaperError::SlowEnvelopeNotSlower.message_zh();
    assert!(err_msg.contains("慢包络"));
}

#[test]
fn presets_validate_and_labels_are_chinese() {
    let presets = [
        TransientPreset::Neutral,
        TransientPreset::DrumPunch,
        TransientPreset::SnareCrack,
        TransientPreset::TightRoom,
        TransientPreset::SustainGlue,
        TransientPreset::AcousticSnap,
    ];
    let mut i = 0;
    while i < presets.len() {
        let preset = presets[i];
        let cfg = TransientShaperConfig::from_preset(preset);
        assert!(cfg.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
        let proc_res = TransientShaperProcessor::with_preset(48_000.0, preset);
        assert!(proc_res.is_ok());
        i += 1;
    }
    assert_eq!(DetectionMode::Peak.label_zh(), "峰值检测");
    assert_eq!(ChannelTopology::MidSide.label_zh(), "中侧独立");
    assert_eq!(ShaperLaw::PunchyDb.label_zh(), "冲击分贝");
    assert_eq!(OutputProtection::HardClip.label_zh(), "硬限幅保护");
}

#[test]
fn attack_boost_enhances_transient_onset() {
    let mut cfg = TransientShaperConfig::from_preset(TransientPreset::DrumPunch);
    cfg.protection = OutputProtection::Off;
    cfg.sustain_gain_db = 0.0;
    cfg.smoothing_ms = 0.0;
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let (mut left, mut right) = build_drum_burst(2400);
    let orig_left = left;
    let res = proc.process_block(&mut left[..2400], &mut right[..2400]);
    assert!(res.is_ok());

    let mut orig_onset_energy = 0.0f64;
    let mut shaped_onset_energy = 0.0f64;
    let mut i = 200;
    while i < 280 {
        let o = f64::from(orig_left[i]);
        let s = f64::from(left[i]);
        orig_onset_energy += o * o;
        shaped_onset_energy += s * s;
        i += 1;
    }
    assert!(shaped_onset_energy > orig_onset_energy * 1.15);
    assert!(proc.telemetry().peak_attack_gain_db > 1.0);
    assert_eq!(proc.telemetry().frames_processed, 2400);
    assert_eq!(proc.latency_samples(), 0);
}

#[test]
fn sustain_cut_reduces_tail_energy() {
    let mut cfg = TransientShaperConfig::from_preset(TransientPreset::TightRoom);
    cfg.attack_gain_db = 0.0;
    cfg.sustain_gain_db = -14.0;
    cfg.fast_attack_ms = 0.5;
    cfg.fast_release_ms = 12.0;
    cfg.slow_attack_ms = 10.0;
    cfg.slow_release_ms = 240.0;
    cfg.sensitivity = 3.0;
    cfg.protection = OutputProtection::Off;
    cfg.smoothing_ms = 0.0;
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let mut left = [0.0f32; 4096];
    let mut right = [0.0f32; 4096];
    let mut i = 0;
    while i < 4096 {
        let sample = if i >= 100 && i < 1200 {
            let sign = if (i / 10) % 2 == 0 { 1.0 } else { -1.0 };
            (0.9 * sign) as f32
        } else if i >= 1200 && i < 3800 {
            let sign = if (i / 10) % 2 == 0 { 1.0 } else { -1.0 };
            (0.25 * sign) as f32
        } else {
            0.0
        };
        left[i] = sample;
        right[i] = sample;
        i += 1;
    }
    let orig_left = left;
    let res = proc.process_block(&mut left, &mut right);
    assert!(res.is_ok());

    let mut orig_tail_energy = 0.0f64;
    let mut shaped_tail_energy = 0.0f64;
    let mut j = 1500;
    while j < 3600 {
        let o = f64::from(orig_left[j]);
        let s = f64::from(left[j]);
        orig_tail_energy += o * o;
        shaped_tail_energy += s * s;
        j += 1;
    }
    assert!(shaped_tail_energy < orig_tail_energy * 0.7);
    assert!(proc.telemetry().min_sustain_gain_db < -3.0);
}

#[test]
fn bypass_and_delta_listen_behave_correctly() {
    let mut cfg = TransientShaperConfig::from_preset(TransientPreset::SnareCrack);
    cfg.protection = OutputProtection::Off;
    cfg.smoothing_ms = 0.0;
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    proc.set_bypass(true);
    proc.snap_smoothing();
    let (l_out, r_out) = proc.process_sample(0.42, -0.37);
    assert!((l_out - 0.42).abs() < 1.0e-6);
    assert!((r_out + 0.37).abs() < 1.0e-6);
    assert!(proc.is_bypassed());

    proc.set_bypass(false);
    proc.set_delta_listen(true);
    proc.snap_smoothing();
    let mut neutral_cfg = TransientShaperConfig::default();
    neutral_cfg.protection = OutputProtection::Off;
    neutral_cfg.smoothing_ms = 0.0;
    let res = proc.set_config(neutral_cfg);
    assert!(res.is_ok());
    proc.snap_smoothing();
    let (dl, dr) = proc.process_sample(0.5, -0.5);
    assert!(dl.abs() < 1.0e-5);
    assert!(dr.abs() < 1.0e-5);
    assert!(proc.is_delta_listen());
}

#[test]
fn non_finite_inputs_are_sanitized_and_protection_clamps() {
    let mut cfg = TransientShaperConfig::from_preset(TransientPreset::SnareCrack);
    cfg.protection = OutputProtection::HardClip;
    cfg.output_trim_db = 12.0;
    cfg.smoothing_ms = 0.0;
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let (l1, r1) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());
    assert!(proc.telemetry().sanitized_non_finite_count >= 2);

    let (l2, r2) = proc.process_sample(0.95, -0.95);
    assert!(l2 <= 1.0 && l2 >= -1.0);
    assert!(r2 <= 1.0 && r2 >= -1.0);
    assert!(proc.telemetry().protection_clamp_count >= 1);
}

#[test]
fn reset_is_bit_exact_and_deterministic() {
    let cfg = TransientShaperConfig::from_preset(TransientPreset::AcousticSnap);
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let initial_digest = proc.state_digest();
    let (mut left_a, mut right_a) = build_drum_burst(512);
    let mut left_b = left_a;
    let mut right_b = right_a;

    assert!(
        proc.process_block(&mut left_a[..512], &mut right_a[..512])
            .is_ok()
    );
    assert_ne!(proc.state_digest(), initial_digest);

    proc.reset();
    assert_eq!(proc.state_digest(), initial_digest);
    assert_eq!(proc.telemetry().frames_processed, 0);

    assert!(
        proc.process_block(&mut left_b[..512], &mut right_b[..512])
            .is_ok()
    );
    let mut i = 0;
    while i < 512 {
        assert_eq!(left_a[i].to_bits(), left_b[i].to_bits());
        assert_eq!(right_a[i].to_bits(), right_b[i].to_bits());
        i += 1;
    }
}

#[test]
fn buffer_mismatch_and_helper_functions_work() {
    let cfg = TransientShaperConfig::default();
    let mut left = [0.1f32; 8];
    let mut right = [0.1f32; 7];
    let res = shape_stereo_transient_slice(48_000.0, cfg, &mut left, &mut right);
    assert_eq!(res, Err(TransientShaperError::BufferLengthMismatch));

    let mut l64 = [0.25f64; 16];
    let mut r64 = [-0.25f64; 16];
    let Ok(mut proc) = TransientShaperProcessor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    assert!(proc.process_block_f64(&mut l64, &mut r64).is_ok());
    assert_eq!(recommended_buffer_min_frames(48_000.0), 96);
    assert_eq!(recommended_buffer_min_frames(0.0), 0);
}
