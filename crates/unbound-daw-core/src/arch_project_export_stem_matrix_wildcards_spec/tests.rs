use std::collections::{BTreeMap, BTreeSet};

use super::{
    ConflictAction, ConflictPolicy, ExportMatrixRequest, ExportWildcardConfig, MissingTokenPolicy,
    ParsedTemplate, StemContext, StemWildcardError, TargetPlatform, TokenModifier,
    build_export_matrix_plan, preview_template,
};

fn sample_stem(id: &str, name: &str, track_num: u32, ext: &str) -> StemContext {
    let mut custom = BTreeMap::new();
    custom.insert(String::from("client"), String::from("Acme Studio"));
    StemContext {
        stem_id: id.to_string(),
        project: Some(String::from("Midnight Album")),
        stem_name: Some(name.to_string()),
        track_name: Some(name.to_string()),
        track_number: Some(track_num),
        bus_name: Some(String::from("Main")),
        group_name: Some(String::from("Band")),
        region_name: Some(String::from("Chorus")),
        marker_name: Some(String::from("Drop")),
        bar_start: Some(1),
        bar_end: Some(65),
        bpm_millis: Some(124_500),
        sample_rate_hz: Some(48_000),
        bit_depth: Some(24),
        channels: Some(2),
        format: Some(String::from("PCM")),
        extension: Some(ext.to_string()),
        date_ymd: Some(String::from("20270102")),
        time_hms: Some(String::from("165800")),
        index: Some(track_num),
        take: Some(1),
        artist: Some(String::from("Demo Artist")),
        album: Some(String::from("Demo LP")),
        isrc: Some(String::from("USRC17607839")),
        custom,
    }
}

#[test]
fn parse_template_handles_tokens_modifiers_and_escapes() {
    let tpl = "{bus}/{{raw}}_{track_num:03}_{stem:slug}_{bpm}_{custom.client:upper}.{ext:lower}";
    let parsed = match ParsedTemplate::parse(tpl) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "解析合法模板失败：{err}");
            return;
        }
    };
    assert!(parsed.has_subdirectories());
    let refs = parsed.referenced_tokens();
    assert!(refs.contains("bus"));
    assert!(refs.contains("track_num"));
    assert!(refs.contains("stem"));
    assert!(refs.contains("bpm"));
    assert!(refs.contains("custom:client"));
    assert!(refs.contains("ext"));

    let has_pad3 = parsed.segments.iter().any(|s| {
        matches!(
            s,
            super::TemplateSegment::Token {
                modifier: TokenModifier::PadZero(3),
                ..
            }
        )
    });
    assert!(has_pad3);

    let stem = sample_stem("s1", "Lead Vocal", 7, "WAV");
    let cfg = ExportWildcardConfig::default();
    let preview = match preview_template(tpl, &stem, &cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "模板预览失败：{err}");
            return;
        }
    };
    assert_eq!(preview, "Main/{raw}_007_lead-vocal_124.5_ACME STUDIO.wav");
}

#[test]
fn parse_template_rejects_invalid_syntax() {
    assert!(matches!(
        ParsedTemplate::parse("   "),
        Err(StemWildcardError::EmptyTemplate)
    ));
    assert!(matches!(
        ParsedTemplate::parse("{stem"),
        Err(StemWildcardError::UnclosedBrace { .. })
    ));
    assert!(matches!(
        ParsedTemplate::parse("stem}"),
        Err(StemWildcardError::UnexpectedClosingBrace { .. })
    ));
    assert!(matches!(
        ParsedTemplate::parse("{a{b}}"),
        Err(StemWildcardError::NestedBrace { .. })
    ));
    assert!(matches!(
        ParsedTemplate::parse("{}"),
        Err(StemWildcardError::EmptyToken { .. })
    ));
    assert!(matches!(
        ParsedTemplate::parse("{unknown_field}"),
        Err(StemWildcardError::UnknownToken { .. })
    ));
    assert!(matches!(
        ParsedTemplate::parse("{track_num:invalid}"),
        Err(StemWildcardError::InvalidFormatModifier { .. })
    ));
}

#[test]
fn conflict_resolution_numeric_suffix_and_case_insensitive() {
    let mut cfg = ExportWildcardConfig::default();
    cfg.conflict_policy = ConflictPolicy::AppendNumericSuffix {
        separator: String::from("_"),
        pad_width: 2,
        start_index: 2,
    };
    let mut existing = BTreeSet::new();
    existing.insert(String::from("drums.wav"));

    let req = ExportMatrixRequest {
        output_root: String::from("/exports/project"),
        template: String::from("{stem}.{ext}"),
        stems: vec![
            sample_stem("s1", "Drums", 1, "wav"),
            sample_stem("s2", "DRUMS", 2, "WAV"),
            sample_stem("s3", "drums", 3, "wav"),
        ],
        existing_paths: existing,
        config: cfg,
    };

    let plan = match build_export_matrix_plan(&req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "冲突消解计划构建失败：{err}");
            return;
        }
    };
    assert_eq!(plan.entries.len(), 3);
    assert_eq!(plan.entries[0].relative_path, "Drums_02.wav");
    assert_eq!(plan.entries[1].relative_path, "DRUMS_03.wav");
    assert_eq!(plan.entries[2].relative_path, "drums_04.wav");
    assert_eq!(plan.summary.renamed_count, 3);
    assert_eq!(plan.conflicts.len(), 3);
    assert!(
        plan.conflicts
            .iter()
            .all(|c| c.action == ConflictAction::Renamed)
    );
    assert!(plan.summary.fingerprint.starts_with("stem-matrix-v1:"));
}

#[test]
fn conflict_policies_reject_skip_overwrite_stem_id_and_track_num() {
    let base_stems = vec![
        sample_stem("kick-a", "Kick", 1, "wav"),
        sample_stem("kick-b", "Kick", 2, "wav"),
    ];

    let mut reject_cfg = ExportWildcardConfig::default();
    reject_cfg.conflict_policy = ConflictPolicy::Reject;
    let reject_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: base_stems.clone(),
        existing_paths: BTreeSet::new(),
        config: reject_cfg,
    };
    assert!(matches!(
        build_export_matrix_plan(&reject_req),
        Err(StemWildcardError::ConflictUnresolved { .. })
    ));

    let mut skip_cfg = ExportWildcardConfig::default();
    skip_cfg.conflict_policy = ConflictPolicy::KeepExistingSkip;
    let skip_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: base_stems.clone(),
        existing_paths: BTreeSet::new(),
        config: skip_cfg,
    };
    let skip_plan = match build_export_matrix_plan(&skip_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "跳过冲突策略失败：{err}");
            return;
        }
    };
    assert!(!skip_plan.entries[0].skipped);
    assert!(skip_plan.entries[1].skipped);
    assert_eq!(skip_plan.summary.skipped_count, 1);
    assert_eq!(skip_plan.summary.scheduled_count, 1);

    let mut overwrite_cfg = ExportWildcardConfig::default();
    overwrite_cfg.conflict_policy = ConflictPolicy::OverwriteExplicit;
    let overwrite_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: base_stems.clone(),
        existing_paths: BTreeSet::new(),
        config: overwrite_cfg,
    };
    let overwrite_plan = match build_export_matrix_plan(&overwrite_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "显式覆盖策略失败：{err}");
            return;
        }
    };
    assert!(overwrite_plan.entries[1].overwrite_existing);
    assert_eq!(overwrite_plan.summary.overwritten_count, 1);

    let mut id_cfg = ExportWildcardConfig::default();
    id_cfg.conflict_policy = ConflictPolicy::AppendStemId {
        separator: String::from("-"),
    };
    let id_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: base_stems.clone(),
        existing_paths: BTreeSet::new(),
        config: id_cfg,
    };
    let id_plan = match build_export_matrix_plan(&id_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "附加分轨标识策略失败：{err}");
            return;
        }
    };
    assert_eq!(id_plan.entries[1].relative_path, "Kick-kick-b.wav");

    let mut trk_cfg = ExportWildcardConfig::default();
    trk_cfg.conflict_policy = ConflictPolicy::AppendTrackNumber {
        separator: String::from("_T"),
        pad_width: 2,
    };
    let trk_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: base_stems,
        existing_paths: BTreeSet::new(),
        config: trk_cfg,
    };
    let trk_plan = match build_export_matrix_plan(&trk_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "附加轨道编号策略失败：{err}");
            return;
        }
    };
    assert_eq!(trk_plan.entries[1].relative_path, "Kick_T02.wav");
}

#[test]
fn path_safety_blocks_traversal_reserved_names_hidden_and_bad_ext() {
    let cfg = ExportWildcardConfig::default();
    let stem = sample_stem("s1", "Bass", 1, "wav");

    assert!(matches!(
        preview_template("../{stem}.{ext}", &stem, &cfg),
        Err(StemWildcardError::UnsafePath { .. })
    ));
    assert!(matches!(
        preview_template("/{stem}.{ext}", &stem, &cfg),
        Err(StemWildcardError::UnsafePath { .. })
    ));
    assert!(matches!(
        preview_template("C:/{stem}.{ext}", &stem, &cfg),
        Err(StemWildcardError::UnsafePath { .. })
    ));
    assert!(matches!(
        preview_template(".hidden/{stem}.{ext}", &stem, &cfg),
        Err(StemWildcardError::UnsafePath { .. })
    ));
    assert!(matches!(
        preview_template("CON.{ext}", &stem, &cfg),
        Err(StemWildcardError::ReservedDeviceName { .. })
    ));
    assert!(matches!(
        preview_template("NUL.txt.{ext}", &stem, &cfg),
        Err(StemWildcardError::ReservedDeviceName { .. })
    ));

    let bad_ext_stem = sample_stem("s2", "Bass", 2, "exe");
    assert!(matches!(
        preview_template("{stem}.{ext}", &bad_ext_stem, &cfg),
        Err(StemWildcardError::UnsupportedExtension { .. })
    ));

    let mut no_subdir = ExportWildcardConfig::default();
    no_subdir.path_safety.allow_subdirectories = false;
    assert!(matches!(
        preview_template("{bus}/{stem}.{ext}", &stem, &no_subdir),
        Err(StemWildcardError::UnsafePath { .. })
    ));

    let mut depth_cfg = ExportWildcardConfig::default();
    depth_cfg.path_safety.max_subdir_depth = 1;
    assert!(matches!(
        preview_template("a/b/{stem}.{ext}", &stem, &depth_cfg),
        Err(StemWildcardError::UnsafePath { .. })
    ));
}

#[test]
fn sanitization_and_missing_token_policies_work_deterministically() {
    let mut stem = sample_stem("s1", "Snare:Top*Left?  ", 3, "FLAC");
    stem.group_name = None;

    let mut cfg = ExportWildcardConfig::default();
    cfg.sanitization.ascii_only = true;
    cfg.missing_token_policy = MissingTokenPolicy::Error;
    assert!(matches!(
        preview_template("{group}/{stem}.{ext}", &stem, &cfg),
        Err(StemWildcardError::MissingRequiredToken { .. })
    ));

    cfg.missing_token_policy = MissingTokenPolicy::ReplaceWith(String::from("Unassigned"));
    let preview = match preview_template("{group}/{stem}.{ext}", &stem, &cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "缺失占位符替换失败：{err}");
            return;
        }
    };
    assert_eq!(preview, "Unassigned/Snare_Top_Left.flac");

    let mut win_cfg = ExportWildcardConfig::default();
    win_cfg.path_safety.platform = TargetPlatform::Windows;
    win_cfg.path_safety.max_total_path_len = 30;
    win_cfg.path_safety.max_component_len = 30;
    let req = ExportMatrixRequest {
        output_root: String::from("D:\\Stems\\Album"),
        template: String::from("{project}_{stem}.{ext}"),
        stems: vec![sample_stem("s1", "SynthPad", 4, "wav")],
        existing_paths: BTreeSet::new(),
        config: win_cfg,
    };
    assert!(matches!(
        build_export_matrix_plan(&req),
        Err(StemWildcardError::MaxPathLengthExceeded { .. })
    ));
}

#[test]
fn duplicate_stem_id_and_empty_matrix_are_rejected() {
    let cfg = ExportWildcardConfig::default();
    let empty_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: Vec::new(),
        existing_paths: BTreeSet::new(),
        config: cfg.clone(),
    };
    assert!(matches!(
        build_export_matrix_plan(&empty_req),
        Err(StemWildcardError::EmptyMatrix)
    ));

    let dup_req = ExportMatrixRequest {
        output_root: String::from("/out"),
        template: String::from("{stem}.{ext}"),
        stems: vec![
            sample_stem("dup", "A", 1, "wav"),
            sample_stem("dup", "B", 2, "wav"),
        ],
        existing_paths: BTreeSet::new(),
        config: cfg,
    };
    assert!(matches!(
        build_export_matrix_plan(&dup_req),
        Err(StemWildcardError::DuplicateStemId { .. })
    ));
}

#[test]
fn plan_fingerprint_is_deterministic_and_sensitive_to_changes() {
    let cfg = ExportWildcardConfig::default();
    let req_a = ExportMatrixRequest {
        output_root: String::from("/exports"),
        template: String::from("{track_num:02}_{stem}.{ext}"),
        stems: vec![
            sample_stem("s1", "Kick", 1, "wav"),
            sample_stem("s2", "Snare", 2, "wav"),
        ],
        existing_paths: BTreeSet::new(),
        config: cfg.clone(),
    };
    let req_b = ExportMatrixRequest {
        output_root: String::from("/exports"),
        template: String::from("{track_num:02}_{stem}.{ext}"),
        stems: vec![
            sample_stem("s1", "Kick", 1, "wav"),
            sample_stem("s2", "Clap", 2, "wav"),
        ],
        existing_paths: BTreeSet::new(),
        config: cfg,
    };
    let p1 = match build_export_matrix_plan(&req_a) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划 p1 失败：{err}");
            return;
        }
    };
    let p2 = match build_export_matrix_plan(&req_a) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划 p2 失败：{err}");
            return;
        }
    };
    let p3 = match build_export_matrix_plan(&req_b) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划 p3 失败：{err}");
            return;
        }
    };
    assert_eq!(p1.summary.fingerprint, p2.summary.fingerprint);
    assert_ne!(p1.summary.fingerprint, p3.summary.fingerprint);
}
