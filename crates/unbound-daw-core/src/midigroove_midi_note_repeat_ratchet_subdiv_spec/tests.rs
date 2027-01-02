use super::{
    GateMode, RatchetConfig, RatchetError, RatchetPreset, RatchetSession, RatchetSubdivisionKind,
    SourceMidiNote, VelocityRampMode, canonical_ppq, expand_note_ratchet, normalize_legacy_tick,
    preset_config, validate_config,
};

fn sample_note(duration_ticks: u64, velocity: u8) -> SourceMidiNote {
    SourceMidiNote {
        note_id: 42,
        channel: 0,
        pitch: 38,
        start_tick: 960,
        duration_ticks,
        velocity,
    }
}

#[test]
fn canonical_ppq_matches_timebase_contract() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(normalize_legacy_tick(480, 480).ok(), Some(960));
    assert_eq!(normalize_legacy_tick(240, 480).ok(), Some(480));
    assert_eq!(normalize_legacy_tick(1920, 1920).ok(), Some(960));
    assert_eq!(normalize_legacy_tick(100, 300).ok(), Some(320));
    assert!(matches!(
        normalize_legacy_tick(100, 0),
        Err(RatchetError::UnsupportedLegacyPpq { actual: 0 })
    ));
}

#[test]
fn uniform_subdivision_distributes_remainder_without_drift() {
    let note = sample_note(1000, 100);
    let config = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 3 },
        ..RatchetConfig::default()
    };
    let report = expand_note_ratchet(&note, &config).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.total_hits, 3);
        assert_eq!(rep.total_span_ticks, 1000);
        assert_eq!(rep.remainder_ticks_distributed, 1);
        let sum: u64 = rep.events.iter().map(|e| e.slot_duration_ticks).sum();
        assert_eq!(sum, 1000);
        assert_eq!(rep.events[0].slot_duration_ticks, 334);
        assert_eq!(rep.events[1].slot_duration_ticks, 333);
        assert_eq!(rep.events[2].slot_duration_ticks, 333);
        assert_eq!(rep.events[0].start_tick, 960);
        assert_eq!(rep.events[1].start_tick, 1294);
        assert_eq!(rep.events[2].start_tick, 1627);
    }
}

#[test]
fn triplet_and_dotted_subdivisions_preserve_total_span() {
    let note = sample_note(960, 96);
    let triplet_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Triplet { beats_count: 2 },
        ..RatchetConfig::default()
    };
    let triplet_rep = expand_note_ratchet(&note, &triplet_cfg).ok();
    assert!(triplet_rep.is_some());
    if let Some(rep) = triplet_rep {
        assert_eq!(rep.total_hits, 6);
        let sum: u64 = rep.events.iter().map(|e| e.slot_duration_ticks).sum();
        assert_eq!(sum, 960);
        assert_eq!(rep.events[0].slot_duration_ticks, 160);
    }

    let dotted_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Dotted { count: 4 },
        ..RatchetConfig::default()
    };
    let dotted_rep = expand_note_ratchet(&note, &dotted_cfg).ok();
    assert!(dotted_rep.is_some());
    if let Some(rep) = dotted_rep {
        assert_eq!(rep.total_hits, 4);
        let sum: u64 = rep.events.iter().map(|e| e.slot_duration_ticks).sum();
        assert_eq!(sum, 960);
        assert!(rep.events[0].slot_duration_ticks > rep.events[1].slot_duration_ticks);
    }
}

#[test]
fn accelerando_speeds_up_and_ritardando_slows_down() {
    let note = sample_note(960, 100);
    let accel_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Accelerando {
            count: 5,
            tension_permille: 700,
        },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &accel_cfg).ok() {
        assert_eq!(rep.total_hits, 5);
        assert!(rep.events[0].slot_duration_ticks > rep.events[4].slot_duration_ticks);
        let sum: u64 = rep.events.iter().map(|e| e.slot_duration_ticks).sum();
        assert_eq!(sum, 960);
    } else {
        assert!(false);
    }

    let rit_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Ritardando {
            count: 5,
            tension_permille: 700,
        },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &rit_cfg).ok() {
        assert_eq!(rep.total_hits, 5);
        assert!(rep.events[0].slot_duration_ticks < rep.events[4].slot_duration_ticks);
        let sum: u64 = rep.events.iter().map(|e| e.slot_duration_ticks).sum();
        assert_eq!(sum, 960);
    } else {
        assert!(false);
    }
}

#[test]
fn grid_ticks_subdivision_respects_fixed_step_and_tail() {
    let note = sample_note(600, 110);
    let config = RatchetConfig {
        subdivision: RatchetSubdivisionKind::GridTicks { step_ticks: 240 },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &config).ok() {
        assert_eq!(rep.total_hits, 3);
        assert_eq!(rep.events[0].slot_duration_ticks, 240);
        assert_eq!(rep.events[1].slot_duration_ticks, 240);
        assert_eq!(rep.events[2].slot_duration_ticks, 120);
    } else {
        assert!(false);
    }
}

#[test]
fn velocity_ramp_modes_decay_crescendo_and_exponential() {
    let note = sample_note(960, 100);
    let decay_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        velocity_ramp: VelocityRampMode::LinearDecay {
            end_ratio_permille: 250,
        },
        preserve_first_attack: true,
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &decay_cfg).ok() {
        assert_eq!(rep.events[0].velocity, 100);
        assert!(rep.events[0].is_accented);
        assert!(rep.events[3].velocity < rep.events[0].velocity);
        assert_eq!(rep.events[3].velocity, 25);
    } else {
        assert!(false);
    }

    let cresc_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        velocity_ramp: VelocityRampMode::LinearCrescendo {
            start_ratio_permille: 400,
        },
        preserve_first_attack: false,
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &cresc_cfg).ok() {
        assert_eq!(rep.events[0].velocity, 40);
        assert_eq!(rep.events[3].velocity, 100);
    } else {
        assert!(false);
    }

    let exp_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        velocity_ramp: VelocityRampMode::ExponentialDecay {
            decay_permille: 500,
        },
        preserve_first_attack: false,
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &exp_cfg).ok() {
        assert_eq!(rep.events[0].velocity, 100);
        assert_eq!(rep.events[1].velocity, 50);
        assert_eq!(rep.events[2].velocity, 25);
        assert_eq!(rep.events[3].velocity, 13);
    } else {
        assert!(false);
    }
}

#[test]
fn gate_modes_fixed_ramp_alternating_and_legato_tail() {
    let note = sample_note(960, 100);
    let ramp_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        gate_mode: GateMode::Ramp {
            start_ratio_permille: 1000,
            end_ratio_permille: 250,
        },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &ramp_cfg).ok() {
        assert_eq!(rep.events[0].gate_duration_ticks, 240);
        assert_eq!(rep.events[3].gate_duration_ticks, 60);
    } else {
        assert!(false);
    }

    let alt_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        gate_mode: GateMode::Alternating {
            even_ratio_permille: 1000,
            odd_ratio_permille: 500,
        },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &alt_cfg).ok() {
        assert_eq!(rep.events[0].gate_duration_ticks, 240);
        assert_eq!(rep.events[1].gate_duration_ticks, 120);
        assert_eq!(rep.events[2].gate_duration_ticks, 240);
        assert_eq!(rep.events[3].gate_duration_ticks, 120);
    } else {
        assert!(false);
    }

    let tail_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        gate_mode: GateMode::LegatoTail {
            ratio_permille: 500,
            last_full_tail: true,
        },
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&note, &tail_cfg).ok() {
        assert_eq!(rep.events[0].gate_duration_ticks, 120);
        assert_eq!(rep.events[3].gate_duration_ticks, 240);
    } else {
        assert!(false);
    }
}

#[test]
fn humanization_is_bit_exact_deterministic_with_seed() {
    let note = sample_note(960, 100);
    let config = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 8 },
        humanize_seed: 20270102,
        humanize_timing_ticks: 12,
        humanize_velocity_delta: 10,
        ..RatchetConfig::default()
    };
    let run1 = expand_note_ratchet(&note, &config).ok();
    let run2 = expand_note_ratchet(&note, &config).ok();
    assert_eq!(run1, run2);
    if let Some(rep) = run1 {
        assert_eq!(rep.events[0].start_tick, 960);
        for ev in &rep.events {
            assert!(ev.velocity >= 1 && ev.velocity <= 127);
            assert!(ev.start_tick >= note.start_tick);
            assert!(
                ev.start_tick + ev.gate_duration_ticks <= note.start_tick + note.duration_ticks
            );
        }
    }
}

#[test]
fn legacy_ppq_conversion_applies_during_expansion() {
    let legacy_note = SourceMidiNote {
        note_id: 7,
        channel: 1,
        pitch: 42,
        start_tick: 480,
        duration_ticks: 480,
        velocity: 90,
    };
    let config = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        legacy_source_ppq: Some(480),
        ..RatchetConfig::default()
    };
    if let Some(rep) = expand_note_ratchet(&legacy_note, &config).ok() {
        assert_eq!(rep.total_span_ticks, 960);
        assert_eq!(rep.events[0].start_tick, 960);
        assert_eq!(rep.events[0].slot_duration_ticks, 240);
    } else {
        assert!(false);
    }
}

#[test]
fn validation_rejects_invalid_configs_and_notes_with_chinese_errors() {
    let bad_sub = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 0 },
        ..RatchetConfig::default()
    };
    let err = validate_config(&bad_sub);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("连击细分次数"));
    }

    let bad_gate = RatchetConfig {
        gate_mode: GateMode::FixedRatio { ratio_permille: 10 },
        ..RatchetConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_gate),
        Err(RatchetError::InvalidGateRatio { .. })
    ));

    let short_note = sample_note(2, 100);
    let four_cfg = RatchetConfig {
        subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
        ..RatchetConfig::default()
    };
    assert!(matches!(
        expand_note_ratchet(&short_note, &four_cfg),
        Err(RatchetError::NoteTooShortForSubdivision { .. })
    ));
}

#[test]
fn all_presets_validate_and_expand_cleanly() {
    let presets = [
        RatchetPreset::SnareRoll16th,
        RatchetPreset::HiHatTrapTriplet,
        RatchetPreset::AccelerandoBuild,
        RatchetPreset::DecayingEcho,
        RatchetPreset::GhostNoteShuffle,
        RatchetPreset::StaccatoBurst,
    ];
    let note = sample_note(960, 100);
    for preset in presets {
        let cfg = preset_config(preset);
        assert!(validate_config(&cfg).is_ok());
        let rep = expand_note_ratchet(&note, &cfg);
        assert!(rep.is_ok());
    }
}

#[test]
fn session_manages_bindings_and_batch_expands() {
    let mut session = RatchetSession::new();
    let n1 = sample_note(960, 100);
    let mut n2 = sample_note(480, 80);
    n2.note_id = 99;

    assert!(
        session
            .bind_note(n1.note_id, preset_config(RatchetPreset::SnareRoll16th))
            .is_ok()
    );
    assert!(
        session
            .bind_note(n2.note_id, preset_config(RatchetPreset::HiHatTrapTriplet))
            .is_ok()
    );
    assert_eq!(session.binding_count(), 2);

    let batch = session.batch_expand_notes(&[n1, n2]).ok();
    assert!(batch.is_some());
    if let Some(map) = batch {
        assert_eq!(map.len(), 2);
        assert!(map.contains_key(&42));
        assert!(map.contains_key(&99));
    }

    assert!(session.unbind_note(n2.note_id).is_some());
    assert_eq!(session.binding_count(), 1);
    assert!(matches!(
        session.expand_bound_note(&n2),
        Err(RatchetError::BindingNotFound { note_id: 99 })
    ));
}
