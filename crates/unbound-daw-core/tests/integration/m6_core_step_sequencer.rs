use std::collections::BTreeMap;

use unbound_daw_core::step_sequencer::{
    EvaluatedStepEvent, MAX_EVALUATED_STEP_EVENTS, RatchetVelocityCurve,
    STEP_SEQUENCER_EXTENSION_KEY, StepCell, StepCellUpdate, StepDivision, StepLane, StepLaneId,
    StepPattern, StepPatternId, StepResolution, StepSequencerCommand, StepSequencerError,
    StepSequencerHistory, bake_pattern_to_midi_clip, clip_evaluated_event_to_window,
    evaluate_step_events_into, evaluate_step_events_with_swing_into, load_project_step_sequencer,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, BusTarget, FreezeAssetMeta, GainDb, IdAllocator, MidiPitch, MidiVelocity,
    NodeKindId, NodeSpec, NonEmptyString, PPQ, Pan, PatchGraph, PatchNode, PortDirection, PortKind,
    PortName, PortSpec, Project, StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase,
    Track, TrackFreezeState, TrackId, TrackRecordArm, decode_json, encode_json,
};

fn build_test_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

fn build_test_project() -> (Project, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid ts"),
    );
    let mut project = Project::new(NonEmptyString::new("StepSeqTest").expect("name"), timebase);
    let track_id = project.id_allocator.allocate_track().expect("track id");
    let node_id = project.id_allocator.allocate_patch_node().expect("node id");
    let track = Track {
        id: track_id,
        name: NonEmptyString::new("Drums").expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("audio.pass").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    (project, track_id)
}

fn make_lane(id: u64, name: &str, pitch: u8, step_count: u8, division: StepDivision) -> StepLane {
    StepLane::new(
        StepLaneId::new(id),
        NonEmptyString::new(name).expect("lane name"),
        MidiPitch::new(pitch).expect("pitch"),
        step_count,
        division,
    )
}

fn make_cell(
    velocity: u8,
    probability: f64,
    ratchet_count: u8,
    ratchet_curve: RatchetVelocityCurve,
    micro_timing_ticks: i64,
    pitch_offset: i8,
    gate_ratio: f64,
) -> StepCell {
    StepCell {
        active: true,
        velocity: MidiVelocity::new(velocity).expect("vel"),
        probability,
        ratchet_count,
        ratchet_curve,
        micro_timing_ticks,
        pitch_offset,
        gate_ratio,
    }
}

fn placeholder_event() -> EvaluatedStepEvent {
    EvaluatedStepEvent {
        start_offset: Tick::ZERO,
        duration: TickDuration::new(1).expect("dur"),
        pitch: MidiPitch::new(0).expect("pitch"),
        velocity: MidiVelocity::new(1).expect("vel"),
    }
}

#[test]
fn json_roundtrip_and_extra_fields_persistence() {
    let (mut project, track_id) = build_test_project();
    let mut history = StepSequencerHistory::new();
    let pattern_id = StepPatternId::new(1);

    let mut pattern = StepPattern::new(
        pattern_id,
        track_id,
        NonEmptyString::new("Polyrhythm Kit").expect("name"),
        StepResolution::Steps32,
        StepDivision::Sixteenth,
        0.25,
    );
    let mut kick = make_lane(10, "Kick", 36, 16, StepDivision::Sixteenth);
    kick.steps[0] = make_cell(120, 1.0, 1, RatchetVelocityCurve::Flat, 0, 0, 0.9);
    kick.steps[4] = make_cell(110, 0.75, 2, RatchetVelocityCurve::RampUp, -20, 2, 0.6);

    let mut hat = make_lane(20, "Hat", 42, 7, StepDivision::ThirtySecond);
    hat.swing_override = Some(0.4);
    hat.steps[0] = make_cell(95, 0.85, 3, RatchetVelocityCurve::RampDown, 15, -3, 1.25);

    pattern.lanes.push(kick);
    pattern.lanes.push(hat);

    history
        .apply(
            &mut project,
            &StepSequencerCommand::CreatePattern {
                pattern: pattern.clone(),
            },
        )
        .expect("create pattern");

    assert!(
        project
            .extra_fields
            .contains_key(STEP_SEQUENCER_EXTENSION_KEY)
    );

    let registry = build_test_registry();
    let encoded = encode_json(&project).expect("encode json");
    let decoded = decode_json(&encoded, &registry).expect("decode json");
    let loaded = load_project_step_sequencer(&decoded.project).expect("load step sequencer");
    assert_eq!(loaded.patterns.get(&pattern_id), Some(&pattern));

    history
        .apply(
            &mut project,
            &StepSequencerCommand::DeletePattern { pattern_id },
        )
        .expect("delete pattern");
    assert!(
        !project
            .extra_fields
            .contains_key(STEP_SEQUENCER_EXTENSION_KEY)
    );
}

#[test]
fn dual_path_realtime_and_offline_bake_exact_parity() {
    let (_project, track_id) = build_test_project();
    let mut pattern = StepPattern::new(
        StepPatternId::new(42),
        track_id,
        NonEmptyString::new("Parity Pattern").expect("name"),
        StepResolution::Steps64,
        StepDivision::Sixteenth,
        0.3,
    );

    let mut lane_a = make_lane(1, "Kick 3", 36, 3, StepDivision::Sixteenth);
    lane_a.steps[0] = make_cell(127, 1.0, 1, RatchetVelocityCurve::Flat, -80, 0, 0.9);
    lane_a.steps[1] = make_cell(100, 0.55, 4, RatchetVelocityCurve::RampUp, 40, 12, 0.75);
    lane_a.steps[2] = make_cell(90, 0.0, 2, RatchetVelocityCurve::Flat, 0, 0, 0.5);

    let mut lane_b = make_lane(2, "Snare 5", 38, 5, StepDivision::SixteenthTriplet);
    lane_b.swing_override = Some(0.5);
    lane_b.steps[0] = make_cell(112, 0.8, 3, RatchetVelocityCurve::RampDown, -50, -40, 1.6);
    lane_b.steps[3] = make_cell(84, 0.4, 8, RatchetVelocityCurve::RampUp, 60, 48, 2.0);

    let mut lane_c = make_lane(3, "Hat 7", 42, 7, StepDivision::ThirtySecond);
    lane_c.steps[1] = make_cell(70, 0.65, 2, RatchetVelocityCurve::Flat, 30, 0, 0.05);
    lane_c.steps[6] = make_cell(105, 1.0, 5, RatchetVelocityCurve::RampDown, -30, 5, 1.0);

    pattern.lanes.push(lane_a);
    pattern.lanes.push(lane_b);
    pattern.lanes.push(lane_c);

    let target_bars = 4_u32;
    let total_ticks = u64::from(target_bars) * PPQ * 4;

    for seed in [0_u64, 1, 1337, 0xDEAD_BEEF_CAFE_BABE] {
        let mut realtime_events: Vec<(u64, StepLaneId, EvaluatedStepEvent)> = Vec::new();
        let mut stack_buf = [placeholder_event(); MAX_EVALUATED_STEP_EVENTS];

        for lane in &pattern.lanes {
            let step_ticks = lane.division.ticks_per_step();
            let total_steps = total_ticks.div_ceil(step_ticks);
            let lane_len = u64::from(lane.step_count);
            for abs_step in 0..total_steps {
                let cycle_idx = abs_step / lane_len;
                let step_idx = (abs_step % lane_len) as usize;
                let written = evaluate_step_events_with_swing_into(
                    lane,
                    pattern.swing,
                    step_idx,
                    cycle_idx,
                    seed,
                    &mut stack_buf,
                );
                for ev in stack_buf.iter().take(written) {
                    if let Some(clipped) = clip_evaluated_event_to_window(*ev, total_ticks) {
                        realtime_events.push((clipped.start_offset.get(), lane.id, clipped));
                    }
                }
            }
        }

        realtime_events.sort_by_key(|(start, lane_id, ev)| {
            (
                *start,
                *lane_id,
                ev.pitch.get(),
                ev.velocity.get(),
                ev.duration.get(),
            )
        });

        let mut allocator = IdAllocator::new();
        let clip = bake_pattern_to_midi_clip(
            &pattern,
            Tick::new(PPQ * 4),
            target_bars,
            seed,
            &mut allocator,
        )
        .expect("bake clip");
        clip.validate().expect("baked clip must be valid");

        let baked_events: Vec<EvaluatedStepEvent> = clip
            .notes
            .values()
            .map(|note| EvaluatedStepEvent {
                start_offset: note.start_offset,
                duration: note.duration,
                pitch: note.pitch,
                velocity: note.velocity,
            })
            .collect();

        let expected_events: Vec<EvaluatedStepEvent> =
            realtime_events.into_iter().map(|(_, _, ev)| ev).collect();
        assert_eq!(baked_events, expected_events);
        assert!(!baked_events.is_empty());
    }

    let mut alloc1 = IdAllocator::new();
    let mut alloc2 = IdAllocator::new();
    let clip_seed_a = bake_pattern_to_midi_clip(&pattern, Tick::ZERO, target_bars, 11, &mut alloc1)
        .expect("seed a");
    let clip_seed_b = bake_pattern_to_midi_clip(&pattern, Tick::ZERO, target_bars, 22, &mut alloc2)
        .expect("seed b");
    let seq_a: Vec<(Tick, TickDuration, MidiPitch, MidiVelocity)> = clip_seed_a
        .notes
        .values()
        .map(|n| (n.start_offset, n.duration, n.pitch, n.velocity))
        .collect();
    let seq_b: Vec<(Tick, TickDuration, MidiPitch, MidiVelocity)> = clip_seed_b
        .notes
        .values()
        .map(|n| (n.start_offset, n.duration, n.pitch, n.velocity))
        .collect();
    assert_ne!(seq_a, seq_b);
}

#[test]
fn polyrhythm_boundaries_1_16_32_64_and_3_4_5_7() {
    let (_project, track_id) = build_test_project();

    for (step_count, target_bars, expected_hits) in [
        (1_u8, 1_u32, 16_usize),
        (16_u8, 2_u32, 2_usize),
        (32_u8, 2_u32, 1_usize),
        (64_u8, 4_u32, 1_usize),
    ] {
        let mut pattern = StepPattern::new(
            StepPatternId::new(u64::from(step_count)),
            track_id,
            NonEmptyString::new("Boundary").expect("name"),
            StepResolution::Steps64,
            StepDivision::Sixteenth,
            0.0,
        );
        let mut lane = make_lane(1, "Pulse", 60, step_count, StepDivision::Sixteenth);
        lane.steps[0] = StepCell::active_default();
        assert_eq!(lane.active_steps().len(), step_count as usize);
        assert!(lane.step_at(0).is_some());
        assert!(lane.step_at(step_count as usize).is_none());
        pattern.lanes.push(lane);

        let mut alloc = IdAllocator::new();
        let clip = bake_pattern_to_midi_clip(&pattern, Tick::ZERO, target_bars, 7, &mut alloc)
            .expect("bake boundary");
        clip.validate().expect("valid clip");
        assert_eq!(clip.notes.len(), expected_hits);
    }

    let mut poly_3_4 = StepPattern::new(
        StepPatternId::new(304),
        track_id,
        NonEmptyString::new("Poly 3:4").expect("name"),
        StepResolution::Steps16,
        StepDivision::Sixteenth,
        0.0,
    );
    let mut lane3 = make_lane(1, "Three", 36, 3, StepDivision::Sixteenth);
    lane3.steps[0] = StepCell::active_default();
    let mut lane4 = make_lane(2, "Four", 38, 4, StepDivision::Sixteenth);
    lane4.steps[0] = StepCell::active_default();
    poly_3_4.lanes.push(lane3);
    poly_3_4.lanes.push(lane4);

    let mut alloc = IdAllocator::new();
    let clip_3_4 =
        bake_pattern_to_midi_clip(&poly_3_4, Tick::ZERO, 3, 1, &mut alloc).expect("bake 3:4");
    let three_hits: Vec<u64> = clip_3_4
        .notes
        .values()
        .filter(|n| n.pitch.get() == 36)
        .map(|n| n.start_offset.get())
        .collect();
    let four_hits: Vec<u64> = clip_3_4
        .notes
        .values()
        .filter(|n| n.pitch.get() == 38)
        .map(|n| n.start_offset.get())
        .collect();
    assert_eq!(three_hits.len(), 16);
    assert_eq!(four_hits.len(), 12);
    assert_eq!(three_hits[4], 12 * 240);
    assert_eq!(four_hits[3], 12 * 240);

    let mut poly_5_7 = StepPattern::new(
        StepPatternId::new(507),
        track_id,
        NonEmptyString::new("Poly 5:7").expect("name"),
        StepResolution::Steps64,
        StepDivision::Sixteenth,
        0.0,
    );
    let mut lane5 = make_lane(1, "Five", 48, 5, StepDivision::Sixteenth);
    lane5.steps[0] = StepCell::active_default();
    let mut lane7 = make_lane(2, "Seven", 55, 7, StepDivision::Sixteenth);
    lane7.steps[0] = StepCell::active_default();
    poly_5_7.lanes.push(lane5);
    poly_5_7.lanes.push(lane7);

    let clip_5_7 =
        bake_pattern_to_midi_clip(&poly_5_7, Tick::ZERO, 5, 1, &mut alloc).expect("bake 5:7");
    let five_hits: Vec<u64> = clip_5_7
        .notes
        .values()
        .filter(|n| n.pitch.get() == 48)
        .map(|n| n.start_offset.get())
        .collect();
    let seven_hits: Vec<u64> = clip_5_7
        .notes
        .values()
        .filter(|n| n.pitch.get() == 55)
        .map(|n| n.start_offset.get())
        .collect();
    assert!(five_hits.contains(&(35 * 240)));
    assert!(seven_hits.contains(&(35 * 240)));
}

#[test]
fn ratchet_curves_micro_timing_and_pitch_clamping() {
    let mut lane = make_lane(1, "Ratchet", 120, 4, StepDivision::Sixteenth);
    lane.steps[0] = make_cell(100, 1.0, 4, RatchetVelocityCurve::RampUp, -120, 20, 0.8);
    lane.steps[1] = make_cell(100, 1.0, 4, RatchetVelocityCurve::RampDown, 0, -48, 0.8);
    lane.steps[2] = make_cell(100, 1.0, 4, RatchetVelocityCurve::Flat, 0, 0, 0.8);

    let mut out = [placeholder_event(); MAX_EVALUATED_STEP_EVENTS];

    let count_up = evaluate_step_events_into(&lane, 0, 0, 99, &mut out);
    assert_eq!(count_up, 4);
    assert_eq!(out[0].start_offset.get(), 0);
    assert_eq!(out[0].pitch.get(), 127);
    let vels_up: Vec<u8> = out[..count_up].iter().map(|e| e.velocity.get()).collect();
    assert_eq!(vels_up, vec![50, 67, 83, 100]);

    let count_down = evaluate_step_events_into(&lane, 1, 0, 99, &mut out);
    assert_eq!(count_down, 4);
    assert_eq!(out[0].pitch.get(), 72);
    let vels_down: Vec<u8> = out[..count_down].iter().map(|e| e.velocity.get()).collect();
    assert_eq!(vels_down, vec![100, 83, 67, 50]);

    let count_flat = evaluate_step_events_into(&lane, 2, 0, 99, &mut out);
    assert_eq!(count_flat, 4);
    assert!(out[..count_flat].iter().all(|e| e.velocity.get() == 100));

    let count_oob = evaluate_step_events_into(&lane, 4, 0, 99, &mut out);
    assert_eq!(count_oob, 0);
}

#[test]
fn transactional_commands_undo_redo_and_bake_clip() {
    let (mut project, track_id) = build_test_project();
    let registry = build_test_registry();
    let mut history = StepSequencerHistory::new();
    let pattern_id = StepPatternId::new(1);
    let lane_id = StepLaneId::new(10);

    let pattern = StepPattern::new(
        pattern_id,
        track_id,
        NonEmptyString::new("Main Beat").expect("name"),
        StepResolution::Steps16,
        StepDivision::Sixteenth,
        0.0,
    );

    history
        .apply(
            &mut project,
            &StepSequencerCommand::CreatePattern { pattern },
        )
        .expect("create");
    history
        .apply(
            &mut project,
            &StepSequencerCommand::UpdatePatternSettings {
                pattern_id,
                name: NonEmptyString::new("Updated Beat").expect("name"),
                resolution: StepResolution::Steps32,
                division: StepDivision::Sixteenth,
                swing: 0.2,
            },
        )
        .expect("update settings");

    let lane = make_lane(10, "Kick", 36, 4, StepDivision::Sixteenth);
    history
        .apply(
            &mut project,
            &StepSequencerCommand::AddLane {
                pattern_id,
                lane: Box::new(lane),
            },
        )
        .expect("add lane");

    let cell0 = make_cell(120, 1.0, 1, RatchetVelocityCurve::Flat, 100, 0, 0.8);
    history
        .apply(
            &mut project,
            &StepSequencerCommand::SetStepCell {
                pattern_id,
                lane_id,
                step_index: 0,
                cell: cell0,
            },
        )
        .expect("set step 0");

    history
        .apply(
            &mut project,
            &StepSequencerCommand::UpdateLaneSettings {
                pattern_id,
                lane_id,
                name: NonEmptyString::new("Sub Kick").expect("name"),
                pitch: MidiPitch::new(35).expect("pitch"),
                division: StepDivision::ThirtySecond,
                swing_override: Some(0.1),
                mute: false,
                solo: false,
            },
        )
        .expect("update lane division clamps micro timing");

    let loaded_after_div = load_project_step_sequencer(&project).expect("load");
    let updated_lane = loaded_after_div.patterns[&pattern_id]
        .lane(lane_id)
        .expect("lane");
    assert_eq!(updated_lane.steps[0].micro_timing_ticks, 60);

    history
        .apply(
            &mut project,
            &StepSequencerCommand::BatchSetStepCells {
                pattern_id,
                lane_id,
                updates: vec![
                    StepCellUpdate {
                        step_index: 1,
                        cell: StepCell::active_default(),
                    },
                    StepCellUpdate {
                        step_index: 2,
                        cell: StepCell::active_default(),
                    },
                ],
            },
        )
        .expect("batch set");

    history
        .apply(
            &mut project,
            &StepSequencerCommand::ShiftLane {
                pattern_id,
                lane_id,
                offset: 1,
            },
        )
        .expect("shift right");
    let shifted = load_project_step_sequencer(&project).expect("load");
    let shifted_lane = shifted.patterns[&pattern_id].lane(lane_id).expect("lane");
    assert!(!shifted_lane.steps[0].active);
    assert!(shifted_lane.steps[1].active);
    assert!(shifted_lane.steps[2].active);
    assert!(shifted_lane.steps[3].active);

    history
        .apply(
            &mut project,
            &StepSequencerCommand::SetLaneStepCount {
                pattern_id,
                lane_id,
                step_count: 8,
            },
        )
        .expect("set step count");

    let bake_record = history
        .apply(
            &mut project,
            &StepSequencerCommand::BakePatternToMidiClip {
                pattern_id,
                start_tick: Tick::ZERO,
                target_bars: 2,
                seed: 55,
            },
        )
        .expect("bake clip command");
    assert!(bake_record.baked_clip.is_some());
    assert_eq!(project.tracks[&track_id].clips.len(), 1);
    project
        .validate(&registry)
        .expect("project valid after bake");

    let rev_before_overlap = project.revision;
    let err = history.apply(
        &mut project,
        &StepSequencerCommand::BakePatternToMidiClip {
            pattern_id,
            start_tick: Tick::new(PPQ * 4),
            target_bars: 1,
            seed: 55,
        },
    );
    assert!(matches!(
        err,
        Err(StepSequencerError::ClipRangeOverlap { .. })
    ));
    assert_eq!(project.revision, rev_before_overlap);

    history
        .apply(
            &mut project,
            &StepSequencerCommand::ClearLane {
                pattern_id,
                lane_id,
            },
        )
        .expect("clear lane");
    let cleared = load_project_step_sequencer(&project).expect("load");
    assert!(
        cleared.patterns[&pattern_id]
            .lane(lane_id)
            .expect("lane")
            .steps
            .iter()
            .all(|c| !c.active)
    );

    let total_steps = history.undo_len();
    assert!(total_steps >= 9);
    while history.can_undo() {
        history.undo(&mut project).expect("undo");
    }
    assert!(project.tracks[&track_id].clips.is_empty());
    assert!(
        !project
            .extra_fields
            .contains_key(STEP_SEQUENCER_EXTENSION_KEY)
    );
    assert_eq!(project.revision.get(), 0);

    while history.can_redo() {
        history.redo(&mut project).expect("redo");
    }
    assert_eq!(project.tracks[&track_id].clips.len(), 1);
    project
        .validate(&registry)
        .expect("project valid after redo");
}

#[test]
fn fail_fast_validation_rejects_invalid_inputs_and_frozen_tracks() {
    let (mut project, track_id) = build_test_project();
    let mut history = StepSequencerHistory::new();
    let pattern_id = StepPatternId::new(1);
    let lane_id = StepLaneId::new(1);

    let mut invalid_swing_pattern = StepPattern::new(
        pattern_id,
        track_id,
        NonEmptyString::new("Bad").expect("name"),
        StepResolution::Steps16,
        StepDivision::Sixteenth,
        f64::NAN,
    );
    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::CreatePattern {
                pattern: invalid_swing_pattern.clone(),
            },
        ),
        Err(StepSequencerError::InvalidSwing { .. })
    ));

    invalid_swing_pattern.swing = f64::INFINITY;
    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::CreatePattern {
                pattern: invalid_swing_pattern,
            },
        ),
        Err(StepSequencerError::InvalidSwing { .. })
    ));

    let valid_pattern = StepPattern::new(
        pattern_id,
        track_id,
        NonEmptyString::new("Valid").expect("name"),
        StepResolution::Steps16,
        StepDivision::Sixteenth,
        0.0,
    );
    history
        .apply(
            &mut project,
            &StepSequencerCommand::CreatePattern {
                pattern: valid_pattern.clone(),
            },
        )
        .expect("create valid");

    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::CreatePattern {
                pattern: valid_pattern,
            },
        ),
        Err(StepSequencerError::DuplicatePatternId(_))
    ));

    let bad_zero_lane = make_lane(1, "Zero", 36, 0, StepDivision::Sixteenth);
    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::AddLane {
                pattern_id,
                lane: Box::new(bad_zero_lane),
            },
        ),
        Err(StepSequencerError::InvalidStepCount { value: 0, .. })
    ));

    let bad_65_lane = make_lane(1, "Over", 36, 65, StepDivision::Sixteenth);
    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::AddLane {
                pattern_id,
                lane: Box::new(bad_65_lane),
            },
        ),
        Err(StepSequencerError::InvalidStepCount { value: 65, .. })
    ));

    let good_lane = make_lane(1, "Good", 36, 16, StepDivision::Sixteenth);
    history
        .apply(
            &mut project,
            &StepSequencerCommand::AddLane {
                pattern_id,
                lane: Box::new(good_lane.clone()),
            },
        )
        .expect("add good lane");

    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::AddLane {
                pattern_id,
                lane: Box::new(good_lane),
            },
        ),
        Err(StepSequencerError::DuplicateLaneId { .. })
    ));

    let bad_cells = [
        make_cell(100, f64::NAN, 1, RatchetVelocityCurve::Flat, 0, 0, 0.8),
        make_cell(100, -0.01, 1, RatchetVelocityCurve::Flat, 0, 0, 0.8),
        make_cell(100, 1.01, 1, RatchetVelocityCurve::Flat, 0, 0, 0.8),
        make_cell(100, 1.0, 0, RatchetVelocityCurve::Flat, 0, 0, 0.8),
        make_cell(100, 1.0, 9, RatchetVelocityCurve::Flat, 0, 0, 0.8),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 121, 0, 0.8),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, -121, 0, 0.8),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 0, -49, 0.8),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 0, 49, 0.8),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 0, 0, f64::NAN),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 0, 0, 0.04),
        make_cell(100, 1.0, 1, RatchetVelocityCurve::Flat, 0, 0, 2.01),
    ];
    for cell in bad_cells {
        assert!(
            history
                .apply(
                    &mut project,
                    &StepSequencerCommand::SetStepCell {
                        pattern_id,
                        lane_id,
                        step_index: 0,
                        cell,
                    },
                )
                .is_err()
        );
    }

    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::BatchSetStepCells {
                pattern_id,
                lane_id,
                updates: vec![
                    StepCellUpdate {
                        step_index: 0,
                        cell: StepCell::active_default(),
                    },
                    StepCellUpdate {
                        step_index: 16,
                        cell: StepCell::active_default(),
                    },
                ],
            },
        ),
        Err(StepSequencerError::StepIndexOutOfBounds { step_index: 16, .. })
    ));
    let state_after_failed_batch = load_project_step_sequencer(&project).expect("load");
    assert!(
        !state_after_failed_batch.patterns[&pattern_id]
            .lane(lane_id)
            .expect("lane")
            .steps[0]
            .active
    );

    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::BakePatternToMidiClip {
                pattern_id,
                start_tick: Tick::ZERO,
                target_bars: 0,
                seed: 1,
            },
        ),
        Err(StepSequencerError::InvalidTargetBars { value: 0 })
    ));

    let asset_id = project.id_allocator.allocate_audio_asset().expect("asset");
    let frozen_meta = FreezeAssetMeta {
        asset_id,
        sha256_hex: "0".repeat(64),
        sample_rate: 48_000,
        channels: 2,
        frame_count: 96_000,
        tail_frames: 0,
        source_revision: project.revision.get(),
    };
    project
        .tracks
        .get_mut(&track_id)
        .expect("track")
        .freeze_state = TrackFreezeState::Frozen(frozen_meta);

    let rev_before_frozen = project.revision;
    assert!(matches!(
        history.apply(
            &mut project,
            &StepSequencerCommand::SetStepCell {
                pattern_id,
                lane_id,
                step_index: 0,
                cell: StepCell::active_default(),
            },
        ),
        Err(StepSequencerError::TrackFrozenWriteProtected { .. })
    ));
    assert!(matches!(
        history.undo(&mut project),
        Err(StepSequencerError::TrackFrozenWriteProtected { .. })
    ));
    assert_eq!(project.revision, rev_before_frozen);
}

#[test]
fn mute_and_solo_lane_audibility() {
    let (_project, track_id) = build_test_project();
    let mut pattern = StepPattern::new(
        StepPatternId::new(9),
        track_id,
        NonEmptyString::new("Mute Solo").expect("name"),
        StepResolution::Steps16,
        StepDivision::Sixteenth,
        0.0,
    );
    let mut l1 = make_lane(1, "Kick", 36, 4, StepDivision::Sixteenth);
    l1.steps[0] = StepCell::active_default();
    l1.mute = true;

    let mut l2 = make_lane(2, "Snare", 38, 4, StepDivision::Sixteenth);
    l2.steps[0] = StepCell::active_default();

    let mut l3 = make_lane(3, "Hat", 42, 4, StepDivision::Sixteenth);
    l3.steps[0] = StepCell::active_default();
    l3.solo = true;

    pattern.lanes.push(l1);
    pattern.lanes.push(l2);
    pattern.lanes.push(l3);

    let mut alloc = IdAllocator::new();
    let clip = bake_pattern_to_midi_clip(&pattern, Tick::ZERO, 1, 1, &mut alloc).expect("bake");
    assert!(!clip.notes.is_empty());
    assert!(clip.notes.values().all(|n| n.pitch.get() == 42));
}
