use super::{
    ConflictKind, ConflictSeverity, HotkeyBinding, HotkeyChord, HotkeyChordResolver,
    HotkeyResolverError, HotkeyScope, KeyCode, KeyPlatform, KeyStroke, NormalizedModifiers,
    ResolutionResult, normalize_modifier_tokens,
};

#[test]
fn normalizes_cross_platform_modifiers_and_orders_canonically() -> Result<(), HotkeyResolverError> {
    let win = HotkeyChord::parse("Shift+Alt+Ctrl+P", KeyPlatform::Windows)?;
    let mac = HotkeyChord::parse("Option+Cmd+Shift+p", KeyPlatform::MacOs)?;
    let linux = HotkeyChord::parse("CommandOrControl+Shift+Alt+P", KeyPlatform::Linux)?;

    assert_eq!(win, mac);
    assert_eq!(mac, linux);
    assert_eq!(win.canonical_label(), "Primary+Alt+Shift+P");
    assert_eq!(win.platform_label(KeyPlatform::Windows), "Ctrl+Alt+Shift+P");
    assert_eq!(win.platform_label(KeyPlatform::MacOs), "Cmd+Option+Shift+P");
    assert_eq!(win.platform_label(KeyPlatform::Linux), "Ctrl+Alt+Shift+P");

    let dedup = normalize_modifier_tokens(&["ctrl", "PRIMARY", "shift", "alt"], KeyPlatform::Windows, false)?;
    assert_eq!(dedup.count(), 3);
    assert_eq!(dedup.canonical_label(), "Primary+Alt+Shift");

    let strict_err = normalize_modifier_tokens(&["ctrl", "primary"], KeyPlatform::Windows, true);
    assert!(matches!(
        strict_err,
        Err(HotkeyResolverError::DuplicateModifier { .. })
    ));

    let mac_ctrl = KeyStroke::parse("Ctrl+K", KeyPlatform::MacOs)?;
    assert_eq!(mac_ctrl.modifiers, NormalizedModifiers::META);
    assert_eq!(mac_ctrl.key, KeyCode::K);
    assert_eq!(mac_ctrl.platform_label(KeyPlatform::MacOs), "Ctrl+K");
    Ok(())
}

#[test]
fn parses_multi_key_chords_and_rejects_invalid_inputs_in_chinese() -> Result<(), HotkeyResolverError> {
    let spaced = HotkeyChord::parse("Ctrl+K Ctrl+S", KeyPlatform::Windows)?;
    let arrow = HotkeyChord::parse("Cmd+K > Command+S", KeyPlatform::MacOs)?;
    let comma = HotkeyChord::parse("Mod+K, Primary+S", KeyPlatform::Linux)?;

    assert_eq!(spaced, arrow);
    assert_eq!(arrow, comma);
    assert!(spaced.is_multi_key());
    assert_eq!(spaced.len(), 2);
    assert_eq!(spaced.canonical_label(), "Primary+K Primary+S");

    let prefix = HotkeyChord::parse("Ctrl+K", KeyPlatform::Windows)?;
    assert!(prefix.is_proper_prefix_of(&spaced));
    assert!(spaced.starts_with(&prefix));
    assert!(!spaced.is_proper_prefix_of(&prefix));

    let cases = [
        HotkeyChord::parse("", KeyPlatform::Windows),
        HotkeyChord::parse("Ctrl+Alt", KeyPlatform::Windows),
        HotkeyChord::parse("Ctrl+K+S", KeyPlatform::Windows),
        HotkeyChord::parse("Ctrl+NotAKey", KeyPlatform::Windows),
        HotkeyChord::parse("Ctrl+1 Ctrl+2 Ctrl+3 Ctrl+4 Ctrl+5", KeyPlatform::Windows),
        HotkeyChord::parse_strict("Ctrl+Ctrl+K", KeyPlatform::Windows),
    ];

    for case in cases {
        match case {
            Ok(_) => assert!(false),
            Err(err) => {
                let text = err.to_string();
                assert!(!text.is_empty());
                assert!(text.chars().any(|ch| ch as u32 >= 0x4E00));
            }
        }
    }
    Ok(())
}

#[test]
fn resolves_cross_context_scope_priority_and_pending_prefix() -> Result<(), HotkeyResolverError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.register(HotkeyBinding::new(
        "global_save",
        "file.save",
        HotkeyScope::Global,
        HotkeyChord::parse("Ctrl+S", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "timeline_save",
        "timeline.snapshot",
        HotkeyScope::Timeline,
        HotkeyChord::parse("Ctrl+S", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "piano_save",
        "piano.quantize_save",
        HotkeyScope::PianoRoll,
        HotkeyChord::parse("Ctrl+S", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "macro_seq",
        "macro.open_shortcuts",
        HotkeyScope::MacroEditor,
        HotkeyChord::parse("Ctrl+K Ctrl+S", KeyPlatform::Windows)?,
    )?)?;

    let ctrl_s = HotkeyChord::parse("Ctrl+S", KeyPlatform::Windows)?;
    let piano_res = resolver.resolve(&ctrl_s, &[HotkeyScope::PianoRoll])?;
    match piano_res {
        ResolutionResult::Matched {
            binding,
            shadowed_ids,
        } => {
            assert_eq!(binding.id, "piano_save");
            assert_eq!(shadowed_ids, vec!["global_save", "timeline_save"]);
        }
        _ => assert!(false),
    }

    let global_res = resolver.resolve(&ctrl_s, &[HotkeyScope::Global])?;
    match global_res {
        ResolutionResult::Matched {
            binding,
            shadowed_ids,
        } => {
            assert_eq!(binding.id, "global_save");
            assert!(shadowed_ids.is_empty());
        }
        _ => assert!(false),
    }

    let ctrl_k = HotkeyChord::parse("Ctrl+K", KeyPlatform::Windows)?;
    let pending = resolver.resolve(&ctrl_k, &[HotkeyScope::MacroEditor])?;
    match pending {
        ResolutionResult::PendingPrefix { candidates } => {
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].id, "macro_seq");
        }
        _ => assert!(false),
    }

    let empty_scope_err = resolver.resolve(&ctrl_s, &[]);
    assert_eq!(empty_scope_err, Err(HotkeyResolverError::EmptyScopeStack));
    Ok(())
}

#[test]
fn detects_duplicate_prefix_shadow_and_reserved_conflicts() -> Result<(), HotkeyResolverError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.register(HotkeyBinding::new(
        "b_dup_1",
        "cmd.one",
        HotkeyScope::Timeline,
        HotkeyChord::parse("Ctrl+D", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "b_dup_2",
        "cmd.two",
        HotkeyScope::Timeline,
        HotkeyChord::parse("Cmd+D", KeyPlatform::MacOs)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "b_prefix",
        "cmd.prefix",
        HotkeyScope::MacroEditor,
        HotkeyChord::parse("Ctrl+K", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "b_full",
        "cmd.full",
        HotkeyScope::MacroEditor,
        HotkeyChord::parse("Ctrl+K Ctrl+M", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(
        HotkeyBinding::new(
            "b_global_locked",
            "app.locked",
            HotkeyScope::Global,
            HotkeyChord::parse("Ctrl+E", KeyPlatform::Windows)?,
        )?
        .with_allows_override(false),
    )?;
    resolver.register(HotkeyBinding::new(
        "b_mixer_override",
        "mixer.eq_toggle",
        HotkeyScope::Mixer,
        HotkeyChord::parse("Ctrl+E", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(HotkeyBinding::new(
        "b_reserved_tab",
        "ui.hijack_tab",
        HotkeyScope::Global,
        HotkeyChord::parse("Tab", KeyPlatform::Windows)?,
    )?)?;
    resolver.register(
        HotkeyBinding::new(
            "b_modal_escape",
            "modal.close",
            HotkeyScope::Modal,
            HotkeyChord::parse("Escape", KeyPlatform::Windows)?,
        )?
        .with_allows_modal_escape(true),
    )?;

    let report = resolver.audit();
    assert!(!report.is_clean());
    assert!(!report.is_zero_blocking());
    assert!(report.blocking_count >= 3);
    assert!(report.warning_count >= 1);

    let has_dup = report
        .conflicts
        .iter()
        .any(|c| c.kind == ConflictKind::SameScopeDuplicate && c.severity == ConflictSeverity::Blocking);
    let has_prefix = report.conflicts.iter().any(|c| {
        c.kind == ConflictKind::SameScopePrefixCollision
            && c.severity == ConflictSeverity::Blocking
    });
    let has_reserved = report.conflicts.iter().any(|c| {
        c.kind == ConflictKind::ReservedKeyViolation && c.primary_binding_id == "b_reserved_tab"
    });
    let allowed_escape_flagged = report.conflicts.iter().any(|c| {
        c.kind == ConflictKind::ReservedKeyViolation && c.primary_binding_id == "b_modal_escape"
    });
    let has_locked_shadow = report.conflicts.iter().any(|c| {
        c.kind == ConflictKind::CrossScopeShadow && c.severity == ConflictSeverity::Warning
    });

    assert!(has_dup);
    assert!(has_prefix);
    assert!(has_reserved);
    assert!(!allowed_escape_flagged);
    assert!(has_locked_shadow);
    Ok(())
}

#[test]
fn guarantees_deterministic_fingerprint_and_json_across_insertion_orders()
-> Result<(), HotkeyResolverError> {
    let b1 = HotkeyBinding::new(
        "id_alpha",
        "transport.play",
        HotkeyScope::Transport,
        HotkeyChord::parse("Space", KeyPlatform::Windows)?,
    )?;
    let b2 = HotkeyBinding::new(
        "id_beta",
        "macro.run",
        HotkeyScope::MacroEditor,
        HotkeyChord::parse("Ctrl+Alt+M Ctrl+R", KeyPlatform::Windows)?,
    )?;
    let b3 = HotkeyBinding::new(
        "id_gamma",
        "global.command_palette",
        HotkeyScope::Global,
        HotkeyChord::parse("Cmd+Shift+P", KeyPlatform::MacOs)?,
    )?;

    let r_forward = HotkeyChordResolver::from_bindings(vec![b1.clone(), b2.clone(), b3.clone()])?;
    let r_reverse = HotkeyChordResolver::from_bindings(vec![b3, b1, b2])?;

    assert_eq!(
        r_forward.canonical_fingerprint(),
        r_reverse.canonical_fingerprint()
    );
    assert_eq!(
        r_forward.to_deterministic_json(),
        r_reverse.to_deterministic_json()
    );

    let check = r_forward.verify_determinism();
    assert!(check.is_deterministic);
    assert!(check.roundtrip_failures.is_empty());
    assert_eq!(check.binding_count, 3);
    assert_eq!(check.fingerprint, r_reverse.canonical_fingerprint());
    assert!(r_forward.audit().is_clean());
    Ok(())
}
