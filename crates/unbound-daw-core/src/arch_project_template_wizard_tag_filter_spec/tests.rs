use super::{
    DifficultyLevel, FavoriteFilter, PreviewAsset, PreviewAssetKind, PreviewQuery, ProjectDefaults,
    SortOrder, TagDefinition, TagNamespace, TemplateCategory, TemplateFilterQuery, TemplateOrigin,
    TemplateRecord, TemplateWizardError, TemplateWizardIndex, diff_snapshots, normalize_slug,
    normalize_tag_key,
};
use std::collections::{BTreeMap, BTreeSet};

fn base_defaults(sr: u32, bpm_x100: u32, audio: u32, midi: u32, bus: u32) -> ProjectDefaults {
    ProjectDefaults {
        sample_rate_hz: sr,
        bit_depth: 24,
        tempo_bpm_x100: bpm_x100,
        time_sig_num: 4,
        time_sig_den: 4,
        audio_track_count: audio,
        midi_track_count: midi,
        bus_count: bus,
        estimated_memory_mb: 256,
        duration_seconds_hint: 180,
    }
}

fn make_audio_preview(id: &str, dur_ms: u32, bytes: u64, available: bool) -> PreviewAsset {
    PreviewAsset {
        asset_id: id.to_string(),
        kind: PreviewAssetKind::AudioLoop,
        relative_path: format!("previews/{}.wav", id),
        duration_ms: dur_ms,
        byte_size: bytes,
        fnv1a_checksum: 0x1234_5678_9abc_def0,
        peak_bins: Vec::new(),
        available,
    }
}

fn make_waveform_preview(id: &str, bins: Vec<u16>) -> PreviewAsset {
    PreviewAsset {
        asset_id: id.to_string(),
        kind: PreviewAssetKind::WaveformPeaks,
        relative_path: format!("previews/{}.peaks", id),
        duration_ms: 8000,
        byte_size: 4096,
        fnv1a_checksum: 0x0fed_cba9_8765_4321,
        peak_bins: bins,
        available: true,
    }
}

fn make_record(
    id: &str,
    title: &str,
    origin: TemplateOrigin,
    category: TemplateCategory,
    difficulty: DifficultyLevel,
    defaults: ProjectDefaults,
    tags: &[&str],
) -> TemplateRecord {
    let tag_set: BTreeSet<String> = tags.iter().map(|s| (*s).to_string()).collect();
    TemplateRecord {
        template_id: id.to_string(),
        title: title.to_string(),
        subtitle: "标准工程模板".to_string(),
        description: "用于验证多标签过滤与预览索引".to_string(),
        origin,
        category,
        difficulty,
        author: "Unbound Team".to_string(),
        schema_version: 1,
        created_ts_ms: 1_700_000_000_000,
        updated_ts_ms: 1_700_000_010_000,
        defaults,
        tags: tag_set,
        required_plugins: BTreeSet::new(),
        previews: BTreeMap::new(),
        usage_count: 0,
        last_used_ts_ms: 0,
        favorite: false,
        pinned: false,
        read_only: origin == TemplateOrigin::Factory,
        missing_dependencies: BTreeSet::new(),
    }
}

fn build_sample_index() -> Result<TemplateWizardIndex, TemplateWizardError> {
    let mut idx = TemplateWizardIndex::new();

    idx.register_tag(
        TagDefinition::new(TagNamespace::Genre, "electronic", "电子音乐")?.with_alias("edm")?,
    )?;
    idx.register_tag(
        TagDefinition::new(TagNamespace::Genre, "synthwave", "合成器浪潮")?
            .with_parent("genre:electronic")?
            .with_alias("retrowave")?,
    )?;
    idx.register_tag(
        TagDefinition::new(TagNamespace::Genre, "house", "浩室舞曲")?
            .with_parent("genre:electronic")?,
    )?;
    idx.register_tag(TagDefinition::new(
        TagNamespace::Genre,
        "orchestral",
        "管弦乐",
    )?)?;
    idx.register_tag(TagDefinition::new(TagNamespace::Mood, "dark", "暗黑氛围")?)?;
    idx.register_tag(TagDefinition::new(
        TagNamespace::Mood,
        "bright",
        "明亮积极",
    )?)?;
    idx.register_tag(TagDefinition::new(
        TagNamespace::Workflow,
        "mixing",
        "混音工程",
    )?)?;
    idx.register_tag(TagDefinition::new(
        TagNamespace::Workflow,
        "mastering",
        "母带处理",
    )?)?;
    idx.register_tag(TagDefinition::new(
        TagNamespace::Instrumentation,
        "strings",
        "弦乐组",
    )?)?;

    let mut t1 = make_record(
        "tpl.synth.dark",
        "暗黑合成器浪潮",
        TemplateOrigin::Factory,
        TemplateCategory::Electronic,
        DifficultyLevel::Intermediate,
        base_defaults(48_000, 10_800, 6, 8, 4),
        &["retrowave", "mood:dark", "workflow:mixing"],
    );
    t1.pinned = true;
    t1.favorite = true;
    t1.usage_count = 15;
    t1.last_used_ts_ms = 5000;
    t1.previews.insert(
        "loop_a".to_string(),
        make_audio_preview("loop_a", 8000, 512_000, true),
    );
    t1.previews.insert(
        "wave_a".to_string(),
        make_waveform_preview("wave_a", vec![1200, 4800, 9200, 3100]),
    );
    idx.register_template(t1)?;

    let mut t2 = make_record(
        "tpl.house.bright",
        "明亮浩室舞曲",
        TemplateOrigin::User,
        TemplateCategory::Electronic,
        DifficultyLevel::Beginner,
        base_defaults(44_100, 12_600, 4, 6, 2),
        &["genre:house", "mood:bright"],
    );
    t2.usage_count = 30;
    t2.last_used_ts_ms = 9000;
    t2.previews.insert(
        "loop_b".to_string(),
        make_audio_preview("loop_b", 6000, 384_000, true),
    );
    idx.register_template(t2)?;

    let mut t3 = make_record(
        "tpl.orch.epic",
        "史诗管弦配乐",
        TemplateOrigin::Enterprise,
        TemplateCategory::Orchestral,
        DifficultyLevel::Expert,
        base_defaults(96_000, 8_400, 16, 32, 8),
        &["genre:orchestral", "inst:strings", "mood:dark"],
    );
    t3.missing_dependencies
        .insert("vst3.epic_strings".to_string());
    t3.previews.insert(
        "loop_c".to_string(),
        make_audio_preview("loop_c", 12_000, 1_024_000, false),
    );
    idx.register_template(t3)?;

    let mut t4 = make_record(
        "tpl.master.stereo",
        "立体声母带处理",
        TemplateOrigin::User,
        TemplateCategory::Mastering,
        DifficultyLevel::Advanced,
        base_defaults(96_000, 12_000, 2, 0, 2),
        &["workflow:mastering", "workflow:mixing"],
    );
    t4.favorite = true;
    t4.usage_count = 5;
    idx.register_template(t4)?;

    Ok(idx)
}

#[test]
fn test_normalization_and_tag_validation() {
    assert_eq!(normalize_slug("  Synth_Wave  2026! "), "synth-wave-2026");
    assert_eq!(normalize_slug("电子 音乐"), "电子-音乐");
    assert_eq!(
        normalize_tag_key("Genre:Synth_Wave"),
        Ok("genre:synth-wave".to_string())
    );
    assert!(normalize_tag_key("   ").is_err());
    assert!(normalize_tag_key(":abc").is_err());
}

#[test]
fn test_hierarchical_multi_tag_and_boolean_filters() -> Result<(), TemplateWizardError> {
    let idx = build_sample_index()?;

    let mut q = TemplateFilterQuery::default();
    q.required_tags.insert("edm".to_string());
    q.expand_hierarchy = true;
    let res = idx.search(&q)?;
    assert_eq!(res.total_matched, 2);
    assert!(res.resolved_required_tags.contains("genre:electronic"));
    assert_eq!(res.items[0].template_id, "tpl.synth.dark");

    let mut q_excl = TemplateFilterQuery::default();
    q_excl.required_tags.insert("genre:electronic".to_string());
    q_excl.excluded_tags.insert("mood:dark".to_string());
    let res_excl = idx.search(&q_excl)?;
    assert_eq!(res_excl.total_matched, 1);
    assert_eq!(res_excl.items[0].template_id, "tpl.house.bright");

    let mut q_any = TemplateFilterQuery::default();
    q_any.any_tags.insert("workflow:mastering".to_string());
    q_any.any_tags.insert("inst:strings".to_string());
    q_any.hide_missing_dependencies = true;
    let res_any = idx.search(&q_any)?;
    assert_eq!(res_any.total_matched, 1);
    assert_eq!(res_any.items[0].template_id, "tpl.master.stereo");

    let mut q_no_expand = TemplateFilterQuery::default();
    q_no_expand
        .required_tags
        .insert("genre:electronic".to_string());
    q_no_expand.expand_hierarchy = false;
    let res_no_expand = idx.search(&q_no_expand)?;
    assert_eq!(res_no_expand.total_matched, 0);

    Ok(())
}

#[test]
fn test_text_range_favorite_and_sorting() -> Result<(), TemplateWizardError> {
    let idx = build_sample_index()?;

    let mut q_text = TemplateFilterQuery::default();
    q_text.text_query = Some("暗黑 合成器".to_string());
    let res_text = idx.search(&q_text)?;
    assert_eq!(res_text.total_matched, 1);
    assert_eq!(res_text.items[0].template_id, "tpl.synth.dark");
    assert!(res_text.items[0].matched_tokens.contains("暗黑"));

    let mut q_fav = TemplateFilterQuery::default();
    q_fav.favorite_filter = FavoriteFilter::OnlyFavorites;
    q_fav.sort_order = SortOrder::TempoAsc;
    let res_fav = idx.search(&q_fav)?;
    assert_eq!(res_fav.total_matched, 2);
    assert_eq!(res_fav.items[0].template_id, "tpl.synth.dark");
    assert_eq!(res_fav.items[1].template_id, "tpl.master.stereo");
    assert_eq!(res_fav.facets.favorites_count, 2);
    assert_eq!(res_fav.facets.pinned_count, 1);

    let mut q_range = TemplateFilterQuery::default();
    q_range.track_count_range.min = Some(10);
    q_range.track_count_range.max = Some(20);
    q_range.sort_order = SortOrder::MostUsed;
    let res_range = idx.search(&q_range)?;
    assert_eq!(res_range.total_matched, 2);
    assert_eq!(res_range.items[0].template_id, "tpl.house.bright");
    assert_eq!(res_range.items[1].template_id, "tpl.synth.dark");

    let mut q_bad_range = TemplateFilterQuery::default();
    q_bad_range.tempo_bpm_x100_range.min = Some(14_000);
    q_bad_range.tempo_bpm_x100_range.max = Some(10_000);
    assert!(matches!(
        idx.search(&q_bad_range),
        Err(TemplateWizardError::InvalidFilterRange(_))
    ));

    let mut q_bad_page = TemplateFilterQuery::default();
    q_bad_page.limit = 0;
    assert!(matches!(
        idx.search(&q_bad_page),
        Err(TemplateWizardError::InvalidPagination(_))
    ));

    Ok(())
}

#[test]
fn test_preview_index_and_validation() -> Result<(), TemplateWizardError> {
    let mut idx = build_sample_index()?;

    let mut q_preview = PreviewQuery::default();
    q_preview.kind = Some(PreviewAssetKind::AudioLoop);
    q_preview.only_available = true;
    let available = idx.query_previews(&q_preview);
    assert_eq!(available.len(), 2);

    q_preview.only_available = false;
    let all_audio = idx.query_previews(&q_preview);
    assert_eq!(all_audio.len(), 3);

    let summary = idx.preview_summary();
    assert_eq!(summary.templates_with_preview, 3);
    assert_eq!(summary.total_assets, 4);
    assert_eq!(summary.available_assets, 3);
    assert_eq!(summary.unavailable_assets, 1);

    let bad_path = PreviewAsset {
        asset_id: "bad".to_string(),
        kind: PreviewAssetKind::ThumbnailImage,
        relative_path: "../secret.png".to_string(),
        duration_ms: 0,
        byte_size: 1024,
        fnv1a_checksum: 1,
        peak_bins: Vec::new(),
        available: true,
    };
    assert!(matches!(
        idx.attach_preview("tpl.master.stereo", bad_path),
        Err(TemplateWizardError::InvalidPreviewAsset(_))
    ));

    idx.set_preview_availability("tpl.orch.epic", "loop_c", true)?;
    let summary_after = idx.preview_summary();
    assert_eq!(summary_after.unavailable_assets, 0);
    assert_ne!(summary.fingerprint, summary_after.fingerprint);

    let mut q_need_wave = TemplateFilterQuery::default();
    q_need_wave.require_preview_kind = Some(PreviewAssetKind::WaveformPeaks);
    let wave_res = idx.search(&q_need_wave)?;
    assert_eq!(wave_res.total_matched, 1);
    assert_eq!(wave_res.items[0].template_id, "tpl.synth.dark");

    idx.remove_preview("tpl.synth.dark", "wave_a")?;
    let wave_after = idx.search(&q_need_wave)?;
    assert_eq!(wave_after.total_matched, 0);

    Ok(())
}

#[test]
fn test_deprecation_redirect_and_readonly_protection() -> Result<(), TemplateWizardError> {
    let mut idx = build_sample_index()?;

    assert!(matches!(
        idx.remove_template("tpl.synth.dark", false),
        Err(TemplateWizardError::ReadOnlyTemplate(_))
    ));

    idx.register_tag(TagDefinition::new(
        TagNamespace::Genre,
        "old-edm",
        "旧版电子",
    )?)?;
    idx.deprecate_tag("genre:old-edm", Some("genre:electronic"))?;
    assert_eq!(
        idx.resolve_canonical_tag("genre:old-edm")?,
        "genre:electronic"
    );

    let suggestions = idx.suggest_tags("synth", 5);
    assert!(suggestions.contains(&"genre:synthwave".to_string()));
    assert!(!suggestions.contains(&"genre:old-edm".to_string()));

    let err = idx.remove_template("tpl.synth.dark", false);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("只读"));
    }

    Ok(())
}

#[test]
fn test_related_templates_snapshot_diff_and_audit() -> Result<(), TemplateWizardError> {
    let mut idx = build_sample_index()?;

    let related = idx.list_related_templates("tpl.synth.dark", 3)?;
    assert!(!related.is_empty());
    assert_eq!(related[0].0, "tpl.master.stereo");

    let snap_before = idx.snapshot();
    idx.set_favorite("tpl.house.bright", true)?;
    idx.record_usage("tpl.house.bright", 99_999)?;
    let snap_after = idx.snapshot();
    let diff = diff_snapshots(&snap_before, &snap_after);
    assert!(!diff.is_empty());
    assert!(diff.modified_templates.contains("tpl.house.bright"));

    let restored = TemplateWizardIndex::restore_from_snapshot(&snap_before)?;
    assert_eq!(restored.template_count(), 4);
    assert_eq!(restored.snapshot().checksum, snap_before.checksum);

    let mut tampered = snap_after;
    tampered.checksum ^= 0x55;
    assert!(matches!(
        TemplateWizardIndex::restore_from_snapshot(&tampered),
        Err(TemplateWizardError::SnapshotChecksumMismatch { .. })
    ));

    let audit = restored.audit();
    assert_eq!(audit.dangling_tag_refs.len(), 0);
    assert_eq!(audit.index_mismatches.len(), 0);
    assert!(audit.render_summary_zh().contains("模板向导索引审计"));

    let mut rebuilt = restored;
    rebuilt.rebuild_indexes();
    assert_eq!(rebuilt.audit().index_mismatches.len(), 0);

    Ok(())
}
