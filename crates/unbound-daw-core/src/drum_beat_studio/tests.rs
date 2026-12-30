use crate::drum_beat_studio::{
    BASE_DRUM_MIDI_PITCH, BeatGrooveTemplate, BeatStepCell, ChokeGroup,
    DRUM_BEAT_STUDIO_EXTENSION_KEY, DrumBeatPattern, DrumBeatStudioError, DrumBeatStudioState,
    DrumPadSource, DrumPadSpec, EuclideanConfig, GrooveId, MuteGroup, PADS_PER_BANK, PadBankId,
    PadId, PadStepLane, PatternId, RatchetVelocityCurve, RoundRobinMode, SampleSlotRef,
    ScheduledDrumHit, StepDivision, TOTAL_PAD_COUNT, VelocitySampleLayer, apply_euclidean_to_lane,
    apply_groove_to_hit, bake_hits_to_midi_clip, compile_pattern_to_hits, extract_groove_from_hits,
    generate_euclidean_pattern, load_from_project, save_to_project, select_sample_slot,
};
use crate::id::AudioAssetId;
use crate::model::{MidiPitch, MidiVelocity, Project};
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase};

#[test]
fn pad_addressing_covers_all_64_pads_across_four_banks() {
    let state = DrumBeatStudioState::default();
    assert_eq!(state.pads.len(), usize::from(TOTAL_PAD_COUNT));
    assert_eq!(PadBankId::ALL.len(), 4);

    for (bank_idx, bank) in PadBankId::ALL.iter().copied().enumerate() {
        assert_eq!(PadBankId::from_index(bank_idx as u8), Some(bank));
        for slot in 0..PADS_PER_BANK {
            let pad_id = PadId::from_bank_slot(bank, slot);
            assert!(pad_id.is_ok());
            if let Ok(id) = pad_id {
                assert_eq!(id.bank(), bank);
                assert_eq!(id.slot_in_bank(), slot);
                assert_eq!(id.get(), (bank_idx as u8) * PADS_PER_BANK + slot);
                let pad = state.pads.get(&id);
                assert!(pad.is_some());
                if let Some(spec) = pad {
                    assert_eq!(spec.midi_pitch.get(), BASE_DRUM_MIDI_PITCH + id.get());
                }
            }
        }
    }

    assert_eq!(
        PadId::new(TOTAL_PAD_COUNT),
        Err(DrumBeatStudioError::InvalidPadId(TOTAL_PAD_COUNT))
    );
    assert_eq!(
        PadBankId::BankA.pad_id(PADS_PER_BANK),
        Err(DrumBeatStudioError::InvalidBankSlot(PADS_PER_BANK))
    );
    assert_eq!(
        ChokeGroup::new(17),
        Err(DrumBeatStudioError::InvalidChokeGroup(17))
    );
    assert_eq!(
        MuteGroup::new(17),
        Err(DrumBeatStudioError::InvalidMuteGroup(17))
    );
}

#[test]
fn bjorklund_euclidean_classic_rhythms_and_rotations() {
    assert_eq!(
        generate_euclidean_pattern(8, 3, 0),
        Ok(vec![true, false, false, true, false, false, true, false])
    );
    assert_eq!(
        generate_euclidean_pattern(8, 5, 0),
        Ok(vec![true, false, true, true, false, true, true, false])
    );
    assert_eq!(
        generate_euclidean_pattern(16, 5, 0),
        Ok(vec![
            true, false, false, true, false, false, true, false, false, true, false, false, true,
            false, false, false
        ])
    );
    assert_eq!(
        generate_euclidean_pattern(16, 7, 0),
        Ok(vec![
            true, false, false, true, false, true, false, true, false, false, true, false, true,
            false, true, false
        ])
    );

    assert_eq!(
        generate_euclidean_pattern(8, 3, 1),
        Ok(vec![false, true, false, false, true, false, false, true])
    );
    assert_eq!(
        generate_euclidean_pattern(8, 3, 2),
        Ok(vec![true, false, true, false, false, true, false, false])
    );

    assert_eq!(generate_euclidean_pattern(16, 0, 0), Ok(vec![false; 16]));
    assert_eq!(generate_euclidean_pattern(16, 16, 0), Ok(vec![true; 16]));

    let full_64 = generate_euclidean_pattern(64, 17, 5);
    assert!(full_64.is_ok());
    if let Ok(pat) = full_64 {
        assert_eq!(pat.len(), 64);
        assert_eq!(pat.iter().filter(|&&b| b).count(), 17);
    }

    assert_eq!(
        generate_euclidean_pattern(0, 0, 0),
        Err(DrumBeatStudioError::InvalidEuclideanSteps(0))
    );
    assert_eq!(
        generate_euclidean_pattern(65, 4, 0),
        Err(DrumBeatStudioError::InvalidEuclideanSteps(65))
    );
    assert_eq!(
        generate_euclidean_pattern(8, 9, 0),
        Err(DrumBeatStudioError::InvalidEuclideanPulses {
            steps: 8,
            pulses: 9
        })
    );
    assert_eq!(
        generate_euclidean_pattern(8, 3, 8),
        Err(DrumBeatStudioError::InvalidEuclideanRotation {
            steps: 8,
            rotation: 8
        })
    );
}

#[test]
fn velocity_layers_overlap_and_four_round_robin_modes_are_deterministic() {
    let mut pad = DrumPadSpec::default_for_pad(PadId(1));
    pad.source = DrumPadSource::SampleLayers;
    pad.gain_db_centi = -100;
    pad.velocity_layers = vec![
        VelocitySampleLayer {
            vel_min: 1,
            vel_max: 80,
            round_robin_slots: vec![
                SampleSlotRef::new("军鼓弱击 A", Some(AudioAssetId::new(1))),
                SampleSlotRef::new("军鼓弱击 B", Some(AudioAssetId::new(2))),
            ],
            gain_db_centi: -200,
        },
        VelocitySampleLayer {
            vel_min: 60,
            vel_max: 90,
            round_robin_slots: vec![SampleSlotRef::new("军鼓中击 A", Some(AudioAssetId::new(3)))],
            gain_db_centi: 50,
        },
    ];

    pad.round_robin_mode = RoundRobinMode::Off;
    let off_sel = select_sample_slot(&pad, 70, 5, 42);
    assert!(off_sel.is_some());
    if let Some(sel) = off_sel {
        assert_eq!(sel.layer_index, 1);
        assert_eq!(sel.rr_slot_index, 0);
        assert_eq!(sel.effective_gain_db_centi, -50);
    }

    pad.round_robin_mode = RoundRobinMode::Cycle;
    let cycle_seq: Vec<(u16, u16)> = (0..6)
        .filter_map(|c| select_sample_slot(&pad, 70, c, 42))
        .map(|s| (s.layer_index, s.rr_slot_index))
        .collect();
    assert_eq!(
        cycle_seq,
        vec![(0, 0), (0, 1), (1, 0), (0, 0), (0, 1), (1, 0)]
    );

    pad.round_robin_mode = RoundRobinMode::PingPong;
    let ping_pong_seq: Vec<(u16, u16)> = (0..7)
        .filter_map(|c| select_sample_slot(&pad, 70, c, 42))
        .map(|s| (s.layer_index, s.rr_slot_index))
        .collect();
    assert_eq!(
        ping_pong_seq,
        vec![(0, 0), (0, 1), (1, 0), (0, 1), (0, 0), (0, 1), (1, 0)]
    );

    pad.round_robin_mode = RoundRobinMode::DeterministicRandom;
    let rand_a: Vec<(u16, u16)> = (0..12)
        .filter_map(|c| select_sample_slot(&pad, 70, c, 0xABCD))
        .map(|s| (s.layer_index, s.rr_slot_index))
        .collect();
    let rand_b: Vec<(u16, u16)> = (0..12)
        .filter_map(|c| select_sample_slot(&pad, 70, c, 0xABCD))
        .map(|s| (s.layer_index, s.rr_slot_index))
        .collect();
    assert_eq!(rand_a, rand_b);
    assert!(select_sample_slot(&pad, 0, 0, 0).is_none());
    assert!(select_sample_slot(&pad, 120, 0, 0).is_none());
}

#[test]
fn sequencer_expands_probability_ratchet_micro_timing_and_bakes_midi() {
    let mut state = DrumBeatStudioState::default();
    let pattern_id = PatternId(1);
    let mut lane = PadStepLane::empty(16);
    assert!(
        apply_euclidean_to_lane(
            &mut lane,
            EuclideanConfig {
                steps: 16,
                pulses: 4,
                rotation: 0,
            },
            100,
        )
        .is_ok()
    );

    if let Some(cell) = lane.steps.first_mut() {
        cell.velocity = 120;
        cell.ratchet_count = 4;
        cell.ratchet_curve = RatchetVelocityCurve::RampUp;
        cell.micro_timing_ticks = 20;
    }
    if let Some(cell) = lane.steps.get_mut(4) {
        cell.probability_bp = 5_000;
    }
    if let Some(cell) = lane.steps.get_mut(8) {
        cell.probability_bp = 0;
    }

    if let Some(pat) = state.patterns.get_mut(&pattern_id) {
        pat.lanes.insert(PadId(0), lane);
    }

    let run_a = compile_pattern_to_hits(&state, pattern_id, 2);
    let run_b = compile_pattern_to_hits(&state, pattern_id, 2);
    assert!(run_a.is_ok());
    assert_eq!(run_a, run_b);

    if let Ok(hits) = run_a {
        let first_four: Vec<&ScheduledDrumHit> = hits.iter().take(4).collect();
        assert_eq!(first_four.len(), 4);
        assert_eq!(first_four[0].tick, Tick::new(20));
        assert_eq!(first_four[1].tick, Tick::new(80));
        assert_eq!(first_four[2].tick, Tick::new(140));
        assert_eq!(first_four[3].tick, Tick::new(200));
        assert!(first_four[0].velocity.get() < first_four[3].velocity.get());
        assert_eq!(first_four[3].velocity.get(), 120);

        let clip = bake_hits_to_midi_clip(&hits, "主鼓组节拍".to_string());
        assert_eq!(clip.notes.len(), hits.len());
        assert!(clip.validate().is_ok());
    }
}

#[test]
fn groove_extract_and_reapply_stays_within_one_tick() {
    let step_ticks = i64::try_from(StepDivision::Sixteenth.ticks_per_step()).unwrap_or(240);
    let expected_offsets: [i32; 8] = [0, 32, -12, 28, 4, 36, -8, 24];
    let expected_vels: [u8; 8] = [110, 82, 96, 80, 112, 84, 94, 78];

    let pitch = MidiPitch::new(36);
    let dur = TickDuration::new(120);
    assert!(pitch.is_ok());
    assert!(dur.is_ok());
    let (Ok(pitch), Ok(dur)) = (pitch, dur) else {
        return;
    };

    let mut source_hits = Vec::new();
    for bar in 0..2_u64 {
        for step in 0..8_usize {
            let base = (bar * 8 + step as u64) * (step_ticks as u64);
            let shifted = (i128::from(base) + i128::from(expected_offsets[step])).max(0) as u64;
            let vel = MidiVelocity::new(expected_vels[step]);
            assert!(vel.is_ok());
            let Ok(vel) = vel else {
                return;
            };
            source_hits.push(ScheduledDrumHit {
                tick: Tick::new(shifted),
                pad_id: PadId(0),
                midi_pitch: pitch,
                velocity: vel,
                duration_ticks: dur,
                choke_group: ChokeGroup::NONE,
                layer_index: 0,
                rr_slot_index: 0,
            });
        }
    }

    let extracted =
        extract_groove_from_hits("实录律动模板".to_string(), &source_hits, 8, step_ticks);
    assert!(extracted.is_ok());
    if let Ok(groove) = extracted {
        assert_eq!(groove.grid_steps, 8);
        for (step, &expected_offset) in expected_offsets.iter().enumerate() {
            let base_tick = Tick::new((step as u64) * (step_ticks as u64) + PPQ);
            let expected_tick =
                (i128::from(base_tick.get()) + i128::from(expected_offset)).max(0) as u64;
            let (applied_tick, _applied_vel) = apply_groove_to_hit(base_tick, 100, step, &groove);
            let diff = applied_tick.get().abs_diff(expected_tick);
            assert!(diff <= 1);
        }
    }
}

#[test]
fn project_extra_fields_json_roundtrip_is_lossless() {
    let project_name = NonEmptyString::new("鼓机测试工程");
    assert!(project_name.is_ok());
    let Ok(project_name) = project_name else {
        return;
    };
    let bpm = BpmMilli::new(120_000);
    let ts = TimeSignature::new(4, BeatUnit::Quarter);
    assert!(bpm.is_ok());
    assert!(ts.is_ok());
    let (Ok(bpm), Ok(ts)) = (bpm, ts) else {
        return;
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, ts));

    let default_loaded = load_from_project(&project);
    assert!(default_loaded.is_ok());

    let mut state = DrumBeatStudioState {
        active_bank: PadBankId::BankC,
        global_swing_bp: 1_250,
        active_groove_id: Some(GrooveId(1)),
        ..DrumBeatStudioState::default()
    };

    let pattern_32 = DrumBeatPattern::new(
        PatternId(2),
        "三十二步副歌鼓型",
        32,
        StepDivision::Sixteenth,
        0x1234_5678,
    );
    assert!(pattern_32.is_ok());
    if let Ok(mut pat) = pattern_32 {
        let mut lane = PadStepLane::empty(32);
        if let Some(cell) = lane.steps.first_mut() {
            *cell = BeatStepCell::active_with_velocity(118);
        }
        pat.lanes.insert(PadId(35), lane);
        state.patterns.insert(PatternId(2), pat);
        state.active_pattern_id = PatternId(2);
    }

    state.groove_library.insert(
        GrooveId(2),
        BeatGrooveTemplate {
            id: GrooveId(2),
            name: "紧凑八分律动".to_string(),
            grid_steps: 4,
            timing_offsets_ticks: vec![0, 15, -5, 18],
            velocity_scales_bp: vec![10_500, 9_000, 9_800, 8_700],
            timing_amount_bp: 8_000,
            velocity_amount_bp: 6_000,
        },
    );

    assert!(save_to_project(&mut project, &state).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(DRUM_BEAT_STUDIO_EXTENSION_KEY)
    );

    let reloaded = load_from_project(&project);
    assert_eq!(reloaded, Ok(state));
}
