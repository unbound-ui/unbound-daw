use std::collections::BTreeSet;

use super::{
    BridgeConfig, BridgeError, CanonicalNoteId, ClapNoteTuple, ClapPolyModValue,
    ExpressionDimension, MonoChannelController, MonoFallbackPolicy, NoteExpressionBridge,
    NoteKeySlot, OverlapDisambiguationPolicy, PluginCapabilityProfile, RoutedExpressionEvent,
    TargetPluginFormat, VoiceLifecycleState, VoiceStealPolicy, clap_poly_mod_to_vst3,
    clap_to_vst3_expression, vst3_to_clap_expression, vst3_to_clap_poly_mod,
};

fn assert_approx_eq(left: f64, right: f64, tolerance: f64) {
    let diff = (left - right).abs();
    assert!(
        diff <= tolerance,
        "浮点精度校验失败：期望 {right}，实际 {left}，差值 {diff} 超过容差 {tolerance}"
    );
}

#[test]
fn bidirectional_id_mapping_and_lifecycle_cleanup() -> Result<(), BridgeError> {
    let config = BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_clap(),
    )?;
    let mut bridge = NoteExpressionBridge::new(config);
    let slot = NoteKeySlot::new(0, 2, 60)?;
    let alloc = bridge.note_on(slot, 0.85, 1024)?;

    assert_eq!(bridge.canonical_to_vst3(alloc.canonical_id)?, alloc.vst3_id);
    assert_eq!(
        bridge.canonical_to_clap(alloc.canonical_id)?,
        alloc.clap_tuple
    );
    assert_eq!(bridge.vst3_to_canonical(alloc.vst3_id)?, alloc.canonical_id);
    assert_eq!(
        bridge.clap_tuple_to_canonical(alloc.clap_tuple)?,
        alloc.canonical_id
    );
    assert_eq!(
        bridge.clap_note_id_to_canonical(alloc.clap_tuple.note_id)?,
        alloc.canonical_id
    );

    bridge.release_note(alloc.canonical_id)?;
    let record = bridge.voice_record(alloc.canonical_id)?;
    assert_eq!(record.state, VoiceLifecycleState::Releasing);

    let duplicate_release = bridge.release_note(alloc.canonical_id);
    assert!(matches!(
        duplicate_release,
        Err(BridgeError::InvalidStateTransition { .. })
    ));

    let ended = bridge.finalize_note_end(alloc.canonical_id)?;
    assert_eq!(ended.state, VoiceLifecycleState::Ended);

    assert!(matches!(
        bridge.canonical_to_vst3(alloc.canonical_id),
        Err(BridgeError::UnknownCanonicalNoteId(_))
    ));
    assert!(matches!(
        bridge.vst3_to_canonical(alloc.vst3_id),
        Err(BridgeError::UnknownVst3NoteId(_))
    ));
    assert!(matches!(
        bridge.clap_tuple_to_canonical(alloc.clap_tuple),
        Err(BridgeError::UnknownClapTuple(_))
    ));

    let diag = bridge.diagnostics();
    assert_eq!(diag.active_voice_count, 0);
    assert_eq!(diag.releasing_voice_count, 0);
    assert_eq!(diag.vst3_map_len, 0);
    assert_eq!(diag.clap_tuple_map_len, 0);
    assert_eq!(diag.clap_id_map_len, 0);
    assert_eq!(diag.key_slot_ref_count, 0);
    assert_eq!(diag.total_ended_count, 1);
    Ok(())
}

#[test]
fn vst3_clap_expression_roundtrip_precision() -> Result<(), BridgeError> {
    let tuning_samples = [0.0, 0.25, 0.5, 0.5041666666666667, 0.75, 1.0];
    for vst3_val in tuning_samples {
        let clap_semitones = vst3_to_clap_expression(ExpressionDimension::Tuning, vst3_val)?;
        let restored = clap_to_vst3_expression(ExpressionDimension::Tuning, clap_semitones)?;
        assert_approx_eq(restored, vst3_val, 1e-12);
    }
    assert_approx_eq(
        vst3_to_clap_expression(ExpressionDimension::Tuning, 0.5)?,
        0.0,
        1e-12,
    );
    assert_approx_eq(
        vst3_to_clap_expression(ExpressionDimension::Tuning, 0.5 + 12.0 / 240.0)?,
        12.0,
        1e-12,
    );

    let volume_samples = [0.0, 0.125, 0.25, 0.5, 1.0];
    for vst3_val in volume_samples {
        let clap_gain = vst3_to_clap_expression(ExpressionDimension::Volume, vst3_val)?;
        assert_approx_eq(clap_gain, vst3_val * 4.0, 1e-12);
        let restored = clap_to_vst3_expression(ExpressionDimension::Volume, clap_gain)?;
        assert_approx_eq(restored, vst3_val, 1e-12);
    }

    for dim in [
        ExpressionDimension::Pan,
        ExpressionDimension::Brightness,
        ExpressionDimension::Vibrato,
        ExpressionDimension::Pressure,
    ] {
        for sample in [0.0, 0.2, 0.5, 0.875, 1.0] {
            let clap_val = vst3_to_clap_expression(dim, sample)?;
            let restored = clap_to_vst3_expression(dim, clap_val)?;
            assert_approx_eq(restored, sample, 1e-12);

            let poly_mod = vst3_to_clap_poly_mod(dim, sample, 2.0)?;
            let restored_from_mod = clap_poly_mod_to_vst3(poly_mod)?;
            assert_approx_eq(restored_from_mod, sample, 1e-12);
        }
    }

    let vol_mod_up = vst3_to_clap_poly_mod(ExpressionDimension::Volume, 0.625, 1.5)?;
    assert_approx_eq(clap_poly_mod_to_vst3(vol_mod_up)?, 0.625, 1e-12);
    let vol_mod_down = vst3_to_clap_poly_mod(ExpressionDimension::Volume, 0.125, 1.5)?;
    assert_approx_eq(clap_poly_mod_to_vst3(vol_mod_down)?, 0.125, 1e-12);
    Ok(())
}

#[test]
fn overlapping_same_key_notes_disambiguation() -> Result<(), BridgeError> {
    let slot = NoteKeySlot::new(0, 0, 64)?;

    let mut newest_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_vst3(),
    )?);
    let first = newest_bridge.note_on(slot, 0.9, 100)?;
    let second = newest_bridge.note_on(slot, 0.4, 200)?;
    let third = newest_bridge.note_on(slot, 0.7, 300)?;

    assert_eq!(first.same_key_overlap_count, 1);
    assert_eq!(second.same_key_overlap_count, 2);
    assert_eq!(third.same_key_overlap_count, 3);
    assert_ne!(first.vst3_id, second.vst3_id);
    assert_ne!(second.clap_tuple, third.clap_tuple);

    assert_eq!(newest_bridge.active_notes_on_key_slot(slot).len(), 3);
    assert_eq!(
        newest_bridge.resolve_wildcard_key_slot(slot)?,
        third.canonical_id
    );

    let routed =
        newest_bridge.apply_clap_expression(first.clap_tuple, ExpressionDimension::Tuning, 2.0)?;
    assert!(matches!(
        routed,
        RoutedExpressionEvent::Vst3Polyphonic { note_id, .. } if note_id == first.vst3_id
    ));

    let mut oldest_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::OldestFirst,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_vst3(),
    )?);
    let o1 = oldest_bridge.note_on(slot, 0.8, 10)?;
    let _o2 = oldest_bridge.note_on(slot, 0.3, 20)?;
    assert_eq!(
        oldest_bridge.resolve_wildcard_key_slot(slot)?,
        o1.canonical_id
    );

    let mut quiet_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::LowestVelocity,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_vst3(),
    )?);
    let _q1 = quiet_bridge.note_on(slot, 0.8, 10)?;
    let q2 = quiet_bridge.note_on(slot, 0.25, 20)?;
    assert_eq!(
        quiet_bridge.resolve_wildcard_key_slot(slot)?,
        q2.canonical_id
    );
    Ok(())
}

#[test]
fn polyphony_limit_voice_stealing_and_map_cleanup() -> Result<(), BridgeError> {
    let mut oldest_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        2,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_clap(),
    )?);
    let n1 = oldest_bridge.note_on(NoteKeySlot::new(0, 0, 60)?, 0.8, 100)?;
    let n2 = oldest_bridge.note_on(NoteKeySlot::new(0, 0, 64)?, 0.6, 200)?;
    let n3 = oldest_bridge.note_on(NoteKeySlot::new(0, 0, 67)?, 0.9, 300)?;

    let report = match n3.stolen_voice {
        Some(r) => r,
        None => {
            return Err(BridgeError::NoActiveNoteOnKeySlot(NoteKeySlot::new(
                0, 0, 60,
            )?));
        }
    };
    assert_eq!(report.stolen_canonical_id, n1.canonical_id);
    assert_eq!(report.stolen_vst3_id, n1.vst3_id);
    assert_eq!(report.stolen_clap_tuple, n1.clap_tuple);
    assert!(report.emit_vst3_note_off);
    assert!(report.emit_clap_note_end);

    assert!(matches!(
        oldest_bridge.canonical_to_vst3(n1.canonical_id),
        Err(BridgeError::UnknownCanonicalNoteId(_))
    ));
    assert!(matches!(
        oldest_bridge.vst3_to_canonical(n1.vst3_id),
        Err(BridgeError::UnknownVst3NoteId(_))
    ));
    assert!(matches!(
        oldest_bridge.clap_tuple_to_canonical(n1.clap_tuple),
        Err(BridgeError::UnknownClapTuple(_))
    ));
    assert_eq!(
        oldest_bridge.canonical_to_vst3(n2.canonical_id)?,
        n2.vst3_id
    );

    let diag = oldest_bridge.diagnostics();
    assert_eq!(diag.active_voice_count, 2);
    assert_eq!(diag.vst3_map_len, 2);
    assert_eq!(diag.clap_tuple_map_len, 2);
    assert_eq!(diag.clap_id_map_len, 2);
    assert_eq!(diag.key_slot_ref_count, 2);
    assert_eq!(diag.total_stolen_count, 1);

    let mut same_key_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        2,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::SameKeyFirstThenOldest,
        PluginCapabilityProfile::full_vst3(),
    )?);
    let a = same_key_bridge.note_on(NoteKeySlot::new(0, 0, 50)?, 0.9, 10)?;
    let b = same_key_bridge.note_on(NoteKeySlot::new(0, 0, 60)?, 0.9, 20)?;
    let c = same_key_bridge.note_on(NoteKeySlot::new(0, 0, 60)?, 0.9, 30)?;
    assert_eq!(
        c.stolen_voice.as_ref().map(|r| r.stolen_canonical_id),
        Some(b.canonical_id)
    );
    assert_eq!(
        same_key_bridge.canonical_to_vst3(a.canonical_id)?,
        a.vst3_id
    );
    Ok(())
}

#[test]
fn non_polyphonic_plugin_mono_channel_fallback() -> Result<(), BridgeError> {
    let mono_profile = PluginCapabilityProfile::mono_only(
        TargetPluginFormat::Vst3,
        MonoFallbackPolicy::HighestPitchWins,
        12.0,
    )?;
    let mut bridge = NoteExpressionBridge::new(BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        mono_profile,
    )?);

    let low = bridge.note_on(NoteKeySlot::new(0, 3, 48)?, 0.8, 100)?;
    let high = bridge.note_on(NoteKeySlot::new(0, 3, 72)?, 0.8, 200)?;

    let high_bend = bridge.apply_vst3_expression(
        high.vst3_id,
        ExpressionDimension::Tuning,
        0.5 + 6.0 / 240.0,
    )?;
    assert_eq!(
        high_bend,
        RoutedExpressionEvent::MonoChannelFallback {
            source_canonical_id: high.canonical_id,
            port_index: 0,
            controller: MonoChannelController::PitchBend14Bit {
                channel: 3,
                value: 12288,
            },
            policy: MonoFallbackPolicy::HighestPitchWins,
            suppressed: false,
        }
    );

    let low_bend = bridge.apply_vst3_expression(
        low.vst3_id,
        ExpressionDimension::Tuning,
        0.5 - 6.0 / 240.0,
    )?;
    assert_eq!(
        low_bend,
        RoutedExpressionEvent::MonoChannelFallback {
            source_canonical_id: low.canonical_id,
            port_index: 0,
            controller: MonoChannelController::PitchBend14Bit {
                channel: 3,
                value: 12288,
            },
            policy: MonoFallbackPolicy::HighestPitchWins,
            suppressed: true,
        }
    );

    let bright = bridge.apply_canonical_expression(
        high.canonical_id,
        ExpressionDimension::Brightness,
        1.0,
    )?;
    assert!(matches!(
        bright,
        RoutedExpressionEvent::MonoChannelFallback {
            controller: MonoChannelController::ControlChange7Bit {
                channel: 3,
                cc: 74,
                value: 127,
            },
            suppressed: false,
            ..
        }
    ));

    let pressure =
        bridge.apply_canonical_expression(high.canonical_id, ExpressionDimension::Pressure, 0.5)?;
    assert!(matches!(
        pressure,
        RoutedExpressionEvent::MonoChannelFallback {
            controller: MonoChannelController::ChannelPressure7Bit {
                channel: 3,
                value: 64,
            },
            suppressed: false,
            ..
        }
    ));

    let avg_profile = PluginCapabilityProfile::mono_only(
        TargetPluginFormat::Clap,
        MonoFallbackPolicy::AverageActiveVoices,
        2.0,
    )?;
    let mut avg_bridge = NoteExpressionBridge::new(BridgeConfig::new(
        4,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        avg_profile,
    )?);
    let v1 = avg_bridge.note_on(NoteKeySlot::new(0, 1, 60)?, 0.7, 10)?;
    let v2 = avg_bridge.note_on(NoteKeySlot::new(0, 1, 64)?, 0.7, 20)?;
    let _ = avg_bridge.apply_canonical_expression(
        v1.canonical_id,
        ExpressionDimension::Vibrato,
        0.2,
    )?;
    let avg_vib = avg_bridge.apply_canonical_expression(
        v2.canonical_id,
        ExpressionDimension::Vibrato,
        0.8,
    )?;
    assert!(matches!(
        avg_vib,
        RoutedExpressionEvent::MonoChannelFallback {
            controller: MonoChannelController::ControlChange7Bit {
                channel: 1,
                cc: 1,
                value: 64,
            },
            suppressed: false,
            ..
        }
    ));
    Ok(())
}

#[test]
fn invalid_ids_and_out_of_range_inputs_return_chinese_errors() -> Result<(), BridgeError> {
    let errors: Vec<BridgeError> = vec![
        CanonicalNoteId::new(0).err().into_iter().next(),
        super::Vst3NoteId::new(-1).err().into_iter().next(),
        NoteKeySlot::new(-1, 0, 60).err().into_iter().next(),
        NoteKeySlot::new(0, 16, 60).err().into_iter().next(),
        NoteKeySlot::new(0, 0, 128).err().into_iter().next(),
        ClapNoteTuple::new(0, 0, 60, -5).err().into_iter().next(),
        BridgeConfig::new(
            0,
            OverlapDisambiguationPolicy::NewestFirst,
            VoiceStealPolicy::OldestActive,
            PluginCapabilityProfile::full_vst3(),
        )
        .err()
        .into_iter()
        .next(),
        PluginCapabilityProfile::mono_only(
            TargetPluginFormat::Vst3,
            MonoFallbackPolicy::LatestVoiceWins,
            0.0,
        )
        .err()
        .into_iter()
        .next(),
        vst3_to_clap_expression(ExpressionDimension::Volume, f64::NAN)
            .err()
            .into_iter()
            .next(),
        clap_to_vst3_expression(ExpressionDimension::Tuning, 121.0)
            .err()
            .into_iter()
            .next(),
        clap_poly_mod_to_vst3(ClapPolyModValue {
            dimension: ExpressionDimension::Pan,
            amount: 2.5,
            sensitivity: 1.0,
        })
        .err()
        .into_iter()
        .next(),
    ]
    .into_iter()
    .flatten()
    .collect();

    assert_eq!(errors.len(), 11);
    for err in &errors {
        let msg = err.to_string();
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "错误信息必须为简体中文，实际为：{msg}"
        );
    }

    let mut bridge = NoteExpressionBridge::new(BridgeConfig::new(
        4,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        PluginCapabilityProfile::full_vst3(),
    )?);
    let vel_err = bridge.note_on(NoteKeySlot::new(0, 0, 60)?, 1.5, 0);
    assert!(matches!(vel_err, Err(BridgeError::InvalidVelocity(_))));
    let neg_clap_err = bridge.clap_note_id_to_canonical(-1);
    assert!(matches!(
        neg_clap_err,
        Err(BridgeError::InvalidClapNoteId(-1))
    ));
    Ok(())
}

#[test]
fn partial_dimension_support_mixed_poly_and_mono_routing() -> Result<(), BridgeError> {
    let mut supported = BTreeSet::new();
    supported.insert(ExpressionDimension::Tuning);
    supported.insert(ExpressionDimension::Pan);

    let profile = PluginCapabilityProfile {
        format: TargetPluginFormat::Clap,
        supports_polyphonic_expression: true,
        supports_clap_poly_modulation: false,
        supported_dimensions: supported,
        fallback_policy: MonoFallbackPolicy::LatestVoiceWins,
        pitch_bend_range_semitones: 24.0,
    };
    let mut bridge = NoteExpressionBridge::new(BridgeConfig::new(
        8,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::OldestActive,
        profile,
    )?);
    let note = bridge.note_on(NoteKeySlot::new(0, 4, 62)?, 0.75, 50)?;

    let poly_pan =
        bridge.apply_canonical_expression(note.canonical_id, ExpressionDimension::Pan, 0.25)?;
    assert!(matches!(
        poly_pan,
        RoutedExpressionEvent::ClapPolyphonic {
            dimension: ExpressionDimension::Pan,
            clap_value,
            ..
        } if (clap_value - 0.25).abs() < 1e-12
    ));

    let mono_vol =
        bridge.apply_canonical_expression(note.canonical_id, ExpressionDimension::Volume, 0.5)?;
    assert!(matches!(
        mono_vol,
        RoutedExpressionEvent::MonoChannelFallback {
            controller: MonoChannelController::ControlChange7Bit {
                channel: 4,
                cc: 7,
                value: 64,
            },
            suppressed: false,
            ..
        }
    ));
    Ok(())
}

#[test]
fn quiet_first_steal_prefers_releasing_voice_over_active_voice() -> Result<(), BridgeError> {
    let mut bridge = NoteExpressionBridge::new(BridgeConfig::new(
        2,
        OverlapDisambiguationPolicy::NewestFirst,
        VoiceStealPolicy::QuietFirst,
        PluginCapabilityProfile::full_clap(),
    )?);
    let loud_releasing = bridge.note_on(NoteKeySlot::new(0, 0, 60)?, 0.95, 10)?;
    let quiet_active = bridge.note_on(NoteKeySlot::new(0, 0, 64)?, 0.2, 20)?;
    bridge.release_note(loud_releasing.canonical_id)?;

    let incoming = bridge.note_on(NoteKeySlot::new(0, 0, 67)?, 0.8, 30)?;
    let report = match incoming.stolen_voice {
        Some(r) => r,
        None => {
            return Err(BridgeError::NoActiveNoteOnKeySlot(NoteKeySlot::new(
                0, 0, 60,
            )?));
        }
    };
    assert_eq!(report.stolen_canonical_id, loud_releasing.canonical_id);
    assert!(!report.emit_vst3_note_off);
    assert!(report.emit_clap_note_end);
    assert_eq!(
        bridge.canonical_to_vst3(quiet_active.canonical_id)?,
        quiet_active.vst3_id
    );
    Ok(())
}
