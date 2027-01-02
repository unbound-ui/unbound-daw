use std::collections::BTreeSet;

use super::{
    ArbitrationPolicy, BindingAction, BindingLayer, ChordMachineState, ChordSequence,
    ChordTimeoutPolicy, ConflictKind, ConflictSeverity, ContextClause, ContextPredicate,
    ContextScope, ContextState, KeyBinding, KeyCode, KeyStroke, KeymapResolver, KeymapSpecError,
    ModifierMask, PrefixShadowMode, ResolutionOutcome,
};

fn must_stroke(code: KeyCode, modifiers: ModifierMask) -> KeyStroke {
    match KeyStroke::new(code, modifiers) {
        Ok(stroke) => stroke,
        Err(err) => {
            assert!(false, "创建按键失败: {}", err);
            fallback_space_stroke()
        }
    }
}

fn fallback_space_stroke() -> KeyStroke {
    match KeyStroke::new(KeyCode::Space, ModifierMask::none()) {
        Ok(s) => s,
        Err(_) => loop {},
    }
}

fn make_binding(
    id: &str,
    strokes: Vec<KeyStroke>,
    scope: ContextScope,
    layer: BindingLayer,
    command: &str,
) -> KeyBinding {
    let chord = match ChordSequence::new(strokes) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建和弦失败: {}", err);
            ChordSequence::single(must_stroke(KeyCode::Space, ModifierMask::none()))
        }
    };
    KeyBinding {
        binding_id: String::from(id),
        chord,
        scope,
        clause: ContextClause::unconditional(),
        layer,
        priority_bias: 0,
        action: BindingAction::new(command),
        enabled: true,
        protected_system: false,
    }
}

#[test]
fn test_key_stroke_normalization_and_canonical_notation() {
    let ctrl_shift = ModifierMask::ctrl().union(ModifierMask::shift());
    assert!(ctrl_shift.contains(ModifierMask::ctrl()));
    assert!(ctrl_shift.contains(ModifierMask::shift()));
    assert!(!ctrl_shift.contains(ModifierMask::alt()));
    assert_eq!(ctrl_shift.bits(), 0b0011);
    assert_eq!(ModifierMask::from_bits(0b1111_1111).bits(), 0b1111);

    let k_stroke = must_stroke(KeyCode::Char('k'), ctrl_shift);
    assert_eq!(k_stroke.code(), KeyCode::Char('K'));
    assert_eq!(k_stroke.modifiers(), ctrl_shift);
    assert_eq!(k_stroke.canonical_notation(), "Ctrl+Shift+K");
    assert!(!k_stroke.is_text_input_sensitive());

    let plain_a = must_stroke(KeyCode::Char('a'), ModifierMask::none());
    assert_eq!(plain_a.canonical_notation(), "A");
    assert!(plain_a.is_text_input_sensitive());

    let all_mods = ModifierMask::ctrl()
        .union(ModifierMask::shift())
        .union(ModifierMask::alt())
        .union(ModifierMask::meta());
    let f12 = must_stroke(KeyCode::F12, all_mods);
    assert_eq!(f12.canonical_notation(), "Ctrl+Shift+Alt+Meta+F12");

    let num = must_stroke(KeyCode::Numpad(15), ModifierMask::none());
    assert_eq!(num.canonical_notation(), "Num5");

    let invalid = KeyStroke::new(KeyCode::Char('\n'), ModifierMask::none());
    assert!(matches!(
        invalid,
        Err(KeymapSpecError::InvalidControlChar('\n'))
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("按键字符无效"));
    }
}

#[test]
fn test_all_key_code_labels_and_chord_limits() {
    let sample_codes = [
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::Space,
        KeyCode::Enter,
        KeyCode::Escape,
        KeyCode::Tab,
        KeyCode::Backspace,
        KeyCode::Delete,
        KeyCode::Insert,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::NumpadPlus,
        KeyCode::NumpadMinus,
        KeyCode::NumpadMultiply,
        KeyCode::NumpadDivide,
        KeyCode::NumpadEnter,
        KeyCode::NumpadDot,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::Semicolon,
        KeyCode::Quote,
        KeyCode::Minus,
        KeyCode::Equal,
        KeyCode::Backquote,
        KeyCode::MediaPlayPause,
        KeyCode::MediaStop,
        KeyCode::MediaNext,
        KeyCode::MediaPrev,
    ];
    for code in sample_codes {
        assert!(!code.canonical_label().is_empty());
    }

    assert!(matches!(
        ChordSequence::new(Vec::new()),
        Err(KeymapSpecError::EmptyChordSequence)
    ));

    let s = must_stroke(KeyCode::Char('x'), ModifierMask::ctrl());
    let too_long = ChordSequence::new(vec![s, s, s, s, s]);
    assert!(matches!(
        too_long,
        Err(KeymapSpecError::ChordTooLong {
            max_steps: 4,
            actual: 5
        })
    ));

    let short = ChordSequence::single(s);
    let long = match ChordSequence::new(vec![
        s,
        must_stroke(KeyCode::Char('y'), ModifierMask::none()),
    ]) {
        Ok(c) => c,
        Err(_) => {
            assert!(false, "两步和弦构造应当成功");
            return;
        }
    };
    assert!(short.is_proper_prefix_of(&long));
    assert!(!long.is_proper_prefix_of(&short));
    assert_eq!(long.canonical_notation(), "Ctrl+X Y");
}

#[test]
fn test_context_scope_hierarchy_and_clause_matching() {
    assert_eq!(ContextScope::Global.specificity_depth(), 0);
    assert_eq!(ContextScope::Arrangement.specificity_depth(), 1);
    assert_eq!(ContextScope::PianoRoll.specificity_depth(), 2);
    assert_eq!(ContextScope::PluginHost.specificity_depth(), 2);
    assert_eq!(ContextScope::TextInput.specificity_depth(), 2);

    assert_eq!(
        ContextScope::PianoRoll.ancestor_chain(),
        vec![
            ContextScope::PianoRoll,
            ContextScope::Arrangement,
            ContextScope::Global
        ]
    );
    assert_eq!(
        ContextScope::PianoRoll.distance_to_ancestor(ContextScope::Global),
        Some(2)
    );
    assert_eq!(
        ContextScope::PianoRoll.distance_to_ancestor(ContextScope::Mixer),
        None
    );
    assert!(ContextScope::Arrangement.scopes_overlap(ContextScope::AudioEditor));
    assert!(!ContextScope::PianoRoll.scopes_overlap(ContextScope::Mixer));

    for scope in [
        ContextScope::Global,
        ContextScope::Transport,
        ContextScope::Arrangement,
        ContextScope::Mixer,
        ContextScope::Browser,
        ContextScope::PianoRoll,
        ContextScope::AudioEditor,
        ContextScope::AutomationLane,
        ContextScope::ScoreEditor,
        ContextScope::PluginHost,
        ContextScope::ModalDialog,
        ContextScope::TextInput,
    ] {
        assert!(!scope.label_zh().is_empty());
    }

    let mut req = BTreeSet::new();
    req.insert(ContextPredicate::Playing);
    req.insert(ContextPredicate::SelectionNonEmpty);
    let mut forb = BTreeSet::new();
    forb.insert(ContextPredicate::Recording);

    let clause = match ContextClause::new(req.clone(), forb.clone()) {
        Ok(c) => c,
        Err(_) => {
            assert!(false, "无矛盾上下文谓词应当构造成功");
            return;
        }
    };
    assert_eq!(clause.specificity(), 3);
    assert_eq!(clause.required().len(), 2);
    assert_eq!(clause.forbidden().len(), 1);

    let state = ContextState::new(ContextScope::PianoRoll)
        .with_predicate(ContextPredicate::Playing)
        .with_predicate(ContextPredicate::SelectionNonEmpty);
    assert!(clause.matches(&state.active_predicates));

    let state_recording = state.clone().with_predicate(ContextPredicate::Recording);
    assert!(!clause.matches(&state_recording.active_predicates));

    let mut bad_forb = BTreeSet::new();
    bad_forb.insert(ContextPredicate::Playing);
    let bad_clause = ContextClause::new(req, bad_forb);
    assert!(matches!(
        bad_clause,
        Err(KeymapSpecError::ContradictoryContextClause(_))
    ));

    let predicates = [
        ContextPredicate::Playing,
        ContextPredicate::Recording,
        ContextPredicate::SelectionNonEmpty,
        ContextPredicate::LoopEnabled,
        ContextPredicate::MidiLearnActive,
        ContextPredicate::SnapEnabled,
        ContextPredicate::SoloActive,
        ContextPredicate::Custom(String::from("stem_split")),
    ];
    for pred in predicates {
        assert!(!pred.label().is_empty());
    }
}

#[test]
fn test_layer_vs_scope_arbitration_policies() {
    let space = must_stroke(KeyCode::Space, ModifierMask::none());
    let chord = ChordSequence::single(space);
    let context = ContextState::new(ContextScope::PianoRoll);

    let global_user = make_binding(
        "user.global.play",
        vec![space],
        ContextScope::Global,
        BindingLayer::UserCustom,
        "transport.toggle_play",
    );
    let piano_factory = make_binding(
        "factory.piano.audition",
        vec![space],
        ContextScope::PianoRoll,
        BindingLayer::FactoryDefault,
        "piano_roll.audition_selection",
    );

    let mut layer_first = match KeymapResolver::new(
        ArbitrationPolicy::PreferHigherLayerOverScope,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert_eq!(
        layer_first.arbitration_policy(),
        ArbitrationPolicy::PreferHigherLayerOverScope
    );
    assert!(layer_first.register_binding(global_user.clone()).is_ok());
    assert!(layer_first.register_binding(piano_factory.clone()).is_ok());

    match layer_first.resolve_chord_static(&chord, &context) {
        ResolutionOutcome::Matched {
            binding_id,
            shadowed_ids,
            ..
        } => {
            assert_eq!(binding_id, "user.global.play");
            assert_eq!(shadowed_ids, vec![String::from("factory.piano.audition")]);
        }
        other => assert!(false, "期望层级优先命中，实际为 {:?}", other),
    }

    let mut scope_first = match KeymapResolver::new(
        ArbitrationPolicy::PreferCloserScopeOverLayer,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(scope_first.register_binding(global_user).is_ok());
    assert!(scope_first.register_binding(piano_factory).is_ok());

    match scope_first.resolve_chord_static(&chord, &context) {
        ResolutionOutcome::Matched {
            binding_id,
            command_id,
            shadowed_ids,
            ..
        } => {
            assert_eq!(binding_id, "factory.piano.audition");
            assert_eq!(command_id, "piano_roll.audition_selection");
            assert_eq!(shadowed_ids, vec![String::from("user.global.play")]);
        }
        other => assert!(false, "期望作用域优先命中，实际为 {:?}", other),
    }
}

#[test]
fn test_strict_ambiguous_rejection_and_priority_bias_tiebreak() {
    let stroke = must_stroke(KeyCode::Char('q'), ModifierMask::ctrl());
    let chord = ChordSequence::single(stroke);
    let context = ContextState::new(ContextScope::Arrangement);

    let b1 = make_binding(
        "plugin.a.quantize",
        vec![stroke],
        ContextScope::Arrangement,
        BindingLayer::PluginExtension,
        "quantize.grid",
    );
    let b2 = make_binding(
        "plugin.b.quantize",
        vec![stroke],
        ContextScope::Arrangement,
        BindingLayer::PluginExtension,
        "quantize.groove",
    );

    let mut strict = match KeymapResolver::new(
        ArbitrationPolicy::StrictRejectAmbiguous,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(strict.register_binding(b1.clone()).is_ok());
    assert!(strict.register_binding(b2.clone()).is_ok());

    match strict.resolve_chord_static(&chord, &context) {
        ResolutionOutcome::Ambiguous {
            tied_binding_ids, ..
        } => {
            assert_eq!(
                tied_ids_sorted(tied_binding_ids),
                vec![
                    String::from("plugin.a.quantize"),
                    String::from("plugin.b.quantize")
                ]
            );
        }
        other => assert!(false, "严格模式下同权冲突应返回歧义，实际为 {:?}", other),
    }

    let mut b2_higher = b2;
    b2_higher.priority_bias = 5;
    let mut resolved = match KeymapResolver::new(
        ArbitrationPolicy::StrictRejectAmbiguous,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(resolved.register_binding(b1).is_ok());
    assert!(resolved.register_binding(b2_higher).is_ok());

    match resolved.resolve_chord_static(&chord, &context) {
        ResolutionOutcome::Matched { binding_id, .. } => {
            assert_eq!(binding_id, "plugin.b.quantize");
        }
        other => assert!(false, "高 priority_bias 应打破平局，实际为 {:?}", other),
    }
}

fn tied_ids_sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

#[test]
fn test_chord_sequence_state_machine_match_fallback_timeout_and_cancel() {
    let ctrl_k = must_stroke(KeyCode::Char('k'), ModifierMask::ctrl());
    let ctrl_c = must_stroke(KeyCode::Char('c'), ModifierMask::ctrl());
    let ctrl_z = must_stroke(KeyCode::Char('z'), ModifierMask::ctrl());
    let esc = must_stroke(KeyCode::Escape, ModifierMask::none());

    let single_k = make_binding(
        "arr.cut_line",
        vec![ctrl_k],
        ContextScope::Arrangement,
        BindingLayer::FactoryDefault,
        "edit.cut_line",
    );
    let mut chord_kc = make_binding(
        "arr.chord_comment",
        vec![ctrl_k, ctrl_c],
        ContextScope::Arrangement,
        BindingLayer::UserCustom,
        "marker.add_comment",
    );
    chord_kc.action = chord_kc
        .action
        .with_argument("section")
        .with_repeatable(true);

    let policy = ChordTimeoutPolicy {
        chord_timeout_ms: 800,
        prefix_shadow_mode: PrefixShadowMode::WaitForChordThenFallback,
        escape_cancels_pending: true,
    };
    let mut resolver =
        match KeymapResolver::new(ArbitrationPolicy::PreferCloserScopeOverLayer, policy) {
            Ok(r) => r,
            Err(_) => {
                assert!(false, "初始化解析器失败");
                return;
            }
        };
    assert_eq!(resolver.timeout_policy(), policy);
    assert!(resolver.register_binding(single_k).is_ok());
    assert!(resolver.register_binding(chord_kc).is_ok());

    let ctx = ContextState::new(ContextScope::Arrangement);

    let step1 = resolver.feed_stroke(ctrl_k, &ctx, 1000);
    assert!(matches!(
        step1,
        Ok(ResolutionOutcome::PendingChord {
            buffered_len: 1,
            remaining_ms: 800,
            candidate_count: 1,
            has_fallback: true
        })
    ));
    assert!(matches!(
        resolver.machine_state(),
        ChordMachineState::Pending { .. }
    ));

    let step2 = resolver.feed_stroke(ctrl_c, &ctx, 1200);
    match step2 {
        Ok(ResolutionOutcome::Matched {
            binding_id,
            command_id,
            argument,
            matched_chord,
            ..
        }) => {
            assert_eq!(binding_id, "arr.chord_comment");
            assert_eq!(command_id, "marker.add_comment");
            assert_eq!(argument, Some(String::from("section")));
            assert_eq!(matched_chord.canonical_notation(), "Ctrl+K Ctrl+C");
        }
        other => assert!(false, "两步和弦应精准命中，实际为 {:?}", other),
    }
    assert_eq!(*resolver.machine_state(), ChordMachineState::Idle);

    assert!(matches!(
        resolver.feed_stroke(ctrl_k, &ctx, 2000),
        Ok(ResolutionOutcome::PendingChord { .. })
    ));
    let timeout_out = resolver.tick_timeout(2800);
    assert!(matches!(
        timeout_out,
        Some(ResolutionOutcome::FallbackDispatched { ref binding_id, .. })
            if binding_id == "arr.cut_line"
    ));

    assert!(matches!(
        resolver.feed_stroke(ctrl_k, &ctx, 3000),
        Ok(ResolutionOutcome::PendingChord { .. })
    ));
    let mismatch_fallback = resolver.feed_stroke(ctrl_z, &ctx, 3100);
    assert!(matches!(
        mismatch_fallback,
        Ok(ResolutionOutcome::FallbackDispatched { ref binding_id, .. })
            if binding_id == "arr.cut_line"
    ));

    assert!(matches!(
        resolver.feed_stroke(ctrl_k, &ctx, 4000),
        Ok(ResolutionOutcome::PendingChord { .. })
    ));
    let cancel_out = resolver.feed_stroke(esc, &ctx, 4100);
    assert!(matches!(
        cancel_out,
        Ok(ResolutionOutcome::Cancelled {
            cleared_strokes: 1,
            ..
        })
    ));
    assert!(resolver.cancel_pending().is_none());

    let non_monotonic = resolver.feed_stroke(ctrl_k, &ctx, 3999);
    assert!(matches!(
        non_monotonic,
        Err(KeymapSpecError::NonMonotonicTimestamp {
            previous_ms: 4100,
            current_ms: 3999
        })
    ));
    assert!(!resolver.audit_history().is_empty());
}

#[test]
fn test_prefix_shadow_modes_and_text_input_passthrough() {
    let ctrl_g = must_stroke(KeyCode::Char('g'), ModifierMask::ctrl());
    let ctrl_h = must_stroke(KeyCode::Char('h'), ModifierMask::ctrl());
    let plain_m = must_stroke(KeyCode::Char('m'), ModifierMask::none());

    let b_single = make_binding(
        "single.g",
        vec![ctrl_g],
        ContextScope::Global,
        BindingLayer::FactoryDefault,
        "view.grid",
    );
    let b_chord = make_binding(
        "chord.gh",
        vec![ctrl_g, ctrl_h],
        ContextScope::Global,
        BindingLayer::FactoryDefault,
        "view.grid_half",
    );

    let mut immediate_resolver = match KeymapResolver::new(
        ArbitrationPolicy::PreferHigherLayerOverScope,
        ChordTimeoutPolicy {
            chord_timeout_ms: 1000,
            prefix_shadow_mode: PrefixShadowMode::ImmediateSingleStrokeWins,
            escape_cancels_pending: true,
        },
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(
        immediate_resolver
            .register_binding(b_single.clone())
            .is_ok()
    );
    assert!(immediate_resolver.register_binding(b_chord.clone()).is_ok());
    let ctx = ContextState::new(ContextScope::Global);
    assert!(matches!(
        immediate_resolver.feed_stroke(ctrl_g, &ctx, 100),
        Ok(ResolutionOutcome::Matched { ref binding_id, .. }) if binding_id == "single.g"
    ));

    let mut reject_resolver = match KeymapResolver::new(
        ArbitrationPolicy::PreferHigherLayerOverScope,
        ChordTimeoutPolicy {
            chord_timeout_ms: 1000,
            prefix_shadow_mode: PrefixShadowMode::RejectPrefixShadow,
            escape_cancels_pending: true,
        },
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(reject_resolver.register_binding(b_single).is_ok());
    assert!(reject_resolver.register_binding(b_chord).is_ok());
    assert!(matches!(
        reject_resolver.feed_stroke(ctrl_g, &ctx, 100),
        Ok(ResolutionOutcome::Ambiguous { .. })
    ));

    let mut mute_binding = make_binding(
        "mixer.mute",
        vec![plain_m],
        ContextScope::Global,
        BindingLayer::FactoryDefault,
        "track.toggle_mute",
    );
    let mut text_resolver = match KeymapResolver::new(
        ArbitrationPolicy::PreferCloserScopeOverLayer,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(text_resolver.register_binding(mute_binding.clone()).is_ok());
    let text_ctx = ContextState::new(ContextScope::Arrangement)
        .with_modal(true)
        .with_text_input(true);
    assert_eq!(text_ctx.effective_scope(), ContextScope::TextInput);
    assert!(matches!(
        text_resolver.feed_stroke(plain_m, &text_ctx, 200),
        Ok(ResolutionOutcome::PassThroughToTextInput { .. })
    ));

    mute_binding.binding_id = String::from("mixer.mute_forced");
    mute_binding.action = mute_binding.action.with_block_text_input_passthrough(true);
    assert!(text_resolver.register_binding(mute_binding).is_ok());
    let audit = text_resolver.audit_conflicts();
    assert!(
        audit
            .reports
            .iter()
            .any(|r| r.kind == ConflictKind::TextInputHijack)
    );
}

#[test]
fn test_protected_system_binding_audit_diff_and_error_display() {
    let bad_policy = ChordTimeoutPolicy {
        chord_timeout_ms: 50,
        prefix_shadow_mode: PrefixShadowMode::WaitForChordThenFallback,
        escape_cancels_pending: true,
    };
    assert!(matches!(
        KeymapResolver::new(ArbitrationPolicy::PreferHigherLayerOverScope, bad_policy),
        Err(KeymapSpecError::InvalidTimeoutMs {
            min_ms: 150,
            max_ms: 5000,
            actual_ms: 50
        })
    ));

    let mut base = match KeymapResolver::new(
        ArbitrationPolicy::PreferHigherLayerOverScope,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };

    let ctrl_s = must_stroke(KeyCode::Char('s'), ModifierMask::ctrl());
    let ctrl_a = must_stroke(KeyCode::Char('a'), ModifierMask::ctrl());

    let mut protected_save = make_binding(
        "sys.save",
        vec![ctrl_s],
        ContextScope::Global,
        BindingLayer::FactoryDefault,
        "project.save",
    );
    protected_save.protected_system = true;
    assert!(base.register_binding(protected_save.clone()).is_ok());
    assert_eq!(base.binding_count(), 1);
    assert!(base.get_binding("sys.save").is_some());

    let user_override = make_binding(
        "user.save_hijack",
        vec![ctrl_s],
        ContextScope::Global,
        BindingLayer::UserCustom,
        "custom.noop",
    );
    assert!(matches!(
        base.register_binding(user_override),
        Err(KeymapSpecError::ProtectedBindingLocked(_))
    ));
    assert!(matches!(
        base.unregister_binding("sys.save"),
        Err(KeymapSpecError::ProtectedBindingLocked(_))
    ));
    assert!(matches!(
        base.set_binding_enabled("sys.save", false),
        Err(KeymapSpecError::ProtectedBindingLocked(_))
    ));

    let a11y_override = make_binding(
        "a11y.save",
        vec![ctrl_s],
        ContextScope::Global,
        BindingLayer::AccessibilityLock,
        "project.save_accessible",
    );
    assert!(base.register_binding(a11y_override).is_ok());

    let b_select = make_binding(
        "arr.select_all",
        vec![ctrl_a],
        ContextScope::Arrangement,
        BindingLayer::DawPreset,
        "selection.all",
    );
    let b_select_dup = make_binding(
        "arr.select_all_dup",
        vec![ctrl_a],
        ContextScope::Arrangement,
        BindingLayer::DawPreset,
        "selection.all_v2",
    );
    assert!(base.register_binding(b_select.clone()).is_ok());
    assert!(base.register_binding(b_select_dup).is_ok());

    let summary = base.audit_conflicts();
    assert_eq!(summary.total_bindings, 4);
    assert_eq!(summary.enabled_bindings, 4);
    assert!(summary.error_count() >= 1);
    assert!(!summary.is_clean_for_release());
    assert!(summary.info_count() >= 1);
    assert_eq!(summary.warning_count(), 0);
    assert!(
        summary.reports.iter().any(
            |r| r.kind == ConflictKind::ExactDuplicate && r.severity == ConflictSeverity::Error
        )
    );
    assert!(
        summary
            .reports
            .iter()
            .any(|r| r.kind == ConflictKind::LayerShadowing)
    );

    assert!(
        base.set_binding_enabled("arr.select_all_dup", false)
            .is_ok()
    );
    assert!(base.unregister_binding("arr.select_all_dup").is_ok());
    assert!(matches!(
        base.unregister_binding("missing.id"),
        Err(KeymapSpecError::BindingNotFound(_))
    ));

    let table = base.export_canonical_table();
    assert_eq!(table.len(), 3);

    let mut other = match KeymapResolver::new(
        ArbitrationPolicy::PreferHigherLayerOverScope,
        ChordTimeoutPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "初始化解析器失败");
            return;
        }
    };
    assert!(other.register_binding(protected_save).is_ok());
    let mut modified_select = b_select;
    modified_select.priority_bias = 10;
    assert!(other.register_binding(modified_select).is_ok());
    let added = make_binding(
        "mixer.solo",
        vec![must_stroke(KeyCode::Char('s'), ModifierMask::alt())],
        ContextScope::Mixer,
        BindingLayer::ProjectOverride,
        "track.solo",
    );
    assert!(other.register_binding(added).is_ok());

    let diff = base.diff_keymap(&other);
    assert!(!diff.is_empty());
    assert!(diff.added_ids.contains("mixer.solo"));
    assert!(diff.removed_ids.contains("a11y.save"));
    assert!(diff.modified_ids.contains("arr.select_all"));

    let empty_id_err = KeyBinding {
        binding_id: String::new(),
        chord: ChordSequence::single(ctrl_a),
        scope: ContextScope::Global,
        clause: ContextClause::unconditional(),
        layer: BindingLayer::FactoryDefault,
        priority_bias: 0,
        action: BindingAction::new("cmd"),
        enabled: true,
        protected_system: false,
    }
    .validate();
    assert!(matches!(empty_id_err, Err(KeymapSpecError::EmptyBindingId)));

    let empty_cmd_err = make_binding(
        "bad.cmd",
        vec![ctrl_a],
        ContextScope::Global,
        BindingLayer::FactoryDefault,
        "   ",
    )
    .validate();
    assert!(matches!(
        empty_cmd_err,
        Err(KeymapSpecError::EmptyCommandId(_))
    ));

    let all_errors = [
        KeymapSpecError::EmptyBindingId,
        KeymapSpecError::DuplicateBindingId(String::from("dup")),
        KeymapSpecError::BindingNotFound(String::from("nf")),
        KeymapSpecError::EmptyCommandId(String::from("ec")),
        KeymapSpecError::EmptyChordSequence,
        KeymapSpecError::ChordTooLong {
            max_steps: 4,
            actual: 6,
        },
        KeymapSpecError::InvalidControlChar('\t'),
        KeymapSpecError::ContradictoryContextClause(String::from("正在播放")),
        KeymapSpecError::InvalidTimeoutMs {
            min_ms: 150,
            max_ms: 5000,
            actual_ms: 10,
        },
        KeymapSpecError::ProtectedBindingLocked(String::from("sys.save")),
        KeymapSpecError::NonMonotonicTimestamp {
            previous_ms: 100,
            current_ms: 50,
        },
    ];
    for err in all_errors {
        assert!(!err.to_string().is_empty());
    }
}
