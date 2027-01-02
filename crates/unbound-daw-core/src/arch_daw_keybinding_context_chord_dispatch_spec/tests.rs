use super::{
    BindingSource, ConflictDetector, ConflictKind, ConflictSeverity, ContextNode, ContextRegistry,
    ContextScope, ContextState, DawKeybindingSpec, DispatchConfig, DispatchOutcome, KeyChord,
    KeyCode, KeyStroke, KeybindingEntry, KeybindingError, KeybindingTable, Modifiers,
    PlatformProfile, WhenExpr,
};

#[test]
fn parse_and_normalize_chords_across_platforms() {
    let win_chord = KeyChord::parse("primary+k primary+s", PlatformProfile::Windows, 4);
    assert!(win_chord.is_ok());
    if let Ok(chord) = win_chord {
        assert_eq!(chord.canonical_string(), "Ctrl+K Ctrl+S");
        assert_eq!(chord.len(), 2);
    }

    let mac_chord = KeyChord::parse("Primary+Shift+z", PlatformProfile::MacOs, 4);
    assert!(mac_chord.is_ok());
    if let Ok(chord) = mac_chord {
        assert_eq!(chord.canonical_string(), "Shift+Meta+Z");
        assert_eq!(chord.len(), 1);
    }

    let err_empty = KeyChord::parse("   ", PlatformProfile::Linux, 4);
    assert_eq!(err_empty, Err(KeybindingError::EmptyChordSequence));

    let err_long = KeyChord::parse("Ctrl+A Ctrl+B Ctrl+C", PlatformProfile::Linux, 2);
    assert!(matches!(
        err_long,
        Err(KeybindingError::ChordTooLong {
            actual: 3,
            max_allowed: 2
        })
    ));
}

#[test]
fn context_registry_inheritance_and_cycle_rejection() {
    let spec = DawKeybindingSpec::build_default(PlatformProfile::Windows);
    assert!(spec.is_ok());
    if let Ok(s) = spec {
        let chain = s.registry.resolve_chain("piano_roll");
        assert_eq!(
            chain,
            Ok(vec![
                String::from("piano_roll"),
                String::from("arrangement"),
                String::from("global"),
            ])
        );
        assert_eq!(
            s.registry.inheritance_distance("piano_roll", "global"),
            Some(2)
        );
        assert!(s.registry.is_same_or_ancestor("arrangement", "piano_roll"));
        assert!(!s.registry.is_same_or_ancestor("mixer", "piano_roll"));
    }

    let mut reg = ContextRegistry::new();
    let self_parent = ContextNode::new(
        "loop_ctx",
        Some(String::from("loop_ctx")),
        ContextScope::Custom(String::from("loop")),
        1,
        "自环上下文",
    );
    assert!(self_parent.is_ok());
    if let Ok(node) = self_parent {
        let res = reg.register(node);
        assert!(matches!(
            res,
            Err(KeybindingError::ContextCycleDetected { .. })
        ));
    }
}

#[test]
fn when_expr_parse_eval_and_mutual_exclusion() {
    let expr_a = WhenExpr::parse("has_selection && mode == 'notes' && !modal_active");
    assert!(expr_a.is_ok());
    let expr_b = WhenExpr::parse("mode == 'audio'");
    assert!(expr_b.is_ok());

    if let (Ok(a), Ok(b)) = (expr_a, expr_b) {
        let state = ContextState::new("piano_roll")
            .with_flag("has_selection")
            .with_var("mode", "notes")
            .with_modal_active(false);
        assert!(a.eval(&state));
        assert!(!b.eval(&state));
        assert!(a.is_mutually_exclusive_with(&b));
        assert!(a.specificity_score() > b.specificity_score());
    }

    let invalid = WhenExpr::parse("foo = 'bar'");
    assert!(matches!(invalid, Err(KeybindingError::InvalidWhenExpr(_))));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("=="));
    }
}

#[test]
fn conflict_detection_reports_duplicate_and_prefix_shadow() {
    let mut reg = ContextRegistry::new();
    let g = ContextNode::new("global", None, ContextScope::Global, 0, "全局");
    assert!(g.is_ok());
    if let Ok(node) = g {
        assert!(reg.register(node).is_ok());
    }

    let mut table = KeybindingTable::new();
    let c_save = KeyChord::parse("Ctrl+S", PlatformProfile::Windows, 4);
    let c_prefix = KeyChord::parse("Ctrl+K", PlatformProfile::Windows, 4);
    let c_long = KeyChord::parse("Ctrl+K Ctrl+C", PlatformProfile::Windows, 4);
    assert!(c_save.is_ok() && c_prefix.is_ok() && c_long.is_ok());

    if let (Ok(cs), Ok(cp), Ok(cl)) = (c_save, c_prefix, c_long) {
        if let Ok(e1) = KeybindingEntry::new("b1", "cmd.save_a", "global", cs.clone()) {
            assert!(table.register(e1, &reg).is_ok());
        }
        if let Ok(e2) = KeybindingEntry::new("b2", "cmd.save_b", "global", cs) {
            assert!(table.register(e2, &reg).is_ok());
        }
        if let Ok(e3) = KeybindingEntry::new("b3", "cmd.prefix", "global", cp) {
            assert!(table.register(e3, &reg).is_ok());
        }
        if let Ok(e4) = KeybindingEntry::new("b4", "cmd.comment", "global", cl) {
            assert!(table.register(e4, &reg).is_ok());
        }
    }

    let summary = ConflictDetector::analyze(&table, &reg);
    assert!(summary.has_errors());
    assert_eq!(summary.error_count, 1);
    assert_eq!(
        summary.counts_by_kind.get(&ConflictKind::ExactDuplicate),
        Some(&1)
    );
    assert_eq!(
        summary.counts_by_kind.get(&ConflictKind::PrefixShadow),
        Some(&1)
    );
    assert!(
        summary
            .records
            .iter()
            .any(|r| r.severity == ConflictSeverity::Error)
    );
    assert!(summary.render_report_zh().contains("完全重复绑定"));
}

#[test]
fn chord_dispatch_pending_execute_escape_and_timeout() {
    let spec_res = DawKeybindingSpec::build_default(PlatformProfile::Windows);
    assert!(spec_res.is_ok());
    let Ok(spec) = spec_res else {
        return;
    };
    let disp_res = spec.create_dispatcher();
    assert!(disp_res.is_ok());
    let Ok(mut dispatcher) = disp_res else {
        return;
    };

    let state = ContextState::new("arrangement").with_flag("has_selection");
    let k = KeyStroke::new(
        Modifiers {
            ctrl: true,
            ..Modifiers::none()
        },
        KeyCode::Alpha('K'),
    );
    let e = KeyStroke::new(
        Modifiers {
            ctrl: true,
            ..Modifiers::none()
        },
        KeyCode::Alpha('E'),
    );
    let esc = KeyStroke::new(Modifiers::none(), KeyCode::Escape);

    let first = dispatcher.handle_key(k, 100, &spec.table, &spec.registry, &state);
    assert!(matches!(
        first,
        DispatchOutcome::PendingChord {
            candidate_count: 2,
            ..
        }
    ));

    let second = dispatcher.handle_key(e, 300, &spec.table, &spec.registry, &state);
    assert!(matches!(
        second,
        DispatchOutcome::Executed {
            ref command_id,
            matched_via_fallback: false,
            ..
        } if command_id == "export.stems"
    ));

    let p2 = dispatcher.handle_key(k, 1000, &spec.table, &spec.registry, &state);
    assert!(matches!(p2, DispatchOutcome::PendingChord { .. }));
    let cancelled = dispatcher.handle_key(esc, 1200, &spec.table, &spec.registry, &state);
    assert!(matches!(
        cancelled,
        DispatchOutcome::CancelledByEscape { .. }
    ));

    let p3 = dispatcher.handle_key(k, 2000, &spec.table, &spec.registry, &state);
    assert!(matches!(p3, DispatchOutcome::PendingChord { .. }));
    let timed_out = dispatcher.poll_timeout(4000, &spec.table, &spec.registry, &state);
    assert!(matches!(timed_out, Some(DispatchOutcome::TimedOut { .. })));
    assert!(dispatcher.pending().is_none());
}

#[test]
fn precedence_text_input_modal_and_repeat_guards() {
    let spec_res = DawKeybindingSpec::build_default(PlatformProfile::Windows);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };

    let s_chord = KeyChord::parse("S", PlatformProfile::Windows, 4);
    assert!(s_chord.is_ok());
    if let Ok(chord) = s_chord {
        if let Ok(override_entry) =
            KeybindingEntry::new("user.override_s", "custom.slice_pro", "piano_roll", chord)
        {
            let entry = override_entry
                .with_source(BindingSource::UserOverride)
                .with_priority(200);
            assert!(spec.table.register(entry, &spec.registry).is_ok());
        }
    }

    let disp_res = spec.create_dispatcher();
    assert!(disp_res.is_ok());
    let Ok(mut dispatcher) = disp_res else {
        return;
    };

    let piano_state = ContextState::new("piano_roll").with_flag("has_selection");
    let s_key = KeyStroke::new(Modifiers::none(), KeyCode::Alpha('S'));
    let out = dispatcher.handle_key(s_key, 100, &spec.table, &spec.registry, &piano_state);
    assert!(matches!(
        out,
        DispatchOutcome::Executed {
            ref command_id,
            ..
        } if command_id == "custom.slice_pro"
    ));

    let repeat_out = dispatcher.handle_key(
        s_key.with_repeat(true),
        150,
        &spec.table,
        &spec.registry,
        &piano_state,
    );
    assert!(matches!(repeat_out, DispatchOutcome::IgnoredRepeat { .. }));

    let text_state = ContextState::new("text_input").with_text_input_focused(true);
    let text_out = dispatcher.handle_key(s_key, 200, &spec.table, &spec.registry, &text_state);
    assert!(matches!(
        text_out,
        DispatchOutcome::PassedThroughToTextInput { .. }
    ));

    let modal_state = ContextState::new("modal_dialog").with_modal_active(true);
    let r_key = KeyStroke::new(Modifiers::none(), KeyCode::Alpha('R'));
    let modal_block = dispatcher.handle_key(r_key, 300, &spec.table, &spec.registry, &modal_state);
    assert!(matches!(
        modal_block,
        DispatchOutcome::BlockedByModal { .. }
    ));

    let ctrl_s = KeyStroke::new(
        Modifiers {
            ctrl: true,
            ..Modifiers::none()
        },
        KeyCode::Alpha('S'),
    );
    let modal_bypass =
        dispatcher.handle_key(ctrl_s, 350, &spec.table, &spec.registry, &modal_state);
    assert!(matches!(
        modal_bypass,
        DispatchOutcome::Executed {
            ref command_id,
            ..
        } if command_id == "project.save"
    ));
}

#[test]
fn canonical_roundtrip_and_deterministic_digest() {
    let spec_res = DawKeybindingSpec::build_default(PlatformProfile::Windows);
    assert!(spec_res.is_ok());
    let Ok(spec) = spec_res else {
        return;
    };

    let exported = spec.table.export_canonical_lines();
    let reimported = KeybindingTable::import_canonical_lines(
        &exported,
        &spec.registry,
        PlatformProfile::Windows,
        spec.config.max_chord_strokes,
    );
    assert!(reimported.is_ok());
    if let Ok(re_table) = reimported {
        assert_eq!(re_table.len(), spec.table.len());
        assert_eq!(
            re_table.compute_digest_fnv1a64(),
            spec.table.compute_digest_fnv1a64()
        );
        assert!(re_table.render_summary_zh().contains("确定性指纹"));
    }

    let bad_cfg = DispatchConfig {
        chord_timeout_ms: 10,
        ..DispatchConfig::new(PlatformProfile::Linux)
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(KeybindingError::InvalidTimeoutMs(10))
    ));
}
