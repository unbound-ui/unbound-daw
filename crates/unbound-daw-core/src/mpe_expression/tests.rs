use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use crate::id::{ClipId, NoteId};
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use crate::mpe_expression::{
    ClipMpeExpressionStore, ExpressionCurveMode, ExpressionKeyframe, ExpressionLane,
    ExpressionLaneKind, MAX_PITCH_BEND_SEMITONES, MIN_PITCH_BEND_SEMITONES, MpeChannelAllocator,
    MpeExpressionError, MpeExpressionHistory, MpeExpressionUndoRecord, MpeZoneConfig, MpeZoneKind,
    NoteExpression, VelocityBrushInterpolation, VelocityBrushStroke, VelocityDynamicsSpec,
    VelocityEditTarget, VelocityRampCurve, VelocityRampSpec, VelocityRandomizeSpec,
    VelocityStrokePoint, apply_velocity_brush, apply_velocity_dynamics, apply_velocity_ramp,
    apply_velocity_randomize,
};
use crate::patch::NonEmptyString;
use crate::timebase::{PPQ, Tick, TickDuration};

fn make_test_clip(note_count: usize, step_ticks: u64, base_velocity: u8) -> MidiClip {
    let mut notes = BTreeMap::new();
    for i in 0..note_count {
        let id = NoteId::new((i + 1) as u64);
        let note = MidiNote {
            id,
            start_offset: Tick::new(i as u64 * step_ticks),
            duration: TickDuration::new(step_ticks.max(1)).expect("duration"),
            pitch: MidiPitch::new((60 + (i % 12)) as u8).expect("pitch"),
            velocity: MidiVelocity::new(base_velocity).expect("vel"),
            extra_fields: BTreeMap::new(),
        };
        notes.insert(id, note);
    }
    MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("test_clip").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(((note_count as u64).max(1) * step_ticks).max(PPQ))
            .expect("clip duration"),
        notes,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn per_note_three_dimensional_curves_evaluate_and_roundtrip_without_drift() {
    let note_id = NoteId::new(7);
    let mut expr = NoteExpression::new(note_id);
    expr.pitch_bend
        .upsert_keyframe(0.0, 0.0, ExpressionCurveMode::Linear)
        .expect("pb 0");
    expr.pitch_bend
        .upsert_keyframe(0.5, 12.5, ExpressionCurveMode::SCurve)
        .expect("pb 0.5");
    expr.pitch_bend
        .upsert_keyframe(1.0, -24.0, ExpressionCurveMode::Linear)
        .expect("pb 1.0");

    expr.slide
        .upsert_keyframe(
            0.0,
            0.15,
            ExpressionCurveMode::Exponential { curvature: 2.0 },
        )
        .expect("slide 0");
    expr.slide
        .upsert_keyframe(1.0, 0.95, ExpressionCurveMode::Linear)
        .expect("slide 1");

    expr.pressure
        .upsert_keyframe(0.2, 0.25, ExpressionCurveMode::Step)
        .expect("pres 0.2");
    expr.pressure
        .upsert_keyframe(0.8, 0.85, ExpressionCurveMode::Linear)
        .expect("pres 0.8");

    expr.set_release_velocity(92).expect("release vel");
    expr.set_chance_percent(87.5).expect("chance");
    expr.set_velocity_range(18).expect("vel range");

    let e0 = expr.evaluate_at(0.0);
    assert!((e0.pitch_bend_semitones - 0.0).abs() < 1e-9);
    assert!((e0.slide - 0.15).abs() < 1e-9);
    assert!((e0.pressure - 0.25).abs() < 1e-9);

    let e_quarter = expr.evaluate_at(0.25);
    assert!((e_quarter.pitch_bend_semitones - 6.25).abs() < 1e-9);
    assert!(e_quarter.slide > 0.15 && e_quarter.slide < 0.55);
    assert!((e_quarter.pressure - 0.25).abs() < 1e-9);

    let e_three_quarter = expr.evaluate_at(0.75);
    let expected_pb = 12.5 + (-24.0 - 12.5) * 0.5;
    assert!((e_three_quarter.pitch_bend_semitones - expected_pb).abs() < 1e-9);

    let e_end = expr.evaluate_at(1.0);
    assert!((e_end.pitch_bend_semitones - (-24.0)).abs() < 1e-9);
    assert!((e_end.slide - 0.95).abs() < 1e-9);
    assert!((e_end.pressure - 0.85).abs() < 1e-9);

    let mut store = ClipMpeExpressionStore::default();
    store.notes.insert(note_id, expr.clone());

    let json = store.to_json().expect("serialize");
    let decoded = ClipMpeExpressionStore::from_json(&json).expect("deserialize");
    let decoded_expr = decoded.get(note_id).expect("note expr");
    for step in 0..=20 {
        let t = step as f64 / 20.0;
        let orig = expr.evaluate_at(t);
        let rt = decoded_expr.evaluate_at(t);
        assert!((orig.pitch_bend_semitones - rt.pitch_bend_semitones).abs() < 1e-6);
        assert!((orig.slide - rt.slide).abs() < 1e-6);
        assert!((orig.pressure - rt.pressure).abs() < 1e-6);
    }

    let mut clip = make_test_clip(4, PPQ / 4, 90);
    store.store_into_clip(&mut clip).expect("store into clip");
    let loaded = ClipMpeExpressionStore::load_from_clip(&clip).expect("load from clip");
    assert_eq!(store, loaded);
}

#[test]
fn expression_lane_rejects_out_of_range_and_non_monotonic_keyframes() {
    let mut pb = ExpressionLane::new(ExpressionLaneKind::PitchBend);
    assert!(matches!(
        pb.upsert_keyframe(
            0.5,
            MAX_PITCH_BEND_SEMITONES + 0.1,
            ExpressionCurveMode::Linear
        ),
        Err(MpeExpressionError::OutOfRange { .. })
    ));
    assert!(matches!(
        pb.upsert_keyframe(
            0.5,
            MIN_PITCH_BEND_SEMITONES - 0.1,
            ExpressionCurveMode::Linear
        ),
        Err(MpeExpressionError::OutOfRange { .. })
    ));
    assert!(matches!(
        pb.upsert_keyframe(1.2, 0.0, ExpressionCurveMode::Linear),
        Err(MpeExpressionError::OutOfRange { .. })
    ));

    let bad_lane = ExpressionLane {
        kind: ExpressionLaneKind::Slide,
        keyframes: vec![
            ExpressionKeyframe {
                time_norm: 0.7,
                value: 0.5,
                curve: ExpressionCurveMode::Linear,
            },
            ExpressionKeyframe {
                time_norm: 0.3,
                value: 0.8,
                curve: ExpressionCurveMode::Linear,
            },
        ],
    };
    assert!(matches!(
        bad_lane.validate(),
        Err(MpeExpressionError::NonMonotonicTime { .. })
    ));
}

#[test]
fn mpe_zone_allocator_assigns_reuses_and_steals_deterministically() {
    assert!(MpeZoneConfig::new(10, 6, 48).is_err());

    let cfg = MpeZoneConfig::new(3, 2, 48).expect("valid split zones");
    assert_eq!(cfg.member_channels(MpeZoneKind::Lower), vec![2, 3, 4]);
    assert_eq!(cfg.member_channels(MpeZoneKind::Upper), vec![14, 15]);

    let mut alloc = MpeChannelAllocator::new(cfg).expect("allocator");
    let n1 = NoteId::new(1);
    let n2 = NoteId::new(2);
    let n3 = NoteId::new(3);
    let n4 = NoteId::new(4);
    let u1 = NoteId::new(10);

    let a1 = alloc.note_on(MpeZoneKind::Lower, n1).expect("n1");
    let a2 = alloc.note_on(MpeZoneKind::Lower, n2).expect("n2");
    let a3 = alloc.note_on(MpeZoneKind::Lower, n3).expect("n3");
    assert_eq!((a1.channel, a2.channel, a3.channel), (2, 3, 4));
    assert_eq!(a1.stolen_note, None);

    let a4 = alloc.note_on(MpeZoneKind::Lower, n4).expect("n4 steal");
    assert_eq!(a4.channel, 2);
    assert_eq!(a4.stolen_note, Some(n1));
    assert_eq!(alloc.channel_for(n1), None);
    assert_eq!(alloc.channel_for(n4), Some(2));

    let released = alloc.note_off(n2);
    assert_eq!(released, Some(3));
    let a5 = alloc
        .note_on(MpeZoneKind::Lower, NoteId::new(5))
        .expect("reuse");
    assert_eq!(a5.channel, 3);
    assert_eq!(a5.stolen_note, None);

    let au1 = alloc.note_on(MpeZoneKind::Upper, u1).expect("upper");
    assert_eq!(au1.channel, 14);
}

#[test]
fn velocity_freehand_brush_256_notes_is_fast_and_single_step_undoable() {
    let step = PPQ / 8;
    let mut clip = make_test_clip(256, step, 80);
    let original_clip = clip.clone();
    let mut store = ClipMpeExpressionStore::default();
    let mut history = MpeExpressionHistory::default();

    let stroke = VelocityBrushStroke {
        points: vec![
            VelocityStrokePoint {
                tick: Tick::new(0),
                velocity_norm: 0.15,
            },
            VelocityStrokePoint {
                tick: Tick::new(128 * step),
                velocity_norm: 0.95,
            },
            VelocityStrokePoint {
                tick: Tick::new(255 * step),
                velocity_norm: 0.35,
            },
        ],
        interpolation: VelocityBrushInterpolation::Smooth,
        blend: 1.0,
    };

    let started = Instant::now();
    let batch =
        apply_velocity_brush(&mut clip, &VelocityEditTarget::AllNotes, &stroke).expect("brush");
    let elapsed = started.elapsed();

    assert_eq!(batch.affected_count(), 256);
    assert!(
        elapsed.as_millis() < 20,
        "256-note brush took too long: {elapsed:?}"
    );
    assert!(clip.notes[&NoteId::new(1)].velocity.get() < 30);
    assert!(clip.notes[&NoteId::new(129)].velocity.get() > 110);
    assert!(clip.notes[&NoteId::new(256)].velocity.get() < 60);

    history.push(MpeExpressionUndoRecord::from_velocity_batch(
        "力度笔刷",
        batch,
    ));
    assert_eq!(history.undo_len(), 1);

    let brushed_clip = clip.clone();
    history.undo(&mut clip, &mut store).expect("undo");
    assert_eq!(clip, original_clip);

    history.redo(&mut clip, &mut store).expect("redo");
    assert_eq!(clip, brushed_clip);
}

#[test]
fn velocity_ramp_dynamics_and_seeded_randomize_respect_bounds_and_selection() {
    let mut clip = make_test_clip(8, PPQ / 4, 64);
    let selected: BTreeSet<NoteId> = [
        NoteId::new(1),
        NoteId::new(2),
        NoteId::new(3),
        NoteId::new(4),
    ]
    .into_iter()
    .collect();

    let ramp = VelocityRampSpec {
        start_tick: Tick::new(0),
        end_tick: Tick::new(3 * (PPQ / 4)),
        start_velocity: 24,
        end_velocity: 120,
        curve: VelocityRampCurve::Exponential { exponent: 2.0 },
    };
    let ramp_batch = apply_velocity_ramp(
        &mut clip,
        &VelocityEditTarget::SelectedNotes(selected.clone()),
        &ramp,
    )
    .expect("ramp");
    assert_eq!(ramp_batch.affected_count(), 4);
    assert_eq!(clip.notes[&NoteId::new(1)].velocity.get(), 24);
    assert_eq!(clip.notes[&NoteId::new(4)].velocity.get(), 120);
    assert_eq!(clip.notes[&NoteId::new(5)].velocity.get(), 64);

    let dynamics = VelocityDynamicsSpec {
        ratio: 0.5,
        pivot: 64,
        offset: 4,
        min_clamp: 40,
        max_clamp: 100,
    };
    apply_velocity_dynamics(&mut clip, &VelocityEditTarget::AllNotes, &dynamics).expect("dyn");
    for note in clip.notes.values() {
        let v = note.velocity.get();
        assert!((40..=100).contains(&v), "velocity {v} out of clamp range");
    }

    let mut clip_a = clip.clone();
    let mut clip_b = clip.clone();
    let rand_spec = VelocityRandomizeSpec {
        amount: 20,
        seed: 2026_0435,
        min_clamp: 1,
        max_clamp: 127,
    };
    apply_velocity_randomize(&mut clip_a, &VelocityEditTarget::AllNotes, &rand_spec)
        .expect("rand a");
    apply_velocity_randomize(&mut clip_b, &VelocityEditTarget::AllNotes, &rand_spec)
        .expect("rand b");
    assert_eq!(clip_a, clip_b);
    for note in clip_a.notes.values() {
        let v = note.velocity.get();
        assert!((1..=127).contains(&v));
    }

    let mut clip_c = clip;
    let other_seed = VelocityRandomizeSpec {
        seed: 9999,
        ..rand_spec
    };
    apply_velocity_randomize(&mut clip_c, &VelocityEditTarget::AllNotes, &other_seed)
        .expect("rand c");
    assert_ne!(clip_a, clip_c);
}
