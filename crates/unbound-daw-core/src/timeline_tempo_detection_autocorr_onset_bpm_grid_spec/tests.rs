use super::{
    BeatGridConfig, OctaveRelation, OnsetEnvelope, OnsetMethod, TempoDetectionConfig,
    TempoDetectionError, TempoPriorCurve, align_beat_grid, bpm_to_lag_frames,
    bpm_to_period_seconds, classify_octave_relation, compute_autocorrelation,
    detect_tempo_and_align_grid, detect_tempo_from_envelope, disambiguate_octave_candidates,
    extract_onset_envelope, lag_frames_to_bpm, period_seconds_to_bpm, snap_time_to_grid,
};

fn build_click_audio(
    sample_rate_hz: f64,
    bpm: f64,
    duration_seconds: f64,
    offset_seconds: f64,
) -> Vec<f64> {
    let total_samples = (sample_rate_hz * duration_seconds).round() as usize;
    let mut audio = vec![0.0_f64; total_samples];
    let period_samples = sample_rate_hz * 60.0 / bpm;
    let burst_len = (sample_rate_hz * 0.015).round() as usize;
    let mut beat = 0usize;
    loop {
        let start = ((offset_seconds * sample_rate_hz) + (beat as f64) * period_samples).round();
        if start >= total_samples as f64 {
            break;
        }
        let start_idx = start.max(0.0) as usize;
        for i in 0..burst_len {
            let idx = start_idx + i;
            if idx >= total_samples {
                break;
            }
            let env = 1.0 - (i as f64) / (burst_len as f64);
            let tone = ((i as f64) * 0.35).sin();
            audio[idx] += env * tone;
        }
        beat += 1;
    }
    audio
}

fn build_pulse_envelope(
    frame_rate_hz: f64,
    bpm: f64,
    duration_seconds: f64,
    phase_seconds: f64,
    downbeat_accent: f64,
) -> OnsetEnvelope {
    let len = (frame_rate_hz * duration_seconds).round() as usize;
    let mut values = vec![0.0_f64; len];
    let mut peak_indices = Vec::new();
    let period_frames = frame_rate_hz * 60.0 / bpm;
    let mut beat = 0usize;
    loop {
        let pos = phase_seconds * frame_rate_hz + (beat as f64) * period_frames;
        let idx = pos.round() as usize;
        if idx >= len {
            break;
        }
        let amp = if beat.is_multiple_of(4) {
            downbeat_accent
        } else {
            0.75
        };
        values[idx] = amp;
        if idx > 0 {
            values[idx - 1] = values[idx - 1].max(amp * 0.35);
        }
        if idx + 1 < len {
            values[idx + 1] = values[idx + 1].max(amp * 0.35);
        }
        peak_indices.push(idx);
        beat += 1;
    }
    OnsetEnvelope {
        frame_rate_hz,
        values,
        peak_indices,
        noise_floor: 0.05,
        duration_seconds,
    }
}

#[test]
fn bpm_period_and_lag_conversions_roundtrip() {
    let period = bpm_to_period_seconds(120.0);
    assert_eq!(period, Ok(0.5));
    let bpm = period_seconds_to_bpm(0.5);
    assert_eq!(bpm, Ok(120.0));

    let lag = bpm_to_lag_frames(120.0, 100.0);
    assert_eq!(lag, Ok(50.0));
    let recovered = lag_frames_to_bpm(50.0, 100.0);
    assert_eq!(recovered, Ok(120.0));

    assert_eq!(
        bpm_to_period_seconds(0.0),
        Err(TempoDetectionError::InvalidBpmValue)
    );
    assert_eq!(
        period_seconds_to_bpm(-1.0),
        Err(TempoDetectionError::InvalidBpmValue)
    );
    assert_eq!(
        bpm_to_lag_frames(120.0, 0.0),
        Err(TempoDetectionError::InvalidSampleRate)
    );
    assert_eq!(
        lag_frames_to_bpm(-4.0, 100.0),
        Err(TempoDetectionError::InvalidBpmValue)
    );
}

#[test]
fn config_validation_reports_chinese_errors() {
    let bad_sr = TempoDetectionConfig {
        sample_rate_hz: 0.0,
        ..Default::default()
    };
    let err = bad_sr.validate().err();
    assert_eq!(err, Some(TempoDetectionError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_bpm = TempoDetectionConfig {
        min_bpm: 180.0,
        max_bpm: 120.0,
        ..Default::default()
    };
    assert_eq!(
        bad_bpm.validate().err(),
        Some(TempoDetectionError::InvalidBpmRange)
    );

    let bad_grid = BeatGridConfig {
        beats_per_bar: 0,
        ..Default::default()
    };
    assert_eq!(
        bad_grid.validate().err(),
        Some(TempoDetectionError::InvalidBeatGridConfig)
    );

    let bad_window = BeatGridConfig {
        alignment_window_ms: -5.0,
        ..Default::default()
    };
    assert_eq!(
        bad_window.validate().err(),
        Some(TempoDetectionError::InvalidAlignmentWindow)
    );
}

#[test]
fn classify_octave_relation_handles_standard_ratios() {
    assert_eq!(
        classify_octave_relation(120.0, 120.0, 0.08),
        OctaveRelation::Fundamental
    );
    assert_eq!(
        classify_octave_relation(60.0, 120.0, 0.08),
        OctaveRelation::HalfTime
    );
    assert_eq!(
        classify_octave_relation(240.0, 120.0, 0.08),
        OctaveRelation::DoubleTime
    );
    assert_eq!(
        classify_octave_relation(180.0, 120.0, 0.08),
        OctaveRelation::TripletRelated
    );
    assert_eq!(
        classify_octave_relation(97.0, 120.0, 0.08),
        OctaveRelation::Unrelated
    );
}

#[test]
fn detect_120_bpm_from_click_audio() {
    let config = TempoDetectionConfig {
        sample_rate_hz: 16_000.0,
        hop_size_samples: 160,
        window_size_samples: 320,
        min_bpm: 60.0,
        max_bpm: 200.0,
        prior_bpm: 120.0,
        min_confidence: 0.1,
        ..Default::default()
    };
    let grid_config = BeatGridConfig::default();
    let audio = build_click_audio(16_000.0, 120.0, 8.0, 0.1);

    let report_res = detect_tempo_and_align_grid(&audio, &config, &grid_config);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert!((report.estimated_bpm - 120.0).abs() < 4.0);
        assert!(report.confidence >= 0.1);
        assert!(!report.candidates.is_empty());
        assert!(!report.grid_alignment.anchors.is_empty());
        assert!(!report.lag_histogram.is_empty());
        assert!(!report.active_onset_frames.is_empty());
        assert!(report.grid_alignment.in_window_ratio >= 0.7);
    }
}

#[test]
fn onset_envelope_supports_all_methods_and_rejects_invalid_input() {
    let config = TempoDetectionConfig {
        sample_rate_hz: 8_000.0,
        hop_size_samples: 160,
        window_size_samples: 320,
        ..Default::default()
    };
    let audio = build_click_audio(8_000.0, 100.0, 4.0, 0.05);

    for method in [
        OnsetMethod::EnergyFlux,
        OnsetMethod::SpectralHighFreqProxy,
        OnsetMethod::HalfWaveRectifiedDiff,
    ] {
        let mut method_cfg = config.clone();
        method_cfg.onset_method = method;
        let env = extract_onset_envelope(&audio, &method_cfg);
        assert!(env.is_ok());
        if let Ok(e) = env {
            assert!(!e.values.is_empty());
            assert!(!e.peak_indices.is_empty());
            assert!(e.duration_seconds > 3.5);
        }
    }

    assert_eq!(
        extract_onset_envelope(&[0.0; 10], &config).err(),
        Some(TempoDetectionError::InvalidSignalLength)
    );
    let mut bad_audio = audio;
    bad_audio[10] = f64::NAN;
    assert_eq!(
        extract_onset_envelope(&bad_audio, &config).err(),
        Some(TempoDetectionError::NonFiniteSample)
    );
}

#[test]
fn octave_disambiguation_prefers_120_over_60_and_240() {
    let env = build_pulse_envelope(100.0, 120.0, 8.0, 0.0, 1.0);
    let config = TempoDetectionConfig {
        min_bpm: 50.0,
        max_bpm: 260.0,
        prior_bpm: 120.0,
        prior_curve: TempoPriorCurve::GaussianLogBpm,
        double_time_threshold_bpm: 175.0,
        half_time_threshold_bpm: 72.0,
        ..Default::default()
    };
    let lags_res = compute_autocorrelation(&env, &config);
    assert!(lags_res.is_ok());
    if let Ok(lags) = lags_res {
        let cands_res = disambiguate_octave_candidates(&lags, &config);
        assert!(cands_res.is_ok());
        if let Ok(cands) = cands_res {
            assert!(!cands.is_empty());
            assert!((cands[0].bpm - 120.0).abs() < 3.0);
            assert_eq!(cands[0].rank, 1);
            assert_eq!(cands[0].relation_to_primary, OctaveRelation::Fundamental);
        }
    }
}

#[test]
fn beat_grid_alignment_recovers_phase_and_snaps_peaks() {
    let env = build_pulse_envelope(100.0, 125.0, 8.0, 0.12, 1.0);
    let grid_cfg = BeatGridConfig {
        beats_per_bar: 4,
        beat_unit: 4,
        subdivisions_per_beat: 4,
        alignment_window_ms: 25.0,
        phase_search_steps: 96,
        downbeat_weight: 1.3,
    };
    let aligned_res = align_beat_grid(&env, 125.0, &grid_cfg);
    assert!(aligned_res.is_ok());
    if let Ok(aligned) = aligned_res {
        assert!((aligned.phase_offset_seconds - 0.12).abs() < 0.025);
        assert!(aligned.mean_abs_offset_ms < 15.0);
        assert!(aligned.in_window_ratio >= 0.95);
        assert_eq!(aligned.anchors[0].bar, 1);
        assert_eq!(aligned.anchors[0].beat_in_bar, 1);
        assert!(aligned.anchors[0].is_downbeat);
        assert!(!aligned.anchors[1].is_downbeat);
    }
}

#[test]
fn detect_tempo_from_envelope_handles_electronic_prior_and_grid() {
    let env = build_pulse_envelope(100.0, 128.0, 10.0, 0.05, 1.0);
    let tempo_cfg = TempoDetectionConfig {
        min_bpm: 60.0,
        max_bpm: 200.0,
        prior_curve: TempoPriorCurve::ElectronicBias,
        min_confidence: 0.15,
        ..Default::default()
    };
    let grid_cfg = BeatGridConfig::default();
    let report_res = detect_tempo_from_envelope(&env, &tempo_cfg, &grid_cfg);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert!((report.estimated_bpm - 128.0).abs() < 3.0);
        assert!(!report.disambiguation_note.is_empty());
        assert!(report.grid_alignment.anchors.len() >= 18);
    }
}

#[test]
fn snap_time_to_grid_computes_signed_millisecond_offset() {
    let res = snap_time_to_grid(1.012, 0.0, 0.5);
    assert!(res.is_ok());
    if let Ok((nearest, offset_ms)) = res {
        assert!((nearest - 1.0).abs() < 1e-9);
        assert!((offset_ms - 12.0).abs() < 1e-6);
    }

    let early = snap_time_to_grid(0.985, 0.0, 0.5);
    assert!(early.is_ok());
    if let Ok((nearest, offset_ms)) = early {
        assert!((nearest - 1.0).abs() < 1e-9);
        assert!((offset_ms + 15.0).abs() < 1e-6);
    }
}
