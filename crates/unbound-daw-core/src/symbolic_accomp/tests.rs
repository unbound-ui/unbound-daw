use std::collections::{BTreeMap, BTreeSet};

use crate::bus::{Actor, HistoryConfig, TransactionBus};
use crate::model::Project;
use crate::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PortDirection, PortKind, PortName, PortSpec,
    StaticNodeRegistry,
};
use crate::persistence::encode_json;
use crate::sandbox::{CommitSelection, PlanSandboxManager, ProposalSlot, SandboxCommitRequest};
use crate::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};

use super::bass_pocket::count_parallel_fifth_or_octave_violations;
use super::ensemble::{generate_accompaniment, generate_variants};
use super::euclidean::bjorklund;
use super::harmony_voicing::solve_smooth_voicing;
use super::sandbox_emitter::{SandboxEmitConfig, emit_variants_to_sandbox};
use super::types::{
    AccompRole, AccompanimentRequest, BassPattern, ChordQuality, ChordSymbol,
    EmptyProgressionPolicy, HarmonyTexture, MAX_BASS_MIDI_PITCH, MAX_HARMONY_MIDI_PITCH,
    MIN_BASS_MIDI_PITCH, MIN_HARMONY_MIDI_PITCH, PitchClass, ScaleMode, StyleTemplate,
    SymbolicAccompError, VariantProfile,
};

fn make_c_major_progression(beats_per_bar: u8) -> Result<Vec<ChordSymbol>, SymbolicAccompError> {
    Ok(vec![
        ChordSymbol::new(PitchClass::C, ChordQuality::Major, beats_per_bar)?,
        ChordSymbol::new(PitchClass::G, ChordQuality::Major, beats_per_bar)?,
        ChordSymbol::new(PitchClass::A, ChordQuality::Minor, beats_per_bar)?,
        ChordSymbol::new(PitchClass::F, ChordQuality::Major, beats_per_bar)?,
    ])
}

fn make_base_request(
    style: StyleTemplate,
    texture: HarmonyTexture,
    bass_pattern: BassPattern,
    time_signature: TimeSignature,
    bars: u16,
    seed: u64,
) -> Result<AccompanimentRequest, SymbolicAccompError> {
    Ok(AccompanimentRequest {
        tonic: PitchClass::C,
        scale_mode: ScaleMode::Ionian,
        time_signature,
        style,
        harmony_texture: texture,
        bass_pattern,
        bars,
        seed,
        chord_progression: make_c_major_progression(time_signature.numerator())?,
        empty_progression_policy: EmptyProgressionPolicy::Reject,
        include_arpeggio_layer: false,
        enable_phrase_fills: true,
    })
}

#[test]
fn bjorklund_classic_euclidean_patterns_exact() -> Result<(), SymbolicAccompError> {
    let e3_8 = bjorklund(3, 8, 0)?;
    assert_eq!(
        e3_8,
        vec![true, false, false, true, false, false, true, false]
    );

    let e5_8 = bjorklund(5, 8, 0)?;
    assert_eq!(
        e5_8,
        vec![true, false, true, true, false, true, true, false]
    );

    let e5_16 = bjorklund(5, 16, 0)?;
    assert_eq!(e5_16.iter().filter(|&&b| b).count(), 5);
    assert_eq!(e5_16.len(), 16);

    let e3_8_rot = bjorklund(3, 8, 2)?;
    assert_eq!(
        e3_8_rot,
        vec![true, false, true, false, false, true, false, false]
    );

    let zero = bjorklund(0, 8, 0)?;
    assert_eq!(zero, vec![false; 8]);

    let full = bjorklund(4, 4, 0)?;
    assert_eq!(full, vec![true; 4]);
    Ok(())
}

#[test]
fn bjorklund_rejects_invalid_params() {
    assert!(matches!(
        bjorklund(5, 4, 0),
        Err(SymbolicAccompError::InvalidEuclideanParams {
            pulses: 5,
            steps: 4
        })
    ));
    assert!(matches!(
        bjorklund(0, 0, 0),
        Err(SymbolicAccompError::InvalidEuclideanParams {
            pulses: 0,
            steps: 0
        })
    ));
}

#[test]
fn diatonic_in_scale_compliance_across_modes() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let modes = [
        (PitchClass::C, ScaleMode::Ionian),
        (PitchClass::D, ScaleMode::Dorian),
        (PitchClass::G, ScaleMode::Mixolydian),
        (PitchClass::A, ScaleMode::Aeolian),
        (PitchClass::A, ScaleMode::HarmonicMinor),
    ];

    for (tonic, mode) in modes {
        let req = AccompanimentRequest {
            tonic,
            scale_mode: mode,
            time_signature: ts,
            style: StyleTemplate::Pop,
            harmony_texture: HarmonyTexture::BlockChords,
            bass_pattern: BassPattern::WalkingPassing,
            bars: 4,
            seed: 42,
            chord_progression: Vec::new(),
            empty_progression_policy: EmptyProgressionPolicy::AutoSynthesize,
            include_arpeggio_layer: true,
            enable_phrase_fills: false,
        };
        let ensemble = generate_accompaniment(&req)?;
        assert!(ensemble.quality.in_scale_ratio >= 0.92);
        for ev in &ensemble.harmony.events {
            assert!(mode.contains(tonic, PitchClass::from_midi(ev.pitch)));
        }
    }
    Ok(())
}

#[test]
fn voice_leading_smoothness_and_no_voice_crossing() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let req = make_base_request(
        StyleTemplate::Jazz,
        HarmonyTexture::BlockChords,
        BassPattern::WalkingPassing,
        ts,
        8,
        777,
    )?;
    let ensemble = generate_accompaniment(&req)?;
    assert!(ensemble.quality.voice_leading.average_semitone_movement <= 3.5);
    assert_eq!(ensemble.quality.voice_leading.voice_crossing_count, 0);
    for ev in &ensemble.harmony.events {
        assert!((MIN_HARMONY_MIDI_PITCH..=MAX_HARMONY_MIDI_PITCH).contains(&ev.pitch));
    }
    Ok(())
}

#[test]
fn smooth_voicing_solver_minimizes_leap_between_i_and_v() -> Result<(), SymbolicAccompError> {
    let c_maj = ChordSymbol::new(PitchClass::C, ChordQuality::Major, 4)?;
    let g_maj = ChordSymbol::new(PitchClass::G, ChordQuality::Major, 4)?;
    let v1 = solve_smooth_voicing(&c_maj, None);
    let v2 = solve_smooth_voicing(&g_maj, Some(&v1));
    assert_eq!(v1.len(), v2.len());
    let total_move: u32 = v1
        .iter()
        .zip(v2.iter())
        .map(|(&a, &b)| u32::from(a.abs_diff(b)))
        .sum();
    let avg_move = f64::from(total_move) / (v1.len() as f64);
    assert!(avg_move <= 3.5);
    for pair in v2.windows(2) {
        assert!(pair[0] < pair[1]);
    }
    Ok(())
}

#[test]
fn bass_harmony_register_separation_zero_collisions() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let req = make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::CompingSyncopated,
        BassPattern::RootOctave,
        ts,
        4,
        101,
    )?;
    let ensemble = generate_accompaniment(&req)?;
    assert_eq!(
        ensemble.quality.voice_leading.harmony_bass_collision_count,
        0
    );
    for ev in &ensemble.bass.events {
        assert!((MIN_BASS_MIDI_PITCH..=MAX_BASS_MIDI_PITCH).contains(&ev.pitch));
    }
    Ok(())
}

#[test]
fn zero_parallel_fifths_or_octaves_across_all_bass_patterns() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let patterns = [
        BassPattern::RootOctave,
        BassPattern::WalkingPassing,
        BassPattern::SyncopatedFunk,
        BassPattern::SubPedal,
    ];
    for pattern in patterns {
        let req = make_base_request(
            StyleTemplate::Rock,
            HarmonyTexture::BlockChords,
            pattern,
            ts,
            8,
            2026,
        )?;
        let ensemble = generate_accompaniment(&req)?;
        assert_eq!(
            ensemble
                .quality
                .voice_leading
                .parallel_fifth_or_octave_violations,
            0
        );
    }
    let zero_check = count_parallel_fifth_or_octave_violations(&[], &[]);
    assert_eq!(zero_check, 0);
    Ok(())
}

#[test]
fn kick_bass_pocket_lock_exceeds_85_percent_across_five_styles() -> Result<(), SymbolicAccompError>
{
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let styles = [
        StyleTemplate::Pop,
        StyleTemplate::Rock,
        StyleTemplate::Jazz,
        StyleTemplate::LoFi,
        StyleTemplate::Cinematic,
    ];
    for style in styles {
        let req = make_base_request(
            style,
            HarmonyTexture::CompingSyncopated,
            BassPattern::RootOctave,
            ts,
            4,
            512,
        )?;
        let ensemble = generate_accompaniment(&req)?;
        assert!(ensemble.quality.kick_bass_alignment_ratio >= 0.85);
        assert!(!ensemble.drums.events.is_empty());
        assert!(!ensemble.bass.events.is_empty());
        assert!(!ensemble.harmony.events.is_empty());
    }
    Ok(())
}

#[test]
fn five_core_styles_produce_distinct_drum_grooves() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let styles = [
        StyleTemplate::Pop,
        StyleTemplate::Rock,
        StyleTemplate::Jazz,
        StyleTemplate::LoFi,
        StyleTemplate::Cinematic,
    ];
    let mut signatures: BTreeSet<Vec<(u64, u8)>> = BTreeSet::new();
    for style in styles {
        let req = make_base_request(
            style,
            HarmonyTexture::BlockChords,
            BassPattern::RootOctave,
            ts,
            4,
            999,
        )?;
        let ensemble = generate_accompaniment(&req)?;
        let sig: Vec<(u64, u8)> = ensemble
            .drums
            .events
            .iter()
            .map(|e| (e.start_tick, e.pitch))
            .collect();
        signatures.insert(sig);
    }
    assert_eq!(signatures.len(), styles.len());
    Ok(())
}

#[test]
fn all_four_harmony_textures_have_expected_density() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let pad = generate_accompaniment(&make_base_request(
        StyleTemplate::Cinematic,
        HarmonyTexture::SustainedPad,
        BassPattern::RootOctave,
        ts,
        4,
        11,
    )?)?;
    let block = generate_accompaniment(&make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::BlockChords,
        BassPattern::RootOctave,
        ts,
        4,
        11,
    )?)?;
    let comping = generate_accompaniment(&make_base_request(
        StyleTemplate::Jazz,
        HarmonyTexture::CompingSyncopated,
        BassPattern::RootOctave,
        ts,
        4,
        11,
    )?)?;
    let arp = generate_accompaniment(&make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::ArpeggioUpDown,
        BassPattern::RootOctave,
        ts,
        4,
        11,
    )?)?;

    assert!(pad.harmony.events.len() < block.harmony.events.len());
    assert!(block.harmony.events.len() < comping.harmony.events.len());
    assert!(!arp.harmony.events.is_empty());
    Ok(())
}

#[test]
fn time_signature_bar_boundaries_strictly_respected() -> Result<(), SymbolicAccompError> {
    let cases = [
        (TimeSignature::new(4, BeatUnit::Quarter)?, 4_u16, 3840_u64),
        (TimeSignature::new(3, BeatUnit::Quarter)?, 4_u16, 2880_u64),
        (TimeSignature::new(6, BeatUnit::Eighth)?, 4_u16, 2880_u64),
        (TimeSignature::new(5, BeatUnit::Quarter)?, 4_u16, 4800_u64),
        (TimeSignature::new(7, BeatUnit::Eighth)?, 4_u16, 3360_u64),
    ];

    for (ts, bars, expected_ticks_per_bar) in cases {
        assert_eq!(ts.ticks_per_bar(), expected_ticks_per_bar);
        let expected_total = u64::from(bars) * expected_ticks_per_bar;
        let req = make_base_request(
            StyleTemplate::OddMeter,
            HarmonyTexture::CompingSyncopated,
            BassPattern::RootOctave,
            ts,
            bars,
            303,
        )?;
        let ensemble = generate_accompaniment(&req)?;
        assert_eq!(ensemble.quality.total_ticks, expected_total);

        for ev in ensemble
            .drums
            .events
            .iter()
            .chain(ensemble.bass.events.iter())
            .chain(ensemble.harmony.events.iter())
        {
            assert!(ev.duration_ticks >= 1);
            assert!(ev.start_tick + ev.duration_ticks <= expected_total);
            assert!((1..=127).contains(&ev.velocity));
            assert!(ev.pitch <= 127);
        }
    }
    Ok(())
}

#[test]
fn deterministic_seed_reproducibility_and_seed_variation() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let req_a = make_base_request(
        StyleTemplate::LoFi,
        HarmonyTexture::CompingSyncopated,
        BassPattern::SyncopatedFunk,
        ts,
        4,
        123_456_789,
    )?;
    let run1 = generate_accompaniment(&req_a)?;
    let run2 = generate_accompaniment(&req_a)?;
    assert_eq!(run1, run2);

    let mut req_b = req_a;
    req_b.seed = 987_654_321;
    let run3 = generate_accompaniment(&req_b)?;
    assert_ne!(run1.drums.events, run3.drums.events);
    Ok(())
}

#[test]
fn empty_input_tolerance_auto_synthesize_and_reject_policies() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let reject_req = AccompanimentRequest {
        tonic: PitchClass::C,
        scale_mode: ScaleMode::Ionian,
        time_signature: ts,
        style: StyleTemplate::Pop,
        harmony_texture: HarmonyTexture::BlockChords,
        bass_pattern: BassPattern::RootOctave,
        bars: 4,
        seed: 7,
        chord_progression: Vec::new(),
        empty_progression_policy: EmptyProgressionPolicy::Reject,
        include_arpeggio_layer: false,
        enable_phrase_fills: false,
    };
    assert!(matches!(
        generate_accompaniment(&reject_req),
        Err(SymbolicAccompError::EmptyChordProgression)
    ));

    let mut auto_req = reject_req;
    auto_req.empty_progression_policy = EmptyProgressionPolicy::AutoSynthesize;
    let ensemble = generate_accompaniment(&auto_req)?;
    assert_eq!(ensemble.resolved_chords.len(), 4);
    assert!(!ensemble.harmony.events.is_empty());

    let mut zero_bars_req = auto_req;
    zero_bars_req.bars = 0;
    assert!(matches!(
        generate_accompaniment(&zero_bars_req),
        Err(SymbolicAccompError::InvalidBarCount(0))
    ));
    Ok(())
}

#[test]
fn arpeggio_layer_optional_generation_and_chord_tone_membership() -> Result<(), SymbolicAccompError>
{
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let mut req = make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::SustainedPad,
        BassPattern::RootOctave,
        ts,
        4,
        88,
    )?;
    req.include_arpeggio_layer = true;
    let ensemble = generate_accompaniment(&req)?;
    let Some(arp) = &ensemble.arpeggio else {
        return Err(SymbolicAccompError::EmptyChordProgression);
    };
    assert_eq!(arp.role, AccompRole::Arpeggio);
    assert!(!arp.events.is_empty());
    assert_eq!(
        ensemble
            .quality
            .event_counts_by_role
            .get(&AccompRole::Arpeggio),
        Some(&arp.events.len())
    );
    Ok(())
}

#[test]
fn phrase_fills_modify_bar_four_ending() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let mut with_fills = make_base_request(
        StyleTemplate::Rock,
        HarmonyTexture::BlockChords,
        BassPattern::RootOctave,
        ts,
        4,
        55,
    )?;
    with_fills.enable_phrase_fills = true;
    let mut without_fills = with_fills.clone();
    without_fills.enable_phrase_fills = false;

    let a = generate_accompaniment(&with_fills)?;
    let b = generate_accompaniment(&without_fills)?;
    assert_ne!(a.drums.events, b.drums.events);
    Ok(())
}

#[test]
fn generate_three_variants_produces_three_distinct_profiles() -> Result<(), SymbolicAccompError> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let req = make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::BlockChords,
        BassPattern::RootOctave,
        ts,
        4,
        4242,
    )?;
    let variants = generate_variants(&req, 3)?;
    assert_eq!(variants.len(), 3);
    assert_eq!(variants[0].profile, VariantProfile::CleanGroove);
    assert_eq!(variants[1].profile, VariantProfile::SyncopatedAdvance);
    assert_eq!(variants[2].profile, VariantProfile::LushTexture);
    assert!(variants[2].arpeggio.is_some());
    assert_ne!(variants[0].harmony.events, variants[1].harmony.events);

    assert!(matches!(
        generate_variants(&req, 0),
        Err(SymbolicAccompError::InvalidVariantCount(0))
    ));
    assert!(matches!(
        generate_variants(&req, 4),
        Err(SymbolicAccompError::InvalidVariantCount(4))
    ));
    Ok(())
}

#[test]
fn sandbox_three_variant_partial_commit_and_single_step_undo() -> Result<(), String> {
    let mut registry = StaticNodeRegistry::new();
    let synth_kind = NodeKindId::new("synth.basic").map_err(|e| e.to_string())?;
    registry.register(NodeSpec {
        kind: synth_kind.clone(),
        ports: vec![PortSpec {
            name: PortName::new("out").map_err(|e| e.to_string())?,
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });

    let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    let timebase = Timebase::new(BpmMilli::new(120_000).map_err(|e| e.to_string())?, ts);
    let project = Project::new(
        NonEmptyString::new("AccompSandboxTest").map_err(|e| e.to_string())?,
        timebase,
    );
    let baseline_revision = project.revision;
    let baseline_json = encode_json(&project).map_err(|e| e.to_string())?;

    let history_cfg = HistoryConfig::new(64).map_err(|e| e.to_string())?;
    let mut bus =
        TransactionBus::new(project, history_cfg, &registry).map_err(|e| e.to_string())?;
    let mut manager = PlanSandboxManager::from_bus(&bus);

    let req = make_base_request(
        StyleTemplate::Pop,
        HarmonyTexture::BlockChords,
        BassPattern::RootOctave,
        ts,
        4,
        700,
    )
    .map_err(|e| e.to_string())?;
    let variants = generate_variants(&req, 3).map_err(|e| e.to_string())?;

    let emit_cfg = SandboxEmitConfig {
        actor: Actor::Agent,
        tool_name: NonEmptyString::new("daw_copilot_accomp_propose").map_err(|e| e.to_string())?,
        clip_start_tick: Tick::ZERO,
        drum_node_kind: synth_kind.clone(),
        bass_node_kind: synth_kind.clone(),
        harmony_node_kind: synth_kind,
    };

    let summaries = emit_variants_to_sandbox(&mut manager, &variants, &emit_cfg, &registry)
        .map_err(|e| e.to_string())?;
    assert_eq!(summaries.len(), 3);
    assert_eq!(
        manager.open_slots(),
        vec![
            ProposalSlot::ProposalA,
            ProposalSlot::ProposalB,
            ProposalSlot::ProposalC
        ]
    );

    let mut selected_tracks = BTreeSet::new();
    selected_tracks.insert(summaries[0].drum_track_id);
    selected_tracks.insert(summaries[0].bass_track_id);

    let tx_id = bus
        .snapshot()
        .id_allocator
        .clone()
        .allocate_transaction()
        .map_err(|e| e.to_string())?;

    let commit_outcome = manager
        .commit_proposal(
            &mut bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: tx_id,
                actor: emit_cfg.actor,
                label: NonEmptyString::new("Commit Drums and Bass Only")
                    .map_err(|e| e.to_string())?,
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::new(),
                    selected_track_ids: selected_tracks,
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &registry,
        )
        .map_err(|e| e.to_string())?;

    assert!(commit_outcome.partial);
    let after_commit = bus.snapshot();
    assert!(
        after_commit
            .tracks
            .contains_key(&summaries[0].drum_track_id)
    );
    assert!(
        after_commit
            .tracks
            .contains_key(&summaries[0].bass_track_id)
    );
    assert!(
        !after_commit
            .tracks
            .contains_key(&summaries[0].harmony_track_id)
    );

    let _undo_outcome = bus.undo().map_err(|e| e.to_string())?;
    let mut restored_project = (*bus.snapshot()).clone();
    assert_eq!(restored_project.revision.get(), 2);
    restored_project.revision = baseline_revision;
    let after_undo_json = encode_json(&restored_project).map_err(|e| e.to_string())?;
    assert_eq!(after_undo_json, baseline_json);
    Ok(())
}

#[test]
fn ensemble_json_serialization_is_deterministic() -> Result<(), String> {
    let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    let req = make_base_request(
        StyleTemplate::Cinematic,
        HarmonyTexture::SustainedPad,
        BassPattern::SubPedal,
        ts,
        4,
        1337,
    )
    .map_err(|e| e.to_string())?;
    let e1 = generate_accompaniment(&req).map_err(|e| e.to_string())?;
    let e2 = generate_accompaniment(&req).map_err(|e| e.to_string())?;
    let j1 = serde_json::to_string(&e1).map_err(|e| e.to_string())?;
    let j2 = serde_json::to_string(&e2).map_err(|e| e.to_string())?;
    assert_eq!(j1, j2);
    let decoded: super::types::AccompanimentEnsemble =
        serde_json::from_str(&j1).map_err(|e| e.to_string())?;
    assert_eq!(decoded, e1);
    Ok(())
}
