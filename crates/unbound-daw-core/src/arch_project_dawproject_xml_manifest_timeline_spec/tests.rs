use std::collections::BTreeSet;

use super::{
    AutomationEnvelope, AutomationPoint, AutomationTargetKind, ChannelRole, ChannelSpec, ClipSpec,
    DawprojectManifest, DegradationCategory, DegradationSeverity, InterpolationKind, MetadataInfo,
    PluginFormat, PluginRef, SchemaVersion, SendSpec, SendType, TempoPoint, TimeUnit,
    TrackContentType, TrackSpec, WarpPoint, ZipEntry, ZipEntryKind, beats_to_seconds,
    seconds_to_beats, validate_dawproject_manifest, validate_xml_header,
};

fn build_valid_manifest() -> DawprojectManifest {
    let mut track_types = BTreeSet::new();
    track_types.insert(TrackContentType::Audio);

    let mut plugin_params = BTreeSet::new();
    plugin_params.insert("cutoff".to_string());
    plugin_params.insert("resonance".to_string());

    DawprojectManifest {
        schema_version: SchemaVersion { major: 1, minor: 0 },
        zip_entries: vec![
            ZipEntry {
                path: "project.xml".to_string(),
                size_bytes: 1200,
                uncompressed_bytes: 4096,
            },
            ZipEntry {
                path: "metadata.xml".to_string(),
                size_bytes: 256,
                uncompressed_bytes: 512,
            },
            ZipEntry {
                path: "audio/vocal.wav".to_string(),
                size_bytes: 500_000,
                uncompressed_bytes: 800_000,
            },
            ZipEntry {
                path: "plugins/eq.vstpreset".to_string(),
                size_bytes: 2048,
                uncompressed_bytes: 4096,
            },
        ],
        metadata: Some(MetadataInfo {
            title: "示范工程".to_string(),
            artist: Some("测试作者".to_string()),
            album: None,
            producer_app: Some("Unbound-DAW".to_string()),
            producer_version: Some("1.0.0".to_string()),
        }),
        default_time_unit: TimeUnit::Beats,
        tempo_map: vec![
            TempoPoint {
                time_beats: 0.0,
                bpm: 120.0,
            },
            TempoPoint {
                time_beats: 8.0,
                bpm: 150.0,
            },
        ],
        tracks: vec![TrackSpec {
            id: "trk-1".to_string(),
            name: "主唱轨".to_string(),
            content_types: track_types,
            channel_id: Some("ch-1".to_string()),
            parent_track_id: None,
            time_unit: TimeUnit::Beats,
        }],
        channels: vec![
            ChannelSpec {
                id: "ch-master".to_string(),
                name: "Master".to_string(),
                role: ChannelRole::Master,
                audio_channels: 2,
                destination_channel_id: None,
                volume: 1.0,
                pan: 0.0,
                sends: vec![],
            },
            ChannelSpec {
                id: "ch-fx".to_string(),
                name: "Reverb".to_string(),
                role: ChannelRole::Effect,
                audio_channels: 2,
                destination_channel_id: Some("ch-master".to_string()),
                volume: 0.8,
                pan: 0.0,
                sends: vec![],
            },
            ChannelSpec {
                id: "ch-1".to_string(),
                name: "Vocal".to_string(),
                role: ChannelRole::Regular,
                audio_channels: 2,
                destination_channel_id: Some("ch-master".to_string()),
                volume: 0.9,
                pan: -0.1,
                sends: vec![SendSpec {
                    id: "snd-1".to_string(),
                    destination_channel_id: "ch-fx".to_string(),
                    send_type: SendType::Post,
                    volume: 0.35,
                    enabled: true,
                }],
            },
        ],
        plugins: vec![PluginRef {
            id: "plg-1".to_string(),
            name: "ParamEQ".to_string(),
            format: PluginFormat::Clap,
            state_path: Some("plugins/eq.vstpreset".to_string()),
            channel_id: "ch-1".to_string(),
            parameters: plugin_params,
        }],
        clips: vec![ClipSpec {
            id: "clip-1".to_string(),
            track_id: "trk-1".to_string(),
            name: "Verse 1".to_string(),
            time_unit: TimeUnit::Beats,
            time: 0.0,
            duration: 8.0,
            play_start: 0.0,
            loop_start: Some(0.0),
            loop_end: Some(4.0),
            audio_path: Some("audio/vocal.wav".to_string()),
            warp_points: vec![
                WarpPoint {
                    time: 0.0,
                    content_time: 0.0,
                },
                WarpPoint {
                    time: 4.0,
                    content_time: 4.0,
                },
                WarpPoint {
                    time: 8.0,
                    content_time: 8.0,
                },
            ],
        }],
        automations: vec![AutomationEnvelope {
            id: "auto-1".to_string(),
            track_id: Some("trk-1".to_string()),
            target_kind: AutomationTargetKind::PluginParameter,
            target_id: "plg-1".to_string(),
            parameter_id: Some("cutoff".to_string()),
            time_unit: TimeUnit::Beats,
            min_value: 0.0,
            max_value: 1.0,
            points: vec![
                AutomationPoint {
                    time: 0.0,
                    value: 0.2,
                    interpolation: InterpolationKind::Linear,
                    tension: None,
                },
                AutomationPoint {
                    time: 4.0,
                    value: 0.8,
                    interpolation: InterpolationKind::Linear,
                    tension: None,
                },
            ],
        }],
        unknown_extensions: vec![],
    }
}

#[test]
fn valid_manifest_passes_with_expected_stats() {
    let manifest = build_valid_manifest();
    let report = validate_dawproject_manifest(&manifest);
    assert!(report.is_valid(), "{}", report.errors.join("; "));
    assert_eq!(report.stats.zip_entry_count, 4);
    assert_eq!(report.stats.audio_asset_count, 1);
    assert_eq!(report.stats.plugin_state_count, 1);
    assert_eq!(report.stats.track_count, 1);
    assert_eq!(report.stats.channel_count, 3);
    assert_eq!(report.stats.send_count, 1);
    assert_eq!(report.stats.plugin_count, 1);
    assert_eq!(report.stats.clip_count, 1);
    assert_eq!(report.stats.warp_point_count, 3);
    assert_eq!(report.stats.automation_count, 1);
    assert_eq!(report.stats.automation_point_count, 2);
    assert!(!report.degradations.has_lossy());
}

#[test]
fn zip_entry_classification_and_safety_checks() {
    let mut manifest = build_valid_manifest();
    assert_eq!(manifest.zip_entries[0].classify(), ZipEntryKind::ProjectXml);
    assert_eq!(
        manifest.zip_entries[1].classify(),
        ZipEntryKind::MetadataXml
    );
    assert_eq!(manifest.zip_entries[2].classify(), ZipEntryKind::AudioAsset);
    assert_eq!(
        manifest.zip_entries[3].classify(),
        ZipEntryKind::PluginState
    );

    manifest.zip_entries.push(ZipEntry {
        path: "../evil.wav".to_string(),
        size_bytes: 10,
        uncompressed_bytes: 10,
    });
    manifest.zip_entries.push(ZipEntry {
        path: "project.xml".to_string(),
        size_bytes: 10,
        uncompressed_bytes: 10,
    });

    let report = validate_dawproject_manifest(&manifest);
    assert!(!report.is_valid());
    assert!(report.errors.iter().any(|e| e.contains("目录穿越")));
    assert!(report.errors.iter().any(|e| e.contains("重复路径")));
}

#[test]
fn missing_project_xml_and_master_channel_fail() {
    let mut manifest = build_valid_manifest();
    manifest.zip_entries.retain(|e| e.path != "project.xml");
    manifest.channels.retain(|c| c.role != ChannelRole::Master);
    let report = validate_dawproject_manifest(&manifest);
    assert!(!report.is_valid());
    assert!(report.errors.iter().any(|e| e.contains("project.xml")));
    assert!(report.errors.iter().any(|e| e.contains("Master")));
}

#[test]
fn schema_version_major_mismatch_and_minor_degradation() {
    let mut m_err = build_valid_manifest();
    m_err.schema_version = SchemaVersion { major: 2, minor: 0 };
    let r_err = validate_dawproject_manifest(&m_err);
    assert!(!r_err.is_valid());
    assert!(r_err.errors.iter().any(|e| e.contains("主版本号")));

    let mut m_warn = build_valid_manifest();
    m_warn.schema_version = SchemaVersion { major: 1, minor: 3 };
    let r_warn = validate_dawproject_manifest(&m_warn);
    assert!(r_warn.is_valid());
    assert!(
        r_warn
            .degradations
            .entries
            .iter()
            .any(|d| d.category == DegradationCategory::UnsupportedVersion)
    );
}

#[test]
fn detects_channel_routing_cycle_and_dangling_send() {
    let mut manifest = build_valid_manifest();
    manifest.channels[1].destination_channel_id = Some("ch-1".to_string());
    manifest.channels[2].sends.push(SendSpec {
        id: "snd-bad".to_string(),
        destination_channel_id: "ch-missing".to_string(),
        send_type: SendType::Pre,
        volume: 0.5,
        enabled: true,
    });
    let report = validate_dawproject_manifest(&manifest);
    assert!(!report.is_valid());
    assert!(report.errors.iter().any(|e| e.contains("循环依赖")));
    assert!(report.errors.iter().any(|e| e.contains("ch-missing")));
}

#[test]
fn detects_track_parent_cycle() {
    let mut manifest = build_valid_manifest();
    let types = manifest.tracks[0].content_types.clone();
    manifest.tracks[0].parent_track_id = Some("trk-2".to_string());
    manifest.tracks.push(TrackSpec {
        id: "trk-2".to_string(),
        name: "组轨".to_string(),
        content_types: types,
        channel_id: Some("ch-master".to_string()),
        parent_track_id: Some("trk-1".to_string()),
        time_unit: TimeUnit::Beats,
    });
    let report = validate_dawproject_manifest(&manifest);
    assert!(!report.is_valid());
    assert!(report.errors.iter().any(|e| e.contains("循环引用")));
}

#[test]
fn tempo_map_beats_and_seconds_roundtrip() -> Result<(), String> {
    let tempo_map = vec![
        TempoPoint {
            time_beats: 0.0,
            bpm: 120.0,
        },
        TempoPoint {
            time_beats: 4.0,
            bpm: 60.0,
        },
    ];
    let sec_at_4 = beats_to_seconds(4.0, &tempo_map)?;
    assert!((sec_at_4 - 2.0).abs() < 1e-6);
    let sec_at_6 = beats_to_seconds(6.0, &tempo_map)?;
    assert!((sec_at_6 - 4.0).abs() < 1e-6);
    let back_to_beats = seconds_to_beats(sec_at_6, &tempo_map)?;
    assert!((back_to_beats - 6.0).abs() < 1e-6);
    assert!(beats_to_seconds(-1.0, &tempo_map).is_err());
    assert!(seconds_to_beats(-0.5, &[]).is_err());
    Ok(())
}

#[test]
fn warp_points_ordering_and_extreme_ratio_degradation() {
    let mut bad = build_valid_manifest();
    bad.clips[0].warp_points = vec![
        WarpPoint {
            time: 0.0,
            content_time: 0.0,
        },
        WarpPoint {
            time: 4.0,
            content_time: 2.0,
        },
        WarpPoint {
            time: 4.0,
            content_time: 3.0,
        },
    ];
    let r_bad = validate_dawproject_manifest(&bad);
    assert!(!r_bad.is_valid());
    assert!(r_bad.errors.iter().any(|e| e.contains("未严格递增")));

    let mut extreme = build_valid_manifest();
    extreme.clips[0].warp_points = vec![
        WarpPoint {
            time: 0.0,
            content_time: 0.0,
        },
        WarpPoint {
            time: 1.0,
            content_time: 6.0,
        },
    ];
    let r_ext = validate_dawproject_manifest(&extreme);
    assert!(r_ext.is_valid());
    assert!(
        r_ext
            .degradations
            .entries
            .iter()
            .any(|d| d.category == DegradationCategory::ExtremeWarpRatio)
    );
}

#[test]
fn automation_validation_and_degradation_summary() {
    let mut manifest = build_valid_manifest();
    manifest.automations[0].time_unit = TimeUnit::Seconds;
    manifest.automations[0].parameter_id = Some("unknown_param".to_string());
    manifest.automations[0].points[0].interpolation = InterpolationKind::Bezier;
    manifest.automations[0].points[1].interpolation = InterpolationKind::Exponential;
    manifest.plugins.push(PluginRef {
        id: "plg-u".to_string(),
        name: "Legacy".to_string(),
        format: PluginFormat::Unknown,
        state_path: None,
        channel_id: "ch-1".to_string(),
        parameters: BTreeSet::new(),
    });
    manifest
        .unknown_extensions
        .push("x-vendor-feature".to_string());

    let report = validate_dawproject_manifest(&manifest);
    assert!(report.is_valid());
    assert!(report.degradations.has_lossy());
    assert!(
        report
            .degradations
            .count_by_severity(DegradationSeverity::Warning)
            >= 2
    );
    assert!(
        report
            .degradations
            .count_by_severity(DegradationSeverity::Info)
            >= 1
    );
    assert!(report.degradations.summary_zh().contains("降级报告"));
}

#[test]
fn automation_duplicate_timestamp_and_out_of_range_fail() {
    let mut manifest = build_valid_manifest();
    manifest.automations[0].points = vec![
        AutomationPoint {
            time: 1.0,
            value: 0.5,
            interpolation: InterpolationKind::Linear,
            tension: Some(2.0),
        },
        AutomationPoint {
            time: 1.0,
            value: 1.5,
            interpolation: InterpolationKind::Hold,
            tension: None,
        },
    ];
    let report = validate_dawproject_manifest(&manifest);
    assert!(!report.is_valid());
    assert!(report.errors.iter().any(|e| e.contains("重复时间戳")));
    assert!(report.errors.iter().any(|e| e.contains("超出值域")));
    assert!(report.errors.iter().any(|e| e.contains("张力参数")));
}

#[test]
fn xml_header_validation() {
    assert!(validate_xml_header("<Project version=\"1.0\"></Project>", "Project").is_ok());
    assert!(validate_xml_header("<MetaData title=\"Demo\"/>", "MetaData").is_ok());
    assert!(validate_xml_header("", "Project").is_err());
    assert!(validate_xml_header("<Other></Other>", "Project").is_err());
}
