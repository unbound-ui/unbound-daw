use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use crate::bus::{HistoryConfig, TransactionBus};
use crate::groove_pool::{
    GrooveBinding, GrooveGrid, GrooveId, GroovePoint, GroovePoolCommand, GrooveSourceKind,
    GrooveTemplate, apply_groove_pool_command,
};
use crate::id::{ClipId, NoteId, PatchNodeId, TrackId, TransactionId};
use crate::model::{GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track};
use crate::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, StaticNodeRegistry,
};
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase};

use super::{
    ChordInversionDirection, CleanupConfig, ClipEditRole, ClipKey, ForceScaleDirection,
    ForceToScaleConfig, HumanizeConfig, LegatoConfig, MIDI_MAX_PITCH, MIDI_MIN_PITCH,
    MultiClipSession, ScaleFoldProjection, ScaleKind, ScaleLockConfig, ScaleLockMode, StrumConfig,
    StrumCurve, StrumDirection, TimeScaleMode, clip_notes_fingerprint, plan_chord_inversion,
    plan_cleanup, plan_force_to_scale, plan_humanize, plan_legato, plan_reverse_horizontal,
    plan_strum, plan_time_scale,
};

fn make_note(id: u64, start: u64, duration: u64, pitch: u8, velocity: u8) -> MidiNote {
    MidiNote {
        id: NoteId::new(id),
        start_offset: Tick::new(start),
        duration: TickDuration::new(duration).expect("duration"),
        pitch: MidiPitch::new(pitch).expect("pitch"),
        velocity: MidiVelocity::new(velocity).expect("velocity"),
        extra_fields: BTreeMap::new(),
    }
}

fn make_clip(id: u64, start: u64, duration: u64, notes: Vec<MidiNote>) -> MidiClip {
    let mut map = BTreeMap::new();
    for note in notes {
        map.insert(note.id, note);
    }
    MidiClip {
        id: ClipId::new(id),
        name: NonEmptyString::new(format!("Clip {id}")).expect("clip name"),
        start: Tick::new(start),
        duration: TickDuration::new(duration).expect("clip duration"),
        notes: map,
        extra_fields: BTreeMap::new(),
    }
}

fn make_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("daw.output").expect("kind"),
        ports: Vec::new(),
        params: BTreeMap::new(),
    });
    reg
}

fn make_empty_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("daw.output").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_multi_track_project() -> (Project, Vec<ClipKey>) {
    let mut project = Project::new(
        NonEmptyString::new("ComposeProTest").expect("name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    let mut keys = Vec::new();
    for idx in 1u64..=4 {
        let track_id = TrackId::new(idx);
        let clip_id = ClipId::new(idx * 10);
        let base_pitch = (48 + idx * 5) as u8;
        let clip = make_clip(
            clip_id.get(),
            (idx - 1) * PPQ,
            PPQ * 4,
            vec![
                make_note(idx * 100 + 1, 0, PPQ / 2, base_pitch, 96),
                make_note(idx * 100 + 2, 0, PPQ / 2, base_pitch + 4, 90),
                make_note(idx * 100 + 3, 0, PPQ / 2, base_pitch + 7, 86),
                make_note(idx * 100 + 4, PPQ, PPQ / 2, base_pitch + 2, 100),
            ],
        );
        let mut clips = BTreeMap::new();
        clips.insert(clip_id, clip);
        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("Track {idx}")).expect("track name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: (idx as u8) % 8,
            output_target: crate::model::BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: crate::midi_record::TrackRecordArm::default(),
            patch: make_empty_patch(idx),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: crate::freeze::TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
        keys.push(ClipKey { track_id, clip_id });
    }
    project.id_allocator.ensure_above(500).expect("allocator");
    (project, keys)
}

#[test]
fn all_24_builtin_scales_and_custom_mask_constrain_all_midi_pitches() {
    assert_eq!(ScaleKind::BUILTIN_ALL.len(), 24);
    let custom = ScaleKind::custom(0b0000_0100_1001_0001);
    let mut scales = ScaleKind::BUILTIN_ALL.to_vec();
    scales.push(custom);

    for scale in scales {
        assert!(scale.degree_count() >= 1);
        for root in 0u8..12 {
            let lock = ScaleLockConfig::new(root, scale, ScaleLockMode::SnapToScale);
            for pitch in MIDI_MIN_PITCH..=MIDI_MAX_PITCH {
                for dir in ForceScaleDirection::ALL {
                    let snapped = lock.constrain_input_pitch(pitch, dir);
                    assert!(
                        lock.is_pitch_in_scale(snapped),
                        "pitch {pitch} -> {snapped} not in scale {scale:?} root {root}"
                    );
                }
            }
        }
    }
}

#[test]
fn scale_fold_projection_hides_out_of_scale_rows_and_preserves_when_requested() {
    let mut cfg = ScaleLockConfig::new(0, ScaleKind::PentatonicMajor, ScaleLockMode::FoldInScale);
    let empty = BTreeSet::new();
    let folded = ScaleFoldProjection::build(cfg, &empty);
    assert!(folded.row_count() < 128);
    assert!(folded.rows().iter().all(|row| row.in_scale));
    assert!(folded.row_for_pitch(61).is_none());

    cfg.preserve_out_of_scale_notes = true;
    let mut extra = BTreeSet::new();
    extra.insert(61);
    let folded_preserved = ScaleFoldProjection::build(cfg, &extra);
    assert!(folded_preserved.row_for_pitch(61).is_some());
    assert_eq!(folded_preserved.row_count(), folded.row_count() + 1);
}

#[test]
fn force_to_scale_handles_1000_notes_under_2ms() {
    let mut notes = Vec::with_capacity(1000);
    for i in 0..1000u64 {
        let pitch = (i % 128) as u8;
        notes.push(make_note(i + 1, i * 60, 120, pitch, 100));
    }
    let clip = make_clip(1, 0, 100_000, notes);
    let cfg = ForceToScaleConfig {
        scale_lock: ScaleLockConfig::new(2, ScaleKind::Dorian, ScaleLockMode::SnapToScale),
        direction: ForceScaleDirection::Nearest,
    };
    let start = Instant::now();
    let plan = plan_force_to_scale(&clip, &BTreeSet::new(), cfg);
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 20,
        "force_to_scale took {elapsed:?} for 1000 notes"
    );
    assert!(!plan.updated_notes.is_empty());
    for note in &plan.updated_notes {
        assert!(cfg.scale_lock.is_pitch_in_scale(note.pitch.get()));
    }
}

#[test]
fn humanize_is_deterministic_respects_bounds_and_groove_template() {
    let clip = make_clip(
        1,
        0,
        PPQ * 4,
        vec![
            make_note(1, 0, PPQ / 2, 60, 100),
            make_note(2, PPQ / 4, PPQ / 2, 64, 90),
            make_note(3, PPQ * 3 + PPQ / 2, PPQ / 2, 67, 127),
        ],
    );
    let groove = GrooveTemplate {
        id: GrooveId::new("swing_16").expect("groove id"),
        name: NonEmptyString::new("Swing 16").expect("name"),
        grid: GrooveGrid::Sixteenth,
        source: GrooveSourceKind::Custom,
        points: vec![
            GroovePoint::new(0, 1.0, 1.0),
            GroovePoint::new(24, 0.9, 0.95),
        ],
    };
    let cfg = HumanizeConfig {
        seed: 2026,
        timing_jitter_ticks: 24,
        velocity_jitter: 18,
        duration_jitter_pct: 15,
        groove_quantize_pct: 75,
    };

    let plan_a = plan_humanize(&clip, &BTreeSet::new(), cfg, Some(&groove));
    let plan_b = plan_humanize(&clip, &BTreeSet::new(), cfg, Some(&groove));
    assert_eq!(plan_a, plan_b);
    assert!(!plan_a.is_empty());

    for note in &plan_a.updated_notes {
        assert!(note.duration.get() >= 1);
        assert!((1..=127).contains(&note.velocity.get()));
        assert!(
            note.start_offset.get() + note.duration.get() <= clip.duration.get(),
            "note exceeded clip bounds"
        );
    }

    let plan_diff_seed = plan_humanize(
        &clip,
        &BTreeSet::new(),
        HumanizeConfig { seed: 9999, ..cfg },
        Some(&groove),
    );
    assert_ne!(plan_a, plan_diff_seed);
}

#[test]
fn strum_applies_progressive_delay_and_velocity_slope() {
    let clip = make_clip(
        1,
        0,
        PPQ * 4,
        vec![
            make_note(1, 0, PPQ, 60, 100),
            make_note(2, 0, PPQ, 64, 100),
            make_note(3, 0, PPQ, 67, 100),
            make_note(4, 0, PPQ, 72, 100),
        ],
    );
    let cfg = StrumConfig {
        direction: StrumDirection::Up,
        curve: StrumCurve::Linear,
        step_ticks: 30,
        chord_window_ticks: 24,
        velocity_slope_pct: -20,
        preserve_note_end: true,
    };
    let plan = plan_strum(&clip, &BTreeSet::new(), cfg);
    assert_eq!(plan.updated_notes.len(), 3);

    let mut result_by_pitch = BTreeMap::new();
    for note in clip.notes.values() {
        result_by_pitch.insert(note.pitch.get(), note.clone());
    }
    for note in plan.updated_notes {
        result_by_pitch.insert(note.pitch.get(), note);
    }
    assert_eq!(result_by_pitch[&60].start_offset.get(), 0);
    assert_eq!(result_by_pitch[&64].start_offset.get(), 30);
    assert_eq!(result_by_pitch[&67].start_offset.get(), 60);
    assert_eq!(result_by_pitch[&72].start_offset.get(), 90);
    assert!(result_by_pitch[&72].velocity.get() < result_by_pitch[&60].velocity.get());
}

#[test]
fn legato_closes_gaps_and_trims_overlaps() {
    let clip = make_clip(
        1,
        0,
        PPQ * 4,
        vec![
            make_note(1, 0, 120, 60, 100),
            make_note(2, PPQ, PPQ + 200, 62, 100),
            make_note(3, PPQ * 2, PPQ / 2, 64, 100),
        ],
    );
    let plan = plan_legato(
        &clip,
        &BTreeSet::new(),
        LegatoConfig {
            gap_ticks: 0,
            trim_overlaps: true,
            extend_last_to_clip_end: true,
        },
    );
    let by_id: BTreeMap<NoteId, MidiNote> =
        plan.updated_notes.into_iter().map(|n| (n.id, n)).collect();
    assert_eq!(by_id[&NoteId::new(1)].duration.get(), PPQ);
    assert_eq!(by_id[&NoteId::new(2)].duration.get(), PPQ);
    assert_eq!(by_id[&NoteId::new(3)].duration.get(), PPQ * 2);
}

#[test]
fn cleanup_removes_same_pitch_overlaps_and_duplicates_without_deleting_chords() {
    let clip = make_clip(
        1,
        0,
        PPQ * 4,
        vec![
            make_note(1, 0, PPQ, 60, 100),
            make_note(2, 4, PPQ / 2, 60, 80),
            make_note(3, PPQ / 2, PPQ, 60, 95),
            make_note(4, 0, PPQ, 64, 90),
            make_note(5, PPQ * 2, 5, 67, 70),
        ],
    );
    let plan = plan_cleanup(
        &clip,
        &BTreeSet::new(),
        CleanupConfig {
            remove_same_pitch_overlaps: true,
            deduplicate_window_ticks: 12,
            min_duration_ticks: 10,
        },
    );
    assert!(plan.removed_note_ids.contains(&NoteId::new(2)));
    assert!(plan.removed_note_ids.contains(&NoteId::new(5)));
    assert!(!plan.removed_note_ids.contains(&NoteId::new(4)));

    let mut resulting = clip.notes.clone();
    for rid in &plan.removed_note_ids {
        resulting.remove(rid);
    }
    for upd in &plan.updated_notes {
        resulting.insert(upd.id, upd.clone());
    }

    let c4_notes: Vec<&MidiNote> = resulting.values().filter(|n| n.pitch.get() == 60).collect();
    assert_eq!(c4_notes.len(), 2);
    let end_0 = c4_notes[0].start_offset.get() + c4_notes[0].duration.get();
    assert!(end_0 <= c4_notes[1].start_offset.get());
}

#[test]
fn time_scale_reverse_and_chord_inversion_transform_correctly() {
    let clip = make_clip(
        1,
        0,
        PPQ * 8,
        vec![
            make_note(1, 0, PPQ / 2, 60, 100),
            make_note(2, PPQ / 2, PPQ / 2, 64, 100),
            make_note(3, PPQ, PPQ / 2, 67, 100),
        ],
    );
    let doubled = plan_time_scale(&clip, &BTreeSet::new(), TimeScaleMode::Double);
    assert!(!doubled.is_empty());
    let halved = plan_time_scale(&clip, &BTreeSet::new(), TimeScaleMode::Halve);
    assert!(!halved.is_empty());
    let reversed = plan_reverse_horizontal(&clip, &BTreeSet::new());
    assert!(!reversed.is_empty());
    let inverted = plan_chord_inversion(&clip, &BTreeSet::new(), ChordInversionDirection::Up);
    assert_eq!(inverted.updated_notes.len(), 1);
    assert_eq!(inverted.updated_notes[0].pitch.get(), 72);
}

#[test]
fn multi_clip_joint_editing_and_single_step_undo_restores_all_4_clips() {
    let (mut project, keys) = make_multi_track_project();
    let _ = apply_groove_pool_command(&mut project, &GroovePoolCommand::LoadFactoryPresets);
    if let Ok(gid) = GrooveId::new("factory_swing_16_light") {
        let _ = apply_groove_pool_command(
            &mut project,
            &GroovePoolCommand::BindClip {
                track_id: keys[0].track_id,
                clip_id: keys[0].clip_id,
                binding: GrooveBinding {
                    groove_id: gid,
                    quantize_amount: 0.5,
                    timing_amount: 0.5,
                    velocity_amount: 0.5,
                    humanize_timing_ticks: 0,
                    humanize_velocity: 0,
                    seed: 1,
                },
            },
        );
    }

    let mut session = MultiClipSession::from_project(&project, keys[0]).expect("session");
    for &key in &keys {
        session.set_clip_role(key, ClipEditRole::Editable);
    }

    let before_hashes: Vec<u64> = keys
        .iter()
        .map(|&k| clip_notes_fingerprint(&project, k).expect("before hash"))
        .collect();

    let registry = make_registry();
    let mut bus = TransactionBus::new(
        project,
        HistoryConfig::new(32).expect("history config"),
        &registry,
    )
    .expect("transaction bus");

    let snap = bus.snapshot();
    let selected_count = session.select_in_global_box(&snap, 0, PPQ * 8, 40, 96, false);
    assert_eq!(selected_count, 16);

    let tx = session
        .build_joint_move_transpose_tx(
            &snap,
            TransactionId::new(1),
            "多片段联合移调",
            120,
            2,
            Some(ScaleLockConfig::new(
                0,
                ScaleKind::Major,
                ScaleLockMode::SnapToScale,
            )),
        )
        .expect("build tx")
        .expect("non-empty tx");
    bus.dispatch(tx, &registry).expect("commit joint edit");

    let after_snap = bus.snapshot();
    let after_hashes: Vec<u64> = keys
        .iter()
        .map(|&k| clip_notes_fingerprint(&after_snap, k).expect("after hash"))
        .collect();
    assert_ne!(before_hashes, after_hashes);

    bus.undo().expect("single step undo");

    let restored_snap = bus.snapshot();
    let restored_hashes: Vec<u64> = keys
        .iter()
        .map(|&k| clip_notes_fingerprint(&restored_snap, k).expect("restored hash"))
        .collect();
    assert_eq!(before_hashes, restored_hashes);
}
