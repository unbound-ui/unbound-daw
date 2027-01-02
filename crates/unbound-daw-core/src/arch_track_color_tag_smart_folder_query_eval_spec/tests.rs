use super::*;

fn make_tags(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn sample_tracks() -> Vec<TrackRecord> {
    vec![
        TrackRecord {
            id: TrackId(101),
            order: 0,
            name: "Lead Vocal".to_string(),
            kind: TrackKind::Audio,
            channel_count: 1,
            folder_depth: 1,
            color: Some(TrackColor::from_rgb(230, 50, 40, ColorPreset::Red)),
            tags: make_tags(&["vocal", "lead", "Bus-Main"]),
            mute: MuteState::new(false, false),
            arm: ArmState {
                record_armed: true,
                input_monitoring: true,
                automation_armed: false,
            },
            plugins: vec![
                PluginDescriptor::new(
                    PluginId(1),
                    "Pro-Q 3",
                    "FabFilter",
                    "EQ",
                    PluginFormat::Vst3,
                    PluginHealth::Active,
                    64,
                ),
                PluginDescriptor::new(
                    PluginId(2),
                    "Compressor Mk2",
                    "Unbound",
                    "Dynamics",
                    PluginFormat::NativeDsp,
                    PluginHealth::Bypassed,
                    128,
                ),
            ],
        },
        TrackRecord {
            id: TrackId(102),
            order: 1,
            name: "Kick Drum".to_string(),
            kind: TrackKind::Audio,
            channel_count: 2,
            folder_depth: 2,
            color: Some(TrackColor::from_rgb(30, 120, 240, ColorPreset::Blue)),
            tags: make_tags(&["drum", "kick", "perc"]),
            mute: MuteState {
                muted: false,
                soloed: false,
                parent_muted: true,
                muted_by_other_solo: false,
            },
            arm: ArmState::idle(),
            plugins: vec![PluginDescriptor::new(
                PluginId(3),
                "Drum Punch",
                "Unbound",
                "Dynamics",
                PluginFormat::Clap,
                PluginHealth::Missing,
                256,
            )],
        },
        TrackRecord {
            id: TrackId(103),
            order: 2,
            name: "Warm Pad Synth".to_string(),
            kind: TrackKind::Instrument,
            channel_count: 2,
            folder_depth: 1,
            color: Some(TrackColor::from_rgb(255, 165, 20, ColorPreset::Custom)),
            tags: make_tags(&["synth", "pad", "bus-fx"]),
            mute: MuteState::new(false, true),
            arm: ArmState {
                record_armed: false,
                input_monitoring: false,
                automation_armed: true,
            },
            plugins: vec![PluginDescriptor::new(
                PluginId(4),
                "Vintage Verb",
                "Valhalla",
                "Reverb",
                PluginFormat::AudioUnit,
                PluginHealth::Active,
                512,
            )],
        },
        TrackRecord {
            id: TrackId(104),
            order: 3,
            name: "Master Bus".to_string(),
            kind: TrackKind::Master,
            channel_count: 2,
            folder_depth: 0,
            color: None,
            tags: BTreeSet::new(),
            mute: MuteState::new(true, false),
            arm: ArmState::idle(),
            plugins: Vec::new(),
        },
    ]
}

#[test]
fn nested_boolean_ast_and_short_circuit_stats() -> Result<(), SmartFolderError> {
    let tracks = sample_tracks();
    let limits = AstLimits::default();

    let expr = FilterExpr::and(vec![
        FilterExpr::or(vec![
            FilterExpr::leaf(TrackPredicate::Tag(TagPredicate::HasTag(
                "VOCAL".to_string(),
            ))),
            FilterExpr::leaf(TrackPredicate::Kind(TrackKind::Instrument)),
        ]),
        FilterExpr::negate(FilterExpr::leaf(TrackPredicate::Mute(
            MutePredicate::EffectivelyMuted(true),
        ))),
        FilterExpr::leaf(TrackPredicate::Plugin(PluginPredicate::HasHealth(
            PluginHealth::Active,
        ))),
    ]);

    let vocal = evaluate_expr(&expr, &tracks[0], limits)?;
    assert!(vocal.matched);
    assert!(vocal.stats.short_circuits >= 1);
    assert!(vocal.stats.max_depth_reached <= 3);

    let kick = evaluate_expr(&expr, &tracks[1], limits)?;
    assert!(!kick.matched);
    assert!(kick.stats.short_circuits >= 1);

    let pad = evaluate_expr(&expr, &tracks[2], limits)?;
    assert!(pad.matched);

    let master = evaluate_expr(&expr, &tracks[3], limits)?;
    assert!(!master.matched);
    Ok(())
}

#[test]
fn ast_depth_node_and_children_limits_prevent_overflow() {
    let mut deep_expr = FilterExpr::AlwaysTrue;
    for _ in 0..40 {
        deep_expr = FilterExpr::negate(deep_expr);
    }
    let err = validate_ast(&deep_expr, AstLimits::default());
    assert!(matches!(
        err,
        Err(SmartFolderError::AstDepthExceeded {
            actual: 33,
            limit: 32
        })
    ));

    let Ok(tight_limits) = AstLimits::new(8, 3, 2) else {
        return;
    };
    let too_many_children = FilterExpr::and(vec![
        FilterExpr::AlwaysTrue,
        FilterExpr::AlwaysTrue,
        FilterExpr::AlwaysTrue,
    ]);
    assert!(matches!(
        validate_ast(&too_many_children, tight_limits),
        Err(SmartFolderError::AstChildrenLimitExceeded {
            actual: 3,
            limit: 2
        })
    ));

    let too_many_nodes = FilterExpr::and(vec![
        FilterExpr::AlwaysTrue,
        FilterExpr::negate(FilterExpr::AlwaysFalse),
    ]);
    assert!(matches!(
        validate_ast(&too_many_nodes, tight_limits),
        Err(SmartFolderError::AstNodeLimitExceeded { .. })
    ));

    let empty_and = FilterExpr::and(Vec::new());
    assert!(matches!(
        validate_ast(&empty_and, AstLimits::default()),
        Err(SmartFolderError::EmptyCombinator("AND"))
    ));
}

#[test]
fn simplify_ast_folds_constants_and_flattens() -> Result<(), SmartFolderError> {
    let limits = AstLimits::default();
    let raw = FilterExpr::negate(FilterExpr::negate(FilterExpr::and(vec![
        FilterExpr::AlwaysTrue,
        FilterExpr::and(vec![
            FilterExpr::leaf(TrackPredicate::Kind(TrackKind::Audio)),
            FilterExpr::leaf(TrackPredicate::Arm(ArmPredicate::RecordArmed(true))),
        ]),
    ])));
    let simplified = simplify_ast(&raw, limits)?;
    assert_eq!(
        simplified,
        FilterExpr::and(vec![
            FilterExpr::leaf(TrackPredicate::Kind(TrackKind::Audio)),
            FilterExpr::leaf(TrackPredicate::Arm(ArmPredicate::RecordArmed(true))),
        ])
    );

    let short_false = FilterExpr::and(vec![
        FilterExpr::leaf(TrackPredicate::Kind(TrackKind::Audio)),
        FilterExpr::AlwaysFalse,
    ]);
    assert_eq!(simplify_ast(&short_false, limits)?, FilterExpr::AlwaysFalse);

    let short_true = FilterExpr::or(vec![
        FilterExpr::AlwaysTrue,
        FilterExpr::leaf(TrackPredicate::Kind(TrackKind::Bus)),
    ]);
    assert_eq!(simplify_ast(&short_true, limits)?, FilterExpr::AlwaysTrue);
    Ok(())
}

#[test]
fn color_tag_mute_arm_and_plugin_predicates_match_accurately() {
    let tracks = sample_tracks();

    assert!(evaluate_predicate(
        &TrackPredicate::Color(ColorPredicate::Preset(ColorPreset::Red)),
        &tracks[0],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Color(ColorPredicate::Family(ColorFamily::Warm)),
        &tracks[2],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Color(ColorPredicate::HueRange {
            min_deg: 340,
            max_deg: 20,
        }),
        &tracks[0],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Color(ColorPredicate::HasColor(false)),
        &tracks[3],
    ));

    assert!(evaluate_predicate(
        &TrackPredicate::Tag(TagPredicate::HasAllTags(vec![
            "VOCAL".to_string(),
            "bus-main".to_string(),
        ])),
        &tracks[0],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Tag(TagPredicate::TagPrefix("bus-".to_string())),
        &tracks[2],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Tag(TagPredicate::TagCountRange { min: 0, max: 0 }),
        &tracks[3],
    ));

    assert!(evaluate_predicate(
        &TrackPredicate::Mute(MutePredicate::EffectivelyMuted(true)),
        &tracks[1],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Mute(MutePredicate::Soloed(true)),
        &tracks[2],
    ));

    assert!(evaluate_predicate(
        &TrackPredicate::Arm(ArmPredicate::RecordArmed(true)),
        &tracks[0],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Arm(ArmPredicate::AutomationArmed(true)),
        &tracks[2],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Arm(ArmPredicate::AnyArmed(false)),
        &tracks[3],
    ));

    assert!(evaluate_predicate(
        &TrackPredicate::Plugin(PluginPredicate::VendorEquals("fabfilter".to_string())),
        &tracks[0],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Plugin(PluginPredicate::HasHealth(PluginHealth::Missing)),
        &tracks[1],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Plugin(PluginPredicate::TotalLatencyRange { min: 500, max: 600 }),
        &tracks[2],
    ));
    assert!(evaluate_predicate(
        &TrackPredicate::Plugin(PluginPredicate::HasAnyPlugin(false)),
        &tracks[3],
    ));
}

#[test]
fn deterministic_grouping_sorting_pins_and_checksum() -> Result<(), SmartFolderError> {
    let tracks = sample_tracks();
    let mut reversed_tracks = tracks.clone();
    reversed_tracks.reverse();

    let mut spec = SmartFolderSpec::new(
        FolderId(7),
        "活跃与置顶轨道",
        FilterExpr::leaf(TrackPredicate::Plugin(PluginPredicate::HasAnyPlugin(true))),
    );
    spec.group_by = GroupByStrategy::PluginStatus;
    spec.sort_key = SortKey::TrackName;
    spec.sort_order = SortOrder::Ascending;
    spec.pinned_includes.insert(TrackId(104));
    spec.pinned_excludes.insert(TrackId(102));

    let snap_a = evaluate_smart_folder(&spec, &tracks, AstLimits::default())?;
    let snap_b = evaluate_smart_folder(&spec, &reversed_tracks, AstLimits::default())?;

    assert_eq!(snap_a, snap_b);
    snap_a.verify_checksum()?;
    assert_eq!(snap_a.total_matched, 3);
    assert_eq!(snap_a.groups.len(), 2);
    assert_eq!(snap_a.groups[0].group_key, "含运行中插件");
    assert_eq!(snap_a.groups[0].track_ids, vec![TrackId(101), TrackId(103)]);
    assert_eq!(snap_a.groups[1].group_key, "无插件");
    assert_eq!(snap_a.groups[1].track_ids, vec![TrackId(104)]);

    let mut tampered = snap_a.clone();
    tampered.total_matched = 99;
    assert!(matches!(
        tampered.verify_checksum(),
        Err(SmartFolderError::SnapshotChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn registry_and_snapshot_diff_detect_changes() -> Result<(), SmartFolderError> {
    let mut tracks = sample_tracks();
    let mut registry = SmartFolderRegistry::new(AstLimits::default());

    let mut arm_folder = SmartFolderSpec::new(
        FolderId(1),
        "已武装轨道",
        FilterExpr::leaf(TrackPredicate::Arm(ArmPredicate::AnyArmed(true))),
    );
    arm_folder.group_by = GroupByStrategy::ArmState;
    registry.register(arm_folder)?;

    let before = registry.evaluate_all(&tracks)?;
    let before_snap = match before.get(&FolderId(1)) {
        Some(s) => s,
        None => return Err(SmartFolderError::FolderNotFound(FolderId(1))),
    };

    tracks[0].arm.input_monitoring = false;
    tracks[1].arm.record_armed = true;
    tracks[2].arm = ArmState::idle();

    let after = registry.evaluate_all(&tracks)?;
    let after_snap = match after.get(&FolderId(1)) {
        Some(s) => s,
        None => return Err(SmartFolderError::FolderNotFound(FolderId(1))),
    };

    let diff = diff_snapshots(before_snap, after_snap);
    assert!(diff.added.contains(&TrackId(102)));
    assert!(diff.removed.contains(&TrackId(103)));
    assert_eq!(
        diff.moved.get(&TrackId(101)),
        Some(&("录音且监听武装".to_string(), "录音武装".to_string()))
    );
    Ok(())
}

#[test]
fn all_error_messages_are_chinese_and_non_empty() {
    let errors = vec![
        SmartFolderError::EmptyFolderName,
        SmartFolderError::InvalidFolderId,
        SmartFolderError::DuplicateFolderId(FolderId(9)),
        SmartFolderError::FolderNotFound(FolderId(9)),
        SmartFolderError::DuplicateTrackId(TrackId(1)),
        SmartFolderError::EmptyPredicateValue("标签"),
        SmartFolderError::AstDepthExceeded {
            actual: 40,
            limit: 32,
        },
        SmartFolderError::AstNodeLimitExceeded {
            actual: 600,
            limit: 512,
        },
        SmartFolderError::AstChildrenLimitExceeded {
            actual: 80,
            limit: 64,
        },
        SmartFolderError::EmptyCombinator("AND"),
        SmartFolderError::InvalidRange {
            field: "标签数量",
            min: 5,
            max: 1,
        },
        SmartFolderError::InvalidNumericRange {
            field: "插件总延迟",
            min: 100,
            max: 10,
        },
        SmartFolderError::InvalidAstLimits("最大深度必须大于零"),
        SmartFolderError::SnapshotChecksumMismatch {
            expected: 1,
            actual: 2,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
