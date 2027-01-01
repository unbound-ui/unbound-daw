use std::collections::BTreeSet;

use super::{
    AccentKind, AccentStepSpec, AccentTemplate, ArpPatternMode, ArpRateSpec, ArpSpecError,
    ArpSpecLimits, ArpTimeSignature, ArpeggiatorConfig, GateSpec, HeldNoteEntry, LatchInputEvent,
    LatchMode, LatchStateMachine, LatchTransition, OctaveExpansionDirection, OctaveExpansionSpec,
    OctaveFoldPolicy, RetriggerMode, SyncDivision, VelocityCurveMode, build_pattern_pool,
    plan_arpeggio_sequence, should_retrigger,
};

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| format!("预期成功却返回错误：{err}"))
}

fn sample_triad_as_played() -> Vec<HeldNoteEntry> {
    vec![
        HeldNoteEntry {
            note: 64,
            velocity: 92,
            order_seq: 1,
        },
        HeldNoteEntry {
            note: 60,
            velocity: 100,
            order_seq: 2,
        },
        HeldNoteEntry {
            note: 67,
            velocity: 84,
            order_seq: 3,
        },
    ]
}

fn sample_tetrad_sorted() -> Vec<HeldNoteEntry> {
    vec![
        HeldNoteEntry {
            note: 60,
            velocity: 100,
            order_seq: 1,
        },
        HeldNoteEntry {
            note: 64,
            velocity: 96,
            order_seq: 2,
        },
        HeldNoteEntry {
            note: 67,
            velocity: 90,
            order_seq: 3,
        },
        HeldNoteEntry {
            note: 71,
            velocity: 88,
            order_seq: 4,
        },
    ]
}

fn flatten_single_note_steps(
    held: &[HeldNoteEntry],
    mode: ArpPatternMode,
    octave: OctaveExpansionSpec,
    seed: u64,
    cycle: u64,
) -> Result<Vec<u8>, String> {
    let pool = must_ok(build_pattern_pool(held, mode, octave, seed, cycle))?;
    Ok(pool
        .steps
        .into_iter()
        .filter_map(|step| step.first().map(|item| item.midi_note))
        .collect())
}

#[test]
fn test_limits_and_chinese_labels() {
    assert_eq!(ArpSpecLimits::ppq(), 960);
    assert_eq!(ArpSpecLimits::min_bpm_milli(), 20_000);
    assert_eq!(ArpSpecLimits::max_bpm_milli(), 400_000);
    assert_eq!(ArpSpecLimits::max_held_notes(), 32);
    assert_eq!(ArpSpecLimits::max_accent_steps(), 32);
    assert_eq!(ArpSpecLimits::max_sequence_steps(), 256);

    let pattern_modes = [
        ArpPatternMode::Up,
        ArpPatternMode::Down,
        ArpPatternMode::UpDownInclusive,
        ArpPatternMode::UpDownExclusive,
        ArpPatternMode::AsPlayed,
        ArpPatternMode::Converge,
        ArpPatternMode::Diverge,
        ArpPatternMode::Chord,
        ArpPatternMode::DeterministicShuffle,
    ];
    for mode in pattern_modes {
        assert!(!mode.label_zh().is_empty());
    }

    let dirs = [
        OctaveExpansionDirection::Up,
        OctaveExpansionDirection::Down,
        OctaveExpansionDirection::UpDown,
        OctaveExpansionDirection::Alternate,
    ];
    for dir in dirs {
        assert!(!dir.label_zh().is_empty());
    }

    let policies = [
        OctaveFoldPolicy::Clamp,
        OctaveFoldPolicy::FoldOctave,
        OctaveFoldPolicy::Drop,
    ];
    for policy in policies {
        assert!(!policy.label_zh().is_empty());
    }

    let retriggers = [
        RetriggerMode::Off,
        RetriggerMode::Note,
        RetriggerMode::Beat,
        RetriggerMode::Bar,
    ];
    for mode in retriggers {
        assert!(!mode.label_zh().is_empty());
    }

    let latches = [
        LatchMode::Off,
        LatchMode::Hold,
        LatchMode::Add,
        LatchMode::SustainPedalOnly,
    ];
    for mode in latches {
        assert!(!mode.label_zh().is_empty());
    }

    let curves = [
        VelocityCurveMode::AsPlayed,
        VelocityCurveMode::Fixed(100),
        VelocityCurveMode::RampUp {
            start: 40,
            end: 120,
        },
        VelocityCurveMode::RampDown {
            start: 120,
            end: 40,
        },
        VelocityCurveMode::Bell {
            edge: 50,
            peak: 120,
        },
    ];
    for curve in curves {
        assert!(!curve.label_zh().is_empty());
    }

    let accents = [
        AccentKind::Ghost,
        AccentKind::Normal,
        AccentKind::Accent,
        AccentKind::Rest,
    ];
    for kind in accents {
        assert!(!kind.label_zh().is_empty());
    }
}

#[test]
fn test_all_pattern_sorting_modes() -> Result<(), String> {
    let triad = sample_triad_as_played();
    let tetrad = sample_tetrad_sorted();
    let oct = OctaveExpansionSpec::default();

    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::Up, oct, 1, 0)?,
        vec![60, 64, 67]
    );
    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::Down, oct, 1, 0)?,
        vec![67, 64, 60]
    );
    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::UpDownInclusive, oct, 1, 0)?,
        vec![60, 64, 67, 67, 64, 60]
    );
    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::UpDownExclusive, oct, 1, 0)?,
        vec![60, 64, 67, 64]
    );
    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::AsPlayed, oct, 1, 0)?,
        vec![64, 60, 67]
    );
    assert_eq!(
        flatten_single_note_steps(&tetrad, ArpPatternMode::Converge, oct, 1, 0)?,
        vec![60, 71, 64, 67]
    );
    assert_eq!(
        flatten_single_note_steps(&tetrad, ArpPatternMode::Diverge, oct, 1, 0)?,
        vec![64, 67, 60, 71]
    );
    assert_eq!(
        flatten_single_note_steps(&triad, ArpPatternMode::Diverge, oct, 1, 0)?,
        vec![64, 60, 67]
    );

    let chord_pool = must_ok(build_pattern_pool(&triad, ArpPatternMode::Chord, oct, 1, 0))?;
    assert_eq!(chord_pool.steps.len(), 1);
    let chord_notes: Vec<u8> = chord_pool.steps[0].iter().map(|n| n.midi_note).collect();
    assert_eq!(chord_notes, vec![60, 64, 67]);

    let shuffle_a =
        flatten_single_note_steps(&tetrad, ArpPatternMode::DeterministicShuffle, oct, 42, 0)?;
    let shuffle_b =
        flatten_single_note_steps(&tetrad, ArpPatternMode::DeterministicShuffle, oct, 42, 0)?;
    assert_eq!(shuffle_a, shuffle_b);
    let mut sorted_shuffle = shuffle_a;
    sorted_shuffle.sort_unstable();
    assert_eq!(sorted_shuffle, vec![60, 64, 67, 71]);
    Ok(())
}

#[test]
fn test_octave_expansion_and_fold_policies() -> Result<(), String> {
    let high_notes = vec![HeldNoteEntry {
        note: 120,
        velocity: 100,
        order_seq: 1,
    }];

    let fold_spec = OctaveExpansionSpec {
        octave_offset: 0,
        octave_span: 2,
        direction: OctaveExpansionDirection::Up,
        fold_policy: OctaveFoldPolicy::FoldOctave,
        min_note: 60,
        max_note: 127,
    };
    let folded = flatten_single_note_steps(&high_notes, ArpPatternMode::Up, fold_spec, 1, 0)?;
    assert_eq!(folded, vec![120, 120]);

    let clamp_spec = OctaveExpansionSpec {
        octave_offset: 0,
        octave_span: 2,
        direction: OctaveExpansionDirection::Up,
        fold_policy: OctaveFoldPolicy::Clamp,
        min_note: 60,
        max_note: 127,
    };
    let clamped = flatten_single_note_steps(&high_notes, ArpPatternMode::Up, clamp_spec, 1, 0)?;
    assert_eq!(clamped, vec![120, 127]);

    let drop_spec = OctaveExpansionSpec {
        octave_offset: 0,
        octave_span: 2,
        direction: OctaveExpansionDirection::Up,
        fold_policy: OctaveFoldPolicy::Drop,
        min_note: 60,
        max_note: 127,
    };
    let dropped = flatten_single_note_steps(&high_notes, ArpPatternMode::Up, drop_spec, 1, 0)?;
    assert_eq!(dropped, vec![120]);

    let alt_spec = OctaveExpansionSpec {
        octave_offset: 0,
        octave_span: 3,
        direction: OctaveExpansionDirection::Alternate,
        fold_policy: OctaveFoldPolicy::FoldOctave,
        min_note: 0,
        max_note: 127,
    };
    assert_eq!(alt_spec.octave_layers(), vec![0, 1, -1]);

    let up_down_spec = OctaveExpansionSpec {
        octave_offset: 0,
        octave_span: 3,
        direction: OctaveExpansionDirection::UpDown,
        fold_policy: OctaveFoldPolicy::FoldOctave,
        min_note: 0,
        max_note: 127,
    };
    assert_eq!(up_down_spec.octave_layers(), vec![0, 1, 2, 1, 0]);

    let down_spec = OctaveExpansionSpec {
        octave_offset: 1,
        octave_span: 2,
        direction: OctaveExpansionDirection::Down,
        fold_policy: OctaveFoldPolicy::FoldOctave,
        min_note: 0,
        max_note: 127,
    };
    assert_eq!(down_spec.octave_layers(), vec![1, 0]);
    Ok(())
}

#[test]
fn test_gate_ratio_and_legato_overlap() -> Result<(), String> {
    let normal_gate = GateSpec {
        gate_bps: 7_500,
        min_gate_ticks: 1,
        min_gate_us: 1_000,
    };
    let computed = must_ok(normal_gate.compute_duration(240, 125_000, 10_000))?;
    assert_eq!(computed.gate_ticks, 180);
    assert_eq!(computed.gate_us, 93_750);
    assert_eq!(computed.effective_gate_bps, 7_500);
    assert!(!computed.is_legato_overlap);

    let legato_gate = GateSpec {
        gate_bps: 12_500,
        min_gate_ticks: 1,
        min_gate_us: 1_000,
    };
    let legato = must_ok(legato_gate.compute_duration(240, 125_000, 10_000))?;
    assert_eq!(legato.gate_ticks, 300);
    assert_eq!(legato.gate_us, 156_250);
    assert!(legato.is_legato_overlap);

    let tiny_gate = GateSpec {
        gate_bps: 100,
        min_gate_ticks: 4,
        min_gate_us: 2_000,
    };
    let floored = must_ok(tiny_gate.compute_duration(60, 31_250, 10_000))?;
    assert_eq!(floored.gate_ticks, 4);
    assert_eq!(floored.gate_us, 2_000);
    Ok(())
}

#[test]
fn test_sync_divisions_and_free_ms_rates() -> Result<(), String> {
    let divisions = [
        (SyncDivision::Whole, 3_840),
        (SyncDivision::HalfDotted, 2_880),
        (SyncDivision::Half, 1_920),
        (SyncDivision::HalfTriplet, 1_280),
        (SyncDivision::QuarterDotted, 1_440),
        (SyncDivision::Quarter, 960),
        (SyncDivision::QuarterTriplet, 640),
        (SyncDivision::EighthDotted, 720),
        (SyncDivision::Eighth, 480),
        (SyncDivision::EighthTriplet, 320),
        (SyncDivision::SixteenthDotted, 360),
        (SyncDivision::Sixteenth, 240),
        (SyncDivision::SixteenthTriplet, 160),
        (SyncDivision::ThirtySecond, 120),
        (SyncDivision::ThirtySecondTriplet, 80),
        (SyncDivision::SixtyFourth, 60),
    ];
    for (division, expected_ticks) in divisions {
        assert_eq!(division.ticks_at_ppq960(), expected_ticks);
        assert!(!division.label_zh().is_empty());
    }

    let quarter_120 = must_ok(
        ArpRateSpec::TempoSync {
            division: SyncDivision::Quarter,
            bpm_milli: 120_000,
        }
        .resolve(),
    )?;
    assert_eq!(quarter_120.step_ticks, 960);
    assert_eq!(quarter_120.step_us, 500_000);
    assert!(quarter_120.is_tempo_synced);

    let free_250ms = must_ok(
        ArpRateSpec::FreeMs {
            interval_ms: 250,
            reference_bpm_milli: 120_000,
        }
        .resolve(),
    )?;
    assert_eq!(free_250ms.step_us, 250_000);
    assert_eq!(free_250ms.step_ticks, 480);
    assert!(!free_250ms.is_tempo_synced);
    Ok(())
}

#[test]
fn test_latch_hold_add_and_sustain_pedal_state_machine() -> Result<(), String> {
    let mut sm = LatchStateMachine::new(LatchMode::Hold);
    assert_eq!(sm.mode(), LatchMode::Hold);
    assert!(!sm.sustain_pedal_down());

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 60,
            velocity: 100
        }))?,
        LatchTransition::AddedNote { note: 60 }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 64,
            velocity: 95
        }))?,
        LatchTransition::AddedNote { note: 64 }
    );
    assert_eq!(sm.physical_note_count(), 2);
    assert_eq!(sm.active_note_count(), 2);

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOff { note: 60 }))?,
        LatchTransition::RetainedByLatch { note: 60 }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 64,
            velocity: 0
        }))?,
        LatchTransition::RetainedByLatch { note: 64 }
    );
    assert_eq!(sm.physical_note_count(), 0);
    assert_eq!(sm.active_note_count(), 2);

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 67,
            velocity: 110
        }))?,
        LatchTransition::ReplacedLatchWithNote { note: 67 }
    );
    assert_eq!(sm.active_notes_by_pitch().len(), 1);
    assert_eq!(sm.active_notes_as_played()[0].note, 67);

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOff { note: 67 }))?,
        LatchTransition::RetainedByLatch { note: 67 }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::SetMode {
            mode: LatchMode::Add
        }))?,
        LatchTransition::ModeChanged {
            mode: LatchMode::Add
        }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 67,
            velocity: 90
        }))?,
        LatchTransition::ToggledOffLatchedNote { note: 67 }
    );
    assert_eq!(sm.active_note_count(), 0);

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::SetMode {
            mode: LatchMode::SustainPedalOnly
        }))?,
        LatchTransition::ModeChanged {
            mode: LatchMode::SustainPedalOnly
        }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::SustainPedal { pressed: true }))?,
        LatchTransition::PedalPressed
    );
    assert!(sm.sustain_pedal_down());
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOn {
            note: 62,
            velocity: 100
        }))?,
        LatchTransition::AddedNote { note: 62 }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOff { note: 62 }))?,
        LatchTransition::RetainedByPedal { note: 62 }
    );
    assert_eq!(sm.active_note_count(), 1);
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::SustainPedal { pressed: false }))?,
        LatchTransition::PedalReleased { released_count: 1 }
    );
    assert_eq!(sm.active_note_count(), 0);

    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::SetMode {
            mode: LatchMode::Hold
        }))?,
        LatchTransition::ModeChanged {
            mode: LatchMode::Hold
        }
    );
    must_ok(sm.handle_event(LatchInputEvent::NoteOn {
        note: 60,
        velocity: 100,
    }))?;
    must_ok(sm.handle_event(LatchInputEvent::NoteOff { note: 60 }))?;
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::ClearLatch))?,
        LatchTransition::LatchCleared { cleared_count: 1 }
    );
    must_ok(sm.handle_event(LatchInputEvent::NoteOn {
        note: 60,
        velocity: 100,
    }))?;
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::AllNotesOff))?,
        LatchTransition::AllCleared { cleared_count: 1 }
    );
    assert_eq!(
        must_ok(sm.handle_event(LatchInputEvent::NoteOff { note: 60 }))?,
        LatchTransition::NoChange
    );
    Ok(())
}

#[test]
fn test_retrigger_modes_and_time_signature() -> Result<(), String> {
    let ts_4_4 = ArpTimeSignature {
        numerator: 4,
        denominator: 4,
    };
    assert_eq!(must_ok(ts_4_4.beat_ticks())?, 960);
    assert_eq!(must_ok(ts_4_4.bar_ticks())?, 3_840);

    let ts_6_8 = ArpTimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!(must_ok(ts_6_8.beat_ticks())?, 480);
    assert_eq!(must_ok(ts_6_8.bar_ticks())?, 2_880);

    assert!(!must_ok(should_retrigger(
        RetriggerMode::Off,
        Some(0),
        960,
        ts_4_4,
        true
    ))?);
    assert!(must_ok(should_retrigger(
        RetriggerMode::Note,
        Some(0),
        240,
        ts_4_4,
        true
    ))?);
    assert!(!must_ok(should_retrigger(
        RetriggerMode::Note,
        Some(0),
        240,
        ts_4_4,
        false
    ))?);
    assert!(!must_ok(should_retrigger(
        RetriggerMode::Beat,
        Some(240),
        720,
        ts_4_4,
        false
    ))?);
    assert!(must_ok(should_retrigger(
        RetriggerMode::Beat,
        Some(720),
        960,
        ts_4_4,
        false
    ))?);
    assert!(!must_ok(should_retrigger(
        RetriggerMode::Bar,
        Some(2_880),
        3_600,
        ts_4_4,
        false
    ))?);
    assert!(must_ok(should_retrigger(
        RetriggerMode::Bar,
        Some(3_600),
        3_840,
        ts_4_4,
        false
    ))?);
    Ok(())
}

#[test]
fn test_velocity_curves_and_accent_templates() -> Result<(), String> {
    assert_eq!(VelocityCurveMode::AsPlayed.evaluate(88, 0, 4), 88);
    assert_eq!(VelocityCurveMode::Fixed(105).evaluate(50, 2, 4), 105);

    let ramp_up = VelocityCurveMode::RampUp {
        start: 40,
        end: 100,
    };
    assert_eq!(ramp_up.evaluate(100, 0, 4), 40);
    assert_eq!(ramp_up.evaluate(100, 1, 4), 60);
    assert_eq!(ramp_up.evaluate(100, 2, 4), 80);
    assert_eq!(ramp_up.evaluate(100, 3, 4), 100);

    let ramp_down = VelocityCurveMode::RampDown {
        start: 100,
        end: 40,
    };
    assert_eq!(ramp_down.evaluate(100, 0, 4), 100);
    assert_eq!(ramp_down.evaluate(100, 3, 4), 40);

    let bell = VelocityCurveMode::Bell {
        edge: 40,
        peak: 120,
    };
    assert_eq!(bell.evaluate(100, 0, 5), 40);
    assert_eq!(bell.evaluate(100, 2, 5), 120);
    assert_eq!(bell.evaluate(100, 4, 5), 40);

    let classic = AccentTemplate::four_beat_classic();
    must_ok(classic.validate())?;
    assert_eq!(classic.steps.len(), 4);
    assert_eq!(classic.step_at(0).kind, AccentKind::Accent);
    assert_eq!(classic.step_at(1).kind, AccentKind::Ghost);

    let syncopated = AccentTemplate::syncopated_groove();
    must_ok(syncopated.validate())?;
    assert_eq!(syncopated.step_at(2).kind, AccentKind::Rest);
    Ok(())
}

#[test]
fn test_plan_arpeggio_sequence_integration() -> Result<(), String> {
    let held = sample_triad_as_played();
    let config = ArpeggiatorConfig {
        pattern_mode: ArpPatternMode::Up,
        octave: OctaveExpansionSpec::default(),
        gate: GateSpec::default(),
        rate: ArpRateSpec::TempoSync {
            division: SyncDivision::Sixteenth,
            bpm_milli: 120_000,
        },
        swing_bps: 1_000,
        time_signature: ArpTimeSignature::default(),
        retrigger_mode: RetriggerMode::Beat,
        velocity_curve: VelocityCurveMode::Fixed(90),
        accent_template: AccentTemplate::syncopated_groove(),
        shuffle_seed: 77,
    };
    let mut note_triggers = BTreeSet::new();
    note_triggers.insert(0);

    let steps = must_ok(plan_arpeggio_sequence(&config, &held, 0, 8, &note_triggers))?;
    assert_eq!(steps.len(), 8);
    assert_eq!(steps[0].start_tick, 0);
    assert!(steps[0].retriggered);
    assert_eq!(steps[0].notes[0].midi_note, 60);
    assert_eq!(steps[0].notes[0].velocity, 110);

    assert_eq!(steps[1].start_tick, 264);
    assert!(!steps[1].retriggered);
    assert_eq!(steps[1].notes[0].midi_note, 64);
    assert_eq!(steps[1].notes[0].velocity, 70);

    assert_eq!(steps[2].accent_kind, AccentKind::Rest);
    assert!(steps[2].notes.is_empty());

    assert_eq!(steps[4].start_tick, 960);
    assert!(steps[4].retriggered);
    assert_eq!(steps[4].pattern_position, 0);
    assert_eq!(steps[4].notes[0].midi_note, 60);

    let shuffle_cfg = ArpeggiatorConfig {
        pattern_mode: ArpPatternMode::DeterministicShuffle,
        retrigger_mode: RetriggerMode::Off,
        accent_template: AccentTemplate::straight_even(),
        ..ArpeggiatorConfig::default()
    };
    let s1 = must_ok(plan_arpeggio_sequence(
        &shuffle_cfg,
        &held,
        0,
        9,
        &BTreeSet::new(),
    ))?;
    let s2 = must_ok(plan_arpeggio_sequence(
        &shuffle_cfg,
        &held,
        0,
        9,
        &BTreeSet::new(),
    ))?;
    assert_eq!(s1, s2);
    assert_eq!(s1[3].cycle_index, 1);
    Ok(())
}

#[test]
fn test_boundary_validation_errors_are_chinese() {
    let cases: Vec<ArpSpecError> = vec![
        ArpSpecError::MidiNoteOutOfRange {
            note: 128,
            max: 127,
        },
        ArpSpecError::VelocityOutOfRange {
            velocity: 128,
            max: 127,
        },
        ArpSpecError::FixedVelocityZero,
        ArpSpecError::NoteRangeInverted {
            min_note: 80,
            max_note: 60,
        },
        ArpSpecError::OctaveOffsetOutOfRange {
            offset: 5,
            min: -4,
            max: 4,
        },
        ArpSpecError::OctaveSpanOutOfRange {
            span: 0,
            min: 1,
            max: 5,
        },
        ArpSpecError::GateRatioOutOfRange {
            gate_bps: 50,
            min: 100,
            max: 20_000,
        },
        ArpSpecError::BpmMilliOutOfRange {
            bpm_milli: 10_000,
            min: 20_000,
            max: 400_000,
        },
        ArpSpecError::FreeIntervalOutOfRange {
            interval_ms: 5,
            min: 10,
            max: 10_000,
        },
        ArpSpecError::SwingOutOfRange {
            swing_bps: 3_000,
            min: -2_500,
            max: 2_500,
        },
        ArpSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        },
        ArpSpecError::AccentTemplateEmpty,
        ArpSpecError::AccentTemplateTooLong { len: 33, max: 32 },
        ArpSpecError::AccentDeltaOutOfRange {
            step_index: 0,
            delta: 200,
        },
        ArpSpecError::AccentGateScaleOutOfRange {
            step_index: 0,
            scale_bps: 500,
            min: 1_000,
            max: 20_000,
        },
        ArpSpecError::HeldNotesCapacityExceeded {
            current: 32,
            max: 32,
        },
        ArpSpecError::SequenceStepsOutOfRange { steps: 0, max: 256 },
        ArpSpecError::StepDurationInvalid {
            ticks: 0,
            max: 30_720,
        },
        ArpSpecError::EmptyPatternPool,
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }

    let mut bad_cfg = ArpeggiatorConfig::default();
    bad_cfg.swing_bps = 3_000;
    assert!(matches!(
        bad_cfg.validate(),
        Err(ArpSpecError::SwingOutOfRange { .. })
    ));

    let bad_rate = ArpRateSpec::FreeMs {
        interval_ms: 2,
        reference_bpm_milli: 120_000,
    };
    assert!(matches!(
        bad_rate.resolve(),
        Err(ArpSpecError::FreeIntervalOutOfRange { .. })
    ));

    let bad_ts = ArpTimeSignature {
        numerator: 0,
        denominator: 4,
    };
    assert!(matches!(
        bad_ts.validate(),
        Err(ArpSpecError::InvalidTimeSignature { .. })
    ));

    let bad_accent = AccentTemplate {
        name_zh: String::from("空模板"),
        steps: Vec::new(),
    };
    assert!(matches!(
        bad_accent.validate(),
        Err(ArpSpecError::AccentTemplateEmpty)
    ));

    let bad_accent_delta = AccentTemplate {
        name_zh: String::from("越界偏移"),
        steps: vec![AccentStepSpec {
            kind: AccentKind::Accent,
            velocity_delta: 128,
            gate_scale_bps: 10_000,
        }],
    };
    assert!(matches!(
        bad_accent_delta.validate(),
        Err(ArpSpecError::AccentDeltaOutOfRange { .. })
    ));

    let mut sm = LatchStateMachine::new(LatchMode::Add);
    for note in 0..32u8 {
        assert!(
            sm.handle_event(LatchInputEvent::NoteOn {
                note,
                velocity: 100
            })
            .is_ok()
        );
    }
    assert!(matches!(
        sm.handle_event(LatchInputEvent::NoteOn {
            note: 40,
            velocity: 100
        }),
        Err(ArpSpecError::HeldNotesCapacityExceeded {
            current: 32,
            max: 32
        })
    ));
}
