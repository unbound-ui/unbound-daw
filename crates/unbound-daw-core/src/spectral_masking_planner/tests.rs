use super::*;

fn flat_profile(energy_db: f64, crest_db: f64) -> SpectrumBandProfile {
    SpectrumBandProfile {
        band_energy_db: [energy_db; MASKING_BAND_COUNT],
        band_peak_db: [energy_db + crest_db; MASKING_BAND_COUNT],
        band_crest_db: [crest_db; MASKING_BAND_COUNT],
        valid_frames: 256,
    }
}

fn contains_ascii_alpha(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphabetic())
}

fn contains_cjk_ideograph(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn masking_collision_localization_and_clarity_monotonicity() {
    let config = MaskingPlannerConfig::default();
    let idx_80 = nearest_band_index(80.0);
    let idx_2500 = nearest_band_index(2500.0);

    let mut main = flat_profile(-60.0, 6.0);
    let mut sc = flat_profile(-60.0, 6.0);
    main.band_energy_db[idx_80] = -10.0;
    sc.band_energy_db[idx_80] = -10.0;
    main.band_energy_db[idx_2500] = -12.0;
    sc.band_energy_db[idx_2500] = -12.0;

    let report_both = analyze_masking_and_plan(&main, Some(&sc), &config).expect("valid report");
    assert_eq!(
        report_both.collision_bands[idx_80].severity,
        MaskingSeverity::Severe
    );
    assert_eq!(
        report_both.collision_bands[idx_2500].severity,
        MaskingSeverity::Severe
    );
    for (idx, band) in report_both.collision_bands.iter().enumerate() {
        if idx != idx_80 && idx != idx_2500 {
            assert_eq!(band.severity, MaskingSeverity::Clear);
        }
    }

    let mut sc_one_cleared = sc.clone();
    sc_one_cleared.band_energy_db[idx_2500] = -60.0;
    let report_one =
        analyze_masking_and_plan(&main, Some(&sc_one_cleared), &config).expect("valid report");

    let mut sc_all_cleared = sc_one_cleared.clone();
    sc_all_cleared.band_energy_db[idx_80] = -60.0;
    let report_clear =
        analyze_masking_and_plan(&main, Some(&sc_all_cleared), &config).expect("valid report");

    assert!(report_both.overall_clarity_score < report_one.overall_clarity_score);
    assert!(report_one.overall_clarity_score < report_clear.overall_clarity_score);
}

#[test]
fn resonance_hotspot_diagnosis_precision_at_3150hz() {
    let config = MaskingPlannerConfig::default();
    let idx_3150 = nearest_band_index(3150.0);
    let mut main = flat_profile(-24.0, 5.0);
    main.band_energy_db[idx_3150] = -15.0;
    main.band_peak_db[idx_3150] = -10.0;

    let report = analyze_masking_and_plan(&main, None, &config).expect("valid report");
    assert_eq!(report.hotspots.len(), 1);
    let hotspot = report.hotspots[0];
    let octave_err = (hotspot.center_hz / 3150.0).log2().abs();
    assert!(octave_err <= 1.0 / 3.0);
    assert!((hotspot.prominence_db - 9.0).abs() < 0.25);
    assert!(hotspot.suggested_q >= 2.5 && hotspot.suggested_q <= 12.0);
    assert!(hotspot.suggested_depth_db < 0.0);

    let has_resonance_suggestion = report.suggestions.iter().any(|s| {
        s.kind == PlannerSuggestionKind::ResonanceWeightBoost && s.recommended_dynamic_db < 0.0
    });
    assert!(has_resonance_suggestion);
}

#[test]
fn suggestions_cap_and_sidechain_optional_branches() {
    let config = MaskingPlannerConfig::default();
    let mut main = flat_profile(-24.0, 14.0);
    let mut sc = flat_profile(-24.0, 14.0);

    for freq in [63.0, 160.0, 400.0, 1000.0, 2500.0, 6300.0, 12500.0] {
        let idx = nearest_band_index(freq);
        main.band_energy_db[idx] = -10.0;
        sc.band_energy_db[idx] = -10.0;
    }

    let report_no_sc = analyze_masking_and_plan(&main, None, &config).expect("valid report");
    for band in &report_no_sc.collision_bands {
        assert_eq!(band.severity, MaskingSeverity::Clear);
        assert_eq!(band.masking_overlap_db, 0.0);
    }
    assert!(!report_no_sc.hotspots.is_empty());

    let report_with_sc = analyze_masking_and_plan(&main, Some(&sc), &config).expect("valid report");
    assert!(report_with_sc.suggestions.len() <= MAX_SUGGESTIONS);
    assert!(!report_with_sc.suggestions.is_empty());
    for s in &report_with_sc.suggestions {
        assert!((0.0..=1.0).contains(&s.confidence_score));
    }
}

#[test]
fn deterministic_output_and_invalid_input_guards() {
    let config = MaskingPlannerConfig::default();
    let mut main = flat_profile(-26.0, 12.0);
    let mut sc = flat_profile(-30.0, 12.0);
    let idx_100 = nearest_band_index(100.0);
    let idx_3150 = nearest_band_index(3150.0);
    main.band_energy_db[idx_100] = -12.0;
    sc.band_energy_db[idx_100] = -12.0;
    main.band_energy_db[idx_3150] = -14.0;

    let first = analyze_masking_and_plan(&main, Some(&sc), &config).expect("first report");
    let second = analyze_masking_and_plan(&main, Some(&sc), &config).expect("second report");
    assert_eq!(first, second);
    assert_eq!(first.report_fnv1a, second.report_fnv1a);

    let mut zero_frames = main.clone();
    zero_frames.valid_frames = 0;
    assert_eq!(
        analyze_masking_and_plan(&zero_frames, None, &config),
        Err(MaskingPlannerError::EmptyProfileFrames { track: "main" })
    );

    let mut nan_main = main.clone();
    nan_main.band_energy_db[4] = f64::NAN;
    assert_eq!(
        analyze_masking_and_plan(&nan_main, None, &config),
        Err(MaskingPlannerError::NonFiniteProfileValue {
            track: "main",
            field: "band_energy_db",
            band_index: 4,
        })
    );

    let mut inf_sc = sc.clone();
    inf_sc.band_crest_db[9] = f64::INFINITY;
    assert_eq!(
        analyze_masking_and_plan(&main, Some(&inf_sc), &config),
        Err(MaskingPlannerError::NonFiniteProfileValue {
            track: "sidechain",
            field: "band_crest_db",
            band_index: 9,
        })
    );

    let bad_config = MaskingPlannerConfig {
        noise_floor_db: f64::NEG_INFINITY,
        ..config
    };
    assert_eq!(
        analyze_masking_and_plan(&main, Some(&sc), &bad_config),
        Err(MaskingPlannerError::InvalidConfigValue {
            field: "noise_floor_db",
        })
    );
}

#[test]
fn chinese_copy_and_zero_internal_jargon_guard() {
    let config = MaskingPlannerConfig::default();
    let mut main = flat_profile(-28.0, 14.0);
    let mut sc = flat_profile(-50.0, 14.0);
    let idx_80 = nearest_band_index(80.0);
    let idx_3150 = nearest_band_index(3150.0);
    main.band_energy_db[idx_80] = -10.0;
    sc.band_energy_db[idx_80] = -10.0;
    main.band_energy_db[idx_3150] = -16.0;

    let report = analyze_masking_and_plan(&main, Some(&sc), &config).expect("valid report");
    assert!(!report.suggestions.is_empty());

    for s in &report.suggestions {
        assert!(!s.title_zh.is_empty());
        assert!(!s.rationale_zh.is_empty());
        assert!(contains_cjk_ideograph(&s.title_zh));
        assert!(contains_cjk_ideograph(&s.rationale_zh));
        assert!(
            !contains_ascii_alpha(&s.title_zh),
            "unexpected ascii in title_zh: {}",
            s.title_zh
        );
        assert!(
            !contains_ascii_alpha(&s.rationale_zh),
            "unexpected ascii in rationale_zh: {}",
            s.rationale_zh
        );
    }

    let summary = format_report_summary_zh(&report);
    assert!(contains_cjk_ideograph(&summary));
    assert!(!contains_ascii_alpha(&summary));
}

#[test]
fn schroeder_kernel_asymmetry_and_grid_monotonicity() {
    let centers = band_centers_hz();
    assert!((centers[0] - MIN_GRID_FREQ_HZ).abs() < 1e-6);
    assert!((centers[MASKING_BAND_COUNT - 1] - MAX_GRID_FREQ_HZ).abs() < 1e-6);
    for pair in centers.windows(2) {
        assert!(pair[1] > pair[0]);
    }

    let upward = schroeder_spread_db(1.0);
    let downward = schroeder_spread_db(-1.0);
    assert!((upward - (-10.0)).abs() < 1e-9);
    assert!((downward - (-25.0)).abs() < 1e-9);
    assert!(upward > downward);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spectral_masking_planner");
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
    assert!(checked_files >= 7);
}
