use super::{
    ArticulationOverrideRule, ArticulationSymbolPlacement, HiHatPedalThresholds, InstrumentSpec,
    MidiPercussionEvent, NoteDurationClass, PercussionArticulation, PercussionClefKind,
    PercussionFamily, PercussionInstrumentMap, PercussionMapError, PercussionNoteheadGlyph,
    PercussionVoiceLane, PlaybackMappingEngine, StaffLayoutMode, StaffStep, StemDirection,
    StemDirectionPolicy, StemPlacement, VelocityLayerRule, layout_percussion_columns,
    preset_gm_standard_drum_kit, preset_jazz_drum_kit, preset_orchestral_battery,
    preset_single_line_instrument, resolve_simultaneous_column,
};
use std::collections::BTreeSet;

fn assert_approx(actual: f32, expected: f32, tol: f32) {
    assert!(
        (actual - expected).abs() <= tol,
        "浮点断言失败：实际={actual}，预期={expected}，容差={tol}"
    );
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn clef_kind_metrics_and_labels_are_valid() {
    let clefs = [
        PercussionClefKind::NeutralBlock,
        PercussionClefKind::NeutralDoubleBar,
        PercussionClefKind::NeutralSingleLine,
        PercussionClefKind::NeutralFiveLine,
        PercussionClefKind::TimpaniBass,
        PercussionClefKind::PitchedTreblePerc,
    ];
    for clef in clefs {
        let label = clef.label_zh();
        assert!(!label.is_empty());
        assert!(contains_cjk(label));
        let metrics = clef.glyph_metrics();
        assert!(metrics.width_sp > 0.0);
        assert!(metrics.height_sp > 0.0);
        assert!(metrics.right_padding_sp > 0.0);
        assert!(metrics.anchor_step.raw() >= -2 && metrics.anchor_step.raw() <= 2);
    }
    assert!(PercussionClefKind::NeutralBlock.is_unpitched());
    assert!(PercussionClefKind::NeutralSingleLine.is_unpitched());
    assert!(!PercussionClefKind::TimpaniBass.is_unpitched());
    assert!(!PercussionClefKind::PitchedTreblePerc.is_unpitched());
}

#[test]
fn staff_layout_modes_and_clef_compatibility() {
    let five_drum = StaffLayoutMode::FiveLineDrumKit;
    let five_orch = StaffLayoutMode::FiveLineOrchestral;
    let single = StaffLayoutMode::SingleLine;
    assert_eq!(five_drum.line_count(), 5);
    assert_eq!(five_orch.line_count(), 5);
    assert_eq!(single.line_count(), 1);
    assert!(contains_cjk(five_drum.label_zh()));
    assert!(contains_cjk(five_orch.label_zh()));
    assert!(contains_cjk(single.label_zh()));
    assert_eq!(five_drum.top_staff_step().raw(), 4);
    assert_eq!(five_drum.bottom_staff_step().raw(), -4);
    assert_eq!(single.top_staff_step().raw(), 0);
    assert_eq!(single.bottom_staff_step().raw(), 0);
    let five_lines: Vec<i8> = five_drum
        .line_step_positions()
        .into_iter()
        .map(StaffStep::raw)
        .collect();
    assert_eq!(five_lines, vec![-4, -2, 0, 2, 4]);
    let single_lines: Vec<i8> = single
        .line_step_positions()
        .into_iter()
        .map(StaffStep::raw)
        .collect();
    assert_eq!(single_lines, vec![0]);
    assert!(single.supports_clef(PercussionClefKind::NeutralSingleLine));
    assert!(!single.supports_clef(PercussionClefKind::TimpaniBass));
    assert!(!five_drum.supports_clef(PercussionClefKind::PitchedTreblePerc));
    assert!(five_orch.supports_clef(PercussionClefKind::PitchedTreblePerc));
}

#[test]
fn staff_step_ledgers_dot_offset_and_bounds() -> Result<(), PercussionMapError> {
    let mode = StaffLayoutMode::FiveLineDrumKit;
    let center = StaffStep::new(0)?;
    assert!(center.is_line(mode));
    assert_approx(center.to_staff_space(), 0.0, 0.001);
    assert_approx(center.dot_offset_sp(mode), 0.5, 0.001);
    assert_eq!(center.total_ledger_lines(mode), 0);

    let space = StaffStep::new(1)?;
    assert!(!space.is_line(mode));
    assert_approx(space.dot_offset_sp(mode), 0.0, 0.001);

    let high_crash = StaffStep::new(6)?;
    assert_eq!(high_crash.ledger_lines_above(mode), 1);
    assert_eq!(high_crash.ledger_lines_below(mode), 0);
    assert_eq!(high_crash.total_ledger_lines(mode), 1);

    let low_pedal = StaffStep::new(-6)?;
    assert_eq!(low_pedal.ledger_lines_above(mode), 0);
    assert_eq!(low_pedal.ledger_lines_below(mode), 1);
    assert_eq!(low_pedal.total_ledger_lines(mode), 1);

    let shifted = center.shift(3)?;
    assert_eq!(shifted.raw(), 3);
    assert!(StaffStep::new(20).is_err());
    assert!(StaffStep::new(-20).is_err());
    assert!(StaffStep::new(16)?.shift(1).is_err());
    Ok(())
}

#[test]
fn notehead_glyph_labels_and_geometry() {
    let glyphs = [
        PercussionNoteheadGlyph::NormalOval,
        PercussionNoteheadGlyph::Cross,
        PercussionNoteheadGlyph::CircledCross,
        PercussionNoteheadGlyph::Diamond,
        PercussionNoteheadGlyph::HollowDiamond,
        PercussionNoteheadGlyph::Triangle,
        PercussionNoteheadGlyph::FilledTriangle,
        PercussionNoteheadGlyph::Slash,
        PercussionNoteheadGlyph::Square,
        PercussionNoteheadGlyph::CrossXPlus,
        PercussionNoteheadGlyph::InvertedTriangle,
        PercussionNoteheadGlyph::ParenthesizedGhost,
    ];
    for glyph in glyphs {
        let label = glyph.label_zh();
        assert!(!label.is_empty());
        assert!(contains_cjk(label));
        let geom = glyph.geometry();
        assert!(geom.width_sp > 0.5);
        assert!(geom.height_sp > 0.5);
        assert!(geom.stem_attach_up_x_sp > 0.0);
        assert!(geom.stem_attach_down_x_sp < 0.0);
    }
    assert!(
        PercussionNoteheadGlyph::ParenthesizedGhost
            .geometry()
            .uses_parentheses
    );
    assert!(
        PercussionNoteheadGlyph::ParenthesizedGhost
            .geometry()
            .width_sp
            > PercussionNoteheadGlyph::NormalOval.geometry().width_sp
    );
    assert!(
        !PercussionNoteheadGlyph::Cross
            .geometry()
            .supports_hollow_duration
    );
}

#[test]
fn duration_classes_and_stem_placement_rules() -> Result<(), PercussionMapError> {
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(3840),
        NoteDurationClass::Whole
    );
    assert!(!NoteDurationClass::Whole.has_stem());
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(1920),
        NoteDurationClass::Half
    );
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(960),
        NoteDurationClass::Quarter
    );
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(480),
        NoteDurationClass::Eighth
    );
    assert_eq!(NoteDurationClass::Eighth.flag_count(), 1);
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(240),
        NoteDurationClass::Sixteenth
    );
    assert_eq!(NoteDurationClass::Sixteenth.flag_count(), 2);
    assert_eq!(
        NoteDurationClass::from_ticks_ppq960(120),
        NoteDurationClass::ThirtySecond
    );
    assert_eq!(NoteDurationClass::ThirtySecond.flag_count(), 3);

    let step = StaffStep::new(1)?;
    let up = StemPlacement::compute(
        step,
        PercussionNoteheadGlyph::NormalOval,
        PercussionVoiceLane::UpperHands,
        StemDirection::Up,
        NoteDurationClass::Eighth,
        None,
    )?;
    assert!(up.visible);
    assert!(up.beam_group_eligible);
    assert!(up.tip_y_sp > up.attach_y_sp);
    assert!(up.attach_x_sp > 0.0);

    let down = StemPlacement::compute(
        StaffStep::new(-3)?,
        PercussionNoteheadGlyph::NormalOval,
        PercussionVoiceLane::LowerFeet,
        StemDirection::Down,
        NoteDurationClass::ThirtySecond,
        Some(3.5),
    )?;
    assert!(down.tip_y_sp < down.attach_y_sp);
    assert!(down.attach_x_sp < 0.0);
    assert_approx(down.length_sp, 4.0, 0.001);
    assert!(
        StemPlacement::compute(
            step,
            PercussionNoteheadGlyph::Cross,
            PercussionVoiceLane::UpperHands,
            StemDirection::Up,
            NoteDurationClass::Quarter,
            Some(0.5),
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn stem_direction_policies_cover_dual_single_and_orchestral() -> Result<(), PercussionMapError> {
    let low = StaffStep::new(-3)?;
    let high = StaffStep::new(4)?;
    let dual = StemDirectionPolicy::DualVoiceKit;
    assert_eq!(
        dual.resolve(PercussionVoiceLane::LowerFeet, high, None),
        StemDirection::Down
    );
    assert_eq!(
        dual.resolve(PercussionVoiceLane::UpperHands, low, None),
        StemDirection::Up
    );
    assert_eq!(
        dual.resolve(
            PercussionVoiceLane::UpperHands,
            high,
            Some(StemDirection::Down)
        ),
        StemDirection::Down
    );
    assert_eq!(
        StemDirectionPolicy::SingleLineUp.resolve(PercussionVoiceLane::LowerFeet, low, None),
        StemDirection::Up
    );
    assert_eq!(
        StemDirectionPolicy::SingleLineDown.resolve(PercussionVoiceLane::UpperHands, high, None),
        StemDirection::Down
    );
    assert_eq!(
        StemDirectionPolicy::OrchestralByPitch.resolve(PercussionVoiceLane::UpperHands, high, None),
        StemDirection::Down
    );
    assert_eq!(
        StemDirectionPolicy::AutoFromStaffStep.resolve(PercussionVoiceLane::UpperHands, low, None),
        StemDirection::Up
    );
    Ok(())
}

#[test]
fn articulation_specs_and_no_slash_comment_token() {
    let arts = [
        PercussionArticulation::Normal,
        PercussionArticulation::Accent,
        PercussionArticulation::Marcato,
        PercussionArticulation::GhostNote,
        PercussionArticulation::Rimshot,
        PercussionArticulation::CrossStick,
        PercussionArticulation::OpenHiHat,
        PercussionArticulation::ClosedHiHat,
        PercussionArticulation::HalfOpenHiHat,
        PercussionArticulation::PedalHiHat,
        PercussionArticulation::BellHit,
        PercussionArticulation::CrashChoke,
        PercussionArticulation::BuzzRoll,
        PercussionArticulation::OpenRoll,
        PercussionArticulation::Flam,
        PercussionArticulation::Drag,
        PercussionArticulation::Muted,
        PercussionArticulation::BrushSwirl,
        PercussionArticulation::BrushTap,
    ];
    for art in arts {
        assert!(contains_cjk(art.label_zh()));
        let spec = art.notation_spec();
        assert!(
            !spec
                .symbol_text
                .as_bytes()
                .windows(2)
                .any(|w| w == [b'/', b'/'])
        );
        assert!(spec.velocity_multiplier_pct > 0);
        assert!(spec.duration_scale_pct > 0);
    }
    assert_eq!(
        PercussionArticulation::OpenHiHat
            .notation_spec()
            .hihat_cc4_hint,
        Some(127)
    );
    assert_eq!(
        PercussionArticulation::ClosedHiHat
            .notation_spec()
            .hihat_cc4_hint,
        Some(0)
    );
    assert_eq!(
        PercussionArticulation::HalfOpenHiHat
            .notation_spec()
            .placement,
        Some(ArticulationSymbolPlacement::AboveStaff)
    );
    assert!(
        PercussionArticulation::Flam
            .notation_spec()
            .requires_grace_note
    );
    assert_eq!(
        PercussionArticulation::BuzzRoll
            .notation_spec()
            .tremolo_slashes,
        3
    );
}

#[test]
fn gm_jazz_orchestral_and_single_line_presets_validate() -> Result<(), PercussionMapError> {
    let gm = preset_gm_standard_drum_kit()?;
    let gm_report = gm.validate()?;
    assert!(gm_report.instrument_count >= 25);
    assert!(gm_report.midi_binding_count > gm_report.instrument_count);
    assert!(gm_report.choke_group_count >= 5);
    assert!(gm_report.articulation_override_count >= 2);
    assert!(gm_report.upper_voice_count > 0);
    assert!(gm_report.lower_voice_count >= 2);
    assert_eq!(gm.lookup_by_midi(35)?.id, "kick_acoustic");
    assert_eq!(gm.lookup_by_midi(36)?.id, "kick_acoustic");
    assert_eq!(gm.lookup_by_midi(38)?.id, "snare_acoustic");
    assert_eq!(gm.lookup_by_midi(40)?.id, "snare_acoustic");
    assert_eq!(gm.lookup_by_midi(99)?.id, "snare_acoustic");

    let jazz = preset_jazz_drum_kit()?;
    let jazz_report = jazz.validate()?;
    assert!(jazz_report.instrument_count >= 12);
    assert_eq!(jazz.clef_kind, PercussionClefKind::NeutralDoubleBar);

    let orch = preset_orchestral_battery()?;
    let orch_report = orch.validate()?;
    assert!(orch_report.instrument_count >= 10);
    assert_eq!(orch.clef_kind, PercussionClefKind::NeutralFiveLine);
    assert_eq!(orch.lookup_by_midi(81)?.id, "concert_triangle");

    let single = preset_single_line_instrument(
        "concert_snare",
        "音乐会小军鼓",
        "SD",
        38,
        PercussionNoteheadGlyph::NormalOval,
        PercussionArticulation::Normal,
        StemDirectionPolicy::SingleLineUp,
    )?;
    let single_report = single.validate()?;
    assert_eq!(single_report.instrument_count, 1);
    assert_eq!(single_report.center_voice_count, 1);
    Ok(())
}

#[test]
fn playback_engine_velocity_layers_hihat_cc4_and_roundtrip() -> Result<(), PercussionMapError> {
    let gm = preset_gm_standard_drum_kit()?;
    let engine = PlaybackMappingEngine::new(gm)?;

    let ghost = MidiPercussionEvent::new(0, 480, 38, 28);
    let ghost_n = engine.midi_to_notation(&ghost)?;
    assert!(ghost_n.is_ghost);
    assert_eq!(
        ghost_n.notehead,
        PercussionNoteheadGlyph::ParenthesizedGhost
    );
    assert_eq!(ghost_n.voice, PercussionVoiceLane::UpperHands);
    assert_eq!(ghost_n.stem.direction, StemDirection::Up);

    let rim = MidiPercussionEvent::new(480, 480, 38, 125);
    let rim_n = engine.midi_to_notation(&rim)?;
    assert_eq!(rim_n.articulation, PercussionArticulation::Rimshot);
    assert_eq!(rim_n.notehead, PercussionNoteheadGlyph::Slash);
    let rim_back = engine.notation_to_midi(&rim_n)?;
    assert_eq!(rim_back.midi_note, 40);

    let mut hh_open = MidiPercussionEvent::new(0, 960, 42, 95);
    hh_open.hihat_cc4 = Some(120);
    let hh_open_n = engine.midi_to_notation(&hh_open)?;
    assert_eq!(hh_open_n.articulation, PercussionArticulation::OpenHiHat);
    assert_eq!(hh_open_n.notehead, PercussionNoteheadGlyph::CircledCross);

    let mut hh_half = MidiPercussionEvent::new(480, 480, 42, 95);
    hh_half.hihat_cc4 = Some(50);
    let hh_half_n = engine.midi_to_notation(&hh_half)?;
    assert_eq!(
        hh_half_n.articulation,
        PercussionArticulation::HalfOpenHiHat
    );
    assert_eq!(hh_half_n.notehead, PercussionNoteheadGlyph::Diamond);

    let kick = MidiPercussionEvent::new(960, 480, 36, 100);
    let kick_n = engine.midi_to_notation(&kick)?;
    assert_eq!(kick_n.voice, PercussionVoiceLane::LowerFeet);
    assert_eq!(kick_n.stem.direction, StemDirection::Down);
    let rt = engine.roundtrip_verify_event(&kick)?;
    assert!(rt.midi_note_matched);
    assert!(rt.tick_matched);
    assert_eq!(rt.velocity_delta, 0);
    assert_eq!(rt.duration_delta, 0);
    Ok(())
}

#[test]
fn sequence_choke_trimming_and_simultaneous_collision_layout() -> Result<(), PercussionMapError> {
    let gm = preset_gm_standard_drum_kit()?;
    let engine = PlaybackMappingEngine::new(gm)?;
    let seq = vec![
        MidiPercussionEvent::new(0, 1920, 46, 100),
        MidiPercussionEvent::new(0, 480, 36, 105),
        MidiPercussionEvent::new(0, 480, 38, 92),
        MidiPercussionEvent::new(480, 480, 42, 90),
        MidiPercussionEvent::new(480, 480, 44, 88),
        MidiPercussionEvent::new(480, 480, 40, 118),
    ];
    let notated = engine.convert_midi_sequence(&seq)?;
    assert_eq!(notated.len(), 6);
    assert_eq!(notated[2].instrument_id, "hihat_open");
    assert_eq!(notated[2].duration_ticks, 480);
    assert!(notated[2].is_choke_target);

    let col0 = resolve_simultaneous_column(0, &notated);
    assert_eq!(col0.slots.len(), 3);
    assert_eq!(col0.overlap_count, 0);
    assert!(col0.upper_stem_tip_y_sp.is_some());
    assert!(col0.lower_stem_tip_y_sp.is_some());
    assert!(col0.min_column_width_sp > 1.5);

    let cols = layout_percussion_columns(&notated);
    assert_eq!(cols.len(), 2);
    for col in cols {
        assert_eq!(col.overlap_count, 0);
    }
    Ok(())
}

#[test]
fn validation_errors_return_simplified_chinese_messages() -> Result<(), PercussionMapError> {
    let invalid_clef = PercussionInstrumentMap::empty(
        "bad",
        "非法映射表",
        PercussionClefKind::TimpaniBass,
        StaffLayoutMode::SingleLine,
        StemDirectionPolicy::SingleLineUp,
    );
    assert!(invalid_clef.is_err());
    if let Err(err) = invalid_clef {
        let msg = err.to_string();
        assert!(contains_cjk(&msg));
    }

    let mut map = PercussionInstrumentMap::empty(
        "custom",
        "自定义映射表",
        PercussionClefKind::NeutralBlock,
        StaffLayoutMode::FiveLineDrumKit,
        StemDirectionPolicy::DualVoiceKit,
    )?;
    assert!(map.validate().is_err());
    let spec = InstrumentSpec {
        id: String::from("wood_a"),
        name_zh: String::from("自定义木鱼"),
        short_label: String::from("WA"),
        family: PercussionFamily::WoodMetal,
        midi_note: 60,
        alt_midi_notes: BTreeSet::new(),
        staff_step: StaffStep::new(2)?,
        single_line_step: StaffStep::new(0)?,
        default_notehead: PercussionNoteheadGlyph::Square,
        default_voice: PercussionVoiceLane::UpperHands,
        default_articulation: PercussionArticulation::Normal,
        default_stem_override: None,
        choke_group: Some(1),
        supports_ghost: false,
        supports_roll: false,
        supports_rimshot: false,
        supports_hihat_pedal: false,
        velocity_scale_pct: 100,
    };
    map.register_instrument(spec.clone())?;
    assert!(map.register_instrument(spec).is_err());
    assert!(map.lookup_by_midi(99).is_err());
    assert!(map.lookup_by_id("missing").is_err());
    assert!(map.set_fallback_instrument("missing").is_err());
    assert!(
        map.add_articulation_override(ArticulationOverrideRule {
            instrument_id: String::from("wood_a"),
            articulation: PercussionArticulation::Accent,
            notehead_override: None,
            staff_step_delta: 0,
            midi_note_override: None,
            hihat_cc4_value: None,
            min_velocity: 100,
            max_velocity: 50,
        })
        .is_err()
    );
    assert!(
        map.set_velocity_layers(
            "wood_a",
            vec![
                VelocityLayerRule {
                    min_vel: 1,
                    max_vel: 60,
                    articulation: PercussionArticulation::Normal,
                    notehead_override: None,
                },
                VelocityLayerRule {
                    min_vel: 50,
                    max_vel: 120,
                    articulation: PercussionArticulation::Accent,
                    notehead_override: None,
                },
            ],
        )
        .is_err()
    );
    let bad_hh = HiHatPedalThresholds {
        closed_max: 80,
        half_open_max: 40,
    };
    assert!(bad_hh.validate().is_err());

    let errs = [
        PercussionMapError::InvalidMidiNote(200),
        PercussionMapError::InvalidVelocity(200),
        PercussionMapError::InvalidMidiChannel(20),
        PercussionMapError::EmptyInstrumentId,
        PercussionMapError::EmptyInstrumentName,
        PercussionMapError::EmptyInstrumentMap,
        PercussionMapError::InvalidVelocityScale(5),
        PercussionMapError::InvalidChokeGroup(99),
        PercussionMapError::InvalidDurationTicks,
    ];
    for err in errs {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(contains_cjk(&msg));
    }
    Ok(())
}
