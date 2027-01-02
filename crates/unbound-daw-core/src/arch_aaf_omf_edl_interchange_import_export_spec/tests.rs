use super::*;

fn sample_asset(id: &str, file_name: &str, reel_name: &str, duration_samples: u64) -> MediaAsset {
    MediaAsset {
        id: id.to_string(),
        file_name: file_name.to_string(),
        reel_name: reel_name.to_string(),
        uri: format!("media:/assets/{file_name}"),
        sample_rate: 48_000,
        bit_depth: 24,
        channel_layout: ChannelLayout::Stereo,
        duration_samples,
        start_timecode: Timecode::zero(false),
        checksum_tag: "fnv1a:abcd1234".to_string(),
        metadata: BTreeMap::new(),
    }
}

fn sample_clip(
    id: &str,
    name: &str,
    asset_id: &str,
    track_id: &str,
    rec_in: u64,
    rec_out: u64,
) -> TimelineClip {
    TimelineClip {
        id: id.to_string(),
        name: name.to_string(),
        asset_id: asset_id.to_string(),
        track_id: track_id.to_string(),
        record_in_samples: rec_in,
        record_out_samples: rec_out,
        source_in_samples: 0,
        source_out_samples: rec_out - rec_in,
        channel_index: 0,
        fade_in: Some(ClipFade {
            duration_samples: 4_800,
            shape: FadeShape::SCurve,
            curvature: 0.35,
        }),
        fade_out: Some(ClipFade::equal_power(9_600)),
        gain: ClipGainEnvelope {
            static_gain_db: -2.5,
            inverted_polarity: false,
            muted: false,
        },
        speed_ratio: 1.0,
        locked: false,
        tags: BTreeSet::from(["dialogue".to_string()]),
        notes: BTreeMap::from([("take".to_string(), "T03".to_string())]),
    }
}

fn build_demo_project() -> InterchangeProject {
    let mut project =
        InterchangeProject::new("proj_01", "Unbound Demo Mix", 48_000, 24, FrameRate::Fps25);
    project
        .metadata
        .insert("engineer".to_string(), "Unbound Studio".to_string());
    project.assets.insert(
        "a1".to_string(),
        sample_asset("a1", "dx_01.wav", "REEL_A01", 480_000),
    );
    project.assets.insert(
        "a2".to_string(),
        sample_asset("a2", "mx_bed.wav", "MUSIC_BED_LONG", 960_000),
    );

    let mut dx_track = TimelineTrack {
        id: "t1".to_string(),
        name: "Dialogue Main".to_string(),
        index: 0,
        channel_layout: ChannelLayout::Stereo,
        muted: false,
        soloed: false,
        locked: false,
        volume_db: -1.5,
        pan: 0.0,
        clips: vec![sample_clip("c1", "DX Line 1", "a1", "t1", 0, 192_000)],
        automation: vec![
            AutomationLane {
                id: "auto_vol_1".to_string(),
                parameter: AutomationParameter::VolumeDb,
                enabled: true,
                points: vec![
                    AutomationPoint {
                        position_samples: 0,
                        value: -6.0,
                        curve_to_next: AutomationCurveType::Linear,
                    },
                    AutomationPoint {
                        position_samples: 96_000,
                        value: 0.0,
                        curve_to_next: AutomationCurveType::Bezier,
                    },
                    AutomationPoint {
                        position_samples: 192_000,
                        value: -3.0,
                        curve_to_next: AutomationCurveType::Step,
                    },
                ],
            },
            AutomationLane {
                id: "auto_plug_1".to_string(),
                parameter: AutomationParameter::PluginParam {
                    slot: 1,
                    param_name: "threshold".to_string(),
                },
                enabled: true,
                points: vec![AutomationPoint {
                    position_samples: 48_000,
                    value: 0.45,
                    curve_to_next: AutomationCurveType::Linear,
                }],
            },
        ],
        routing_bus: Some("BUS_DX".to_string()),
        metadata: BTreeMap::new(),
    };
    dx_track.clips[0].speed_ratio = 1.05;

    let mx_track = TimelineTrack {
        id: "t2".to_string(),
        name: "Music Bed".to_string(),
        index: 1,
        channel_layout: ChannelLayout::Mono,
        muted: false,
        soloed: false,
        locked: false,
        volume_db: -8.0,
        pan: 0.1,
        clips: vec![sample_clip("c2", "MX Cue", "a2", "t2", 48_000, 384_000)],
        automation: vec![AutomationLane {
            id: "auto_pan_2".to_string(),
            parameter: AutomationParameter::Pan,
            enabled: true,
            points: vec![
                AutomationPoint {
                    position_samples: 48_000,
                    value: -0.5,
                    curve_to_next: AutomationCurveType::Exponential,
                },
                AutomationPoint {
                    position_samples: 240_000,
                    value: 0.5,
                    curve_to_next: AutomationCurveType::Logarithmic,
                },
            ],
        }],
        routing_bus: Some("BUS_MX".to_string()),
        metadata: BTreeMap::new(),
    };

    project.tracks = vec![dx_track, mx_track];
    project.markers = vec![TimelineMarker {
        id: "m1".to_string(),
        name: "Intro Cue".to_string(),
        position_samples: 48_000,
        duration_samples: 0,
        color_tag: "green".to_string(),
        comment: "开场节点".to_string(),
        is_chapter: true,
    }];
    project
}

#[test]
fn format_metadata_and_extensions() {
    assert_eq!(
        InterchangeFormat::from_extension(".AAF"),
        Some(InterchangeFormat::Aaf)
    );
    assert_eq!(
        InterchangeFormat::from_extension("omf2"),
        Some(InterchangeFormat::Omf2)
    );
    assert_eq!(
        InterchangeFormat::from_extension("edl"),
        Some(InterchangeFormat::Cmx3600Edl)
    );
    assert_eq!(InterchangeFormat::from_extension("wav"), None);
    assert_eq!(InterchangeFormat::Aaf.extension(), "aaf");
    assert_eq!(InterchangeFormat::Omf2.label(), "OMF 2.0");
    assert!(InterchangeFormat::Aaf.capabilities().supports_multichannel);
    assert!(
        !InterchangeFormat::Cmx3600Edl
            .capabilities()
            .supports_embedded_media
    );
    assert_eq!(
        TargetDawProfile::LogicPro.preferred_format(),
        InterchangeFormat::Omf2
    );
    assert!(TargetDawProfile::ProTools.prefers_split_mono());
    assert_eq!(
        TargetDawProfile::ProTools.preferred_embedding(),
        MediaEmbeddingMode::Consolidated
    );
}

#[test]
fn frame_rate_validation_and_parsing() {
    for fr in [
        FrameRate::Fps23976,
        FrameRate::Fps24,
        FrameRate::Fps25,
        FrameRate::Fps2997Drop,
        FrameRate::Fps2997NonDrop,
        FrameRate::Fps30,
        FrameRate::Fps50,
        FrameRate::Fps5994Drop,
        FrameRate::Fps5994NonDrop,
        FrameRate::Fps60,
    ] {
        assert!(fr.validate().is_ok());
        let parsed = FrameRate::parse_label(&fr.label());
        assert_eq!(parsed.ok(), Some(fr));
    }

    assert!(FrameRate::Fps23976.is_ntsc_fractional());
    assert!(!FrameRate::Fps25.is_ntsc_fractional());
    assert!(FrameRate::Fps24.same_exact_rate(FrameRate::Custom {
        numerator: 48,
        denominator: 2,
        drop_frame: false,
    }));
    assert!(
        FrameRate::Custom {
            numerator: 0,
            denominator: 1,
            drop_frame: false,
        }
        .validate()
        .is_err()
    );
    assert!(
        FrameRate::Custom {
            numerator: 25,
            denominator: 1,
            drop_frame: true,
        }
        .validate()
        .is_err()
    );
    assert_eq!(FrameRate::Fps25.frames_to_samples(25, 48_000), 48_000);
    assert_eq!(FrameRate::Fps25.samples_to_frames(96_000, 48_000), 50);
    assert!((FrameRate::Fps25.samples_per_frame(48_000) - 1_920.0).abs() < 1e-6);
}

#[test]
fn timecode_drop_and_non_drop_math() {
    let tc_ndf = Timecode::parse("01:02:03:12", FrameRate::Fps25);
    assert!(tc_ndf.is_ok());
    if let Ok(tc) = tc_ndf {
        let frames = tc.to_frame_count(FrameRate::Fps25);
        let round = Timecode::from_frame_count(frames, FrameRate::Fps25);
        assert_eq!(round, tc);
        assert_eq!(round.format_string(), "01:02:03:12");
        let samples = tc.to_samples(FrameRate::Fps25, 48_000);
        let back = Timecode::from_samples(samples, FrameRate::Fps25, 48_000);
        assert_eq!(back, tc);
    }

    let invalid_df = Timecode::parse("00:01:00;00", FrameRate::Fps2997Drop);
    assert!(invalid_df.is_err());

    let valid_df = Timecode::parse("00:01:00;02", FrameRate::Fps2997Drop);
    assert!(valid_df.is_ok());
    if let Ok(tc) = valid_df {
        let frames = tc.to_frame_count(FrameRate::Fps2997Drop);
        let back = Timecode::from_frame_count(frames, FrameRate::Fps2997Drop);
        assert_eq!(back, tc);
        assert_eq!(back.format_string(), "00:01:00;02");
    }

    let valid_df10 = Timecode::parse("00:10:00;00", FrameRate::Fps2997Drop);
    assert!(valid_df10.is_ok());
}

#[test]
fn frame_rate_converter_and_pull_modes() {
    let conv_res = FrameRateConverter::new(
        FrameRate::Fps24,
        FrameRate::Fps25,
        48_000,
        96_000,
        TimecodeAlignmentMode::NearestFrame,
    );
    assert!(conv_res.is_ok());
    if let Ok(conv) = conv_res {
        assert!(conv.has_rate_mismatch());
        let delta = conv.align_sample(24_500);
        assert_eq!(
            delta.aligned_samples,
            conv.target_frame_rate
                .frames_to_samples(delta.frame_index, 96_000)
        );
        let drift = conv.drift_samples_over_span(48_000);
        assert!(drift > 0);
    }

    let floor_conv = FrameRateConverter::new(
        FrameRate::Fps25,
        FrameRate::Fps25,
        48_000,
        48_000,
        TimecodeAlignmentMode::FloorFrame,
    );
    let ceil_conv = FrameRateConverter::new(
        FrameRate::Fps25,
        FrameRate::Fps25,
        48_000,
        48_000,
        TimecodeAlignmentMode::CeilFrame,
    );
    if let (Ok(fc), Ok(cc)) = (floor_conv, ceil_conv) {
        let fd = fc.align_sample(2_000);
        let cd = cc.align_sample(2_000);
        assert_eq!(fd.aligned_samples, 1_920);
        assert_eq!(cd.aligned_samples, 3_840);
        assert!(fd.signed_offset_samples < 0);
        assert!(cd.signed_offset_samples > 0);
    }

    let pulled = PullMode::PullUp01.apply_to_samples(48_000);
    assert_eq!(pulled, 48_048);
    assert_eq!(
        PullMode::parse_label(PullMode::PullDown4.code()),
        PullMode::PullDown4
    );
    assert!((PullMode::PullUp4.apply_to_sample_rate(48_000) - 50_000.0).abs() < 1e-6);
}

#[test]
fn channel_layout_and_automation_interpolation() {
    assert_eq!(ChannelLayout::Surround51.split_mono_labels().len(), 6);
    assert_eq!(ChannelLayout::Surround71.channel_count(), 8);
    assert_eq!(ChannelLayout::from_channel_count(4), ChannelLayout::Quad);
    assert_eq!(ChannelLayout::Custom(10).split_mono_labels().len(), 10);

    let lane = AutomationLane {
        id: "l1".to_string(),
        parameter: AutomationParameter::VolumeDb,
        enabled: true,
        points: vec![
            AutomationPoint {
                position_samples: 0,
                value: -10.0,
                curve_to_next: AutomationCurveType::Linear,
            },
            AutomationPoint {
                position_samples: 100,
                value: 0.0,
                curve_to_next: AutomationCurveType::Step,
            },
            AutomationPoint {
                position_samples: 200,
                value: -6.0,
                curve_to_next: AutomationCurveType::Bezier,
            },
            AutomationPoint {
                position_samples: 300,
                value: 0.0,
                curve_to_next: AutomationCurveType::Linear,
            },
        ],
    };
    assert!(lane.validate("t1").is_ok());
    assert_eq!(lane.sample_at(50), Some(-5.0));
    assert_eq!(lane.sample_at(150), Some(0.0));
    let decimated = lane.decimate_max_points(2);
    assert_eq!(decimated.len(), 2);
    assert_eq!(decimated[0].position_samples, 0);
    assert_eq!(decimated[1].position_samples, 300);

    let bad_param = AutomationParameter::parse_code("plugin_2_drive%20gain");
    assert_eq!(
        bad_param,
        AutomationParameter::PluginParam {
            slot: 2,
            param_name: "drive gain".to_string(),
        }
    );
}

#[test]
fn project_validation_errors_in_chinese() {
    let empty_name = InterchangeProject::new("p", "", 48_000, 24, FrameRate::Fps25);
    let err = empty_name.validate();
    assert!(matches!(err, Err(InterchangeError::EmptyProjectName)));
    if let Err(e) = err {
        assert!(e.to_string().contains("工程名称"));
    }

    let bad_sr = InterchangeProject::new("p", "Bad", 1_000, 24, FrameRate::Fps25);
    assert!(matches!(
        bad_sr.validate(),
        Err(InterchangeError::InvalidSampleRate(1_000))
    ));

    let bad_bd = InterchangeProject::new("p", "Bad", 48_000, 12, FrameRate::Fps25);
    assert!(matches!(
        bad_bd.validate(),
        Err(InterchangeError::InvalidBitDepth(12))
    ));

    let mut project = build_demo_project();
    project.tracks[0].clips[0].asset_id = "missing_asset".to_string();
    let missing_err = project.validate();
    assert!(matches!(
        missing_err,
        Err(InterchangeError::MissingAssetReference { .. })
    ));

    let mut fade_proj = build_demo_project();
    fade_proj.tracks[0].clips[0].fade_in = Some(ClipFade::linear(999_999));
    assert!(matches!(
        fade_proj.validate(),
        Err(InterchangeError::InvalidFadeDuration { .. })
    ));
}

#[test]
fn aaf_export_import_round_trip_preserves_structure() {
    let project = build_demo_project();
    let export_opts = ExportOptions::default_for(InterchangeFormat::Aaf, FrameRate::Fps25, 48_000);
    let import_opts = ImportOptions::default();

    let bundle_res = InterchangeSpecEngine::export_project(&project, &export_opts);
    assert!(bundle_res.is_ok());
    if let Ok(bundle) = bundle_res {
        assert_eq!(
            InterchangeSpecEngine::detect_format_from_payload(&bundle.payload),
            Some(InterchangeFormat::Aaf)
        );
        assert!(bundle.filename_suggestion.ends_with(".aaf"));
        assert!(bundle.manifest_entries.contains_key("checksum_fnv1a64"));
        assert!(bundle.report.is_exportable());
        assert!(
            bundle
                .report
                .format_chinese_summary()
                .contains("Unbound Demo Mix")
        );
    }

    let rt_res = InterchangeSpecEngine::round_trip_check(&project, &export_opts, &import_opts);
    assert!(rt_res.is_ok());
    if let Ok(rt) = rt_res {
        assert_eq!(rt.track_count_delta, 0);
        assert_eq!(rt.clip_count_delta, 0);
        assert_eq!(rt.marker_count_delta, 0);
        assert_eq!(rt.max_clip_position_drift_samples, 0);
        assert!(rt.exact_timeline_match);
    }
}

#[test]
fn omf2_downgrades_fades_routing_and_plugin_automation() {
    let project = build_demo_project();
    let mut export_opts =
        ExportOptions::default_for(InterchangeFormat::Omf2, FrameRate::Fps25, 48_000);
    export_opts.target_profile = TargetDawProfile::LogicPro;

    let report_res = InterchangeSpecEngine::analyze_compatibility(&project, &export_opts);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert!(!report.is_lossless());
        assert!(report.is_exportable());
        assert!(report.summary.downgraded_fades >= 1);
        assert!(report.summary.dropped_automation_lanes >= 1);
        assert!(report.summary.split_tracks >= 1);
        assert!(
            !report
                .findings_by_category(DiagnosticCategory::Routing)
                .is_empty()
        );
        assert!(
            !report
                .findings_by_severity(DiagnosticSeverity::Degraded)
                .is_empty()
        );
    }

    let bundle_res = InterchangeSpecEngine::export_project(&project, &export_opts);
    assert!(bundle_res.is_ok());
    if let Ok(bundle) = bundle_res {
        assert_eq!(
            InterchangeSpecEngine::detect_format_from_payload(&bundle.payload),
            Some(InterchangeFormat::Omf2)
        );
        let imported = InterchangeSpecEngine::import_project(
            InterchangeFormat::Omf2,
            &bundle.payload,
            &ImportOptions::default(),
        );
        assert!(imported.is_ok());
        if let Ok(res) = imported {
            assert_eq!(res.project.tracks.len(), 3);
            assert_eq!(res.project.markers.len(), 1);
        }
    }
}

#[test]
fn cmx3600_edl_export_import_and_reel_sanitization() {
    let project = build_demo_project();
    let mut export_opts =
        ExportOptions::default_for(InterchangeFormat::Cmx3600Edl, FrameRate::Fps25, 48_000);
    export_opts.embedding_mode = MediaEmbeddingMode::Embedded;
    export_opts.target_frame_rate = FrameRate::Fps2997Drop;

    let bundle_res = InterchangeSpecEngine::export_project(&project, &export_opts);
    assert!(bundle_res.is_ok());
    if let Ok(bundle) = bundle_res {
        assert_eq!(
            InterchangeSpecEngine::detect_format_from_payload(&bundle.payload),
            Some(InterchangeFormat::Cmx3600Edl)
        );
        assert!(bundle.payload.contains("FCM: DROP FRAME"));
        assert!(bundle.payload.contains("MUSIC_BE"));
        assert!(!bundle.report.is_lossless());
        assert!(bundle.report.summary.truncated_names >= 1);

        let import_opts = ImportOptions {
            relink_search_prefixes: vec!["/Volumes/Audio".to_string()],
            ..ImportOptions::default()
        };
        let imported = InterchangeSpecEngine::import_project(
            InterchangeFormat::Cmx3600Edl,
            &bundle.payload,
            &import_opts,
        );
        assert!(imported.is_ok());
        if let Ok(res) = imported {
            assert!(!res.project.tracks.is_empty());
            assert_eq!(res.project.markers.len(), 1);
            assert!(
                res.project
                    .assets
                    .values()
                    .any(|a| a.uri.starts_with("/Volumes/Audio/"))
            );
        }
    }
}

#[test]
fn track_limit_and_overlap_detection() {
    let mut project = build_demo_project();
    project.assets.insert(
        "orphan".to_string(),
        sample_asset("orphan", "unused.wav", "UNUSED", 96_000),
    );
    assert!(project.orphan_asset_ids().contains("orphan"));
    assert_eq!(
        project.relink_asset_prefix("media:/assets/", "local:/media/"),
        3
    );

    project.tracks[0].clips.push(sample_clip(
        "c1_overlap",
        "Overlap",
        "a1",
        "t1",
        96_000,
        240_000,
    ));
    let overlaps = project.tracks[0].detect_overlaps();
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].2, 96_000);

    for i in 3..=6 {
        project.tracks.push(TimelineTrack {
            id: format!("t{i}"),
            name: format!("Extra {i}"),
            index: i,
            channel_layout: ChannelLayout::Mono,
            muted: false,
            soloed: false,
            locked: false,
            volume_db: 0.0,
            pan: 0.0,
            clips: Vec::new(),
            automation: Vec::new(),
            routing_bus: None,
            metadata: BTreeMap::new(),
        });
    }
    let edl_opts =
        ExportOptions::default_for(InterchangeFormat::Cmx3600Edl, FrameRate::Fps25, 48_000);
    let err = InterchangeSpecEngine::export_project(&project, &edl_opts);
    assert!(matches!(
        err,
        Err(InterchangeError::TrackLimitExceeded {
            format: InterchangeFormat::Cmx3600Edl,
            ..
        })
    ));
}

#[test]
fn strict_import_rejects_unknown_lines() {
    let bad_aaf = "AAF_HEADER name=Test sr=48000 bd=24 fps=25 start=01:00:00:00 pull=none\nUNKNOWN_TAG foo=bar\nAAF_END\n";
    let strict_opts = ImportOptions {
        strict_mode: true,
        ..ImportOptions::default()
    };
    let err = InterchangeSpecEngine::import_project(InterchangeFormat::Aaf, bad_aaf, &strict_opts);
    assert!(matches!(err, Err(InterchangeError::ParseError { .. })));

    let empty_err = InterchangeSpecEngine::import_project(
        InterchangeFormat::Omf2,
        "   ",
        &ImportOptions::default(),
    );
    assert!(matches!(
        empty_err,
        Err(InterchangeError::ParseError { .. })
    ));
}
