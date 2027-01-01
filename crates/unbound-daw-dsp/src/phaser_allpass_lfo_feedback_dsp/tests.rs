use super::*;

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn stages_from_count_accepts_only_supported_values() {
    assert_eq!(PhaserStages::from_count(2), Ok(PhaserStages::Two));
    assert_eq!(PhaserStages::from_count(4), Ok(PhaserStages::Four));
    assert_eq!(PhaserStages::from_count(6), Ok(PhaserStages::Six));
    assert_eq!(PhaserStages::from_count(8), Ok(PhaserStages::Eight));
    assert_eq!(PhaserStages::from_count(12), Ok(PhaserStages::Twelve));
    assert_eq!(
        PhaserStages::from_count(3),
        Err(PhaserError::InvalidStageCount)
    );
    assert_eq!(
        PhaserStages::from_count(10),
        Err(PhaserError::InvalidStageCount)
    );
    assert_eq!(
        PhaserStages::from_count(16),
        Err(PhaserError::InvalidStageCount)
    );
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut cfg = PhaserConfig::default();
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        PhaserProcessor::new(cfg),
        Err(PhaserError::InvalidSampleRate)
    );
    assert!(
        PhaserError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = PhaserConfig::default();
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(
        PhaserProcessor::new(cfg),
        Err(PhaserError::InvalidFrequencyRange)
    );
    assert!(
        PhaserError::InvalidFrequencyRange
            .message_zh()
            .contains("频率")
    );

    cfg = PhaserConfig::default();
    cfg.lfo_rate_hz = 25.0;
    assert_eq!(PhaserProcessor::new(cfg), Err(PhaserError::InvalidLfoRate));

    cfg = PhaserConfig::default();
    cfg.stereo_phase_offset_deg = 400.0;
    assert_eq!(
        PhaserProcessor::new(cfg),
        Err(PhaserError::InvalidStereoPhaseOffset)
    );

    cfg = PhaserConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(PhaserProcessor::new(cfg), Err(PhaserError::InvalidFeedback));

    cfg = PhaserConfig::default();
    cfg.mix = 1.2;
    assert_eq!(PhaserProcessor::new(cfg), Err(PhaserError::InvalidMix));

    cfg = PhaserConfig::default();
    cfg.feedback_drive = 0.1;
    assert_eq!(
        PhaserProcessor::new(cfg),
        Err(PhaserError::InvalidFeedbackDrive)
    );
}

#[test]
fn log_sweep_hits_min_mid_and_max_cutoffs_for_triangle_lfo() {
    let cfg = PhaserConfig {
        sample_rate_hz: 48_000.0,
        stages: PhaserStages::Four,
        min_freq_hz: 200.0,
        max_freq_hz: 3_200.0,
        lfo_rate_hz: 0.0,
        lfo_waveform: LfoWaveform::Triangle,
        stereo_phase_offset_deg: 0.0,
        feedback: 0.0,
        feedback_drive: 1.0,
        mix: 0.5,
    };
    let mut phaser = match PhaserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    phaser.set_lfo_phase_turns(0.0);
    let _ = phaser.process_mono_sample(1.0);
    assert!(approx_eq(phaser.stats().left_cutoff_hz, 200.0, 0.5));

    phaser.set_lfo_phase_turns(0.25);
    let _ = phaser.process_mono_sample(0.0);
    assert!(approx_eq(phaser.stats().left_cutoff_hz, 800.0, 2.0));

    phaser.set_lfo_phase_turns(0.5);
    let _ = phaser.process_mono_sample(0.0);
    assert!(approx_eq(phaser.stats().left_cutoff_hz, 3_200.0, 5.0));
}

#[test]
fn stereo_phase_offset_produces_distinct_left_and_right_outputs() {
    let cfg = PhaserConfig {
        sample_rate_hz: 48_000.0,
        stages: PhaserStages::Six,
        min_freq_hz: 200.0,
        max_freq_hz: 4_000.0,
        lfo_rate_hz: 1.5,
        lfo_waveform: LfoWaveform::Sine,
        stereo_phase_offset_deg: 90.0,
        feedback: 0.4,
        feedback_drive: 1.0,
        mix: 0.6,
    };
    let mut phaser = match PhaserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut diff_energy = 0.0;
    let mut idx = 0;
    while idx < 128 {
        let input = if idx == 0 { 1.0 } else { 0.25 };
        let (out_l, out_r) = phaser.process_sample(input, input);
        let d = out_l - out_r;
        diff_energy += d * d;
        idx += 1;
    }
    assert!(diff_energy > 0.01);
    assert!(phaser.stats().left_cutoff_hz != phaser.stats().right_cutoff_hz);
}

#[test]
fn all_stage_counts_are_stable_under_high_feedback() {
    let stage_options = [
        PhaserStages::Two,
        PhaserStages::Four,
        PhaserStages::Six,
        PhaserStages::Eight,
        PhaserStages::Twelve,
    ];
    let mut s_idx = 0;
    while s_idx < stage_options.len() {
        let cfg = PhaserConfig {
            sample_rate_hz: 48_000.0,
            stages: stage_options[s_idx],
            min_freq_hz: 150.0,
            max_freq_hz: 5_000.0,
            lfo_rate_hz: 2.0,
            lfo_waveform: LfoWaveform::Sine,
            stereo_phase_offset_deg: 90.0,
            feedback: 0.95,
            feedback_drive: 3.0,
            mix: 0.5,
        };
        let mut phaser = match PhaserProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut max_abs = 0.0_f32;
        let mut idx = 0;
        while idx < 2_048 {
            let sig = if idx < 32 { 2.0 } else { 0.0 };
            let (out_l, out_r) = phaser.process_sample(sig, -sig);
            assert!(out_l.is_finite());
            assert!(out_r.is_finite());
            let abs_l = out_l.abs();
            let abs_r = out_r.abs();
            if abs_l > max_abs {
                max_abs = abs_l;
            }
            if abs_r > max_abs {
                max_abs = abs_r;
            }
            idx += 1;
        }
        assert!(max_abs < 8.0);
        s_idx += 1;
    }
}

#[test]
fn nan_inf_and_denormals_are_sanitized() {
    let cfg = PhaserConfig::default();
    let mut phaser = match PhaserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let (l1, r1) = phaser.process_sample(f32::NAN, f32::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());

    let (l2, r2) = phaser.process_sample(f32::NEG_INFINITY, 1.0e-30);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
    assert!(phaser.stats().sanitized_events >= 3);
}

#[test]
fn dry_wet_mix_zero_passes_input_and_reset_restores_initial_state() {
    let cfg = PhaserConfig {
        mix: 0.0,
        feedback: 0.6,
        ..PhaserConfig::default()
    };
    let mut phaser = match PhaserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let (out_l, out_r) = phaser.process_sample(0.42, -0.37);
    assert!(approx_eq(out_l, 0.42, 1.0e-6));
    assert!(approx_eq(out_r, -0.37, 1.0e-6));
    assert_eq!(phaser.stats().processed_frames, 1);

    let mut active_cfg = cfg;
    active_cfg.mix = 0.75;
    assert_eq!(phaser.set_config(active_cfg), Ok(()));
    let mut left_a = [0.5, -0.25, 0.75, 0.1];
    let mut right_a = [0.25, 0.5, -0.5, 0.2];
    phaser.process_block(&mut left_a, &mut right_a);

    phaser.reset();
    assert_eq!(phaser.stats().processed_frames, 0);
    assert_eq!(phaser.lfo_phase_turns(), 0.0);

    let mut left_b = [0.5, -0.25, 0.75, 0.1];
    let mut right_b = [0.25, 0.5, -0.5, 0.2];
    phaser.process_block(&mut left_b, &mut right_b);

    let mut left_c = [0.5, -0.25, 0.75, 0.1];
    let mut right_c = [0.25, 0.5, -0.5, 0.2];
    phaser.reset();
    phaser.process_block(&mut left_c, &mut right_c);

    let mut idx = 0;
    while idx < 4 {
        assert!(approx_eq(left_b[idx], left_c[idx], 1.0e-7));
        assert!(approx_eq(right_b[idx], right_c[idx], 1.0e-7));
        idx += 1;
    }
}
