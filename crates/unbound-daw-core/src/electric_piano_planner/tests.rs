use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::{
    EPNO_COMMERCIAL_PRESET_COUNT, EPNO_HARMONIC_COUNT, EPNO_PICKUP_CURVE_POINTS,
    EPNO_PLANNER_KEY_COUNT, EPNO_VELOCITY_CURVE_POINTS, EpnoPresetCategory, PlannerEpnoModel,
    build_key_modal_table, commercial_epno_presets, evaluate_pickup_dipole,
    evaluate_pickup_transfer, evaluate_velocity_curve_32, find_preset_by_id,
};

#[test]
fn modal_table_frequencies_monotonic_and_a4_matches_440hz() {
    let models = [
        PlannerEpnoModel::Stage1973Tine,
        PlannerEpnoModel::MarkI1978Bark,
        PlannerEpnoModel::Reed200AClassic,
        PlannerEpnoModel::ClavinetD6Funk,
    ];
    for model in models {
        let table = build_key_modal_table(model, 0.0);
        assert_eq!(table.len(), EPNO_PLANNER_KEY_COUNT);
        assert_eq!(table[0].midi_note, 21);
        assert_eq!(table[EPNO_PLANNER_KEY_COUNT - 1].midi_note, 108);

        for pair in table.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            assert!(prev.fundamental_hz.is_finite());
            assert!(next.fundamental_hz.is_finite());
            assert!(next.fundamental_hz > prev.fundamental_hz);
            assert_eq!(prev.midi_note + 1, next.midi_note);
            assert!(prev.bell_ratio.is_finite() && prev.bell_ratio > 0.0);
            assert!(prev.fundamental_decay_sec.is_finite() && prev.fundamental_decay_sec > 0.0);
            assert!(prev.bell_decay_sec.is_finite() && prev.bell_decay_sec > 0.0);
            assert!(prev.railsback_cents.is_finite());
        }

        let a4 = table[48];
        assert_eq!(a4.midi_note, 69);
        assert!((a4.fundamental_hz - 440.0).abs() < 1.0e-3);
        assert!(a4.railsback_cents.abs() < 1.0e-6);
        assert!(table[0].railsback_cents < 0.0);
        assert!(table[EPNO_PLANNER_KEY_COUNT - 1].railsback_cents > 0.0);
    }

    let tine = build_key_modal_table(PlannerEpnoModel::Stage1973Tine, 0.0);
    let reed = build_key_modal_table(PlannerEpnoModel::Reed200AClassic, 0.0);
    let clav = build_key_modal_table(PlannerEpnoModel::ClavinetD6Funk, 0.0);
    assert!(tine[48].bell_ratio > reed[48].bell_ratio);
    assert!(reed[48].bell_ratio > clav[48].bell_ratio);
}

#[test]
fn modal_table_tuning_cents_shifts_pitch_accurately() {
    let base = build_key_modal_table(PlannerEpnoModel::MarkI1978Bark, 0.0);
    let sharp = build_key_modal_table(PlannerEpnoModel::MarkI1978Bark, 100.0);
    let flat = build_key_modal_table(PlannerEpnoModel::MarkI1978Bark, -100.0);

    let semitone_up = 2.0_f32.powf(1.0 / 12.0);
    let semitone_down = 2.0_f32.powf(-1.0 / 12.0);

    for idx in 0..EPNO_PLANNER_KEY_COUNT {
        let ratio_up = sharp[idx].fundamental_hz / base[idx].fundamental_hz;
        let ratio_down = flat[idx].fundamental_hz / base[idx].fundamental_hz;
        assert!((ratio_up - semitone_up).abs() < 1.0e-4);
        assert!((ratio_down - semitone_down).abs() < 1.0e-4);
    }
}

#[test]
fn pickup_dipole_zero_displacement_is_zero_dc_free() {
    let offsets = [-0.65_f32, -0.25, 0.0, 0.35, 0.80];
    let distances = [0.15_f32, 0.35, 0.70];
    for x0 in offsets {
        for d in distances {
            let v = evaluate_pickup_dipole(0.0, x0, d);
            assert!(v.is_finite());
            assert!(v.abs() < 1.0e-6);
        }
    }

    let pos = evaluate_pickup_dipole(0.35, 0.0, 0.45);
    let neg = evaluate_pickup_dipole(-0.35, 0.0, 0.45);
    assert!(pos.is_finite() && neg.is_finite());
    assert!((pos + neg).abs() < 1.0e-5);
}

#[test]
fn pickup_offset_shifts_even_odd_harmonic_ratio() {
    let centered = evaluate_pickup_transfer(0.0, 0.50);
    let offset = evaluate_pickup_transfer(0.45, 0.50);

    assert_eq!(centered.curve_64.len(), EPNO_PICKUP_CURVE_POINTS);
    assert_eq!(centered.harmonic_amplitudes_8.len(), EPNO_HARMONIC_COUNT);
    for &point in &centered.curve_64 {
        assert!(point.is_finite() && (-1.0..=1.0).contains(&point));
    }
    for &amp in &offset.harmonic_amplitudes_8 {
        assert!(amp.is_finite() && (0.0..=1.0).contains(&amp));
    }
    assert!(centered.even_odd_ratio.is_finite());
    assert!(offset.even_odd_ratio.is_finite());
    assert!(centered.even_odd_ratio < 1.0e-3);
    assert!(offset.even_odd_ratio > centered.even_odd_ratio + 0.1);
}

#[test]
fn pickup_closer_distance_increases_bark_index() {
    for x0 in [0.0_f32, 0.30] {
        let far = evaluate_pickup_transfer(x0, 0.85);
        let mid = evaluate_pickup_transfer(x0, 0.45);
        let close = evaluate_pickup_transfer(x0, 0.18);

        assert!(far.bark_index.is_finite() && (0.0..=1.0).contains(&far.bark_index));
        assert!(mid.bark_index.is_finite() && (0.0..=1.0).contains(&mid.bark_index));
        assert!(close.bark_index.is_finite() && (0.0..=1.0).contains(&close.bark_index));
        assert!(mid.bark_index > far.bark_index);
        assert!(close.bark_index > mid.bark_index);
    }
}

#[test]
fn velocity_curve_endpoints_and_monotonicity() {
    for curve in [-1.0_f32, -0.5, 0.0, 0.5, 1.0] {
        let points = evaluate_velocity_curve_32(curve);
        assert_eq!(points.len(), EPNO_VELOCITY_CURVE_POINTS);
        assert_eq!(points[0], 0.0);
        assert_eq!(points[EPNO_VELOCITY_CURVE_POINTS - 1], 1.0);
        for pair in points.windows(2) {
            assert!(pair[0].is_finite() && pair[1].is_finite());
            assert!(pair[1] > pair[0]);
        }
    }
}

#[test]
fn commercial_preset_bank_has_24_unique_chinese_entries_across_6_categories() {
    let presets = commercial_epno_presets();
    assert_eq!(presets.len(), EPNO_COMMERCIAL_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut category_counts: BTreeMap<EpnoPresetCategory, usize> = BTreeMap::new();

    for preset in presets {
        assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
        assert!(
            names.insert(preset.name_zh),
            "duplicate preset name {}",
            preset.name_zh
        );
        assert!(!preset.name_zh.is_empty());
        assert!(!preset.category_zh.is_empty());
        assert!(
            !preset.name_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII letters forbidden in name_zh: {}",
            preset.name_zh
        );
        assert!(
            !preset.category_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII letters forbidden in category_zh: {}",
            preset.category_zh
        );
        assert!(
            preset
                .name_zh
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        assert!(
            preset
                .category_zh
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );

        assert!(
            preset.horizontal_offset.is_finite()
                && (-1.0..=1.0).contains(&preset.horizontal_offset)
        );
        assert!(
            preset.vertical_distance.is_finite() && (0.1..=1.0).contains(&preset.vertical_distance)
        );
        assert!(preset.pickup_bias.is_finite() && (-0.5..=0.5).contains(&preset.pickup_bias));
        assert!(
            preset.hammer_hardness.is_finite() && (0.0..=1.0).contains(&preset.hammer_hardness)
        );
        assert!(preset.bell_mix.is_finite() && (0.0..=1.0).contains(&preset.bell_mix));
        assert!(
            preset.damper_noise_level.is_finite()
                && (0.0..=1.0).contains(&preset.damper_noise_level)
        );
        assert!(preset.drive_db.is_finite() && (0.0..=24.0).contains(&preset.drive_db));
        assert!(preset.bass_db.is_finite() && (-12.0..=12.0).contains(&preset.bass_db));
        assert!(preset.treble_db.is_finite() && (-12.0..=12.0).contains(&preset.treble_db));
        assert!(
            preset.tremolo_rate_hz.is_finite() && (0.5..=14.0).contains(&preset.tremolo_rate_hz)
        );
        assert!(preset.tremolo_depth.is_finite() && (0.0..=1.0).contains(&preset.tremolo_depth));

        *category_counts.entry(preset.category).or_insert(0) += 1;
    }

    assert_eq!(category_counts.len(), 6);
    for count in category_counts.values() {
        assert_eq!(*count, 4);
    }
}

#[test]
fn find_preset_by_id_covers_all_entries_and_missing_none() {
    let presets = commercial_epno_presets();
    for preset in presets {
        assert_eq!(find_preset_by_id(preset.id), Some(preset));
    }
    assert!(find_preset_by_id(0).is_none());
    assert!(find_preset_by_id(25).is_none());
    assert!(find_preset_by_id(u16::MAX).is_none());
}

#[test]
fn non_finite_inputs_remain_finite_and_deterministic() {
    let table_a = build_key_modal_table(PlannerEpnoModel::Stage1973Tine, f32::NAN);
    let table_b = build_key_modal_table(PlannerEpnoModel::Stage1973Tine, f32::NAN);
    assert_eq!(table_a, table_b);
    for spec in table_a {
        assert!(spec.fundamental_hz.is_finite());
        assert!(spec.bell_ratio.is_finite());
        assert!(spec.fundamental_decay_sec.is_finite());
        assert!(spec.bell_decay_sec.is_finite());
        assert!(spec.railsback_cents.is_finite());
    }

    let dipole_bad = evaluate_pickup_dipole(f32::NAN, f32::INFINITY, f32::NEG_INFINITY);
    assert!(dipole_bad.is_finite());
    assert_eq!(dipole_bad, 0.0);

    let profile_a = evaluate_pickup_transfer(f32::NAN, f32::INFINITY);
    let profile_b = evaluate_pickup_transfer(f32::NAN, f32::INFINITY);
    assert_eq!(profile_a, profile_b);
    assert!(profile_a.even_odd_ratio.is_finite());
    assert!(profile_a.bark_index.is_finite());
    for &p in &profile_a.curve_64 {
        assert!(p.is_finite());
    }
    for &h in &profile_a.harmonic_amplitudes_8 {
        assert!(h.is_finite());
    }

    let vel_a = evaluate_velocity_curve_32(f32::NAN);
    let vel_b = evaluate_velocity_curve_32(f32::INFINITY);
    assert_eq!(vel_a[0], 0.0);
    assert_eq!(vel_a[EPNO_VELOCITY_CURVE_POINTS - 1], 1.0);
    assert_eq!(vel_b[0], 0.0);
    assert_eq!(vel_b[EPNO_VELOCITY_CURVE_POINTS - 1], 1.0);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("electric_piano_planner");
    let entries = fs::read_dir(&module_dir);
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
        let Ok(content) = fs::read_to_string(&path) else {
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
        checked_files >= 5,
        "expected at least 5 .rs files, checked {}",
        checked_files
    );
}
