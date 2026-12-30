use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

use super::{
    BandFilterSpec, COMMERCIAL_VOCODER_PRESET_COUNT, PLANNER_ENVELOPE_BINS, PLANNER_MAX_BANDS,
    PLANNER_MAX_LPC_ORDER, PlannerBandScale, PlannerCarrierKind, PlannerEngineMode,
    VocoderPresetCategory, bark_to_hz, commercial_vocoder_presets, compute_band_layout, erb_to_hz,
    find_vocoder_preset_by_id, hz_to_bark, hz_to_erb, predict_formant_band_mapping,
    solve_levinson_durbin_lpc, vocoder_presets_by_category,
};

fn build_synthetic_all_pole_autocorr(
    formants_hz_bw: &[(f64, f64)],
    sample_rate_hz: f64,
    max_lag: usize,
) -> Vec<f64> {
    let mut poly = vec![1.0_f64];
    for &(freq_hz, bw_hz) in formants_hz_bw {
        let radius = (-PI * bw_hz / sample_rate_hz).exp();
        let theta = TAU * freq_hz / sample_rate_hz;
        let q = [1.0, -2.0 * radius * theta.cos(), radius * radius];
        let mut next = vec![0.0_f64; poly.len() + 2];
        for (i, &p) in poly.iter().enumerate() {
            for (j, &c) in q.iter().enumerate() {
                next[i + j] += p * c;
            }
        }
        poly = next;
    }

    let ir_len = 2_048usize;
    let mut ir = vec![0.0_f64; ir_len];
    for n in 0..ir_len {
        let mut val = if n == 0 { 1.0 } else { 0.0 };
        for (k, &a_k) in poly.iter().enumerate().skip(1) {
            if n >= k {
                val -= a_k * ir[n - k];
            }
        }
        ir[n] = val;
    }

    let mut autocorr = vec![0.0_f64; max_lag + 1];
    for (lag, slot) in autocorr.iter_mut().enumerate() {
        let mut sum = 0.0_f64;
        for n in 0..(ir_len - lag) {
            sum += ir[n] * ir[n + lag];
        }
        *slot = sum;
    }
    autocorr
}

#[test]
fn analog_log_bark_erb_layouts_are_strictly_monotonic_and_nyquist_safe() {
    let band_counts = [8usize, 16, 24, 32];
    let sample_rates = [44_100.0_f64, 48_000.0, 96_000.0];
    let bw_scales = [0.5_f64, 1.0, 2.0];

    for scale in PlannerBandScale::ALL {
        for &sr in &sample_rates {
            let nyquist_cap = 0.45 * sr;
            for &count in &band_counts {
                for &bw_scale in &bw_scales {
                    let plan = compute_band_layout(count, scale, 80.0, 16_000.0, sr, bw_scale);
                    assert_eq!(plan.active_bands, count);
                    assert_eq!(plan.scale, scale);
                    assert!((plan.sample_rate_hz - sr).abs() < 1.0e-9);

                    let mut prev_center = 0.0_f64;
                    for (i, &b) in plan.bands.iter().enumerate().take(count) {
                        assert_eq!(usize::from(b.index), i);
                        assert!(b.center_hz.is_finite());
                        assert!(b.low_edge_hz.is_finite());
                        assert!(b.high_edge_hz.is_finite());
                        assert!(b.bandwidth_hz.is_finite() && b.bandwidth_hz >= 1.0);
                        assert!(
                            b.center_hz > prev_center,
                            "non-monotonic center for {:?} n={} sr={}: {} <= {}",
                            scale,
                            count,
                            sr,
                            b.center_hz,
                            prev_center
                        );
                        assert!(
                            b.center_hz <= nyquist_cap + 1.0e-9,
                            "center exceeded nyquist cap for {:?}: {} > {}",
                            scale,
                            b.center_hz,
                            nyquist_cap
                        );
                        assert!(b.low_edge_hz <= b.center_hz + 1.0e-9);
                        assert!(b.high_edge_hz >= b.center_hz - 1.0e-9);
                        assert!(
                            (0.5..=40.0).contains(&b.q_factor),
                            "q_factor out of bounds for {:?}: {}",
                            scale,
                            b.q_factor
                        );
                        prev_center = b.center_hz;
                    }

                    for inactive in &plan.bands[count..PLANNER_MAX_BANDS] {
                        assert_eq!(*inactive, BandFilterSpec::ZERO);
                    }
                }
            }
        }
    }
}

#[test]
fn bark_and_erb_forward_inverse_roundtrip_error_le_1e6() {
    let mut max_bark_err = 0.0_f64;
    let mut max_erb_err = 0.0_f64;

    for step in 0..=440 {
        let freq_hz = 20.0 + (22_030.0 * f64::from(step)) / 440.0;
        let bark = hz_to_bark(freq_hz);
        let recovered_bark_hz = bark_to_hz(bark);
        let bark_err = (recovered_bark_hz - freq_hz).abs();
        max_bark_err = max_bark_err.max(bark_err);

        let erb = hz_to_erb(freq_hz);
        let recovered_erb_hz = erb_to_hz(erb);
        let erb_err = (recovered_erb_hz - freq_hz).abs();
        max_erb_err = max_erb_err.max(erb_err);
    }

    assert!(
        max_bark_err <= 1.0e-6,
        "Bark roundtrip max error exceeded 1e-6: {}",
        max_bark_err
    );
    assert!(
        max_erb_err <= 1.0e-6,
        "ERB roundtrip max error exceeded 1e-6: {}",
        max_erb_err
    );
}

#[test]
fn levinson_durbin_synthetic_formant_recovers_peaks_and_stability() {
    let sample_rate_hz = 16_000.0_f64;
    let target_formants = [
        (730.0_f64, 80.0_f64),
        (1_090.0_f64, 90.0_f64),
        (2_440.0_f64, 120.0_f64),
        (3_400.0_f64, 150.0_f64),
    ];
    let autocorr = build_synthetic_all_pole_autocorr(&target_formants, sample_rate_hz, 12);
    let report = solve_levinson_durbin_lpc(&autocorr, 12, sample_rate_hz);

    assert_eq!(report.order, 12);
    assert!((report.a_coeffs[0] - 1.0).abs() < 1.0e-12);
    assert!(report.is_strictly_stable);
    assert!(report.max_abs_reflection <= 0.995);
    assert!(report.max_abs_reflection > 0.1);
    assert!(report.prediction_gain > 5.0);
    for &k in &report.reflection_k[..12] {
        assert!(k.is_finite() && k.abs() <= 0.995);
    }
    assert_eq!(report.spectral_envelope_db.len(), PLANNER_ENVELOPE_BINS);
    for &db in &report.spectral_envelope_db {
        assert!(db.is_finite() && (-60.0..=60.0).contains(&db));
    }

    for (idx, &(expected_hz, _)) in target_formants.iter().enumerate() {
        let estimated = f64::from(report.formant_peaks_hz[idx]);
        assert!(
            (estimated - expected_hz).abs() < 60.0,
            "formant F{} mismatch: expected {} Hz, got {} Hz (all={:?})",
            idx + 1,
            expected_hz,
            estimated,
            report.formant_peaks_hz
        );
    }
}

#[test]
fn levinson_durbin_zero_and_degenerate_autocorr_safe_fallback() {
    let cases: [&[f64]; 5] = [
        &[],
        &[0.0; 17],
        &[-5.0, 1.0, 0.5, 0.25],
        &[f64::NAN, 1.0, 0.5, 0.25],
        &[f64::INFINITY, f64::NAN, f64::NEG_INFINITY],
    ];

    for autocorr in cases {
        let report = solve_levinson_durbin_lpc(autocorr, 16, 48_000.0);
        assert!((report.a_coeffs[0] - 1.0).abs() < 1.0e-12);
        for &a in &report.a_coeffs[1..] {
            assert_eq!(a, 0.0);
        }
        for &k in &report.reflection_k {
            assert_eq!(k, 0.0);
        }
        assert_eq!(report.prediction_gain, 1.0);
        assert_eq!(report.max_abs_reflection, 0.0);
        assert!(report.is_strictly_stable);
        assert_eq!(report.formant_peaks_hz, [0.0; 4]);
        assert_eq!(report.spectral_envelope_db, [0.0; PLANNER_ENVELOPE_BINS]);
    }
}

#[test]
fn levinson_durbin_ill_conditioned_autocorr_clamps_reflection_and_stays_stable() {
    let mut near_singular = [0.0_f64; PLANNER_MAX_LPC_ORDER + 1];
    for (lag, slot) in near_singular.iter_mut().enumerate() {
        *slot = 1.0 - 1.0e-7 * (lag as f64);
    }
    let report = solve_levinson_durbin_lpc(&near_singular, PLANNER_MAX_LPC_ORDER, 48_000.0);
    assert!(report.is_strictly_stable);
    assert!(report.max_abs_reflection <= 0.995);
    assert!(report.prediction_gain.is_finite() && report.prediction_gain >= 1.0);
    for &a in &report.a_coeffs {
        assert!(a.is_finite());
    }
    for &db in &report.spectral_envelope_db {
        assert!(db.is_finite());
    }
}

#[test]
fn formant_shift_mapping_monotonic_and_clamped() {
    let plan = compute_band_layout(
        24,
        PlannerBandScale::ErbModern,
        80.0,
        14_000.0,
        48_000.0,
        1.0,
    );
    let max_idx = (plan.active_bands - 1) as f32;

    let identity = predict_formant_band_mapping(&plan, 0.0);
    for (i, &mapped) in identity.iter().take(plan.active_bands).enumerate() {
        assert!(
            (mapped - (i as f32)).abs() < 1.0e-5,
            "identity shift mismatch at {}: {}",
            i,
            mapped
        );
    }
    for &inactive in &identity[plan.active_bands..PLANNER_MAX_BANDS] {
        assert_eq!(inactive, 0.0);
    }

    let up = predict_formant_band_mapping(&plan, 7.0);
    let down = predict_formant_band_mapping(&plan, -7.0);
    for i in 0..plan.active_bands {
        assert!((0.0..=max_idx).contains(&up[i]));
        assert!((0.0..=max_idx).contains(&down[i]));
        assert!(up[i] >= identity[i] - 1.0e-5);
        assert!(down[i] <= identity[i] + 1.0e-5);
        if i > 0 {
            assert!(up[i] >= up[i - 1]);
            assert!(down[i] >= down[i - 1]);
        }
    }
    assert!(up[12] > identity[12] + 1.0);
    assert!(down[12] < identity[12] - 1.0);

    let nan_map = predict_formant_band_mapping(&plan, f64::NAN);
    assert_eq!(nan_map, identity);
}

#[test]
fn preset_bank_24_unique_valid_and_pure_zh() {
    let presets = commercial_vocoder_presets();
    assert_eq!(presets.len(), COMMERCIAL_VOCODER_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut modes = BTreeSet::new();
    let mut scales = BTreeSet::new();
    let mut carriers = BTreeSet::new();
    let mut band_counts = BTreeSet::new();
    let mut sib_modes = BTreeSet::new();

    for category in VocoderPresetCategory::ALL {
        let items = vocoder_presets_by_category(category);
        assert_eq!(
            items.len(),
            4,
            "category {:?} must have exactly 4 presets",
            category
        );
    }

    for (expected_id, preset) in presets.iter().enumerate() {
        assert_eq!(usize::from(preset.id), expected_id);
        assert!(ids.insert(preset.id), "duplicate preset id {}", preset.id);
        assert!(
            names.insert(preset.name_zh),
            "duplicate preset name {}",
            preset.name_zh
        );
        assert_eq!(find_vocoder_preset_by_id(preset.id), Some(preset));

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

        assert!(matches!(preset.band_count, 8 | 16 | 24 | 32));
        assert!((40.0..=400.0).contains(&preset.min_hz));
        assert!((2_000.0..=18_000.0).contains(&preset.max_hz));
        assert!(preset.max_hz >= preset.min_hz * 4.0);
        assert!((0.5..=200.0).contains(&preset.env_attack_ms));
        assert!((5.0..=1_500.0).contains(&preset.env_release_ms));
        assert!((-12.0..=12.0).contains(&preset.formant_shift_semitones));
        assert!((0.25..=3.0).contains(&preset.bandwidth_scale));
        assert!((8..=16).contains(&preset.lpc_order));
        assert!(preset.sibilance_mode_index <= 2);
        assert!((0.0..=1.0).contains(&preset.sibilance_sensitivity));
        assert!((0.0..=1.0).contains(&preset.dry_wet_mix));

        modes.insert(preset.mode);
        scales.insert(preset.scale);
        carriers.insert(preset.carrier);
        band_counts.insert(preset.band_count);
        sib_modes.insert(preset.sibilance_mode_index);
    }

    assert_eq!(modes.len(), PlannerEngineMode::ALL.len());
    assert_eq!(scales.len(), PlannerBandScale::ALL.len());
    assert_eq!(carriers.len(), PlannerCarrierKind::ALL.len());
    assert_eq!(band_counts.len(), 4);
    assert_eq!(sib_modes.len(), 3);
    assert!(find_vocoder_preset_by_id(999).is_none());
}

#[test]
fn deterministic_repeat_execution_bit_exact() {
    let plan_a = compute_band_layout(
        32,
        PlannerBandScale::BarkPerceptual,
        65.0,
        15_500.0,
        48_000.0,
        1.15,
    );
    let plan_b = compute_band_layout(
        32,
        PlannerBandScale::BarkPerceptual,
        65.0,
        15_500.0,
        48_000.0,
        1.15,
    );
    assert_eq!(plan_a, plan_b);

    let map_a = predict_formant_band_mapping(&plan_a, -3.5);
    let map_b = predict_formant_band_mapping(&plan_b, -3.5);
    for i in 0..PLANNER_MAX_BANDS {
        assert_eq!(map_a[i].to_bits(), map_b[i].to_bits());
    }

    let autocorr =
        build_synthetic_all_pole_autocorr(&[(650.0, 85.0), (1_700.0, 110.0)], 48_000.0, 14);
    let lpc_a = solve_levinson_durbin_lpc(&autocorr, 14, 48_000.0);
    let lpc_b = solve_levinson_durbin_lpc(&autocorr, 14, 48_000.0);
    assert_eq!(lpc_a, lpc_b);
    for i in 0..=PLANNER_MAX_LPC_ORDER {
        assert_eq!(lpc_a.a_coeffs[i].to_bits(), lpc_b.a_coeffs[i].to_bits());
    }
    for i in 0..PLANNER_ENVELOPE_BINS {
        assert_eq!(
            lpc_a.spectral_envelope_db[i].to_bits(),
            lpc_b.spectral_envelope_db[i].to_bits()
        );
    }
}

#[test]
fn band_layout_degenerate_and_non_finite_inputs_safe() {
    let plan = compute_band_layout(
        0,
        PlannerBandScale::BarkPerceptual,
        f64::NAN,
        f64::INFINITY,
        f64::NAN,
        f64::NEG_INFINITY,
    );
    assert_eq!(plan.active_bands, 1);
    assert!(plan.bands[0].center_hz.is_finite());
    assert!((0.5..=40.0).contains(&plan.bands[0].q_factor));

    let swapped = compute_band_layout(
        16,
        PlannerBandScale::AnalogLog,
        12_000.0,
        120.0,
        48_000.0,
        1.0,
    );
    assert_eq!(swapped.active_bands, 16);
    assert!(swapped.bands[0].center_hz < swapped.bands[15].center_hz);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("vocoder_filterbank_planner");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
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
        assert!(
            !content.contains(star_slash),
            "block comment close in {:?}",
            path
        );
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
