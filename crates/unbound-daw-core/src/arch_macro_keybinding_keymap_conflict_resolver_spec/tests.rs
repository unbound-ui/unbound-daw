use super::*;

fn must_ok<T>(result: Result<T, KeymapError>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{}", err);
            loop {}
        }
    }
}

fn scope(id: &str) -> ScopeId {
    must_ok(ScopeId::new(id))
}

fn bind_id(id: &str) -> BindingId {
    must_ok(BindingId::new(id))
}

fn cmd_id(id: &str) -> CommandId {
    must_ok(CommandId::new(id))
}

fn macro_id(id: &str) -> MacroId {
    must_ok(MacroId::new(id))
}

fn chord(raw: &str, platform: PlatformKind) -> KeyChord {
    must_ok(KeyChord::parse(raw, platform))
}

fn stroke(raw: &str, platform: PlatformKind) -> KeyStroke {
    must_ok(KeyStroke::parse(raw, platform))
}

fn build_daw_scopes() -> ScopeRegistry {
    let mut reg = ScopeRegistry::new();
    must_ok(reg.register(ScopeNode::new(scope("global"), "全局", ScopeLayer::Global)));
    must_ok(
        reg.register(
            ScopeNode::new(scope("workspace.studio"), "工作区", ScopeLayer::Workspace)
                .with_parent(scope("global")),
        ),
    );
    must_ok(
        reg.register(
            ScopeNode::new(scope("view.timeline"), "时间线视图", ScopeLayer::View)
                .with_parent(scope("workspace.studio")),
        ),
    );
    must_ok(
        reg.register(
            ScopeNode::new(scope("editor.piano_roll"), "钢琴卷帘", ScopeLayer::Editor)
                .with_parent(scope("view.timeline")),
        ),
    );
    must_ok(
        reg.register(
            ScopeNode::new(scope("modal.export"), "导出弹窗", ScopeLayer::Modal)
                .with_parent(scope("global"))
                .with_allow_passthrough(false),
        ),
    );
    must_ok(
        reg.register(
            ScopeNode::new(scope("panel.mixer"), "混音台面板", ScopeLayer::Panel)
                .with_parent(scope("workspace.studio")),
        ),
    );
    reg
}

#[test]
fn test_platform_parse_and_display() {
    assert_eq!(must_ok(PlatformKind::parse("win64")), PlatformKind::Windows);
    assert_eq!(must_ok(PlatformKind::parse("darwin")), PlatformKind::MacOs);
    assert_eq!(must_ok(PlatformKind::parse("wayland")), PlatformKind::Linux);
    assert_eq!(must_ok(PlatformKind::parse("all")), PlatformKind::Standard);
    let err = PlatformKind::parse("beos");
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code, KeymapErrorCode::InvalidModifier);
        assert!(e.message.contains("不支持的目标平台标识"));
    }
}

#[test]
fn test_cross_platform_modifier_normalization() {
    let mac = stroke("Cmd+Option+S", PlatformKind::MacOs);
    let win = stroke("Ctrl+Alt+S", PlatformKind::Windows);
    let lin = stroke("Control+Opt+S", PlatformKind::Linux);
    assert_eq!(mac.format_canonical(), "Primary+Alt+S");
    assert_eq!(win.format_canonical(), "Primary+Alt+S");
    assert_eq!(lin.format_canonical(), "Primary+Alt+S");
    assert_eq!(mac, win);
    assert_eq!(win, lin);
    assert_eq!(mac.format_for_platform(PlatformKind::MacOs), "Cmd+Option+S");
    assert_eq!(win.format_for_platform(PlatformKind::Windows), "Ctrl+Alt+S");
    assert_eq!(lin.format_for_platform(PlatformKind::Linux), "Ctrl+Alt+S");
}

#[test]
fn test_modifier_mask_operations() {
    let base = ModifierMask::empty()
        .with(CanonicalModifier::Primary)
        .with(CanonicalModifier::Shift);
    assert!(base.contains(CanonicalModifier::Primary));
    assert!(base.contains(CanonicalModifier::Shift));
    assert!(!base.contains(CanonicalModifier::Alt));
    assert_eq!(base.count(), 2);
    let dropped = base.without(CanonicalModifier::Shift);
    assert!(dropped.is_subset_of(base));
    assert_eq!(dropped.count(), 1);
    let merged = dropped.union(ModifierMask::empty().with(CanonicalModifier::Alt));
    assert_eq!(merged.count(), 2);
    assert_eq!(merged.intersection(base).format_canonical(), "Primary");
    let mac_norm = ModifierMask::empty()
        .with(CanonicalModifier::Meta)
        .with(CanonicalModifier::Ctrl)
        .normalize_for_platform(PlatformKind::MacOs);
    assert!(mac_norm.contains(CanonicalModifier::Primary));
    assert!(mac_norm.contains(CanonicalModifier::Secondary));
}

#[test]
fn test_keycode_validation_and_parsing() {
    assert_eq!(must_ok(KeyCode::parse("f12")), KeyCode::Function(12));
    assert_eq!(must_ok(KeyCode::parse("numpad7")), KeyCode::Numpad(7));
    assert_eq!(must_ok(KeyCode::parse("esc")), KeyCode::Escape);
    assert_eq!(must_ok(KeyCode::parse("pgup")), KeyCode::PageUp);
    assert_eq!(
        must_ok(KeyCode::parse("playpause")),
        KeyCode::MediaPlayPause
    );
    assert!(KeyCode::Function(0).validate().is_err());
    assert!(KeyCode::Function(25).validate().is_err());
    assert!(KeyCode::Numpad(10).validate().is_err());
    assert!(KeyCode::Char('中').validate().is_err());
    assert!(KeyCode::parse("").is_err());
    assert!(KeyCode::parse("unknown_key").is_err());
}

#[test]
fn test_chord_parsing_and_prefix_relation() {
    let short_c = chord("Ctrl+K", PlatformKind::Windows);
    let long_c = chord("Primary+K > Primary+S", PlatformKind::Standard);
    let other_c = chord("Primary+K > Primary+D", PlatformKind::Standard);
    let space_c = chord("Ctrl+K Ctrl+S", PlatformKind::Linux);
    assert_eq!(long_c, space_c);
    assert_eq!(
        short_c.prefix_relation(&long_c),
        ChordPrefixRelation::LeftPrefixesRight
    );
    assert_eq!(
        long_c.prefix_relation(&short_c),
        ChordPrefixRelation::RightPrefixesLeft
    );
    assert_eq!(
        long_c.prefix_relation(&other_c),
        ChordPrefixRelation::Disjoint
    );
    assert_eq!(
        long_c.prefix_relation(&space_c),
        ChordPrefixRelation::Identical
    );
    assert_eq!(short_c.fingerprint().len(), 16);
    assert!(KeyChord::parse("", PlatformKind::Windows).is_err());
    assert!(KeyChord::parse("A B C D E", PlatformKind::Windows).is_err());
    assert!(KeyChord::with_timeout(vec![stroke("A", PlatformKind::Windows)], 10).is_err());
}

#[test]
fn test_chord_state_machine_pending_match_and_timeout() {
    let c1 = chord("Primary+K > Primary+C", PlatformKind::Standard);
    let c2 = chord("Primary+K > Primary+U", PlatformKind::Standard);
    let c3 = chord("Primary+S", PlatformKind::Standard);
    let candidates = vec![c1.clone(), c2, c3.clone()];
    let mut sm = must_ok(ChordStateMachine::new(500));

    let r1 = sm.feed(
        stroke("Primary+K", PlatformKind::Standard),
        1000,
        &candidates,
    );
    assert!(matches!(
        r1,
        ChordMatchOutcome::Pending {
            candidate_count: 2,
            ..
        }
    ));

    let r2 = sm.feed(
        stroke("Primary+C", PlatformKind::Standard),
        1200,
        &candidates,
    );
    assert_eq!(r2, ChordMatchOutcome::Matched(c1));
    assert!(sm.entered().is_empty());

    let _ = sm.feed(
        stroke("Primary+K", PlatformKind::Standard),
        2000,
        &candidates,
    );
    let r3 = sm.feed(
        stroke("Primary+U", PlatformKind::Standard),
        2600,
        &candidates,
    );
    assert!(matches!(r3, ChordMatchOutcome::TimedOut { .. }));

    let r4 = sm.feed(
        stroke("Primary+S", PlatformKind::Standard),
        3000,
        &candidates,
    );
    assert_eq!(r4, ChordMatchOutcome::Matched(c3));

    let r5 = sm.feed(
        stroke("Primary+Z", PlatformKind::Standard),
        3100,
        &candidates,
    );
    assert_eq!(r5, ChordMatchOutcome::NoMatch);
}

#[test]
fn test_scope_registry_inheritance_and_cycle_detection() {
    let mut reg = build_daw_scopes();
    let chain = must_ok(reg.resolve_chain(&scope("editor.piano_roll")));
    assert_eq!(
        chain,
        vec![
            scope("editor.piano_roll"),
            scope("view.timeline"),
            scope("workspace.studio"),
            scope("global"),
        ]
    );
    assert_eq!(must_ok(reg.depth(&scope("editor.piano_roll"))), 3);
    assert!(must_ok(
        reg.is_ancestor(&scope("global"), &scope("editor.piano_roll"))
    ));
    assert!(!must_ok(reg.is_ancestor(
        &scope("panel.mixer"),
        &scope("editor.piano_roll")
    )));
    let lca = must_ok(reg.common_ancestor(&scope("editor.piano_roll"), &scope("panel.mixer")));
    assert_eq!(lca, Some(scope("workspace.studio")));

    let self_cycle =
        ScopeNode::new(scope("loop"), "自环", ScopeLayer::Tool).with_parent(scope("loop"));
    assert_eq!(
        reg.register(self_cycle).err().map(|e| e.code),
        Some(KeymapErrorCode::ScopeCycle)
    );

    let remove_err = reg.remove(&scope("workspace.studio"));
    assert_eq!(
        remove_err.err().map(|e| e.code),
        Some(KeymapErrorCode::OrphanScopeParent)
    );

    let topo = must_ok(reg.topological_order());
    assert_eq!(topo.first(), Some(&scope("global")));
}

#[test]
fn test_when_predicate_evaluation_and_overlap() {
    let pred = WhenPredicate::And(vec![
        WhenPredicate::HasFocus("timeline".to_string()),
        WhenPredicate::HasSelection,
        WhenPredicate::Not(Box::new(WhenPredicate::IsRecording)),
    ]);
    assert!(pred.validate().is_ok());
    let ctx_ok = GuardContext::default()
        .with_focus("timeline")
        .with_mode(ScopeMode::Normal);
    let mut ctx_full = ctx_ok.clone();
    ctx_full.has_selection = true;
    ctx_full.is_recording = false;
    assert!(pred.evaluate(&ctx_full));
    ctx_full.is_recording = true;
    assert!(!pred.evaluate(&ctx_full));

    let f1 = WhenPredicate::HasFocus("mixer".to_string());
    let f2 = WhenPredicate::HasFocus("timeline".to_string());
    assert!(!f1.may_overlap(&f2));
    let m1 = WhenPredicate::ModeIs(ScopeMode::Playback);
    let m2 = WhenPredicate::Not(Box::new(WhenPredicate::ModeIs(ScopeMode::Playback)));
    assert!(!m1.may_overlap(&m2));
    assert!(WhenPredicate::HasFocus("".to_string()).validate().is_err());
    assert!(WhenPredicate::And(Vec::new()).validate().is_err());
}

#[test]
fn test_layered_keymap_resolution_passthrough_and_tombstone() {
    let mut keymap = LayeredKeymap::new(build_daw_scopes());
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.global.save"),
        scope("global"),
        chord("Primary+S", PlatformKind::Standard),
        cmd_id("project.save"),
        BindingSource::SystemDefault,
    )));
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.piano.quantize"),
        scope("editor.piano_roll"),
        chord("Q", PlatformKind::Standard),
        cmd_id("midi.quantize"),
        BindingSource::FactoryPreset,
    )));
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.timeline.user_save"),
        scope("view.timeline"),
        chord("Primary+S", PlatformKind::Standard),
        cmd_id("timeline.save_snapshot"),
        BindingSource::UserOverride,
    )));

    let ctx = GuardContext::default();
    let res = must_ok(keymap.resolve(
        &scope("editor.piano_roll"),
        &chord("Ctrl+S", PlatformKind::Windows),
        PlatformKind::Windows,
        &ctx,
    ));
    assert_eq!(
        res.map(|r| r.binding.command),
        Some(cmd_id("timeline.save_snapshot"))
    );

    let blocked = must_ok(keymap.resolve(
        &scope("modal.export"),
        &chord("Primary+S", PlatformKind::Standard),
        PlatformKind::Standard,
        &ctx,
    ));
    assert!(blocked.is_none());

    must_ok(
        keymap.add_binding(
            KeyBinding::new(
                bind_id("b.piano.unbind_save"),
                scope("editor.piano_roll"),
                chord("Primary+S", PlatformKind::Standard),
                cmd_id("none"),
                BindingSource::TemporarySession,
            )
            .as_tombstone(),
        ),
    );
    let tombstoned = must_ok(keymap.resolve(
        &scope("editor.piano_roll"),
        &chord("Primary+S", PlatformKind::Standard),
        PlatformKind::Standard,
        &ctx,
    ));
    assert!(tombstoned.is_none());
}

#[test]
fn test_macro_registry_expansion_and_simulation() {
    let mut macros = MacroRegistry::new();
    must_ok(macros.register(MacroDefinition::new(
        macro_id("m.prep_mix"),
        "准备混音",
        vec![
            MacroStep::set_flag("mix_ready", true),
            MacroStep::invoke(cmd_id("track.normalize")),
            MacroStep::delay_ms(50),
        ],
    )));
    must_ok(
        macros.register(
            MacroDefinition::new(
                macro_id("m.bounce_master"),
                "导出母带",
                vec![
                    MacroStep::call_macro(macro_id("m.prep_mix")),
                    MacroStep::repeat_block(2, vec![MacroStep::invoke(cmd_id("bus.mute_toggle"))]),
                    MacroStep::branch_if(
                        MacroCondition::FlagEquals {
                            key: "mix_ready".to_string(),
                            required: true,
                        },
                        vec![MacroStep::invoke(cmd_id("export.wav"))],
                        vec![MacroStep::invoke(cmd_id("export.abort"))],
                    ),
                ],
            )
            .with_trigger(chord("Primary+Shift+E", PlatformKind::Standard)),
        ),
    );

    let plan = must_ok(macros.expand(&macro_id("m.bounce_master")));
    assert_eq!(plan.estimated_duration_ms, 50);
    assert!(plan.commands_used.contains(&cmd_id("track.normalize")));
    assert!(plan.commands_used.contains(&cmd_id("export.wav")));
    assert!(plan.flags_written.contains("mix_ready"));

    let mut known = BTreeSet::new();
    known.insert(cmd_id("track.normalize"));
    known.insert(cmd_id("bus.mute_toggle"));
    known.insert(cmd_id("export.wav"));
    let report = must_ok(macros.simulate_execution(
        &macro_id("m.bounce_master"),
        &GuardContext::default(),
        Some(&known),
    ));
    assert_eq!(report.executed_commands.len(), 4);
    assert_eq!(report.executed_commands[3], cmd_id("export.wav"));
    assert_eq!(report.total_delay_ms, 50);
    assert!(report.failed_step.is_none());
}

#[test]
fn test_macro_cycle_and_rollback() {
    let mut macros = MacroRegistry::new();
    must_ok(macros.register(MacroDefinition::new(
        macro_id("m.a"),
        "宏A",
        vec![MacroStep::call_macro(macro_id("m.b"))],
    )));
    must_ok(macros.register(MacroDefinition::new(
        macro_id("m.b"),
        "宏B",
        vec![MacroStep::call_macro(macro_id("m.a"))],
    )));
    let cycles = macros.detect_cycles();
    assert!(!cycles.is_empty());
    assert_eq!(
        macros.expand(&macro_id("m.a")).err().map(|e| e.code),
        Some(KeymapErrorCode::MacroCycle)
    );

    let mut macros2 = MacroRegistry::new();
    must_ok(macros2.register(MacroDefinition::new(
        macro_id("m.rb"),
        "回滚测试",
        vec![
            MacroStep::set_flag("dirty", true),
            MacroStep::invoke(cmd_id("missing.cmd")).with_on_error(MacroOnError::RollbackFlags),
        ],
    )));
    let known = BTreeSet::new();
    let report = must_ok(macros2.simulate_execution(
        &macro_id("m.rb"),
        &GuardContext::default().with_flag("dirty", false),
        Some(&known),
    ));
    assert!(report.rolled_back);
    assert_eq!(report.final_flags.get("dirty"), Some(&false));
}

#[test]
fn test_conflict_detection_and_resolution_flow() {
    let mut keymap = LayeredKeymap::new(build_daw_scopes());
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.dup.sys"),
        scope("global"),
        chord("Primary+R", PlatformKind::Standard),
        cmd_id("record.start"),
        BindingSource::SystemDefault,
    )));
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.dup.user"),
        scope("global"),
        chord("Ctrl+R", PlatformKind::Windows),
        cmd_id("view.reload"),
        BindingSource::UserOverride,
    )));
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.prefix.long"),
        scope("global"),
        chord("Primary+R > Primary+A", PlatformKind::Standard),
        cmd_id("record.arm_all"),
        BindingSource::FactoryPreset,
    )));
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.reserved"),
        scope("global"),
        chord("Alt+F4", PlatformKind::Windows),
        cmd_id("app.close_override"),
        BindingSource::PluginContributed,
    )));

    let mut macros = MacroRegistry::new();
    must_ok(
        macros.register(
            MacroDefinition::new(
                macro_id("m.self"),
                "自触发宏",
                vec![
                    MacroStep::emit_key(stroke("Primary+T", PlatformKind::Standard)),
                    MacroStep::invoke(cmd_id("unknown.action")),
                ],
            )
            .with_trigger(chord("Ctrl+T", PlatformKind::Windows)),
        ),
    );

    let mut resolver = ConflictResolver::new();
    resolver.register_reserved(
        PlatformKind::Windows,
        &chord("Alt+F4", PlatformKind::Windows),
    );
    resolver.register_known_command(cmd_id("record.start"));
    resolver.register_known_command(cmd_id("view.reload"));

    let outcome = must_ok(resolver.resolve_with_policy(
        &keymap,
        &macros,
        PlatformKind::Windows,
        ResolutionStrategy::PreferHigherSourcePrecedence,
    ));
    assert!(outcome.report.has_blocking());
    assert!(
        outcome
            .report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ExactDuplicate)
    );
    assert!(
        outcome
            .report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ChordPrefixShadow)
    );
    assert!(
        outcome
            .report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ReservedSystemShortcut)
    );
    assert!(
        outcome
            .report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::MacroSelfTrigger)
    );
    assert!(
        outcome
            .report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::MacroDanglingCommand)
    );
    assert!(
        outcome
            .diff
            .disabled_bindings
            .contains(&bind_id("b.dup.sys"))
    );
    assert!(
        outcome
            .resolved_keymap
            .get_binding(&bind_id("b.dup.user"))
            .map(|b| b.enabled)
            == Some(true)
    );
}

#[test]
fn test_snapshot_export_and_import_roundtrip() {
    let mut keymap = LayeredKeymap::new(build_daw_scopes());
    must_ok(keymap.add_binding(KeyBinding::new(
        bind_id("b.snap.1"),
        scope("global"),
        chord("Primary+S", PlatformKind::Standard),
        cmd_id("project.save"),
        BindingSource::SystemDefault,
    )));
    must_ok(
        keymap.add_binding(
            KeyBinding::new(
                bind_id("b.snap.2"),
                scope("view.timeline"),
                chord("Primary+K > Primary+B", PlatformKind::Standard),
                cmd_id("clip.split"),
                BindingSource::UserOverride,
            )
            .with_weight(10),
        ),
    );

    let text = must_ok(export_snapshot(&keymap, PlatformKind::Windows));
    assert!(text.starts_with("KEYMAP_SNAPSHOT_V1"));
    let (platform, restored) = must_ok(import_snapshot(&text));
    assert_eq!(platform, PlatformKind::Windows);
    assert_eq!(restored.scopes().len(), keymap.scopes().len());
    assert_eq!(restored.len(), 2);

    let bad = import_snapshot("BAD_HEADER\n");
    assert_eq!(
        bad.err().map(|e| e.code),
        Some(KeymapErrorCode::InvalidSnapshotFormat)
    );
}
