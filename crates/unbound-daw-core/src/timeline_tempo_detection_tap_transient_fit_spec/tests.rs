use super::*;

fn make_regular_transients(
    bpm: f64,
    sample_rate_hz: u32,
    offset_frames: u64,
    count: usize,
) -> Vec<TransientMarker> {
    let period = (60.0 * f64::from(sample_rate_hz)) / bpm;
    (0..count)
        .map(|i| TransientMarker {
            id: (i as u64) + 1,
            sample_frame: offset_frames + (i as f64 * period).round() as u64,
            strength: if i % 4 == 0 { 1.0 } else { 0.8 },
            is_manual_tap: false,
        })
        .collect()
}

#[test]
fn detects_steady_120_bpm_with_anchor_offset() {
    let config = build_default_config();
    let transients = make_regular_transients(120.0, 48_000, 3_600, 12);
    let result = fit_tempo_grid(&transients, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!((res.best_bpm - 120.0).abs() <= 1.0);
        assert!(res.confidence >= 0.85);
        assert!((res.anchor_frame - 3_600.0).abs() <= 2.0);
        assert_eq!(res.residuals.len(), 12);
        assert!(res.residuals.iter().all(|r| r.matched));
    }
}

#[test]
fn calibrates_downbeat_anchor_with_pickup_shift() {
    let cal = calibrate_downbeat_anchor(1_000.0, 24_000.0, 48_000, 26_200, 4);
    assert!(cal.is_ok());
    if let Ok(c) = cal {
        assert!((c.calibrated_anchor_frame - 2_200.0).abs() <= 1.0);
        assert_eq!(c.offset_shift_frames, 1_200);
        assert!((c.offset_shift_ms - 25.0).abs() <= 0.1);
        assert_eq!(c.bar_start_beat_index, 1);
    }
}

#[test]
fn tap_tempo_estimator_rejects_outlier_interval() {
    let estimator = TapTempoEstimator::new(48_000, 0.30);
    assert!(estimator.is_ok());
    if let Ok(mut est) = estimator {
        let frames = [0_u64, 24_000, 48_000, 96_000, 120_000, 144_000];
        for frame in frames {
            assert!(est.push_tap(frame).is_ok());
        }
        assert_eq!(est.tap_count(), 6);
        let estimate = est.estimate();
        assert!(estimate.is_ok());
        if let Ok(e) = estimate {
            assert!((e.bpm - 120.0).abs() <= 0.5);
            assert_eq!(e.rejected_outliers, 1);
            assert_eq!(e.accepted_intervals, 4);
            assert!(e.stability > 0.99);
        }
    }
}

#[test]
fn folds_bpm_into_target_range() {
    let low = fold_bpm_into_range(45.0, 60.0, 180.0);
    assert_eq!(low, Ok(90.0));
    let high = fold_bpm_into_range(240.0, 60.0, 180.0);
    assert_eq!(high, Ok(120.0));
    let invalid = fold_bpm_into_range(-10.0, 60.0, 180.0);
    assert!(invalid.is_err());
}

#[test]
fn validates_config_and_transients_with_chinese_errors() {
    let mut bad_cfg = build_default_config();
    bad_cfg.sample_rate_hz = 1_000;
    let err = validate_config(&bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let dup_transients = vec![
        TransientMarker {
            id: 1,
            sample_frame: 100,
            strength: 0.9,
            is_manual_tap: false,
        },
        TransientMarker {
            id: 2,
            sample_frame: 100,
            strength: 0.8,
            is_manual_tap: false,
        },
    ];
    let err2 = validate_transients(&dup_transients);
    assert!(err2.is_err());
    if let Err(e) = err2 {
        assert!(e.to_string().contains("未严格递增或重复"));
    }
}

#[test]
fn session_supports_revision_guard_recalibrate_and_undo_redo() {
    let cfg = build_default_config();
    let session = TempoFitSession::new(cfg);
    assert!(session.is_ok());
    if let Ok(mut s) = session {
        let transients = make_regular_transients(100.0, 48_000, 1_200, 8);
        let mut rev = s.revision();
        for m in transients {
            let next = s.insert_transient(rev, m);
            assert!(next.is_ok());
            if let Ok(r) = next {
                rev = r;
            }
        }
        assert_eq!(s.transient_count(), 8);

        let conflict = s.remove_transient(0, 1);
        assert!(conflict.is_err());
        if let Err(e) = conflict {
            assert!(e.to_string().contains("修订号冲突"));
        }

        let fit = s.run_fit(rev);
        assert!(fit.is_ok());
        let fit_rev = s.revision();
        let fp_before = fit.as_ref().map(|r| r.audit_fingerprint).ok();

        let cal = s.recalibrate_downbeat(fit_rev, 30_400);
        assert!(cal.is_ok());
        let fp_after = s.last_result().map(|r| r.audit_fingerprint);
        assert_ne!(fp_before, fp_after);

        let undone = s.undo_last();
        assert!(undone.is_ok());
        assert_eq!(s.last_result().map(|r| r.audit_fingerprint), fp_before);

        let redone = s.redo_last();
        assert!(redone.is_ok());
        assert_eq!(s.last_result().map(|r| r.audit_fingerprint), fp_after);
    }
}

#[test]
fn handles_octave_notes_and_histogram_bins() {
    let cfg = build_default_config();
    let transients = make_regular_transients(128.0, 48_000, 500, 10);
    let hist = estimate_ioi_histogram(&transients, 48_000, 60.0, 180.0);
    assert!(hist.is_ok());
    if let Ok(h) = hist {
        assert!(h.contains_key(&128));
    }
    let result = fit_tempo_grid(&transients, &cfg);
    assert!(result.is_ok());
    if let Ok(r) = result {
        assert!(!r.octave_notes.is_empty());
        assert!((r.best_bpm - 128.0).abs() <= 1.0);
    }
}
