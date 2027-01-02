use std::collections::BTreeMap;

use super::{
    ChannelLayout, ClipGainEnvelopePoint, ClipGainSpec, DiagnosticCategory, DiagnosticSeverity,
    EnvelopeFlattenStrategy, FadeCurveKind, FadeEdgeSpec, FadePairSpec, GainInterpolation,
    HandleTrimPolicy, InterchangeContainerFormat, InterchangeDiagnosticLog, InterchangeError,
    InterchangeExportOptions, MediaPackagingMode, ProjectInterchangeManifest, SourceMobRef,
    TimecodeRate, TimelineClipMapping, TrackInterchangeSpec, compile_interchange_plan,
    compute_curve_deviation, evaluate_fade_gain, linear_to_milli_db, milli_db_to_linear,
};

fn build_sample_mob(uid: &str, total_frames: u64, embedded_available: bool) -> SourceMobRef {
    SourceMobRef {
        source_mob_uid: String::from(uid),
        display_name: format!("{}.wav", uid),
        external_uri: format!("file:/media/{}.wav", uid),
        total_frames,
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channels: 2,
        embedded_available,
    }
}

fn build_sample_clip(
    uid: &str,
    mob_uid: &str,
    start: u64,
    len: u64,
    src_in: u64,
) -> TimelineClipMapping {
    TimelineClipMapping {
        clip_uid: String::from(uid),
        clip_name: String::from(uid),
        source_mob_uid: String::from(mob_uid),
        timeline_start_frame: start,
        timeline_length_frames: len,
        source_in_frame: src_in,
        playback_rate_ppm: 1_000_000,
        gain: ClipGainSpec::Unity,
        fades: FadePairSpec::none(),
        muted: false,
    }
}

fn build_basic_manifest() -> ProjectInterchangeManifest {
    let mut source_mobs = BTreeMap::new();
    source_mobs.insert(
        String::from("mob-001"),
        build_sample_mob("mob-001", 1000, true),
    );
    source_mobs.insert(
        String::from("mob-002"),
        build_sample_mob("mob-002", 500, false),
    );

    let mut clip_a = build_sample_clip("clip-a", "mob-001", 0, 200, 100);
    clip_a.gain = ClipGainSpec::Envelope {
        points: vec![
            ClipGainEnvelopePoint {
                frame_offset: 0,
                milli_db: -6_000,
            },
            ClipGainEnvelopePoint {
                frame_offset: 100,
                milli_db: 0,
            },
            ClipGainEnvelopePoint {
                frame_offset: 200,
                milli_db: -3_000,
            },
        ],
        interpolation: GainInterpolation::Linear,
    };
    clip_a.fades = FadePairSpec {
        fade_in: FadeEdgeSpec {
            length_frames: 24,
            curve: FadeCurveKind::SCurve,
            tension_milli: 0,
        },
        fade_out: FadeEdgeSpec {
            length_frames: 36,
            curve: FadeCurveKind::EqualPower,
            tension_milli: 0,
        },
        crossfade_with_previous: false,
    };

    let mut clip_b = build_sample_clip("clip-b", "mob-002", 240, 160, 10);
    clip_b.gain = ClipGainSpec::Static { milli_db: 3_500 };
    clip_b.fades = FadePairSpec {
        fade_in: FadeEdgeSpec {
            length_frames: 12,
            curve: FadeCurveKind::FastStart,
            tension_milli: 0,
        },
        fade_out: FadeEdgeSpec {
            length_frames: 16,
            curve: FadeCurveKind::Exponential,
            tension_milli: 0,
        },
        crossfade_with_previous: false,
    };

    let tracks = vec![TrackInterchangeSpec {
        track_id: String::from("trk-dx-1"),
        track_name: String::from("对白 1"),
        layout: ChannelLayout::Stereo,
        muted: false,
        solo: false,
        locked: false,
        clips: vec![clip_b, clip_a],
    }];

    ProjectInterchangeManifest {
        project_name: String::from("混音交换工程"),
        timecode_rate: TimecodeRate::pal_25(),
        session_sample_rate_hz: 48_000,
        start_timecode_frame: 0,
        source_mobs,
        tracks,
    }
}

#[test]
fn timecode_roundtrip_conversion() -> Result<(), InterchangeError> {
    let pal = TimecodeRate::pal_25();
    let samples = pal.frames_to_samples(25, 48_000)?;
    assert_eq!(samples, 48_000);
    let back_frames = pal.samples_to_frames(samples, 48_000)?;
    assert_eq!(back_frames, 25);

    let ntsc = TimecodeRate::ntsc_23976();
    let ntsc_samples = ntsc.frames_to_samples(24, 48_000)?;
    assert_eq!(ntsc_samples, 48_048);
    let ntsc_back = ntsc.samples_to_frames(ntsc_samples, 48_000)?;
    assert_eq!(ntsc_back, 24);
    Ok(())
}

#[test]
fn gain_db_linear_roundtrip_and_invalid() -> Result<(), InterchangeError> {
    let unity = milli_db_to_linear(0);
    assert!((unity - 1.0).abs() < 1.0e-9);
    let minus_six = milli_db_to_linear(-6_021);
    assert!((minus_six - 0.5).abs() < 1.0e-3);
    assert_eq!(linear_to_milli_db(1.0)?, 0);
    assert_eq!(linear_to_milli_db(0.0)?, -144_000);

    let err = linear_to_milli_db(-0.2);
    assert!(matches!(
        err,
        Err(InterchangeError::InvalidGainValue { .. })
    ));
    Ok(())
}

#[test]
fn aaf12_preserves_envelopes_and_fade_curves() -> Result<(), InterchangeError> {
    let manifest = build_basic_manifest();
    let mut opts = InterchangeExportOptions::aaf12_default();
    opts.preferred_packaging = MediaPackagingMode::MixedAdaptive;

    let plan = compile_interchange_plan(&manifest, &opts)?;
    assert_eq!(plan.resolved_track_count, 1);
    assert_eq!(plan.resolved_clip_count, 2);
    assert_eq!(plan.degraded_fade_count, 0);
    assert_eq!(plan.flattened_gain_count, 0);
    assert_eq!(plan.handle_shortfall_count, 1);
    assert_eq!(
        plan.resolved_global_packaging,
        MediaPackagingMode::MixedAdaptive
    );
    assert!(plan.fingerprint.starts_with("omf-aaf-cgf-v1:"));

    let first = &plan.clips[0];
    assert_eq!(first.clip_uid, "clip-a");
    assert_eq!(
        first.media_link.packaging_mode,
        MediaPackagingMode::Embedded
    );
    assert_eq!(first.media_link.left_handle_frames, 48);
    assert_eq!(first.media_link.right_handle_frames, 48);
    assert!(matches!(
        first.gain.effective_spec,
        ClipGainSpec::Envelope { .. }
    ));

    let second = &plan.clips[1];
    assert_eq!(second.clip_uid, "clip-b");
    assert_eq!(
        second.media_link.packaging_mode,
        MediaPackagingMode::LinkedExternal
    );
    assert_eq!(second.media_link.left_handle_frames, 10);
    assert_eq!(second.media_link.left_shortfall_frames, 38);
    Ok(())
}

#[test]
fn omf1_degrades_gain_and_fade_with_diagnostics() -> Result<(), InterchangeError> {
    let manifest = build_basic_manifest();
    let mut opts = InterchangeExportOptions::aaf12_default();
    opts.target_format = InterchangeContainerFormat::Omf1;
    opts.flatten_strategy = EnvelopeFlattenStrategy::TimeWeightedMeanDb;

    let plan = compile_interchange_plan(&manifest, &opts)?;
    assert_eq!(plan.flattened_gain_count, 1);
    assert_eq!(plan.degraded_fade_count, 4);
    assert_eq!(plan.clips[0].gain.effective_spec, ClipGainSpec::Unity);
    assert_eq!(
        plan.clips[0].fades.fade_in.mapped_curve,
        FadeCurveKind::Linear
    );
    assert_eq!(
        plan.clips[0].fades.fade_out.mapped_curve,
        FadeCurveKind::Linear
    );
    assert!(
        plan.diagnostics
            .count_by_severity(DiagnosticSeverity::Degraded)
            >= 5
    );
    assert!(
        plan.diagnostics
            .count_by_category(DiagnosticCategory::FadeCurve)
            == 4
    );
    assert!(
        plan.diagnostics
            .count_by_category(DiagnosticCategory::ClipGain)
            >= 2
    );
    Ok(())
}

#[test]
fn omf2_flattens_envelope_to_static_and_maps_equal_power() -> Result<(), InterchangeError> {
    let manifest = build_basic_manifest();
    let mut opts = InterchangeExportOptions::aaf12_default();
    opts.target_format = InterchangeContainerFormat::Omf2;
    opts.flatten_strategy = EnvelopeFlattenStrategy::PeakPreserve;

    let plan = compile_interchange_plan(&manifest, &opts)?;
    assert_eq!(plan.flattened_gain_count, 1);
    assert_eq!(
        plan.clips[0].gain.effective_spec,
        ClipGainSpec::Static { milli_db: 0 }
    );
    assert_eq!(
        plan.clips[0].fades.fade_out.mapped_curve,
        FadeCurveKind::EqualPower
    );
    assert!(!plan.clips[0].fades.fade_out.degraded);
    assert!(plan.clips[0].fades.fade_in.degraded);
    assert_eq!(
        plan.clips[1].fades.fade_in.mapped_curve,
        FadeCurveKind::EqualPower
    );
    assert_eq!(
        plan.clips[1].fades.fade_out.mapped_curve,
        FadeCurveKind::Linear
    );
    Ok(())
}

#[test]
fn fade_curve_evaluation_and_deviation_bounds() {
    let (same_max, same_rms) =
        compute_curve_deviation(FadeCurveKind::EqualPower, FadeCurveKind::EqualPower);
    assert_eq!(same_max, 0.0);
    assert_eq!(same_rms, 0.0);

    let (max_dev, rms_dev) =
        compute_curve_deviation(FadeCurveKind::EqualPower, FadeCurveKind::Linear);
    assert!(max_dev > 0.15 && max_dev < 0.25);
    assert!(rms_dev > 0.05 && rms_dev < max_dev);

    assert_eq!(evaluate_fade_gain(FadeCurveKind::Linear, 0.0), 0.0);
    assert_eq!(evaluate_fade_gain(FadeCurveKind::Linear, 1.0), 1.0);
    assert!((evaluate_fade_gain(FadeCurveKind::EqualPower, 0.5) - 0.707_106_78).abs() < 1.0e-5);
    assert_eq!(evaluate_fade_gain(FadeCurveKind::ConstantGain, 0.25), 1.0);
}

#[test]
fn validation_rejects_overlap_and_bad_envelope() {
    let mut manifest = build_basic_manifest();
    manifest.tracks[0].clips[0].timeline_start_frame = 150;
    let opts = InterchangeExportOptions::aaf12_default();
    let overlap = compile_interchange_plan(&manifest, &opts);
    assert!(matches!(
        overlap,
        Err(InterchangeError::TrackClipOverlap { .. })
    ));

    manifest.tracks[0].clips[0].fades.crossfade_with_previous = true;
    assert!(compile_interchange_plan(&manifest, &opts).is_ok());

    manifest.tracks[0].clips[1].gain = ClipGainSpec::Envelope {
        points: vec![
            ClipGainEnvelopePoint {
                frame_offset: 50,
                milli_db: 0,
            },
            ClipGainEnvelopePoint {
                frame_offset: 50,
                milli_db: -3_000,
            },
        ],
        interpolation: GainInterpolation::Linear,
    };
    let bad_env = compile_interchange_plan(&manifest, &opts);
    assert!(matches!(
        bad_env,
        Err(InterchangeError::InvalidEnvelopeOrder { .. })
    ));
}

#[test]
fn handle_trim_disabled_and_diagnostic_cap() -> Result<(), InterchangeError> {
    let mut manifest = build_basic_manifest();
    manifest.tracks[0].clips[0].gain = ClipGainSpec::Static { milli_db: 50_000 };
    let mut opts = InterchangeExportOptions::aaf12_default();
    opts.handle_policy = HandleTrimPolicy {
        target_left_handle_frames: 48,
        target_right_handle_frames: 48,
        trim_to_used_span: false,
        allow_short_handle_warning: true,
    };
    opts.max_diagnostic_entries = 1;

    let plan = compile_interchange_plan(&manifest, &opts)?;
    assert_eq!(plan.clips[0].media_link.export_start_frame, 0);
    assert_eq!(plan.clips[0].media_link.export_end_frame, 1000);
    assert_eq!(plan.diagnostics.entries().len(), 1);
    assert!(plan.diagnostics.dropped_count() >= 1);

    let err = InterchangeDiagnosticLog::new(0);
    assert!(matches!(
        err,
        Err(InterchangeError::InvalidDiagnosticLimit { max_entries: 0 })
    ));
    Ok(())
}
