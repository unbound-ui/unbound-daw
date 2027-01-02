use std::collections::{BTreeMap, BTreeSet};

use super::{
    CasePolicy, ConflictConfig, ConflictPolicy, MetadataInheritanceMode, PlatformKind,
    SanitizationConfig, StemBatchRequest, StemExportItem, StemMetadata, StemNamingError,
    WhitespacePolicy, normalize_extension, parse_template, plan_stem_batch_export,
    resolve_metadata_hierarchy, sanitize_filename_component,
};

fn base_project_metadata() -> StemMetadata {
    let mut custom_tags = BTreeMap::new();
    custom_tags.insert(String::from("session"), String::from("final_mix"));
    custom_tags.insert(String::from("engineer"), String::from("lin"));
    StemMetadata {
        project_name: Some(String::from("NightDrive")),
        artist: Some(String::from("Atlas")),
        album: Some(String::from("NeonCity")),
        genre: Some(String::from("Synthwave")),
        date: Some(String::from("2027-01-02")),
        bpm_hundredths: Some(12450),
        time_sig_num: Some(4),
        time_sig_den: Some(4),
        key_signature: Some(String::from("F#m")),
        sample_rate_hz: Some(48000),
        bit_depth: Some(24),
        author: Some(String::from("Atlas")),
        copyright: Some(String::from("2027 Atlas")),
        comment: Some(String::from("master stem")),
        custom_tags,
    }
}

fn make_item(stem_id: &str, track_index: u32, track_name: &str, bus: &str) -> StemExportItem {
    StemExportItem {
        stem_id: String::from(stem_id),
        track_index,
        track_name: String::from(track_name),
        bus_name: Some(String::from(bus)),
        stem_name: None,
        channel_label: Some(String::from("ST")),
        range_start: Some(String::from("001")),
        range_end: Some(String::from("064")),
        bus_metadata: None,
        stem_metadata: None,
    }
}

#[test]
fn parse_template_handles_tokens_formats_and_escapes() {
    let tpl = parse_template(
        "{{mix}}_{project}_{track_index:03}_{bpm:1}_{sample_rate:khz}_{tag.session}}}",
    )
    .expect_err_or_ok();
    assert_eq!(tpl.required_tokens().len(), 5);
    assert!(tpl.required_tokens().contains("project"));
    assert!(tpl.required_tokens().contains("track_index"));
    assert!(tpl.required_tokens().contains("bpm"));
    assert!(tpl.required_tokens().contains("sample_rate"));
    assert!(tpl.required_tokens().contains("tag.session"));
}

trait TestOkExt<T, E> {
    fn expect_err_or_ok(self) -> T;
}

impl<T, E: std::fmt::Display> TestOkExt<T, E> for Result<T, E> {
    fn expect_err_or_ok(self) -> T {
        match self {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误：{}", e);
                loop {}
            }
        }
    }
}

#[test]
fn parse_template_rejects_invalid_syntax_with_chinese_errors() {
    let empty_err = parse_template("   ");
    assert_eq!(empty_err, Err(StemNamingError::EmptyTemplate));

    let unclosed = parse_template("{project}_{track");
    assert_eq!(
        unclosed,
        Err(StemNamingError::UnclosedToken { position: 10 })
    );

    let extra_close = parse_template("mix}_stem");
    assert_eq!(
        extra_close,
        Err(StemNamingError::UnmatchedCloseBrace { position: 3 })
    );

    let unknown = parse_template("{project}_{does_not_exist}");
    assert_eq!(
        unknown,
        Err(StemNamingError::UnknownToken {
            name: String::from("does_not_exist")
        })
    );

    let bad_fmt = parse_template("{bpm:9}");
    assert_eq!(
        bad_fmt,
        Err(StemNamingError::InvalidTokenFormat {
            name: String::from("bpm"),
            spec: String::from("9")
        })
    );
}

#[test]
fn sanitization_cleans_illegal_chars_reserved_names_and_whitespace() {
    let cfg = SanitizationConfig {
        platform: PlatformKind::CrossPlatform,
        replacement: '_',
        whitespace: WhitespacePolicy::ReplaceWithUnderscore,
        case_policy: CasePolicy::Preserve,
        strip_leading_dots: true,
        collapse_repeated_replacements: true,
        max_basename_chars: 32,
        reserved_suffix: String::from("_stem"),
        fallback_name: String::from("untitled"),
    };

    let rep = sanitize_filename_component("..Lead: Vocal / Take*?   ", &cfg);
    assert_eq!(rep.sanitized, "Lead_Vocal_Take_");
    assert!(rep.replaced_illegal_count >= 4);
    let trailing = sanitize_filename_component(
        "TrimMe... ",
        &SanitizationConfig {
            whitespace: WhitespacePolicy::Preserve,
            ..cfg.clone()
        },
    );
    assert_eq!(trailing.sanitized, "TrimMe");
    assert_eq!(trailing.trimmed_trailing_chars, 4);

    let reserved = sanitize_filename_component("CON", &cfg);
    assert_eq!(reserved.sanitized, "CON_stem");
    assert!(reserved.reserved_name_escaped);

    let fallback = sanitize_filename_component("...", &cfg);
    assert_eq!(fallback.sanitized, "untitled");
    assert!(fallback.used_fallback);

    let lower_cfg = SanitizationConfig {
        case_policy: CasePolicy::Lowercase,
        ..cfg.clone()
    };
    let lc = sanitize_filename_component("DRUMS Main", &lower_cfg);
    assert_eq!(lc.sanitized, "drums_main");
}

#[test]
fn metadata_hierarchy_respects_all_inheritance_modes() {
    let project = base_project_metadata();
    let mut bus_tags = BTreeMap::new();
    bus_tags.insert(String::from("engineer"), String::from("chen"));
    bus_tags.insert(String::from("bus_role"), String::from("drums"));
    let bus = StemMetadata {
        artist: Some(String::from("BusArtist")),
        custom_tags: bus_tags,
        ..StemMetadata::default()
    };
    let mut stem_tags = BTreeMap::new();
    stem_tags.insert(String::from("mic"), String::from("SM57"));
    let stem = StemMetadata {
        comment: Some(String::from("snare top")),
        custom_tags: stem_tags,
        ..StemMetadata::default()
    };

    let merged = resolve_metadata_hierarchy(
        &project,
        Some(&bus),
        Some(&stem),
        MetadataInheritanceMode::MergeWithCustomKeys,
    );
    assert_eq!(merged.fields.artist.as_deref(), Some("BusArtist"));
    assert_eq!(merged.fields.comment.as_deref(), Some("snare top"));
    assert_eq!(
        merged
            .fields
            .custom_tags
            .get("engineer")
            .map(String::as_str),
        Some("chen")
    );
    assert_eq!(
        merged
            .fields
            .custom_tags
            .get("bus_role")
            .map(String::as_str),
        Some("drums")
    );
    assert_eq!(
        merged.fields.custom_tags.get("mic").map(String::as_str),
        Some("SM57")
    );
    assert_eq!(
        merged.provenance.get("artist").map(String::as_str),
        Some("总线")
    );
    assert_eq!(
        merged.provenance.get("comment").map(String::as_str),
        Some("分轨")
    );

    let inherit_only = resolve_metadata_hierarchy(
        &project,
        Some(&bus),
        Some(&stem),
        MetadataInheritanceMode::InheritOnlyIfMissing,
    );
    assert_eq!(inherit_only.fields.artist.as_deref(), Some("Atlas"));
    assert_eq!(inherit_only.fields.comment.as_deref(), Some("master stem"));
    assert_eq!(
        inherit_only
            .fields
            .custom_tags
            .get("bus_role")
            .map(String::as_str),
        Some("drums")
    );

    let strict = resolve_metadata_hierarchy(
        &project,
        Some(&bus),
        Some(&stem),
        MetadataInheritanceMode::StrictProjectOnly,
    );
    assert_eq!(strict.fields.artist.as_deref(), Some("Atlas"));
    assert!(!strict.fields.custom_tags.contains_key("bus_role"));
}

#[test]
fn batch_export_resolves_case_insensitive_conflicts_with_auto_increment() {
    let tpl = parse_template("{project}_{track}").expect_err_or_ok();
    let mut existing = BTreeSet::new();
    existing.insert(String::from("nightdrive_kick.wav"));

    let req = StemBatchRequest {
        template: tpl,
        extension: String::from(".WAV"),
        project_metadata: base_project_metadata(),
        inheritance_mode: MetadataInheritanceMode::Override,
        sanitization: SanitizationConfig::default(),
        conflict: ConflictConfig {
            policy: ConflictPolicy::AutoIncrement,
            separator: String::from("_"),
            start_index: 1,
            pad_width: 2,
            max_attempts: 99,
            case_insensitive_collision: true,
        },
        existing_files: existing,
        strict_missing_tokens: false,
        items: vec![
            make_item("s1", 1, "Kick", "Drums"),
            make_item("s2", 2, "kick", "Drums"),
            make_item("s3", 3, "Snare:Top", "Drums"),
        ],
    };

    let plan = plan_stem_batch_export(&req).expect_err_or_ok();
    assert_eq!(plan.outputs.len(), 3);
    assert_eq!(plan.collision_count, 2);
    assert_eq!(plan.outputs[0].filename, "NightDrive_Kick_01.wav");
    assert_eq!(plan.outputs[0].conflict_sequence, Some(1));
    assert_eq!(plan.outputs[1].filename, "NightDrive_kick_02.wav");
    assert_eq!(plan.outputs[1].conflict_sequence, Some(2));
    assert_eq!(plan.outputs[2].filename, "NightDrive_Snare_Top.wav");
    assert_eq!(plan.outputs[2].conflict_sequence, None);
    assert_eq!(plan.sanitized_file_count, 1);
    assert_eq!(plan.by_bus.get("Drums").map(Vec::len), Some(3));
}

#[test]
fn conflict_fail_policy_and_track_index_policy_work() {
    let tpl = parse_template("{project}_{bus}").expect_err_or_ok();
    let base_req = StemBatchRequest {
        template: tpl,
        extension: String::from("flac"),
        project_metadata: base_project_metadata(),
        inheritance_mode: MetadataInheritanceMode::Override,
        sanitization: SanitizationConfig::default(),
        conflict: ConflictConfig {
            policy: ConflictPolicy::FailOnConflict,
            ..ConflictConfig::default()
        },
        existing_files: BTreeSet::new(),
        strict_missing_tokens: false,
        items: vec![
            make_item("a", 1, "Lead", "Vox"),
            make_item("b", 2, "Harmony", "Vox"),
        ],
    };

    let err = plan_stem_batch_export(&base_req);
    assert_eq!(
        err,
        Err(StemNamingError::ConflictRejected {
            filename: String::from("NightDrive_Vox.flac")
        })
    );

    let mut track_idx_req = base_req;
    track_idx_req.conflict.policy = ConflictPolicy::IncludeTrackIndex;
    let plan = plan_stem_batch_export(&track_idx_req).expect_err_or_ok();
    assert_eq!(plan.outputs[0].filename, "NightDrive_Vox.flac");
    assert_eq!(plan.outputs[1].filename, "NightDrive_Vox_t02.flac");
}

#[test]
fn truncation_preserves_auto_increment_suffix() {
    let tpl = parse_template("{track}").expect_err_or_ok();
    let req = StemBatchRequest {
        template: tpl,
        extension: String::from("wav"),
        project_metadata: base_project_metadata(),
        inheritance_mode: MetadataInheritanceMode::Override,
        sanitization: SanitizationConfig {
            max_basename_chars: 12,
            ..SanitizationConfig::default()
        },
        conflict: ConflictConfig::default(),
        existing_files: BTreeSet::new(),
        strict_missing_tokens: false,
        items: vec![
            make_item("t1", 1, "SuperLongStemNameForGuitar", "Gtr"),
            make_item("t2", 2, "SuperLongStemNameForGuitar", "Gtr"),
        ],
    };

    let plan = plan_stem_batch_export(&req).expect_err_or_ok();
    assert_eq!(plan.outputs[0].basename.chars().count(), 12);
    assert_eq!(plan.outputs[1].basename.chars().count(), 12);
    assert!(plan.outputs[1].basename.ends_with("_01"));
    assert_eq!(plan.truncated_file_count, 2);
}

#[test]
fn validates_extension_duplicates_and_deterministic_fingerprint() {
    assert_eq!(normalize_extension(".WAV"), Ok(String::from("wav")));
    assert!(normalize_extension("wa/v").is_err());

    let tpl = parse_template("{project}_{counter:02}_{bpm:0}_{sample_rate:khz}").expect_err_or_ok();
    let req = StemBatchRequest {
        template: tpl,
        extension: String::from("wav"),
        project_metadata: base_project_metadata(),
        inheritance_mode: MetadataInheritanceMode::Override,
        sanitization: SanitizationConfig::default(),
        conflict: ConflictConfig::default(),
        existing_files: BTreeSet::new(),
        strict_missing_tokens: true,
        items: vec![
            make_item("x1", 1, "Bass", "Low"),
            make_item("x2", 2, "Sub", "Low"),
        ],
    };

    let p1 = plan_stem_batch_export(&req).expect_err_or_ok();
    let p2 = plan_stem_batch_export(&req).expect_err_or_ok();
    assert_eq!(p1.outputs[0].filename, "NightDrive_01_124_48kHz.wav");
    assert_eq!(p1.outputs[1].filename, "NightDrive_02_124_48kHz.wav");
    assert_eq!(p1.fingerprint_fnv1a64, p2.fingerprint_fnv1a64);

    let mut dup_req = req;
    dup_req.items.push(make_item("x1", 3, "Dup", "Low"));
    assert_eq!(
        plan_stem_batch_export(&dup_req),
        Err(StemNamingError::DuplicateStemId {
            stem_id: String::from("x1")
        })
    );
}
