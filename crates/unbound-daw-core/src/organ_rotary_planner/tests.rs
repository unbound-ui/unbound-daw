use std::collections::{BTreeMap, BTreeSet};

use super::{
    COMMERCIAL_ORGAN_PRESET_COUNT, OrganPresetCategory, PLANNER_CURVE_POINTS,
    PLANNER_DRAWBAR_COUNT, PLANNER_KINEMATICS_STEPS, PLANNER_TONEWHEEL_COUNT, PlannerRotarySpeed,
    PlannerTonewheelTemperament, commercial_organ_presets, compute_tonewheel_table,
    evaluate_tube_crossover_curves, map_key_drawbar_wheels, predict_rotary_kinematics,
};

#[test]
fn tonewheel_table_91_wheels_monotonic_and_equal_accuracy_le_1e6() {
    let table = compute_tonewheel_table(PlannerTonewheelTemperament::ModernEqual);
    assert_eq!(table.len(), PLANNER_TONEWHEEL_COUNT);

    let mut prev_hz = 0.0_f64;
    for (idx, spec) in table.iter().enumerate() {
        assert_eq!(usize::from(spec.wheel_index), idx);
        let expected_note = 24_u8 + spec.wheel_index;
        assert_eq!(spec.nominal_midi_note, expected_note);
        let exact_hz = 440.0_f64 * 2.0_f64.powf((f64::from(expected_note) - 69.0) / 12.0);
        let err = (spec.frequency_hz - exact_hz).abs();
        assert!(err <= 1.0e-6, "wheel {} error {} exceeded 1e-6", idx, err);
        assert_eq!(spec.cents_offset_from_equal, 0.0);
        assert!(spec.frequency_hz.is_finite() && spec.frequency_hz > prev_hz);
        prev_hz = spec.frequency_hz;
    }
}

#[test]
fn vintage_gear_ratio_deviates_within_authentic_cents_band() {
    let vintage = compute_tonewheel_table(PlannerTonewheelTemperament::VintageGearRatio);
    let equal = compute_tonewheel_table(PlannerTonewheelTemperament::ModernEqual);

    let mut prev_hz = 0.0_f64;
    let mut non_zero_count = 0usize;
    for idx in 0..PLANNER_TONEWHEEL_COUNT {
        let v = vintage[idx];
        let e = equal[idx];
        assert_eq!(v.wheel_index, e.wheel_index);
        assert_eq!(v.nominal_midi_note, e.nominal_midi_note);
        assert!(v.frequency_hz.is_finite() && v.frequency_hz > prev_hz);
        prev_hz = v.frequency_hz;

        let recomputed_cents = 1200.0 * (v.frequency_hz / e.frequency_hz).log2();
        assert!((v.cents_offset_from_equal - recomputed_cents).abs() <= 1.0e-9);
        assert!(
            v.cents_offset_from_equal.abs() <= 1.2,
            "wheel {} cents {} out of +-1.2 band",
            idx,
            v.cents_offset_from_equal
        );
        if v.nominal_midi_note % 12 == 9 {
            assert!(v.cents_offset_from_equal.abs() <= 1.0e-9);
        } else if v.cents_offset_from_equal.abs() > 0.01 {
            non_zero_count += 1;
        }
    }
    assert!(non_zero_count > 60);
}

#[test]
fn high_and_low_keys_trigger_authentic_foldback_within_91_wheels() {
    let full = [8_u8; PLANNER_DRAWBAR_COUNT];

    for midi_note in 0_u8..=127 {
        let mapped = map_key_drawbar_wheels(midi_note, full);
        assert_eq!(mapped.len(), PLANNER_DRAWBAR_COUNT);
        for (i, item) in mapped.iter().enumerate() {
            assert_eq!(usize::from(item.drawbar_index), i);
            assert!(usize::from(item.wheel_index) < PLANNER_TONEWHEEL_COUNT);
            assert!((item.harmonic_gain - 1.0).abs() <= 1.0e-6);
        }
    }

    let low = map_key_drawbar_wheels(30, full);
    assert!(low[0].folded_back);
    assert!(usize::from(low[0].wheel_index) < PLANNER_TONEWHEEL_COUNT);

    let c6 = map_key_drawbar_wheels(84, full);
    assert!(c6[7].folded_back);
    assert!(c6[8].folded_back);

    let c7 = map_key_drawbar_wheels(96, full);
    assert!(c7[6].folded_back);
    assert!(c7[7].folded_back);
    assert!(c7[8].folded_back);
    assert!(usize::from(c7[8].wheel_index) < PLANNER_TONEWHEEL_COUNT);

    let c4 = map_key_drawbar_wheels(60, [8, 0, 8, 4, 0, 2, 0, 1, 9]);
    assert!(c4.iter().all(|m| !m.folded_back));
    assert_eq!(c4[1].harmonic_gain, 0.0);
    assert!(c4[7].harmonic_gain > 0.0 && c4[7].harmonic_gain < c4[5].harmonic_gain);
    assert!(c4[5].harmonic_gain < c4[3].harmonic_gain);
    assert!(c4[3].harmonic_gain < c4[0].harmonic_gain);
    assert!((c4[8].harmonic_gain - 1.0).abs() <= 1.0e-6);
}

#[test]
fn rotary_kinematics_horn_accelerates_faster_than_drum_with_valid_doppler() {
    let plan = predict_rotary_kinematics(
        40.0,
        40.0,
        PlannerRotarySpeed::TremoloFast,
        40.0,
        400.0,
        40.0,
        342.0,
        0.9,
        3.2,
        6.0,
    );
    assert_eq!(plan.target_speed, PlannerRotarySpeed::TremoloFast);
    assert_eq!(plan.points.len(), PLANNER_KINEMATICS_STEPS);
    assert!(plan.horn_max_doppler_cents.is_finite() && plan.horn_max_doppler_cents > 20.0);
    assert!(plan.drum_max_doppler_cents.is_finite() && plan.drum_max_doppler_cents > 15.0);

    let mid = &plan.points[10];
    let horn_progress = (mid.horn_rpm - 40.0) / (400.0 - 40.0);
    let drum_progress = (mid.drum_rpm - 40.0) / (342.0 - 40.0);
    assert!(
        horn_progress > drum_progress + 0.25,
        "expected horn to accelerate faster: horn={} drum={}",
        horn_progress,
        drum_progress
    );

    let mut prev_t = -1.0_f32;
    let mut prev_horn = 0.0_f32;
    let mut prev_drum = 0.0_f32;
    for pt in &plan.points {
        assert!(pt.time_sec > prev_t && pt.time_sec.is_finite());
        assert!(pt.horn_rpm >= prev_horn && pt.horn_rpm.is_finite());
        assert!(pt.drum_rpm >= prev_drum && pt.drum_rpm.is_finite());
        assert!(pt.horn_doppler_cents_peak.is_finite() && pt.horn_doppler_cents_peak >= 0.0);
        assert!(pt.drum_doppler_cents_peak.is_finite() && pt.drum_doppler_cents_peak >= 0.0);
        prev_t = pt.time_sec;
        prev_horn = pt.horn_rpm;
        prev_drum = pt.drum_rpm;
    }

    let brake = predict_rotary_kinematics(
        f32::NAN,
        f32::INFINITY,
        PlannerRotarySpeed::BrakeStop,
        40.0,
        400.0,
        40.0,
        342.0,
        f32::NAN,
        -1.0,
        f32::INFINITY,
    );
    assert!(brake.horn_max_doppler_cents.is_finite());
    assert!(brake.drum_max_doppler_cents.is_finite());
    assert!(
        brake
            .points
            .iter()
            .all(|p| p.horn_rpm.is_finite() && p.drum_rpm.is_finite())
    );
}

#[test]
fn tube_and_lr4_crossover_curves_hit_minus_6db_at_crossover_and_stay_finite() {
    let curves = evaluate_tube_crossover_curves(12.0, 800.0);
    assert_eq!(curves.transfer_in.len(), PLANNER_CURVE_POINTS);
    assert_eq!(curves.transfer_out.len(), PLANNER_CURVE_POINTS);
    assert_eq!(curves.freq_hz.len(), PLANNER_CURVE_POINTS);

    for i in 0..PLANNER_CURVE_POINTS {
        assert!(curves.transfer_in[i].is_finite());
        assert!(curves.transfer_out[i].is_finite() && curves.transfer_out[i].abs() <= 1.2);
        assert!(curves.freq_hz[i].is_finite() && curves.freq_hz[i] > 0.0);
        assert!(curves.horn_hp_db[i].is_finite());
        assert!(curves.drum_lp_db[i].is_finite());
        if i > 0 {
            assert!(curves.transfer_in[i] > curves.transfer_in[i - 1]);
            assert!(curves.transfer_out[i] > curves.transfer_out[i - 1]);
            assert!(curves.freq_hz[i] > curves.freq_hz[i - 1]);
        }

        let hp_lin = 10.0_f32.powf(curves.horn_hp_db[i] / 20.0);
        let lp_lin = 10.0_f32.powf(curves.drum_lp_db[i] / 20.0);
        assert!(
            ((hp_lin + lp_lin) - 1.0).abs() <= 1.0e-3,
            "LR4 sum not flat at idx {} ({} Hz): hp={} lp={}",
            i,
            curves.freq_hz[i],
            hp_lin,
            lp_lin
        );
    }

    let fc_idx = curves
        .freq_hz
        .iter()
        .position(|&f| (f - 800.0).abs() <= 1.0e-3);
    assert!(fc_idx.is_some());
    if let Some(idx) = fc_idx {
        let expected_db = 20.0_f32 * 0.5_f32.log10();
        assert!((curves.horn_hp_db[idx] - expected_db).abs() <= 0.01);
        assert!((curves.drum_lp_db[idx] - expected_db).abs() <= 0.01);
    }

    let max_drive = evaluate_tube_crossover_curves(24.0, 1000.0);
    for i in 1..PLANNER_CURVE_POINTS {
        assert!(max_drive.transfer_out[i] > max_drive.transfer_out[i - 1]);
    }

    let sanitized = evaluate_tube_crossover_curves(f32::NAN, f32::INFINITY);
    assert!(sanitized.transfer_out.iter().all(|v| v.is_finite()));
    assert!(sanitized.horn_hp_db.iter().all(|v| v.is_finite()));
    assert!(sanitized.drum_lp_db.iter().all(|v| v.is_finite()));
}

#[test]
fn preset_bank_24_unique_valid_and_pure_zh() {
    let presets = commercial_organ_presets();
    assert_eq!(presets.len(), COMMERCIAL_ORGAN_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut categories: BTreeMap<OrganPresetCategory, usize> = BTreeMap::new();

    for preset in presets {
        assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
        assert!(usize::from(preset.id) < COMMERCIAL_ORGAN_PRESET_COUNT);
        assert!(
            names.insert(preset.name_zh),
            "duplicate preset name {}",
            preset.name_zh
        );
        *categories.entry(preset.category).or_insert(0) += 1;

        assert!(!preset.name_zh.is_empty());
        assert!(!preset.summary_zh.is_empty());
        assert!(
            !preset.name_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII forbidden in name_zh: {}",
            preset.name_zh
        );
        assert!(
            !preset.summary_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII forbidden in summary_zh: {}",
            preset.summary_zh
        );
        assert!(
            preset
                .name_zh
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        assert!(
            preset
                .summary_zh
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );

        assert!(preset.upper_drawbars.iter().all(|&d| d <= 8));
        assert!(preset.lower_drawbars.iter().all(|&d| d <= 8));
        assert!(preset.pedal_drawbars.iter().all(|&d| d <= 8));
        assert!(
            preset.key_click_level.is_finite() && (0.0..=1.0).contains(&preset.key_click_level)
        );
        assert!(
            preset.tonewheel_leakage.is_finite() && (0.0..=1.0).contains(&preset.tonewheel_leakage)
        );
        assert!(preset.tube_drive_db.is_finite() && (0.0..=24.0).contains(&preset.tube_drive_db));
        assert!(preset.mic_angle_deg.is_finite() && (30.0..=180.0).contains(&preset.mic_angle_deg));
        assert!(preset.wet_mix.is_finite() && (0.0..=1.0).contains(&preset.wet_mix));
    }

    assert_eq!(categories.len(), 6);
    assert!(categories.values().all(|&count| count == 4));
}

#[test]
fn deterministic_repeat_execution_bit_exact() {
    let t1 = compute_tonewheel_table(PlannerTonewheelTemperament::VintageGearRatio);
    let t2 = compute_tonewheel_table(PlannerTonewheelTemperament::VintageGearRatio);
    assert_eq!(t1, t2);

    let m1 = map_key_drawbar_wheels(84, [8, 8, 8, 6, 4, 2, 8, 8, 8]);
    let m2 = map_key_drawbar_wheels(84, [8, 8, 8, 6, 4, 2, 8, 8, 8]);
    assert_eq!(m1, m2);

    let k1 = predict_rotary_kinematics(
        40.0,
        40.0,
        PlannerRotarySpeed::TremoloFast,
        40.0,
        400.0,
        40.0,
        342.0,
        0.9,
        3.2,
        6.0,
    );
    let k2 = predict_rotary_kinematics(
        40.0,
        40.0,
        PlannerRotarySpeed::TremoloFast,
        40.0,
        400.0,
        40.0,
        342.0,
        0.9,
        3.2,
        6.0,
    );
    assert_eq!(k1, k2);

    let c1 = evaluate_tube_crossover_curves(14.5, 800.0);
    let c2 = evaluate_tube_crossover_curves(14.5, 800.0);
    assert_eq!(c1, c2);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("organ_rotary_planner");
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
    assert!(
        checked_files >= 6,
        "expected at least 6 .rs files, checked {}",
        checked_files
    );
}
