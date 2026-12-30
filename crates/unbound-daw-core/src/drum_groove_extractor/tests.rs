use crate::drum_groove_extractor::{
    DEFAULT_PPQ, DrumGrooveExtractorError, DrumGrooveGrid, DrumGroovePipelineConfig,
    DrumMidiKeyMap, DrumPieceKind, ExtractedDrumGrooveTemplate, GM_CRASH_PITCH, GM_FLOOR_TOM_PITCH,
    GM_HIHAT_CLOSED_PITCH, GM_HIHAT_OPEN_PITCH, GM_KICK_PITCH, GM_RACK_TOM_PITCH, GM_RIDE_PITCH,
    GM_RIM_PITCH, GM_SNARE_PITCH, GrooveExtractorConfig, MidiBuilderConfig, RetriggerGuard,
    RetriggerGuardConfig, SuppressionReason, TransientHitEvent, VelocityCurveKind, VelocityMapper,
    VelocityMapperConfig, build_drum_midi_track, extract_drum_groove, extract_drum_midi_and_groove,
};
use crate::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{
    BeatUnit, BpmMilli, PPQ, RoundingMode, SampleRate, Tick, TimeSignature, Timebase,
};

fn constant_tempo_map(bpm_milli: u32) -> TempoMap {
    let bpm = BpmMilli::new(bpm_milli).expect("valid bpm");
    let ts = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    TempoMap::constant(Timebase::new(bpm, ts))
}

fn ms_to_frames(ms: f64, sr: u32) -> u64 {
    ((ms / 1000.0) * f64::from(sr)).round() as u64
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("drum_groove_extractor");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 6);
}

#[test]
fn retrigger_guard_preserves_100_percent_120bpm_32nd_note_rolls() {
    let sr = 48_000_u32;
    let guard = RetriggerGuard::new(RetriggerGuardConfig::default()).expect("default guard");
    let mut events = Vec::new();
    for i in 0..32_u64 {
        let t_ms = (i as f64) * 62.5;
        let peak_db = if i % 2 == 0 { -6.0 } else { -12.0 };
        events.push(TransientHitEvent::new(
            ms_to_frames(t_ms, sr),
            peak_db,
            DrumPieceKind::Snare,
            1,
        ));
    }
    let report = guard.filter_events(&events, sr).expect("filter ok");
    assert_eq!(report.accepted.len(), 32);
    assert!(report.suppressed.is_empty());
}

#[test]
fn retrigger_guard_suppresses_100_percent_aftershocks_under_18ms_and_minus_4db() {
    let sr = 48_000_u32;
    let guard = RetriggerGuard::new(RetriggerGuardConfig::default()).expect("default guard");
    let main_peak = -6.0;
    let aftershock_offsets_ms = [2.5, 6.0, 9.5, 13.0, 16.5, 17.9];
    for (idx, dt_ms) in aftershock_offsets_ms.iter().enumerate() {
        let base_ms = (idx as f64) * 200.0;
        let events = vec![
            TransientHitEvent::new(
                ms_to_frames(base_ms, sr),
                main_peak,
                DrumPieceKind::Snare,
                1,
            ),
            TransientHitEvent::new(
                ms_to_frames(base_ms + dt_ms, sr),
                main_peak - 4.0,
                DrumPieceKind::Snare,
                1,
            ),
            TransientHitEvent::new(
                ms_to_frames(base_ms + dt_ms + 0.05, sr),
                main_peak - 8.5,
                DrumPieceKind::Snare,
                1,
            ),
        ];
        let report = guard.filter_events(&events, sr).expect("filter ok");
        assert_eq!(report.accepted.len(), 1, "failed at dt_ms={dt_ms}");
        assert_eq!(report.suppressed.len(), 2, "failed at dt_ms={dt_ms}");
    }
}

#[test]
fn retrigger_guard_allows_strong_intentional_hit_above_decay_mask() {
    let sr = 48_000_u32;
    let guard = RetriggerGuard::new(RetriggerGuardConfig::default()).expect("default guard");
    let events = vec![
        TransientHitEvent::new(ms_to_frames(100.0, sr), -12.0, DrumPieceKind::Snare, 1),
        TransientHitEvent::new(ms_to_frames(115.0, sr), -6.0, DrumPieceKind::Snare, 1),
        TransientHitEvent::new(ms_to_frames(119.0, sr), -18.0, DrumPieceKind::Snare, 1),
    ];
    let report = guard.filter_events(&events, sr).expect("filter ok");
    assert_eq!(report.accepted.len(), 2);
    assert_eq!(report.suppressed.len(), 1);
    assert_eq!(report.suppressed[0].reason, SuppressionReason::FixedHoldoff);
}

#[test]
fn retrigger_guard_isolates_distinct_drum_pieces_and_channels() {
    let sr = 48_000_u32;
    let guard = RetriggerGuard::new(RetriggerGuardConfig::default()).expect("default guard");
    let events = vec![
        TransientHitEvent::new(ms_to_frames(50.0, sr), -4.0, DrumPieceKind::Kick, 0),
        TransientHitEvent::new(ms_to_frames(52.0, sr), -6.0, DrumPieceKind::Snare, 1),
        TransientHitEvent::new(ms_to_frames(53.0, sr), -10.0, DrumPieceKind::HiHatClosed, 2),
    ];
    let report = guard.filter_events(&events, sr).expect("filter ok");
    assert_eq!(report.accepted.len(), 3);
    assert!(report.suppressed.is_empty());
}

#[test]
fn retrigger_guard_decay_mask_formula_exactness() {
    let mask = RetriggerGuard::mask_level_db(-6.0, 15.0, 0.20);
    assert!((mask - (-9.0)).abs() < 1e-9);
}

#[test]
fn velocity_mapper_all_four_curves_strictly_monotonic_and_bounded() {
    let curves = [
        VelocityCurveKind::Linear,
        VelocityCurveKind::Exponential,
        VelocityCurveKind::Logarithmic,
        VelocityCurveKind::SCurve,
    ];
    for curve in curves {
        let cfg = VelocityMapperConfig {
            curve,
            curve_strength: 2.2,
            noise_floor_db: -50.0,
            ceiling_db: -2.0,
            dynamics_ratio: 1.0,
            min_velocity: 10,
            max_velocity: 120,
            humanize_vel: 0,
        };
        let mapper = VelocityMapper::new(cfg).expect("valid mapper");
        assert_eq!(mapper.map_db_base(-50.0), Some(10));
        assert_eq!(mapper.map_db_base(-2.0), Some(120));
        assert_eq!(mapper.map_db_base(0.0), Some(120));

        let mut prev_v = 0_u8;
        for step in 0..=48 {
            let db = -50.0 + (step as f64);
            let v = mapper.map_db_base(db).expect("above floor");
            assert!((10..=120).contains(&v));
            assert!(v >= prev_v, "non-monotonic for {:?} at db={db}", curve);
            prev_v = v;
        }
    }
}

#[test]
fn velocity_mapper_curve_shapes_relative_behavior() {
    let mid_db = -26.0;
    let base = VelocityMapperConfig {
        noise_floor_db: -50.0,
        ceiling_db: -2.0,
        curve_strength: 2.5,
        ..VelocityMapperConfig::default()
    };
    let lin = VelocityMapper::new(VelocityMapperConfig {
        curve: VelocityCurveKind::Linear,
        ..base.clone()
    })
    .expect("lin")
    .map_db_base(mid_db)
    .expect("v");
    let exp = VelocityMapper::new(VelocityMapperConfig {
        curve: VelocityCurveKind::Exponential,
        ..base.clone()
    })
    .expect("exp")
    .map_db_base(mid_db)
    .expect("v");
    let log = VelocityMapper::new(VelocityMapperConfig {
        curve: VelocityCurveKind::Logarithmic,
        ..base.clone()
    })
    .expect("log")
    .map_db_base(mid_db)
    .expect("v");
    let scurve = VelocityMapper::new(VelocityMapperConfig {
        curve: VelocityCurveKind::SCurve,
        ..base
    })
    .expect("scurve")
    .map_db_base(mid_db)
    .expect("v");

    assert!(exp < lin);
    assert!(log > lin);
    assert!((i16::from(scurve) - i16::from(lin)).abs() <= 1);
}

#[test]
fn velocity_mapper_noise_floor_clipping_and_dynamics_compression() {
    let cfg = VelocityMapperConfig {
        curve: VelocityCurveKind::Linear,
        noise_floor_db: -48.0,
        ceiling_db: 0.0,
        dynamics_ratio: 0.5,
        min_velocity: 1,
        max_velocity: 127,
        humanize_vel: 0,
        ..VelocityMapperConfig::default()
    };
    let mapper = VelocityMapper::new(cfg).expect("valid");
    assert_eq!(mapper.map_db_base(-48.1), None);
    assert_eq!(mapper.map_db_base(f64::NAN), None);
    let low_v = mapper.map_db_base(-48.0).expect("at floor");
    let high_v = mapper.map_db_base(0.0).expect("at ceiling");
    assert!(low_v > 20 && high_v < 110);
}

#[test]
fn velocity_mapper_humanize_is_deterministic_and_within_bounds() {
    let cfg = VelocityMapperConfig {
        min_velocity: 20,
        max_velocity: 115,
        humanize_vel: 12,
        ..VelocityMapperConfig::default()
    };
    let mapper = VelocityMapper::new(cfg).expect("valid");
    let events: Vec<TransientHitEvent> = (0..32)
        .map(|i| TransientHitEvent::new(i * 4800, -18.0, DrumPieceKind::Snare, 1))
        .collect();

    let run_a = mapper.map_stream(&events, 42).expect("run a");
    let run_b = mapper.map_stream(&events, 42).expect("run b");
    let run_c = mapper.map_stream(&events, 99).expect("run c");

    assert_eq!(run_a, run_b);
    assert_ne!(run_a, run_c);
    let base_v = mapper.map_db_base(-18.0).expect("base");
    for (_, v) in &run_a {
        assert!(*v >= 20 && *v <= 115);
        assert!((i16::from(*v) - i16::from(base_v)).abs() <= 12);
    }
}

#[test]
fn midi_builder_gm_standard_and_custom_key_map() {
    let map = DrumMidiKeyMap::gm_standard();
    assert_eq!(map.resolve_pitch(DrumPieceKind::Kick), GM_KICK_PITCH);
    assert_eq!(map.resolve_pitch(DrumPieceKind::Snare), GM_SNARE_PITCH);
    assert_eq!(map.resolve_pitch(DrumPieceKind::Rim), GM_RIM_PITCH);
    assert_eq!(
        map.resolve_pitch(DrumPieceKind::HiHatClosed),
        GM_HIHAT_CLOSED_PITCH
    );
    assert_eq!(
        map.resolve_pitch(DrumPieceKind::HiHatOpen),
        GM_HIHAT_OPEN_PITCH
    );
    assert_eq!(map.resolve_pitch(DrumPieceKind::RackTom), GM_RACK_TOM_PITCH);
    assert_eq!(
        map.resolve_pitch(DrumPieceKind::FloorTom),
        GM_FLOOR_TOM_PITCH
    );
    assert_eq!(map.resolve_pitch(DrumPieceKind::Crash), GM_CRASH_PITCH);
    assert_eq!(map.resolve_pitch(DrumPieceKind::Ride), GM_RIDE_PITCH);
    assert_eq!(map.resolve_pitch(DrumPieceKind::Custom(60)), 60);

    let custom = map.with_override(DrumPieceKind::Kick, 35);
    assert_eq!(custom.resolve_pitch(DrumPieceKind::Kick), 35);
}

#[test]
fn midi_builder_variable_tempo_and_time_signature_tick_accuracy() {
    let sr_hz = 48_000_u32;
    let sr = SampleRate::new(sr_hz).expect("sr");
    let tempo_points = vec![
        TempoPoint {
            tick: Tick::new(0),
            bpm_milli: BpmMilli::new(120_000).expect("120"),
            curve: TempoCurve::Step,
        },
        TempoPoint {
            tick: Tick::new(PPQ * 4),
            bpm_milli: BpmMilli::new(150_000).expect("150"),
            curve: TempoCurve::Linear,
        },
        TempoPoint {
            tick: Tick::new(PPQ * 8),
            bpm_milli: BpmMilli::new(90_000).expect("90"),
            curve: TempoCurve::Step,
        },
    ];
    let ts_points = vec![
        TimeSignaturePoint {
            tick: Tick::new(0),
            time_signature: TimeSignature::new(4, BeatUnit::Quarter).expect("4/4"),
        },
        TimeSignaturePoint {
            tick: Tick::new(PPQ * 4),
            time_signature: TimeSignature::new(3, BeatUnit::Quarter).expect("3/4"),
        },
        TimeSignaturePoint {
            tick: Tick::new(PPQ * 7),
            time_signature: TimeSignature::new(7, BeatUnit::Eighth).expect("7/8"),
        },
    ];
    let tempo_map = TempoMap::new(tempo_points, ts_points).expect("valid tempo map");

    let expected_ticks: Vec<u64> = (0..16).map(|i| i * PPQ / 2 + i * 7).collect();
    let mut mapped_hits = Vec::new();
    for &t in &expected_ticks {
        let frame = tempo_map
            .tick_to_sample(Tick::new(t), sr, RoundingMode::Nearest)
            .expect("tick to sample")
            .get();
        mapped_hits.push((
            TransientHitEvent::new(frame, -6.0, DrumPieceKind::Kick, 0),
            100,
        ));
    }

    let track = build_drum_midi_track(
        &mapped_hits,
        sr_hz,
        &tempo_map,
        &MidiBuilderConfig::default(),
    )
    .expect("midi track");
    assert_eq!(track.ppq, DEFAULT_PPQ);
    assert_eq!(track.notes.len(), expected_ticks.len());
    for (note, &expected) in track.notes.iter().zip(expected_ticks.iter()) {
        let err = note.start_tick.abs_diff(expected);
        assert!(
            err <= 1,
            "tick error {err} exceeded 1 tick (expected {expected}, got {})",
            note.start_tick
        );
    }
}

#[test]
fn midi_builder_truncates_overlapping_same_pitch_notes() {
    let sr = 48_000_u32;
    let tempo_map = constant_tempo_map(120_000);
    let hits = vec![
        (
            TransientHitEvent::new(0, -4.0, DrumPieceKind::Snare, 1),
            110,
        ),
        (
            TransientHitEvent::new(ms_to_frames(30.0, sr), -6.0, DrumPieceKind::Snare, 1),
            95,
        ),
    ];
    let cfg = MidiBuilderConfig {
        default_note_duration_ticks: 240,
        ..MidiBuilderConfig::default()
    };
    let track = build_drum_midi_track(&hits, sr, &tempo_map, &cfg).expect("track");
    assert_eq!(track.notes.len(), 2);
    assert!(track.notes[0].start_tick + track.notes[0].duration_ticks <= track.notes[1].start_tick);
}

#[test]
fn groove_extractor_inverts_swing_ratio_within_half_percent_error() {
    let sr_hz = 48_000_u32;
    let sr = SampleRate::new(sr_hz).expect("sr");
    let tempo_map = constant_tempo_map(120_000);
    let step_ticks = DrumGrooveGrid::Sixteenth.step_ticks();
    let pair_ticks = step_ticks * 2;

    for target_swing in [0.50_f64, 0.58, 2.0 / 3.0, 0.72, 0.75] {
        let mut mapped_hits = Vec::new();
        for pair in 0..8_u64 {
            let even_tick = pair * pair_ticks;
            let odd_tick = pair * pair_ticks + ((pair_ticks as f64) * target_swing).round() as u64;
            let even_frame = tempo_map
                .tick_to_sample(Tick::new(even_tick), sr, RoundingMode::Nearest)
                .expect("frame")
                .get();
            let odd_frame = tempo_map
                .tick_to_sample(Tick::new(odd_tick), sr, RoundingMode::Nearest)
                .expect("frame")
                .get();
            mapped_hits.push((
                TransientHitEvent::new(even_frame, -4.0, DrumPieceKind::HiHatClosed, 2),
                110,
            ));
            mapped_hits.push((
                TransientHitEvent::new(odd_frame, -10.0, DrumPieceKind::HiHatClosed, 2),
                75,
            ));
        }

        let track = build_drum_midi_track(
            &mapped_hits,
            sr_hz,
            &tempo_map,
            &MidiBuilderConfig::default(),
        )
        .expect("midi");
        let groove = extract_drum_groove(&track, &tempo_map, &GrooveExtractorConfig::default())
            .expect("groove");
        let abs_err = (groove.swing_ratio - target_swing).abs();
        assert!(
            abs_err <= 0.005,
            "swing error {abs_err} exceeded 0.5% for target {target_swing} (got {})",
            groove.swing_ratio
        );
    }
}

#[test]
fn groove_extractor_supports_all_four_grids_and_velocity_envelope() {
    let sr_hz = 48_000_u32;
    let sr = SampleRate::new(sr_hz).expect("sr");
    let tempo_map = constant_tempo_map(120_000);

    let grids = [
        (DrumGrooveGrid::Eighth, 480_u64, 8_usize),
        (DrumGrooveGrid::Sixteenth, 240_u64, 16_usize),
        (DrumGrooveGrid::SixteenthTriplet, 160_u64, 12_usize),
        (DrumGrooveGrid::ThirtySecond, 120_u64, 32_usize),
    ];

    for (grid, expected_step_ticks, pattern_steps) in grids {
        assert_eq!(grid.step_ticks(), expected_step_ticks);
        let mut hits = Vec::new();
        for step in 0..pattern_steps {
            let offset: i64 = if step % 2 == 0 { 0 } else { 18 };
            let tick = ((step as u64) * expected_step_ticks).saturating_add_signed(offset);
            let frame = tempo_map
                .tick_to_sample(Tick::new(tick), sr, RoundingMode::Nearest)
                .expect("frame")
                .get();
            let vel = if step % 2 == 0 { 116 } else { 64 };
            hits.push((
                TransientHitEvent::new(frame, -6.0, DrumPieceKind::Snare, 1),
                vel,
            ));
        }

        let track = build_drum_midi_track(&hits, sr_hz, &tempo_map, &MidiBuilderConfig::default())
            .expect("track");
        let cfg = GrooveExtractorConfig {
            grid,
            pattern_steps,
            ..GrooveExtractorConfig::default()
        };
        let groove = extract_drum_groove(&track, &tempo_map, &cfg).expect("groove");
        assert_eq!(groove.steps.len(), pattern_steps);
        assert!(groove.accent_velocity_ratio > 1.5);
        assert!(
            groove.steps[1].timing_offset_ticks >= 16 && groove.steps[1].timing_offset_ticks <= 20
        );
        assert!(groove.steps[1].timing_offset_ms > 0.0);
        assert!(groove.steps[0].velocity_scale > groove.steps[1].velocity_scale);
    }
}

#[test]
fn groove_template_json_roundtrip_and_pool_compatible_bounds() {
    let sr_hz = 48_000_u32;
    let sr = SampleRate::new(sr_hz).expect("sr");
    let tempo_map = constant_tempo_map(125_000);
    let mut events = Vec::new();
    for i in 0..16_u64 {
        let tick = i * 240 + if i % 2 == 1 { 32 } else { 0 };
        let frame = tempo_map
            .tick_to_sample(Tick::new(tick), sr, RoundingMode::Nearest)
            .expect("frame")
            .get();
        events.push(TransientHitEvent::new(
            frame,
            if i % 2 == 0 { -4.0 } else { -14.0 },
            DrumPieceKind::Kick,
            0,
        ));
    }
    let out =
        extract_drum_midi_and_groove(&events, &tempo_map, &DrumGroovePipelineConfig::default())
            .expect("pipeline");

    let json = serde_json::to_string(&out.groove_template).expect("serialize");
    let decoded: ExtractedDrumGrooveTemplate = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(out.groove_template, decoded);

    for step in &decoded.steps {
        assert!(step.timing_offset_ticks.abs() <= (PPQ / 2) as i64);
        assert!((0.0..=2.0).contains(&step.velocity_scale));
        assert!((0.05..=4.0).contains(&step.duration_scale));
    }
}

#[test]
fn end_to_end_pipeline_bit_for_bit_determinism() {
    let sr_hz = 48_000_u32;
    let tempo_map = constant_tempo_map(118_000);
    let events = vec![
        TransientHitEvent::new(ms_to_frames(0.0, sr_hz), -3.0, DrumPieceKind::Kick, 0),
        TransientHitEvent::new(ms_to_frames(11.0, sr_hz), -9.0, DrumPieceKind::Kick, 0),
        TransientHitEvent::new(ms_to_frames(254.0, sr_hz), -5.0, DrumPieceKind::Snare, 1),
        TransientHitEvent::new(ms_to_frames(510.0, sr_hz), -4.0, DrumPieceKind::Kick, 0),
        TransientHitEvent::new(
            ms_to_frames(765.0, sr_hz),
            -8.0,
            DrumPieceKind::HiHatClosed,
            2,
        ),
        TransientHitEvent::new(ms_to_frames(1020.0, sr_hz), -2.5, DrumPieceKind::Crash, 3),
    ];

    let cfg = DrumGroovePipelineConfig {
        seed: 0xCAFE_BABE_1234_5678,
        velocity: VelocityMapperConfig {
            curve: VelocityCurveKind::SCurve,
            humanize_vel: 7,
            ..VelocityMapperConfig::default()
        },
        ..DrumGroovePipelineConfig::default()
    };

    let out_a = extract_drum_midi_and_groove(&events, &tempo_map, &cfg).expect("a");
    let out_b = extract_drum_midi_and_groove(&events, &tempo_map, &cfg).expect("b");

    assert_eq!(out_a, out_b);
    assert_eq!(out_a.fingerprint_fnv1a64, out_b.fingerprint_fnv1a64);
    assert_eq!(
        serde_json::to_vec(&out_a).expect("json a"),
        serde_json::to_vec(&out_b).expect("json b")
    );
}

#[test]
fn pipeline_sanitizes_nan_and_inf_without_panicking() {
    let tempo_map = constant_tempo_map(120_000);
    let events = vec![
        TransientHitEvent {
            sample_frame: 0,
            peak_db: f64::NAN,
            piece: DrumPieceKind::Kick,
            channel_id: 0,
            confidence: f64::INFINITY,
            duration_ms: f64::NEG_INFINITY,
        },
        TransientHitEvent {
            sample_frame: 24_000,
            peak_db: f64::INFINITY,
            piece: DrumPieceKind::Snare,
            channel_id: 1,
            confidence: f64::NAN,
            duration_ms: f64::NAN,
        },
        TransientHitEvent {
            sample_frame: 48_000,
            peak_db: -6.0,
            piece: DrumPieceKind::HiHatClosed,
            channel_id: 2,
            confidence: 0.95,
            duration_ms: 80.0,
        },
    ];

    let out =
        extract_drum_midi_and_groove(&events, &tempo_map, &DrumGroovePipelineConfig::default())
            .expect("pipeline succeeds on non-finite input");
    assert!(!out.midi_track.notes.is_empty());
    assert!(out.groove_template.swing_ratio.is_finite());
    for step in &out.groove_template.steps {
        assert!(step.timing_offset_ms.is_finite());
        assert!(step.velocity_scale.is_finite());
    }
}

#[test]
fn pipeline_rejects_invalid_configurations() {
    let tempo_map = constant_tempo_map(120_000);
    let bad_sr = DrumGroovePipelineConfig {
        sample_rate_hz: 100,
        ..DrumGroovePipelineConfig::default()
    };
    assert!(matches!(
        extract_drum_midi_and_groove(&[], &tempo_map, &bad_sr),
        Err(DrumGrooveExtractorError::InvalidSampleRate(100))
    ));

    let bad_vel = VelocityMapperConfig {
        min_velocity: 100,
        max_velocity: 50,
        ..VelocityMapperConfig::default()
    };
    assert!(matches!(
        VelocityMapper::new(bad_vel),
        Err(DrumGrooveExtractorError::InvalidConfig(_))
    ));

    let bad_guard = RetriggerGuardConfig {
        holdoff_ms: f64::NAN,
        ..RetriggerGuardConfig::default()
    };
    assert!(matches!(
        RetriggerGuard::new(bad_guard),
        Err(DrumGrooveExtractorError::InvalidConfig(_))
    ));
}
