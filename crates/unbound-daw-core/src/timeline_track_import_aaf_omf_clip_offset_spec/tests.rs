use super::{
    ClipFadeSpec, ClipImportSpecConfig, ClipOffsetErrorKind, ExchangeFormat, FadeCurveShape,
    FadeOverflowPolicy, MappingWarningCode, RawAafOmfClip, SampleRoundingMode, SmpteTimecode,
    SourceTrimBoundaryPolicy, TimecodeRate, compute_effective_handle_limits, evaluate_fade_gain_bp,
    map_single_clip, map_track_import_batch,
};

fn base_config(rate: TimecodeRate) -> Result<ClipImportSpecConfig, super::ClipOffsetSpecError> {
    Ok(ClipImportSpecConfig {
        format: ExchangeFormat::Aaf,
        session_sample_rate: 48_000,
        session_start_tc: SmpteTimecode::new(1, 0, 0, 0, rate)?,
        timeline_offset_samples: 0,
        rounding_mode: SampleRoundingMode::NearestHalfUp,
        trim_policy: SourceTrimBoundaryPolicy::StrictReject,
        fade_policy: FadeOverflowPolicy::StrictReject,
        allow_negative_timeline_start: false,
        min_fade_samples: 0,
        max_clip_duration_samples: 48_000 * 3_600,
    })
}

fn base_clip(clip_id: &str, track_name: &str, start_tc: SmpteTimecode) -> RawAafOmfClip {
    RawAafOmfClip {
        clip_id: clip_id.to_string(),
        track_name: track_name.to_string(),
        media_ref_id: "media_001".to_string(),
        record_start_tc: start_tc,
        source_start_samples: 4_800,
        source_duration_samples: 96_000,
        source_total_media_samples: 240_000,
        source_head_handle_samples: 2_400,
        source_tail_handle_samples: 4_800,
        fade_in: None,
        fade_out: None,
        gain_db_milli: -3_000,
        muted: false,
    }
}

#[test]
fn timecode_round_trip_non_drop_and_drop_frame() -> Result<(), super::ClipOffsetSpecError> {
    let tc_24 = SmpteTimecode::new(1, 15, 42, 17, TimecodeRate::Fps24)?;
    let idx_24 = tc_24.to_frame_index()?;
    assert_eq!(
        SmpteTimecode::from_frame_index(idx_24, TimecodeRate::Fps24)?,
        tc_24
    );

    let tc_2997_df = SmpteTimecode::new(1, 10, 0, 0, TimecodeRate::Fps2997Drop)?;
    let idx_2997 = tc_2997_df.to_frame_index()?;
    assert_eq!(
        SmpteTimecode::from_frame_index(idx_2997, TimecodeRate::Fps2997Drop)?,
        tc_2997_df
    );

    let tc_2997_df_skip = SmpteTimecode::new(1, 1, 0, 2, TimecodeRate::Fps2997Drop)?;
    let idx_skip = tc_2997_df_skip.to_frame_index()?;
    assert_eq!(
        SmpteTimecode::from_frame_index(idx_skip, TimecodeRate::Fps2997Drop)?,
        tc_2997_df_skip
    );

    let tc_5994_df = SmpteTimecode::new(0, 2, 0, 4, TimecodeRate::Fps5994Drop)?;
    let idx_5994 = tc_5994_df.to_frame_index()?;
    assert_eq!(
        SmpteTimecode::from_frame_index(idx_5994, TimecodeRate::Fps5994Drop)?,
        tc_5994_df
    );
    Ok(())
}

#[test]
fn invalid_drop_frame_is_rejected() {
    let res = SmpteTimecode::new(1, 1, 0, 0, TimecodeRate::Fps2997Drop);
    assert!(matches!(
        res,
        Err(err) if err.kind == ClipOffsetErrorKind::InvalidDropFrame
    ));

    let res_5994 = SmpteTimecode::new(0, 3, 0, 2, TimecodeRate::Fps5994Drop);
    assert!(matches!(
        res_5994,
        Err(err) if err.kind == ClipOffsetErrorKind::InvalidDropFrame
    ));
}

#[test]
fn rational_samples_per_frame_and_rounding() -> Result<(), super::ClipOffsetSpecError> {
    let (num, den) = TimecodeRate::Fps24.samples_per_frame_rational(48_000)?;
    assert_eq!((num, den), (2_000, 1));

    let (num_ntsc, den_ntsc) = TimecodeRate::Fps23976.samples_per_frame_rational(48_000)?;
    assert_eq!((num_ntsc, den_ntsc), (2_002, 1));

    let tc_2997 = SmpteTimecode::new(0, 0, 0, 1, TimecodeRate::Fps2997NonDrop)?;
    let floor_s = tc_2997.to_samples(48_000, SampleRoundingMode::Floor)?;
    let ceil_s = tc_2997.to_samples(48_000, SampleRoundingMode::Ceil)?;
    assert!(ceil_s >= floor_s);
    assert_eq!(ceil_s - floor_s, 1);
    Ok(())
}

#[test]
fn map_single_clip_applies_offset_and_validates_negative_start()
-> Result<(), super::ClipOffsetSpecError> {
    let mut cfg = base_config(TimecodeRate::Fps25)?;
    let start_tc = SmpteTimecode::new(1, 0, 2, 0, TimecodeRate::Fps25)?;
    let clip = base_clip("clip_a", "DX1", start_tc);
    let mapped = map_single_clip(&clip, &cfg)?;
    assert_eq!(mapped.timeline_start_samples, 96_000);
    assert_eq!(mapped.timeline_end_samples, 192_000);
    assert_eq!(mapped.source_in_samples, 4_800);
    assert_eq!(mapped.source_out_samples, 100_800);
    assert_eq!(mapped.head_handle_available_samples, 2_400);
    assert_eq!(mapped.tail_handle_available_samples, 4_800);

    cfg.timeline_offset_samples = -200_000;
    let neg_err = map_single_clip(&clip, &cfg);
    assert!(matches!(
        neg_err,
        Err(err) if err.kind == ClipOffsetErrorKind::NegativeTimelineStart
    ));

    cfg.allow_negative_timeline_start = true;
    let clamped = map_single_clip(&clip, &cfg)?;
    assert_eq!(clamped.timeline_start_samples, 0);
    Ok(())
}

#[test]
fn source_trim_clamp_and_handle_limits() -> Result<(), super::ClipOffsetSpecError> {
    let mut cfg = base_config(TimecodeRate::Fps24)?;
    let tc = SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps24)?;
    let mut clip = base_clip("clip_trim", "FX1", tc);
    clip.source_start_samples = 200_000;
    clip.source_duration_samples = 80_000;
    clip.source_total_media_samples = 240_000;

    let strict_err = map_single_clip(&clip, &cfg);
    assert!(matches!(
        strict_err,
        Err(err) if err.kind == ClipOffsetErrorKind::SourceTrimOutOfBounds
    ));

    cfg.trim_policy = SourceTrimBoundaryPolicy::ClampToSourceMedia;
    let mapped = map_single_clip(&clip, &cfg)?;
    assert_eq!(mapped.source_in_samples, 200_000);
    assert_eq!(mapped.source_out_samples, 240_000);
    assert_eq!(mapped.duration_samples, 40_000);
    assert_eq!(mapped.tail_handle_available_samples, 0);
    assert!(
        mapped
            .warnings
            .iter()
            .any(|w| w.code == MappingWarningCode::SourceTailClamped)
    );
    assert!(
        mapped
            .warnings
            .iter()
            .any(|w| w.code == MappingWarningCode::HandleExceededAvailableMedia)
    );

    let (head, tail, clamped) = compute_effective_handle_limits(1_000, 9_000, 10_000, 2_000, 500);
    assert_eq!((head, tail, clamped), (1_000, 500, true));
    Ok(())
}

#[test]
fn fade_overflow_policies_scale_and_clamp() -> Result<(), super::ClipOffsetSpecError> {
    let mut cfg = base_config(TimecodeRate::Fps24)?;
    let tc = SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps24)?;
    let mut clip = base_clip("clip_fade", "MX1", tc);
    clip.source_duration_samples = 1_000;
    clip.fade_in = Some(ClipFadeSpec::new(600, FadeCurveShape::EqualPower)?);
    clip.fade_out = Some(ClipFadeSpec::new(600, FadeCurveShape::Linear)?);

    assert!(matches!(
        map_single_clip(&clip, &cfg),
        Err(err) if err.kind == ClipOffsetErrorKind::FadeDurationOverflow
    ));

    cfg.fade_policy = FadeOverflowPolicy::ProportionalScale;
    let scaled = map_single_clip(&clip, &cfg)?;
    assert_eq!(scaled.fade_in.map(|f| f.duration_samples), Some(500));
    assert_eq!(scaled.fade_out.map(|f| f.duration_samples), Some(500));
    assert!(
        scaled
            .warnings
            .iter()
            .any(|w| w.code == MappingWarningCode::FadeDurationScaled)
    );

    cfg.fade_policy = FadeOverflowPolicy::ClampFadeOutFirst;
    let clamped = map_single_clip(&clip, &cfg)?;
    assert_eq!(clamped.fade_in.map(|f| f.duration_samples), Some(600));
    assert_eq!(clamped.fade_out.map(|f| f.duration_samples), Some(400));
    assert!(
        clamped
            .warnings
            .iter()
            .any(|w| w.code == MappingWarningCode::FadeOutClamped)
    );
    Ok(())
}

#[test]
fn fade_curve_evaluation_endpoints_and_monotonicity() -> Result<(), super::ClipOffsetSpecError> {
    assert_eq!(evaluate_fade_gain_bp(FadeCurveShape::Linear, 0, false)?, 0);
    assert_eq!(
        evaluate_fade_gain_bp(FadeCurveShape::Linear, 5_000, false)?,
        5_000
    );
    assert_eq!(
        evaluate_fade_gain_bp(FadeCurveShape::Linear, 10_000, false)?,
        10_000
    );
    assert_eq!(
        evaluate_fade_gain_bp(FadeCurveShape::Linear, 0, true)?,
        10_000
    );
    assert_eq!(
        evaluate_fade_gain_bp(FadeCurveShape::Linear, 10_000, true)?,
        0
    );

    let ep_mid = evaluate_fade_gain_bp(FadeCurveShape::EqualPower, 5_000, false)?;
    assert!((7_070..=7_072).contains(&ep_mid));

    let s_mid = evaluate_fade_gain_bp(FadeCurveShape::SCurve, 5_000, false)?;
    assert_eq!(s_mid, 5_000);

    let exp_mid = evaluate_fade_gain_bp(FadeCurveShape::Exponential, 5_000, false)?;
    assert_eq!(exp_mid, 2_500);

    let log_mid = evaluate_fade_gain_bp(FadeCurveShape::Logarithmic, 5_000, false)?;
    assert_eq!(log_mid, 7_500);

    let bez = FadeCurveShape::CustomBezier {
        control_in: 3_000,
        control_out: 7_000,
    };
    let bez_mid = evaluate_fade_gain_bp(bez, 5_000, false)?;
    assert_eq!(bez_mid, 5_000);
    Ok(())
}

#[test]
fn batch_import_groups_sorts_and_detects_overlaps() -> Result<(), super::ClipOffsetSpecError> {
    let mut cfg = base_config(TimecodeRate::Fps25)?;
    cfg.format = ExchangeFormat::Omf2;
    assert_eq!(cfg.format.label(), "OMF 2.0");

    let mut c1 = base_clip(
        "c_late",
        "DX1",
        SmpteTimecode::new(1, 0, 1, 0, TimecodeRate::Fps25)?,
    );
    c1.media_ref_id = "m_two".to_string();
    let mut c2 = base_clip(
        "c_early",
        "DX1",
        SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps25)?,
    );
    c2.media_ref_id = "m_one".to_string();
    let mut c3 = base_clip(
        "c_fx",
        "FX1",
        SmpteTimecode::new(1, 0, 4, 0, TimecodeRate::Fps25)?,
    );
    c3.media_ref_id = "m_one".to_string();

    let report = map_track_import_batch(&[c1, c2, c3], &cfg)?;
    assert_eq!(report.format, ExchangeFormat::Omf2);
    assert_eq!(report.total_clips, 3);
    assert_eq!(report.unique_media_refs.len(), 2);
    assert_eq!(report.earliest_start_samples, Some(0));
    assert_eq!(report.latest_end_samples, Some(288_000));

    let dx_clips = report.tracks.get("DX1").ok_or_else(|| {
        super::ClipOffsetSpecError::new(ClipOffsetErrorKind::EmptyIdentifier, "缺少 DX1 音轨")
    })?;
    assert_eq!(dx_clips[0].clip_id, "c_early");
    assert_eq!(dx_clips[1].clip_id, "c_late");
    assert!(
        dx_clips[1]
            .warnings
            .iter()
            .any(|w| w.code == MappingWarningCode::CrossfadeOverlappedPrevious)
    );

    let dup_clip = base_clip(
        "c_early",
        "DX1",
        SmpteTimecode::new(1, 0, 5, 0, TimecodeRate::Fps25)?,
    );
    let dup_res = map_track_import_batch(&[dup_clip.clone(), dup_clip], &cfg);
    assert!(matches!(
        dup_res,
        Err(err) if err.kind == ClipOffsetErrorKind::DuplicateClipId
    ));
    Ok(())
}

#[test]
fn rate_mismatch_and_gain_bounds_rejected() -> Result<(), super::ClipOffsetSpecError> {
    let cfg = base_config(TimecodeRate::Fps24)?;
    let mismatch = base_clip(
        "clip_mismatch",
        "DX1",
        SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps25)?,
    );
    assert!(matches!(
        map_single_clip(&mismatch, &cfg),
        Err(err) if err.kind == ClipOffsetErrorKind::RateMismatch
    ));

    let mut bad_gain = base_clip(
        "clip_gain",
        "DX1",
        SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps24)?,
    );
    bad_gain.gain_db_milli = 30_000;
    assert!(matches!(
        map_single_clip(&bad_gain, &cfg),
        Err(err) if err.kind == ClipOffsetErrorKind::GainOutOfRange
    ));
    Ok(())
}
