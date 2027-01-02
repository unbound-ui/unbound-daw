use super::*;

fn sample_four_four_groove(measures: u64) -> Result<Vec<DrumNoteEvent>, DrumGrooveError> {
    let sig = TimeSignatureSpec::four_four();
    let m_ticks = sig.measure_ticks();
    let b_ticks = sig.beat_ticks();
    let mut notes = Vec::new();
    let mut id = 1u64;
    for m in 0..measures {
        let base = m * m_ticks;
        notes.push(DrumNoteEvent::new(id, 0, 36, base, 200, 112)?);
        id += 1;
        notes.push(DrumNoteEvent::new(id, 0, 38, base + b_ticks, 180, 104)?);
        id += 1;
        notes.push(DrumNoteEvent::new(id, 0, 36, base + 2 * b_ticks, 200, 106)?);
        id += 1;
        notes.push(DrumNoteEvent::new(id, 0, 38, base + 3 * b_ticks, 180, 110)?);
        id += 1;
        for step in 0..8u64 {
            notes.push(DrumNoteEvent::new(
                id,
                0,
                42,
                base + step * (b_ticks / 2),
                120,
                if step % 2 == 0 { 88 } else { 62 },
            )?);
            id += 1;
        }
    }
    Ok(notes)
}

#[test]
fn test_ppq_normalization_roundtrip() -> Result<(), DrumGrooveError> {
    assert_eq!(authoritative_ppq(), 960);
    assert_eq!(normalize_legacy_tick(480, 480)?, 960);
    assert_eq!(normalize_legacy_tick(240, 480)?, 480);
    assert_eq!(normalize_legacy_tick(960, 960)?, 960);
    assert_eq!(normalize_legacy_tick(-120, 480)?, -240);
    assert_eq!(denormalize_tick(960, 480)?, 480);
    assert_eq!(denormalize_tick(480, 480)?, 240);
    let err_low = normalize_legacy_tick(100, 0);
    assert!(matches!(
        err_low,
        Err(DrumGrooveError::InvalidPpq { ppq: 0 })
    ));
    if let Err(e) = err_low {
        assert!(e.to_string().contains("PPQ"));
    }
    let err_high = denormalize_tick(100, 20_000);
    assert!(matches!(
        err_high,
        Err(DrumGrooveError::InvalidPpq { ppq: 20_000 })
    ));
    Ok(())
}

#[test]
fn test_time_signature_specs() -> Result<(), DrumGrooveError> {
    let ts44 = TimeSignatureSpec::four_four();
    assert_eq!(ts44.beat_ticks(), 960);
    assert_eq!(ts44.measure_ticks(), 3840);
    assert_eq!(ts44.sixteenth_ticks(), 240);
    assert_eq!(ts44.total_sixteenths_per_measure(), 16);

    let ts34 = TimeSignatureSpec::three_four();
    assert_eq!(ts34.measure_ticks(), 2880);
    assert_eq!(ts34.total_sixteenths_per_measure(), 12);

    let ts68 = TimeSignatureSpec::six_eight();
    assert_eq!(ts68.beat_ticks(), 480);
    assert_eq!(ts68.measure_ticks(), 2880);

    let custom = TimeSignatureSpec::new(7, 8)?;
    assert_eq!(custom.measure_ticks(), 3360);

    let bad = TimeSignatureSpec::new(4, 3);
    assert!(matches!(
        bad,
        Err(DrumGrooveError::InvalidTimeSignature { .. })
    ));
    Ok(())
}

#[test]
fn test_drum_voice_role_mapping() {
    assert_eq!(DrumVoiceRole::from_gm_midi_note(36), DrumVoiceRole::Kick);
    assert_eq!(DrumVoiceRole::from_gm_midi_note(38), DrumVoiceRole::Snare);
    assert_eq!(
        DrumVoiceRole::from_gm_midi_note(40),
        DrumVoiceRole::SnareRimshot
    );
    assert_eq!(
        DrumVoiceRole::from_gm_midi_note(37),
        DrumVoiceRole::SnareCrossStick
    );
    assert_eq!(
        DrumVoiceRole::from_gm_midi_note(42),
        DrumVoiceRole::HiHatClosed
    );
    assert_eq!(
        DrumVoiceRole::from_gm_midi_note(46),
        DrumVoiceRole::HiHatOpen
    );
    assert_eq!(
        DrumVoiceRole::from_gm_midi_note(44),
        DrumVoiceRole::HiHatPedal
    );
    assert_eq!(DrumVoiceRole::from_gm_midi_note(48), DrumVoiceRole::TomHigh);
    assert_eq!(DrumVoiceRole::from_gm_midi_note(45), DrumVoiceRole::TomMid);
    assert_eq!(DrumVoiceRole::from_gm_midi_note(41), DrumVoiceRole::TomLow);
    assert!(DrumVoiceRole::Snare.is_snare_family());
    assert!(DrumVoiceRole::SnareRimshot.is_snare_family());
    assert!(!DrumVoiceRole::Kick.is_snare_family());
    assert!(DrumVoiceRole::HiHatOpen.is_hihat_family());
    assert_eq!(DrumVoiceRole::Snare.default_gm_note(), 38);
    assert!(!DrumVoiceRole::Snare.display_zh().is_empty());
}

#[test]
fn test_beat_position_classification() {
    let sig = TimeSignatureSpec::four_four();
    let p0 = classify_beat_position(0, sig);
    assert_eq!(p0.measure_index, 0);
    assert_eq!(p0.beat_index, 0);
    assert_eq!(p0.sixteenth_step, 0);
    assert_eq!(p0.tick_in_sixteenth, 0);

    let p1 = classify_beat_position(960 + 240 * 3 + 12, sig);
    assert_eq!(p1.measure_index, 0);
    assert_eq!(p1.beat_index, 1);
    assert_eq!(p1.sixteenth_step, 3);
    assert_eq!(p1.tick_in_sixteenth, 12);

    let p2 = classify_beat_position(3840 + 960 * 2 - 20, sig);
    assert_eq!(p2.measure_index, 1);
    assert_eq!(p2.beat_index, 1);
}

#[test]
fn test_detect_backbeat_primary_hits_basic() -> Result<(), DrumGrooveError> {
    let notes = sample_four_four_groove(4)?;
    let cfg = BackbeatRuleConfig::default_for(TimeSignatureSpec::four_four());
    let res = detect_backbeat_primary_hits(&notes, &cfg)?;
    assert_eq!(res.primary_hits.len(), 8);
    assert_eq!(res.primary_note_ids.len(), 8);
    assert_eq!(res.total_measures_scanned, 4);
    assert!(res.overall_confidence_bp > 8_000);
    for m in 0..4u64 {
        assert_eq!(analyze_measure_backbeat_density(&res, m), 10_000);
    }
    Ok(())
}

#[test]
fn test_detect_backbeat_filters_soft_and_offbeat() -> Result<(), DrumGrooveError> {
    let notes = vec![
        DrumNoteEvent::new(1, 0, 38, 960, 120, 40)?,
        DrumNoteEvent::new(2, 0, 38, 1440, 120, 108)?,
        DrumNoteEvent::new(3, 0, 38, 2880 + 20, 120, 112)?,
    ];
    let cfg = BackbeatRuleConfig::default_for(TimeSignatureSpec::four_four());
    let res = detect_backbeat_primary_hits(&notes, &cfg)?;
    assert_eq!(res.primary_hits.len(), 1);
    assert!(res.primary_note_ids.contains(&3));
    assert!(res.offbeat_snare_ids.contains(&1));
    assert!(res.offbeat_snare_ids.contains(&2));
    assert_eq!(analyze_measure_backbeat_density(&res, 0), 5_000);
    Ok(())
}

#[test]
fn test_detect_backbeat_prefers_rimshot_when_enabled() -> Result<(), DrumGrooveError> {
    let notes = vec![
        DrumNoteEvent::new(1, 0, 40, 960, 140, 118)?,
        DrumNoteEvent::new(2, 0, 37, 2880, 140, 100)?,
    ];
    let mut cfg = BackbeatRuleConfig::default_for(TimeSignatureSpec::four_four());
    cfg.include_rimshot = true;
    cfg.include_cross_stick = false;
    let res = detect_backbeat_primary_hits(&notes, &cfg)?;
    assert_eq!(res.primary_hits.len(), 1);
    assert!(res.primary_note_ids.contains(&1));

    cfg.include_cross_stick = true;
    let res2 = detect_backbeat_primary_hits(&notes, &cfg)?;
    assert_eq!(res2.primary_hits.len(), 2);
    Ok(())
}

#[test]
fn test_ghost_generation_determinism_and_velocity_bounds() -> Result<(), DrumGrooveError> {
    let notes = sample_four_four_groove(4)?;
    let bb_cfg = BackbeatRuleConfig::default_for(TimeSignatureSpec::four_four());
    let bb = detect_backbeat_primary_hits(&notes, &bb_cfg)?;
    let g_cfg = GhostGenerationConfig::from_preset(
        GhostStylePreset::FunkShuffle,
        TimeSignatureSpec::four_four(),
        42_001,
    );
    let run1 = generate_ghost_notes(&bb, 4, &g_cfg)?;
    let run2 = generate_ghost_notes(&bb, 4, &g_cfg)?;
    assert!(!run1.generated_notes.is_empty());
    assert_eq!(
        compute_sequence_digest(&run1.generated_notes),
        compute_sequence_digest(&run2.generated_notes)
    );
    for n in &run1.generated_notes {
        assert!(n.is_ghost);
        assert_eq!(n.source_tag, NoteSourceTag::AutoGhost);
        assert!(n.velocity >= g_cfg.velocity_profile.min_velocity);
        assert!(n.velocity <= g_cfg.velocity_profile.max_velocity);
    }
    assert_eq!(run1.generated_notes.len(), run1.slots_accepted);
    Ok(())
}

#[test]
fn test_ghost_presets_slug_roundtrip() -> Result<(), DrumGrooveError> {
    let slugs = [
        "tight_pocket",
        "funk_shuffle",
        "jazz_brush",
        "neo_soul_laid_back",
        "gospel_chop",
        "rock_linear",
        "breakbeat_ghost",
        "custom",
    ];
    for slug in slugs {
        let preset = GhostStylePreset::from_slug(slug)?;
        assert!(!preset.display_zh().is_empty());
        let cfg = GhostGenerationConfig::from_preset(preset, TimeSignatureSpec::four_four(), 7);
        cfg.validate()?;
    }
    let bad = GhostStylePreset::from_slug("unknown_style");
    assert!(matches!(
        bad,
        Err(DrumGrooveError::InvalidPresetName { .. })
    ));
    Ok(())
}

#[test]
fn test_collision_drop_and_prefer_primary() -> Result<(), DrumGrooveError> {
    let primary = vec![
        DrumNoteEvent::new(1, 0, 38, 960, 180, 112)?,
        DrumNoteEvent::new(2, 0, 36, 1920, 180, 118)?,
    ];
    let mut g1 = DrumNoteEvent::new(10, 0, 38, 960, 100, 32)?;
    g1.is_ghost = true;
    let mut g2 = DrumNoteEvent::new(11, 0, 38, 990, 100, 30)?;
    g2.is_ghost = true;
    let mut g3 = DrumNoteEvent::new(12, 0, 38, 1930, 100, 28)?;
    g3.is_ghost = true;
    let mut g4 = DrumNoteEvent::new(13, 0, 38, 2600, 100, 34)?;
    g4.is_ghost = true;

    let mut cfg = CollisionConfig::default_strict();
    cfg.policy = CollisionPolicy::DropGhost;
    let report = resolve_ghost_collisions(&primary, &[g1, g2, g3, g4], &cfg)?;
    assert_eq!(report.dropped_count, 3);
    assert_eq!(report.survived_ghost_count, 1);
    assert_eq!(report.resolved_notes.len(), 3);
    Ok(())
}

#[test]
fn test_collision_shift_and_attenuate() -> Result<(), DrumGrooveError> {
    let primary = vec![DrumNoteEvent::new(1, 0, 38, 960, 180, 110)?];
    let mut g = DrumNoteEvent::new(10, 0, 38, 900, 100, 34)?;
    g.is_ghost = true;

    let mut cfg_shift = CollisionConfig::default_strict();
    cfg_shift.policy = CollisionPolicy::ShiftEarlier;
    cfg_shift.snare_flam_window_ticks = 110;
    cfg_shift.max_shift_ticks = 90;
    let res_shift = resolve_ghost_collisions(&primary, &[g.clone()], &cfg_shift)?;
    assert_eq!(res_shift.shifted_count, 1);
    assert_eq!(res_shift.survived_ghost_count, 1);

    let mut cfg_att = CollisionConfig::default_strict();
    cfg_att.policy = CollisionPolicy::AttenuateGhost;
    cfg_att.attenuate_factor_bp = 6_000;
    cfg_att.min_audible_velocity = 12;
    let res_att = resolve_ghost_collisions(&primary, &[g], &cfg_att)?;
    assert_eq!(res_att.attenuated_count, 1);
    assert_eq!(res_att.survived_ghost_count, 1);
    let survivor = res_att.resolved_notes.iter().find(|n| n.note_id == 10);
    assert!(survivor.is_some());
    if let Some(sn) = survivor {
        assert_eq!(sn.velocity, 20);
    }
    Ok(())
}

#[test]
fn test_accent_group_scaling_modes() -> Result<(), DrumGrooveError> {
    let notes = vec![
        DrumNoteEvent::new(1, 0, 38, 960, 180, 80)?,
        DrumNoteEvent::new(2, 0, 38, 2880, 180, 100)?,
        DrumNoteEvent::new(3, 0, 38, 4800, 180, 60)?,
    ];
    let mut reg = AccentGroupRegistry::new();
    let gid = AccentGroupId(10);
    let mut spec = AccentGroupSpec::new(
        gid,
        "测试军鼓组".to_string(),
        AccentGroupKind::BackbeatSnare,
        AccentScalingMode::ProportionalRatio { ratio_bp: 12_000 },
    )?;
    spec.ceiling_vel = 115;
    reg.insert(spec)?;
    assert_eq!(reg.assign_notes(gid, &[1, 2])?, 2);
    let res = apply_accent_group_scaling(&notes, &reg)?;
    assert_eq!(res.total_notes_modified, 2);
    let n1 = res.updated_notes.iter().find(|n| n.note_id == 1);
    let n2 = res.updated_notes.iter().find(|n| n.note_id == 2);
    let n3 = res.updated_notes.iter().find(|n| n.note_id == 3);
    if let (Some(a), Some(b), Some(c)) = (n1, n2, n3) {
        assert_eq!(a.velocity, 96);
        assert_eq!(b.velocity, 115);
        assert_eq!(c.velocity, 60);
    }
    if let Some(st) = res.group_stats.get(&gid) {
        assert_eq!(st.clipped_high_count, 1);
        assert_eq!(st.note_count, 2);
    }
    Ok(())
}

#[test]
fn test_accent_group_ramp_compress_and_lock() -> Result<(), DrumGrooveError> {
    let notes = vec![
        DrumNoteEvent::new(1, 0, 38, 0, 120, 60)?,
        DrumNoteEvent::new(2, 0, 38, 240, 120, 70)?,
        DrumNoteEvent::new(3, 0, 38, 480, 120, 120)?,
    ];
    let mut reg = AccentGroupRegistry::new();
    let gid = AccentGroupId(20);
    let spec = AccentGroupSpec::new(
        gid,
        "加花渐强".to_string(),
        AccentGroupKind::FillCrescendo,
        AccentScalingMode::LinearRamp {
            start_vel: 50,
            end_vel: 110,
        },
    )?;
    reg.insert(spec)?;
    reg.assign_notes(gid, &[1, 2, 3])?;
    let ramp = apply_accent_group_scaling(&notes, &reg)?;
    let velocities: Vec<u8> = ramp.updated_notes.iter().map(|n| n.velocity).collect();
    assert_eq!(velocities, vec![50, 80, 110]);

    reg.set_locked(gid, true)?;
    let locked_err = reg.remove(gid);
    assert!(matches!(
        locked_err,
        Err(DrumGrooveError::GroupLocked { group_id: 20 })
    ));
    let skipped = apply_accent_group_scaling(&notes, &reg)?;
    assert_eq!(skipped.skipped_locked_groups, 1);
    assert_eq!(skipped.total_notes_modified, 0);
    Ok(())
}

#[test]
fn test_velocity_layer_presets_and_crossfade() -> Result<(), DrumGrooveError> {
    let presets = [
        KitLayerPreset::AcousticStudioKit,
        KitLayerPreset::FunkDrySnareKit,
        KitLayerPreset::RockPunchKit,
        KitLayerPreset::JazzBrushKit,
        KitLayerPreset::ElectronicTightKit,
    ];
    for p in presets {
        let kit = DrumKitLayerMap::from_preset(p);
        kit.validate()?;
    }

    let kit = DrumKitLayerMap::from_preset(KitLayerPreset::AcousticStudioKit);
    let ghost = DrumNoteEvent::new(1, 0, 38, 0, 120, 24)?;
    let edge = DrumNoteEvent::new(2, 0, 38, 240, 120, 36)?;
    let accent = DrumNoteEvent::new(3, 0, 38, 480, 120, 124)?;
    let outcomes = map_sequence_velocity_layers(&[ghost, edge, accent], &kit)?;
    assert_eq!(outcomes.len(), 3);
    assert_eq!(outcomes[0].layer_kind, VelocityLayerKind::Ghost);
    assert_eq!(
        outcomes[0].primary_weight_bp + outcomes[0].adjacent_weight_bp,
        10_000
    );
    assert_eq!(outcomes[1].layer_kind, VelocityLayerKind::Ghost);
    assert!(outcomes[1].adjacent_layer_id.is_some());
    assert_eq!(
        outcomes[1].primary_weight_bp + outcomes[1].adjacent_weight_bp,
        10_000
    );
    assert_eq!(outcomes[2].layer_kind, VelocityLayerKind::RimshotAccent);
    let hist = layer_distribution_histogram(&outcomes);
    assert_eq!(hist.get(&VelocityLayerKind::Ghost).copied(), Some(2));
    assert_eq!(
        hist.get(&VelocityLayerKind::RimshotAccent).copied(),
        Some(1)
    );
    Ok(())
}

#[test]
fn test_end_to_end_pipeline_and_invariants() -> Result<(), DrumGrooveError> {
    let input = sample_four_four_groove(4)?;
    let sig = TimeSignatureSpec::four_four();
    let cfg = DrumGrooveSpecPipelineConfig {
        backbeat_config: BackbeatRuleConfig::default_for(sig),
        ghost_config: GhostGenerationConfig::from_preset(GhostStylePreset::TightPocket, sig, 999),
        collision_config: CollisionConfig::default_strict(),
        kit_layer_map: DrumKitLayerMap::from_preset(KitLayerPreset::FunkDrySnareKit),
        measure_count: 4,
        auto_group_backbeats: true,
        backbeat_group_mode: AccentScalingMode::AdditiveOffset { delta_vel: 6 },
    };
    let rep1 = run_drum_ghost_accent_pipeline(&input, &cfg, None)?;
    let rep2 = run_drum_ghost_accent_pipeline(&input, &cfg, None)?;
    assert_eq!(
        rep1.diff_summary.output_digest,
        rep2.diff_summary.output_digest
    );
    assert_eq!(rep1.export_rows.len(), rep1.diff_summary.output_note_count);
    assert!(rep1.diff_summary.output_note_count >= rep1.diff_summary.input_note_count);
    let issues = audit_resolved_sequence_invariants(
        &rep1.accent_report.updated_notes,
        cfg.ghost_config.velocity_profile.max_velocity,
        cfg.collision_config.same_voice_min_gap_ticks,
    );
    assert!(issues.is_empty());
    Ok(())
}

#[test]
fn test_layer_validation_catches_gap_and_overlap() {
    let mut kit = DrumKitLayerMap::from_preset(KitLayerPreset::AcousticStudioKit);
    if let Some(zones) = kit.voices.get_mut(&DrumVoiceRole::Kick) {
        zones[1].input_min = 48;
    }
    let gap_err = kit.validate();
    assert!(matches!(
        gap_err,
        Err(DrumGrooveError::LayerGapDetected { .. })
    ));

    let mut kit2 = DrumKitLayerMap::from_preset(KitLayerPreset::AcousticStudioKit);
    if let Some(zones) = kit2.voices.get_mut(&DrumVoiceRole::Kick) {
        zones[1].input_min = 40;
    }
    let overlap_err = kit2.validate();
    assert!(matches!(
        overlap_err,
        Err(DrumGrooveError::LayerOverlapDetected { .. })
    ));
}
