use super::*;

fn setup_workspace() -> SpecResult<VisibilityWorkspace> {
    let mut ws = VisibilityWorkspace::with_defaults()?;
    ws.tags.register(TrackTag::new(
        TagId(1),
        "Drums Root",
        "鼓组总类",
        Some(ColorSwatchId(1)),
        None,
    )?)?;
    ws.tags.register(TrackTag::new(
        TagId(2),
        "kick_drum",
        "底鼓",
        Some(ColorSwatchId(1)),
        Some(TagId(1)),
    )?)?;
    ws.tags.register(TrackTag::new(
        TagId(3),
        "lead vocal",
        "主唱人声",
        Some(ColorSwatchId(7)),
        None,
    )?)?;
    ws.tags.register(TrackTag::new(
        TagId(4),
        "unused_tag",
        "闲置标签",
        None,
        None,
    )?)?;

    let mut folder = TrackMeta::new(TrackId(1), "鼓组文件夹", TrackKind::Folder, 0)?;
    folder.color_swatch_id = Some(ColorSwatchId(1));

    let mut kick = TrackMeta::new(TrackId(2), "Kick In", TrackKind::Audio, 1)?;
    kick.role = TrackRole::Rhythm;
    kick.color_swatch_id = Some(ColorSwatchId(1));
    kick.parent_track_id = Some(TrackId(1));
    kick.folder_id = Some(FolderGroupId(10));
    kick.tag_ids.insert(TagId(2));
    kick.peak_db_hundredths = -320;
    kick.has_clips = true;
    kick.has_sends = true;

    let mut vocal = TrackMeta::new(TrackId(3), "Lead Vocal", TrackKind::Audio, 2)?;
    vocal.role = TrackRole::Lead;
    vocal.color_swatch_id = Some(ColorSwatchId(7));
    vocal.tag_ids.insert(TagId(3));
    vocal.has_automation = true;
    vocal.peak_db_hundredths = -450;

    let mut synth = TrackMeta::new(TrackId(4), "Pad Synth", TrackKind::Instrument, 3)?;
    synth.role = TrackRole::Pad;
    synth.color_swatch_id = Some(ColorSwatchId(6));
    synth.note_count = 128;
    synth.pinned = true;

    let mut reverb = TrackMeta::new(TrackId(5), "Plate Reverb", TrackKind::Aux, 4)?;
    reverb.role = TrackRole::Fx;
    reverb.color_swatch_id = Some(ColorSwatchId(15));

    let mut drum_bus = TrackMeta::new(TrackId(6), "Drum Bus", TrackKind::Bus, 5)?;
    drum_bus.color_swatch_id = Some(ColorSwatchId(12));

    let mut vca = TrackMeta::new(TrackId(7), "Drum VCA", TrackKind::Vca, 6)?;
    vca.color_swatch_id = Some(ColorSwatchId(12));

    let mut archived = TrackMeta::new(TrackId(8), "Old Demo", TrackKind::Audio, 7)?;
    archived.lifecycle = TrackLifecycleState::Archived;
    archived.color_swatch_id = Some(ColorSwatchId(16));

    let mut master = TrackMeta::new(TrackId(99), "Master Out", TrackKind::Master, 99)?;
    master.color_swatch_id = Some(ColorSwatchId(13));
    master.channel_width = 2;

    for t in [
        folder, kick, vocal, synth, reverb, drum_bus, vca, archived, master,
    ] {
        ws.catalog.insert(t)?;
    }

    let mut kick_link = MixerChannelLink::new(MixerChannelId(101), TrackId(2));
    kick_link.companion_bus_id = Some(TrackId(6));
    kick_link.vca_master_id = Some(TrackId(7));
    kick_link.send_target_ids.insert(TrackId(5));
    ws.link_mixer_channel(kick_link)?;

    Ok(ws)
}

#[test]
fn color_hex_and_wcag_contrast_work() -> SpecResult<()> {
    let c = RgbColor::from_hex("#dc4848")?;
    assert_eq!(c.to_hex(), "#DC4848");
    assert_eq!(RgbColor::from_hex("4884E8")?.to_hex(), "#4884E8");
    assert!(RgbColor::from_hex("#12345").is_err());
    assert!(RgbColor::from_hex("#ZZZZZZ").is_err());
    let white = RgbColor::new(255, 255, 255);
    assert!(white.contrast_on_dark() > 12.0);
    assert!(RgbColor::new(128, 128, 128).classify_category() == ColorCategory::Neutral);
    Ok(())
}

#[test]
fn palette_presets_and_nearest_match() -> SpecResult<()> {
    let mut pal = ColorPaletteRegistry::with_studio_presets()?;
    assert_eq!(pal.len(), 16);
    let nearest = pal.nearest_swatch(RgbColor::new(222, 70, 74));
    assert_eq!(nearest.map(|s| s.id), Some(ColorSwatchId(1)));
    assert!(
        pal.register(ColorSwatch::new(
            ColorSwatchId(1),
            "重复",
            RgbColor::new(1, 2, 3),
            ColorCategory::Neutral,
            None
        )?)
        .is_err()
    );
    assert!(!pal.by_category(ColorCategory::Cool).is_empty());
    Ok(())
}

#[test]
fn tag_slug_normalization_and_hierarchy() -> SpecResult<()> {
    assert_eq!(normalize_tag_slug("  Lead  Vocal  ")?, "lead-vocal");
    assert!(normalize_tag_slug("!!!").is_err());

    let mut reg = TagRegistry::new();
    reg.register(TrackTag::new(TagId(1), "root", "根", None, None)?)?;
    reg.register(TrackTag::new(
        TagId(2),
        "child",
        "子",
        None,
        Some(TagId(1)),
    )?)?;
    reg.register(TrackTag::new(
        TagId(3),
        "grand",
        "孙",
        None,
        Some(TagId(2)),
    )?)?;
    assert_eq!(
        reg.expand_subtree(TagId(1)),
        BTreeSet::from([TagId(1), TagId(2), TagId(3)])
    );
    assert_eq!(reg.ancestors(TagId(3)), vec![TagId(2), TagId(1)]);
    assert!(reg.reparent(TagId(1), Some(TagId(3))).is_err());
    assert!(reg.remove_if_unused(TagId(1), 0).is_err());

    let mut used = BTreeSet::new();
    used.insert(TagId(3));
    assert!(reg.prune_unused(&used).is_empty());
    assert_eq!(reg.len(), 3);
    Ok(())
}

#[test]
fn filter_predicates_and_simplify() -> SpecResult<()> {
    let ws = setup_workspace()?;
    let kick = ws
        .catalog
        .get(TrackId(2))
        .ok_or(VisibilitySpecError::NotFound("轨道", 2))?;

    let expr = FilterExpr::All(vec![
        FilterExpr::Predicate(FilterPredicate::HasTagSubtree(TagId(1))),
        FilterExpr::Predicate(FilterPredicate::PeakDbCmp {
            op: NumericCmp::Ge,
            threshold_hundredths: -600,
        }),
        FilterExpr::Predicate(FilterPredicate::NameMatches {
            pattern: "kick".to_string(),
            mode: TextMatchMode::StartsWith,
            case_sensitive: false,
        }),
        FilterExpr::Predicate(FilterPredicate::AlwaysTrue),
        FilterExpr::Not(Box::new(FilterExpr::Not(Box::new(FilterExpr::Predicate(
            FilterPredicate::HasSends(true),
        ))))),
    ]);
    expr.validate()?;
    assert!(expr.matches(kick, &ws.palette, &ws.tags));

    let simplified = expr.simplify();
    assert!(simplified.matches(kick, &ws.palette, &ws.tags));
    assert!(simplified.node_count() < expr.node_count());
    assert!(FilterExpr::All(vec![]).validate().is_err());
    assert!(
        FilterExpr::Predicate(FilterPredicate::NameMatches {
            pattern: "   ".to_string(),
            mode: TextMatchMode::Contains,
            case_sensitive: false,
        })
        .validate()
        .is_err()
    );
    Ok(())
}

#[test]
fn filter_complexity_guards() {
    let mut deep = FilterExpr::Predicate(FilterPredicate::AlwaysTrue);
    for _ in 0..MAX_FILTER_DEPTH {
        deep = FilterExpr::Not(Box::new(deep));
    }
    assert!(deep.validate().is_err());

    let wide = FilterExpr::Any(
        (0..MAX_FILTER_NODES)
            .map(|_| FilterExpr::Predicate(FilterPredicate::AlwaysFalse))
            .collect(),
    );
    assert!(wide.validate().is_err());
}

#[test]
fn smart_view_locked_preset_and_duplicate() -> SpecResult<()> {
    let mut reg = SmartViewRegistry::with_default_presets()?;
    let locked = reg
        .get(SmartViewId(2))
        .cloned()
        .ok_or(VisibilitySpecError::NotFound("智能视图", 2))?;
    assert!(reg.update(locked).is_err());

    let mut copy = reg.duplicate(SmartViewId(2), SmartViewId(20), "我的乐器视图")?;
    assert!(!copy.is_locked_preset);
    copy.name = "更新后的视图".to_string();
    reg.update(copy)?;
    assert_eq!(reg.get(SmartViewId(20)).map(|v| v.revision), Some(2));
    Ok(())
}

#[test]
fn mixer_linkage_promotes_bus_vca_and_send_targets() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    let kick_view = SmartViewSpec::new(
        SmartViewId(100),
        "仅看鼓组标签",
        FilterExpr::Predicate(FilterPredicate::HasTagSubtree(TagId(1))),
        false,
    )?;
    ws.views.register(kick_view)?;
    let res = ws.switch_view(SmartViewId(100))?;

    assert!(res.arranger_visible_ids.contains(&TrackId(1)));
    assert!(res.arranger_visible_ids.contains(&TrackId(2)));
    assert!(res.arranger_visible_ids.contains(&TrackId(4)));
    assert!(res.arranger_visible_ids.contains(&TrackId(99)));
    assert!(!res.arranger_visible_ids.contains(&TrackId(8)));

    assert!(res.mixer_visible_ids.contains(&TrackId(2)));
    assert!(res.mixer_visible_ids.contains(&TrackId(5)));
    assert!(res.mixer_visible_ids.contains(&TrackId(6)));
    assert!(res.mixer_visible_ids.contains(&TrackId(7)));
    assert!(!res.mixer_visible_ids.contains(&TrackId(1)));
    assert_eq!(res.companion_promoted_count, 3);
    assert_eq!(
        res.decisions.get(&TrackId(1)).map(|d| d.primary_reason),
        Some(StripVisibilityReason::AncestorFolderPreserved)
    );
    assert_eq!(
        res.decisions.get(&TrackId(8)).map(|d| d.primary_reason),
        Some(StripVisibilityReason::ArchivedHidden)
    );
    Ok(())
}

#[test]
fn mixer_overflow_triggers_narrow_mode_and_warning() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    ws.policy.max_visible_mixer_strips = 2;
    ws.policy.auto_narrow_when_over_limit = true;
    let res = ws.resolve_current()?;
    assert!(res.overflow_narrowed);
    assert!(!res.policy_warnings.is_empty());
    assert!(res.decisions.get(&TrackId(2)).map(|d| d.mixer_narrow_mode) == Some(true));
    Ok(())
}

#[test]
fn master_protection_and_link_validation() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    assert!(ws.set_override(TrackId(99), false, false).is_err());
    assert!(ws.set_override(TrackId(99), true, false).is_err());

    let mut self_link = MixerChannelLink::new(MixerChannelId(500), TrackId(3));
    self_link.send_target_ids.insert(TrackId(3));
    assert!(self_link.validate().is_err());

    let dup_ch = MixerChannelLink::new(MixerChannelId(101), TrackId(3));
    assert!(ws.link_mixer_channel(dup_ch).is_err());
    Ok(())
}

#[test]
fn history_undo_redo_and_diff_report() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    let _initial = ws.resolve_current()?;
    let _after_switch = ws.switch_view(SmartViewId(4))?;
    let diff = ws.diff_since_last()?;
    assert!(diff.is_some());

    let after_ov = ws.set_override(TrackId(3), false, false)?;
    assert!(!after_ov.arranger_visible_ids.contains(&TrackId(3)));
    assert_eq!(ws.history.undo_len(), 2);

    let undone = ws.undo()?;
    assert!(undone.arranger_visible_ids.contains(&TrackId(3)));
    assert_eq!(ws.history.redo_len(), 1);

    let redone = ws.redo()?;
    assert!(!redone.arranger_visible_ids.contains(&TrackId(3)));
    Ok(())
}

#[test]
fn audit_detects_issues_and_errors_are_chinese() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    if let Some(t) = ws.catalog.get_mut(TrackId(8)) {
        t.pinned = true;
        t.custom_color = Some(RgbColor::new(10, 12, 16));
    }
    let report = ws.audit();
    assert!(report.health_score < 100);
    assert!(report.findings.iter().any(|f| f.code == "ARCHIVED_PINNED"));
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "LOW_CONTRAST_COLOR")
    );
    assert!(report.findings.iter().any(|f| f.code == "ORPHAN_TAGS"));

    let samples = [
        VisibilitySpecError::EmptyField("名称"),
        VisibilitySpecError::InvalidHexColor("bad".to_string()),
        VisibilitySpecError::MasterTrackCannotBeHidden(99),
        VisibilitySpecError::LockedPresetModification(1),
        VisibilitySpecError::InvalidMixerStripLimit,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(
            msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "错误提示应包含简体中文：{msg}"
        );
    }
    Ok(())
}

#[test]
fn sync_modes_independent_bidirectional_and_pinned() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    let vocal_view = SmartViewSpec::new(
        SmartViewId(101),
        "仅看主唱",
        FilterExpr::Predicate(FilterPredicate::HasTag(TagId(3))),
        false,
    )?;
    ws.views.register(vocal_view)?;
    ws.switch_view(SmartViewId(101))?;

    let indep = ws.set_sync_mode(VisibilitySyncMode::Independent)?;
    assert_eq!(indep.active_sync_mode, VisibilitySyncMode::Independent);
    assert!(indep.mixer_visible_ids.contains(&TrackId(2)));
    assert!(!indep.arranger_visible_ids.contains(&TrackId(2)));
    assert_eq!(indep.companion_promoted_count, 0);

    let mirror_mix = ws.set_sync_mode(VisibilitySyncMode::MirrorMixerToArranger)?;
    assert!(mirror_mix.arranger_visible_ids.contains(&TrackId(2)));

    let pinned_lock = ws.set_sync_mode(VisibilitySyncMode::PinnedTracksLocked)?;
    assert!(pinned_lock.mixer_visible_ids.contains(&TrackId(4)));
    assert!(pinned_lock.arranger_visible_ids.contains(&TrackId(4)));

    ws.set_sync_mode(VisibilitySyncMode::Bidirectional)?;
    let bi_after = ws.set_override(TrackId(3), true, false)?;
    assert!(!bi_after.mixer_visible_ids.contains(&TrackId(3)));
    assert!(!bi_after.arranger_visible_ids.contains(&TrackId(3)));
    Ok(())
}

#[test]
fn sort_keys_and_directions_order_tracks() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    let mut view = SmartViewSpec::new(
        SmartViewId(102),
        "排序验证",
        FilterExpr::Predicate(FilterPredicate::AlwaysTrue),
        false,
    )?;
    view.sort_key = SortKey::Name;
    view.sort_direction = SortDirection::Asc;
    ws.views.register(view.clone())?;
    let asc = ws.switch_view(SmartViewId(102))?;
    let first_name = ws
        .catalog
        .get(asc.arranger_visible_ids[0])
        .map(|t| t.name.as_str());
    assert_eq!(first_name, Some("Drum Bus"));

    view.sort_key = SortKey::PeakDb;
    view.sort_direction = SortDirection::Desc;
    ws.views.update(view.clone())?;
    let by_peak = ws.resolve_current()?;
    assert_eq!(
        by_peak.arranger_visible_ids.first().copied(),
        Some(TrackId(2))
    );

    view.sort_key = SortKey::Kind;
    view.sort_direction = SortDirection::Asc;
    ws.views.update(view.clone())?;
    let by_kind = ws.resolve_current()?;
    assert_eq!(
        by_kind.arranger_visible_ids.first().copied(),
        Some(TrackId(1))
    );

    view.sort_key = SortKey::TagCount;
    view.sort_direction = SortDirection::Desc;
    ws.views.update(view.clone())?;
    let by_tags = ws.resolve_current()?;
    assert!(by_tags.arranger_visible_ids.len() >= 7);

    view.sort_key = SortKey::ColorSwatch;
    view.sort_direction = SortDirection::Asc;
    ws.views.update(view)?;
    let by_color = ws.resolve_current()?;
    assert_eq!(by_color.total_tracks, 9);
    Ok(())
}

#[test]
fn catalog_batch_ops_and_nesting_guards() -> SpecResult<()> {
    let mut ws = setup_workspace()?;
    let updated =
        ws.catalog
            .batch_assign_swatch(&[TrackId(3), TrackId(4)], ColorSwatchId(5), &ws.palette)?;
    assert_eq!(updated, 2);
    assert_eq!(
        ws.catalog.get(TrackId(3)).and_then(|t| t.color_swatch_id),
        Some(ColorSwatchId(5))
    );
    assert!(
        ws.catalog
            .batch_assign_swatch(&[TrackId(3)], ColorSwatchId(999), &ws.palette)
            .is_err()
    );

    let added = ws
        .catalog
        .batch_add_tag(&[TrackId(4), TrackId(5)], TagId(3), &ws.tags)?;
    assert_eq!(added, 2);
    let added_again = ws
        .catalog
        .batch_add_tag(&[TrackId(4)], TagId(3), &ws.tags)?;
    assert_eq!(added_again, 0);

    let mut parent = TrackId(1);
    for idx in 1..MAX_FOLDER_DEPTH {
        let mut child = TrackMeta::new(
            TrackId(200 + idx as u64),
            "嵌套文件夹",
            TrackKind::Folder,
            20 + idx,
        )?;
        child.parent_track_id = Some(parent);
        parent = child.id;
        ws.catalog.insert(child)?;
    }
    let mut too_deep = TrackMeta::new(TrackId(300), "越界文件夹", TrackKind::Folder, 90)?;
    too_deep.parent_track_id = Some(parent);
    assert!(ws.catalog.insert(too_deep).is_err());

    let mut self_cycle = TrackMeta::new(TrackId(301), "自环轨道", TrackKind::Folder, 91)?;
    self_cycle.parent_track_id = Some(TrackId(301));
    assert!(ws.catalog.insert(self_cycle).is_err());
    Ok(())
}

#[test]
fn extended_filter_predicates_cover_all_variants() -> SpecResult<()> {
    let ws = setup_workspace()?;
    let kick = ws
        .catalog
        .get(TrackId(2))
        .ok_or(VisibilitySpecError::NotFound("轨道", 2))?;
    let synth = ws
        .catalog
        .get(TrackId(4))
        .ok_or(VisibilitySpecError::NotFound("轨道", 4))?;
    let vocal = ws
        .catalog
        .get(TrackId(3))
        .ok_or(VisibilitySpecError::NotFound("轨道", 3))?;

    assert!(FilterPredicate::HasColorSwatch(ColorSwatchId(1)).matches(kick, &ws.palette, &ws.tags));
    assert!(
        FilterPredicate::ColorCategoryIs(ColorCategory::Warm).matches(kick, &ws.palette, &ws.tags)
    );
    assert!(FilterPredicate::RoleIs(TrackRole::Rhythm).matches(kick, &ws.palette, &ws.tags));
    assert!(FilterPredicate::FolderIs(FolderGroupId(10)).matches(kick, &ws.palette, &ws.tags));
    assert!(FilterPredicate::HasClips(true).matches(kick, &ws.palette, &ws.tags));
    assert!(FilterPredicate::IsPinned(true).matches(synth, &ws.palette, &ws.tags));
    assert!(
        FilterPredicate::NoteCountCmp {
            op: NumericCmp::Gt,
            threshold: 100
        }
        .matches(synth, &ws.palette, &ws.tags)
    );
    assert!(FilterPredicate::ChannelWidthAtLeast(2).matches(vocal, &ws.palette, &ws.tags));
    assert!(FilterPredicate::IsSelected(false).matches(vocal, &ws.palette, &ws.tags));
    assert!(
        FilterPredicate::LifecycleIs(TrackLifecycleState::Active).matches(
            vocal,
            &ws.palette,
            &ws.tags
        )
    );
    assert!(
        FilterPredicate::NameMatches {
            pattern: "Vocal".to_string(),
            mode: TextMatchMode::EndsWith,
            case_sensitive: true,
        }
        .matches(vocal, &ws.palette, &ws.tags)
    );
    Ok(())
}

#[test]
fn history_stack_max_depth_and_empty_errors() {
    let mut stack = VisibilityHistoryStack::new(2);
    let make = |rev: u64| VisibilitySnapshot {
        id: SnapshotId(0),
        revision: rev,
        view_id: SmartViewId(1),
        label: format!("快照{rev}"),
        manual_arranger_overrides: BTreeMap::new(),
        manual_mixer_overrides: BTreeMap::new(),
        sync_mode: VisibilitySyncMode::MirrorArrangerToMixer,
    };
    assert!(stack.undo(make(0)).is_err());
    assert!(stack.redo(make(0)).is_err());

    stack.push(make(1));
    stack.push(make(2));
    stack.push(make(3));
    assert_eq!(stack.undo_len(), 2);
    assert_eq!(stack.redo_len(), 0);
}
