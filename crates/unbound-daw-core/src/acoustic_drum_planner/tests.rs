use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::{
    ACDRUM_BESSEL_MODES, ACDRUM_PRESET_COUNT, ACDRUM_SPECTRUM_POINTS, CommercialDrumPreset,
    DrumPresetCategory, MicPropagationLink, ModalSpectrumPoint, SPEED_OF_SOUND_M_S,
    StudioPropagationPlan, Vec3Meters, commercial_acdrum_presets, evaluate_drum_modal_spectrum_64,
    find_acdrum_preset, presets_by_category, solve_studio_mic_propagation,
};

#[test]
fn propagation_delays_match_speed_of_sound_physics() {
    let sample_rate_hz = 48_000.0_f32;
    let plan: StudioPropagationPlan =
        solve_studio_mic_propagation(2.2, 1.2, 4.0, 2.8, 1, 0.7, sample_rate_hz);
    let kick_close: &MicPropagationLink = &plan.links[0][0];
    let kick_room: &MicPropagationLink = &plan.links[0][7];

    let expected_close_ms = kick_close.distance_m / SPEED_OF_SOUND_M_S * 1000.0;
    let expected_room_ms = kick_room.distance_m / SPEED_OF_SOUND_M_S * 1000.0;

    assert!(
        (kick_close.delay_ms - expected_close_ms).abs() < 1e-4,
        "kick close delay mismatch: got {}, expected {}",
        kick_close.delay_ms,
        expected_close_ms
    );
    assert!(
        (kick_room.delay_ms - expected_room_ms).abs() < 1e-4,
        "kick room delay mismatch: got {}, expected {}",
        kick_room.delay_ms,
        expected_room_ms
    );
    assert!(
        kick_room.delay_ms > kick_close.delay_ms + 5.0,
        "expected room delay ({}) to be significantly larger than kick close delay ({})",
        kick_room.delay_ms,
        kick_close.delay_ms
    );

    let expected_close_samples = kick_close.delay_ms * 0.001 * sample_rate_hz;
    let expected_room_samples = kick_room.delay_ms * 0.001 * sample_rate_hz;
    assert!(
        (kick_close.delay_samples - expected_close_samples).abs() <= 0.5,
        "kick close delay_samples mismatch: got {}, expected {}",
        kick_close.delay_samples,
        expected_close_samples
    );
    assert!(
        (kick_room.delay_samples - expected_room_samples).abs() <= 0.5,
        "kick room delay_samples mismatch: got {}, expected {}",
        kick_room.delay_samples,
        expected_room_samples
    );

    let overhead_link: &MicPropagationLink = &plan.links[0][6];
    assert!(overhead_link.distance_m > 0.15);
    let origin = Vec3Meters {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(origin.x, 0.0);
}

#[test]
fn increasing_room_distance_increases_delay_and_attenuates_gain() {
    let near = solve_studio_mic_propagation(2.2, 1.2, 2.0, 2.5, 1, 0.7, 48_000.0);
    let mid = solve_studio_mic_propagation(2.2, 1.2, 4.0, 2.5, 1, 0.7, 48_000.0);
    let far = solve_studio_mic_propagation(2.2, 1.2, 7.0, 2.5, 1, 0.7, 48_000.0);

    for piece_idx in 0..8 {
        let l_near = &near.links[piece_idx][7];
        let l_mid = &mid.links[piece_idx][7];
        let l_far = &far.links[piece_idx][7];

        assert!(
            l_near.delay_ms < l_mid.delay_ms && l_mid.delay_ms < l_far.delay_ms,
            "piece {piece_idx} room delay not strictly increasing: {}, {}, {}",
            l_near.delay_ms,
            l_mid.delay_ms,
            l_far.delay_ms
        );
        assert!(
            l_near.attenuation_linear > l_mid.attenuation_linear
                && l_mid.attenuation_linear > l_far.attenuation_linear,
            "piece {piece_idx} room attenuation not strictly decreasing: {}, {}, {}",
            l_near.attenuation_linear,
            l_mid.attenuation_linear,
            l_far.attenuation_linear
        );
    }
}

#[test]
fn propagation_solver_sanitizes_extreme_and_nan_inputs() {
    let extreme_cases = [
        (
            f32::NAN,
            f32::NAN,
            f32::NAN,
            f32::NAN,
            u8::MAX,
            f32::NAN,
            f32::NAN,
        ),
        (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            -5.0,
            99,
            f32::INFINITY,
            0.0,
        ),
        (-5.0, -5.0, -5.0, -5.0, 0, -5.0, -48_000.0),
    ];

    for (oh_h, oh_s, rm_d, rm_w, profile, bleed, sr) in extreme_cases {
        let plan = solve_studio_mic_propagation(oh_h, oh_s, rm_d, rm_w, profile, bleed, sr);
        assert!(plan.sample_rate_hz.is_finite() && plan.sample_rate_hz > 0.0);
        for (piece_idx, row) in plan.links.iter().enumerate() {
            for (mic_idx, link) in row.iter().enumerate() {
                assert!(link.distance_m.is_finite() && link.distance_m >= 0.15);
                assert!(link.delay_ms.is_finite() && link.delay_ms >= 0.0);
                assert!(link.delay_samples.is_finite() && link.delay_samples >= 0.0);
                assert!(link.attenuation_linear.is_finite() && link.attenuation_linear >= 0.0);
                assert!(
                    link.off_axis_lpf_hz.is_finite()
                        && (1800.0..=18_000.0).contains(&link.off_axis_lpf_hz),
                    "off_axis_lpf_hz out of range: {}",
                    link.off_axis_lpf_hz
                );
                let norm_bleed = plan.normalized_bleed_matrix[piece_idx][mic_idx];
                assert!(
                    norm_bleed.is_finite() && (0.0..=1.0).contains(&norm_bleed),
                    "normalized_bleed_matrix out of range: {norm_bleed}"
                );
            }
        }
    }
}

#[test]
fn modal_spectrum_64_is_logarithmically_monotonic_and_finite() {
    let cases = [
        (120.0_f32, 0u8, 0.35_f32, 0.25_f32, false),
        (1_200.0_f32, 3u8, 0.20_f32, 0.70_f32, true),
        (f32::NAN, u8::MAX, f32::INFINITY, f32::NEG_INFINITY, false),
        (f32::NEG_INFINITY, 99u8, f32::NAN, f32::INFINITY, true),
    ];

    for (tuning_hz, material, damping, strike_radius, is_cymbal) in cases {
        let points: [ModalSpectrumPoint; ACDRUM_SPECTRUM_POINTS] =
            evaluate_drum_modal_spectrum_64(tuning_hz, material, damping, strike_radius, is_cymbal);
        assert_eq!(points.len(), 64);
        assert!(
            (points[0].freq_hz - 30.0).abs() < 1e-2,
            "first freq_hz expected ~30.0, got {}",
            points[0].freq_hz
        );
        assert!(
            (points[points.len() - 1].freq_hz - 16_000.0).abs() < 1e-2,
            "last freq_hz expected ~16000.0, got {}",
            points[points.len() - 1].freq_hz
        );
        for (idx, point) in points.iter().enumerate() {
            assert!(point.freq_hz.is_finite());
            assert!(point.magnitude_db.is_finite());
            if idx > 0 {
                assert!(
                    point.freq_hz > points[idx - 1].freq_hz,
                    "freq_hz not strictly increasing at {idx}: {} <= {}",
                    point.freq_hz,
                    points[idx - 1].freq_hz
                );
            }
        }
    }
}

#[test]
fn strike_radius_edge_boosts_upper_modes_over_center() {
    let tuning_hz = 160.0_f32;
    let center = evaluate_drum_modal_spectrum_64(tuning_hz, 0, 0.35, 0.05, false);
    let edge = evaluate_drum_modal_spectrum_64(tuning_hz, 0, 0.35, 0.85, false);

    let fundamental_peak = |spectrum: &[ModalSpectrumPoint]| -> f32 {
        spectrum
            .iter()
            .filter(|p| p.freq_hz >= tuning_hz * 0.75 && p.freq_hz <= tuning_hz * 1.35)
            .map(|p| p.magnitude_db)
            .fold(f32::NEG_INFINITY, f32::max)
    };
    let upper_avg = |spectrum: &[ModalSpectrumPoint]| -> f32 {
        let (sum, count) = spectrum
            .iter()
            .filter(|p| p.freq_hz >= tuning_hz * 2.0)
            .fold((0.0_f32, 0usize), |(s, c), p| (s + p.magnitude_db, c + 1));
        assert!(count > 0);
        sum / count as f32
    };

    let center_ratio_db = upper_avg(&center) - fundamental_peak(&center);
    let edge_ratio_db = upper_avg(&edge) - fundamental_peak(&edge);
    assert!(
        edge_ratio_db > center_ratio_db,
        "edge strike upper-mode relative level ({edge_ratio_db} dB) must exceed center ({center_ratio_db} dB)"
    );
}

#[test]
fn shell_material_changes_resonant_character() {
    let maple_a = evaluate_drum_modal_spectrum_64(180.0, 0, 0.3, 0.5, false);
    let maple_b = evaluate_drum_modal_spectrum_64(180.0, 0, 0.3, 0.5, false);
    let brass = evaluate_drum_modal_spectrum_64(180.0, 3, 0.3, 0.5, false);
    let steel = evaluate_drum_modal_spectrum_64(180.0, 4, 0.3, 0.5, false);

    for idx in 0..ACDRUM_SPECTRUM_POINTS {
        assert_eq!(
            maple_a[idx].freq_hz.to_bits(),
            maple_b[idx].freq_hz.to_bits()
        );
        assert_eq!(
            maple_a[idx].magnitude_db.to_bits(),
            maple_b[idx].magnitude_db.to_bits()
        );
    }

    let high_avg = |spectrum: &[ModalSpectrumPoint]| -> f32 {
        let (sum, count) = spectrum
            .iter()
            .filter(|p| p.freq_hz >= 1_000.0)
            .fold((0.0_f32, 0usize), |(s, c), p| (s + p.magnitude_db, c + 1));
        assert!(count > 0);
        sum / count as f32
    };

    let maple_high = high_avg(&maple_a);
    let brass_high = high_avg(&brass);
    let steel_high = high_avg(&steel);

    assert!(
        brass_high > maple_high,
        "brass high average ({brass_high} dB) must exceed maple ({maple_high} dB)"
    );
    assert!(
        steel_high > maple_high,
        "steel high average ({steel_high} dB) must exceed maple ({maple_high} dB)"
    );
}

#[test]
fn preset_bank_has_exact_24_unique_presets_across_6_categories() {
    let presets: &[CommercialDrumPreset] = commercial_acdrum_presets();
    assert_eq!(ACDRUM_PRESET_COUNT, 24);
    assert_eq!(presets.len(), 24);

    let mut ids = BTreeSet::new();
    let mut category_counts: BTreeMap<DrumPresetCategory, usize> = BTreeMap::new();

    for preset in presets {
        assert!(ids.insert(preset.id), "duplicate preset id: {}", preset.id);
        let found = find_acdrum_preset(preset.id);
        assert!(
            found.is_some(),
            "missing preset via find_acdrum_preset: {}",
            preset.id
        );
        if let Some(item) = found {
            assert_eq!(item.id, preset.id);
        }
        *category_counts.entry(preset.category).or_insert(0) += 1;
    }

    assert_eq!(category_counts.len(), 6, "expected exactly 6 categories");

    let mut covered_ids = BTreeSet::new();
    for (&category, &count) in &category_counts {
        assert_eq!(count, 4, "each category must contain exactly 4 presets");
        let cat_presets = presets_by_category(category);
        assert_eq!(cat_presets.len(), 4);
        for preset in cat_presets {
            assert!(covered_ids.insert(preset.id));
        }
    }
    assert_eq!(covered_ids.len(), 24);
    assert!(find_acdrum_preset("nonexistent_acdrum_preset_id").is_none());
}

#[test]
fn preset_bank_all_parameters_within_physical_bounds() {
    let check_bound = |label: &str, id: &str, value: f32, low: f32, high: f32| {
        assert!(
            value.is_finite() && (low..=high).contains(&value),
            "preset {id} field {label} out of bounds [{low}, {high}]: {value}"
        );
    };

    for preset in commercial_acdrum_presets() {
        assert!(
            preset.shell_material_index <= 4,
            "preset {} invalid shell_material_index: {}",
            preset.id,
            preset.shell_material_index
        );
        assert!(
            preset.room_profile_index <= 3,
            "preset {} invalid room_profile_index: {}",
            preset.id,
            preset.room_profile_index
        );
        for &hz in &preset.tuning_hz {
            check_bound("tuning_hz", preset.id, hz, 35.0, 1200.0);
        }
        for &damp in &preset.damping {
            check_bound("damping", preset.id, damp, 0.0, 1.0);
        }
        for &rad in &preset.strike_radius {
            check_bound("strike_radius", preset.id, rad, 0.0, 1.0);
        }
        check_bound(
            "snare_wire_tension",
            preset.id,
            preset.snare_wire_tension,
            0.0,
            1.0,
        );
        check_bound(
            "snare_sympathetic_gain",
            preset.id,
            preset.snare_sympathetic_gain,
            0.0,
            1.0,
        );
        check_bound(
            "overhead_height_m",
            preset.id,
            preset.overhead_height_m,
            1.2,
            3.5,
        );
        check_bound(
            "overhead_spread_m",
            preset.id,
            preset.overhead_spread_m,
            0.3,
            2.4,
        );
        check_bound(
            "room_distance_m",
            preset.id,
            preset.room_distance_m,
            1.5,
            8.0,
        );
        check_bound("room_width_m", preset.id, preset.room_width_m, 0.8, 6.0);
        check_bound(
            "global_bleed_scale",
            preset.id,
            preset.global_bleed_scale,
            0.0,
            1.0,
        );
        check_bound("master_drive", preset.id, preset.master_drive, 0.0, 1.0);
    }
}

#[test]
fn preset_bank_names_and_descriptions_are_pure_chinese_and_non_empty() {
    let assert_pure_chinese = |label: &str, id: &str, text: &str| {
        assert!(
            !text.trim().is_empty(),
            "preset {id} {label} must not be empty"
        );
        assert!(
            text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "preset {id} {label} must contain Chinese characters: {text}"
        );
        assert!(
            !text.bytes().any(|b| b.is_ascii_alphabetic() || b == b'_'),
            "preset {id} {label} must not contain ASCII letters or underscores: {text}"
        );
    };

    let mut names = BTreeSet::new();
    for preset in commercial_acdrum_presets() {
        assert_pure_chinese("name_zh", preset.id, preset.name_zh);
        assert_pure_chinese("category_zh", preset.id, preset.category_zh);
        assert_pure_chinese("description_zh", preset.id, preset.description_zh);
        assert!(
            names.insert(preset.name_zh),
            "duplicate name_zh: {}",
            preset.name_zh
        );
    }
}

#[test]
fn bessel_modes_positive_and_all_presets_solve_cleanly() {
    assert_eq!(ACDRUM_BESSEL_MODES.len(), 8);
    for &mode in &ACDRUM_BESSEL_MODES {
        assert!(mode.is_finite() && mode > 0.0);
    }
    for preset in commercial_acdrum_presets() {
        let plan = solve_studio_mic_propagation(
            preset.overhead_height_m,
            preset.overhead_spread_m,
            preset.room_distance_m,
            preset.room_width_m,
            preset.room_profile_index,
            preset.global_bleed_scale,
            48_000.0,
        );
        assert!(plan.links[0][7].delay_ms > 0.0);
        assert!(plan.links[0][0].attenuation_linear.is_finite());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("acoustic_drum_planner");

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok(), "failed to read {}", dir.display());
    let Ok(entries) = entries else {
        return;
    };

    let mut rs_files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            rs_files.push(path);
        }
    }
    rs_files.sort();

    assert!(
        rs_files.len() >= 5,
        "expected at least 5 .rs files in {}, found {}",
        dir.display(),
        rs_files.len()
    );

    let all_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    for path in rs_files {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok(), "failed to read {}", path.display());
        let Ok(content) = content_res else {
            return;
        };

        for token in all_forbidden {
            assert!(
                !content.contains(token),
                "forbidden token {token:?} found in {}",
                path.display()
            );
        }

        if file_name != "tests.rs" {
            for token in prod_forbidden {
                assert!(
                    !content.contains(token),
                    "forbidden production token {token:?} found in {}",
                    path.display()
                );
            }
        }
    }
}
