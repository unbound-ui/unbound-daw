use std::fs;
use std::path::PathBuf;

use crate::dj_sync_harmonic_planner::{
    BeatgridAnchor, CamelotKey, CamelotMode, DEFAULT_MAX_NUDGE_RATIO,
    DEFAULT_PHASE_CONVERGENCE_TOLERANCE, DeckSyncRequest, DjPlannerError, HarmonicRelation,
    MasterClockCandidate, QuantizeGrid, SetTrackEntry, SyncMode, TransitionPlanRequest,
    TransitionStyle, analyze_set_cuesheet, arbitrate_master_deck, build_transition_automation_plan,
    compute_best_octave_fold, compute_slip_return_sample, continuous_beat_to_sample,
    evaluate_harmonic_compatibility, export_cuesheet_csv, export_cuesheet_json, plan_to_json,
    sample_to_continuous_beat, simulate_phase_lock_convergence, solve_deck_sync, wrap_phase_error,
};

fn planner_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/dj_sync_harmonic_planner")
}

#[test]
fn source_hygiene_guard() {
    let dir = planner_dir();
    let entries = fs::read_dir(&dir).expect("read dj_sync_harmonic_planner dir");

    let slash_slash = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_unwrap = concat!("un", "wrap(");
    let tok_expect = concat!("ex", "pect(");
    let tok_panic = concat!("pa", "nic!(");
    let tok_todo = concat!("to", "do!(");
    let tok_unimpl = concat!("un", "implemented!(");

    let mut checked = 0_usize;
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let src = fs::read_to_string(&path).expect("read rs source");
        checked += 1;

        assert!(
            !src.contains(slash_slash),
            "forbidden line comment token in {file_name}"
        );
        assert!(
            !src.contains(block_open),
            "forbidden block comment open token in {file_name}"
        );
        assert!(
            !src.contains(block_close),
            "forbidden block comment close token in {file_name}"
        );
        assert!(!src.contains(tok_u), "forbidden keyword in {file_name}");
        assert!(
            !src.contains(tok_e),
            "forbidden linkage keyword in {file_name}"
        );
        assert!(!src.contains(tok_hm), "forbidden map type in {file_name}");
        assert!(!src.contains(tok_hs), "forbidden set type in {file_name}");

        if file_name != "tests.rs" {
            for token in [tok_unwrap, tok_expect, tok_panic, tok_todo, tok_unimpl] {
                assert!(
                    !src.contains(token),
                    "forbidden production panic token {token} in {file_name}"
                );
            }
        }
    }

    assert_eq!(
        checked, 6,
        "expected 6 rs files in dj_sync_harmonic_planner"
    );
}

#[test]
fn camelot_24x24_matrix_symmetry_and_scoring() {
    let all = CamelotKey::all_keys();
    let mut pair_count = 0_usize;

    for &from in &all {
        for &to in &all {
            let r_ab = evaluate_harmonic_compatibility(from, to);
            let r_ba = evaluate_harmonic_compatibility(to, from);
            pair_count += 1;

            assert_eq!(
                r_ab.score_0_to_100,
                r_ba.score_0_to_100,
                "score must be symmetric for {} <-> {}",
                from.to_camelot_str(),
                to.to_camelot_str()
            );
            assert_eq!(r_ab.relation_code, r_ba.relation_code);
            assert!(
                r_ab.shifted_score_0_to_100 >= r_ab.score_0_to_100,
                "shifted score must not be worse than unshifted"
            );
            assert!((-2..=2).contains(&r_ab.recommended_key_shift_semitones));

            match r_ab.relation_code {
                HarmonicRelation::SameKey => assert_eq!(r_ab.score_0_to_100, 100),
                HarmonicRelation::AdjacentFifth => assert_eq!(r_ab.score_0_to_100, 95),
                HarmonicRelation::RelativeMajorMinor => assert_eq!(r_ab.score_0_to_100, 90),
                HarmonicRelation::EnergyBoost => assert_eq!(r_ab.score_0_to_100, 80),
                HarmonicRelation::Diagonal => assert_eq!(r_ab.score_0_to_100, 70),
                HarmonicRelation::Clash => assert!(r_ab.score_0_to_100 < 70),
            }
        }
    }

    assert_eq!(pair_count, 576);
}

#[test]
fn camelot_format_conversions_roundtrip() {
    for key in CamelotKey::all_keys() {
        let camelot = key.to_camelot_str();
        assert_eq!(CamelotKey::from_camelot_str(&camelot), Ok(key));

        let open_key = key.to_open_key();
        assert_eq!(CamelotKey::from_open_key(&open_key), Ok(key));

        let std_key = key.to_standard_key();
        assert_eq!(CamelotKey::from_standard_key(std_key), Ok(key));
    }

    assert_eq!(
        CamelotKey::from_standard_key("A minor"),
        CamelotKey::new(8, CamelotMode::MinorA)
    );
    assert_eq!(
        CamelotKey::from_standard_key("C major"),
        CamelotKey::new(8, CamelotMode::MajorB)
    );
    assert_eq!(
        CamelotKey::from_standard_key("Gbm"),
        CamelotKey::from_standard_key("F#m")
    );
    assert_eq!(
        CamelotKey::from_standard_key("C#"),
        CamelotKey::from_standard_key("Db")
    );
    assert_eq!(
        CamelotKey::from_open_key("1m"),
        CamelotKey::new(8, CamelotMode::MinorA)
    );
    assert_eq!(
        CamelotKey::from_open_key("1d"),
        CamelotKey::new(8, CamelotMode::MajorB)
    );
}

#[test]
fn camelot_invalid_inputs() {
    assert!(CamelotKey::new(0, CamelotMode::MinorA).is_err());
    assert!(CamelotKey::new(13, CamelotMode::MajorB).is_err());
    assert!(CamelotKey::from_camelot_str("0A").is_err());
    assert!(CamelotKey::from_camelot_str("13B").is_err());
    assert!(CamelotKey::from_camelot_str("8C").is_err());
    assert!(CamelotKey::from_open_key("0m").is_err());
    assert!(CamelotKey::from_open_key("8x").is_err());
    assert!(CamelotKey::from_standard_key("H#m").is_err());
}

#[test]
fn camelot_energy_boost_plus2_and_plus7() {
    let k8a = CamelotKey::new(8, CamelotMode::MinorA).expect("valid 8A");
    let k10a = CamelotKey::new(10, CamelotMode::MinorA).expect("valid 10A");
    let k3a = CamelotKey::new(3, CamelotMode::MinorA).expect("valid 3A");

    let boost_2 = evaluate_harmonic_compatibility(k8a, k10a);
    assert_eq!(boost_2.score_0_to_100, 80);
    assert_eq!(boost_2.relation_code, HarmonicRelation::EnergyBoost);

    let boost_7 = evaluate_harmonic_compatibility(k8a, k3a);
    assert_eq!(boost_7.score_0_to_100, 80);
    assert_eq!(boost_7.relation_code, HarmonicRelation::EnergyBoost);
}

#[test]
fn camelot_key_shift_recommendation() {
    let from = CamelotKey::new(8, CamelotMode::MinorA).expect("valid 8A");
    let to_minus_1 = from.shift_semitones(-1);
    let report = evaluate_harmonic_compatibility(from, to_minus_1);
    assert_eq!(report.relation_code, HarmonicRelation::EnergyBoost);
    assert_eq!(report.recommended_key_shift_semitones, 1);
    assert_eq!(report.shifted_score_0_to_100, 100);

    let clash_key = CamelotKey::new(11, CamelotMode::MinorA).expect("valid 11A");
    let clash_report = evaluate_harmonic_compatibility(from, clash_key);
    assert_eq!(clash_report.relation_code, HarmonicRelation::Clash);
    assert!(clash_report.shifted_score_0_to_100 > clash_report.score_0_to_100);
    assert_ne!(clash_report.recommended_key_shift_semitones, 0);
}

#[test]
fn beat_sync_octave_folding_70_140() {
    let up_req = DeckSyncRequest::new(SyncMode::BeatSync, 140.0, 70.0, 0.25, 0.25, 48_000, 0);
    let up_sol = solve_deck_sync(&up_req).expect("valid 70->140 sync");
    assert!((up_sol.octave_fold_factor - 2.0).abs() <= 1e-12);
    assert!((up_sol.playback_rate_ratio - 1.0).abs() <= 1e-12);
    assert!(up_sol.phase_error_beats.abs() <= 1e-6);

    let down_req = DeckSyncRequest::new(SyncMode::BeatSync, 70.0, 140.0, 0.5, 0.5, 48_000, 0);
    let down_sol = solve_deck_sync(&down_req).expect("valid 140->70 sync");
    assert!((down_sol.octave_fold_factor - 0.5).abs() <= 1e-12);
    assert!((down_sol.playback_rate_ratio - 1.0).abs() <= 1e-12);
    assert!(down_sol.phase_error_beats.abs() <= 1e-6);
}

#[test]
fn beat_sync_128_124_tempo_and_phase() {
    let mut req = DeckSyncRequest::new(SyncMode::PhaseLock, 128.0, 124.0, 0.75, 0.65, 48_000, 0);
    let sol = solve_deck_sync(&req).expect("valid 128/124 sync");
    assert!((sol.octave_fold_factor - 1.0).abs() <= 1e-12);
    assert!((sol.phase_error_beats - 0.1).abs() <= 1e-6);
    assert!(sol.nudge_rate_delta.abs() <= DEFAULT_MAX_NUDGE_RATIO);
    let expected_rate = (128.0 / 124.0) * (1.0 + sol.nudge_rate_delta);
    assert!((sol.playback_rate_ratio - expected_rate).abs() <= 1e-12);

    req.master_phase_beats = 0.9;
    req.deck_phase_beats = 0.1;
    let clamped_sol = solve_deck_sync(&req).expect("valid clamped sync");
    assert!((clamped_sol.phase_error_beats - (-0.2)).abs() <= 1e-6);
    assert!(clamped_sol.nudge_rate_delta.abs() <= DEFAULT_MAX_NUDGE_RATIO);
}

#[test]
fn beat_sync_mode_off_returns_unity() {
    let req = DeckSyncRequest::new(SyncMode::Off, 130.0, 120.0, 0.8, 0.2, 44_100, 12_345);
    let sol = solve_deck_sync(&req).expect("valid off sync");
    assert!((sol.playback_rate_ratio - 1.0).abs() <= 1e-12);
    assert!((sol.nudge_rate_delta).abs() <= 1e-12);
    assert_eq!(sol.quantized_launch_sample, 12_345);
}

#[test]
fn beat_sync_tempo_sync_ignores_phase_nudge() {
    let req = DeckSyncRequest::new(SyncMode::TempoSync, 128.0, 124.0, 0.9, 0.1, 48_000, 0);
    let sol = solve_deck_sync(&req).expect("valid tempo sync");
    assert!((sol.nudge_rate_delta).abs() <= 1e-12);
    assert!((sol.playback_rate_ratio - (128.0 / 124.0)).abs() <= 1e-12);
}

#[test]
fn beat_sync_phase_wrap_boundaries() {
    let cases = [
        (0.0, 0.0),
        (0.25, 0.25),
        (-0.25, -0.25),
        (0.5, -0.5),
        (-0.5, -0.5),
        (1.25, 0.25),
        (-1.25, -0.25),
        (0.9, -0.1),
        (-0.9, 0.1),
    ];
    for (input, expected) in cases {
        let wrapped = wrap_phase_error(input);
        assert!(
            (-0.5..0.5).contains(&wrapped),
            "wrapped value {wrapped} outside [-0.5, 0.5)"
        );
        assert!(
            (wrapped - expected).abs() <= 1e-12,
            "wrap({input}) = {wrapped}, expected {expected}"
        );
    }
}

#[test]
fn beat_sync_phase_lock_converges_within_one_beat() {
    let (final_err, converged) =
        simulate_phase_lock_convergence(0.04, 8.0, 2.0, DEFAULT_MAX_NUDGE_RATIO, 64, 1.0)
            .expect("valid simulation");
    assert!(converged, "expected convergence, got final_err={final_err}");
    assert!(final_err.abs() < DEFAULT_PHASE_CONVERGENCE_TOLERANCE);
}

#[test]
fn beat_sync_quantize_launch_sample() {
    let sr = 48_000_u32;
    let bpm = 120.0_f64;
    let samples_per_beat = 24_000_u64;

    let mut req = DeckSyncRequest::new(SyncMode::BeatSync, bpm, bpm, 0.5, 0.5, sr, 1000);
    req.quantize_grid = QuantizeGrid::Beat1;
    let sol = solve_deck_sync(&req).expect("beat1 quantize");
    assert_eq!(sol.quantized_launch_sample, 1000 + samples_per_beat / 2);

    req.quantize_grid = QuantizeGrid::Off;
    let sol_off = solve_deck_sync(&req).expect("off quantize");
    assert_eq!(sol_off.quantized_launch_sample, 1000);

    req.quantize_grid = QuantizeGrid::Bar1;
    req.master_phase_beats = 1.0;
    let sol_bar = solve_deck_sync(&req).expect("bar1 quantize");
    assert_eq!(sol_bar.quantized_launch_sample, 1000 + 3 * samples_per_beat);

    req.quantize_grid = QuantizeGrid::BeatHalf;
    req.master_phase_beats = 0.25;
    let sol_half = solve_deck_sync(&req).expect("half beat quantize");
    assert_eq!(
        sol_half.quantized_launch_sample,
        1000 + samples_per_beat / 4
    );
}

#[test]
fn beat_sync_invalid_inputs_rejected() {
    for bad_bpm in [0.0, -120.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let req = DeckSyncRequest::new(SyncMode::BeatSync, bad_bpm, 120.0, 0.0, 0.0, 48_000, 0);
        assert!(matches!(
            solve_deck_sync(&req),
            Err(DjPlannerError::InvalidBpm { .. })
        ));
        assert!(compute_best_octave_fold(120.0, bad_bpm).is_err());
    }

    let mut req = DeckSyncRequest::new(SyncMode::BeatSync, 120.0, 120.0, 0.0, 0.0, 0, 0);
    assert!(matches!(
        solve_deck_sync(&req),
        Err(DjPlannerError::InvalidSampleRate(0))
    ));

    req.sample_rate = 48_000;
    req.master_phase_beats = f64::NAN;
    assert!(matches!(
        solve_deck_sync(&req),
        Err(DjPlannerError::InvalidPhase { .. })
    ));

    req.master_phase_beats = 0.0;
    req.max_nudge_ratio = 0.8;
    assert!(matches!(
        solve_deck_sync(&req),
        Err(DjPlannerError::InvalidParameter { .. })
    ));

    req.max_nudge_ratio = 0.06;
    req.beats_per_bar = 0;
    assert!(matches!(
        solve_deck_sync(&req),
        Err(DjPlannerError::InvalidParameter { .. })
    ));
}

#[test]
fn beat_sync_slip_return_and_master_arbitration() {
    let slip_sample =
        compute_slip_return_sample(100_000, 4.0, 120.0, 48_000, 1.0).expect("valid slip return");
    assert_eq!(slip_sample, 196_000);

    let slip_folded = compute_slip_return_sample(100_000, 4.0, 70.0, 48_000, 2.0)
        .expect("valid folded slip return");
    let expected = 100_000 + (4.0_f64 * 48_000.0 * 60.0 / 140.0).round() as u64;
    assert_eq!(slip_folded, expected);

    let candidates = vec![
        MasterClockCandidate {
            deck_id: "A".to_string(),
            is_playing: true,
            is_explicit_master: false,
            priority: 1,
        },
        MasterClockCandidate {
            deck_id: "B".to_string(),
            is_playing: true,
            is_explicit_master: true,
            priority: 0,
        },
    ];
    assert_eq!(arbitrate_master_deck(&candidates), Some("B".to_string()));
    assert_eq!(arbitrate_master_deck(&[]), None);
}

#[test]
fn beatgrid_variable_anchors_roundtrip() {
    let sr = 48_000_u32;
    let anchors = vec![
        BeatgridAnchor {
            sample_frame: 0,
            bpm_milli: 120_000,
            beats_per_bar: 4,
            beat_index_in_bar: 0,
        },
        BeatgridAnchor {
            sample_frame: 96_000,
            bpm_milli: 128_000,
            beats_per_bar: 4,
            beat_index_in_bar: 0,
        },
        BeatgridAnchor {
            sample_frame: 186_000,
            bpm_milli: 140_000,
            beats_per_bar: 4,
            beat_index_in_bar: 0,
        },
    ];

    for sample in [0_u64, 12_000, 48_000, 96_000, 141_000, 186_000, 250_000] {
        let beat = sample_to_continuous_beat(&anchors, sample, sr).expect("sample to beat");
        let back = continuous_beat_to_sample(&anchors, beat, sr).expect("beat to sample");
        let err = back.abs_diff(sample);
        assert!(
            err <= 1,
            "roundtrip error {err} samples for sample {sample}"
        );
        let beat_again = sample_to_continuous_beat(&anchors, back, sr).expect("beat again");
        assert!(
            (beat_again - beat).abs() <= 1e-4,
            "beat mismatch for sample {sample}: {beat} vs {beat_again}"
        );
    }

    let exact_beat_4 = sample_to_continuous_beat(&anchors, 96_000, sr).expect("anchor 1");
    assert!((exact_beat_4 - 4.0).abs() <= 1e-6);

    let exact_beat_8 = sample_to_continuous_beat(&anchors, 186_000, sr).expect("anchor 2");
    assert!((exact_beat_8 - 8.0).abs() <= 1e-6);
}

#[test]
fn transition_plans_all_four_styles_monotonic_and_bounded() {
    let styles = [
        TransitionStyle::BassSwap,
        TransitionStyle::EchoOut,
        TransitionStyle::StemAcapellaDrop,
        TransitionStyle::FilterSweep,
    ];

    for style in styles {
        let req = TransitionPlanRequest::new(style, 48_000, 126.0, 16, 48_000);
        let plan = build_transition_automation_plan(&req).expect("valid transition plan");
        assert_eq!(plan.keyframes.len(), 65);
        assert_eq!(plan.start_sample, 48_000);
        assert!(plan.end_sample > plan.start_sample);

        for pair in plan.keyframes.windows(2) {
            assert!(pair[1].sample_offset > pair[0].sample_offset);
            assert!(pair[1].beat_offset > pair[0].beat_offset);
        }

        for kf in &plan.keyframes {
            assert!((0.0..=1.0).contains(&kf.crossfader));
            for deck in [kf.outgoing, kf.incoming] {
                assert!((0.0..=1.0).contains(&deck.eq.low));
                assert!((0.0..=1.0).contains(&deck.eq.mid));
                assert!((0.0..=1.0).contains(&deck.eq.high));
                assert!((-1.0..=1.0).contains(&deck.color_filter));
                assert!((0.0..=1.0).contains(&deck.stems.drums));
                assert!((0.0..=1.0).contains(&deck.stems.bass));
                assert!((0.0..=1.0).contains(&deck.stems.vocals));
                assert!((0.0..=1.0).contains(&deck.stems.other));
                assert!((0.0..=1.0).contains(&deck.beat_fx_wet));
            }
        }
    }
}

#[test]
fn transition_plans_100x_byte_identical_determinism() {
    let styles = [
        TransitionStyle::BassSwap,
        TransitionStyle::EchoOut,
        TransitionStyle::StemAcapellaDrop,
        TransitionStyle::FilterSweep,
    ];

    for style in styles {
        let req = TransitionPlanRequest::new(style, 48_000, 128.0, 8, 96_000);
        let baseline_plan = build_transition_automation_plan(&req).expect("baseline plan");
        let baseline_json = plan_to_json(&baseline_plan).expect("baseline json");

        for _ in 0..100 {
            let plan = build_transition_automation_plan(&req).expect("repeat plan");
            let json = plan_to_json(&plan).expect("repeat json");
            assert_eq!(json.as_bytes(), baseline_json.as_bytes());
        }
    }
}

#[test]
fn transition_plan_invalid_inputs() {
    let mut req = TransitionPlanRequest::new(TransitionStyle::BassSwap, 0, 120.0, 8, 0);
    assert!(matches!(
        build_transition_automation_plan(&req),
        Err(DjPlannerError::InvalidSampleRate(0))
    ));

    req.sample_rate = 48_000;
    req.bpm = f64::NAN;
    assert!(matches!(
        build_transition_automation_plan(&req),
        Err(DjPlannerError::InvalidBpm { .. })
    ));

    req.bpm = 120.0;
    req.duration_beats = 0;
    assert!(matches!(
        build_transition_automation_plan(&req),
        Err(DjPlannerError::InvalidTransitionDuration { beats: 0 })
    ));

    req.duration_beats = 8;
    req.steps_per_beat = 0;
    assert!(matches!(
        build_transition_automation_plan(&req),
        Err(DjPlannerError::InvalidParameter { .. })
    ));
}

#[test]
fn set_cuesheet_analysis_and_exports_deterministic() {
    let k8a = CamelotKey::new(8, CamelotMode::MinorA).expect("8A");
    let k9a = CamelotKey::new(9, CamelotMode::MinorA).expect("9A");
    let k_clash = k9a.shift_semitones(-1);

    let tracks = vec![
        SetTrackEntry {
            track_id: "trk-01".to_string(),
            title: "Midnight, Groove".to_string(),
            artist: "DJ \"Alpha\"".to_string(),
            bpm: 140.0,
            key: k8a,
            duration_seconds: 180.0,
        },
        SetTrackEntry {
            track_id: "trk-02".to_string(),
            title: "Half Time Bounce".to_string(),
            artist: "Beta".to_string(),
            bpm: 70.0,
            key: k9a,
            duration_seconds: 210.0,
        },
        SetTrackEntry {
            track_id: "trk-03".to_string(),
            title: "Peak Energy".to_string(),
            artist: "Gamma".to_string(),
            bpm: 126.0,
            key: k_clash,
            duration_seconds: 200.0,
        },
    ];

    let report = analyze_set_cuesheet(&tracks).expect("valid set");
    assert_eq!(report.transitions.len(), 2);
    assert_eq!(report.transitions[0].octave_fold_factor, 2.0);
    assert_eq!(report.transitions[0].harmonic.score_0_to_100, 95);
    assert_eq!(
        report.transitions[0].recommended_style,
        TransitionStyle::BassSwap
    );
    assert!(
        report.transitions[1]
            .harmonic
            .recommended_key_shift_semitones
            != 0
    );

    let json_a = export_cuesheet_json(&report).expect("json a");
    let json_b = export_cuesheet_json(&report).expect("json b");
    assert_eq!(json_a.as_bytes(), json_b.as_bytes());

    let csv_a = export_cuesheet_csv(&report);
    let csv_b = export_cuesheet_csv(&report);
    assert_eq!(csv_a, csv_b);
    assert_eq!(csv_a.lines().count(), 3);
}

#[test]
fn set_cuesheet_invalid_inputs() {
    assert!(matches!(
        analyze_set_cuesheet(&[]),
        Err(DjPlannerError::EmptySet)
    ));

    let k8a = CamelotKey::new(8, CamelotMode::MinorA).expect("8A");
    let bad_tracks = vec![SetTrackEntry {
        track_id: " ".to_string(),
        title: "Empty".to_string(),
        artist: "None".to_string(),
        bpm: 120.0,
        key: k8a,
        duration_seconds: 120.0,
    }];
    assert!(matches!(
        analyze_set_cuesheet(&bad_tracks),
        Err(DjPlannerError::InvalidSetTrack { index: 0, .. })
    ));

    let bad_bpm = vec![SetTrackEntry {
        track_id: "trk-x".to_string(),
        title: "Bad".to_string(),
        artist: "None".to_string(),
        bpm: -120.0,
        key: k8a,
        duration_seconds: 120.0,
    }];
    assert!(matches!(
        analyze_set_cuesheet(&bad_bpm),
        Err(DjPlannerError::InvalidSetTrack { index: 0, .. })
    ));
}
