use super::*;

fn full_router(
    max_voices: usize,
    policy: VoiceStealingPolicy,
) -> Result<ClapPolyModRouter, ClapPolyModError> {
    ClapPolyModRouter::new(
        ClapCapabilityMask::full_standard(),
        ClapCapabilityMask::full_standard(),
        max_voices,
        policy,
    )
}

fn filter_cutoff_spec(param_id: u32) -> ClapParameterSpec {
    ClapParameterSpec {
        param_id,
        min_value: 20.0,
        max_value: 20000.0,
        default_value: 1000.0,
        stepped: false,
        capability_mask: ClapCapabilityMask::full_standard(),
    }
}

#[test]
fn capability_bitmask_negotiation_intersects_host_and_plugin() -> Result<(), ClapPolyModError> {
    let host_mask = ClapCapabilityMask::modulatable()
        .union(ClapCapabilityMask::modulatable_per_note_id())
        .union(ClapCapabilityMask::modulatable_per_key())
        .union(ClapCapabilityMask::modulatable_per_channel())
        .union(ClapCapabilityMask::expression_bit(
            ClapNoteExpressionKind::Tuning,
        ))
        .union(ClapCapabilityMask::expression_bit(
            ClapNoteExpressionKind::Brightness,
        ))
        .union(ClapCapabilityMask::non_destructive_offset())
        .union(ClapCapabilityMask::note_end_auto_cleanup());

    let plugin_mask = ClapCapabilityMask::modulatable()
        .union(ClapCapabilityMask::modulatable_per_note_id())
        .union(ClapCapabilityMask::modulatable_per_port())
        .union(ClapCapabilityMask::expression_bit(
            ClapNoteExpressionKind::Tuning,
        ))
        .union(ClapCapabilityMask::expression_bit(
            ClapNoteExpressionKind::Pressure,
        ))
        .union(ClapCapabilityMask::non_destructive_offset());

    let report = ClapCapabilityNegotiator::negotiate(host_mask, plugin_mask);

    assert!(
        report
            .supported_mod_scopes
            .contains(&ClapAddressingScope::Global)
    );
    assert!(
        report
            .supported_mod_scopes
            .contains(&ClapAddressingScope::PerNoteId)
    );
    assert!(
        !report
            .supported_mod_scopes
            .contains(&ClapAddressingScope::PerKey)
    );
    assert!(
        !report
            .supported_mod_scopes
            .contains(&ClapAddressingScope::PerPort)
    );
    assert!(
        report
            .supported_expressions
            .contains(&ClapNoteExpressionKind::Tuning)
    );
    assert!(
        !report
            .supported_expressions
            .contains(&ClapNoteExpressionKind::Brightness)
    );
    assert!(
        !report
            .supported_expressions
            .contains(&ClapNoteExpressionKind::Pressure)
    );
    assert!(report.non_destructive_active);
    assert!(!report.note_end_cleanup_active);
    assert_ne!(report.host_only_bits, 0);
    assert_ne!(report.plugin_only_bits, 0);

    let invalid = ClapCapabilityMask::new(1 << 31);
    assert!(matches!(
        invalid,
        Err(ClapPolyModError::InvalidCapabilityMask { .. })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("能力位掩码"));
    }
    Ok(())
}

#[test]
fn note_address_four_tuple_and_wildcard_matching() -> Result<(), ClapPolyModError> {
    let voice_a = ClapNoteAddress::new(0, 1, 60, 101)?;
    let voice_b = ClapNoteAddress::new(0, 1, 64, 102)?;
    let voice_c = ClapNoteAddress::new(1, 2, 60, 103)?;

    let wildcard_all = ClapNoteAddress::wildcard_all();
    assert!(wildcard_all.is_global_wildcard());
    assert_eq!(wildcard_all.specificity_score(), 0);
    assert_eq!(wildcard_all.addressing_scope(), ClapAddressingScope::Global);
    assert!(wildcard_all.matches(&voice_a));
    assert!(wildcard_all.matches(&voice_b));
    assert!(wildcard_all.matches(&voice_c));

    let same_key = ClapNoteAddress::new(-1, -1, 60, -1)?;
    assert_eq!(same_key.specificity_score(), 4);
    assert_eq!(same_key.addressing_scope(), ClapAddressingScope::PerKey);
    assert!(same_key.matches(&voice_a));
    assert!(!same_key.matches(&voice_b));
    assert!(same_key.matches(&voice_c));

    let same_port_channel = ClapNoteAddress::new(0, 1, -1, -1)?;
    assert_eq!(same_port_channel.specificity_score(), 3);
    assert_eq!(
        same_port_channel.addressing_scope(),
        ClapAddressingScope::PerChannel
    );
    assert!(same_port_channel.matches(&voice_a));
    assert!(same_port_channel.matches(&voice_b));
    assert!(!same_port_channel.matches(&voice_c));

    let exact_note = ClapNoteAddress::new(0, 1, 60, 101)?;
    assert!(exact_note.is_concrete());
    assert_eq!(exact_note.specificity_score(), 15);
    assert_eq!(
        exact_note.addressing_scope(),
        ClapAddressingScope::PerNoteId
    );
    assert!(exact_note.matches(&voice_a));
    assert!(!exact_note.matches(&voice_b));

    let bad_channel = ClapNoteAddress::new(0, 16, 60, 1);
    assert!(matches!(
        bad_channel,
        Err(ClapPolyModError::InvalidNoteAddress { .. })
    ));
    let bad_key = ClapNoteAddress::new(0, 0, 128, 1);
    assert!(matches!(
        bad_key,
        Err(ClapPolyModError::InvalidNoteAddress { .. })
    ));
    Ok(())
}

#[test]
fn non_destructive_modulation_stacking_and_clamping() -> Result<(), ClapPolyModError> {
    let mut router = full_router(8, VoiceStealingPolicy::RejectWhenFull)?;
    router.register_parameter(filter_cutoff_spec(10))?;
    router.set_global_automation_base(10, 15000.0)?;

    let note_a = ClapNoteAddress::new(0, 0, 60, 1)?;
    let note_b = ClapNoteAddress::new(0, 0, 64, 2)?;
    router.handle_note_on(note_a, 0.8, 0)?;
    router.handle_note_on(note_b, 0.7, 64)?;

    let global_dispatch =
        router.apply_param_modulation(10, ClapNoteAddress::wildcard_all(), 2000.0)?;
    assert!(global_dispatch.applied_global_offset);
    assert_eq!(global_dispatch.matched_note_ids, vec![1, 2]);

    let voice_a_dispatch = router.apply_param_modulation(10, note_a, 6000.0)?;
    assert!(!voice_a_dispatch.applied_global_offset);
    assert_eq!(voice_a_dispatch.matched_note_ids, vec![1]);

    let eval_a = router.evaluate_parameter_for_voice(10, 1)?;
    assert_eq!(eval_a.global_base_value, 15000.0);
    assert_eq!(eval_a.global_mod_offset, 2000.0);
    assert_eq!(eval_a.voice_mod_offset, 6000.0);
    assert_eq!(eval_a.unclamped_value, 23000.0);
    assert_eq!(eval_a.effective_value, 20000.0);
    assert!(eval_a.was_clamped);

    let eval_b = router.evaluate_parameter_for_voice(10, 2)?;
    assert_eq!(eval_b.global_base_value, 15000.0);
    assert_eq!(eval_b.voice_mod_offset, 0.0);
    assert_eq!(eval_b.effective_value, 17000.0);
    assert!(!eval_b.was_clamped);

    router.apply_param_modulation(10, ClapNoteAddress::wildcard_all(), 0.0)?;
    router.apply_param_modulation(10, note_a, 0.0)?;
    let restored = router.evaluate_parameter_for_voice(10, 1)?;
    assert_eq!(restored.global_base_value, 15000.0);
    assert_eq!(restored.effective_value, 15000.0);
    assert!(!restored.was_clamped);

    router.register_parameter(ClapParameterSpec {
        param_id: 20,
        min_value: 0.0,
        max_value: 4.0,
        default_value: 2.0,
        stepped: true,
        capability_mask: ClapCapabilityMask::full_standard(),
    })?;
    router.apply_param_modulation(20, note_a, 0.6)?;
    let stepped_eval = router.evaluate_parameter_for_voice(20, 1)?;
    assert_eq!(stepped_eval.effective_value, 3.0);
    Ok(())
}

#[test]
fn voice_lifecycle_release_preserves_mod_and_note_end_cleans_up() -> Result<(), ClapPolyModError> {
    let mut router = full_router(4, VoiceStealingPolicy::RejectWhenFull)?;
    router.register_parameter(filter_cutoff_spec(1))?;

    let addr_1 = ClapNoteAddress::new(0, 0, 60, 11)?;
    let addr_2 = ClapNoteAddress::new(0, 0, 60, 12)?;
    router.handle_note_on(addr_1, 0.9, 10)?;
    router.handle_note_on(addr_2, 0.6, 20)?;

    let key_selector = ClapNoteAddress::new(0, 0, 60, -1)?;
    router.apply_param_modulation(1, key_selector, 450.0)?;
    router.apply_note_expression(ClapNoteExpressionKind::Tuning, addr_1, 0.25)?;
    router.apply_note_expression(ClapNoteExpressionKind::Brightness, addr_1, 0.8)?;

    let released = router.handle_note_off(addr_1)?;
    assert_eq!(released, vec![11]);
    assert_eq!(
        router.voice_slot(11).map(|s| s.state),
        Some(VoiceLifecycleState::Releasing)
    );
    let during_release = router.evaluate_parameter_for_voice(1, 11)?;
    assert_eq!(during_release.effective_value, 1450.0);

    let cleanup = router.handle_note_end(addr_1)?;
    assert_eq!(cleanup.removed_note_ids, vec![11]);
    assert_eq!(cleanup.cleared_mod_entries, 1);
    assert_eq!(cleanup.cleared_expression_entries, 2);
    assert_eq!(router.active_voice_count(), 1);
    assert_eq!(router.total_cleaned_mod_entries(), 1);
    assert_eq!(router.total_cleaned_expression_entries(), 2);
    assert!(matches!(
        router.evaluate_parameter_for_voice(1, 11),
        Err(ClapPolyModError::VoiceNotFound { note_id: 11 })
    ));

    let still_active = router.evaluate_parameter_for_voice(1, 12)?;
    assert_eq!(still_active.effective_value, 1450.0);

    let choked = router.handle_note_choke(addr_2)?;
    assert_eq!(choked, vec![12]);
    let flush = router.flush_all_voices();
    assert_eq!(flush.removed_note_ids, vec![12]);
    assert_eq!(flush.cleared_mod_entries, 1);
    assert_eq!(router.active_voice_count(), 0);
    Ok(())
}

#[test]
fn voice_stealing_prefers_choked_and_releasing_oldest() -> Result<(), ClapPolyModError> {
    let mut router = full_router(2, VoiceStealingPolicy::StealOldestReleasingThenActive)?;
    router.register_parameter(filter_cutoff_spec(5))?;

    let n1 = ClapNoteAddress::new(0, 0, 60, 1)?;
    let n2 = ClapNoteAddress::new(0, 0, 62, 2)?;
    let n3 = ClapNoteAddress::new(0, 0, 64, 3)?;

    router.handle_note_on(n1, 0.8, 100)?;
    router.handle_note_on(n2, 0.8, 200)?;
    router.apply_param_modulation(5, n2, 300.0)?;
    router.handle_note_off(n2)?;

    let outcome = router.handle_note_on(n3, 0.9, 300)?;
    assert_eq!(outcome.allocated_note_id, 3);
    assert_eq!(outcome.stolen_note_id, Some(2));
    assert_eq!(outcome.stolen_mod_entries_cleared, 1);
    assert!(router.voice_slot(1).is_some());
    assert!(router.voice_slot(2).is_none());
    assert!(router.voice_slot(3).is_some());
    Ok(())
}

#[test]
fn unnegotiated_modulation_and_expression_are_rejected_with_chinese_error()
-> Result<(), ClapPolyModError> {
    let host_mask = ClapCapabilityMask::modulatable()
        .union(ClapCapabilityMask::modulatable_per_port())
        .union(ClapCapabilityMask::modulatable_per_channel());
    let plugin_mask =
        ClapCapabilityMask::modulatable().union(ClapCapabilityMask::modulatable_per_port());

    let mut router = ClapPolyModRouter::new(
        host_mask,
        plugin_mask,
        4,
        VoiceStealingPolicy::RejectWhenFull,
    )?;
    router.register_parameter(filter_cutoff_spec(7))?;

    let concrete = ClapNoteAddress::new(0, 1, 60, 42)?;
    router.handle_note_on(concrete, 0.5, 0)?;

    let mod_err = router.apply_param_modulation(7, concrete, 100.0);
    assert!(matches!(
        mod_err,
        Err(ClapPolyModError::ModulationNotNegotiated { param_id: 7, .. })
    ));
    if let Err(err) = mod_err {
        assert!(err.to_string().contains("调制能力协商未通过"));
    }

    let expr_err = router.apply_note_expression(ClapNoteExpressionKind::Vibrato, concrete, 0.5);
    assert!(matches!(
        expr_err,
        Err(ClapPolyModError::ExpressionNotNegotiated {
            expression: ClapNoteExpressionKind::Vibrato,
            ..
        })
    ));
    if let Err(err) = expr_err {
        assert!(err.to_string().contains("协商未通过"));
    }

    let port_only = ClapNoteAddress::new(0, -1, -1, -1)?;
    let ok_dispatch = router.apply_param_modulation(7, port_only, 250.0)?;
    assert_eq!(ok_dispatch.matched_note_ids, vec![42]);
    assert_eq!(
        router.evaluate_parameter_for_voice(7, 42)?.effective_value,
        1250.0
    );
    Ok(())
}

#[test]
fn rejects_wildcard_note_on_non_finite_and_out_of_range_inputs() -> Result<(), ClapPolyModError> {
    let mut router = full_router(1, VoiceStealingPolicy::RejectWhenFull)?;
    router.register_parameter(filter_cutoff_spec(3))?;

    let wc = ClapNoteAddress::new(0, 0, 60, -1)?;
    assert!(matches!(
        router.handle_note_on(wc, 0.5, 0),
        Err(ClapPolyModError::WildcardNotAllowedForNoteOn)
    ));

    let valid = ClapNoteAddress::new(0, 0, 60, 9)?;
    assert!(matches!(
        router.handle_note_on(valid, 1.5, 0),
        Err(ClapPolyModError::InvalidVelocity { .. })
    ));

    router.handle_note_on(valid, 0.5, 0)?;
    assert!(matches!(
        router.handle_note_on(ClapNoteAddress::new(0, 0, 61, 10)?, 0.5, 1),
        Err(ClapPolyModError::VoiceCapacityExceeded { max_voices: 1 })
    ));

    assert!(matches!(
        router.apply_param_modulation(3, valid, f64::NAN),
        Err(ClapPolyModError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        router.apply_note_expression(ClapNoteExpressionKind::Pan, valid, 1.2),
        Err(ClapPolyModError::InvalidExpressionValue { .. })
    ));
    Ok(())
}
