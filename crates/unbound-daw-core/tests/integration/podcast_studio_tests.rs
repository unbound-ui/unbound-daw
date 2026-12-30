use std::collections::BTreeMap;

use unbound_daw_core::podcast_studio::{
    CoverAssetRef, EpisodeChapterMarker, NonDestructiveEditList, PODCAST_STUDIO_EXTENSION_KEY,
    PODCASTING20_CHAPTERS_VERSION, PodcastDeliveryStandard, PodcastStudioDocument,
    PodcastStudioError, SilenceCutWindow, SilenceTrimRule, SpeakerRole, SpeakerRoleTrack,
    build_edit_list_from_cuts, decode_id3v2_chap_ctoc_frames, encode_id3v2_chap_ctoc_frames,
    evaluate_loudness_compliance, generate_podcasting20_chapters_json, generate_rss_episode_xml,
    standard_loudness_spec,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, NonEmptyString, Project, TimeSignature, Timebase, encode_json,
};

fn sample_document() -> PodcastStudioDocument {
    let mut cover_catalog = BTreeMap::new();
    cover_catalog.insert(
        0,
        CoverAssetRef {
            asset_uri: "https://cdn.example.com/covers/ep42-intro.jpg".to_string(),
            mime_type: "image/jpeg".to_string(),
            width_px: 1400,
            height_px: 1400,
            alt_text: "第 42 期开场封面".to_string(),
        },
    );
    cover_catalog.insert(
        1,
        CoverAssetRef {
            asset_uri: "https://cdn.example.com/covers/ep42-deepdive.png".to_string(),
            mime_type: "image/png".to_string(),
            width_px: 1400,
            height_px: 1400,
            alt_text: "音频架构深度讨论封面".to_string(),
        },
    );

    PodcastStudioDocument {
        show_title: "声波实验室 & 广播手记".to_string(),
        episode_title: "第 42 期：商业级播客制作全流程".to_string(),
        author: "林致远".to_string(),
        language_tag: "zh-CN".to_string(),
        delivery_standard: PodcastDeliveryStandard::ApplePodcastsStereo,
        speakers: vec![
            SpeakerRoleTrack {
                track_id: "spk_host".to_string(),
                display_name: "林致远".to_string(),
                role: SpeakerRole::Host,
                color_slot: 0,
                target_lufs: -16.0,
                dugan_weight: 1.2,
                exempt_from_silence_trim: false,
            },
            SpeakerRoleTrack {
                track_id: "spk_guest".to_string(),
                display_name: "陈思羽".to_string(),
                role: SpeakerRole::Guest,
                color_slot: 1,
                target_lufs: -16.0,
                dugan_weight: 1.0,
                exempt_from_silence_trim: false,
            },
            SpeakerRoleTrack {
                track_id: "trk_bgm".to_string(),
                display_name: "片头与背景配乐".to_string(),
                role: SpeakerRole::MusicBed,
                color_slot: 2,
                target_lufs: -24.0,
                dugan_weight: 0.5,
                exempt_from_silence_trim: true,
            },
        ],
        chapters: vec![
            EpisodeChapterMarker {
                id: "ch_01".to_string(),
                title: "开场与本期主题".to_string(),
                summary: "介绍多说话人圆桌录音环境与设备配置".to_string(),
                cover_index: Some(0),
                start_ms: 0,
                end_ms: 30_000,
                link_url: Some("https://example.com/episodes/42#intro".to_string()),
                show_in_toc: true,
            },
            EpisodeChapterMarker {
                id: "ch_02".to_string(),
                title: "中场过门广告".to_string(),
                summary: "赞助商口播".to_string(),
                cover_index: None,
                start_ms: 30_000,
                end_ms: 45_000,
                link_url: None,
                show_in_toc: false,
            },
            EpisodeChapterMarker {
                id: "ch_03".to_string(),
                title: "响度规范与章节封装".to_string(),
                summary: "对比 Apple Podcasts、AES TD1008 与 Spotify 标准".to_string(),
                cover_index: Some(1),
                start_ms: 45_000,
                end_ms: 120_000,
                link_url: Some("https://example.com/episodes/42#standards".to_string()),
                show_in_toc: true,
            },
        ],
        trim_rule: SilenceTrimRule::default(),
        edit_list: NonDestructiveEditList::identity(120_000),
        cover_catalog,
    }
}

fn sample_project() -> Project {
    let name = NonEmptyString::new("播客第42期工程").expect("non-empty project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let ts = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, ts))
}

#[test]
fn loudness_standards_cover_all_five_broadcast_targets() {
    let apple_stereo = standard_loudness_spec(PodcastDeliveryStandard::ApplePodcastsStereo);
    assert_eq!(apple_stereo.target_lufs, -16.0);
    assert_eq!(apple_stereo.max_true_peak_dbtp, -1.0);
    assert_eq!(apple_stereo.channels, 2);

    let apple_mono = standard_loudness_spec(PodcastDeliveryStandard::ApplePodcastsMono);
    assert_eq!(apple_mono.target_lufs, -19.0);
    assert_eq!(apple_mono.max_true_peak_dbtp, -1.0);
    assert_eq!(apple_mono.channels, 1);

    let aes_stereo = standard_loudness_spec(PodcastDeliveryStandard::AesTd1008Stereo);
    assert_eq!(aes_stereo.target_lufs, -16.0);
    assert_eq!(aes_stereo.max_true_peak_dbtp, -1.0);
    assert_eq!(aes_stereo.min_sample_rate_hz, 48_000);

    let aes_mono = standard_loudness_spec(PodcastDeliveryStandard::AesTd1008Mono);
    assert_eq!(aes_mono.target_lufs, -19.0);
    assert_eq!(aes_mono.max_true_peak_dbtp, -1.0);
    assert_eq!(aes_mono.channels, 1);

    let spotify = standard_loudness_spec(PodcastDeliveryStandard::SpotifyPodcast);
    assert_eq!(spotify.target_lufs, -14.0);
    assert_eq!(spotify.max_true_peak_dbtp, -1.0);
    assert_eq!(spotify.channels, 2);

    assert_eq!(PodcastDeliveryStandard::all().len(), 5);
    for std in PodcastDeliveryStandard::all() {
        assert!(!std.label_zh().is_empty());
    }
}

#[test]
fn loudness_compliance_evaluates_pass_and_violations() {
    let ok =
        evaluate_loudness_compliance(PodcastDeliveryStandard::ApplePodcastsStereo, -16.4, -1.2)
            .expect("valid loudness evaluation");
    assert!(ok.loudness_compliant);
    assert!(ok.true_peak_compliant);
    assert!(ok.overall_compliant);
    assert!((ok.recommended_gain_adjust_db - 0.4).abs() < 1e-9);

    let loud_fail =
        evaluate_loudness_compliance(PodcastDeliveryStandard::ApplePodcastsMono, -16.5, -1.5)
            .expect("valid loudness evaluation");
    assert!(!loud_fail.loudness_compliant);
    assert!(loud_fail.true_peak_compliant);
    assert!(!loud_fail.overall_compliant);

    let peak_fail =
        evaluate_loudness_compliance(PodcastDeliveryStandard::SpotifyPodcast, -14.2, -0.3)
            .expect("valid loudness evaluation");
    assert!(peak_fail.loudness_compliant);
    assert!(!peak_fail.true_peak_compliant);
    assert!(!peak_fail.overall_compliant);
}

#[test]
fn loudness_compliance_rejects_non_finite_values() {
    assert!(matches!(
        evaluate_loudness_compliance(PodcastDeliveryStandard::ApplePodcastsStereo, f64::NAN, -1.0,),
        Err(PodcastStudioError::InvalidValue {
            field: "measured_lufs",
            ..
        })
    ));
    assert!(matches!(
        evaluate_loudness_compliance(
            PodcastDeliveryStandard::ApplePodcastsStereo,
            -16.0,
            f64::INFINITY,
        ),
        Err(PodcastStudioError::InvalidValue {
            field: "measured_true_peak_dbtp",
            ..
        })
    ));
}

#[test]
fn speaker_roles_expose_chinese_labels_and_dialogue_classification() {
    assert_eq!(SpeakerRole::Host.label_zh(), "主持人");
    assert_eq!(SpeakerRole::CoHost.label_zh(), "联合主持人");
    assert_eq!(SpeakerRole::Guest.label_zh(), "嘉宾");
    assert_eq!(SpeakerRole::Narrator.label_zh(), "旁白");
    assert_eq!(SpeakerRole::MusicBed.label_zh(), "背景配乐");
    assert_eq!(SpeakerRole::Sfx.label_zh(), "音效");

    assert!(SpeakerRole::Host.is_dialogue_role());
    assert!(SpeakerRole::Guest.is_dialogue_role());
    assert!(!SpeakerRole::MusicBed.is_dialogue_role());
    assert!(!SpeakerRole::Sfx.is_dialogue_role());
}

#[test]
fn project_extra_fields_round_trip_is_byte_deterministic() {
    let doc = sample_document();
    let mut project_a = sample_project();
    doc.save_to_project(&mut project_a)
        .expect("save to project");

    assert!(
        project_a
            .extra_fields
            .contains_key(PODCAST_STUDIO_EXTENSION_KEY)
    );
    let json_a = encode_json(&project_a).expect("encode project a");

    let loaded = PodcastStudioDocument::load_from_project(&project_a)
        .expect("load from project")
        .expect("document present");
    assert_eq!(loaded, doc);

    let mut project_b = sample_project();
    loaded
        .save_to_project(&mut project_b)
        .expect("save reloaded doc");
    let json_b = encode_json(&project_b).expect("encode project b");
    assert_eq!(json_a, json_b);

    assert!(PodcastStudioDocument::remove_from_project(&mut project_b));
    assert!(
        PodcastStudioDocument::load_from_project(&project_b)
            .expect("load empty")
            .is_none()
    );
}

#[test]
fn load_from_project_rejects_corrupted_extension_payload() {
    let mut project = sample_project();
    project.extra_fields.insert(
        PODCAST_STUDIO_EXTENSION_KEY.to_string(),
        serde_json::json!({"broken": true}),
    );
    assert!(matches!(
        PodcastStudioDocument::load_from_project(&project),
        Err(PodcastStudioError::DeserializationError { .. })
    ));
}

#[test]
fn validation_rejects_duplicate_speakers_and_invalid_dugan_weight() {
    let mut dup_doc = sample_document();
    let cloned = dup_doc.speakers[0].clone();
    dup_doc.speakers.push(cloned);
    assert!(matches!(
        dup_doc.validate(),
        Err(PodcastStudioError::DuplicateSpeakerTrackId { .. })
    ));

    let mut weight_doc = sample_document();
    weight_doc.speakers[0].dugan_weight = 5.5;
    assert!(matches!(
        weight_doc.validate(),
        Err(PodcastStudioError::InvalidValue {
            field: "dugan_weight",
            ..
        })
    ));
}

#[test]
fn validation_rejects_invalid_chapters_and_missing_cover() {
    let mut overlap_doc = sample_document();
    overlap_doc.chapters[1].start_ms = 25_000;
    assert!(matches!(
        overlap_doc.validate(),
        Err(PodcastStudioError::ChaptersNotOrdered { .. })
    ));

    let mut cover_doc = sample_document();
    cover_doc.chapters[0].cover_index = Some(99);
    assert!(matches!(
        cover_doc.validate(),
        Err(PodcastStudioError::MissingCoverAsset {
            cover_index: 99,
            ..
        })
    ));

    let mut dup_ch_doc = sample_document();
    dup_ch_doc.chapters[1].id = "ch_01".to_string();
    assert!(matches!(
        dup_ch_doc.validate(),
        Err(PodcastStudioError::DuplicateChapterId { .. })
    ));
}

#[test]
fn validation_rejects_invalid_silence_trim_rule() {
    let mut doc = sample_document();
    doc.trim_rule.keep_pause_ms = 900;
    doc.trim_rule.min_silence_ms = 600;
    assert!(matches!(
        doc.validate(),
        Err(PodcastStudioError::InvalidValue {
            field: "keep_pause_ms",
            ..
        })
    ));

    let mut doc2 = sample_document();
    doc2.trim_rule.threshold_dbfs = -2.0;
    assert!(matches!(
        doc2.validate(),
        Err(PodcastStudioError::InvalidValue {
            field: "threshold_dbfs",
            ..
        })
    ));
}

#[test]
fn apply_silence_trim_plan_computes_exact_segments_and_crossfades() {
    let mut doc = sample_document();
    let cuts = [
        SilenceCutWindow {
            start_ms: 5_000,
            end_ms: 8_000,
            exempt: false,
        },
        SilenceCutWindow {
            start_ms: 20_000,
            end_ms: 22_000,
            exempt: true,
        },
        SilenceCutWindow {
            start_ms: 50_000,
            end_ms: 57_000,
            exempt: false,
        },
    ];

    let edit_list = doc
        .apply_silence_trim_plan(&cuts)
        .expect("apply silence trim plan");

    assert_eq!(edit_list.source_duration_ms, 120_000);
    assert_eq!(edit_list.edited_duration_ms, 110_000);
    assert_eq!(edit_list.saved_duration_ms(), 10_000);
    assert_eq!(edit_list.segments.len(), 3);

    assert_eq!(edit_list.segments[0].source_start_ms, 0);
    assert_eq!(edit_list.segments[0].source_end_ms, 5_000);
    assert_eq!(edit_list.segments[0].edited_start_ms, 0);
    assert_eq!(edit_list.segments[0].edited_end_ms, 5_000);
    assert_eq!(edit_list.segments[0].fade_in_ms, 0);
    assert_eq!(edit_list.segments[0].fade_out_ms, 15);

    assert_eq!(edit_list.segments[1].source_start_ms, 8_000);
    assert_eq!(edit_list.segments[1].source_end_ms, 50_000);
    assert_eq!(edit_list.segments[1].edited_start_ms, 5_000);
    assert_eq!(edit_list.segments[1].edited_end_ms, 47_000);
    assert_eq!(edit_list.segments[1].fade_in_ms, 15);
    assert_eq!(edit_list.segments[1].fade_out_ms, 15);

    assert_eq!(edit_list.segments[2].source_start_ms, 57_000);
    assert_eq!(edit_list.segments[2].source_end_ms, 120_000);
    assert_eq!(edit_list.segments[2].edited_start_ms, 47_000);
    assert_eq!(edit_list.segments[2].edited_end_ms, 110_000);
    assert_eq!(edit_list.segments[2].fade_in_ms, 15);
    assert_eq!(edit_list.segments[2].fade_out_ms, 0);
}

#[test]
fn silence_trim_rejects_overlapping_or_out_of_bounds_windows() {
    let err_overlap = build_edit_list_from_cuts(
        60_000,
        &[
            SilenceCutWindow {
                start_ms: 10_000,
                end_ms: 15_000,
                exempt: false,
            },
            SilenceCutWindow {
                start_ms: 14_000,
                end_ms: 18_000,
                exempt: false,
            },
        ],
        15,
    );
    assert!(matches!(
        err_overlap,
        Err(PodcastStudioError::OverlappingSilenceCutWindows { .. })
    ));

    let err_oob = build_edit_list_from_cuts(
        60_000,
        &[SilenceCutWindow {
            start_ms: 55_000,
            end_ms: 65_000,
            exempt: false,
        }],
        15,
    );
    assert!(matches!(
        err_oob,
        Err(PodcastStudioError::InvalidSilenceCutWindow { .. })
    ));
}

#[test]
fn edit_list_forward_and_inverse_mapping_are_exact() {
    let edit_list = build_edit_list_from_cuts(
        100_000,
        &[
            SilenceCutWindow {
                start_ms: 10_000,
                end_ms: 14_000,
                exempt: false,
            },
            SilenceCutWindow {
                start_ms: 40_000,
                end_ms: 46_000,
                exempt: false,
            },
        ],
        15,
    )
    .expect("valid edit list");

    assert_eq!(edit_list.map_source_to_edited_ms(0), 0);
    assert_eq!(edit_list.map_source_to_edited_ms(9_999), 9_999);
    assert_eq!(edit_list.map_source_to_edited_ms(12_000), 10_000);
    assert_eq!(edit_list.map_source_to_edited_ms(14_000), 10_000);
    assert_eq!(edit_list.map_source_to_edited_ms(30_000), 26_000);
    assert_eq!(edit_list.map_source_to_edited_ms(43_000), 36_000);
    assert_eq!(edit_list.map_source_to_edited_ms(100_000), 90_000);

    assert_eq!(edit_list.map_edited_to_source_ms(0), 0);
    assert_eq!(edit_list.map_edited_to_source_ms(26_000), 30_000);
    assert_eq!(edit_list.map_edited_to_source_ms(36_000), 46_000);
    assert_eq!(edit_list.map_edited_to_source_ms(90_000), 100_000);
}

#[test]
fn remap_chapters_after_edit_has_zero_ms_drift() {
    let mut doc = sample_document();
    doc.apply_silence_trim_plan(&[
        SilenceCutWindow {
            start_ms: 10_000,
            end_ms: 15_000,
            exempt: false,
        },
        SilenceCutWindow {
            start_ms: 60_000,
            end_ms: 70_000,
            exempt: false,
        },
    ])
    .expect("apply cuts");

    let remapped = doc.remap_chapters_after_edit();
    assert_eq!(remapped.len(), 3);

    assert_eq!(remapped[0].id, "ch_01");
    assert_eq!(remapped[0].start_ms, 0);
    assert_eq!(remapped[0].end_ms, 25_000);

    assert_eq!(remapped[1].id, "ch_02");
    assert_eq!(remapped[1].start_ms, 25_000);
    assert_eq!(remapped[1].end_ms, 40_000);

    assert_eq!(remapped[2].id, "ch_03");
    assert_eq!(remapped[2].start_ms, 40_000);
    assert_eq!(remapped[2].end_ms, 105_000);
}

#[test]
fn remap_chapters_omits_chapter_completely_inside_cut_region() {
    let mut doc = sample_document();
    doc.apply_silence_trim_plan(&[SilenceCutWindow {
        start_ms: 30_000,
        end_ms: 45_000,
        exempt: false,
    }])
    .expect("cut entire ch_02");

    let remapped = doc.remap_chapters_after_edit();
    assert_eq!(remapped.len(), 2);
    assert_eq!(remapped[0].id, "ch_01");
    assert_eq!(remapped[0].start_ms, 0);
    assert_eq!(remapped[0].end_ms, 30_000);
    assert_eq!(remapped[1].id, "ch_03");
    assert_eq!(remapped[1].start_ms, 30_000);
    assert_eq!(remapped[1].end_ms, 105_000);
}

#[test]
fn rss_episode_xml_escapes_entities_and_includes_podcasting20_tags() {
    let doc = sample_document();
    let xml = generate_rss_episode_xml(
        &doc,
        "https://cdn.example.com/audio/ep42.mp3?token=a&v=1",
        Some("https://cdn.example.com/chapters/ep42.json"),
    )
    .expect("generate rss xml");

    assert!(xml.contains("<title>声波实验室 &amp; 广播手记</title>"));
    assert!(xml.contains("<itunes:duration>00:02:00</itunes:duration>"));
    assert!(xml.contains(
        "<enclosure url=\"https://cdn.example.com/audio/ep42.mp3?token=a&amp;v=1\" type=\"audio/mpeg\" length=\"0\" />"
    ));
    assert!(xml.contains(
        "<podcast:chapters url=\"https://cdn.example.com/chapters/ep42.json\" type=\"application/json+chapters\" />"
    ));
    assert!(xml.contains("<podcast:person role=\"host\">林致远</podcast:person>"));
    assert!(xml.contains("<podcast:person role=\"guest\">陈思羽</podcast:person>"));
    assert!(!xml.contains("片头与背景配乐"));

    let xml_repeat = generate_rss_episode_xml(
        &doc,
        "https://cdn.example.com/audio/ep42.mp3?token=a&v=1",
        Some("https://cdn.example.com/chapters/ep42.json"),
    )
    .expect("deterministic repeat");
    assert_eq!(xml, xml_repeat);
}

#[test]
fn rss_episode_xml_infers_wav_mime_and_rejects_bad_urls() {
    let doc = sample_document();
    let wav_xml = generate_rss_episode_xml(&doc, "https://cdn.example.com/audio/ep42.wav", None)
        .expect("generate wav rss");
    assert!(wav_xml.contains("type=\"audio/wav\""));
    assert!(!wav_xml.contains("<podcast:chapters"));

    assert!(matches!(
        generate_rss_episode_xml(&doc, "ftp://cdn.example.com/ep42.mp3", None),
        Err(PodcastStudioError::InvalidUrl {
            field: "audio_url",
            ..
        })
    ));
}

#[test]
fn podcasting20_chapters_json_matches_v120_and_post_edit_timestamps() {
    let mut doc = sample_document();
    doc.apply_silence_trim_plan(&[SilenceCutWindow {
        start_ms: 10_000,
        end_ms: 12_500,
        exempt: false,
    }])
    .expect("apply 2.5s cut");

    let json_text = generate_podcasting20_chapters_json(&doc).expect("generate chapters json");
    let parsed: serde_json::Value = serde_json::from_str(&json_text).expect("valid json");

    assert_eq!(parsed["version"], PODCASTING20_CHAPTERS_VERSION);
    assert_eq!(parsed["author"], "林致远");
    assert_eq!(parsed["title"], "第 42 期：商业级播客制作全流程");

    let chapters = parsed["chapters"].as_array().expect("chapters array");
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0]["startTime"], 0.0);
    assert_eq!(chapters[0]["endTime"], 27.5);
    assert_eq!(
        chapters[0]["img"],
        "https://cdn.example.com/covers/ep42-intro.jpg"
    );
    assert_eq!(chapters[0]["url"], "https://example.com/episodes/42#intro");
    assert_eq!(chapters[0]["toc"], true);

    assert_eq!(chapters[1]["startTime"], 27.5);
    assert_eq!(chapters[1]["endTime"], 42.5);
    assert_eq!(chapters[1]["toc"], false);
    assert!(chapters[1].get("img").is_none());

    assert_eq!(chapters[2]["startTime"], 42.5);
    assert_eq!(chapters[2]["endTime"], 117.5);
    assert_eq!(
        chapters[2]["img"],
        "https://cdn.example.com/covers/ep42-deepdive.png"
    );
}

#[test]
fn id3v2_chap_ctoc_round_trip_preserves_all_chapter_fields() {
    let doc = sample_document();
    let bytes = encode_id3v2_chap_ctoc_frames(&doc).expect("encode id3v2.4");

    assert_eq!(&bytes[0..3], b"ID3");
    assert_eq!(bytes[3], 4);
    assert_eq!(bytes[4], 0);

    let decoded = decode_id3v2_chap_ctoc_frames(&bytes).expect("decode id3v2.4");
    assert_eq!(decoded, doc.chapters);

    let bytes_repeat = encode_id3v2_chap_ctoc_frames(&doc).expect("repeat encode");
    assert_eq!(bytes, bytes_repeat);
}

#[test]
fn id3v2_chap_ctoc_uses_remapped_timestamps_after_silence_trim() {
    let mut doc = sample_document();
    doc.apply_silence_trim_plan(&[
        SilenceCutWindow {
            start_ms: 5_000,
            end_ms: 9_000,
            exempt: false,
        },
        SilenceCutWindow {
            start_ms: 50_000,
            end_ms: 56_000,
            exempt: false,
        },
    ])
    .expect("apply cuts");

    let bytes = encode_id3v2_chap_ctoc_frames(&doc).expect("encode after edit");
    let decoded = decode_id3v2_chap_ctoc_frames(&bytes).expect("decode after edit");
    let expected = doc.remap_chapters_after_edit();
    assert_eq!(decoded, expected);
    assert_eq!(decoded[0].end_ms, 26_000);
    assert_eq!(decoded[2].start_ms, 41_000);
    assert_eq!(decoded[2].end_ms, 110_000);
}

#[test]
fn id3v2_chap_ctoc_handles_empty_chapter_list() {
    let mut doc = sample_document();
    doc.chapters.clear();

    let bytes = encode_id3v2_chap_ctoc_frames(&doc).expect("encode empty chapters");
    assert_eq!(bytes.len(), 10);
    let decoded = decode_id3v2_chap_ctoc_frames(&bytes).expect("decode empty chapters");
    assert!(decoded.is_empty());
}

#[test]
fn id3v2_decoder_rejects_malformed_headers_and_truncation() {
    assert!(matches!(
        decode_id3v2_chap_ctoc_frames(b"ID3"),
        Err(PodcastStudioError::Id3DecodeError { .. })
    ));

    let bad_magic = [b'X', b'Y', b'Z', 4, 0, 0, 0, 0, 0, 0];
    assert!(matches!(
        decode_id3v2_chap_ctoc_frames(&bad_magic),
        Err(PodcastStudioError::Id3DecodeError { .. })
    ));

    let bad_version = [b'I', b'D', b'3', 3, 0, 0, 0, 0, 0, 0];
    assert!(matches!(
        decode_id3v2_chap_ctoc_frames(&bad_version),
        Err(PodcastStudioError::Id3DecodeError { .. })
    ));

    let bad_synchsafe = [b'I', b'D', b'3', 4, 0, 0, 0x80, 0, 0, 0];
    assert!(matches!(
        decode_id3v2_chap_ctoc_frames(&bad_synchsafe),
        Err(PodcastStudioError::Id3DecodeError { .. })
    ));

    let doc = sample_document();
    let full = encode_id3v2_chap_ctoc_frames(&doc).expect("encode full");
    let truncated = &full[..full.len() - 5];
    assert!(matches!(
        decode_id3v2_chap_ctoc_frames(truncated),
        Err(PodcastStudioError::Id3DecodeError { .. })
    ));
}

#[test]
fn edit_list_validation_rejects_inconsistent_segment_lengths() {
    let broken = NonDestructiveEditList {
        source_duration_ms: 10_000,
        edited_duration_ms: 8_000,
        segments: vec![unbound_daw_core::podcast_studio::DialogueCutSegment {
            source_start_ms: 0,
            source_end_ms: 5_000,
            edited_start_ms: 0,
            edited_end_ms: 8_000,
            fade_in_ms: 0,
            fade_out_ms: 0,
        }],
    };
    assert!(matches!(
        broken.validate(),
        Err(PodcastStudioError::InvalidEditList { .. })
    ));
}

#[test]
fn short_segments_clamp_crossfade_to_half_segment_duration() {
    let edit_list = build_edit_list_from_cuts(
        1_000,
        &[SilenceCutWindow {
            start_ms: 20,
            end_ms: 980,
            exempt: false,
        }],
        50,
    )
    .expect("short segments edit list");

    assert_eq!(edit_list.segments.len(), 2);
    assert_eq!(edit_list.segments[0].duration_ms(), 20);
    assert_eq!(edit_list.segments[0].fade_out_ms, 10);
    assert_eq!(edit_list.segments[1].duration_ms(), 20);
    assert_eq!(edit_list.segments[1].fade_in_ms, 10);
}
