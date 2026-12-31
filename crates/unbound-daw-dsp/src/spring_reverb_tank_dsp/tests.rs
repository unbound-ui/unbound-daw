use super::{SpringReverbTankConfig, SpringReverbTankDsp, SpringReverbTankError};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = SpringReverbTankConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbTankError::InvalidSampleRate)
    );

    cfg = SpringReverbTankConfig::default();
    cfg.decay = 1.2;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidDecay));

    cfg = SpringReverbTankConfig::default();
    cfg.dispersion = f32::NAN;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbTankError::InvalidDispersion)
    );

    cfg = SpringReverbTankConfig::default();
    cfg.damping = 1.0;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidDamping));

    cfg = SpringReverbTankConfig::default();
    cfg.wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidWetMix));

    cfg = SpringReverbTankConfig::default();
    cfg.cross_mix = 0.8;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidCrossMix));

    cfg = SpringReverbTankConfig::default();
    cfg.drive = 0.0;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidDrive));

    cfg = SpringReverbTankConfig::default();
    cfg.knock_threshold = 0.5;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbTankError::InvalidKnockThreshold)
    );

    cfg = SpringReverbTankConfig::default();
    cfg.knock_suppression = 1.5;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbTankError::InvalidKnockSuppression)
    );

    cfg = SpringReverbTankConfig::default();
    cfg.tank_length_scale = 0.1;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbTankError::InvalidTankLengthScale)
    );

    cfg = SpringReverbTankConfig::default();
    cfg.mod_depth_samples = 20.0;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidModDepth));

    cfg = SpringReverbTankConfig::default();
    cfg.mod_rate_hz = 10.0;
    assert_eq!(cfg.validate(), Err(SpringReverbTankError::InvalidModRate));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        SpringReverbTankError::InvalidSampleRate,
        SpringReverbTankError::InvalidDecay,
        SpringReverbTankError::InvalidDispersion,
        SpringReverbTankError::InvalidDamping,
        SpringReverbTankError::InvalidWetMix,
        SpringReverbTankError::InvalidCrossMix,
        SpringReverbTankError::InvalidDrive,
        SpringReverbTankError::InvalidKnockThreshold,
        SpringReverbTankError::InvalidKnockSuppression,
        SpringReverbTankError::InvalidTankLengthScale,
        SpringReverbTankError::InvalidModDepth,
        SpringReverbTankError::InvalidModRate,
        SpringReverbTankError::BufferLengthMismatch,
    ];
    for err in errors {
        let text = err.as_str();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn impulse_response_is_finite_and_decays() {
    let cfg = SpringReverbTankConfig {
        wet_mix: 1.0,
        decay: 0.7,
        ..SpringReverbTankConfig::default()
    };
    let Ok(mut dsp) = SpringReverbTankDsp::new(cfg) else {
        assert!(false, "初始化弹簧混响水槽失败");
        return;
    };

    let mut early_energy = 0.0_f32;
    let mut late_energy = 0.0_f32;

    for idx in 0..8_192 {
        let input = if idx == 0 { 0.8 } else { 0.0 };
        let (out_l, out_r) = dsp.process_frame(input, input * 0.9);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        let energy = out_l * out_l + out_r * out_r;
        if (1_000..4_000).contains(&idx) {
            early_energy += energy;
        } else if idx >= 5_500 {
            late_energy += energy;
        }
    }

    assert!(early_energy > 0.001);
    assert!(late_energy < early_energy);
    assert_eq!(dsp.telemetry().processed_frames, 8_192);
}

#[test]
fn knock_transient_suppressor_reduces_gain_on_spike() {
    let cfg = SpringReverbTankConfig {
        knock_threshold: 2.0,
        knock_suppression: 0.85,
        wet_mix: 0.8,
        ..SpringReverbTankConfig::default()
    };
    let Ok(mut dsp) = SpringReverbTankDsp::new(cfg) else {
        assert!(false, "初始化弹簧混响水槽失败");
        return;
    };

    for _ in 0..1_024 {
        let _ = dsp.process_frame(0.01, 0.01);
    }
    let baseline_gain = dsp.telemetry().knock_gain;
    assert!(baseline_gain > 0.98);

    let mut min_gain = 1.0_f32;
    let mut triggered = false;
    for _ in 0..256 {
        let _ = dsp.process_frame(0.95, -0.95);
        let tel = dsp.telemetry();
        if tel.knock_gain < min_gain {
            min_gain = tel.knock_gain;
        }
        if tel.knock_active {
            triggered = true;
        }
    }

    assert!(triggered);
    assert!(min_gain < 0.7);
}

#[test]
fn sanitizes_non_finite_inputs_and_recovers() {
    let Ok(mut dsp) = SpringReverbTankDsp::new(SpringReverbTankConfig::default()) else {
        assert!(false, "初始化弹簧混响水槽失败");
        return;
    };

    let (l1, r1) = dsp.process_frame(f32::NAN, f32::INFINITY);
    let (l2, r2) = dsp.process_frame(f32::NEG_INFINITY, 0.2);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    assert_eq!(dsp.telemetry().sanitized_samples, 3);
}

#[test]
fn stereo_block_processing_checks_length_mismatch() {
    let Ok(mut dsp) = SpringReverbTankDsp::new(SpringReverbTankConfig::default()) else {
        assert!(false, "初始化弹簧混响水槽失败");
        return;
    };

    let in_l = [0.1_f32; 8];
    let in_r = [0.1_f32; 8];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 4];

    assert_eq!(
        dsp.process_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(SpringReverbTankError::BufferLengthMismatch)
    );

    let mut out_r_ok = [0.0_f32; 8];
    assert!(
        dsp.process_stereo(&in_l, &in_r, &mut out_l, &mut out_r_ok)
            .is_ok()
    );
    assert_eq!(dsp.telemetry().processed_frames, 8);
}

#[test]
fn reset_clears_state_and_telemetry() {
    let Ok(mut dsp) = SpringReverbTankDsp::new(SpringReverbTankConfig::default()) else {
        assert!(false, "初始化弹簧混响水槽失败");
        return;
    };

    for _ in 0..512 {
        let _ = dsp.process_frame(0.5, -0.5);
    }
    assert!(dsp.telemetry().processed_frames > 0);
    assert!(dsp.telemetry().peak_abs > 0.0);

    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.sanitized_samples, 0);
    assert_eq!(tel.peak_abs, 0.0);
    assert_eq!(tel.knock_gain, 1.0);
    assert!(!tel.knock_active);
}

#[test]
fn dispersive_allpass_produces_nonzero_tail_with_dispersion_change() {
    let cfg_a = SpringReverbTankConfig {
        dispersion: 0.2,
        wet_mix: 1.0,
        ..SpringReverbTankConfig::default()
    };
    let cfg_b = SpringReverbTankConfig {
        dispersion: 0.85,
        wet_mix: 1.0,
        ..SpringReverbTankConfig::default()
    };
    let Ok(mut dsp_a) = SpringReverbTankDsp::new(cfg_a) else {
        assert!(false, "初始化低色散水槽失败");
        return;
    };
    let Ok(mut dsp_b) = SpringReverbTankDsp::new(cfg_b) else {
        assert!(false, "初始化高色散水槽失败");
        return;
    };

    let mut diff_sum = 0.0_f32;
    for idx in 0..2_048 {
        let x = if idx == 0 { 0.7 } else { 0.0 };
        let (al, _) = dsp_a.process_frame(x, x);
        let (bl, _) = dsp_b.process_frame(x, x);
        diff_sum += (al - bl).abs();
    }
    assert!(diff_sum > 0.01);
}
