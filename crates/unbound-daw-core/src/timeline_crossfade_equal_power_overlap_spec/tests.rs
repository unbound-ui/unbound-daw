use super::{
    ClipId, ClipSpan, CrossfadeCurveParams, CrossfadeCurveType, CrossfadeSpecError,
    CrossfadeSpecLedger, OverlapClampPolicy, OverlapClampReason, OverlapKey, TrackId,
    clamp_overlap_window, evaluate_curve, find_nearest_zero_cross, frames_to_ms, ms_to_frames,
    render_crossfade_samples, verify_seam_curve,
};

fn make_span(
    track: u64,
    clip: u64,
    start_frame: u64,
    end_frame: u64,
    pre_handle_frames: u64,
    post_handle_frames: u64,
) -> ClipSpan {
    ClipSpan {
        clip_id: ClipId(clip),
        track_id: TrackId(track),
        start_frame,
        end_frame,
        pre_handle_frames,
        post_handle_frames,
    }
}

#[test]
fn equal_power_curve_preserves_energy_and_symmetry() {
    let policy = OverlapClampPolicy::default();
    let params = CrossfadeCurveParams::symmetric(CrossfadeCurveType::EqualPower);
    let report = verify_seam_curve(params, 513, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_energy_preserving);
        assert!(r.is_symmetric);
        assert!(r.is_zero_click_valid);
        assert!(r.max_equal_power_error <= 1e-5);
        assert!(r.max_symmetry_error <= 1e-6);
        assert!((r.midpoint_out_gain - core::f64::consts::FRAC_1_SQRT_2).abs() <= 1e-12);
        assert!((r.midpoint_in_gain - core::f64::consts::FRAC_1_SQRT_2).abs() <= 1e-12);
    }
}

#[test]
fn equal_gain_and_scurve_preserve_sum_and_zero_click() {
    let policy = OverlapClampPolicy::default();
    for kind in [CrossfadeCurveType::EqualGain, CrossfadeCurveType::SCurve] {
        let params = CrossfadeCurveParams::symmetric(kind);
        let report = verify_seam_curve(params, 257, &policy);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_energy_preserving);
            assert!(r.is_symmetric);
            assert!(r.is_zero_click_valid);
            assert!(r.max_equal_gain_error <= 1e-6);
            assert!((r.midpoint_out_gain - 0.5).abs() <= 1e-12);
            assert!((r.midpoint_in_gain - 0.5).abs() <= 1e-12);
        }
    }
}

#[test]
fn logarithmic_curve_is_symmetric_and_zero_click() {
    let policy = OverlapClampPolicy::default();
    let params = CrossfadeCurveParams::symmetric(CrossfadeCurveType::Logarithmic);
    let report = verify_seam_curve(params, 257, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_symmetric);
        assert!(r.is_zero_click_valid);
    }
}

#[test]
fn clamp_overlap_respects_min_max_and_half_clip_ratio() {
    let policy = OverlapClampPolicy::default();
    let a = make_span(1, 10, 0, 48_000, 4800, 4800);
    let b = make_span(1, 11, 47_520, 95_520, 4800, 4800);

    let min_w = clamp_overlap_window(a, b, 0.5, 48_000, &policy);
    assert!(min_w.is_ok());
    if let Ok(w) = min_w {
        assert!(
            w.clamp_reasons
                .contains(&OverlapClampReason::ClampedToMinMs)
        );
        assert!((w.duration_ms - 2.0).abs() <= 0.1);
    }

    let max_w = clamp_overlap_window(a, b, 120.0, 48_000, &policy);
    assert!(max_w.is_ok());
    if let Ok(w) = max_w {
        assert!(
            w.clamp_reasons
                .contains(&OverlapClampReason::ClampedToMaxMs)
        );
        assert!((w.duration_ms - 50.0).abs() <= 0.1);
    }

    let short_a = make_span(1, 20, 0, 480, 1000, 1000);
    let short_b = make_span(1, 21, 400, 1000, 1000, 1000);
    let ratio_w = clamp_overlap_window(short_a, short_b, 20.0, 48_000, &policy);
    assert!(ratio_w.is_ok());
    if let Ok(w) = ratio_w {
        assert!(
            w.clamp_reasons
                .contains(&OverlapClampReason::ClampedToOutgoingRatio)
        );
        assert!(w.duration_frames <= 240);
    }
}

#[test]
fn clamp_overlap_respects_handle_limit_for_abutting_clips() {
    let policy = OverlapClampPolicy::default();
    let a = make_span(1, 30, 0, 48_000, 0, 100);
    let b = make_span(1, 31, 48_000, 96_000, 100, 0);
    let w = clamp_overlap_window(a, b, 10.0, 48_000, &policy);
    assert!(w.is_ok());
    if let Ok(win) = w {
        assert!(
            win.clamp_reasons
                .contains(&OverlapClampReason::ClampedToHandleLimit)
        );
        assert_eq!(win.duration_frames, 200);
        assert_eq!(win.start_frame, 47_900);
        assert_eq!(win.end_frame, 48_100);
    }
}

#[test]
fn clamp_overlap_rejects_invalid_relationships() {
    let policy = OverlapClampPolicy::default();
    let a = make_span(1, 1, 0, 1000, 100, 100);
    let b_other_track = make_span(2, 2, 900, 2000, 100, 100);
    let c_gap = make_span(1, 3, 2000, 3000, 100, 100);

    assert_eq!(
        clamp_overlap_window(a, a, 10.0, 48_000, &policy),
        Err(CrossfadeSpecError::SameClipOverlap { clip_id: ClipId(1) })
    );
    assert_eq!(
        clamp_overlap_window(a, b_other_track, 10.0, 48_000, &policy),
        Err(CrossfadeSpecError::CrossTrackOverlap {
            outgoing_track: TrackId(1),
            incoming_track: TrackId(2),
        })
    );
    assert_eq!(
        clamp_overlap_window(a, c_gap, 10.0, 48_000, &policy),
        Err(CrossfadeSpecError::NonAdjacentClips {
            outgoing_clip_id: ClipId(1),
            incoming_clip_id: ClipId(3),
        })
    );
}

#[test]
fn curve_evaluation_rejects_invalid_inputs() {
    let bad_bias = CrossfadeCurveParams {
        curve: CrossfadeCurveType::EqualPower,
        center_bias: 1.5,
        log_tension: 2.0,
    };
    assert!(matches!(
        evaluate_curve(bad_bias, 0.5),
        Err(CrossfadeSpecError::InvalidCenterBias { .. })
    ));

    let bad_pos = CrossfadeCurveParams::symmetric(CrossfadeCurveType::EqualPower);
    assert!(matches!(
        evaluate_curve(bad_pos, -0.01),
        Err(CrossfadeSpecError::InvalidNormalizedPosition { .. })
    ));
    assert!(matches!(
        evaluate_curve(bad_pos, f64::NAN),
        Err(CrossfadeSpecError::InvalidNormalizedPosition { .. })
    ));
}

#[test]
fn zero_cross_search_finds_closest_crossing() {
    let samples = [0.5, 0.3, 0.05, -0.02, -0.4, -0.1, 0.01, 0.3];
    assert_eq!(find_nearest_zero_cross(&samples, 3, 2), Some(3));
    assert_eq!(find_nearest_zero_cross(&samples, 6, 2), Some(6));
    assert_eq!(find_nearest_zero_cross(&[0.5, 0.6, 0.7], 1, 1), None);
}

#[test]
fn render_crossfade_matches_endpoints_and_dc_preservation() {
    let out_buf = vec![1.0; 129];
    let in_buf = vec![1.0; 129];
    let linear = render_crossfade_samples(
        CrossfadeCurveParams::symmetric(CrossfadeCurveType::EqualGain),
        &out_buf,
        &in_buf,
    );
    assert!(linear.is_ok());
    if let Ok(buf) = linear {
        for sample in buf {
            assert!((sample - 1.0).abs() <= 1e-12);
        }
    }

    let mismatch = render_crossfade_samples(
        CrossfadeCurveParams::symmetric(CrossfadeCurveType::EqualPower),
        &[1.0, 1.0],
        &[1.0],
    );
    assert_eq!(
        mismatch,
        Err(CrossfadeSpecError::BufferLengthMismatch {
            expected: 2,
            actual: 1,
        })
    );
}

#[test]
fn ledger_roundtrip_and_queries_are_deterministic() {
    let policy = OverlapClampPolicy::default();
    let ledger_res = CrossfadeSpecLedger::new(48_000, policy);
    assert!(ledger_res.is_ok());
    if let Ok(mut ledger) = ledger_res {
        let a = make_span(7, 1, 0, 48_000, 2400, 2400);
        let b = make_span(7, 2, 47_520, 96_000, 2400, 2400);
        let c = make_span(7, 3, 95_520, 144_000, 2400, 2400);

        let r1 = ledger.upsert_seam(
            a,
            b,
            10.0,
            CrossfadeCurveParams::symmetric(CrossfadeCurveType::EqualPower),
        );
        let r2 = ledger.upsert_seam(
            b,
            c,
            12.0,
            CrossfadeCurveParams::symmetric(CrossfadeCurveType::SCurve),
        );
        assert!(r1.is_ok());
        assert!(r2.is_ok());
        assert_eq!(ledger.len(), 2);
        assert!(ledger.all_valid());
        assert_eq!(ledger.records_for_track(TrackId(7)).len(), 2);

        let key = OverlapKey::new(TrackId(7), ClipId(1), ClipId(2));
        assert!(ledger.get(&key).is_some());
        let removed = ledger.remove(&key);
        assert!(removed.is_ok());
        assert_eq!(ledger.len(), 1);
    }
}

#[test]
fn frame_and_ms_conversion_handles_zero_rate() {
    assert_eq!(ms_to_frames(10.0, 48_000), Ok(480));
    let ms = frames_to_ms(480, 48_000);
    assert!(ms.is_ok());
    if let Ok(v) = ms {
        assert!((v - 10.0).abs() <= 1e-12);
    }
    assert_eq!(
        ms_to_frames(10.0, 0),
        Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}
