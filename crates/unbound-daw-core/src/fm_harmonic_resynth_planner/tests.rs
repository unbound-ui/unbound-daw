use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use crate::fm_harmonic_resynth_planner::harmonic_extractor::radix2_fft;
use crate::fm_harmonic_resynth_planner::{
    ADDITIVE_HARMONIC_COUNT, BANDLIMITED_MIP_LEVELS, BANDLIMITED_TABLE_SIZE, FACTORY_PRESET_COUNT,
    MorphTrajectory, PlannerFmPatch, analyze_and_extract_harmonics, apply_tension_curve,
    build_bandlimited_tables, compile_fm_additive_plan, factory_preset_bank, interpolate_patches,
    mip_max_harmonic,
};

fn synthesize_harmonic_signal(
    f0_hz: f64,
    sample_rate: u32,
    num_samples: usize,
    amps: &[f64],
    phases_norm: &[f64],
) -> Vec<f32> {
    let sr = sample_rate as f64;
    let mut out = vec![0.0_f32; num_samples];
    for (n, sample) in out.iter_mut().enumerate() {
        let t = (n as f64) / sr;
        let mut acc = 0.0_f64;
        for (idx, &a) in amps.iter().enumerate() {
            if a == 0.0 {
                continue;
            }
            let k = (idx + 1) as f64;
            let phi = phases_norm.get(idx).copied().unwrap_or(0.0);
            acc += a * (2.0 * PI * k * f0_hz * t + 2.0 * PI * phi).sin();
        }
        *sample = acc as f32;
    }
    out
}

#[test]
fn extract_harmonics_16_partials_accuracy() {
    let sr = 48_000_u32;
    let f0 = 220.0_f64;
    let mut amps = vec![0.0_f64; 16];
    let mut phases = vec![0.0_f64; 16];
    for k in 0..16 {
        amps[k] = 1.0 / ((k + 1) as f64);
        phases[k] = ((k as f64) * 0.07) % 1.0;
    }

    let signal = synthesize_harmonic_signal(f0, sr, 8192, &amps, &phases);
    let report = analyze_and_extract_harmonics(&signal, sr, Some(221.5));

    let f0_rel_err = ((report.detected_f0_hz as f64) - f0).abs() / f0;
    assert!(
        f0_rel_err <= 0.005,
        "f0 rel error {f0_rel_err} exceeded 0.5% (detected={})",
        report.detected_f0_hz
    );

    for (k, &expected_amp) in amps.iter().enumerate() {
        let err = ((report.harmonic_amplitudes[k] as f64) - expected_amp).abs();
        assert!(
            err <= 1e-2,
            "harmonic {} amp error {err} exceeded 1e-2 (got {}, expected {expected_amp})",
            k + 1,
            report.harmonic_amplitudes[k]
        );
    }

    assert!(
        report.energy_coverage_ratio >= 0.98,
        "energy_coverage_ratio {} < 0.98",
        report.energy_coverage_ratio
    );
}

#[test]
fn extract_harmonics_64_and_128_partials() {
    let sr = 48_000_u32;
    let f0 = 120.0_f64;

    let mut amps_64 = vec![0.0_f64; 64];
    for (k, slot) in amps_64.iter_mut().enumerate() {
        if (k + 1) % 2 == 1 {
            *slot = 1.0 / ((k + 1) as f64);
        }
    }
    let sig_64 = synthesize_harmonic_signal(f0, sr, 16_384, &amps_64, &[]);
    let rep_64 = analyze_and_extract_harmonics(&sig_64, sr, Some(120.0));
    assert!(rep_64.odd_even_ratio > 0.98, "expected odd-dominant ratio");
    assert!(rep_64.spectral_centroid_hz > 120.0);
    assert!((rep_64.harmonic_amplitudes[62] - (1.0 / 63.0)).abs() <= 1e-2);

    let mut amps_128 = vec![0.0_f64; ADDITIVE_HARMONIC_COUNT];
    for (k, slot) in amps_128.iter_mut().enumerate() {
        *slot = 0.8 / ((k + 1) as f64).powf(0.85);
    }
    let sig_128 = synthesize_harmonic_signal(f0, sr, 16_384, &amps_128, &[]);
    let rep_128 = analyze_and_extract_harmonics(&sig_128, sr, Some(120.0));
    assert!(rep_128.energy_coverage_ratio >= 0.95);
    assert!(rep_128.spectral_centroid_hz > rep_64.spectral_centroid_hz);
    assert!(rep_128.odd_even_ratio > 0.45 && rep_128.odd_even_ratio < 0.85);
    assert!(
        ((rep_128.harmonic_amplitudes[127] as f64) - amps_128[127]).abs() <= 1e-2,
        "128th harmonic restoration error too large"
    );
}

#[test]
fn extract_harmonics_without_hint_f0_accuracy() {
    let sr = 44_100_u32;
    let f0 = 330.0_f64;
    let amps = [1.0, 0.5, 0.33, 0.25, 0.2, 0.15, 0.1, 0.08];
    let signal = synthesize_harmonic_signal(f0, sr, 8192, &amps, &[]);
    let report = analyze_and_extract_harmonics(&signal, sr, None);
    let f0_rel_err = ((report.detected_f0_hz as f64) - f0).abs() / f0;
    assert!(
        f0_rel_err <= 0.005,
        "auto f0 error {f0_rel_err} exceeded 0.5% (detected={})",
        report.detected_f0_hz
    );
    assert!(report.energy_coverage_ratio >= 0.98);
}

#[test]
fn extract_harmonics_empty_silence_and_nan_safe() {
    let empty = analyze_and_extract_harmonics(&[], 48_000, None);
    assert_eq!(empty.detected_f0_hz, 0.0);
    assert_eq!(empty.energy_coverage_ratio, 0.0);

    let silence = vec![0.0_f32; 2048];
    let rep_silence = analyze_and_extract_harmonics(&silence, 48_000, Some(440.0));
    assert_eq!(rep_silence.detected_f0_hz, 0.0);
    assert!(rep_silence.spectral_centroid_hz.is_finite());

    let corrupt = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, f32::NAN];
    let rep_corrupt = analyze_and_extract_harmonics(&corrupt, 48_000, Some(f32::NAN));
    assert!(rep_corrupt.detected_f0_hz.is_finite());
    assert!(rep_corrupt.spectral_centroid_hz.is_finite());
    assert!(rep_corrupt.odd_even_ratio.is_finite());
    assert!(rep_corrupt.energy_coverage_ratio.is_finite());
    for (&a, &p) in rep_corrupt
        .harmonic_amplitudes
        .iter()
        .zip(rep_corrupt.harmonic_phases_norm.iter())
    {
        assert!(a.is_finite() && p.is_finite());
    }

    let zero_sr = analyze_and_extract_harmonics(&[0.5, -0.5, 0.5], 0, None);
    assert_eq!(zero_sr.detected_f0_hz, 0.0);
}

#[test]
fn bandlimited_tables_nyquist_alias_under_minus_72db() {
    let tables = build_bandlimited_tables();

    let all_sets = [&tables.saw_mips, &tables.square_mips, &tables.triangle_mips];
    for mip_set in all_sets {
        for (level, table) in mip_set.iter().enumerate() {
            let peak = table.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
            assert!(
                (peak - 1.0).abs() <= 1e-5,
                "level {level} peak {peak} not normalized to 1.0"
            );

            let mut re: Vec<f64> = table.iter().map(|&v| v as f64).collect();
            let mut im = vec![0.0_f64; BANDLIMITED_TABLE_SIZE];
            radix2_fft(&mut re, &mut im, false);

            let max_h = mip_max_harmonic(level);
            let mut in_band_energy = 0.0_f64;
            let mut alias_energy = 0.0_f64;
            for bin in 1..(BANDLIMITED_TABLE_SIZE / 2) {
                let e = re[bin] * re[bin] + im[bin] * im[bin];
                if bin <= max_h {
                    in_band_energy += e;
                } else {
                    alias_energy += e;
                }
            }
            assert!(in_band_energy > 0.0);
            let ratio_db = 10.0 * ((alias_energy + 1e-30) / in_band_energy).log10();
            assert!(
                ratio_db < -72.0,
                "level {level} alias energy {ratio_db} dB exceeded -72 dB"
            );
        }

        let top_table = &mip_set[BANDLIMITED_MIP_LEVELS - 1];
        let mut re: Vec<f64> = top_table.iter().map(|&v| v as f64).collect();
        let mut im = vec![0.0_f64; BANDLIMITED_TABLE_SIZE];
        radix2_fft(&mut re, &mut im, false);
        let fund_energy = re[1] * re[1] + im[1] * im[1];
        let mut above_energy = 0.0_f64;
        for bin in 2..=(BANDLIMITED_TABLE_SIZE / 2) {
            above_energy += re[bin] * re[bin] + im[bin] * im[bin];
        }
        let top_alias_db = 10.0 * ((above_energy + 1e-30) / fund_energy).log10();
        assert!(
            top_alias_db < -72.0,
            "top octave alias {top_alias_db} dB >= -72 dB"
        );
    }
}

#[test]
fn bandlimited_sine_table_precision() {
    let tables = build_bandlimited_tables();
    let mut max_err = 0.0_f64;
    for (idx, &v) in tables.sine_table.iter().enumerate() {
        let expected = (2.0 * PI * (idx as f64) / (BANDLIMITED_TABLE_SIZE as f64)).sin();
        let err = ((v as f64) - expected).abs();
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err <= 1e-5, "sine table max error {max_err} > 1e-5");

    let step = 2.0 * PI / (BANDLIMITED_TABLE_SIZE as f64);
    let wrap_diff = ((tables.sine_table[0] as f64)
        - (tables.sine_table[BANDLIMITED_TABLE_SIZE - 1] as f64))
        .abs();
    assert!(
        (wrap_diff - step).abs() <= 1e-4,
        "sine table periodic wrap discontinuity: {wrap_diff}"
    );
}

#[test]
fn morph_endpoints_exact_match_a_and_b() {
    let bank = factory_preset_bank();
    let a = &bank[0];
    let b = &bank[12];
    let traj = MorphTrajectory {
        source_patch_id: a.patch_id.clone(),
        target_patch_id: b.patch_id.clone(),
        curve_tension: 0.35,
        align_harmonic_phases: true,
    };

    let at_zero = interpolate_patches(a, b, 0.0, &traj);
    let at_one = interpolate_patches(a, b, 1.0, &traj);
    assert_eq!(at_zero, *a);
    assert_eq!(at_one, *b);
}

#[test]
fn morph_monotonicity_phase_alignment_and_finite() {
    let mut a = PlannerFmPatch::default();
    let mut b = PlannerFmPatch::default();
    a.master_gain_db = -12.0;
    b.master_gain_db = 0.0;
    a.additive.phases_norm[0] = 0.95;
    b.additive.phases_norm[0] = 0.05;
    a.matrix.mod_depths[1][0] = 0.2;
    b.matrix.mod_depths[1][0] = 2.2;

    let traj = MorphTrajectory {
        source_patch_id: a.patch_id.clone(),
        target_patch_id: b.patch_id.clone(),
        curve_tension: 0.4,
        align_harmonic_phases: true,
    };

    let mut prev_w = -1.0_f32;
    let mut prev_gain = -100.0_f32;
    let mut prev_depth = -100.0_f32;
    for step in 0..=20 {
        let t = (step as f32) / 20.0;
        let w = apply_tension_curve(t, traj.curve_tension);
        assert!(w >= prev_w, "tension curve non-monotonic at step {step}");
        prev_w = w;

        let mid = interpolate_patches(&a, &b, t, &traj);
        assert!(mid.validate().is_ok());
        assert!(mid.master_gain_db >= prev_gain - 1e-6);
        assert!(mid.matrix.mod_depths[1][0] >= prev_depth - 1e-6);
        prev_gain = mid.master_gain_db;
        prev_depth = mid.matrix.mod_depths[1][0];
    }

    let linear_traj = MorphTrajectory {
        source_patch_id: a.patch_id.clone(),
        target_patch_id: b.patch_id.clone(),
        curve_tension: 0.0,
        align_harmonic_phases: true,
    };
    let halfway = interpolate_patches(&a, &b, 0.5, &linear_traj);
    let ph = halfway.additive.phases_norm[0];
    assert!(
        ph < 0.01 || ph > 0.99,
        "shortest circular phase midpoint between 0.95 and 0.05 should be ~0.0, got {ph}"
    );
}

#[test]
fn compile_plan_formant_lut_and_nyquist_rolloff() {
    let bank = factory_preset_bank();
    let patch = &bank[12];
    for sr in [44_100_u32, 48_000_u32, 96_000_u32] {
        let plan = compile_fm_additive_plan(patch, sr);
        assert!(plan.nyquist_rolloff_hz.is_finite());
        assert!(plan.nyquist_rolloff_hz > 0.0);
        assert!(plan.nyquist_rolloff_hz < (sr as f32) * 0.5);
        for &g in &plan.formant_gain_lut {
            assert!(g.is_finite() && (0.0..=4.0).contains(&g));
        }
    }
    let p44 = compile_fm_additive_plan(patch, 44_100);
    let p96 = compile_fm_additive_plan(patch, 96_000);
    assert!(p96.nyquist_rolloff_hz > p44.nyquist_rolloff_hz);
}

#[test]
fn compile_plan_hash_determinism() {
    let bank = factory_preset_bank();
    let patch = &bank[4];
    let baseline = compile_fm_additive_plan(patch, 48_000).plan_hash_fnv1a64;
    for _ in 0..50 {
        let next = compile_fm_additive_plan(patch, 48_000).plan_hash_fnv1a64;
        assert_eq!(next, baseline);
    }
}

#[test]
fn factory_presets_count_32_unique_ids_and_zh_cn() {
    let bank = factory_preset_bank();
    assert_eq!(bank.len(), FACTORY_PRESET_COUNT);
    assert_eq!(bank.len(), 32);

    let mut ids = BTreeSet::new();
    let mut categories: BTreeMap<String, usize> = BTreeMap::new();

    for patch in &bank {
        assert!(!patch.patch_id.trim().is_empty());
        assert!(
            ids.insert(patch.patch_id.clone()),
            "duplicate patch_id: {}",
            patch.patch_id
        );
        assert!(!patch.patch_name.trim().is_empty());
        assert!(!patch.category.trim().is_empty());
        assert!(
            patch.patch_name.chars().any(is_cjk_ideograph),
            "patch_name not zh-CN: {}",
            patch.patch_name
        );
        assert!(
            patch.category.chars().any(is_cjk_ideograph),
            "category not zh-CN: {}",
            patch.category
        );
        *categories.entry(patch.category.clone()).or_insert(0) += 1;
    }

    assert_eq!(categories.len(), 8);
    for (cat, count) in &categories {
        assert_eq!(*count, 4, "category {cat} should have 4 presets");
    }
}

#[test]
fn factory_presets_all_compile_cleanly() {
    let bank = factory_preset_bank();
    let mut hashes = BTreeSet::new();
    for patch in &bank {
        let clean = patch.sanitized();
        assert!(clean.validate().is_ok());
        let plan_a = compile_fm_additive_plan(&clean, 48_000);
        let plan_b = compile_fm_additive_plan(&clean, 48_000);
        assert_eq!(plan_a.plan_hash_fnv1a64, plan_b.plan_hash_fnv1a64);
        assert!(hashes.insert(plan_a.plan_hash_fnv1a64));
    }
    assert_eq!(hashes.len(), FACTORY_PRESET_COUNT);
}

#[test]
fn patch_dto_serde_roundtrip_and_sanitize() {
    let mut patch = factory_preset_bank()[0].clone();
    patch.master_gain_db = f32::NAN;
    patch.operators[0].ratio = f32::INFINITY;
    patch.additive.amplitudes[10] = -5.0;
    patch.mseg_channels[0].point_count = 1;
    patch.sanitize();
    assert!(patch.validate().is_ok());

    let json = serde_json::to_string(&patch);
    assert!(json.is_ok());
    if let Ok(text) = json {
        let decoded: Result<PlannerFmPatch, _> = serde_json::from_str(&text);
        assert!(decoded.is_ok());
        if let Ok(restored) = decoded {
            assert_eq!(restored, patch);
        }
    }
}

fn is_cjk_ideograph(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("fm_harmonic_resynth_planner");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else {
        return;
    };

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

    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        checked.insert(name.to_owned());
        let is_tests = name == "tests.rs";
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

    for expected in [
        "mod.rs",
        "patch_dto.rs",
        "harmonic_extractor.rs",
        "bandlimited_tables.rs",
        "morph_planner.rs",
        "factory_presets.rs",
        "error.rs",
        "tests.rs",
    ] {
        assert!(
            checked.contains(expected),
            "expected source file {expected} missing"
        );
    }
}
