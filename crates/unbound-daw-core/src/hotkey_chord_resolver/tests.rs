use crate::hotkey_chord_resolver::{
    BindingTarget, ChordConflict, ConflictKind, HOTKEY_CHORD_SCHEMA_VERSION,
    HOTKEY_CHORD_STORAGE_KEY, HotkeyBinding, HotkeyChordError, HotkeyChordResolver, KeyChord,
    KeyStroke, MAX_BINDINGS, MAX_CHORD_LEN, ModifierFlags, ResolveResult,
};

fn make_binding(
    id: &str,
    scope: &str,
    priority: i32,
    chord_text: &str,
    target: BindingTarget,
) -> Result<HotkeyBinding, HotkeyChordError> {
    Ok(HotkeyBinding {
        id: id.to_string(),
        scope: scope.to_string(),
        priority,
        chord: KeyChord::parse(chord_text)?,
        target,
        enabled: true,
    })
}

#[test]
fn modifier_and_key_normalization() -> Result<(), HotkeyChordError> {
    let a = KeyStroke::parse("control + option + shift + Esc")?;
    let b = KeyStroke::parse("Shift+Alt+Ctrl+escape")?;
    assert_eq!(a, b);
    assert_eq!(a.canonical_string(), "Ctrl+Shift+Alt+escape");

    let cmd = KeyStroke::parse("cmd+S")?;
    let meta = KeyStroke::parse("SUPER+s")?;
    assert_eq!(cmd, meta);
    assert_eq!(cmd.canonical_string(), "Meta+S");

    let err_bits = ModifierFlags::from_bits(0b1000_0001);
    assert_eq!(err_bits, Err(HotkeyChordError::InvalidModifierBits(0x81)));

    let err_mod = KeyStroke::parse("hyper+a");
    assert_eq!(
        err_mod,
        Err(HotkeyChordError::UnknownModifier("hyper".to_string()))
    );
    Ok(())
}

#[test]
fn single_and_multi_step_chord_matching() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.insert_binding(make_binding(
        "save",
        "global",
        0,
        "Ctrl+S",
        BindingTarget::Command("file.save".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "comment",
        "global",
        0,
        "Ctrl+K Ctrl+C",
        BindingTarget::Macro("edit.comment".to_string()),
    )?)?;

    let saved = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+S")?, 100)?;
    assert_eq!(
        saved,
        ResolveResult::Matched {
            binding_id: "save".to_string(),
            target: BindingTarget::Command("file.save".to_string()),
        }
    );

    let pending = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+K")?, 200)?;
    assert_eq!(
        pending,
        ResolveResult::PendingPrefix {
            candidates: vec!["comment".to_string()],
        }
    );

    let matched = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+C")?, 500)?;
    assert_eq!(
        matched,
        ResolveResult::Matched {
            binding_id: "comment".to_string(),
            target: BindingTarget::Macro("edit.comment".to_string()),
        }
    );
    assert!(resolver.pending_buffer().is_empty());
    Ok(())
}

#[test]
fn scope_and_priority_arbitration() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.insert_binding(make_binding(
        "global_high",
        "global",
        100,
        "Space",
        BindingTarget::Command("transport.play".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "piano_low",
        "piano_roll",
        1,
        "Space",
        BindingTarget::Command("piano.preview".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "piano_higher",
        "PIANO_ROLL",
        5,
        "Space",
        BindingTarget::Command("piano.audition".to_string()),
    )?)?;

    let piano_result = resolver.feed_stroke("piano_roll", KeyStroke::parse("space")?, 10)?;
    assert_eq!(
        piano_result,
        ResolveResult::Matched {
            binding_id: "piano_higher".to_string(),
            target: BindingTarget::Command("piano.audition".to_string()),
        }
    );

    let mixer_result = resolver.feed_stroke("mixer", KeyStroke::parse("space")?, 20)?;
    assert_eq!(
        mixer_result,
        ResolveResult::Matched {
            binding_id: "global_high".to_string(),
            target: BindingTarget::Command("transport.play".to_string()),
        }
    );
    Ok(())
}

#[test]
fn chord_timeout_and_reset_behavior() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::with_timeout_ms(500)?;
    resolver.insert_binding(make_binding(
        "leader",
        "global",
        0,
        "Ctrl+G Ctrl+L",
        BindingTarget::Command("nav.goto_line".to_string()),
    )?)?;

    let p1 = resolver.feed_stroke("global", KeyStroke::parse("Ctrl+G")?, 1000)?;
    assert!(matches!(p1, ResolveResult::PendingPrefix { .. }));
    assert_eq!(resolver.pending_buffer().len(), 1);

    let timed_out = resolver.feed_stroke("global", KeyStroke::parse("Ctrl+L")?, 1501)?;
    assert_eq!(timed_out, ResolveResult::TimedOut);
    assert!(resolver.pending_buffer().is_empty());

    let p2 = resolver.feed_stroke("global", KeyStroke::parse("Ctrl+G")?, 2000)?;
    assert!(matches!(p2, ResolveResult::PendingPrefix { .. }));
    let matched = resolver.feed_stroke("global", KeyStroke::parse("Ctrl+L")?, 2500)?;
    assert_eq!(
        matched,
        ResolveResult::Matched {
            binding_id: "leader".to_string(),
            target: BindingTarget::Command("nav.goto_line".to_string()),
        }
    );
    Ok(())
}

#[test]
fn exact_and_prefix_shadow_conflict_detection() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.insert_binding(make_binding(
        "b_exact",
        "arrange",
        0,
        "Ctrl+D",
        BindingTarget::Command("clip.duplicate".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "a_exact",
        "arrange",
        0,
        "control+d",
        BindingTarget::Command("track.duplicate".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "z_long",
        "global",
        0,
        "Ctrl+K Ctrl+U",
        BindingTarget::Command("edit.uncomment".to_string()),
    )?)?;
    resolver.insert_binding(make_binding(
        "m_short",
        "global",
        0,
        "Ctrl+K",
        BindingTarget::Command("edit.chord_menu".to_string()),
    )?)?;
    let mut disabled = make_binding(
        "disabled_dup",
        "arrange",
        0,
        "Ctrl+D",
        BindingTarget::Command("clip.noop".to_string()),
    )?;
    disabled.enabled = false;
    resolver.insert_binding(disabled)?;

    let conflicts = resolver.detect_conflicts();
    assert_eq!(
        conflicts,
        vec![
            ChordConflict {
                kind: ConflictKind::Exact,
                scope: "arrange".to_string(),
                lhs_id: "a_exact".to_string(),
                rhs_id: "b_exact".to_string(),
            },
            ChordConflict {
                kind: ConflictKind::PrefixShadow,
                scope: "global".to_string(),
                lhs_id: "m_short".to_string(),
                rhs_id: "z_long".to_string(),
            },
        ]
    );
    Ok(())
}

#[test]
fn chord_length_and_binding_limits() -> Result<(), HotkeyChordError> {
    let too_long = KeyChord::parse("A B C D E");
    assert_eq!(
        too_long,
        Err(HotkeyChordError::InvalidChordLength {
            actual: 5,
            max: MAX_CHORD_LEN,
        })
    );

    let mut resolver = HotkeyChordResolver::new();
    for idx in 0..MAX_BINDINGS {
        let id = format!("b_{idx:04}");
        let chord = KeyChord::new(vec![KeyStroke::new(
            format!("f{}", idx + 1),
            ModifierFlags::NONE,
        )?])?;
        resolver.insert_binding(HotkeyBinding {
            id,
            scope: "global".to_string(),
            priority: 0,
            chord,
            target: BindingTarget::Command("noop".to_string()),
            enabled: true,
        })?;
    }

    let overflow = resolver.insert_binding(make_binding(
        "overflow",
        "global",
        0,
        "Ctrl+Q",
        BindingTarget::Command("app.quit".to_string()),
    )?);
    assert_eq!(
        overflow,
        Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS })
    );
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_header_validation() -> Result<(), HotkeyChordError> {
    let mut r1 = HotkeyChordResolver::with_timeout_ms(900)?;
    r1.insert_binding(make_binding(
        "z_cmd",
        "global",
        10,
        "Ctrl+Z",
        BindingTarget::Command("edit.undo".to_string()),
    )?)?;
    r1.insert_binding(make_binding(
        "a_macro",
        "mixer",
        20,
        "Alt+M Alt+R",
        BindingTarget::Macro("mixer.reset".to_string()),
    )?)?;

    let mut r2 = HotkeyChordResolver::with_timeout_ms(900)?;
    r2.insert_binding(make_binding(
        "a_macro",
        "MIXER",
        20,
        "option+m alt+r",
        BindingTarget::Macro("mixer.reset".to_string()),
    )?)?;
    r2.insert_binding(make_binding(
        "z_cmd",
        "GLOBAL",
        10,
        "control+z",
        BindingTarget::Command("edit.undo".to_string()),
    )?)?;

    let j1 = r1.to_json()?;
    let j2 = r2.to_json()?;
    assert_eq!(j1, j2);
    assert!(j1.contains(HOTKEY_CHORD_STORAGE_KEY));

    let restored = HotkeyChordResolver::from_json(&j1)?;
    assert_eq!(restored.schema_version, HOTKEY_CHORD_SCHEMA_VERSION);
    assert_eq!(restored.timeout_ms, 900);
    assert_eq!(restored.len(), 2);
    assert_eq!(restored.to_json()?, j1);

    let wrong_version = j1.replace("\"schema_version\": 1", "\"schema_version\": 99");
    assert_eq!(
        HotkeyChordResolver::from_json(&wrong_version),
        Err(HotkeyChordError::SchemaVersionMismatch {
            expected: HOTKEY_CHORD_SCHEMA_VERSION,
            actual: 99,
        })
    );

    let wrong_key = j1.replace(HOTKEY_CHORD_STORAGE_KEY, "other_key");
    assert_eq!(
        HotkeyChordResolver::from_json(&wrong_key),
        Err(HotkeyChordError::StorageKeyMismatch {
            expected: HOTKEY_CHORD_STORAGE_KEY.to_string(),
            actual: "other_key".to_string(),
        })
    );
    Ok(())
}

#[test]
fn simplified_chinese_error_messages() {
    let msg = HotkeyChordError::EmptyBindingId.to_string();
    assert!(msg.contains("快捷键绑定编号不能为空"));
    let timeout_msg = HotkeyChordError::InvalidTimeoutMs.to_string();
    assert!(timeout_msg.contains("毫秒"));
}
