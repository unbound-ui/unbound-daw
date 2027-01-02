use super::{
    BindingLayer, CancelReason, ChordSequence, ChordStateMachine, ChordStepOutcome, ConflictKind,
    ConflictSeverity, ContextScopeRegistry, KeyBindingEntry, KeyCode, KeyStroke,
    KeybindingSpecError, KeymapPreset, MergeStrategy, NormalizedModifier, PlatformKind,
    PrefixArbitrationPolicy, detect_conflicts, merge_presets, repair_exact_conflicts,
};

fn build_entry(
    binding_id: &str,
    command_id: &str,
    scope_id: &str,
    chord_spec: &str,
    platform: PlatformKind,
    layer: BindingLayer,
) -> Result<KeyBindingEntry, KeybindingSpecError> {
    let chord = ChordSequence::parse(chord_spec, platform)?;
    KeyBindingEntry::new(
        binding_id, command_id, scope_id, chord, layer, true, command_id,
    )
}

#[test]
fn platform_modifier_normalization_works() -> Result<(), KeybindingSpecError> {
    let mac = KeyStroke::parse("Primary+Cmd+Option+K", PlatformKind::MacOs)?;
    assert_eq!(mac.format_canonical(), "Alt+Meta+K");
    assert!(mac.modifiers().contains(NormalizedModifier::Meta));
    assert!(mac.modifiers().contains(NormalizedModifier::Alt));

    let win = KeyStroke::parse("Primary+Shift+s", PlatformKind::Windows)?;
    assert_eq!(win.format_canonical(), "Ctrl+Shift+S");

    let linux = KeyStroke::parse("Accel+Super+f5", PlatformKind::Linux)?;
    assert_eq!(linux.format_canonical(), "Ctrl+Meta+F5");
    Ok(())
}

#[test]
fn chord_validation_rejects_invalid_inputs() {
    let empty = ChordSequence::parse("   ", PlatformKind::Windows);
    assert_eq!(empty, Err(KeybindingSpecError::EmptyChord));

    let too_long = ChordSequence::parse("Ctrl+K Ctrl+C Ctrl+D Ctrl+E Ctrl+F", PlatformKind::Linux);
    assert_eq!(
        too_long,
        Err(KeybindingSpecError::ChordTooLong { length: 5, max: 4 })
    );

    let bad_fkey = KeyCode::from_token("F25");
    assert_eq!(
        bad_fkey,
        Err(KeybindingSpecError::InvalidFunctionKey { number: 25 })
    );

    let bad_mod = KeyStroke::parse("Hyper+A", PlatformKind::Windows);
    assert_eq!(
        bad_mod,
        Err(KeybindingSpecError::InvalidModifierToken {
            token: "Hyper".to_string()
        })
    );
}

#[test]
fn scope_inheritance_and_cycle_guards() -> Result<(), KeybindingSpecError> {
    let mut reg = ContextScopeRegistry::standard_daw_registry()?;
    let chain = reg.resolve_inheritance_chain("note_velocity_lane")?;
    assert_eq!(
        chain,
        vec![
            "note_velocity_lane".to_string(),
            "piano_roll".to_string(),
            "arrangement".to_string(),
            "global".to_string(),
        ]
    );
    assert!(reg.is_text_input_scope("text_input"));
    assert!(!reg.is_text_input_scope("piano_roll"));

    let missing_parent = reg.register("orphan", Some("missing"), 5, false);
    assert_eq!(
        missing_parent,
        Err(KeybindingSpecError::ParentScopeNotFound {
            scope_id: "orphan".to_string(),
            parent_id: "missing".to_string(),
        })
    );

    let dup = reg.register("global", None, 10, false);
    assert_eq!(
        dup,
        Err(KeybindingSpecError::DuplicateScope {
            scope_id: "global".to_string(),
        })
    );
    Ok(())
}

#[test]
fn chord_state_machine_matches_and_respects_escape_and_timeout() -> Result<(), KeybindingSpecError>
{
    let reg = ContextScopeRegistry::standard_daw_registry()?;
    let mut preset = KeymapPreset::new("daw.default", "默认快捷键", PlatformKind::Windows)?;
    preset.insert_entry(build_entry(
        "b.global.chord",
        "cmd.quantize.open",
        "global",
        "Ctrl+K Ctrl+Q",
        PlatformKind::Windows,
        BindingLayer::Default,
    )?)?;
    preset.insert_entry(build_entry(
        "b.piano.override",
        "cmd.note.quantize",
        "piano_roll",
        "Ctrl+K Ctrl+Q",
        PlatformKind::Windows,
        BindingLayer::Default,
    )?)?;

    let mut sm = ChordStateMachine::new(500, PrefixArbitrationPolicy::PreferChordPrefix)?;
    let k = KeyStroke::parse("Ctrl+K", PlatformKind::Windows)?;
    let q = KeyStroke::parse("Ctrl+Q", PlatformKind::Windows)?;
    let esc = KeyStroke::parse("Escape", PlatformKind::Windows)?;

    let first = sm.process_key(k.clone(), 100, "note_velocity_lane", &reg, &preset)?;
    assert!(matches!(
        first,
        ChordStepOutcome::Pending {
            candidate_count: 2,
            remaining_ms: 500,
            ..
        }
    ));

    let matched = sm.process_key(q.clone(), 250, "note_velocity_lane", &reg, &preset)?;
    assert!(matches!(
        matched,
        ChordStepOutcome::Matched(res)
            if res.command_id == "cmd.note.quantize" && res.scope_distance == 1
    ));
    assert!(!sm.is_pending());

    let _ = sm.process_key(k.clone(), 300, "piano_roll", &reg, &preset)?;
    let cancelled = sm.process_key(esc, 350, "piano_roll", &reg, &preset)?;
    assert_eq!(
        cancelled,
        ChordStepOutcome::Cancelled {
            reason: CancelReason::EscapePressed,
        }
    );

    let _ = sm.process_key(k, 400, "piano_roll", &reg, &preset)?;
    let timeout = sm.tick(900);
    assert_eq!(
        timeout,
        Some(ChordStepOutcome::Cancelled {
            reason: CancelReason::Timeout,
        })
    );
    Ok(())
}

#[test]
fn prefix_arbitration_policy_switches_behavior() -> Result<(), KeybindingSpecError> {
    let reg = ContextScopeRegistry::standard_daw_registry()?;
    let mut preset = KeymapPreset::new("daw.prefix", "前缀测试", PlatformKind::Linux)?;
    preset.insert_entry(build_entry(
        "b.single",
        "cmd.cut",
        "global",
        "Ctrl+K",
        PlatformKind::Linux,
        BindingLayer::Default,
    )?)?;
    preset.insert_entry(build_entry(
        "b.chord",
        "cmd.comment",
        "global",
        "Ctrl+K Ctrl+C",
        PlatformKind::Linux,
        BindingLayer::Default,
    )?)?;

    let k = KeyStroke::parse("Ctrl+K", PlatformKind::Linux)?;
    let mut prefer_prefix =
        ChordStateMachine::new(600, PrefixArbitrationPolicy::PreferChordPrefix)?;
    let out1 = prefer_prefix.process_key(k.clone(), 0, "global", &reg, &preset)?;
    assert!(matches!(out1, ChordStepOutcome::Pending { .. }));

    let mut prefer_exact = ChordStateMachine::new(600, PrefixArbitrationPolicy::PreferExactMatch)?;
    let out2 = prefer_exact.process_key(k, 0, "global", &reg, &preset)?;
    assert!(matches!(
        out2,
        ChordStepOutcome::Matched(res) if res.command_id == "cmd.cut"
    ));
    Ok(())
}

#[test]
fn conflict_detection_merge_and_repair_work() -> Result<(), KeybindingSpecError> {
    let reg = ContextScopeRegistry::standard_daw_registry()?;
    let mut base = KeymapPreset::new("preset.base", "基础预设", PlatformKind::Windows)?;
    base.insert_entry(build_entry(
        "b.base.save",
        "cmd.save",
        "global",
        "Ctrl+S",
        PlatformKind::Windows,
        BindingLayer::Default,
    )?)?;
    base.insert_entry(build_entry(
        "b.base.modal",
        "cmd.play",
        "text_input",
        "Space",
        PlatformKind::Windows,
        BindingLayer::Default,
    )?)?;

    let mut incoming = KeymapPreset::new("preset.custom", "导入预设", PlatformKind::Windows)?;
    incoming.insert_entry(build_entry(
        "b.in.split",
        "cmd.split",
        "global",
        "Ctrl+S",
        PlatformKind::Windows,
        BindingLayer::UserOverride,
    )?)?;
    incoming.insert_entry(build_entry(
        "b.in.zoom",
        "cmd.zoom",
        "arrangement",
        "Ctrl+S",
        PlatformKind::Windows,
        BindingLayer::Preset,
    )?)?;

    let aborted = merge_presets(&base, &incoming, &reg, MergeStrategy::AbortOnError);
    assert!(matches!(
        aborted,
        Err(KeybindingSpecError::UnresolvedConflict { count: _ })
    ));

    let overwritten = merge_presets(&base, &incoming, &reg, MergeStrategy::OverwriteIncoming)?;
    assert_eq!(overwritten.replaced_count, 1);
    assert_eq!(overwritten.added_count, 1);
    assert!(
        overwritten
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ModalTextTrap)
    );
    assert!(
        overwritten
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::InheritedShadow)
    );

    let mut clash = base.clone();
    clash.insert_entry(build_entry(
        "b.override.save",
        "cmd.save_as",
        "global",
        "Ctrl+S",
        PlatformKind::Windows,
        BindingLayer::Default,
    )?)?;
    let detected = detect_conflicts(&clash, &reg);
    assert!(
        detected.iter().any(
            |c| c.kind == ConflictKind::ExactDuplicate && c.severity == ConflictSeverity::Error
        )
    );

    let repairs = repair_exact_conflicts(&mut clash, &reg);
    assert_eq!(repairs.len(), 1);
    let after = detect_conflicts(&clash, &reg);
    assert!(!after.iter().any(|c| c.kind == ConflictKind::ExactDuplicate));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = KeybindingSpecError::EmptyChord;
    let msg = err.to_string();
    assert!(msg.contains("不能为空"));
    let err2 = KeybindingSpecError::ScopeNotFound {
        scope_id: "mixer".to_string(),
    };
    assert!(err2.to_string().contains("未找到作用域"));
}
