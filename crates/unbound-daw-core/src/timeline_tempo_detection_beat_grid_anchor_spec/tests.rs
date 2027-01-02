use super::*;

fn synth_click_track(sample_rate: u32, bpm: f64, beats: usize) -> Vec<f32> {
    let frames_per_beat = ((sample_rate as f64) * 60.0 / bpm).round() as usize;
    let total = frames_per_beat * beats + 2048;
    let mut buf = vec![0.0f32; total];
    for beat in 0..beats {
        let start = beat * frames_per_beat + 512;
        for offset in 0..160 {
            if start + offset < buf.len() {
                let env = (-(offset as f64) / 30.0).exp();
                let phase = 2.0 * PI * 1_000.0 * (offset as f64) / (sample_rate as f64);
                buf[start + offset] = (env * phase.sin()) as f32;
            }
        }
    }
    buf
}

#[test]
fn detects_clicks_and_estimates_120_bpm() {
    let config = TransientDetectionConfig {
        sample_rate_hz: 48_000,
        frame_size: 512,
        hop_size: 128,
        adaptive_window_frames: 6,
        adaptive_multiplier: 1.4,
        absolute_floor: 0.02,
        refractory_ms: 150.0,
        ..TransientDetectionConfig::default()
    };
    let signal = synth_click_track(48_000, 120.0, 8);
    let transients = match detect_transients(&signal, &config) {
        Ok(items) => items,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(transients.len() >= 6);
    let report = match estimate_tempo_from_transients(&transients, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!((report.primary_bpm - 120.0).abs() <= 4.0);
    assert!(report.confidence > 0.4);
    assert!(report.median_ioi_ms > 470.0 && report.median_ioi_ms < 530.0);
}

#[test]
fn octave_policy_folds_double_and_half_tempo() {
    let (folded_low, from_low) =
        apply_octave_policy(55.0, 80.0, 160.0, TempoOctavePolicy::FoldIntoRange);
    assert!((folded_low - 110.0).abs() < 1e-6);
    assert_eq!(from_low, Some(55.0));

    let (folded_high, from_high) =
        apply_octave_policy(240.0, 80.0, 160.0, TempoOctavePolicy::FoldIntoRange);
    assert!((folded_high - 120.0).abs() < 1e-6);
    assert_eq!(from_high, Some(240.0));

    let (doubled, from_double) =
        apply_octave_policy(75.0, 60.0, 180.0, TempoOctavePolicy::PreferDouble);
    assert!((doubled - 150.0).abs() < 1e-6);
    assert_eq!(from_double, Some(75.0));

    let (halved, from_half) =
        apply_octave_policy(160.0, 60.0, 180.0, TempoOctavePolicy::PreferHalf);
    assert!((halved - 80.0).abs() < 1e-6);
    assert_eq!(from_half, Some(160.0));
}

#[test]
fn validates_configs_and_returns_chinese_errors() {
    let mut cfg = TransientDetectionConfig::default();
    cfg.sample_rate_hz = 0;
    let err = validate_detection_config(&cfg);
    assert!(matches!(err, Err(TempoBeatGridError::InvalidSampleRate(0))));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_meter = MeterSignature {
        numerator: 4,
        denominator: 3,
    };
    let err_meter = validate_meter(bad_meter);
    assert!(matches!(
        err_meter,
        Err(TempoBeatGridError::InvalidMeter(4, 3))
    ));

    let bad_policy = BeatGridAlignmentPolicy {
        tolerance_ms: 20.0,
        warning_drift_ms: 10.0,
        severe_drift_ms: 30.0,
        ..BeatGridAlignmentPolicy::default()
    };
    assert!(matches!(
        validate_alignment_policy(&bad_policy),
        Err(TempoBeatGridError::InvalidAlignmentTolerance(_))
    ));
}

#[test]
fn rejects_duplicate_and_non_monotonic_anchors() {
    let dup_id = vec![
        BeatGridAnchorPoint {
            anchor_id: 7,
            sample_frame: 0,
            beat_position: 0.0,
            bar_index: 0,
            beat_in_bar: 1,
            source: BeatGridAnchorSource::ManualPinned,
            confidence: 1.0,
            locked: true,
            warp_curve: WarpCurveKind::Linear,
        },
        BeatGridAnchorPoint {
            anchor_id: 7,
            sample_frame: 24_000,
            beat_position: 1.0,
            bar_index: 0,
            beat_in_bar: 2,
            source: BeatGridAnchorSource::DetectedTransient,
            confidence: 0.9,
            locked: false,
            warp_curve: WarpCurveKind::Linear,
        },
    ];
    assert!(matches!(
        normalize_and_validate_anchors(&dup_id),
        Err(TempoBeatGridError::DuplicateAnchorId(7))
    ));

    let non_mono = vec![
        BeatGridAnchorPoint {
            anchor_id: 1,
            sample_frame: 0,
            beat_position: 2.0,
            bar_index: 0,
            beat_in_bar: 3,
            source: BeatGridAnchorSource::BarlineBoundary,
            confidence: 0.95,
            locked: true,
            warp_curve: WarpCurveKind::Linear,
        },
        BeatGridAnchorPoint {
            anchor_id: 2,
            sample_frame: 24_000,
            beat_position: 1.0,
            bar_index: 0,
            beat_in_bar: 2,
            source: BeatGridAnchorSource::DetectedDownbeat,
            confidence: 0.9,
            locked: false,
            warp_curve: WarpCurveKind::SmoothStep,
        },
    ];
    assert!(matches!(
        normalize_and_validate_anchors(&non_mono),
        Err(TempoBeatGridError::NonMonotonicAnchorBeat(2))
    ));
}

#[test]
fn interpolates_warp_curves_and_builds_deterministic_plan() {
    let anchors = vec![
        BeatGridAnchorPoint {
            anchor_id: 1,
            sample_frame: 0,
            beat_position: 0.0,
            bar_index: 0,
            beat_in_bar: 1,
            source: BeatGridAnchorSource::DetectedDownbeat,
            confidence: 1.0,
            locked: true,
            warp_curve: WarpCurveKind::Linear,
        },
        BeatGridAnchorPoint {
            anchor_id: 2,
            sample_frame: 96_000,
            beat_position: 4.0,
            bar_index: 1,
            beat_in_bar: 1,
            source: BeatGridAnchorSource::ManualPinned,
            confidence: 1.0,
            locked: true,
            warp_curve: WarpCurveKind::SmoothStep,
        },
        BeatGridAnchorPoint {
            anchor_id: 3,
            sample_frame: 192_000,
            beat_position: 8.0,
            bar_index: 2,
            beat_in_bar: 1,
            source: BeatGridAnchorSource::LoopBoundary,
            confidence: 0.98,
            locked: false,
            warp_curve: WarpCurveKind::Hold,
        },
    ];

    assert_eq!(interpolate_beat_frame(2.0, &anchors, 120.0, 48_000), 48_000);
    assert_eq!(
        interpolate_beat_frame(6.0, &anchors, 120.0, 48_000),
        144_000
    );

    let transients = vec![
        DetectedTransient {
            index: 0,
            frame_position: 0,
            strength: 0.8,
            threshold_at_peak: 0.2,
            backtracked_frame: 0,
            time_ms: 0.0,
        },
        DetectedTransient {
            index: 1,
            frame_position: 24_000,
            strength: 0.8,
            threshold_at_peak: 0.2,
            backtracked_frame: 24_000,
            time_ms: 500.0,
        },
        DetectedTransient {
            index: 2,
            frame_position: 48_000,
            strength: 0.8,
            threshold_at_peak: 0.2,
            backtracked_frame: 48_000,
            time_ms: 1_000.0,
        },
    ];

    let config = TransientDetectionConfig::default();
    let policy = BeatGridAlignmentPolicy::default();
    let plan_a = match build_alignment_plan(
        &transients,
        &anchors,
        MeterSignature::default(),
        8,
        &config,
        &policy,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let plan_b = match build_alignment_plan(
        &transients,
        &anchors,
        MeterSignature::default(),
        8,
        &config,
        &policy,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(plan_a.fingerprint_fnv1a, plan_b.fingerprint_fnv1a);
    assert_eq!(plan_a.markers.len(), 8);
    assert!(plan_a.markers[0].is_downbeat);
    assert!(plan_a.markers[4].is_downbeat);
    assert_eq!(plan_a.audit.verdict, AlignmentVerdict::Aligned);
    assert!(plan_a.used_anchor_ids.contains(&1));
    assert!(plan_a.used_anchor_ids.contains(&2));
}

#[test]
fn audits_severe_drift_and_snaps_frames() {
    let anchors = vec![BeatGridAnchorPoint {
        anchor_id: 10,
        sample_frame: 28_000,
        beat_position: 1.0,
        bar_index: 0,
        beat_in_bar: 2,
        source: BeatGridAnchorSource::DetectedTransient,
        confidence: 0.7,
        locked: false,
        warp_curve: WarpCurveKind::Linear,
    }];
    let policy = BeatGridAlignmentPolicy::default();
    let audit = match audit_anchor_alignment(&anchors, 120.0, 48_000, &policy) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(audit.verdict, AlignmentVerdict::ReanchorRequired);
    assert!(audit.max_abs_drift_ms > 80.0);

    let markers = vec![
        BeatGridMarker {
            beat_index: 0,
            bar_index: 0,
            beat_in_bar: 1,
            sample_frame: 0,
            local_bpm: 120.0,
            is_downbeat: true,
            anchor_id: None,
        },
        BeatGridMarker {
            beat_index: 1,
            bar_index: 0,
            beat_in_bar: 2,
            sample_frame: 24_000,
            local_bpm: 120.0,
            is_downbeat: false,
            anchor_id: None,
        },
    ];
    let snapped = match snap_frame_to_grid(24_200, &markers, 48_000, &policy) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(snapped.1, Some(1));
    assert_eq!(snapped.2, AlignmentVerdict::Aligned);
    assert!(snapped.0 < 24_200);
}
