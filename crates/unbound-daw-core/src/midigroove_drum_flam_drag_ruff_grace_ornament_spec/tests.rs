use super::{
    BoundaryPolicy, Hand, HandKeyMapping, HandKeyRegistry, HitInput, OrnamentError, OrnamentKind,
    OrnamentSpec, TimingGrid, expand_ornament, expand_sequence,
};

fn default_grid() -> TimingGrid {
    TimingGrid {
        bpm: 120.0,
        ppq: 480,
    }
}

fn make_hit(anchor_tick: u64, ornament: OrnamentKind, hand: Hand, velocity: u8) -> HitInput {
    HitInput {
        instrument: "snare".to_string(),
        anchor_tick,
        duration_ticks: 120,
        velocity,
        primary_hand: hand,
        ornament,
    }
}

#[test]
fn test_flam_expansion_timing_and_velocity() {
    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let hit = make_hit(960, OrnamentKind::Flam, Hand::Right, 100);

    let res = match expand_ornament(&hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    assert_eq!(res.notes.len(), 2);
    let grace = &res.notes[0];
    let primary = &res.notes[1];

    assert!(grace.is_grace);
    assert_eq!(grace.grace_index, 1);
    assert_eq!(grace.hand, Hand::Left);
    assert_eq!(grace.midi_note, 37);
    assert_eq!(grace.velocity, 58);
    assert!(grace.start_tick < primary.start_tick);
    assert_eq!(grace.offset_ticks_from_anchor, -21);

    assert!(!primary.is_grace);
    assert_eq!(primary.hand, Hand::Right);
    assert_eq!(primary.midi_note, 38);
    assert_eq!(primary.velocity, 100);
    assert_eq!(primary.start_tick, 960);
    assert_eq!(res.diagnostics.unique_hands.len(), 2);
}

#[test]
fn test_drag_two_grace_notes_decay() {
    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let hit = make_hit(960, OrnamentKind::Drag, Hand::Right, 100);

    let res = match expand_ornament(&hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    assert_eq!(res.notes.len(), 3);
    assert!(res.notes[0].is_grace);
    assert!(res.notes[1].is_grace);
    assert!(!res.notes[2].is_grace);
    assert_eq!(res.notes[0].hand, Hand::Left);
    assert_eq!(res.notes[1].hand, Hand::Left);
    assert_eq!(res.notes[2].hand, Hand::Right);
    assert!(res.notes[0].velocity <= res.notes[1].velocity);
    assert!(res.notes[1].velocity < res.notes[2].velocity);
    assert!(res.notes[0].start_tick < res.notes[1].start_tick);
    assert!(res.notes[1].start_tick < res.notes[2].start_tick);
}

#[test]
fn test_ruff_three_grace_notes_alternating() {
    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let hit = make_hit(960, OrnamentKind::Ruff, Hand::Right, 110);

    let res = match expand_ornament(&hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    assert_eq!(res.notes.len(), 4);
    assert_eq!(res.notes[0].hand, Hand::Left);
    assert_eq!(res.notes[1].hand, Hand::Right);
    assert_eq!(res.notes[2].hand, Hand::Left);
    assert_eq!(res.notes[3].hand, Hand::Right);
    assert!(res.notes[0].velocity <= res.notes[1].velocity);
    assert!(res.notes[1].velocity <= res.notes[2].velocity);
    assert!(res.notes[2].velocity < res.notes[3].velocity);
}

#[test]
fn test_buzz_roll_expansion_and_floor_velocity() {
    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let hit = make_hit(
        1920,
        OrnamentKind::BuzzRoll {
            strokes: 8,
            span_ms: 160.0,
        },
        Hand::Left,
        90,
    );

    let res = match expand_ornament(&hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    assert_eq!(res.notes.len(), 9);
    let mut prev_tick = 0;
    for (idx, note) in res.notes.iter().enumerate() {
        if idx > 0 {
            assert!(note.start_tick > prev_tick);
        }
        assert!(note.velocity >= 16);
        prev_tick = note.start_tick;
    }
    assert!(!res.notes[8].is_grace);
    assert_eq!(res.notes[8].velocity, 90);
}

#[test]
fn test_ms_ppq_adaptive_conversion() {
    let grid_slow = match TimingGrid::new(60.0, 480) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let grid_fast = match TimingGrid::new(180.0, 960) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let slow_ticks = grid_slow.ms_to_positive_ticks(25.0);
    let fast_ticks = grid_fast.ms_to_positive_ticks(25.0);
    assert_eq!(slow_ticks, 12);
    assert_eq!(fast_ticks, 72);
    let round_trip = grid_slow.ticks_to_ms(slow_ticks as i64);
    assert!((round_trip - 25.0).abs() < 0.01);
}

#[test]
fn test_bar_zero_drop_clamp_and_shift_policies() {
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let hit = make_hit(5, OrnamentKind::Ruff, Hand::Right, 100);

    let mut drop_spec = OrnamentSpec::default_spec();
    drop_spec.boundary_policy = BoundaryPolicy::DropBeforeZero;
    let dropped = match expand_ornament(&hit, &drop_spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(dropped.diagnostics.dropped_before_zero, 3);
    assert_eq!(dropped.notes.len(), 1);
    assert_eq!(dropped.notes[0].start_tick, 5);

    let mut clamp_spec = OrnamentSpec::default_spec();
    clamp_spec.boundary_policy = BoundaryPolicy::ClampToZero;
    let clamped = match expand_ornament(&hit, &clamp_spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(clamped.diagnostics.clamped_to_zero, 3);
    assert!(clamped.notes.iter().any(|n| n.start_tick == 5));
    assert!(clamped.diagnostics.dropped_for_min_gap >= 1);

    let mut shift_spec = OrnamentSpec::default_spec();
    shift_spec.boundary_policy = BoundaryPolicy::ShiftPrimaryForward;
    let shifted = match expand_ornament(&hit, &shift_spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(shifted.notes.len(), 4);
    assert!(shifted.diagnostics.shifted_primary_ticks > 0);
    assert_eq!(shifted.notes[0].start_tick, 0);
    assert_eq!(
        shifted.notes[3].start_tick,
        5 + shifted.diagnostics.shifted_primary_ticks
    );
}

#[test]
fn test_min_note_gap_prevents_sticking_in_sequence() {
    let mut spec = OrnamentSpec::default_spec();
    spec.min_note_gap_ms = 12.0;
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let min_gap = grid.min_gap_ticks(spec.min_note_gap_ms);

    let hits = vec![
        make_hit(480, OrnamentKind::Flam, Hand::Right, 100),
        make_hit(490, OrnamentKind::Flam, Hand::Left, 95),
    ];
    let (notes, diag) = match expand_sequence(&hits, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(diag.dropped_for_min_gap + diag.adjusted_for_min_gap > 0);
    for pair in notes.windows(2) {
        assert!(pair[1].start_tick >= pair[0].start_tick.saturating_add(min_gap));
    }
}

#[test]
fn test_custom_hand_key_registry_and_fallback() {
    let mut registry = HandKeyRegistry::standard_kit();
    let custom = match HandKeyMapping::new("ride", 51, 53, 59, 51) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(registry.register(custom).is_ok());
    assert!(registry.instrument_names().contains(&"ride".to_string()));

    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let ride_hit = HitInput {
        instrument: "ride".to_string(),
        anchor_tick: 480,
        duration_ticks: 90,
        velocity: 88,
        primary_hand: Hand::Right,
        ornament: OrnamentKind::Flam,
    };
    let ride_res = match expand_ornament(&ride_hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(!ride_res.diagnostics.used_fallback_key);
    assert_eq!(ride_res.notes[0].midi_note, 51);
    assert_eq!(ride_res.notes[1].midi_note, 51);

    let unknown_hit = HitInput {
        instrument: "cowbell_custom".to_string(),
        anchor_tick: 480,
        duration_ticks: 90,
        velocity: 88,
        primary_hand: Hand::Left,
        ornament: OrnamentKind::Flam,
    };
    let fallback_res = match expand_ornament(&unknown_hit, &spec, &grid, &registry) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(fallback_res.diagnostics.used_fallback_key);
    assert_eq!(fallback_res.notes[1].midi_note, 40);
}

#[test]
fn test_validation_errors_in_chinese() {
    assert_eq!(
        TimingGrid::new(0.0, 480),
        Err(OrnamentError::InvalidTempoBpm)
    );
    assert_eq!(TimingGrid::new(120.0, 0), Err(OrnamentError::InvalidPpq));
    let err = OrnamentError::InvalidBuzzStrokeCount { strokes: 1 };
    assert!(err.to_string().contains("Buzz Roll"));

    let spec = OrnamentSpec::default_spec();
    let grid = default_grid();
    let registry = HandKeyRegistry::standard_kit();
    let bad_buzz = make_hit(
        480,
        OrnamentKind::BuzzRoll {
            strokes: 1,
            span_ms: 80.0,
        },
        Hand::Right,
        100,
    );
    assert_eq!(
        expand_ornament(&bad_buzz, &spec, &grid, &registry),
        Err(OrnamentError::InvalidBuzzStrokeCount { strokes: 1 })
    );
    let bad_vel = make_hit(480, OrnamentKind::Flam, Hand::Right, 0);
    assert_eq!(
        expand_ornament(&bad_vel, &spec, &grid, &registry),
        Err(OrnamentError::InvalidVelocity { value: 0 })
    );
    assert_eq!(Hand::Left.label_zh(), "左手");
    assert_eq!(Hand::Right.label_zh(), "右手");
}
