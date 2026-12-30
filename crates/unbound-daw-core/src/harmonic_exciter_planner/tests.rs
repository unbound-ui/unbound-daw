use std::collections::BTreeSet;

use super::{
    ADAA_CENTRAL_DIFF_STEP, ADAA_VERIFICATION_TOLERANCE, COMMERCIAL_PRESET_COUNT,
    HARMONIC_ORDER_COUNT, PlannerTopology, PresetCategory, TRANSFER_CURVE_POINTS, adaa1_step,
    adaa2_step, commercial_preset_bank, eval_topology, find_preset_by_id, predict_thd_and_transfer,
    presets_by_category, verify_adaa_antiderivatives,
};

#[test]
fn adaa_antiderivative_numerical_derivative_agreement() {
    let h = ADAA_CENTRAL_DIFF_STEP;
    let inv_2h = 0.5 / h;
    let configs = [
        (1.0_f64, 0.0_f64),
        (2.2_f64, 0.15_f64),
        (3.5_f64, -0.25_f64),
    ];
    for topology in PlannerTopology::ALL {
        for (drive_gain, bias_dc) in configs {
            let mut max_f1_err = 0.0_f64;
            let mut max_f2_err = 0.0_f64;
            for step in 0..=160 {
                let x = -4.0 + 8.0 * (f64::from(step) / 160.0);
                let center = eval_topology(topology, x, drive_gain, bias_dc);
                let plus = eval_topology(topology, x + h, drive_gain, bias_dc);
                let minus = eval_topology(topology, x - h, drive_gain, bias_dc);
                let f1_num = (plus.f1_x - minus.f1_x) * inv_2h;
                let f2_num = (plus.f2_x - minus.f2_x) * inv_2h;
                max_f1_err = max_f1_err.max((f1_num - center.f_x).abs());
                max_f2_err = max_f2_err.max((f2_num - center.f1_x).abs());
            }
            assert!(
                max_f1_err <= ADAA_VERIFICATION_TOLERANCE,
                "F1 central diff err too large for {:?} (g={}, b={}): {}",
                topology,
                drive_gain,
                bias_dc,
                max_f1_err
            );
            assert!(
                max_f2_err <= ADAA_VERIFICATION_TOLERANCE,
                "F2 central diff err too large for {:?} (g={}, b={}): {}",
                topology,
                drive_gain,
                bias_dc,
                max_f2_err
            );
        }
    }
}

#[test]
fn adaa_derivative_matches_central_difference() {
    let h = ADAA_CENTRAL_DIFF_STEP;
    let inv_2h = 0.5 / h;
    for topology in PlannerTopology::ALL {
        let mut max_df_err = 0.0_f64;
        for step in 0..=160 {
            let x = -4.0 + 8.0 * (f64::from(step) / 160.0);
            let center = eval_topology(topology, x, 1.8, 0.1);
            let plus = eval_topology(topology, x + h, 1.8, 0.1);
            let minus = eval_topology(topology, x - h, 1.8, 0.1);
            let df_num = (plus.f_x - minus.f_x) * inv_2h;
            max_df_err = max_df_err.max((df_num - center.df_dx).abs());
        }
        assert!(
            max_df_err <= ADAA_VERIFICATION_TOLERANCE,
            "df/dx central diff err too large for {:?}: {}",
            topology,
            max_df_err
        );
    }
}

#[test]
fn adaa_ill_conditioned_singularity_continuity() {
    let deltas = [
        0.0_f64, 1.0e-12, 1.0e-8, 1.0e-5, 9.9e-5, 1.0e-4, 1.01e-4, 9.9e-4, 1.0e-3, 1.01e-3, 5.0e-3,
    ];
    let anchor_x = 0.65_f64;
    for topology in PlannerTopology::ALL {
        let exact = eval_topology(topology, anchor_x, 2.0, 0.08).f_x;
        let mut prev1 = exact;
        let mut prev2 = exact;
        for &delta in &deltas {
            let y1 = adaa1_step(
                topology,
                anchor_x + 0.5 * delta,
                anchor_x - 0.5 * delta,
                2.0,
                0.08,
            );
            let y2 = adaa2_step(
                topology,
                anchor_x + delta,
                anchor_x,
                anchor_x - delta,
                2.0,
                0.08,
            );
            let y2_asym = adaa2_step(topology, anchor_x + delta, anchor_x, anchor_x, 2.0, 0.08);
            assert!(y1.is_finite(), "adaa1 non-finite for {:?}", topology);
            assert!(y2.is_finite(), "adaa2 non-finite for {:?}", topology);
            assert!(
                y2_asym.is_finite(),
                "adaa2 asym non-finite for {:?}",
                topology
            );
            assert!(
                (y1 - prev1).abs() < 1.0e-2,
                "adaa1 discontinuity for {:?} at delta={}: {} vs {}",
                topology,
                delta,
                y1,
                prev1
            );
            assert!(
                (y2 - prev2).abs() < 1.0e-2,
                "adaa2 discontinuity for {:?} at delta={}: {} vs {}",
                topology,
                delta,
                y2,
                prev2
            );
            if delta <= 1.0e-8 {
                assert!((y1 - exact).abs() < 1.0e-6);
                assert!((y2 - exact).abs() < 1.0e-6);
            }
            prev1 = y1;
            prev2 = y2;
        }
    }
}

#[test]
fn thd_planner_even_odd_separation() {
    for topology in [PlannerTopology::Transformer, PlannerTopology::Wavefolder] {
        let sym = predict_thd_and_transfer(topology, 10.0, 0.0, 0.8);
        assert!(
            sym.odd_thd_pct > 1.0,
            "expected notable odd THD for {:?}, got {}",
            topology,
            sym.odd_thd_pct
        );
        assert!(
            sym.even_thd_pct < sym.odd_thd_pct * 0.01,
            "expected near-zero even THD for zero-bias {:?}, got even={} odd={}",
            topology,
            sym.even_thd_pct,
            sym.odd_thd_pct
        );

        let biased = predict_thd_and_transfer(topology, 10.0, 0.25, 0.8);
        assert!(
            biased.even_thd_pct > sym.even_thd_pct + 2.0,
            "expected even THD rise with positive bias for {:?}: sym={} biased={}",
            topology,
            sym.even_thd_pct,
            biased.even_thd_pct
        );
        assert!(
            biased.harmonic_db[1] > sym.harmonic_db[1] + 20.0,
            "expected 2nd harmonic dB rise for {:?}",
            topology
        );
        assert!(
            biased.harmonic_db[3] > sym.harmonic_db[3] + 20.0,
            "expected 4th harmonic dB rise for {:?}",
            topology
        );
    }
}

#[test]
fn thd_planner_drive_monotonicity_and_transfer_curve_bounds() {
    let drives = [0.0_f32, 6.0, 12.0, 18.0];
    for topology in PlannerTopology::ALL {
        let mut prev_thd = -1.0_f32;
        for &drive_db in &drives {
            let report = predict_thd_and_transfer(topology, drive_db, 0.05, 0.7);
            assert_eq!(report.harmonic_db.len(), HARMONIC_ORDER_COUNT);
            assert_eq!(report.transfer_curve_y.len(), TRANSFER_CURVE_POINTS);
            assert!(report.even_thd_pct.is_finite() && report.even_thd_pct >= 0.0);
            assert!(report.odd_thd_pct.is_finite() && report.odd_thd_pct >= 0.0);
            assert!(report.total_thd_pct.is_finite() && report.total_thd_pct >= 0.0);
            assert!(report.crest_factor_delta_db.is_finite());
            for &h_db in &report.harmonic_db {
                assert!(h_db.is_finite());
            }
            for &y in &report.transfer_curve_y {
                assert!(y.is_finite() && y.abs() <= 1.25);
            }
            assert!(
                report.total_thd_pct > prev_thd,
                "expected THD monotonic growth for {:?} at drive {}: {} <= {}",
                topology,
                drive_db,
                report.total_thd_pct,
                prev_thd
            );
            prev_thd = report.total_thd_pct;
        }
    }
}

#[test]
fn thd_planner_nan_inf_input_safe() {
    let bad_cases = [
        (f32::NAN, 0.0_f32, 0.8_f32),
        (f32::INFINITY, f32::NEG_INFINITY, f32::NAN),
        (12.0, f32::NAN, f32::INFINITY),
        (-1000.0, 50.0, -5.0),
        (0.0, 0.0, 0.0),
    ];
    for topology in PlannerTopology::ALL {
        for (drive_db, bias_dc, input_amp) in bad_cases {
            let report = predict_thd_and_transfer(topology, drive_db, bias_dc, input_amp);
            assert!(report.even_thd_pct.is_finite());
            assert!(report.odd_thd_pct.is_finite());
            assert!(report.total_thd_pct.is_finite());
            assert!(report.crest_factor_delta_db.is_finite());
            for &h in &report.harmonic_db {
                assert!(h.is_finite());
            }
            for &y in &report.transfer_curve_y {
                assert!(y.is_finite());
            }
        }
    }
}

#[test]
fn preset_bank_24_unique_and_valid_zh() {
    let bank = commercial_preset_bank();
    assert_eq!(bank.len(), COMMERCIAL_PRESET_COUNT);
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();

    for category in PresetCategory::ALL {
        let items = presets_by_category(category);
        assert_eq!(
            items.len(),
            4,
            "category {:?} must have 4 presets",
            category
        );
    }

    for preset in bank {
        assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
        assert!(
            names.insert(preset.name_zh),
            "duplicate preset name {}",
            preset.name_zh
        );
        assert!(!preset.name_zh.is_empty());
        assert!(!preset.summary_zh.is_empty());
        assert!(
            !preset.name_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII letters forbidden in name_zh: {}",
            preset.name_zh
        );
        assert!(
            !preset.summary_zh.bytes().any(|b| b.is_ascii_alphabetic()),
            "ASCII letters forbidden in summary_zh: {}",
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

        let [s0, s1, s2] = preset.split_hz;
        assert!((40.0..=18000.0).contains(&s0));
        assert!((40.0..=18000.0).contains(&s1));
        assert!((40.0..=18000.0).contains(&s2));
        assert!(
            s1 >= s0 * 1.25,
            "split ratio s1/s0 < 1.25 in {}",
            preset.name_zh
        );
        assert!(
            s2 >= s1 * 1.25,
            "split ratio s2/s1 < 1.25 in {}",
            preset.name_zh
        );

        for band in 0..4 {
            assert!(
                preset.band_drive_db[band].is_finite()
                    && (0.0..=36.0).contains(&preset.band_drive_db[band])
            );
            assert!(
                preset.band_bias_dc[band].is_finite()
                    && (-0.5..=0.5).contains(&preset.band_bias_dc[band])
            );
            assert!(
                preset.band_dynamics_depth[band].is_finite()
                    && (-1.0..=1.0).contains(&preset.band_dynamics_depth[band])
            );
            assert!(
                preset.band_ms_ratio[band].is_finite()
                    && (-1.0..=1.0).contains(&preset.band_ms_ratio[band])
            );
            assert!(
                preset.band_mix[band].is_finite() && (0.0..=1.0).contains(&preset.band_mix[band])
            );
        }
    }
}

#[test]
fn preset_bank_lookup_and_determinism() {
    let bank = commercial_preset_bank();
    for preset in bank {
        let found = find_preset_by_id(preset.id);
        assert_eq!(found, Some(preset));
        let first = predict_thd_and_transfer(
            preset.band_topologies[1],
            preset.band_drive_db[1],
            preset.band_bias_dc[1],
            0.75,
        );
        let second = predict_thd_and_transfer(
            preset.band_topologies[1],
            preset.band_drive_db[1],
            preset.band_bias_dc[1],
            0.75,
        );
        assert_eq!(first, second);
    }
    assert!(find_preset_by_id(0).is_none());
    assert!(find_preset_by_id(9999).is_none());
}

#[test]
fn lut_verifier_all_topologies_pass_tolerance() {
    for topology in PlannerTopology::ALL {
        let report = verify_adaa_antiderivatives(topology, 2.0, 0.12);
        assert!(
            report.passed,
            "verifier failed for {:?}: f1={} f2={} df={}",
            topology,
            report.max_f1_central_diff_err,
            report.max_f2_central_diff_err,
            report.max_df_central_diff_err
        );
        assert_eq!(report.entries.len(), 161);
    }
}

#[test]
fn adaa_steps_non_finite_input_safe() {
    for topology in PlannerTopology::ALL {
        let e = eval_topology(topology, f64::NAN, f64::INFINITY, f64::NEG_INFINITY);
        assert!(e.x.is_finite());
        assert!(e.f_x.is_finite());
        assert!(e.f1_x.is_finite());
        assert!(e.f2_x.is_finite());
        assert!(e.df_dx.is_finite());

        let y1 = adaa1_step(topology, f64::NAN, f64::INFINITY, -5.0, f64::NAN);
        let y2 = adaa2_step(
            topology,
            f64::INFINITY,
            f64::NAN,
            f64::NEG_INFINITY,
            0.0,
            f64::INFINITY,
        );
        assert!(y1.is_finite());
        assert!(y2.is_finite());
    }
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("harmonic_exciter_planner");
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
