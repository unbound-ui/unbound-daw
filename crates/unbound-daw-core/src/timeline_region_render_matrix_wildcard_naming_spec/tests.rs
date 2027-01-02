use super::{
    AudioContainerFormat, BatchPhase, BitDepthKind, CaseTransformPolicy, ChannelLayoutKind,
    ConflictResolutionPolicy, MatrixSelectionMode, MatrixUndoStack, PathSeparatorPolicy, RegionId,
    RenderBatchExecutor, RenderBatchId, RenderExportContext, RenderFormatPreset, RenderJobId,
    RenderJobStatus, RenderMatrixError, RenderMatrixState, RenderPresetCatalog, RenderSourceId,
    RenderSourceKind, RenderSourceRecord, SampleRateHz, TailPolicy, TimelineRegionRecord,
    WildcardTemplate, WildcardTokenKind, build_render_batch_plan, estimate_audio_bytes,
    estimate_region_duration_ms, preview_wildcard_expansion, sanitize_filename_segment,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_region(
    id: u64,
    index: u32,
    name: &str,
    start_tick: u64,
    end_tick: u64,
) -> TimelineRegionRecord {
    TimelineRegionRecord {
        id: RegionId(id),
        index,
        name: name.to_string(),
        start_tick,
        end_tick,
        start_bar: index * 4 + 1,
        tempo_bpm_x100: 12000,
        time_sig_num: 4,
        time_sig_den: 4,
        tags: BTreeSet::new(),
        locked: false,
        enabled: true,
    }
}

fn sample_source(
    id: u64,
    track_number: u32,
    name: &str,
    kind: RenderSourceKind,
) -> RenderSourceRecord {
    RenderSourceRecord {
        id: RenderSourceId(id),
        track_number,
        name: name.to_string(),
        kind,
        parent_folder: "Stems".to_string(),
        channel_layout: ChannelLayoutKind::Stereo,
        muted: false,
        archived: false,
        tags: BTreeSet::new(),
    }
}

fn sample_context() -> RenderExportContext {
    let mut custom_tags = BTreeMap::new();
    custom_tags.insert("client".to_string(), "AcmeMedia".to_string());
    custom_tags.insert("version".to_string(), "v2".to_string());
    RenderExportContext {
        project_name: "MidnightSession".to_string(),
        output_root: "/exports/midnight".to_string(),
        date_iso: "2027-01-02".to_string(),
        year: "2027".to_string(),
        month: "01".to_string(),
        day: "02".to_string(),
        ppq: 480,
        custom_tags,
    }
}

fn setup_matrix() -> RenderMatrixState {
    let mut m = RenderMatrixState::new();
    let mut r1 = sample_region(1, 1, "Intro", 0, 7680);
    r1.tags.insert("delivery".to_string());
    let mut r2 = sample_region(2, 2, "Chorus", 7680, 23040);
    r2.tags.insert("delivery".to_string());
    r2.tags.insert("single".to_string());
    let mut r3 = sample_region(3, 3, "Outro", 23040, 30720);
    r3.locked = true;
    assert!(m.register_region(r1).is_ok());
    assert!(m.register_region(r2).is_ok());
    assert!(m.register_region(r3).is_ok());

    let mut s1 = sample_source(10, 1, "Master Mix", RenderSourceKind::MasterMix);
    s1.parent_folder = String::new();
    s1.tags.insert("final".to_string());
    let mut s2 = sample_source(20, 2, "Drums Bus", RenderSourceKind::BusStem);
    s2.tags.insert("stem".to_string());
    let mut s3 = sample_source(30, 3, "Lead Vocal", RenderSourceKind::TrackStem);
    s3.tags.insert("stem".to_string());
    let mut s4 = sample_source(40, 4, "Guide Click", RenderSourceKind::TrackStem);
    s4.muted = true;
    assert!(m.register_source(s1).is_ok());
    assert!(m.register_source(s2).is_ok());
    assert!(m.register_source(s3).is_ok());
    assert!(m.register_source(s4).is_ok());
    m
}

#[test]
fn region_and_source_validation_errors_are_chinese() {
    let mut bad_region = sample_region(1, 1, "   ", 0, 100);
    assert_eq!(
        bad_region.validate(),
        Err(RenderMatrixError::EmptyName {
            target: "区域".to_string()
        })
    );
    bad_region.name = "Verse".to_string();
    bad_region.start_tick = 500;
    bad_region.end_tick = 500;
    assert!(matches!(
        bad_region.validate(),
        Err(RenderMatrixError::InvalidRegionRange { .. })
    ));
    bad_region.end_tick = 1000;
    bad_region.tempo_bpm_x100 = 0;
    assert!(matches!(
        bad_region.validate(),
        Err(RenderMatrixError::InvalidTempo { .. })
    ));
    bad_region.tempo_bpm_x100 = 12000;
    bad_region.time_sig_den = 3;
    assert!(matches!(
        bad_region.validate(),
        Err(RenderMatrixError::InvalidTimeSignature { .. })
    ));
    bad_region.time_sig_den = 4;
    for i in 0..33 {
        bad_region.tags.insert(format!("t{}", i));
    }
    assert!(matches!(
        bad_region.validate(),
        Err(RenderMatrixError::CustomTagLimitExceeded { .. })
    ));

    let bad_src = sample_source(1, 1, "", RenderSourceKind::TrackStem);
    let err_text = bad_src
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err_text.contains("渲染源"));
}

#[test]
fn matrix_selection_bulk_operations_respect_locked_regions() {
    let mut m = setup_matrix();
    assert!(m.set_cell(RegionId(3), RenderSourceId(10), true).is_err());
    assert_eq!(
        m.select_row_region(RegionId(3), MatrixSelectionMode::Include),
        Err(RenderMatrixError::RegionLocked {
            region_id: RegionId(3)
        })
    );

    let added = m.select_row_region(RegionId(1), MatrixSelectionMode::Include);
    assert_eq!(added, Ok(4));
    assert_eq!(m.row_selection_count(RegionId(1)), 4);

    let toggled = m.apply_cell_mode(RegionId(1), RenderSourceId(10), MatrixSelectionMode::Toggle);
    assert_eq!(toggled, Ok(false));
    assert_eq!(m.row_selection_count(RegionId(1)), 3);

    let col_changed = m.select_column_source(RenderSourceId(20), MatrixSelectionMode::Include);
    assert_eq!(col_changed, Ok(1));
    assert_eq!(m.column_selection_count(RenderSourceId(20)), 2);

    let cleared = m.clear_all();
    assert_eq!(cleared, 4);
    assert_eq!(m.selected_cell_count(), 0);

    let selected_all = m.select_all();
    assert_eq!(selected_all, 8);
    let inverted = m.invert_selection();
    assert_eq!(inverted, 8);
    assert_eq!(m.selected_cell_count(), 0);

    assert_eq!(
        m.select_by_source_kind(RenderSourceKind::BusStem, MatrixSelectionMode::Include),
        2
    );
    assert_eq!(
        m.select_by_region_tag("single", MatrixSelectionMode::Include),
        3
    );
    assert_eq!(
        m.select_by_source_tag("final", MatrixSelectionMode::Include),
        1
    );
    assert_eq!(
        m.select_by_time_range(0, 1000, MatrixSelectionMode::Include),
        2
    );

    let summary = m.matrix_summary();
    assert_eq!(summary.region_count, 3);
    assert_eq!(summary.source_count, 4);
    assert_eq!(summary.locked_region_count, 1);
    assert_eq!(summary.muted_source_count, 1);
    assert_eq!(summary.archived_source_count, 0);
}

#[test]
fn matrix_remove_region_and_source_clean_cells() {
    let mut m = setup_matrix();
    assert!(m.set_cell(RegionId(1), RenderSourceId(10), true).is_ok());
    assert!(m.set_cell(RegionId(2), RenderSourceId(10), true).is_ok());
    assert_eq!(m.selected_cell_count(), 2);

    assert!(m.remove_region(RegionId(1)).is_ok());
    assert_eq!(m.selected_cell_count(), 1);
    assert!(m.region(RegionId(1)).is_none());
    assert!(m.remove_region(RegionId(999)).is_err());

    assert!(m.remove_source(RenderSourceId(10)).is_ok());
    assert_eq!(m.selected_cell_count(), 0);
    assert!(m.source(RenderSourceId(10)).is_none());
    assert!(m.remove_source(RenderSourceId(999)).is_err());
}

#[test]
fn matrix_undo_redo_restores_selection_snapshots() {
    let mut m = setup_matrix();
    let mut stack = MatrixUndoStack::default();
    assert_eq!(
        stack.undo(m.snapshot_selection()),
        Err(RenderMatrixError::NothingToUndo)
    );
    assert_eq!(
        stack.redo(m.snapshot_selection()),
        Err(RenderMatrixError::NothingToRedo)
    );

    stack.push_before_change(m.snapshot_selection());
    assert_eq!(m.select_all(), 8);
    assert_eq!(m.selected_cell_count(), 8);

    stack.push_before_change(m.snapshot_selection());
    assert_eq!(m.clear_all(), 8);
    assert_eq!(m.selected_cell_count(), 0);
    assert_eq!(stack.undo_depth(), 2);
    assert_eq!(stack.redo_depth(), 0);

    let prev = stack.undo(m.snapshot_selection());
    assert!(prev.is_ok());
    if let Ok(snap) = prev {
        m.restore_selection(snap);
    }
    assert_eq!(m.selected_cell_count(), 8);
    assert_eq!(stack.redo_depth(), 1);

    let next = stack.redo(m.snapshot_selection());
    assert!(next.is_ok());
    if let Ok(snap) = next {
        m.restore_selection(snap);
    }
    assert_eq!(m.selected_cell_count(), 0);

    stack.clear();
    assert_eq!(stack.undo_depth(), 0);
    assert_eq!(stack.redo_depth(), 0);
}

#[test]
fn wildcard_template_parsing_and_validation_rules() {
    let tpl = WildcardTemplate::parse(
        "$project/${parent|Root}/$regionnumber:03_$region_$track_${tag:client}_$$1",
    );
    assert!(tpl.is_ok());
    if let Ok(parsed) = tpl {
        let tokens = parsed.referenced_tokens();
        assert_eq!(tokens.len(), 6);
        assert_eq!(tokens[0], WildcardTokenKind::ProjectName);
        assert_eq!(tokens[1], WildcardTokenKind::ParentFolder);
        assert_eq!(
            tokens[5],
            WildcardTokenKind::CustomTag("client".to_string())
        );
    }

    assert_eq!(
        WildcardTemplate::parse("   "),
        Err(RenderMatrixError::TemplateEmpty)
    );
    assert!(matches!(
        WildcardTemplate::parse("../escape/$region"),
        Err(RenderMatrixError::TemplatePathTraversal { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("/abs/$region"),
        Err(RenderMatrixError::TemplateAbsolutePath { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("C:\\abs\\$region"),
        Err(RenderMatrixError::TemplateAbsolutePath { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("$region_${unclosed"),
        Err(RenderMatrixError::TemplateUnclosedToken { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("$bogus_var"),
        Err(RenderMatrixError::TemplateUnknownToken { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("${regionnumber:99}"),
        Err(RenderMatrixError::TemplateInvalidWidth { .. })
    ));
    assert!(matches!(
        WildcardTemplate::parse("$"),
        Err(RenderMatrixError::TemplateUnclosedToken { .. })
    ));

    let too_long = "a".repeat(300);
    assert!(matches!(
        WildcardTemplate::parse(&too_long),
        Err(RenderMatrixError::TemplateTooLong { .. })
    ));
}

#[test]
fn filename_sanitization_handles_illegal_chars_and_reserved_names() {
    let (clean, changed) = sanitize_filename_segment(
        "Kick:In/Out?*<>|",
        Some('_'),
        CaseTransformPolicy::Lowercase,
    );
    assert!(changed);
    assert_eq!(clean, "kick_in_out_____");

    let (reserved, res_changed) =
        sanitize_filename_segment("COM1", None, CaseTransformPolicy::Preserve);
    assert!(res_changed);
    assert_eq!(reserved, "_COM1");

    let (empty, empty_changed) =
        sanitize_filename_segment("   ...  ", None, CaseTransformPolicy::TitleCase);
    assert!(empty_changed);
    assert_eq!(empty, "Untitled");

    let (title, title_changed) =
        sanitize_filename_segment("my_song track-01", None, CaseTransformPolicy::TitleCase);
    assert!(!title_changed);
    assert_eq!(title, "My_Song Track-01");

    let (upper, _) =
        sanitize_filename_segment("Chorus Mix", Some('-'), CaseTransformPolicy::Uppercase);
    assert_eq!(upper, "CHORUS-MIX");
}

#[test]
fn wildcard_preview_expands_tokens_fallback_and_truncation() {
    let catalog = RenderPresetCatalog::default();
    let preset = catalog.get("master-wav-24-48");
    assert!(preset.is_ok());
    let Ok(preset) = preset else { return };

    let ctx = sample_context();
    let region = sample_region(1, 7, "Bridge Final", 0, 15360);
    let mut source = sample_source(2, 4, "Synth Lead", RenderSourceKind::TrackStem);
    source.parent_folder = String::new();

    let tpl = WildcardTemplate::parse("${parent|Uncategorized}/$regionnumber:03_$region_$tracknumber:02_$track_$samplerate_$bitdepth_$channels_$tempo_$timesig_$date_${tag:client}")
        .and_then(|t| t.with_options(CaseTransformPolicy::Preserve, Some('_'), 160, true, PathSeparatorPolicy::ForwardSlash));
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else { return };

    let report = preview_wildcard_expansion(&tpl, &region, &source, preset, &ctx, None);
    assert!(report.was_sanitized);
    assert!(!report.was_truncated);
    assert_eq!(report.subfolder_depth, 1);
    assert!(report.relative_path.starts_with("Uncategorized/007_Bridge_Final_04_Synth_Lead_48000_24bit_stereo_120_4-4_2027-01-02_AcmeMedia.wav"));

    let short_tpl = WildcardTemplate::parse(
        "$project_$region_$track_$date_$year_$month_$day_$lengthsec_$startbar",
    )
    .and_then(|t| {
        t.with_options(
            CaseTransformPolicy::Preserve,
            Some('_'),
            16,
            false,
            PathSeparatorPolicy::PlatformSafe,
        )
    });
    assert!(short_tpl.is_ok());
    let Ok(short_tpl) = short_tpl else { return };
    let truncated_report =
        preview_wildcard_expansion(&short_tpl, &region, &source, preset, &ctx, None);
    assert!(truncated_report.was_truncated);
    assert_eq!(truncated_report.subfolder_depth, 0);
}

#[test]
fn duration_and_audio_byte_estimation_are_deterministic() {
    let region = sample_region(1, 1, "Exact4Bars", 0, 7680);
    let dur_ms = estimate_region_duration_ms(&region, 480);
    assert_eq!(dur_ms, 8000);

    let catalog = RenderPresetCatalog::default();
    let Ok(wav_preset) = catalog.get("master-wav-24-48") else {
        return;
    };
    let Ok(flac_preset) = catalog.get("lossless-flac-24-48") else {
        return;
    };
    let Ok(mp3_preset) = catalog.get("preview-mp3-44") else {
        return;
    };

    let wav_bytes = estimate_audio_bytes(dur_ms, 0, wav_preset, ChannelLayoutKind::Stereo);
    assert_eq!(wav_bytes, Ok(8 * 48000 * 3 * 2 + 44));

    let flac_bytes = estimate_audio_bytes(dur_ms, 0, flac_preset, ChannelLayoutKind::Stereo);
    let mp3_bytes = estimate_audio_bytes(dur_ms, 0, mp3_preset, ChannelLayoutKind::Stereo);
    assert!(flac_bytes.is_ok() && mp3_bytes.is_ok());
    if let (Ok(w), Ok(f), Ok(m)) = (wav_bytes, flac_bytes, mp3_bytes) {
        assert!(f < w);
        assert!(m < f);
    }

    let overflow_res =
        estimate_audio_bytes(u64::MAX, 1000, wav_preset, ChannelLayoutKind::Surround71);
    assert!(matches!(
        overflow_res,
        Err(RenderMatrixError::ArithmeticOverflow { .. })
    ));
}

#[test]
fn batch_plan_filters_muted_and_resolves_collisions_across_policies() {
    let mut m = setup_matrix();
    assert!(m.set_cell(RegionId(1), RenderSourceId(10), true).is_ok());
    assert!(m.set_cell(RegionId(1), RenderSourceId(20), true).is_ok());
    assert!(m.set_cell(RegionId(1), RenderSourceId(40), true).is_ok());
    assert!(
        m.set_cell_preset_override(
            RegionId(1),
            RenderSourceId(20),
            Some("lossless-flac-24-48".to_string())
        )
        .is_ok()
    );
    assert!(
        m.set_cell_custom_suffix(RegionId(1), RenderSourceId(20), Some("alt".to_string()))
            .is_ok()
    );

    let catalog = RenderPresetCatalog::default();
    let ctx = sample_context();
    let Ok(distinct_tpl) = WildcardTemplate::parse("$region_$track") else {
        return;
    };

    let plan = build_render_batch_plan(
        RenderBatchId(100),
        &m,
        &distinct_tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::AutoIncrement,
        true,
    );
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.jobs.len(), 2);
    assert_eq!(plan.skipped_cells.len(), 1);
    assert_eq!(plan.jobs[1].container, AudioContainerFormat::Flac);
    assert!(plan.jobs[1].relative_path.ends_with("_alt.flac"));
    assert_eq!(plan.manifest_digest_hex().len(), 16);
    assert!(plan.summary_zh().contains("可执行任务"));

    assert!(
        m.set_cell_preset_override(RegionId(1), RenderSourceId(20), None)
            .is_ok()
    );
    assert!(
        m.set_cell_custom_suffix(RegionId(1), RenderSourceId(20), None)
            .is_ok()
    );
    let Ok(collide_tpl) = WildcardTemplate::parse("$region") else {
        return;
    };
    let reject_res = build_render_batch_plan(
        RenderBatchId(101),
        &m,
        &collide_tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::Reject,
        true,
    );
    assert!(matches!(
        reject_res,
        Err(RenderMatrixError::PathCollisionRejected { count: 2, .. })
    ));

    let inc_plan = build_render_batch_plan(
        RenderBatchId(102),
        &m,
        &collide_tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::AutoIncrement,
        true,
    );
    assert!(inc_plan.is_ok());
    if let Ok(p) = inc_plan {
        assert_eq!(p.collisions.len(), 1);
        assert_eq!(p.jobs.len(), 2);
        assert_eq!(p.jobs[0].relative_path, "Intro.wav");
        assert_eq!(p.jobs[1].relative_path, "Intro_001.wav");
        assert_eq!(p.jobs[1].collision_index, 1);
    }

    let skip_plan = build_render_batch_plan(
        RenderBatchId(103),
        &m,
        &collide_tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::SkipDuplicate,
        true,
    );
    assert!(skip_plan.is_ok());
    if let Ok(p) = skip_plan {
        assert_eq!(p.jobs.len(), 1);
        assert_eq!(p.skipped_cells.len(), 2);
    }

    let overwrite_plan = build_render_batch_plan(
        RenderBatchId(104),
        &m,
        &collide_tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::OverwriteExisting,
        true,
    );
    assert!(overwrite_plan.is_ok());
    if let Ok(p) = overwrite_plan {
        assert_eq!(p.jobs.len(), 2);
        assert!(!p.jobs[1].warnings_zh.is_empty());
    }
}

#[test]
fn batch_executor_lifecycle_retry_and_cancel() {
    let mut m = setup_matrix();
    assert!(m.set_cell(RegionId(1), RenderSourceId(10), true).is_ok());
    assert!(m.set_cell(RegionId(2), RenderSourceId(10), true).is_ok());
    assert!(m.set_cell(RegionId(2), RenderSourceId(20), true).is_ok());

    let catalog = RenderPresetCatalog::default();
    let ctx = sample_context();
    let Ok(tpl) = WildcardTemplate::parse("$region_$track") else {
        return;
    };
    let Ok(plan) = build_render_batch_plan(
        RenderBatchId(7),
        &m,
        &tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::AutoIncrement,
        true,
    ) else {
        return;
    };

    let mut exec = RenderBatchExecutor::new(plan);
    assert_eq!(exec.phase(), BatchPhase::Planned);
    assert_eq!(exec.progress_percent_x100(), 0);
    assert!(exec.mark_job_completed(RenderJobId(1), 100, 10).is_err());

    assert!(exec.start_batch().is_ok());
    assert_eq!(exec.phase(), BatchPhase::Exporting);
    assert!(exec.mark_job_completed(RenderJobId(1), 2048, 120).is_ok());
    assert!(
        exec.mark_job_failed(RenderJobId(2), "磁盘写入受限".to_string(), 55)
            .is_ok()
    );
    assert!(
        exec.mark_job_skipped(RenderJobId(3), "输出已存在".to_string())
            .is_ok()
    );

    assert_eq!(exec.phase(), BatchPhase::CompletedWithErrors);
    assert_eq!(exec.completed_count(), 1);
    assert_eq!(exec.failed_count(), 1);
    assert_eq!(exec.skipped_count(), 1);
    assert_eq!(exec.cancelled_count(), 0);
    assert_eq!(exec.progress_percent_x100(), 10_000);
    assert_eq!(
        exec.job_progress(RenderJobId(2)).map(|p| p.status),
        Some(RenderJobStatus::Failed)
    );

    assert_eq!(exec.retry_failed_jobs(), Ok(1));
    assert_eq!(exec.phase(), BatchPhase::Exporting);
    assert!(exec.mark_job_completed(RenderJobId(2), 4096, 150).is_ok());
    assert_eq!(exec.phase(), BatchPhase::Completed);
    assert!(exec.export_report_zh().contains("全部完成"));

    let Ok(plan2) = build_render_batch_plan(
        RenderBatchId(8),
        &m,
        &tpl,
        &catalog,
        "master-wav-24-48",
        &ctx,
        ConflictResolutionPolicy::AutoIncrement,
        true,
    ) else {
        return;
    };
    let mut exec2 = RenderBatchExecutor::new(plan2);
    assert!(exec2.start_batch().is_ok());
    assert!(exec2.mark_job_completed(RenderJobId(1), 512, 10).is_ok());
    assert_eq!(exec2.cancel_remaining(), Ok(2));
    assert_eq!(exec2.phase(), BatchPhase::Cancelled);
    assert_eq!(exec2.cancelled_count(), 2);
}

#[test]
fn preset_catalog_and_enum_labels_coverage() {
    let mut catalog = RenderPresetCatalog::default();
    assert_eq!(catalog.len(), 5);
    assert!(!catalog.is_empty());
    assert_eq!(catalog.list().len(), 5);
    assert!(matches!(
        catalog.get("non-existent"),
        Err(RenderMatrixError::PresetNotFound { .. })
    ));

    let custom = RenderFormatPreset {
        id: "custom-aiff-88".to_string(),
        label_zh: "自定义 AIFF".to_string(),
        container: AudioContainerFormat::Aiff,
        sample_rate: SampleRateHz::Hz88200,
        bit_depth: BitDepthKind::Float64,
        tail_policy: TailPolicy::None,
        normalize_lufs_x10: None,
        true_peak_ceiling_x10: None,
        dither_enabled: false,
        embed_bwf_metadata: false,
    };
    assert!(catalog.insert_preset(custom.clone()).is_ok());
    assert_eq!(
        catalog.insert_preset(custom),
        Err(RenderMatrixError::DuplicatePresetId {
            preset_id: "custom-aiff-88".to_string()
        })
    );

    assert!(AudioContainerFormat::Wav.is_lossless());
    assert!(!AudioContainerFormat::Mp3.is_lossless());
    assert!(!AudioContainerFormat::Ogg.label_zh().is_empty());
    assert_eq!(SampleRateHz::Hz192000.as_u32(), 192000);
    assert!(!SampleRateHz::Hz96000.label_zh().is_empty());
    assert_eq!(BitDepthKind::Int16.bytes_per_sample(), 2);
    assert_eq!(ChannelLayoutKind::Surround51.channel_count(), 6);
    assert!(!TailPolicy::FixedMs(100).label_zh().is_empty());
    assert!(!ConflictResolutionPolicy::Reject.label_zh().is_empty());
    assert!(!CaseTransformPolicy::Lowercase.label_zh().is_empty());
    assert!(!RenderSourceKind::VcaGroup.label_zh().is_empty());
    assert!(!WildcardTokenKind::RegionName.label_zh().is_empty());
    assert!(!BatchPhase::Draft.label_zh().is_empty());
}
