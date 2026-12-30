use std::collections::BTreeSet;
use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::fs;
use std::path::Path;

use super::{
    AnalogFilterPresetCategory, COMMERCIAL_ANAFILT_PRESET_COUNT, COMMERCIAL_ANAFILT_PRESETS,
    PLANNER_MOD_PREVIEW_POINTS, PLANNER_NODE_COUNT, PLANNER_RESPONSE_BINS, PLANNER_STEP_COUNT,
    PlannerCircuitModel, PlannerFilterNode, PlannerLfoWaveform, PlannerResponseMode,
    PlannerRoutingTopology, analog_filter_presets_by_category, commercial_analog_filter_presets,
    evaluate_filterbank_response_128, evaluate_vowel_formants, find_analog_filter_preset_by_id,
    predict_modulation_preview_64,
};

fn single_node(
    circuit: PlannerCircuitModel,
    response: PlannerResponseMode,
    cutoff_hz: f64,
    resonance: f64,
) -> [PlannerFilterNode; PLANNER_NODE_COUNT] {
    let mut nodes = [PlannerFilterNode::bypassed(); PLANNER_NODE_COUNT];
    nodes[0] = PlannerFilterNode {
        enabled: true,
        circuit,
        response,
        cutoff_hz,
        resonance,
        sem_morph: 0.0,
        vowel_morph: 0.0,
        gain_db: 0.0,
    };
    nodes
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn response_grid_is_strictly_monotonic_20hz_to_20khz_and_finite() {
    let sample_rates = [44_100.0, 48_000.0, 96_000.0];
    let pi_f32 = PI as f32;

    for fs in sample_rates {
        for circuit in PlannerCircuitModel::ALL {
            let nodes = single_node(circuit, PlannerResponseMode::LowPass, 1_200.0, 0.35);
            for routing in PlannerRoutingTopology::ALL {
                let plan = evaluate_filterbank_response_128(routing, &nodes, 0.0, fs);
                assert!((plan.sample_rate_hz - fs).abs() <= 1e-9);
                assert!((plan.freqs_hz[0] - 20.0).abs() <= 1e-4);
                assert!((plan.freqs_hz[PLANNER_RESPONSE_BINS - 1] - 20_000.0).abs() <= 1e-2);

                for pair in plan.freqs_hz.windows(2) {
                    assert!(pair[0].is_finite() && pair[1].is_finite());
                    assert!(pair[1] > pair[0]);
                }

                for bin in 0..PLANNER_RESPONSE_BINS {
                    let mag = plan.combined_mag_db[bin];
                    let phase = plan.combined_phase_rad[bin];
                    assert!(mag.is_finite());
                    assert!((-60.0..=36.0).contains(&mag));
                    assert!(phase.is_finite());
                    assert!((-pi_f32..=pi_f32).contains(&phase));
                    for node_mags in &plan.node_mag_db {
                        let node_mag = node_mags[bin];
                        assert!(node_mag.is_finite());
                        assert!((-60.0..=36.0).contains(&node_mag));
                    }
                }
            }
        }
    }
}

#[test]
fn moog_ladder_and_sem_lowpass_cutoff_attenuation_matches_theory_le_1e6() {
    let fs = 48_000.0;
    let fc = 20.0_f64 * 1000.0_f64.powf(64.0 / 127.0);

    let sem_nodes = single_node(
        PlannerCircuitModel::SemStateVariable,
        PlannerResponseMode::LowPass,
        fc,
        0.0,
    );
    let sem_plan =
        evaluate_filterbank_response_128(PlannerRoutingTopology::Serial, &sem_nodes, 0.0, fs);
    let sem_expected_db = 20.0 * FRAC_1_SQRT_2.log10();
    let sem_actual_db = f64::from(sem_plan.combined_mag_db[64]);
    assert!(
        (sem_actual_db - sem_expected_db).abs() <= 1e-6,
        "sem cutoff db mismatch: actual={sem_actual_db} expected={sem_expected_db}"
    );

    let sem_pass_nodes = single_node(
        PlannerCircuitModel::SemStateVariable,
        PlannerResponseMode::LowPass,
        10_000.0,
        0.0,
    );
    let sem_pass_plan =
        evaluate_filterbank_response_128(PlannerRoutingTopology::Serial, &sem_pass_nodes, 0.0, fs);
    assert!(f64::from(sem_pass_plan.combined_mag_db[0]).abs() <= 1e-6);

    let moog_nodes = single_node(
        PlannerCircuitModel::MoogLadder24,
        PlannerResponseMode::LowPass,
        fc,
        0.0,
    );
    let moog_plan =
        evaluate_filterbank_response_128(PlannerRoutingTopology::Serial, &moog_nodes, 0.0, fs);
    let moog_expected_db = 20.0 * 0.25_f64.log10();
    let moog_actual_db = f64::from(moog_plan.combined_mag_db[64]);
    assert!(
        (moog_actual_db - moog_expected_db).abs() <= 1e-6,
        "moog cutoff db mismatch: actual={moog_actual_db} expected={moog_expected_db}"
    );
}

#[test]
fn serial_and_parallel_routing_combine_distinct_transfer_functions() {
    let mut nodes = [PlannerFilterNode::bypassed(); PLANNER_NODE_COUNT];
    nodes[0] = PlannerFilterNode {
        enabled: true,
        circuit: PlannerCircuitModel::MoogLadder24,
        response: PlannerResponseMode::LowPass,
        cutoff_hz: 800.0,
        resonance: 0.2,
        sem_morph: 0.0,
        vowel_morph: 0.0,
        gain_db: 0.0,
    };
    nodes[1] = PlannerFilterNode {
        enabled: true,
        circuit: PlannerCircuitModel::SemStateVariable,
        response: PlannerResponseMode::HighPass,
        cutoff_hz: 1_200.0,
        resonance: 0.2,
        sem_morph: 0.0,
        vowel_morph: 0.0,
        gain_db: 0.0,
    };

    let serial =
        evaluate_filterbank_response_128(PlannerRoutingTopology::Serial, &nodes, 0.0, 48_000.0);
    let parallel =
        evaluate_filterbank_response_128(PlannerRoutingTopology::Parallel, &nodes, 0.0, 48_000.0);
    let dual = evaluate_filterbank_response_128(
        PlannerRoutingTopology::DualStereoSplit,
        &nodes,
        0.0,
        48_000.0,
    );
    let mid_side = evaluate_filterbank_response_128(
        PlannerRoutingTopology::MidSideMatrix,
        &nodes,
        0.0,
        48_000.0,
    );

    let mut max_serial_parallel_diff = 0.0_f32;
    for bin in 0..PLANNER_RESPONSE_BINS {
        assert!(serial.combined_mag_db[bin].is_finite());
        assert!(parallel.combined_mag_db[bin].is_finite());
        assert!(dual.combined_mag_db[bin].is_finite());
        assert!(mid_side.combined_mag_db[bin].is_finite());
        let diff = (serial.combined_mag_db[bin] - parallel.combined_mag_db[bin]).abs();
        if diff > max_serial_parallel_diff {
            max_serial_parallel_diff = diff;
        }
    }

    assert!(max_serial_parallel_diff > 1.0);
}

#[test]
fn vowel_formant_interpolation_is_continuous_monotonic_and_nyquist_safe() {
    let sample_rates = [8_000.0, 44_100.0, 48_000.0, 96_000.0];
    let steps = 80usize;

    for fs in sample_rates {
        let nyquist_cap = 0.45 * fs;
        let mut prev = evaluate_vowel_formants(0.0, fs);
        assert!(prev.f1_hz.is_finite() && prev.f2_hz.is_finite() && prev.f3_hz.is_finite());
        assert!(prev.f1_hz < prev.f2_hz);
        assert!(prev.f2_hz < prev.f3_hz);
        assert!(prev.f3_hz <= nyquist_cap + 1e-9);

        for idx in 1..=steps {
            let morph = 4.0 * (idx as f64 / steps as f64);
            let curr = evaluate_vowel_formants(morph, fs);
            assert!(curr.f1_hz.is_finite() && curr.f2_hz.is_finite() && curr.f3_hz.is_finite());
            assert!(curr.q1.is_finite() && curr.q2.is_finite() && curr.q3.is_finite());
            assert!(curr.q1 > 0.0 && curr.q2 > 0.0 && curr.q3 > 0.0);
            for g in curr.gain_db {
                assert!(g.is_finite());
            }
            assert!(curr.f1_hz < curr.f2_hz);
            assert!(curr.f2_hz < curr.f3_hz);
            assert!(curr.f3_hz <= nyquist_cap + 1e-9);
            assert!((curr.f1_hz - prev.f1_hz).abs() < 250.0);
            assert!((curr.f2_hz - prev.f2_hz).abs() < 400.0);
            assert!((curr.f3_hz - prev.f3_hz).abs() < 400.0);
            prev = curr;
        }
    }

    let degenerate_cases = [
        (f64::NAN, 48_000.0),
        (-10.0, 48_000.0),
        (99.0, 48_000.0),
        (1.5, 0.0),
        (1.5, f64::NAN),
    ];
    for (morph, fs) in degenerate_cases {
        let triplet = evaluate_vowel_formants(morph, fs);
        assert!(
            triplet.f1_hz.is_finite() && triplet.f2_hz.is_finite() && triplet.f3_hz.is_finite()
        );
        assert!(triplet.q1.is_finite() && triplet.q2.is_finite() && triplet.q3.is_finite());
        assert!(triplet.f1_hz < triplet.f2_hz);
        assert!(triplet.f2_hz < triplet.f3_hz);
    }
}

#[test]
fn modulation_preview_64_bounded_and_deterministic_for_all_waveforms() {
    let steps: [f32; PLANNER_STEP_COUNT] = [
        0.0, 0.25, 0.5, 0.75, 1.0, 0.5, -0.25, -0.75, -1.0, -0.5, 0.0, 0.4, 0.8, 0.2, -0.4, -0.8,
    ];
    let mut trajectories = [[0.0_f32; PLANNER_MOD_PREVIEW_POINTS]; 5];

    for (idx, waveform) in PlannerLfoWaveform::ALL.into_iter().enumerate() {
        let lfo_only = predict_modulation_preview_64(waveform, 0.85, false, 0.0, 8, 0.2, &steps);
        let with_seq = predict_modulation_preview_64(waveform, 0.6, true, 0.5, 12, 0.35, &steps);
        assert_eq!(lfo_only.len(), PLANNER_MOD_PREVIEW_POINTS);
        for point in lfo_only.into_iter().chain(with_seq) {
            assert!(point.is_finite());
            assert!((-1.0..=1.0).contains(&point));
        }
        trajectories[idx] = lfo_only;
    }

    for i in 0..trajectories.len() {
        for j in (i + 1)..trajectories.len() {
            assert_ne!(trajectories[i], trajectories[j]);
        }
    }

    let deg_nan = predict_modulation_preview_64(
        PlannerLfoWaveform::Sine,
        f64::NAN,
        true,
        f64::NAN,
        0,
        f64::NAN,
        &steps,
    );
    let deg_steps = predict_modulation_preview_64(
        PlannerLfoWaveform::Triangle,
        1.0,
        true,
        1.0,
        99,
        2.0,
        &steps,
    );
    for point in deg_nan.into_iter().chain(deg_steps) {
        assert!(point.is_finite());
        assert!((-1.0..=1.0).contains(&point));
    }
}

#[test]
fn preset_bank_24_unique_valid_covers_all_categories_and_pure_zh() {
    let presets = commercial_analog_filter_presets();
    assert_eq!(presets.len(), COMMERCIAL_ANAFILT_PRESET_COUNT);
    assert_eq!(
        COMMERCIAL_ANAFILT_PRESETS.len(),
        COMMERCIAL_ANAFILT_PRESET_COUNT
    );

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut circuits = BTreeSet::new();
    let mut routings = BTreeSet::new();
    let mut responses = BTreeSet::new();
    let mut waveforms = BTreeSet::new();

    for preset in presets {
        assert!(preset.id < COMMERCIAL_ANAFILT_PRESET_COUNT as u16);
        assert!(ids.insert(preset.id));
        assert!(names.insert(preset.name_zh));
        assert!(find_analog_filter_preset_by_id(preset.id).is_some());

        assert!(!preset.name_zh.is_empty());
        assert!(!preset.summary_zh.is_empty());
        assert!(contains_cjk(preset.name_zh));
        assert!(contains_cjk(preset.summary_zh));
        assert!(!preset.name_zh.bytes().any(|b| b.is_ascii_alphabetic()));
        assert!(!preset.summary_zh.bytes().any(|b| b.is_ascii_alphabetic()));

        assert!(preset.cutoff_hz.is_finite() && (20.0..=20_000.0).contains(&preset.cutoff_hz));
        assert!(preset.resonance.is_finite() && (0.0..=0.99).contains(&preset.resonance));
        assert!(preset.drive_db.is_finite() && (0.0..=24.0).contains(&preset.drive_db));
        assert!(
            preset.feedback_amount.is_finite() && (-0.85..=0.85).contains(&preset.feedback_amount)
        );
        assert!(preset.vowel_morph.is_finite() && (0.0..=4.0).contains(&preset.vowel_morph));
        assert!(preset.env_depth.is_finite() && (-1.0..=1.0).contains(&preset.env_depth));
        assert!(preset.lfo_rate_hz.is_finite() && (0.05..=20.0).contains(&preset.lfo_rate_hz));
        assert!(preset.lfo_depth.is_finite() && (-1.0..=1.0).contains(&preset.lfo_depth));
        assert!(preset.step_depth.is_finite() && (-1.0..=1.0).contains(&preset.step_depth));
        assert!(preset.dry_wet_mix.is_finite() && (0.0..=1.0).contains(&preset.dry_wet_mix));
        for step in preset.steps {
            assert!(step.is_finite() && (-1.0..=1.0).contains(&step));
        }

        circuits.insert(preset.primary_circuit);
        routings.insert(preset.routing);
        responses.insert(preset.primary_response);
        waveforms.insert(preset.lfo_waveform);
    }

    for category in AnalogFilterPresetCategory::ALL {
        let matched = analog_filter_presets_by_category(category);
        assert_eq!(matched.len(), 4);
    }

    assert_eq!(circuits.len(), PlannerCircuitModel::ALL.len());
    assert_eq!(routings.len(), PlannerRoutingTopology::ALL.len());
    assert_eq!(responses.len(), PlannerResponseMode::ALL.len());
    assert_eq!(waveforms.len(), PlannerLfoWaveform::ALL.len());
    assert!(find_analog_filter_preset_by_id(COMMERCIAL_ANAFILT_PRESET_COUNT as u16).is_none());
}

#[test]
fn deterministic_repeat_execution_bit_exact() {
    let nodes = single_node(
        PlannerCircuitModel::DiodeLadder303,
        PlannerResponseMode::BandPass,
        920.0,
        0.55,
    );
    let r1 = evaluate_filterbank_response_128(
        PlannerRoutingTopology::MidSideMatrix,
        &nodes,
        0.25,
        48_000.0,
    );
    let r2 = evaluate_filterbank_response_128(
        PlannerRoutingTopology::MidSideMatrix,
        &nodes,
        0.25,
        48_000.0,
    );

    for bin in 0..PLANNER_RESPONSE_BINS {
        assert_eq!(r1.freqs_hz[bin].to_bits(), r2.freqs_hz[bin].to_bits());
        assert_eq!(
            r1.combined_mag_db[bin].to_bits(),
            r2.combined_mag_db[bin].to_bits()
        );
        assert_eq!(
            r1.combined_phase_rad[bin].to_bits(),
            r2.combined_phase_rad[bin].to_bits()
        );
        for node_idx in 0..PLANNER_NODE_COUNT {
            assert_eq!(
                r1.node_mag_db[node_idx][bin].to_bits(),
                r2.node_mag_db[node_idx][bin].to_bits()
            );
        }
    }

    let v1 = evaluate_vowel_formants(2.35, 48_000.0);
    let v2 = evaluate_vowel_formants(2.35, 48_000.0);
    assert_eq!(v1.f1_hz.to_bits(), v2.f1_hz.to_bits());
    assert_eq!(v1.f2_hz.to_bits(), v2.f2_hz.to_bits());
    assert_eq!(v1.f3_hz.to_bits(), v2.f3_hz.to_bits());
    assert_eq!(v1.q1.to_bits(), v2.q1.to_bits());
    assert_eq!(v1.q2.to_bits(), v2.q2.to_bits());
    assert_eq!(v1.q3.to_bits(), v2.q3.to_bits());
    for idx in 0..3 {
        assert_eq!(v1.gain_db[idx].to_bits(), v2.gain_db[idx].to_bits());
    }

    let steps = [0.1_f32; PLANNER_STEP_COUNT];
    let m1 = predict_modulation_preview_64(
        PlannerLfoWaveform::SampleHold,
        0.75,
        true,
        0.4,
        16,
        0.25,
        &steps,
    );
    let m2 = predict_modulation_preview_64(
        PlannerLfoWaveform::SampleHold,
        0.75,
        true,
        0.4,
        16,
        0.25,
        &steps,
    );
    for idx in 0..PLANNER_MOD_PREVIEW_POINTS {
        assert_eq!(m1[idx].to_bits(), m2[idx].to_bits());
    }
}

#[test]
fn degenerate_inputs_and_extreme_feedback_remain_finite() {
    let nodes = [
        PlannerFilterNode {
            enabled: true,
            circuit: PlannerCircuitModel::Ms20SallenKey,
            response: PlannerResponseMode::Notch,
            cutoff_hz: f64::NAN,
            resonance: 99.0,
            sem_morph: -5.0,
            vowel_morph: f64::INFINITY,
            gain_db: 120.0,
        },
        PlannerFilterNode {
            enabled: true,
            circuit: PlannerCircuitModel::TripleFormantVowel,
            response: PlannerResponseMode::BandPass,
            cutoff_hz: -50.0,
            resonance: f64::NEG_INFINITY,
            sem_morph: f64::NAN,
            vowel_morph: 99.0,
            gain_db: -120.0,
        },
        PlannerFilterNode::bypassed(),
        PlannerFilterNode::bypassed(),
    ];

    for feedback in [-10.0, 0.0, 1.0, 10.0, f64::NAN] {
        let plan = evaluate_filterbank_response_128(
            PlannerRoutingTopology::Serial,
            &nodes,
            feedback,
            f64::NAN,
        );
        for bin in 0..PLANNER_RESPONSE_BINS {
            assert!(plan.freqs_hz[bin].is_finite());
            assert!(plan.combined_mag_db[bin].is_finite());
            assert!(plan.combined_phase_rad[bin].is_finite());
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("analog_filterbank_planner");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok(), "missing module directory: {dir:?}");
    let Ok(read_dir) = entries else {
        return;
    };

    let forbidden_all = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let forbidden_prod = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    let mut checked_files = 0usize;
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok(), "failed to read {path:?}");
        let Ok(content) = content_res else {
            continue;
        };

        for token in forbidden_all {
            assert!(
                !content.contains(token),
                "forbidden token found in {path:?}"
            );
        }
        if !is_tests {
            for token in forbidden_prod {
                assert!(
                    !content.contains(token),
                    "forbidden prod token found in {path:?}"
                );
            }
        }
    }

    assert!(
        checked_files >= 6,
        "expected at least 6 .rs files, checked {checked_files}"
    );
}
