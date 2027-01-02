use super::{
    BindingRule, BindingSource, ChordDispatchOutcome, ChordDispatcher, ConflictKind,
    ConflictResolutionStrategy, ConflictSeverity, ContextScope, KeyChord, KeyCode, KeyModifier,
    KeyStroke, KeymapPolicy, KeymapRegistry, KeymapSpecError, diff_keymaps,
};
use std::collections::BTreeSet;

fn stroke(modifiers: &[KeyModifier], key: KeyCode) -> KeyStroke {
    let mut set = BTreeSet::new();
    for modifier in modifiers {
        set.insert(*modifier);
    }
    match KeyStroke::new(set, key) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "测试构造按键失败：{err}");
            loop {}
        }
    }
}

fn chord(strokes: Vec<KeyStroke>) -> KeyChord {
    match KeyChord::new(strokes, 4) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "测试构造和弦失败：{err}");
            loop {}
        }
    }
}

fn make_rule(
    binding_id: &str,
    command_id: &str,
    key_chord: KeyChord,
    scope: ContextScope,
    source: BindingSource,
    priority_weight: u32,
) -> BindingRule {
    BindingRule {
        binding_id: binding_id.to_string(),
        command_id: command_id.to_string(),
        chord: key_chord,
        scope,
        source,
        priority_weight,
        repeatable: false,
        enabled: true,
    }
}

#[test]
fn test_key_normalization_and_signature() {
    let lower = stroke(&[KeyModifier::Shift, KeyModifier::Ctrl], KeyCode::Char('k'));
    let upper = stroke(&[KeyModifier::Ctrl, KeyModifier::Shift], KeyCode::Char('K'));
    assert_eq!(lower, upper);
    assert_eq!(lower.signature(), "Ctrl+Shift+K");
    assert_eq!(lower.key(), KeyCode::Char('K'));

    let err_char = KeyStroke::single(KeyCode::Char('1'));
    assert_eq!(err_char, Err(KeymapSpecError::InvalidKeyCharacter('1')));
    assert!(
        err_char
            .err()
            .map_or(false, |e| e.to_string().contains("不支持的字母按键字符"))
    );

    let err_digit = KeyStroke::single(KeyCode::Digit(12));
    assert_eq!(err_digit, Err(KeymapSpecError::InvalidDigitKey(12)));

    let err_fn = KeyStroke::single(KeyCode::Function(0));
    assert_eq!(err_fn, Err(KeymapSpecError::InvalidFunctionKey(0)));

    let fn_key = stroke(&[KeyModifier::Alt], KeyCode::Function(12));
    assert_eq!(fn_key.signature(), "Alt+F12");

    let special_keys = [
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
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::Minus,
        KeyCode::Equals,
        KeyCode::LeftBracket,
        KeyCode::RightBracket,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::Semicolon,
        KeyCode::Quote,
        KeyCode::Backquote,
        KeyCode::Backslash,
    ];
    for key in special_keys {
        let single = stroke(&[], key);
        assert!(!single.signature().is_empty());
    }
}

#[test]
fn test_chord_validation_and_prefix_logic() {
    assert_eq!(
        KeyChord::new(Vec::new(), 4),
        Err(KeymapSpecError::EmptyChord)
    );
    let k = stroke(&[KeyModifier::Ctrl], KeyCode::Char('k'));
    let s = stroke(&[KeyModifier::Ctrl], KeyCode::Char('s'));
    let c1 = chord(vec![k.clone()]);
    let c2 = chord(vec![k.clone(), s]);
    assert!(c1.is_strict_prefix_of(&c2));
    assert!(!c2.is_strict_prefix_of(&c1));
    assert!(!c1.is_strict_prefix_of(&c1));
    assert_eq!(c2.signature(), "Ctrl+K -> Ctrl+S");

    let too_long = KeyChord::new(vec![k.clone(), k.clone(), k], 2);
    assert_eq!(
        too_long,
        Err(KeymapSpecError::ChordTooLong {
            max_steps: 2,
            actual_steps: 3
        })
    );
}

#[test]
fn test_scope_ancestry_and_display() {
    assert_eq!(
        ContextScope::PianoRoll.ancestry(),
        vec![
            ContextScope::PianoRoll,
            ContextScope::Arrangement,
            ContextScope::Global
        ]
    );
    assert_eq!(ContextScope::PianoRoll.depth(), 2);
    assert!(ContextScope::PianoRoll.is_descendant_of(ContextScope::Global));
    assert!(ContextScope::PluginRack.is_descendant_of(ContextScope::Mixer));
    assert!(!ContextScope::Mixer.is_descendant_of(ContextScope::Mixer));
    assert!(!ContextScope::Browser.is_descendant_of(ContextScope::Arrangement));

    let all_scopes = [
        ContextScope::Global,
        ContextScope::Arrangement,
        ContextScope::PianoRoll,
        ContextScope::AudioEditor,
        ContextScope::AutomationLane,
        ContextScope::Mixer,
        ContextScope::PluginRack,
        ContextScope::Browser,
        ContextScope::Transport,
        ContextScope::ModalDialog,
    ];
    for scope in all_scopes {
        assert!(!scope.display_name().is_empty());
    }
}

#[test]
fn test_policy_validation_and_error_messages() {
    let mut policy = KeymapPolicy::default_daw_policy();
    assert_eq!(policy.validate(), Ok(()));

    policy.max_chord_steps = 0;
    assert_eq!(
        policy.validate(),
        Err(KeymapSpecError::InvalidMaxChordSteps {
            min_steps: 1,
            max_steps: 8,
            actual_steps: 0
        })
    );

    policy.max_chord_steps = 4;
    policy.chord_timeout_ms = 50;
    assert_eq!(
        policy.validate(),
        Err(KeymapSpecError::InvalidChordTimeout {
            min_ms: 100,
            max_ms: 5_000,
            actual_ms: 50
        })
    );

    let errors = [
        KeymapSpecError::EmptyBindingId,
        KeymapSpecError::EmptyCommandId,
        KeymapSpecError::EmptyChord,
        KeymapSpecError::ChordTooLong {
            max_steps: 4,
            actual_steps: 5,
        },
        KeymapSpecError::InvalidKeyCharacter('?'),
        KeymapSpecError::InvalidDigitKey(10),
        KeymapSpecError::InvalidFunctionKey(25),
        KeymapSpecError::InvalidMaxChordSteps {
            min_steps: 1,
            max_steps: 8,
            actual_steps: 9,
        },
        KeymapSpecError::InvalidChordTimeout {
            min_ms: 100,
            max_ms: 5_000,
            actual_ms: 20,
        },
        KeymapSpecError::DuplicateBindingId("b1".to_string()),
        KeymapSpecError::ReservedChordViolation {
            binding_id: "b1".to_string(),
            chord_signature: "Alt+F4".to_string(),
        },
        KeymapSpecError::UnresolvedConflicts(2),
        KeymapSpecError::UnknownBindingId("b9".to_string()),
    ];
    for err in errors {
        let rendered = err.to_string();
        assert!(!rendered.is_empty());
        assert!(rendered.chars().any(|ch| !ch.is_ascii()));
    }
}

#[test]
fn test_conflict_detection_and_compilation_gates() {
    let policy = KeymapPolicy::default_daw_policy();
    let mut registry = match KeymapRegistry::new(policy) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化注册表失败：{err}");
            return;
        }
    };

    let reserved = chord(vec![stroke(&[KeyModifier::Alt], KeyCode::Function(4))]);
    registry.reserve_chord(&reserved);
    assert!(registry.reserved_signatures().contains("Alt+F4"));

    let reserved_err = registry.register(make_rule(
        "quit_override",
        "daw.app.quit",
        reserved,
        ContextScope::Global,
        BindingSource::UserOverride,
        10,
    ));
    assert_eq!(
        reserved_err,
        Err(KeymapSpecError::ReservedChordViolation {
            binding_id: "quit_override".to_string(),
            chord_signature: "Alt+F4".to_string()
        })
    );

    let play_chord = chord(vec![stroke(&[], KeyCode::Space)]);
    assert_eq!(
        registry.register(make_rule(
            "transport_play_default",
            "transport.toggle_play",
            play_chord.clone(),
            ContextScope::Global,
            BindingSource::SystemDefault,
            10
        )),
        Ok(())
    );
    assert_eq!(
        registry.register(make_rule(
            "transport_play_user",
            "transport.play_from_cursor",
            play_chord.clone(),
            ContextScope::Global,
            BindingSource::UserOverride,
            10
        )),
        Ok(())
    );

    assert_eq!(
        registry.register(make_rule(
            "piano_play_override",
            "piano_roll.audition_selected",
            play_chord,
            ContextScope::PianoRoll,
            BindingSource::FactoryPreset,
            20
        )),
        Ok(())
    );

    let audit = registry.audit();
    assert_eq!(audit.total_bindings, 3);
    assert_eq!(audit.enabled_bindings, 3);
    assert_eq!(audit.disabled_bindings, 0);
    assert!(audit.is_deployable);
    assert_eq!(audit.warning_count, 1);
    assert_eq!(audit.info_count, 2);
    assert!(audit.conflicts.iter().any(|c| {
        c.kind == ConflictKind::ExactDuplicate
            && c.severity == ConflictSeverity::Warning
            && c.recommended_strategy == ConflictResolutionStrategy::PreferHigherSource
    }));
    assert!(audit.conflicts.iter().any(|c| {
        c.kind == ConflictKind::ScopeOverride
            && c.severity == ConflictSeverity::Info
            && c.recommended_strategy == ConflictResolutionStrategy::PreferSpecificScope
    }));

    let compiled = match registry.compile() {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "编译映射表失败：{err}");
            return;
        }
    };

    let global_hit = compiled.lookup_exact(ContextScope::Global, &[stroke(&[], KeyCode::Space)]);
    assert_eq!(
        global_hit.map(|r| r.binding_id.as_str()),
        Some("transport_play_user")
    );
    let piano_hit = compiled.lookup_exact(ContextScope::PianoRoll, &[stroke(&[], KeyCode::Space)]);
    assert_eq!(
        piano_hit.map(|r| r.binding_id.as_str()),
        Some("piano_play_override")
    );
    let mixer_hit = compiled.lookup_exact(ContextScope::Mixer, &[stroke(&[], KeyCode::Space)]);
    assert_eq!(
        mixer_hit.map(|r| r.binding_id.as_str()),
        Some("transport_play_user")
    );
}

#[test]
fn test_chord_dispatcher_prefix_timeout_and_cancel() {
    let policy = KeymapPolicy::default_daw_policy();
    let mut registry = match KeymapRegistry::new(policy) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化注册表失败：{err}");
            return;
        }
    };

    let k = stroke(&[KeyModifier::Ctrl], KeyCode::Char('k'));
    let s = stroke(&[KeyModifier::Ctrl], KeyCode::Char('s'));
    let c = stroke(&[KeyModifier::Ctrl], KeyCode::Char('c'));

    assert_eq!(
        registry.register(make_rule(
            "chord_prefix_split",
            "clip.split_at_cursor",
            chord(vec![k.clone()]),
            ContextScope::Arrangement,
            BindingSource::FactoryPreset,
            10
        )),
        Ok(())
    );
    assert_eq!(
        registry.register(make_rule(
            "chord_save_template",
            "project.save_template",
            chord(vec![k.clone(), s.clone()]),
            ContextScope::Arrangement,
            BindingSource::FactoryPreset,
            10
        )),
        Ok(())
    );
    assert_eq!(
        registry.register(make_rule(
            "chord_consolidate",
            "clip.consolidate",
            chord(vec![k.clone(), c]),
            ContextScope::Arrangement,
            BindingSource::FactoryPreset,
            10
        )),
        Ok(())
    );

    let audit = registry.audit();
    assert!(
        audit
            .conflicts
            .iter()
            .any(|item| item.kind == ConflictKind::PrefixShadow)
    );
    assert!(audit.is_deployable);

    let compiled = match registry.compile() {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "编译映射表失败：{err}");
            return;
        }
    };

    let mut dispatcher = ChordDispatcher::default();
    assert_eq!(dispatcher.pending_len(), 0);

    let first = dispatcher.push_stroke(&compiled, ContextScope::Arrangement, k.clone());
    assert_eq!(
        first,
        ChordDispatchOutcome::PendingPrefix {
            entered: vec!["Ctrl+K".to_string()],
            candidate_count: 2,
            timeout_ms: 800
        }
    );

    let second = dispatcher.push_stroke(&compiled, ContextScope::Arrangement, s);
    assert_eq!(
        second,
        ChordDispatchOutcome::Matched {
            binding_id: "chord_save_template".to_string(),
            command_id: "project.save_template".to_string(),
            matched_scope: ContextScope::Arrangement,
            chord_signature: "Ctrl+K -> Ctrl+S".to_string()
        }
    );
    assert_eq!(dispatcher.pending_len(), 0);

    let _ = dispatcher.push_stroke(&compiled, ContextScope::Arrangement, k.clone());
    let still_pending = dispatcher.flush_timeout(&compiled, 400);
    assert_eq!(
        still_pending,
        ChordDispatchOutcome::PendingPrefix {
            entered: vec!["Ctrl+K".to_string()],
            candidate_count: 2,
            timeout_ms: 400
        }
    );

    let fallback = dispatcher.flush_timeout(&compiled, 800);
    assert_eq!(
        fallback,
        ChordDispatchOutcome::TimedOutFallback {
            binding_id: "chord_prefix_split".to_string(),
            command_id: "clip.split_at_cursor".to_string(),
            matched_scope: ContextScope::Arrangement,
            chord_signature: "Ctrl+K".to_string()
        }
    );

    let _ = dispatcher.push_stroke(&compiled, ContextScope::Arrangement, k);
    let cancelled = dispatcher.push_stroke(
        &compiled,
        ContextScope::Arrangement,
        stroke(&[], KeyCode::Escape),
    );
    assert_eq!(cancelled, ChordDispatchOutcome::Cancelled);
    assert_eq!(dispatcher.pending_len(), 0);

    let miss = dispatcher.push_stroke(
        &compiled,
        ContextScope::Arrangement,
        stroke(&[], KeyCode::Char('z')),
    );
    assert_eq!(miss, ChordDispatchOutcome::NoMatch);
}

#[test]
fn test_registry_mutation_blocking_conflict_and_diff() {
    let mut base = match KeymapRegistry::new(KeymapPolicy::default_daw_policy()) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化基线注册表失败：{err}");
            return;
        }
    };
    let mut target = base.clone();

    let r1 = make_rule(
        "b1",
        "track.mute",
        chord(vec![stroke(&[], KeyCode::Char('m'))]),
        ContextScope::Mixer,
        BindingSource::FactoryPreset,
        10,
    );
    let r2 = make_rule(
        "b2",
        "track.solo",
        chord(vec![stroke(&[], KeyCode::Char('m'))]),
        ContextScope::Mixer,
        BindingSource::FactoryPreset,
        10,
    );
    let r3 = make_rule(
        "b3",
        "track.arm",
        chord(vec![stroke(&[], KeyCode::Char('r'))]),
        ContextScope::Mixer,
        BindingSource::AccessibilityProfile,
        15,
    );

    assert_eq!(base.register(r1.clone()), Ok(()));
    assert_eq!(target.register(r1), Ok(()));
    assert_eq!(target.register(r2), Ok(()));
    assert_eq!(target.register(r3), Ok(()));
    assert_eq!(
        target.compile(),
        Err(KeymapSpecError::UnresolvedConflicts(1))
    );

    assert_eq!(target.set_enabled("b2", false), Ok(()));
    let audit = target.audit();
    assert!(audit.is_deployable);
    assert_eq!(audit.disabled_bindings, 1);

    assert_eq!(
        target.remove("b2").map(|r| r.binding_id),
        Ok("b2".to_string())
    );
    assert_eq!(
        target.remove("missing"),
        Err(KeymapSpecError::UnknownBindingId("missing".to_string()))
    );

    assert_eq!(target.set_enabled("b1", false), Ok(()));
    let diff = diff_keymaps(&base, &target);
    assert!(diff.added_binding_ids.contains("b3"));
    assert!(diff.changed_binding_ids.contains("b1"));
    assert!(diff.removed_binding_ids.is_empty());

    assert_eq!(BindingSource::SystemDefault.display_name(), "系统默认");
    assert_eq!(BindingSource::PluginInjected.display_name(), "插件注入");
    assert_eq!(BindingSource::FactoryPreset.display_name(), "出厂预设");
    assert_eq!(
        BindingSource::AccessibilityProfile.display_name(),
        "无障碍配置"
    );
    assert_eq!(BindingSource::UserOverride.display_name(), "用户覆盖");
}
