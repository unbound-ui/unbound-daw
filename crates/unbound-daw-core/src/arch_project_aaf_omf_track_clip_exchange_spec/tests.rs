use super::*;

fn sample_asset(id: &str, name: &str, channels: u16, total_samples: u64) -> SourceMediaAsset {
    SourceMediaAsset {
        id: id.to_owned(),
        name: name.to_owned(),
        locator: format!("media:{id}.wav"),
        sample_rate: SampleRateHz::Rate48000,
        bit_depth: BitDepth::Pcm24,
        channel_count: channels,
        total_samples,
        checksum_tag: "sha256-sample".to_owned(),
    }
}

fn sample_clip(
    id: &str,
    name: &str,
    asset_id: &str,
    start: u64,
    offset: u64,
    len: u64,
) -> SourceClipSpec {
    SourceClipSpec {
        id: id.to_owned(),
        name: name.to_owned(),
        asset_id: asset_id.to_owned(),
        timeline_start_samples: start,
        source_offset_samples: offset,
        length_samples: len,
        head_handle_samples: 24_000,
        tail_handle_samples: 24_000,
        clip_gain_db_milli: -1500,
        fade_in: Some(ClipFadeSpec {
            length_samples: 4800,
            curve: FadeCurveKind::EqualPower,
        }),
        fade_out: Some(ClipFadeSpec {
            length_samples: 4800,
            curve: FadeCurveKind::SCurve,
        }),
        muted: false,
        locked: false,
        gain_keyframes: vec![
            ClipGainKeyframe {
                offset_samples: 0,
                gain_db_milli: 0,
            },
            ClipGainKeyframe {
                offset_samples: len / 2,
                gain_db_milli: -3000,
            },
        ],
        pan_keyframes: vec![ClipPanKeyframe {
            offset_samples: 0,
            pan_permille: -200,
        }],
        metadata: BTreeMap::from([("scene".to_owned(), "01A".to_owned())]),
    }
}

fn base_project(target_format: ExchangeFormat) -> ExchangeProjectSpec {
    let mut assets = BTreeMap::new();
    assets.insert("a1".to_owned(), sample_asset("a1", "dx_take1", 1, 480_000));
    assets.insert(
        "a2".to_owned(),
        sample_asset("a2", "mx_stem_st", 2, 960_000),
    );

    let dx_track = SourceTrackSpec {
        id: "t_dx".to_owned(),
        name: "对白主轨".to_owned(),
        role: TrackRole::Dialogue,
        channel_layout: ChannelLayout::Mono,
        volume_db_milli: 0,
        pan_permille: 0,
        muted: false,
        soloed: false,
        clips: vec![sample_clip("c1", "主角对白1", "a1", 48_000, 48_000, 96_000)],
        tags: BTreeSet::from(["dialogue".to_owned()]),
    };

    let mx_track = SourceTrackSpec {
        id: "t_mx".to_owned(),
        name: "Theme Music Very Long Track Name Beyond Thirty One Characters".to_owned(),
        role: TrackRole::Music,
        channel_layout: ChannelLayout::Stereo,
        volume_db_milli: -6000,
        pan_permille: 0,
        muted: false,
        soloed: false,
        clips: vec![sample_clip("c2", "theme_intro", "a2", 0, 12_000, 120_000)],
        tags: BTreeSet::from(["music".to_owned()]),
    };

    ExchangeProjectSpec {
        project_name: "FilmReel01".to_owned(),
        frame_rate: FrameRateCode::Fps24,
        sample_rate: SampleRateHz::Rate48000,
        start_timecode_frames: 86_400,
        target_format,
        media_embed_mode: MediaEmbedMode::LinkedExternal,
        target_bit_depth: BitDepth::Pcm24,
        handle_policy: ClipHandlePolicy::FixedSamples(48_000),
        drop_muted_clips: true,
        preserve_clip_gain: true,
        preserve_fades: true,
        tracks: vec![dx_track, mx_track],
        assets,
    }
}

#[test]
fn aaf_mapping_preserves_stereo_and_pan_keyframes() {
    let spec = base_project(ExchangeFormat::Aaf);
    let result = match map_project_for_exchange(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(result.target_format, ExchangeFormat::Aaf);
    assert_eq!(result.start_timecode_label, "01:00:00:00");
    assert_eq!(result.summary.source_track_count, 2);
    assert_eq!(result.summary.mapped_track_count, 2);
    assert_eq!(result.summary.split_channel_count, 0);
    assert_eq!(result.tracks[1].channel_layout, ChannelLayout::Stereo);
    assert_eq!(result.tracks[1].clips[0].pan_keyframes.len(), 1);
    let fade_out = result.tracks[0].clips[0].fade_out;
    assert_eq!(
        fade_out,
        Some(MappedFadeSpec {
            length_samples: 4800,
            curve: FadeCurveKind::SCurve,
            approximated: false,
        })
    );
    let digest = compute_track_mapping_digest(&result);
    assert_eq!(digest.get("t_dx"), Some(&vec![0]));
    assert_eq!(digest.get("t_mx"), Some(&vec![1]));
    assert_eq!(result.media_refs.len(), 2);
}

#[test]
fn omf2_mapping_splits_stereo_and_downgrades_incompatible_features() {
    let mut spec = base_project(ExchangeFormat::Omf2);
    spec.target_bit_depth = BitDepth::Float32;
    spec.sample_rate = SampleRateHz::Rate96000;
    spec.frame_rate = FrameRateCode::Fps2997Drop;
    let result = match map_project_for_exchange(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(result.target_bit_depth, BitDepth::Pcm24);
    assert_eq!(result.sample_rate, SampleRateHz::Rate48000);
    assert_eq!(result.summary.mapped_track_count, 3);
    assert_eq!(result.summary.split_channel_count, 2);
    assert_eq!(result.tracks[1].pan_permille, -1000);
    assert_eq!(result.tracks[2].pan_permille, 1000);
    assert!(result.tracks[1].split_from_multichannel);
    assert!(result.tracks[1].clips[0].pan_keyframes.is_empty());
    assert!(
        result.tracks[0].clips[0]
            .fade_out
            .is_some_and(|f| f.approximated)
    );
    assert!(
        result.tracks[1].target_name.chars().count() <= ExchangeFormat::Omf2.max_track_name_chars()
    );
    let codes: BTreeSet<ExchangeDiagnosticCode> =
        result.diagnostics.iter().map(|d| d.code).collect();
    assert!(codes.contains(&ExchangeDiagnosticCode::Float32ConvertedToPcm24));
    assert!(codes.contains(&ExchangeDiagnosticCode::SampleRateResampledForOmf));
    assert!(codes.contains(&ExchangeDiagnosticCode::MultichannelSplitToMono));
    assert!(codes.contains(&ExchangeDiagnosticCode::FadeCurveApproximated));
    assert!(codes.contains(&ExchangeDiagnosticCode::PanAutomationDropped));
    assert!(codes.contains(&ExchangeDiagnosticCode::DropFrameTimecodeAdjusted));
    assert!(codes.contains(&ExchangeDiagnosticCode::TrackNameTruncated));
}

#[test]
fn muted_clip_dropped_when_enabled_and_kept_when_disabled() {
    let mut spec = base_project(ExchangeFormat::Aaf);
    spec.tracks[0].clips.push(SourceClipSpec {
        muted: true,
        ..sample_clip("c_mute", "muted_line", "a1", 200_000, 0, 24_000)
    });
    let dropped = match map_project_for_exchange(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(dropped.summary.skipped_muted_clip_count, 1);
    assert_eq!(dropped.tracks[0].clips.len(), 1);

    spec.drop_muted_clips = false;
    spec.preserve_clip_gain = false;
    spec.preserve_fades = false;
    let kept = match map_project_for_exchange(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(kept.summary.skipped_muted_clip_count, 0);
    assert_eq!(kept.tracks[0].clips.len(), 2);
    assert_eq!(kept.tracks[0].clips[0].clip_gain_db_milli, 0);
    assert!(kept.tracks[0].clips[0].gain_keyframes.is_empty());
    assert!(kept.tracks[0].clips[0].fade_in.is_none());
}

#[test]
fn handle_policies_clamp_whole_and_truncated() {
    let clip = sample_clip("c1", "line", "a1", 0, 10_000, 50_000);
    let (h_fixed, t_fixed, clamped_fixed) =
        resolve_handles(&clip, 100_000, ClipHandlePolicy::FixedSamples(20_000));
    assert_eq!((h_fixed, t_fixed, clamped_fixed), (10_000, 20_000, true));

    let (h_whole, t_whole, clamped_whole) =
        resolve_handles(&clip, 100_000, ClipHandlePolicy::WholeFile);
    assert_eq!((h_whole, t_whole, clamped_whole), (10_000, 40_000, false));

    let (h_trunc, t_trunc, clamped_trunc) =
        resolve_handles(&clip, 100_000, ClipHandlePolicy::TruncatedToSource);
    assert_eq!((h_trunc, t_trunc, clamped_trunc), (10_000, 24_000, true));
}

#[test]
fn timecode_formatting_covers_drop_and_non_drop() {
    assert_eq!(
        format_timecode_label(0, FrameRateCode::Fps25),
        "00:00:00:00"
    );
    assert_eq!(
        format_timecode_label(1800, FrameRateCode::Fps2997Drop),
        "00:01:00;02"
    );
    assert_eq!(
        format_timecode_label(17_982, FrameRateCode::Fps2997Drop),
        "00:10:00;00"
    );
    assert_eq!(
        format_timecode_label(1800, FrameRateCode::Fps30),
        "00:01:00:00"
    );
    assert_eq!(
        format_timecode_label(3600, FrameRateCode::Fps60),
        "00:01:00:00"
    );
}

#[test]
fn validation_rejects_overlap_missing_asset_and_channel_mismatch() {
    let mut overlap = base_project(ExchangeFormat::Aaf);
    overlap.tracks[0]
        .clips
        .push(sample_clip("c_ov", "overlap", "a1", 100_000, 0, 10_000));
    let err = map_project_for_exchange(&overlap).err();
    assert!(matches!(
        err,
        Some(ExchangeMappingError::OverlappingClips { .. })
    ));

    let mut missing = base_project(ExchangeFormat::Aaf);
    missing.tracks[0].clips[0].asset_id = "missing_asset".to_owned();
    let err2 = map_project_for_exchange(&missing).err();
    assert!(matches!(
        err2,
        Some(ExchangeMappingError::MissingMediaAsset { .. })
    ));

    let mut ch_err = base_project(ExchangeFormat::Aaf);
    ch_err.tracks[1].clips[0].asset_id = "a1".to_owned();
    let err3 = map_project_for_exchange(&ch_err).err();
    assert!(matches!(
        err3,
        Some(ExchangeMappingError::AssetChannelCountInsufficient { .. })
    ));
}

#[test]
fn omf2_embedded_size_limit_is_enforced() {
    let mut spec = base_project(ExchangeFormat::Omf2);
    spec.media_embed_mode = MediaEmbedMode::Embedded;
    if let Some(asset) = spec.assets.get_mut("a1") {
        asset.total_samples = 800_000_000;
    }
    let err = map_project_for_exchange(&spec).err();
    assert!(matches!(
        err,
        Some(ExchangeMappingError::EmbeddedSizeLimitExceeded { .. })
    ));
}

#[test]
fn sample_rate_and_helper_methods_cover_all_variants() {
    assert_eq!(SampleRateHz::Rate44100.as_u32(), 44_100);
    assert_eq!(SampleRateHz::Rate192000.as_u32(), 192_000);
    assert!(SampleRateHz::Rate44100.supports_omf2());
    assert!(!SampleRateHz::Rate192000.supports_omf2());
    assert_eq!(SampleRateHz::Rate48000.samples_for_millis(250), Ok(12_000));
    assert_eq!(BitDepth::Pcm16.bytes_per_sample(), 2);
    assert_eq!(BitDepth::Pcm24.bits_per_sample(), 24);
    assert_eq!(BitDepth::Float32.bits_per_sample(), 32);
    assert_eq!(
        MediaEmbedMode::FolderReference.as_code(),
        "folder_reference"
    );
    assert_eq!(FrameRateCode::Fps23976.rational_num_den(), (24_000, 1001));
    assert_eq!(FrameRateCode::Fps50.nominal_fps(), 50);
    assert_eq!(FrameRateCode::Fps5994.rational_num_den(), (60_000, 1001));
    assert_eq!(TrackRole::Adr.default_prefix(), "ADR");
    assert_eq!(TrackRole::Foley.as_zh_label(), "拟音");
    assert_eq!(TrackRole::Sfx.default_prefix(), "SFX");
    assert_eq!(TrackRole::Ambience.default_prefix(), "AMB");
    assert_eq!(TrackRole::Guide.default_prefix(), "GUIDE");
    assert_eq!(TrackRole::MixBus.default_prefix(), "BUS");
    assert_eq!(ChannelLayout::Lcr.channel_count(), 3);
    assert_eq!(ChannelLayout::Quad.channel_count(), 4);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Surround71.channel_count(), 8);
    assert_eq!(normalize_target_name("   ", 16, true), "___");
    assert_eq!(normalize_target_name("\x00\x01", 16, false), "UNNAMED");
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = [
        ExchangeMappingError::EmptyProjectName,
        ExchangeMappingError::NameTooLong {
            field: "project_name",
            actual_bytes: 300,
            limit_bytes: 256,
        },
        ExchangeMappingError::TooManyTracks {
            actual: 600,
            limit: 512,
        },
        ExchangeMappingError::TooManyAssets {
            actual: 9000,
            limit: 8192,
        },
        ExchangeMappingError::DuplicateTrackId {
            track_id: "t1".to_owned(),
        },
        ExchangeMappingError::DuplicateClipId {
            clip_id: "c1".to_owned(),
        },
        ExchangeMappingError::EmptyIdentifier { field: "track.id" },
        ExchangeMappingError::TooManyClipsInTrack {
            track_id: "t1".to_owned(),
            actual: 5000,
            limit: 4096,
        },
        ExchangeMappingError::AssetKeyMismatch {
            key: "k1".to_owned(),
            asset_id: "a1".to_owned(),
        },
        ExchangeMappingError::InvalidAssetChannelCount {
            asset_id: "a1".to_owned(),
            channel_count: 0,
        },
        ExchangeMappingError::MissingMediaAsset {
            clip_id: "c1".to_owned(),
            asset_id: "a9".to_owned(),
        },
        ExchangeMappingError::InvalidClipLength {
            clip_id: "c1".to_owned(),
        },
        ExchangeMappingError::ClipRangeExceedsAsset {
            clip_id: "c1".to_owned(),
            asset_id: "a1".to_owned(),
            required_end: 500,
            asset_total_samples: 400,
        },
        ExchangeMappingError::FadeExceedsClipLength {
            clip_id: "c1".to_owned(),
        },
        ExchangeMappingError::GainOutOfRange {
            subject_id: "c1".to_owned(),
            value_db_milli: 99_000,
        },
        ExchangeMappingError::PanOutOfRange {
            subject_id: "t1".to_owned(),
            value_permille: 2000,
        },
        ExchangeMappingError::TooManyKeyframes {
            clip_id: "c1".to_owned(),
            actual: 2000,
            limit: 1024,
        },
        ExchangeMappingError::KeyframeOutOfRange {
            clip_id: "c1".to_owned(),
            offset_samples: 999,
            clip_length: 100,
        },
        ExchangeMappingError::KeyframesNotSorted {
            clip_id: "c1".to_owned(),
        },
        ExchangeMappingError::OverlappingClips {
            track_id: "t1".to_owned(),
            first_clip_id: "c1".to_owned(),
            second_clip_id: "c2".to_owned(),
        },
        ExchangeMappingError::AssetChannelCountInsufficient {
            clip_id: "c1".to_owned(),
            asset_id: "a1".to_owned(),
            asset_channels: 1,
            track_channels: 2,
        },
        ExchangeMappingError::EmbeddedSizeLimitExceeded {
            format: ExchangeFormat::Omf2,
            actual_bytes: 3_000_000_000,
            limit_bytes: 2_000_000_000,
        },
        ExchangeMappingError::ArithmeticOverflow {
            context: "溢出测试",
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn validation_rejects_unsorted_keyframes_and_excessive_fades() {
    let mut bad_kf = base_project(ExchangeFormat::Aaf);
    bad_kf.tracks[0].clips[0].gain_keyframes = vec![
        ClipGainKeyframe {
            offset_samples: 500,
            gain_db_milli: 0,
        },
        ClipGainKeyframe {
            offset_samples: 500,
            gain_db_milli: -1000,
        },
    ];
    assert!(matches!(
        map_project_for_exchange(&bad_kf).err(),
        Some(ExchangeMappingError::KeyframesNotSorted { .. })
    ));

    let mut bad_fade = base_project(ExchangeFormat::Aaf);
    bad_fade.tracks[0].clips[0].fade_in = Some(ClipFadeSpec {
        length_samples: 60_000,
        curve: FadeCurveKind::Linear,
    });
    bad_fade.tracks[0].clips[0].fade_out = Some(ClipFadeSpec {
        length_samples: 60_000,
        curve: FadeCurveKind::Exponential,
    });
    assert!(matches!(
        map_project_for_exchange(&bad_fade).err(),
        Some(ExchangeMappingError::FadeExceedsClipLength { .. })
    ));
}
