use super::*;

fn must_stroke(modifiers: ModifierMask, key: KeyCode) -> KeyStroke {
    match KeyStroke::new(modifiers, key) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            fallback_stroke()
        }
    }
}

fn single_chord(modifiers: ModifierMask, key: KeyCode) -> ChordSequence {
    let stroke = match KeyStroke::new(modifiers, key) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            fallback_stroke()
        }
    };
    match ChordSequence::single(stroke) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{}", e);
            fallback_chord()
        }
    }
}

fn multi_chord(items: &[(ModifierMask, KeyCode)]) -> ChordSequence {
    let mut strokes = Vec::new();
    for &(m, k) in items {
        if let Ok(s) = KeyStroke::new(m, k) {
            strokes.push(s);
        }
    }
    match ChordSequence::new(strokes) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{}", e);
            fallback_chord()
        }
    }
}

fn fallback_stroke() -> KeyStroke {
    KeyStroke {
        modifiers: ModifierMask::none(),
        key: KeyCode::Space,
        repeat_policy: RepeatPolicy::IgnoreRepeat,
    }
}

fn fallback_chord() -> ChordSequence {
    match ChordSequence::single(fallback_stroke()) {
        Ok(c) => c,
        Err(_) => loop {},
    }
}

fn must_binding(
    id: &str,
    cmd: &str,
    chord: ChordSequence,
    scope: ScopeId,
    layer: BindingLayer,
) -> KeyBinding {
    match KeyBinding::new(id, cmd, chord, scope, layer) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{}", e);
            loop {}
        }
    }
}

#[test]
fn chord_validation_and_platform_primary_normalization() {
    assert!(matches!(
        ChordSequence::new(Vec::new()),
        Err(KeymapSpecError::EmptyChordSequence)
    ));
    let five = vec![
        fallback_stroke(),
        fallback_stroke(),
        fallback_stroke(),
        fallback_stroke(),
        fallback_stroke(),
    ];
    assert!(matches!(
        ChordSequence::new(five),
        Err(KeymapSpecError::ChordTooLong {
            length: 5,
            max_allowed: 4
        })
    ));
    assert!(matches!(
        KeyCode::Function(25).validate(),
        Err(KeymapSpecError::InvalidKeyCode(_))
    ));
    assert!(matches!(
        KeyCode::Letter('9').validate(),
        Err(KeymapSpecError::InvalidKeyCode(_))
    ));

    let chord = multi_chord(&[
        (ModifierMask::primary(), KeyCode::Letter('k')),
        (
            ModifierMask::primary().combine(ModifierMask::shift()),
            KeyCode::Letter('c'),
        ),
    ]);
    assert_eq!(
        chord.format_for_platform(PlatformProfile::Windows),
        "Ctrl+K -> Ctrl+Shift+C"
    );
    assert_eq!(
        chord.format_for_platform(PlatformProfile::MacOs),
        "Cmd+K -> Shift+Cmd+C"
    );
}

#[test]
fn audit_detects_exact_duplicate_layer_override_and_os_reserved() {
    let mut reg = KeymapRegistry::new(PlatformProfile::Windows);
    assert!(
        reg.register(must_binding(
            "b1",
            "transport.play",
            single_chord(ModifierMask::none(), KeyCode::Space),
            ScopeId::Global,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "b2",
            "transport.toggle_record",
            single_chord(ModifierMask::none(), KeyCode::Space),
            ScopeId::Global,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "b3",
            "transport.user_play",
            single_chord(ModifierMask::none(), KeyCode::Space),
            ScopeId::Global,
            BindingLayer::UserCustom,
        ))
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "b4",
            "app.force_close",
            single_chord(ModifierMask::alt(), KeyCode::Function(4)),
            ScopeId::Global,
            BindingLayer::UserCustom,
        ))
        .is_ok()
    );

    let report = reg.audit_conflicts();
    assert!(report.has_blocking_issues());
    assert!(report.fingerprint.starts_with("keymap-audit-v1:"));
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == ConflictKind::ExactDuplicateSameScope)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == ConflictKind::SameScopeLayerOverride)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == ConflictKind::OsReservedCollision)
    );
    assert_eq!(
        report.shadowed_by_map.get("b1").map(String::as_str),
        Some("b3")
    );
}

#[test]
fn scope_shadowing_and_sealed_protection() {
    let mut reg = KeymapRegistry::new(PlatformProfile::MacOs);
    let sealed_panic = must_binding(
        "global.audio_panic",
        "audio.all_notes_off",
        single_chord(ModifierMask::primary(), KeyCode::Period),
        ScopeId::Global,
        BindingLayer::FactoryDefault,
    )
    .with_shadow_policy(ShadowPolicy::SealFromChildOverride);
    assert!(reg.register(sealed_panic).is_ok());

    let child_attempt = must_binding(
        "piano.quantize_dot",
        "piano.quantize_dotted",
        single_chord(ModifierMask::primary(), KeyCode::Period),
        ScopeId::PianoRoll,
        BindingLayer::UserCustom,
    );
    assert!(matches!(
        reg.register_strict_sealed(child_attempt.clone()),
        Err(KeymapSpecError::SealedBindingProtected { .. })
    ));

    assert!(reg.register(child_attempt).is_ok());
    let report = reg.audit_conflicts();
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == ConflictKind::SealedScopeViolation
                && d.severity == ConflictSeverity::Critical)
    );

    let ctx = ActiveContext::from_focused_scope(ScopeId::PianoRoll);
    let effective = match reg.resolve_effective_bindings(&ctx) {
        Ok(list) => list,
        Err(e) => {
            assert!(false, "{}", e);
            Vec::new()
        }
    };
    assert_eq!(effective.len(), 1);
    assert_eq!(effective[0].binding_id, "global.audio_panic");
    assert_eq!(
        effective[0].shadowed_binding_ids,
        vec!["piano.quantize_dot"]
    );
}

#[test]
fn multi_key_chord_prefix_disambiguation_and_timeout_fallback() {
    let mut reg = KeymapRegistry::new(PlatformProfile::Linux);
    assert!(
        reg.register(must_binding(
            "arr.split_quick",
            "arranger.split_at_playhead",
            single_chord(ModifierMask::ctrl(), KeyCode::Letter('K')),
            ScopeId::ArrangerTimeline,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "arr.split_crossfade",
            "arranger.split_with_crossfade",
            multi_chord(&[
                (ModifierMask::ctrl(), KeyCode::Letter('K')),
                (ModifierMask::ctrl(), KeyCode::Letter('X')),
            ]),
            ScopeId::ArrangerClipEdit,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );

    let report = reg.audit_conflicts();
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.kind == ConflictKind::PrefixChordAmbiguity)
    );
    assert!(report.prefix_ambiguous_chords.contains("Ctrl+K"));

    let mut fsm = match ChordStateMachine::new(ChordTimeoutPolicy::daw_default()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            loop {}
        }
    };
    let ctx = ActiveContext::from_focused_scope(ScopeId::ArrangerClipEdit);

    let first = match fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::ctrl(), KeyCode::Letter('K')),
        1000,
        &ctx,
    ) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            ChordDispatchOutcome::Unmatched
        }
    };
    assert_eq!(
        first,
        ChordDispatchOutcome::PendingPrefix {
            buffered_steps: 1,
            candidate_binding_ids: vec![String::from("arr.split_crossfade")],
            deadline_ms: 1350,
            immediate_fallback_binding_id: Some(String::from("arr.split_quick")),
        }
    );

    let second = match fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::ctrl(), KeyCode::Letter('X')),
        1200,
        &ctx,
    ) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            ChordDispatchOutcome::Unmatched
        }
    };
    assert_eq!(
        second,
        ChordDispatchOutcome::Matched {
            binding_id: String::from("arr.split_crossfade"),
            command_id: String::from("arranger.split_with_crossfade"),
            resolved_scope: ScopeId::ArrangerClipEdit,
            shadowed_binding_ids: Vec::new(),
            passthrough_commands: Vec::new(),
        }
    );

    let retry = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::ctrl(), KeyCode::Letter('K')),
        2000,
        &ctx,
    );
    assert!(matches!(
        retry,
        Ok(ChordDispatchOutcome::PendingPrefix { .. })
    ));
    assert_eq!(fsm.tick_timeout(2300), Ok(None));
    assert_eq!(
        fsm.tick_timeout(2350),
        Ok(Some(ChordDispatchOutcome::TimeoutFallbackMatched {
            binding_id: String::from("arr.split_quick"),
            command_id: String::from("arranger.split_at_playhead"),
            resolved_scope: ScopeId::ArrangerTimeline,
        }))
    );
}

#[test]
fn barrier_scopes_and_virtual_midi_keyboard_isolation() {
    let mut reg = KeymapRegistry::new(PlatformProfile::Windows);
    assert!(
        reg.register(must_binding(
            "global.mute_track",
            "track.toggle_mute",
            single_chord(ModifierMask::none(), KeyCode::Letter('M')),
            ScopeId::Global,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );
    assert!(
        reg.register(
            must_binding(
                "global.play_modal_pass",
                "transport.play",
                single_chord(ModifierMask::none(), KeyCode::Space),
                ScopeId::Global,
                BindingLayer::FactoryDefault,
            )
            .with_passthrough_modal(true),
        )
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "global.arm_a",
            "track.arm_toggle",
            single_chord(ModifierMask::none(), KeyCode::Letter('A')),
            ScopeId::Global,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );

    let mut fsm = match ChordStateMachine::new(ChordTimeoutPolicy::daw_default()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            loop {}
        }
    };

    let text_ctx = ActiveContext::from_focused_scope(ScopeId::TextInputField);
    let text_res = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::none(), KeyCode::Letter('M')),
        100,
        &text_ctx,
    );
    assert!(matches!(
        text_res,
        Ok(ChordDispatchOutcome::BlockedByBarrier {
            barrier_scope: ScopeId::TextInputField,
            ..
        })
    ));

    let modal_ctx = ActiveContext::from_focused_scope(ScopeId::ModalDialog);
    let modal_blocked = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::none(), KeyCode::Letter('M')),
        200,
        &modal_ctx,
    );
    assert!(matches!(
        modal_blocked,
        Ok(ChordDispatchOutcome::BlockedByBarrier {
            barrier_scope: ScopeId::ModalDialog,
            ..
        })
    ));

    let modal_pass = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::none(), KeyCode::Space),
        300,
        &modal_ctx,
    );
    assert!(matches!(
        modal_pass,
        Ok(ChordDispatchOutcome::Matched {
            ref command_id,
            ..
        }) if command_id == "transport.play"
    ));

    let vmidi_ctx =
        ActiveContext::from_focused_scope(ScopeId::PianoRoll).with_virtual_midi_keyboard(true);
    let vmidi_res = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::none(), KeyCode::Letter('A')),
        400,
        &vmidi_ctx,
    );
    assert!(matches!(
        vmidi_res,
        Ok(ChordDispatchOutcome::BlockedByBarrier { .. })
    ));
}

#[test]
fn passthrough_to_parent_and_when_clause_disjointness() {
    let mut reg = KeymapRegistry::new(PlatformProfile::Windows);
    let mut playing_tags = BTreeSet::new();
    playing_tags.insert(String::from("transport.playing"));

    assert!(
        reg.register(
            must_binding(
                "global.stop_when_playing",
                "transport.stop",
                single_chord(ModifierMask::none(), KeyCode::Enter),
                ScopeId::Global,
                BindingLayer::FactoryDefault,
            )
            .with_when_clause(WhenClause::AllTags(playing_tags)),
        )
        .is_ok()
    );
    assert!(
        reg.register(
            must_binding(
                "global.return_zero_when_stopped",
                "transport.return_to_zero",
                single_chord(ModifierMask::none(), KeyCode::Enter),
                ScopeId::Global,
                BindingLayer::FactoryDefault,
            )
            .with_when_clause(WhenClause::NotTag(String::from("transport.playing"))),
        )
        .is_ok()
    );

    let report = reg.audit_conflicts();
    assert!(!report.has_blocking_issues());

    assert!(
        reg.register(
            must_binding(
                "piano.log_marker",
                "piano.mark_selection",
                single_chord(ModifierMask::ctrl(), KeyCode::Letter('M')),
                ScopeId::PianoRoll,
                BindingLayer::PluginExtension,
            )
            .with_shadow_policy(ShadowPolicy::PassthroughToParent),
        )
        .is_ok()
    );
    assert!(
        reg.register(must_binding(
            "global.add_marker",
            "timeline.add_marker",
            single_chord(ModifierMask::ctrl(), KeyCode::Letter('M')),
            ScopeId::Global,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );

    let mut fsm = match ChordStateMachine::new(ChordTimeoutPolicy::daw_default()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            loop {}
        }
    };
    let ctx = ActiveContext::from_focused_scope(ScopeId::PianoRoll);
    let res = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::ctrl(), KeyCode::Letter('M')),
        500,
        &ctx,
    );
    assert_eq!(
        res,
        Ok(ChordDispatchOutcome::Matched {
            binding_id: String::from("piano.log_marker"),
            command_id: String::from("piano.mark_selection"),
            resolved_scope: ScopeId::PianoRoll,
            shadowed_binding_ids: Vec::new(),
            passthrough_commands: vec![String::from("timeline.add_marker")],
        })
    );
}

#[test]
fn cancel_key_monotonic_clock_and_rebind_preview() {
    let mut reg = KeymapRegistry::new(PlatformProfile::Windows);
    assert!(
        reg.register(must_binding(
            "chord.zoom_fit",
            "view.zoom_fit_all",
            multi_chord(&[
                (ModifierMask::ctrl(), KeyCode::Letter('Z')),
                (ModifierMask::none(), KeyCode::Letter('F')),
            ]),
            ScopeId::ArrangerTimeline,
            BindingLayer::FactoryDefault,
        ))
        .is_ok()
    );

    let mut fsm = match ChordStateMachine::new(ChordTimeoutPolicy::daw_default()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            loop {}
        }
    };
    let ctx = ActiveContext::from_focused_scope(ScopeId::ArrangerTimeline);
    let step1 = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::ctrl(), KeyCode::Letter('Z')),
        1000,
        &ctx,
    );
    assert!(matches!(
        step1,
        Ok(ChordDispatchOutcome::PendingPrefix { .. })
    ));

    let cancelled = fsm.feed_keystroke(
        &reg,
        must_stroke(ModifierMask::none(), KeyCode::Escape),
        1100,
        &ctx,
    );
    assert!(matches!(
        cancelled,
        Ok(ChordDispatchOutcome::Cancelled { .. })
    ));
    assert!(fsm.pending_buffer().is_empty());

    assert!(matches!(
        fsm.tick_timeout(900),
        Err(KeymapSpecError::NonMonotonicTimestamp {
            previous_ms: 1100,
            current_ms: 900
        })
    ));

    let preview_conflict = reg.preview_rebind(must_binding(
        "user.zoom_conflict",
        "view.zoom_selection",
        multi_chord(&[
            (ModifierMask::ctrl(), KeyCode::Letter('Z')),
            (ModifierMask::none(), KeyCode::Letter('F')),
        ]),
        ScopeId::ArrangerTimeline,
        BindingLayer::FactoryDefault,
    ));
    assert!(matches!(
        preview_conflict,
        Ok(RebindPreview { allowed: false, .. })
    ));

    let preview_ok = reg.preview_rebind(must_binding(
        "user.zoom_ok",
        "view.zoom_selection",
        multi_chord(&[
            (ModifierMask::ctrl(), KeyCode::Letter('Z')),
            (ModifierMask::none(), KeyCode::Letter('S')),
        ]),
        ScopeId::ArrangerTimeline,
        BindingLayer::UserCustom,
    ));
    assert!(matches!(
        preview_ok,
        Ok(RebindPreview { allowed: true, .. })
    ));
}
