use super::*;

#[test]
fn minus_18_dbfs_sine_maps_to_zero_vu_and_compensation_is_accurate() {
    let vu = dbfs_to_vu(-18.0, VuReferenceLevel::Minus18Dbfs);
    assert!(vu.abs() <= 1e-4, "expected 0.00 VU, got {vu}");
    assert!((vu_to_dbfs(0.0, VuReferenceLevel::Minus18Dbfs) - (-18.0)).abs() <= 1e-4);

    assert!(dbfs_to_vu(-20.0, VuReferenceLevel::Minus20Dbfs).abs() <= 1e-4);
    assert!(dbfs_to_vu(-14.0, VuReferenceLevel::Minus14Dbfs).abs() <= 1e-4);

    let tracks = vec![
        TrackLevelStats::new_nominal(1, "Kick", -18.0, -9.0),
        TrackLevelStats {
            track_id: 2,
            label: "Snare".to_string(),
            rms_dbfs: -24.0,
            peak_dbfs: -12.0,
            target_vu: 1.5,
            drive_offset_db: 1.0,
            group_bus_id: Some(0),
        },
        TrackLevelStats {
            track_id: 3,
            label: "Bass".to_string(),
            rms_dbfs: -13.5,
            peak_dbfs: -6.0,
            target_vu: 3.5,
            drive_offset_db: 2.0,
            group_bus_id: Some(1),
        },
        TrackLevelStats {
            track_id: 4,
            label: "HotSynth".to_string(),
            rms_dbfs: -9.0,
            peak_dbfs: -1.0,
            target_vu: 6.0,
            drive_offset_db: 4.0,
            group_bus_id: Some(2),
        },
    ];

    let summary = plan_gain_staging(
        &tracks,
        VuReferenceLevel::Minus18Dbfs,
        CalibrationTapeFormula::Formula456,
    );
    assert_eq!(summary.stages.len(), 4);
    assert!(summary.stages[0].calibrated_vu.abs() <= 1e-4);
    assert!(summary.stages[0].input_trim_db.abs() <= 1e-4);
    assert_eq!(summary.stages[0].overload_risk, OverloadRiskTier::Optimal);
    assert!(
        summary.max_perceived_error_db <= MAX_AUTO_COMPENSATION_ERROR_DB,
        "max perceived error {} exceeded {}",
        summary.max_perceived_error_db,
        MAX_AUTO_COMPENSATION_ERROR_DB
    );
    for stage in &summary.stages {
        assert!(stage.perceived_level_error_db.abs() <= MAX_AUTO_COMPENSATION_ERROR_DB);
    }
    assert_eq!(
        summary.stages[3].overload_risk,
        OverloadRiskTier::ClipWarning
    );
}

#[test]
fn crosstalk_matrix_enforces_symmetry_attenuation_and_row_sum_ceiling() {
    let slots = vec![
        TrackSlotSpec::stereo_left(1, 0, Some(0), 100),
        TrackSlotSpec::stereo_right(2, 1, Some(0), 100),
        TrackSlotSpec::mono(3, 2, Some(0)),
        TrackSlotSpec::mono(4, 3, Some(1)),
        TrackSlotSpec::stereo_left(5, 4, Some(1), 200),
        TrackSlotSpec::stereo_right(6, 5, Some(1), 200),
    ];

    let cfg = CrosstalkConfig {
        enabled: true,
        adjacent_crosstalk_db: -42.0,
        secondary_attenuation_db: 20.0,
        stereo_pair_bonus_db: 3.0,
        same_group_bonus_db: 1.5,
        max_row_sum: 0.145,
    };

    let matrix = build_crosstalk_matrix(&slots, &cfg);
    assert!(validate_crosstalk_matrix(&matrix).is_ok());
    assert!(matrix.energy_conserved);
    assert!(matrix.max_row_sum < STRICT_ROW_SUM_CEILING);
    assert_eq!(matrix.track_order, vec![1, 2, 3, 4, 5, 6]);

    let adj = matrix.edges.get(&(3, 4));
    let sec = matrix.edges.get(&(3, 5));
    assert!(adj.is_some());
    assert!(sec.is_some());
    if let (Some(a), Some(s)) = (adj, sec) {
        assert!(a.coupling_db - s.coupling_db >= MIN_SECONDARY_ATTENUATION_DB - 1e-6);
    }

    let stereo_edge = matrix.edges.get(&(1, 2));
    assert!(stereo_edge.is_some());
    if let Some(se) = stereo_edge {
        assert_eq!(se.relation, CrosstalkRelation::StereoPair);
    }
}

#[test]
fn crosstalk_matrix_dense_extreme_config_never_exceeds_row_sum_limit() {
    let mut slots = Vec::new();
    for i in 0..32_u32 {
        let pair_id = i / 2;
        if i % 2 == 0 {
            slots.push(TrackSlotSpec::stereo_left(
                i + 1,
                i as usize,
                Some(0),
                pair_id,
            ));
        } else {
            slots.push(TrackSlotSpec::stereo_right(
                i + 1,
                i as usize,
                Some(0),
                pair_id,
            ));
        }
    }

    let extreme_cfg = CrosstalkConfig {
        enabled: true,
        adjacent_crosstalk_db: -10.0,
        secondary_attenuation_db: 2.0,
        stereo_pair_bonus_db: 20.0,
        same_group_bonus_db: 20.0,
        max_row_sum: 0.99,
    };

    let matrix = build_crosstalk_matrix(&slots, &extreme_cfg);
    assert!(validate_crosstalk_matrix(&matrix).is_ok());
    assert!(matrix.max_row_sum < STRICT_ROW_SUM_CEILING);
    for &sum in matrix.row_sums.values() {
        assert!((0.0..STRICT_ROW_SUM_CEILING).contains(&sum));
    }
}

#[test]
fn harmonic_sweep_distinguishes_formulas_speeds_topologies_and_drive() {
    let base_cfg = HarmonicSweepConfig::default();
    let base_report = run_harmonic_sweep(&base_cfg);
    assert_eq!(base_report.frequency_response.len(), FREQUENCY_GRID_POINTS);
    assert!((base_report.frequency_response[0].freq_hz - MIN_SWEEP_FREQ_HZ).abs() <= 1e-3);
    assert!(
        (base_report.frequency_response[FREQUENCY_GRID_POINTS - 1].freq_hz - MAX_SWEEP_FREQ_HZ)
            .abs()
            <= 1e-1
    );
    assert!(base_report.harmonics.thd_percent > 0.0);

    let hot_cfg = HarmonicSweepConfig {
        drive_db: 9.0,
        ..base_cfg.clone()
    };
    let hot_report = run_harmonic_sweep(&hot_cfg);
    assert!(hot_report.harmonics.thd_percent > base_report.harmonics.thd_percent);

    let f250_report = run_harmonic_sweep(&HarmonicSweepConfig {
        formula: CalibrationTapeFormula::Formula250,
        ..base_cfg.clone()
    });
    let gp9_report = run_harmonic_sweep(&HarmonicSweepConfig {
        formula: CalibrationTapeFormula::FormulaGp9,
        ..base_cfg.clone()
    });
    assert!(f250_report.harmonics.thd_percent > gp9_report.harmonics.thd_percent);

    let ips75 = run_harmonic_sweep(&HarmonicSweepConfig {
        speed: CalibrationTapeSpeed::Ips7_5,
        ..base_cfg.clone()
    });
    let ips30 = run_harmonic_sweep(&HarmonicSweepConfig {
        speed: CalibrationTapeSpeed::Ips30,
        ..base_cfg.clone()
    });
    assert!(ips30.head_bump_peak_hz > ips75.head_bump_peak_hz);

    let vca = run_harmonic_sweep(&HarmonicSweepConfig {
        topology: CalibrationConsoleTopology::BritishVca,
        ..base_cfg.clone()
    });
    let tube = run_harmonic_sweep(&HarmonicSweepConfig {
        topology: CalibrationConsoleTopology::TubeBus,
        ..base_cfg
    });
    assert!(tube.harmonics.even_odd_ratio > vca.harmonics.even_odd_ratio);
}

#[test]
fn hundred_runs_sweep_and_snapshot_exports_are_byte_identical() {
    let planner = AnalogCalibrationPlanner::new();
    let profile = CalibrationProfile::default();
    let tracks = vec![
        TrackLevelStats::new_nominal(1, "Drums L", -18.0, -8.5),
        TrackLevelStats::new_nominal(2, "Drums R", -18.0, -8.2),
        TrackLevelStats::new_nominal(3, "Vocal", -15.0, -6.0),
    ];
    let slots = vec![
        TrackSlotSpec::stereo_left(1, 0, Some(0), 1),
        TrackSlotSpec::stereo_right(2, 1, Some(0), 1),
        TrackSlotSpec::mono(3, 2, Some(1)),
    ];

    let first_plan = planner.build_plan(&profile, &tracks, &slots);
    let first_snap = build_calibration_snapshot("snap-a", &first_plan);
    let first_json = export_snapshot_json(&first_snap);
    assert!(first_json.is_ok());
    let Ok(first_json) = first_json else { return };
    let first_csv = export_snapshot_csv(&first_snap);

    for _ in 0..100 {
        let plan = planner.build_plan(&profile, &tracks, &slots);
        let snap = build_calibration_snapshot("snap-a", &plan);
        assert_eq!(plan.fingerprint_fnv1a_64, first_plan.fingerprint_fnv1a_64);
        assert_eq!(snap.fingerprint_fnv1a_64, first_snap.fingerprint_fnv1a_64);
        let json = export_snapshot_json(&snap);
        assert_eq!(json.as_deref(), Ok(first_json.as_str()));
        let csv = export_snapshot_csv(&snap);
        assert_eq!(csv, first_csv);
    }
}

#[test]
fn snapshot_ab_diff_detects_deltas_and_exports_deterministically() {
    let planner = AnalogCalibrationPlanner::new();
    let tracks = vec![
        TrackLevelStats::new_nominal(1, "Lead", -18.0, -10.0),
        TrackLevelStats::new_nominal(2, "Pad", -20.0, -12.0),
    ];
    let slots = vec![
        TrackSlotSpec::mono(1, 0, Some(0)),
        TrackSlotSpec::mono(2, 1, Some(0)),
    ];

    let profile_a = CalibrationProfile::default();
    let profile_b = CalibrationProfile {
        vu_reference: VuReferenceLevel::Minus14Dbfs,
        crosstalk: CrosstalkConfig {
            adjacent_crosstalk_db: -38.0,
            ..CrosstalkConfig::default()
        },
        sweep: HarmonicSweepConfig {
            drive_db: 6.0,
            topology: CalibrationConsoleTopology::TubeBus,
            ..HarmonicSweepConfig::default()
        },
    };

    let plan_a = planner.build_plan(&profile_a, &tracks, &slots);
    let plan_b = planner.build_plan(&profile_b, &tracks, &slots);
    let snap_a = build_calibration_snapshot("A", &plan_a);
    let snap_b = build_calibration_snapshot("B", &plan_b);

    let self_diff = diff_snapshots(&snap_a, &snap_a);
    assert!(self_diff.identical);
    assert_eq!(self_diff.delta_thd_percent, 0.0);
    assert_eq!(self_diff.delta_reference_dbfs, 0.0);

    let ab_diff = diff_snapshots(&snap_a, &snap_b);
    assert!(!ab_diff.identical);
    assert!((ab_diff.delta_reference_dbfs - 4.0).abs() <= 1e-6);
    assert!(ab_diff.delta_thd_percent > 0.0);
    assert!(ab_diff.delta_max_crosstalk_row_sum > 0.0);
    assert_eq!(ab_diff.track_deltas.len(), 2);

    let diff_json = export_diff_json(&ab_diff);
    assert!(diff_json.is_ok());
    let diff_csv = export_diff_csv(&ab_diff);
    assert!(diff_csv.contains("section,key,delta_1,delta_2,delta_3,delta_4"));
    assert!(diff_csv.contains("track_delta,1,"));
}

#[test]
fn nan_and_infinity_inputs_are_sanitized_without_panicking() {
    let planner = AnalogCalibrationPlanner::new();
    let dirty_profile = CalibrationProfile {
        vu_reference: VuReferenceLevel::from_dbfs(f64::NAN),
        crosstalk: CrosstalkConfig {
            enabled: true,
            adjacent_crosstalk_db: f64::INFINITY,
            secondary_attenuation_db: f64::NEG_INFINITY,
            stereo_pair_bonus_db: f64::NAN,
            same_group_bonus_db: f64::NAN,
            max_row_sum: f64::INFINITY,
        },
        sweep: HarmonicSweepConfig {
            formula: CalibrationTapeFormula::Formula456,
            speed: CalibrationTapeSpeed::Ips15,
            topology: CalibrationConsoleTopology::AmericanDiscrete,
            eq_standard: CalibrationEqStandard::Nab,
            drive_db: f64::NAN,
            bias_trim_db: f64::INFINITY,
            head_gap_um: f64::NEG_INFINITY,
            reference_dbfs: f64::NAN,
            sample_rate_hz: 0,
        },
    };

    let dirty_tracks = vec![TrackLevelStats {
        track_id: 9,
        label: "Corrupted,Track".to_string(),
        rms_dbfs: f64::NAN,
        peak_dbfs: f64::NEG_INFINITY,
        target_vu: f64::INFINITY,
        drive_offset_db: f64::NAN,
        group_bus_id: Some(99),
    }];
    let slots = vec![TrackSlotSpec::mono(9, 0, Some(99))];

    let plan = planner.build_plan(&dirty_profile, &dirty_tracks, &slots);
    assert!(validate_crosstalk_matrix(&plan.crosstalk_matrix).is_ok());
    assert!(plan.gain_staging.max_perceived_error_db.is_finite());
    assert!(plan.harmonic_sweep.harmonics.thd_percent.is_finite());
    for pt in &plan.harmonic_sweep.frequency_response {
        assert!(pt.freq_hz.is_finite() && pt.magnitude_db.is_finite());
    }
    let snap = build_calibration_snapshot("dirty", &plan);
    assert!(export_snapshot_json(&snap).is_ok());
    let csv = export_snapshot_csv(&snap);
    assert!(!csv.contains("Corrupted,Track"));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("analog_calibration_planner");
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
