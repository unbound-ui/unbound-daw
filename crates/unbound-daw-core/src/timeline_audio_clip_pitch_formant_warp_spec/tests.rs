use super::*;

fn make_standard_clip(
    mode: WarpAlgorithmMode,
    policy: TearingGuardrailPolicy,
) -> Result<AudioClipWarpSpec, WarpSpecError> {
    AudioClipWarpSpec::new(
        String::from("clip-vocal-01"),
        48_000,
        120.0,
        0,
        96_000,
        4.0,
        mode,
        policy,
    )
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn unwarped_clip_creation_and_bidirectional_roundtrip() -> Result<(), String> {
    let clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(clip.clip_duration_beats(), 4.0, 1e-9));
    assert!(approx_eq(clip.source_duration_seconds(), 2.0, 1e-9));
    assert!(approx_eq(clip.target_duration_seconds(), 2.0, 1e-9));
    assert_eq!(clip.markers().len(), 2);

    let mid_beat = clip
        .source_sample_to_local_beat(48_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(mid_beat, 2.0, 1e-9));

    let timeline_beat = clip
        .source_sample_to_timeline_beat(48_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(timeline_beat, 6.0, 1e-9));

    let roundtrip = clip
        .timeline_beat_to_source_sample(timeline_beat)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(roundtrip, 48_000.0, 1e-6));
    Ok(())
}

#[test]
fn piecewise_linear_warp_mapping_and_inverse_accuracy() -> Result<(), String> {
    let mut clip = make_standard_clip(
        WarpAlgorithmMode::Polyphonic,
        TearingGuardrailPolicy::Reject,
    )
    .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(48_000, 1.5, true))
        .map_err(|e| e.to_string())?;

    let q1_beat = clip
        .source_sample_to_local_beat(24_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(q1_beat, 0.75, 1e-9));

    let q3_beat = clip
        .source_sample_to_local_beat(72_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(q3_beat, 2.75, 1e-9));

    let inv_q1 = clip
        .local_beat_to_source_sample(0.75)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(inv_q1, 24_000.0, 1e-6));

    let inv_q3 = clip
        .local_beat_to_source_sample(2.75)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(inv_q3, 72_000.0, 1e-6));
    Ok(())
}

#[test]
fn extreme_stretch_ratio_rejected_under_reject_policy() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    let err = clip.upsert_warp_marker(WarpMarker::new(48_000, 0.5, true));
    match err {
        Err(WarpSpecError::ExtremeStretchRejected {
            segment_index,
            stretch_ratio,
            ..
        }) => {
            assert_eq!(segment_index, 0);
            assert!(stretch_ratio < 0.5);
        }
        other => {
            return Err(format!("预期极值拉伸被拒绝，实际结果为 {:?}", other));
        }
    }
    assert_eq!(clip.markers().len(), 2);
    Ok(())
}

#[test]
fn extreme_stretch_ratio_clamped_under_clamp_policy() -> Result<(), String> {
    let mut clip = make_standard_clip(
        WarpAlgorithmMode::Vocal,
        TearingGuardrailPolicy::ClampToSafeBounds,
    )
    .map_err(|e| e.to_string())?;
    let placed = clip
        .upsert_warp_marker(WarpMarker::new(48_000, 0.2, true))
        .map_err(|e| e.to_string())?;
    assert!(placed.local_beat >= 1.0 - 1e-6);
    assert!(placed.local_beat <= 3.0 + 1e-6);

    let summaries = clip.segment_summaries();
    assert_eq!(summaries.len(), 2);
    for seg in summaries {
        assert!(seg.nominal_stretch_ratio >= clip.guardrail.min_stretch_ratio - 1e-6);
        assert!(seg.nominal_stretch_ratio <= clip.guardrail.max_stretch_ratio + 1e-6);
    }
    Ok(())
}

#[test]
fn adjacent_segment_ratio_jump_tearing_guardrail_and_repair() -> Result<(), String> {
    let mut clip = make_standard_clip(
        WarpAlgorithmMode::Polyphonic,
        TearingGuardrailPolicy::WarnOnly,
    )
    .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(48_000, 0.6, true))
        .map_err(|e| e.to_string())?;

    let report_before = clip.diagnose_quality();
    assert_eq!(
        report_before.overall_grade,
        StretchQualityGrade::CriticalTearingRisk
    );
    assert!(report_before.tearing_risk_segment_count >= 1);
    assert!(
        report_before
            .code_counts
            .contains_key(&DiagnosticCode::AdjacentRatioJump)
    );

    let repair = clip
        .apply_anti_tearing_guardrail()
        .map_err(|e| e.to_string())?;
    assert!(repair.adjusted_segments >= 1);
    assert!(!repair.notes_zh.is_empty());

    let report_after = clip.diagnose_quality();
    assert_eq!(report_after.tearing_risk_segment_count, 0);
    assert!(report_after.max_adjacent_ratio_jump <= clip.guardrail.max_adjacent_ratio_jump + 1e-6);
    Ok(())
}

#[test]
fn repitch_mode_couples_pitch_and_reports_ignored_formant_shift() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Repitch, TearingGuardrailPolicy::WarnOnly)
        .map_err(|e| e.to_string())?;
    clip.set_target_duration_beats(8.0)
        .map_err(|e| e.to_string())?;

    let mut pf = PitchFormantSettings::for_mode(WarpAlgorithmMode::Repitch);
    pf.formant_preserve = true;
    pf.formant_shift_semitones = 4.0;
    clip.set_pitch_formant(pf).map_err(|e| e.to_string())?;

    assert!(approx_eq(
        clip.pitch_formant.effective_formant_shift_semitones(),
        0.0,
        1e-9
    ));
    let report = clip.diagnose_quality();
    assert_eq!(report.segment_diagnostics.len(), 1);
    assert!(approx_eq(
        report.segment_diagnostics[0].effective_pitch_semitones,
        -12.0,
        1e-6
    ));
    assert!(
        report
            .code_counts
            .contains_key(&DiagnosticCode::FormantShiftIgnoredInRepitch)
    );
    Ok(())
}

#[test]
fn vocal_mode_independent_pitch_cents_and_formant_preservation() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    let mut pf = PitchFormantSettings::for_mode(WarpAlgorithmMode::Vocal);
    pf.semitones = 5;
    pf.cents = 50.0;
    pf.formant_preserve = true;
    pf.formant_shift_semitones = -3.0;
    pf.formant_preservation_strength = 0.8;
    clip.set_pitch_formant(pf).map_err(|e| e.to_string())?;

    assert!(approx_eq(
        clip.pitch_formant.total_pitch_semitones(),
        5.5,
        1e-9
    ));
    assert!(approx_eq(
        clip.pitch_formant.effective_formant_shift_semitones(),
        -2.4,
        1e-9
    ));
    let target_freq_ratio = 2.0_f64.powf(5.5 / 12.0);
    assert!(approx_eq(
        clip.pitch_formant.pitch_frequency_ratio(),
        target_freq_ratio,
        1e-9
    ));
    assert!(clip.pitch_formant.mode.supports_independent_formant());
    Ok(())
}

#[test]
fn beats_mode_transient_window_overlap_and_tail_overstretch_detection() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Beats, TearingGuardrailPolicy::WarnOnly)
        .map_err(|e| e.to_string())?;
    assert!(clip.pitch_formant.mode.requires_transient_protection());

    clip.upsert_warp_marker(WarpMarker::new(4_800, 0.36, true))
        .map_err(|e| e.to_string())?;
    let mut tw = TransientWindowConfig::for_mode(WarpAlgorithmMode::Beats);
    tw.pre_window_ms = 5.0;
    tw.post_window_ms = 40.0;
    clip.set_transient_window(tw).map_err(|e| e.to_string())?;

    clip.set_transients(vec![
        TransientAnchor::new(1_000, 0.9, true),
        TransientAnchor::new(1_800, 0.85, true),
    ])
    .map_err(|e| e.to_string())?;

    let (spans, overlaps) = clip.compute_protected_spans();
    assert_eq!(overlaps, 1);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].anchor_count, 2);

    let report = clip.diagnose_quality();
    assert!(
        report
            .code_counts
            .contains_key(&DiagnosticCode::TransientWindowOverlap)
    );
    assert!(
        report
            .code_counts
            .contains_key(&DiagnosticCode::TransientTailOverstretch)
    );
    assert_eq!(
        report.overall_grade,
        StretchQualityGrade::CriticalTearingRisk
    );
    Ok(())
}

#[test]
fn split_clip_inherits_markers_renormalizes_and_preserves_global_beats() -> Result<(), String> {
    let mut clip = make_standard_clip(
        WarpAlgorithmMode::Polyphonic,
        TearingGuardrailPolicy::Reject,
    )
    .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(24_000, 1.2, true))
        .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(72_000, 3.1, true))
        .map_err(|e| e.to_string())?;
    clip.set_transients(vec![
        TransientAnchor::new(12_000, 0.8, true),
        TransientAnchor::new(60_000, 0.9, true),
        TransientAnchor::new(84_000, 0.7, false),
    ])
    .map_err(|e| e.to_string())?;

    let split_beat = 2.0;
    let target_split_sample = clip
        .local_beat_to_source_sample(split_beat)
        .map_err(|e| e.to_string())?
        .round() as u64;

    let (left, right) = clip
        .split_clip_at_local_beat(
            split_beat,
            String::from("clip-left"),
            String::from("clip-right"),
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(left.clip_id, "clip-left");
    assert_eq!(right.clip_id, "clip-right");
    assert_eq!(left.source_end_sample, target_split_sample);
    assert_eq!(right.source_start_sample, target_split_sample);
    assert!(approx_eq(left.timeline_start_beat, 4.0, 1e-9));
    assert!(approx_eq(left.timeline_end_beat, 6.0, 1e-9));
    assert!(approx_eq(right.timeline_start_beat, 6.0, 1e-9));
    assert!(approx_eq(right.timeline_end_beat, 8.0, 1e-9));
    assert!(approx_eq(right.markers()[0].local_beat, 0.0, 1e-9));
    assert_eq!(left.transients().len(), 1);
    assert_eq!(right.transients().len(), 2);

    let orig_left_global = clip
        .source_sample_to_timeline_beat(24_000.0)
        .map_err(|e| e.to_string())?;
    let new_left_global = left
        .source_sample_to_timeline_beat(24_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(orig_left_global, new_left_global, 1e-5));

    let orig_right_global = clip
        .source_sample_to_timeline_beat(72_000.0)
        .map_err(|e| e.to_string())?;
    let new_right_global = right
        .source_sample_to_timeline_beat(72_000.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(orig_right_global, new_right_global, 1e-5));
    Ok(())
}

#[test]
fn trim_clip_interpolates_boundaries_and_filters_transients() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(48_000, 2.2, true))
        .map_err(|e| e.to_string())?;
    clip.set_transients(vec![
        TransientAnchor::new(10_000, 0.9, true),
        TransientAnchor::new(50_000, 0.8, true),
        TransientAnchor::new(90_000, 0.85, true),
    ])
    .map_err(|e| e.to_string())?;

    let trimmed = clip
        .trim_clip_local_beats(1.0, 3.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(trimmed.timeline_start_beat, 5.0, 1e-9));
    assert!(approx_eq(trimmed.timeline_end_beat, 7.0, 1e-9));
    assert!(approx_eq(trimmed.clip_duration_beats(), 2.0, 1e-9));
    assert_eq!(trimmed.markers().len(), 3);
    assert!(approx_eq(trimmed.markers()[1].local_beat, 1.2, 1e-9));
    assert_eq!(trimmed.transients().len(), 1);
    assert_eq!(trimmed.transients()[0].sample_pos, 50_000);
    Ok(())
}

#[test]
fn marker_upsert_update_and_remove_boundary_protection() -> Result<(), String> {
    let mut clip = make_standard_clip(
        WarpAlgorithmMode::Polyphonic,
        TearingGuardrailPolicy::Reject,
    )
    .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(48_000, 2.1, false))
        .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(48_000, 2.25, true))
        .map_err(|e| e.to_string())?;
    assert_eq!(clip.markers().len(), 3);
    assert!(approx_eq(clip.markers()[1].local_beat, 2.25, 1e-9));
    assert!(clip.markers()[1].pinned);

    let boundary_err = clip.remove_warp_marker(0);
    assert!(matches!(
        boundary_err,
        Err(WarpSpecError::CannotRemoveBoundaryMarker(0))
    ));

    let removed = clip.remove_warp_marker(48_000).map_err(|e| e.to_string())?;
    assert_eq!(removed.source_sample, 48_000);
    assert_eq!(clip.markers().len(), 2);
    Ok(())
}

#[test]
fn invalid_parameters_and_non_monotonic_markers_return_chinese_errors() -> Result<(), String> {
    let bad_sr = AudioClipWarpSpec::new(
        String::from("bad-sr"),
        4_000,
        120.0,
        0,
        48_000,
        0.0,
        WarpAlgorithmMode::Vocal,
        TearingGuardrailPolicy::Reject,
    );
    match bad_sr {
        Err(err) => assert!(err.to_string().contains("采样率无效")),
        Ok(_) => return Err(String::from("低采样率应返回错误")),
    }

    let mut clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(30_000, 1.5, true))
        .map_err(|e| e.to_string())?;
    let non_mono = clip.upsert_warp_marker(WarpMarker::new(60_000, 1.4, true));
    match non_mono {
        Err(err) => assert!(err.to_string().contains("单调递增")),
        Ok(_) => return Err(String::from("非单调锚点应返回错误")),
    }

    let mut bad_pf = PitchFormantSettings::for_mode(WarpAlgorithmMode::Vocal);
    bad_pf.semitones = 60;
    match clip.set_pitch_formant(bad_pf) {
        Err(err) => assert!(err.to_string().contains("半音移调超出范围")),
        Ok(_) => return Err(String::from("超限半音应返回错误")),
    }
    Ok(())
}

#[test]
fn diagnostic_report_scoring_grades_and_code_counts_deterministic() -> Result<(), String> {
    let mut clip = make_standard_clip(WarpAlgorithmMode::Vocal, TearingGuardrailPolicy::Reject)
        .map_err(|e| e.to_string())?;
    let optimal = clip.diagnose_quality();
    assert_eq!(optimal.overall_grade, StretchQualityGrade::Optimal);
    assert_eq!(optimal.overall_score, 100);
    assert_eq!(
        optimal
            .code_counts
            .get(&DiagnosticCode::OptimalRange)
            .copied(),
        Some(1)
    );
    assert!(optimal.summary_zh.contains("无损高保真"));

    let mut pf = PitchFormantSettings::for_mode(WarpAlgorithmMode::Vocal);
    pf.semitones = 18;
    pf.formant_shift_semitones = 12.0;
    pf.formant_preservation_strength = 1.0;
    clip.set_pitch_formant(pf).map_err(|e| e.to_string())?;

    let degraded = clip.diagnose_quality();
    assert!(degraded.overall_score < optimal.overall_score);
    assert!(
        degraded
            .code_counts
            .contains_key(&DiagnosticCode::ExtremePitchShift)
    );
    assert!(
        degraded
            .code_counts
            .contains_key(&DiagnosticCode::ExtremeFormantShift)
    );
    Ok(())
}

#[test]
fn target_seconds_bidirectional_conversion_matches_tempo_and_sample_rate() -> Result<(), String> {
    let mut clip = AudioClipWarpSpec::new(
        String::from("clip-tempo-90"),
        44_100,
        90.0,
        44_100,
        132_300,
        8.0,
        WarpAlgorithmMode::Polyphonic,
        TearingGuardrailPolicy::Reject,
    )
    .map_err(|e| e.to_string())?;
    clip.upsert_warp_marker(WarpMarker::new(88_200, 1.8, true))
        .map_err(|e| e.to_string())?;

    let secs = clip
        .source_sample_to_target_seconds(88_200.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(secs, 1.2, 1e-9));

    let sample_back = clip
        .target_seconds_to_source_sample(secs)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(sample_back, 88_200.0, 1e-6));

    let out_of_range = clip.target_seconds_to_source_sample(-0.5);
    assert!(matches!(
        out_of_range,
        Err(WarpSpecError::QueryOutOfRange(_))
    ));
    Ok(())
}
