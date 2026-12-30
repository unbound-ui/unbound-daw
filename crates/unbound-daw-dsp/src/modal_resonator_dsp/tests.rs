use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::numeric_stability::count_subnormals_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    ExcitationKind, MODAL_MAX_MODES, MODAL_MAX_VOICES, ModalControlSnapshot, ModalGeometry,
    ModalResonatorEngine, ModalResonatorPatch, compute_mode_ratios, cylindrical_tube_mode_ratio,
};

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let mut engine = ModalResonatorEngine::new(48_000.0, RenderSeed::new(0x770_0001));
    let patch = ModalResonatorPatch {
        geometry: ModalGeometry::CircularMembrane,
        ..ModalResonatorPatch::default()
    };
    engine.apply_patch(patch);

    for i in 0..MODAL_MAX_VOICES {
        let note = 48 + (i as u8) * 2;
        engine.trigger_mallet_strike(note, 0.85, 0.7, 0.15 + 0.04 * (i as f32));
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let telemetry = assert_no_alloc(|| {
        let mut last = engine.process_block(&mut out_l, &mut out_r);
        engine.set_controls(ModalControlSnapshot {
            stiffness_x: 0.75,
            damping_y: 0.45,
            inharmonicity: 0.2,
            strike_pos: 0.35,
            pickup_left: 0.22,
            pickup_right: 0.78,
            mallet_hardness: 0.8,
        });
        for block in 0..16 {
            if block == 4 {
                engine.trigger_mallet_strike(72, 0.9, 0.85, 0.18);
            }
            if block == 8 {
                engine.note_off(48);
            }
            last = engine.process_block(&mut out_l, &mut out_r);
        }
        last
    });

    assert_eq!(telemetry.active_voices, MODAL_MAX_VOICES);
    assert!(telemetry.peak_level.is_finite());
    assert!(telemetry.peak_level > 1e-4);
}

#[test]
fn rt_chunked_vs_offline_determinism_parity() {
    let seed = RenderSeed::new(0x770_BEEF);
    let total_frames = BLOCK_FRAMES * 16;

    let setup = |engine: &mut ModalResonatorEngine| {
        engine.apply_patch(ModalResonatorPatch {
            geometry: ModalGeometry::ModalBar,
            marimba_tuning: 0.35,
            stiffness_x: 0.4,
            damping_y: 0.22,
            inharmonicity: 0.1,
            strike_pos: 0.21,
            pickup_left: 0.27,
            pickup_right: 0.73,
            mallet_hardness: 0.72,
            ..ModalResonatorPatch::default()
        });
        engine.trigger_mallet_strike(60, 0.9, 0.75, 0.21);
        engine.trigger_mallet_strike(67, 0.7, 0.55, 0.33);
        engine.set_controls(ModalControlSnapshot {
            stiffness_x: 0.65,
            damping_y: 0.38,
            inharmonicity: 0.18,
            strike_pos: 0.3,
            pickup_left: 0.24,
            pickup_right: 0.76,
            mallet_hardness: 0.8,
        });
    };

    let mut offline = ModalResonatorEngine::new(48_000.0, seed);
    setup(&mut offline);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline.process_block(&mut off_l, &mut off_r);

    let mut rt = ModalResonatorEngine::new(48_000.0, seed);
    setup(&mut rt);
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (start + BLOCK_FRAMES).min(total_frames);
        rt.process_block(&mut rt_l[start..end], &mut rt_r[start..end]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff
            .max((off_l[i] - rt_l[i]).abs())
            .max((off_r[i] - rt_r[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
}

#[test]
fn eigenmode_frequency_ratios_match_theory() {
    let mut ratios = [0.0_f32; MODAL_MAX_MODES];

    compute_mode_ratios(ModalGeometry::ModalBar, 0.0, 0.0, 0.0, &mut ratios);
    let expected_bar = [1.000_f32, 2.756, 5.404, 8.933, 13.344];
    for (idx, expected) in expected_bar.iter().enumerate() {
        assert!(
            (ratios[idx] - expected).abs() < 0.002,
            "ModalBar mode {idx}: got {}, expected {expected}",
            ratios[idx]
        );
    }

    compute_mode_ratios(ModalGeometry::ModalBar, 1.0, 0.0, 0.0, &mut ratios);
    assert!((ratios[0] - 1.0).abs() < 1e-5);
    assert!((ratios[1] - 4.0).abs() < 1e-5);
    assert!((ratios[2] - 10.0).abs() < 1e-5);

    compute_mode_ratios(ModalGeometry::ModalBar, 0.5, 0.0, 0.0, &mut ratios);
    assert!((ratios[1] - 0.5 * (2.756_539 + 4.0)).abs() < 0.002);
    assert!((ratios[2] - 0.5 * (5.403_918 + 10.0)).abs() < 0.002);

    compute_mode_ratios(ModalGeometry::CircularMembrane, 0.0, 0.0, 0.0, &mut ratios);
    let expected_mem = [1.000_f32, 1.593, 2.136, 2.295, 2.653, 2.917, 3.155];
    for (idx, expected) in expected_mem.iter().enumerate() {
        assert!(
            (ratios[idx] - expected).abs() < 0.002,
            "CircularMembrane mode {idx}: got {}, expected {expected}",
            ratios[idx]
        );
    }

    let b = 0.01_f32;
    for k in 1..=8 {
        let expected = (k as f32) * (1.0 + b * (k as f32) * (k as f32)).sqrt();
        let got = cylindrical_tube_mode_ratio(k, b);
        assert!((got - expected).abs() < 1e-5);
    }

    compute_mode_ratios(ModalGeometry::CylindricalTube, 0.0, 0.0, 0.5, &mut ratios);
    let b_eff = 0.5 * 0.02_f32;
    for (idx, &got) in ratios.iter().take(6).enumerate() {
        let k = (idx + 1) as f32;
        let expected = k * (1.0 + b_eff * k * k).sqrt();
        assert!((got - expected).abs() < 1e-4);
    }

    let mut plate_base = [0.0_f32; MODAL_MAX_MODES];
    let mut plate_stiff = [0.0_f32; MODAL_MAX_MODES];
    compute_mode_ratios(ModalGeometry::ChladniPlate, 0.0, 0.0, 0.0, &mut plate_base);
    compute_mode_ratios(ModalGeometry::ChladniPlate, 0.0, 0.8, 0.5, &mut plate_stiff);
    assert!((plate_base[0] - 1.0).abs() < 1e-5);
    assert!(plate_stiff[5] > plate_base[5]);
}

#[test]
fn high_frequency_stability_and_silence_convergence() {
    let mut engine = ModalResonatorEngine::new(16_000.0, RenderSeed::new(0x770_57AB));
    engine.apply_patch(ModalResonatorPatch {
        geometry: ModalGeometry::ModalBar,
        damping_y: 0.75,
        mallet_hardness: 1.0,
        ..ModalResonatorPatch::default()
    });
    engine.trigger_mallet_strike(127, 1.0, 1.0, 0.12);
    engine.trigger_mallet_strike(120, 1.0, 1.0, 0.88);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..800 {
        let telemetry = engine.process_block(&mut out_l, &mut out_r);
        assert!(telemetry.peak_level.is_finite());
        assert_eq!(count_subnormals_f32(&out_l), 0);
        assert_eq!(count_subnormals_f32(&out_r), 0);
        for (&l, &r) in out_l.iter().zip(out_r.iter()) {
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() <= 8.0 && r.abs() <= 8.0);
        }
    }

    let final_telemetry = engine.process_block(&mut out_l, &mut out_r);
    assert_eq!(final_telemetry.active_voices, 0);
    assert_eq!(final_telemetry.peak_level, 0.0);
    assert!(out_l.iter().all(|&s| s == 0.0));
    assert!(out_r.iter().all(|&s| s == 0.0));
}

#[test]
fn nan_inf_denormal_immunity_on_inputs() {
    let mut engine = ModalResonatorEngine::new(f32::NAN, RenderSeed::new(0x770_DEAD));
    engine.set_sample_rate(f32::INFINITY);
    engine.apply_patch(ModalResonatorPatch {
        geometry: ModalGeometry::CylindricalTube,
        excitation_kind: ExcitationKind::Pluck,
        marimba_tuning: f32::NAN,
        stiffness_x: f32::NEG_INFINITY,
        damping_y: f32::INFINITY,
        inharmonicity: f32::from_bits(1),
        strike_pos: f32::NAN,
        pickup_left: f32::INFINITY,
        pickup_right: f32::NEG_INFINITY,
        mallet_hardness: f32::NAN,
        release_damping: f32::NAN,
        master_gain: f32::INFINITY,
    });
    engine.set_controls(ModalControlSnapshot {
        stiffness_x: f32::NAN,
        damping_y: f32::NEG_INFINITY,
        inharmonicity: f32::INFINITY,
        strike_pos: f32::from_bits(1),
        pickup_left: f32::NAN,
        pickup_right: f32::NAN,
        mallet_hardness: f32::INFINITY,
    });
    engine.trigger_mallet_strike(60, 0.9, f32::NAN, f32::INFINITY);
    engine.note_on(64, f32::NAN);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        let telemetry = engine.process_block(&mut out_l, &mut out_r);
        assert!(telemetry.peak_level.is_finite());
        assert_eq!(count_subnormals_f32(&out_l), 0);
        assert_eq!(count_subnormals_f32(&out_r), 0);
        for &e in &telemetry.mode_energies {
            assert!(e.is_finite() && (0.0..=1.0).contains(&e));
        }
        for (&l, &r) in out_l.iter().zip(out_r.iter()) {
            assert!(l.is_finite() && r.is_finite());
        }
    }
}

#[test]
fn telemetry_mode_energies_range_and_monotonic_response() {
    let measure_tail_energy = |damping_y: f32, strike_pos: f32| -> [f32; MODAL_MAX_MODES] {
        let mut engine = ModalResonatorEngine::new(48_000.0, RenderSeed::new(0x770_7E1E));
        engine.apply_patch(ModalResonatorPatch {
            geometry: ModalGeometry::CylindricalTube,
            damping_y,
            strike_pos,
            mallet_hardness: 0.85,
            ..ModalResonatorPatch::default()
        });
        engine.trigger_mallet_strike(55, 0.95, 0.85, strike_pos);
        let mut out_l = [0.0_f32; BLOCK_FRAMES];
        let mut out_r = [0.0_f32; BLOCK_FRAMES];
        let mut telemetry = engine.process_block(&mut out_l, &mut out_r);
        for _ in 0..32 {
            telemetry = engine.process_block(&mut out_l, &mut out_r);
        }
        for &e in &telemetry.mode_energies {
            assert!((0.0..=1.0).contains(&e) && e.is_finite());
        }
        telemetry.mode_energies
    };

    let low_damp = measure_tail_energy(0.10, 0.18);
    let mid_damp = measure_tail_energy(0.45, 0.18);
    let high_damp = measure_tail_energy(0.85, 0.18);

    let sum_low: f32 = low_damp.iter().sum();
    let sum_mid: f32 = mid_damp.iter().sum();
    let sum_high: f32 = high_damp.iter().sum();
    assert!(sum_low > sum_mid && sum_mid > sum_high);

    let center_strike = measure_tail_energy(0.15, 0.50);
    let edge_strike = measure_tail_energy(0.15, 0.12);
    assert!(edge_strike[1] > center_strike[1] * 5.0);
}

#[test]
fn polyphony_16_voices_and_voice_stealing() {
    let mut engine = ModalResonatorEngine::new(48_000.0, RenderSeed::new(0x770_1616));
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for i in 0..MODAL_MAX_VOICES {
        engine.note_on(48 + i as u8, 0.8);
    }
    let tel_full = engine.process_block(&mut out_l, &mut out_r);
    assert_eq!(tel_full.active_voices, MODAL_MAX_VOICES);

    engine.note_on(84, 0.95);
    let tel_stolen = engine.process_block(&mut out_l, &mut out_r);
    assert_eq!(tel_stolen.active_voices, MODAL_MAX_VOICES);
    assert!(tel_stolen.peak_level.is_finite());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modal_resonator_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        for forbidden in global_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert_eq!(checked_files.len(), 6);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("eigenmodes.rs"));
    assert!(checked_files.contains("mallet_contact.rs"));
    assert!(checked_files.contains("mode_bank.rs"));
    assert!(checked_files.contains("voice.rs"));
    assert!(checked_files.contains("tests.rs"));
}
