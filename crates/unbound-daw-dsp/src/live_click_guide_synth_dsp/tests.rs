use super::{
    ClickBeatKind, ClickGuideConfig, ClickGuideError, ClickTimbrePreset, DENORMAL_THRESHOLD,
    LiveClickGuideSynth, SUPPORTED_SAMPLE_RATES_HZ, compute_fingerprint_fnv1a, profile_for_kind,
    sanitize_sample, validate_voice_profile,
};

#[test]
fn rejects_invalid_parameters_with_chinese_errors() {
    let bad_sr = ClickGuideConfig::new(22_050, 120.0).validate();
    assert!(matches!(
        bad_sr,
        Err(ClickGuideError::InvalidSampleRate { .. })
    ));
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率"));
    }

    let bad_bpm = ClickGuideConfig::new(48_000, f64::NAN).validate();
    assert!(matches!(bad_bpm, Err(ClickGuideError::InvalidBpm { .. })));
    if let Err(err) = bad_bpm {
        assert!(err.to_string().contains("节拍速度"));
    }

    let mut cfg = ClickGuideConfig::new(48_000, 120.0);
    cfg.beats_per_bar = 0;
    assert!(matches!(
        cfg.validate(),
        Err(ClickGuideError::InvalidBeatsPerBar { value: 0 })
    ));

    let mut cfg2 = ClickGuideConfig::new(48_000, 120.0);
    cfg2.subdivisions_per_beat = 32;
    assert!(matches!(
        cfg2.validate(),
        Err(ClickGuideError::InvalidSubdivisions { value: 32 })
    ));

    let mut cfg3 = ClickGuideConfig::new(48_000, 120.0);
    cfg3.count_in_bars = 9;
    assert!(matches!(
        cfg3.validate(),
        Err(ClickGuideError::InvalidCountInBars { value: 9 })
    ));

    let mut cfg4 = ClickGuideConfig::new(48_000, 120.0);
    cfg4.master_gain = f32::INFINITY;
    let err_gain = cfg4.validate();
    assert!(matches!(err_gain, Err(ClickGuideError::InvalidGain { .. })));
    if let Err(err) = err_gain {
        assert!(err.to_string().contains("增益"));
    }
}

#[test]
fn rejects_mismatched_stereo_buffers_in_chinese() {
    let Ok(mut synth) = LiveClickGuideSynth::new(ClickGuideConfig::new(48_000, 120.0)) else {
        return;
    };
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 32];
    let res = synth.process_block_stereo(&mut left, &mut right);
    assert!(matches!(
        res,
        Err(ClickGuideError::MismatchedStereoBuffer {
            left_len: 64,
            right_len: 32
        })
    ));
    if let Err(err) = res {
        assert!(err.to_string().contains("立体声输出缓冲长度不一致"));
    }
}

#[test]
fn validates_all_builtin_timbre_profiles() {
    let timbres = [
        ClickTimbrePreset::Woodblock,
        ClickTimbrePreset::CrispBeep,
        ClickTimbrePreset::RimStick,
    ];
    let kinds = [
        ClickBeatKind::Downbeat,
        ClickBeatKind::Upbeat,
        ClickBeatKind::Subdivision,
        ClickBeatKind::CountInDownbeat,
        ClickBeatKind::CountInUpbeat,
    ];
    for timbre in timbres {
        for kind in kinds {
            let profile = profile_for_kind(timbre, kind);
            assert!(validate_voice_profile(&profile).is_ok());
        }
    }
}

#[test]
fn deterministic_render_across_supported_sample_rates() {
    for &sr in &SUPPORTED_SAMPLE_RATES_HZ {
        let mut cfg = ClickGuideConfig::new(sr, 120.0);
        cfg.beats_per_bar = 4;
        cfg.subdivisions_per_beat = 2;
        cfg.count_in_bars = 1;

        let Ok(mut synth_a) = LiveClickGuideSynth::new(cfg) else {
            assert_eq!(sr, 0);
            return;
        };
        let Ok(mut synth_b) = LiveClickGuideSynth::new(cfg) else {
            assert_eq!(sr, 0);
            return;
        };

        synth_a.start(true);
        synth_b.start(true);

        let frames = (sr as usize) * 2;
        let mut buf_a = vec![0.0_f32; frames];
        let mut buf_b = vec![0.0_f32; frames];
        synth_a.process_block_mono(&mut buf_a);
        synth_b.process_block_mono(&mut buf_b);

        assert_eq!(
            compute_fingerprint_fnv1a(&buf_a),
            compute_fingerprint_fnv1a(&buf_b)
        );
        let t = synth_a.telemetry();
        assert!(t.triggered_count_in_beats >= 4);
        assert!(t.peak_abs > 0.1 && t.peak_abs <= 1.0);
        assert_eq!(t.sanitized_non_finite_count, 0);
    }
}

#[test]
fn phase_continuous_anti_pop_on_click_and_stop() {
    let mut cfg = ClickGuideConfig::new(48_000, 128.0);
    cfg.timbre = ClickTimbrePreset::CrispBeep;
    let Ok(mut synth) = LiveClickGuideSynth::new(cfg) else {
        return;
    };
    synth.start(true);

    let mut left = vec![0.0_f32; 4_096];
    let mut right = vec![0.0_f32; 4_096];
    let ok = synth.process_block_stereo(&mut left, &mut right);
    assert!(ok.is_ok());

    assert!(left[0].abs() < 1e-4);
    synth.stop();

    let mut tail_l = vec![0.0_f32; 512];
    let mut tail_r = vec![0.0_f32; 512];
    assert!(synth.process_block_stereo(&mut tail_l, &mut tail_r).is_ok());
    assert!(synth.telemetry().max_sample_delta < 0.35);
    assert!(tail_l[511].abs() < 1e-4);
    assert!(tail_r[511].abs() < 1e-4);
}

#[test]
fn sample_accurate_count_in_transitions_to_main_bar() {
    let mut cfg = ClickGuideConfig::new(48_000, 120.0);
    cfg.beats_per_bar = 4;
    cfg.subdivisions_per_beat = 1;
    cfg.count_in_bars = 1;
    let Ok(mut synth) = LiveClickGuideSynth::new(cfg) else {
        return;
    };
    synth.start(true);

    let mut buf = vec![0.0_f32; 48_000 * 3];
    synth.process_block_mono(&mut buf);

    let t = synth.telemetry();
    assert_eq!(t.triggered_count_in_beats, 4);
    assert_eq!(t.triggered_downbeats, 1);
    assert_eq!(t.triggered_upbeats, 1);
    assert!(!t.is_counting_in);
}

#[test]
fn subdivision_and_timbre_energy_ordering() {
    let mut cfg = ClickGuideConfig::new(48_000, 120.0);
    cfg.timbre = ClickTimbrePreset::Woodblock;
    let Ok(mut synth) = LiveClickGuideSynth::new(cfg) else {
        return;
    };

    let measure_rms = |s: &mut LiveClickGuideSynth, kind: ClickBeatKind| -> f32 {
        s.reset();
        s.trigger_manual(kind);
        let mut buf = [0.0_f32; 2_400];
        s.process_block_mono(&mut buf);
        let sum_sq: f32 = buf.iter().map(|x| x * x).sum();
        (sum_sq / buf.len() as f32).sqrt()
    };

    let down_rms = measure_rms(&mut synth, ClickBeatKind::Downbeat);
    let up_rms = measure_rms(&mut synth, ClickBeatKind::Upbeat);
    let sub_rms = measure_rms(&mut synth, ClickBeatKind::Subdivision);

    assert!(down_rms > up_rms);
    assert!(up_rms > sub_rms);
    assert!(sub_rms > 0.01);
}

#[test]
fn sanitize_removes_nan_inf_and_denormals() {
    let mut count = 0_u64;
    assert_eq!(sanitize_sample(f32::NAN, &mut count), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY, &mut count), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY, &mut count), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD * 0.5, &mut count), 0.0);
    assert_eq!(sanitize_sample(0.25, &mut count), 0.25);
    assert_eq!(count, 4);
}
