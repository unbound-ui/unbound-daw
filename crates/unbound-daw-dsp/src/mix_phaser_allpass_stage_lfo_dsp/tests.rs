use super::*;

#[test]
fn config_validation_rejects_invalid_parameters() {
    let base = PhaserConfig::default();
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(PhaserError::InvalidSampleRate));

    let mut odd_stages = base;
    odd_stages.stages = 5;
    assert_eq!(odd_stages.validate(), Err(PhaserError::InvalidStageCount));

    let mut too_many_stages = base;
    too_many_stages.stages = 14;
    assert_eq!(
        too_many_stages.validate(),
        Err(PhaserError::InvalidStageCount)
    );

    let mut bad_freq = base;
    bad_freq.min_freq_hz = 4_000.0;
    bad_freq.max_freq_hz = 2_000.0;
    assert_eq!(bad_freq.validate(), Err(PhaserError::InvalidFrequencyRange));

    let mut bad_lfo = base;
    bad_lfo.lfo_rate_hz = 0.0;
    assert_eq!(bad_lfo.validate(), Err(PhaserError::InvalidLfoRate));

    let mut bad_fb = base;
    bad_fb.feedback = 0.99;
    assert_eq!(bad_fb.validate(), Err(PhaserError::InvalidFeedback));

    let mut bad_mix = base;
    bad_mix.mix = 1.2;
    assert_eq!(bad_mix.validate(), Err(PhaserError::InvalidMix));

    let mut bad_phase = base;
    bad_phase.stereo_phase_offset = -0.1;
    assert_eq!(bad_phase.validate(), Err(PhaserError::InvalidStereoPhase));

    let mut bad_depth = base;
    bad_depth.depth = 1.5;
    assert_eq!(bad_depth.validate(), Err(PhaserError::InvalidDepth));
}

#[test]
fn error_and_waveform_labels_are_chinese() {
    let errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidStageCount,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidLfoRate,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidMix,
        PhaserError::InvalidStereoPhase,
        PhaserError::InvalidDepth,
        PhaserError::NonFiniteInput,
        PhaserError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }

    let waveforms = [
        PhaserLfoWaveform::Sine,
        PhaserLfoWaveform::Triangle,
        PhaserLfoWaveform::SawUp,
        PhaserLfoWaveform::SawDown,
    ];
    for wf in waveforms {
        assert!(!wf.label_zh().is_ascii());
    }
}

#[test]
fn dry_mix_passes_signal_unchanged() {
    let config = PhaserConfig {
        mix: 0.0,
        ..PhaserConfig::default()
    };
    let Ok(mut dsp) = PhaserAllpassLfoDsp::new(config) else {
        assert!(false, "初始化失败");
        return;
    };

    let (l, r) = dsp.process_frame(0.35, -0.72);
    assert!(abs_f32(l - 0.35) < 1.0e-6);
    assert!(abs_f32(r + 0.72) < 1.0e-6);
}

#[test]
fn allpass_cascade_preserves_unit_energy_without_feedback() {
    let config = PhaserConfig {
        stages: 6,
        feedback: 0.0,
        mix: 1.0,
        depth: 0.0,
        min_freq_hz: 600.0,
        max_freq_hz: 2_400.0,
        stereo_phase_offset: 0.0,
        ..PhaserConfig::default()
    };
    let Ok(mut dsp) = PhaserAllpassLfoDsp::new(config) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut energy = 0.0_f32;
    let mut i = 0;
    while i < 2048 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = dsp.process_frame(x, x);
        assert!(l.is_finite() && r.is_finite());
        energy += l * l;
        i += 1;
    }
    assert!(abs_f32(energy - 1.0) < 0.02);
}

#[test]
fn lfo_waveforms_stay_bounded_and_sweep_frequency() {
    let waveforms = [
        PhaserLfoWaveform::Sine,
        PhaserLfoWaveform::Triangle,
        PhaserLfoWaveform::SawUp,
        PhaserLfoWaveform::SawDown,
    ];
    for wf in waveforms {
        let config = PhaserConfig {
            lfo_waveform: wf,
            lfo_rate_hz: 4.0,
            sample_rate_hz: 8_000.0,
            min_freq_hz: 200.0,
            max_freq_hz: 3_200.0,
            stereo_phase_offset: 0.5,
            ..PhaserConfig::default()
        };
        let Ok(mut dsp) = PhaserAllpassLfoDsp::new(config) else {
            assert!(false, "初始化失败");
            return;
        };

        let mut min_seen = 10_000.0_f32;
        let mut max_seen = 0.0_f32;
        let mut i = 0;
        while i < 2_000 {
            let _ = dsp.process_frame(0.1, -0.1);
            let t = dsp.telemetry();
            assert!(t.left_freq_hz >= 200.0 && t.left_freq_hz <= 3_200.0);
            assert!(t.right_freq_hz >= 200.0 && t.right_freq_hz <= 3_200.0);
            assert!(t.allpass_coeff_left > -1.0 && t.allpass_coeff_left < 1.0);
            assert!(t.allpass_coeff_right > -1.0 && t.allpass_coeff_right < 1.0);
            if t.left_freq_hz < min_seen {
                min_seen = t.left_freq_hz;
            }
            if t.left_freq_hz > max_seen {
                max_seen = t.left_freq_hz;
            }
            i += 1;
        }
        assert!(max_seen - min_seen > 2_000.0);
    }
}

#[test]
fn non_finite_guard_and_checked_api_behave_safely() {
    let Ok(mut dsp) = PhaserAllpassLfoDsp::new(PhaserConfig::default()) else {
        assert!(false, "初始化失败");
        return;
    };

    assert_eq!(
        dsp.process_frame_checked(f32::NAN, 0.0),
        Err(PhaserError::NonFiniteInput)
    );
    let (l, r) = dsp.process_frame(f32::INFINITY, f32::NEG_INFINITY);
    assert!(l.is_finite() && r.is_finite());
    assert!(dsp.telemetry().non_finite_guard_hits >= 3);
}

#[test]
fn process_block_validates_lengths_and_reset_restores_state() {
    let Ok(mut dsp) = PhaserAllpassLfoDsp::new(PhaserConfig::default()) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut left = [0.25_f32; 64];
    let mut short_right = [0.25_f32; 32];
    assert_eq!(
        dsp.process_block(&mut left, &mut short_right),
        Err(PhaserError::BufferLengthMismatch)
    );

    let mut right = [0.25_f32; 64];
    assert!(dsp.process_block(&mut left, &mut right).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 64);
    assert!(dsp.telemetry().lfo_phase_left > 0.0);

    dsp.reset();
    let t = dsp.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.non_finite_guard_hits, 0);
    assert!(abs_f32(t.lfo_phase_left) < 1.0e-7);
}

#[test]
fn update_config_preserves_existing_on_error() {
    let initial = PhaserConfig::default();
    let Ok(mut dsp) = PhaserAllpassLfoDsp::new(initial) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut bad = initial;
    bad.stages = 3;
    assert_eq!(dsp.update_config(bad), Err(PhaserError::InvalidStageCount));
    assert_eq!(dsp.config().stages, initial.stages);

    let updated = PhaserConfig {
        stages: 8,
        inverted_wet: true,
        ..initial
    };
    assert!(dsp.update_config(updated).is_ok());
    assert_eq!(dsp.config().stages, 8);
    assert!(dsp.config().inverted_wet);
}
