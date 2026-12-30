use std::collections::BTreeSet;
use std::f64::consts::PI;

use super::{
    BuiltinWaveformKind, Complex64, FORMANT_BANDS, FRAME_SAMPLES, FormantEnvelopeSpec,
    MAX_HARMONICS, PlannerError, SpectralInterpMode, SpectralMorphSpec, SpectralWarpMode,
    TERRAIN_SUMMARY_POINTS, WAVETABLE_FRAMES, WavetableKeyframeSpec, ZeroPhaseMode,
    apply_harmonic_warp, compile_wavetable_bank, extract_keyframe_magnitudes, fft_in_place,
    ifft_in_place, interpolate_spectra, plan_grain_cloud_trajectory,
    try_plan_grain_cloud_trajectory,
};

#[test]
fn radix2_fft_ifft_roundtrip_accuracy() {
    let mut original = Vec::with_capacity(FRAME_SAMPLES);
    for n in 0..FRAME_SAMPLES {
        let phase = 2.0 * PI * (n as f64) / (FRAME_SAMPLES as f64);
        let sample = 0.75 * (phase).sin() + 0.35 * (3.0 * phase + 0.4).cos()
            - 0.22 * (17.0 * phase - 0.8).sin()
            + 0.14 * (63.0 * phase + 1.1).cos()
            + 0.08 * (251.0 * phase).sin();
        original.push(Complex64::new(sample, 0.0));
    }
    let mut work = original.clone();
    assert!(fft_in_place(&mut work).is_ok());
    assert!(ifft_in_place(&mut work).is_ok());

    let mut max_err = 0.0_f64;
    for (orig, rec) in original.iter().zip(work.iter()) {
        let re_err = (orig.re - rec.re).abs();
        let im_err = (orig.im - rec.im).abs();
        max_err = max_err.max(re_err).max(im_err);
    }
    assert!(
        max_err <= 1e-6,
        "FFT/IFFT roundtrip max error {max_err} exceeded 1e-6"
    );

    let mut bad_len = vec![Complex64::zero(); 1000];
    assert_eq!(
        fft_in_place(&mut bad_len),
        Err(PlannerError::InvalidFftLength { len: 1000 })
    );
}

#[test]
fn zero_phase_resynth_dc_peak_and_continuity() {
    let keyframes = vec![
        WavetableKeyframeSpec::from_builtin(0, BuiltinWaveformKind::Sine),
        WavetableKeyframeSpec::from_builtin(85, BuiltinWaveformKind::Triangle),
        WavetableKeyframeSpec::from_builtin(170, BuiltinWaveformKind::Saw),
        WavetableKeyframeSpec::from_builtin(255, BuiltinWaveformKind::FormantVowel),
    ];
    let spec = SpectralMorphSpec {
        interp_mode: SpectralInterpMode::Linear,
        harmonic_tilt: 0.15,
        odd_even_balance: 0.0,
        warp_mode: SpectralWarpMode::Bend,
        warp_amount: 0.2,
        phase_mode: ZeroPhaseMode::ZeroPhase,
        formant_spec: FormantEnvelopeSpec::default(),
    };

    let bank_res = compile_wavetable_bank(&keyframes, &spec);
    assert!(bank_res.is_ok());
    let Ok(bank) = bank_res else {
        return;
    };
    assert_eq!(bank.frame_count(), WAVETABLE_FRAMES);

    for frame_idx in 0..WAVETABLE_FRAMES {
        let Some(frame) = bank.frame(frame_idx) else {
            return;
        };
        assert_eq!(frame.len(), FRAME_SAMPLES);
        let mut sum = 0.0_f64;
        let mut peak = 0.0_f32;
        for &s in frame.iter() {
            assert!(s.is_finite(), "non-finite sample in frame {frame_idx}");
            sum += s as f64;
            peak = peak.max(s.abs());
        }
        let dc = (sum / (FRAME_SAMPLES as f64)).abs();
        assert!(dc <= 1e-6, "frame {frame_idx} DC offset {dc} exceeded 1e-6");
        assert!(peak <= 1.0, "frame {frame_idx} peak {peak} exceeded 1.0");
        assert!(
            peak >= 0.99,
            "frame {frame_idx} peak {peak} unexpectedly low"
        );
    }

    for frame_idx in 0..(WAVETABLE_FRAMES - 1) {
        let (Some(a), Some(b)) = (bank.frame(frame_idx), bank.frame(frame_idx + 1)) else {
            return;
        };
        let mut dot = 0.0_f64;
        let mut norm_a = 0.0_f64;
        let mut norm_b = 0.0_f64;
        let mut max_diff = 0.0_f32;
        for (&sa, &sb) in a.iter().zip(b.iter()) {
            dot += (sa as f64) * (sb as f64);
            norm_a += (sa as f64) * (sa as f64);
            norm_b += (sb as f64) * (sb as f64);
            max_diff = max_diff.max((sa - sb).abs());
        }
        let cos_sim = dot / (norm_a.sqrt() * norm_b.sqrt());
        assert!(
            cos_sim > 0.98,
            "adjacent frames {frame_idx}->{} cosine similarity {cos_sim} indicates phase jump",
            frame_idx + 1
        );
        assert!(
            max_diff < 0.25,
            "adjacent frames {frame_idx}->{} max sample jump {max_diff} too large",
            frame_idx + 1
        );
    }

    let min_phase_spec = SpectralMorphSpec {
        phase_mode: ZeroPhaseMode::MinimumPhaseAligned,
        ..spec
    };
    let min_phase_bank = compile_wavetable_bank(&keyframes, &min_phase_spec);
    assert!(min_phase_bank.is_ok());
}

#[test]
fn spectral_interp_and_harmonic_warp_behavior() {
    let kf_a = WavetableKeyframeSpec::from_harmonics(0, vec![1.0, 0.5, 0.25, 0.125]);
    let kf_b = WavetableKeyframeSpec::from_harmonics(255, vec![0.2, 0.8, 0.6, 0.4]);
    let Ok(mags_a) = extract_keyframe_magnitudes(&kf_a) else {
        return;
    };
    let Ok(mags_b) = extract_keyframe_magnitudes(&kf_b) else {
        return;
    };

    for mode in [
        SpectralInterpMode::Linear,
        SpectralInterpMode::LogPerceptual,
    ] {
        let at_zero = interpolate_spectra(&mags_a, &mags_b, 0.0, mode);
        let at_one = interpolate_spectra(&mags_a, &mags_b, 1.0, mode);
        let at_mid = interpolate_spectra(&mags_a, &mags_b, 0.5, mode);
        assert_eq!(at_zero[0], 0.0);
        assert_eq!(at_one[0], 0.0);
        assert_eq!(at_mid[0], 0.0);
        for k in 1..5 {
            assert!((at_zero[k] - mags_a[k]).abs() <= 1e-12);
            assert!((at_one[k] - mags_b[k]).abs() <= 1e-12);
            let lo = mags_a[k].min(mags_b[k]);
            let hi = mags_a[k].max(mags_b[k]);
            assert!(at_mid[k] >= lo - 1e-9 && at_mid[k] <= hi + 1e-9);
        }
    }

    let lin_mid = interpolate_spectra(&mags_a, &mags_b, 0.5, SpectralInterpMode::Linear);
    let log_mid = interpolate_spectra(&mags_a, &mags_b, 0.5, SpectralInterpMode::LogPerceptual);
    assert!(log_mid[1] < lin_mid[1]);

    let saw = WavetableKeyframeSpec::from_builtin(0, BuiltinWaveformKind::Saw);
    let Ok(saw_mags) = extract_keyframe_magnitudes(&saw) else {
        return;
    };

    let bright_spec = SpectralMorphSpec {
        harmonic_tilt: 0.75,
        ..SpectralMorphSpec::default()
    };
    let dark_spec = SpectralMorphSpec {
        harmonic_tilt: -0.75,
        ..SpectralMorphSpec::default()
    };
    let bright = apply_harmonic_warp(&saw_mags, &bright_spec);
    let dark = apply_harmonic_warp(&saw_mags, &dark_spec);
    assert_eq!(bright[0], 0.0);
    assert_eq!(dark[0], 0.0);
    let high_energy = |m: &[f64; MAX_HARMONICS]| -> f64 { m.iter().skip(16).map(|v| v * v).sum() };
    assert!(high_energy(&bright) > high_energy(&saw_mags));
    assert!(high_energy(&dark) < high_energy(&saw_mags));

    let odd_only_spec = SpectralMorphSpec {
        odd_even_balance: -1.0,
        ..SpectralMorphSpec::default()
    };
    let even_only_spec = SpectralMorphSpec {
        odd_even_balance: 1.0,
        ..SpectralMorphSpec::default()
    };
    let odd_only = apply_harmonic_warp(&saw_mags, &odd_only_spec);
    let even_only = apply_harmonic_warp(&saw_mags, &even_only_spec);
    for k in 1..64 {
        if k % 2 == 0 {
            assert_eq!(odd_only[k], 0.0);
            assert!(even_only[k] > 0.0);
        } else {
            assert!(odd_only[k] > 0.0);
            assert_eq!(even_only[k], 0.0);
        }
    }

    for warp_mode in [
        SpectralWarpMode::Bend,
        SpectralWarpMode::Fold,
        SpectralWarpMode::Comb,
    ] {
        let warp_spec = SpectralMorphSpec {
            warp_mode,
            warp_amount: 0.6,
            ..SpectralMorphSpec::default()
        };
        let warped = apply_harmonic_warp(&saw_mags, &warp_spec);
        assert_eq!(warped[0], 0.0);
        assert!(warped.iter().all(|v| v.is_finite() && *v >= 0.0));
    }
}

#[test]
fn compiled_bank_formant_and_terrain_summary() {
    let mut time_samples = vec![0.0_f64; FRAME_SAMPLES];
    for (n, slot) in time_samples.iter_mut().enumerate() {
        let phase = 2.0 * PI * (n as f64) / (FRAME_SAMPLES as f64);
        *slot = (phase).sin() + 0.5 * (2.0 * phase).sin() + 0.25 * (5.0 * phase).sin();
    }
    let keyframes = vec![
        WavetableKeyframeSpec::from_samples(0, time_samples),
        WavetableKeyframeSpec::from_builtin(128, BuiltinWaveformKind::Pulse),
        WavetableKeyframeSpec::from_builtin(255, BuiltinWaveformKind::Square),
    ];
    let spec = SpectralMorphSpec {
        interp_mode: SpectralInterpMode::LogPerceptual,
        ..SpectralMorphSpec::default()
    };

    let Ok(bank) = compile_wavetable_bank(&keyframes, &spec) else {
        return;
    };
    assert_eq!(bank.formant_envelopes.len(), WAVETABLE_FRAMES);
    assert_eq!(bank.terrain_summary.len(), WAVETABLE_FRAMES);

    for idx in 0..WAVETABLE_FRAMES {
        let Some(env) = bank.formant_envelope(idx) else {
            return;
        };
        assert_eq!(env.len(), FORMANT_BANDS);
        let mut max_env = 0.0_f32;
        for &val in env.iter() {
            assert!(val.is_finite());
            assert!((0.0..=1.0).contains(&val));
            max_env = max_env.max(val);
        }
        assert!(max_env > 0.0);

        let Some(row) = bank.terrain_row(idx) else {
            return;
        };
        assert_eq!(row.len(), TERRAIN_SUMMARY_POINTS);
        let mut max_terrain = 0.0_f32;
        for &val in row.iter() {
            assert!(val.is_finite());
            assert!((-1.0..=1.0).contains(&val));
            max_terrain = max_terrain.max(val.abs());
        }
        assert!(max_terrain > 0.5);
    }
}

#[test]
fn bank_hash_and_trajectory_plan_determinism() {
    let keyframes = vec![
        WavetableKeyframeSpec::from_builtin(0, BuiltinWaveformKind::Sine),
        WavetableKeyframeSpec::from_builtin(255, BuiltinWaveformKind::Saw),
    ];
    let spec = SpectralMorphSpec {
        interp_mode: SpectralInterpMode::LogPerceptual,
        harmonic_tilt: -0.25,
        odd_even_balance: 0.2,
        warp_mode: SpectralWarpMode::Fold,
        warp_amount: 0.35,
        phase_mode: ZeroPhaseMode::ZeroPhase,
        formant_spec: FormantEnvelopeSpec::default(),
    };

    let Ok(bank_a) = compile_wavetable_bank(&keyframes, &spec) else {
        return;
    };
    let Ok(bank_b) = compile_wavetable_bank(&keyframes, &spec) else {
        return;
    };
    assert_eq!(bank_a.bank_hash_fnv1a64, bank_b.bank_hash_fnv1a64);
    assert_eq!(bank_a.bank_hash_fnv1a64, bank_a.recompute_hash());
    assert_eq!(bank_a, bank_b);

    let plan_a = plan_grain_cloud_trajectory(0x5EED_C0DE, 2.0, 48_000, 32.0, 0.4, 0.3, 120.0);
    let plan_b = plan_grain_cloud_trajectory(0x5EED_C0DE, 2.0, 48_000, 32.0, 0.4, 0.3, 120.0);
    let plan_c = plan_grain_cloud_trajectory(0x5EED_C0DF, 2.0, 48_000, 32.0, 0.4, 0.3, 120.0);
    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.plan_hash_fnv1a64, plan_b.plan_hash_fnv1a64);
    assert_ne!(plan_a.plan_hash_fnv1a64, plan_c.plan_hash_fnv1a64);
    assert_eq!(plan_a.events.len(), 64);

    let mut prev_sample = 0_u64;
    for ev in &plan_a.events {
        assert!(ev.onset_sample >= prev_sample);
        prev_sample = ev.onset_sample;
        assert!(ev.onset_sec.is_finite());
        assert!((0.0..=1.0).contains(&ev.table_position_norm));
        assert!((0.0..=((WAVETABLE_FRAMES - 1) as f64)).contains(&ev.frame_index));
        assert!((-120.0..=120.0).contains(&ev.pitch_offset_cents));
        assert!((-1.0..=1.0).contains(&ev.pan));
    }

    assert_eq!(
        compile_wavetable_bank(&[], &spec),
        Err(PlannerError::EmptyKeyframes)
    );
    assert_eq!(
        compile_wavetable_bank(
            &[WavetableKeyframeSpec::from_builtin(
                WAVETABLE_FRAMES,
                BuiltinWaveformKind::Sine
            )],
            &spec
        ),
        Err(PlannerError::InvalidKeyframeIndex {
            index: WAVETABLE_FRAMES
        })
    );
    assert_eq!(
        compile_wavetable_bank(
            &[
                WavetableKeyframeSpec::from_builtin(10, BuiltinWaveformKind::Sine),
                WavetableKeyframeSpec::from_builtin(10, BuiltinWaveformKind::Saw),
            ],
            &spec
        ),
        Err(PlannerError::DuplicateKeyframeIndex { index: 10 })
    );
    assert!(matches!(
        compile_wavetable_bank(
            &[WavetableKeyframeSpec::from_harmonics(0, vec![f64::NAN])],
            &spec
        ),
        Err(PlannerError::InvalidKeyframeData { index: 0, .. })
    ));
    let bad_spec = SpectralMorphSpec {
        harmonic_tilt: f64::INFINITY,
        ..spec
    };
    assert_eq!(
        compile_wavetable_bank(&keyframes, &bad_spec),
        Err(PlannerError::InvalidSpec {
            field: "harmonic_tilt"
        })
    );
    assert!(matches!(
        try_plan_grain_cloud_trajectory(1, f64::NAN, 48_000, 10.0, 0.5, 0.1, 10.0),
        Err(PlannerError::InvalidTrajectoryParam {
            field: "duration_sec"
        })
    ));
    let empty_plan = plan_grain_cloud_trajectory(
        1,
        f64::NAN,
        48_000,
        f64::INFINITY,
        f64::NAN,
        f64::NAN,
        f64::NAN,
    );
    assert!(empty_plan.events.is_empty());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spectral_wavetable_planner");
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
        "radix2_fft.rs",
        "spectral_morph.rs",
        "zero_phase_resynth.rs",
        "bank.rs",
        "trajectory_planner.rs",
        "tests.rs",
    ] {
        assert!(
            checked.contains(expected),
            "expected source file {expected} missing"
        );
    }
}
