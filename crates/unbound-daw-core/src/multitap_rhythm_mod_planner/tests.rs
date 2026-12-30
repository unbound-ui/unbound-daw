use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::{
    GOLDEN_RATIO, MAX_BBD_CUTOFF_HZ, MAX_TAP_GAIN_DB, MIN_BBD_CUTOFF_HZ, MIN_TAP_GAIN_DB,
    MODFX_FACTORY_PRESET_COUNT, MODFX_PLANNER_MAX_TAPS, ModFxPlannerError, PlannerAnalogColorMode,
    PlannerModEffectKind, PlannerModFxPatch, PlannerSyncNoteDivision, PlannerTapTimeMode,
    RhythmGridRequest, TapRhythmPattern, compile_mod_fx_plan, factory_preset_bank_24,
    generate_rhythm_taps, plan_synced_lfo_phases,
};

fn base_request(pattern: TapRhythmPattern, active_tap_count: u8) -> RhythmGridRequest {
    RhythmGridRequest {
        pattern,
        active_tap_count,
        bpm: 120.0,
        base_division: PlannerSyncNoteDivision::Eighth,
        swing_pct: 0.0,
        stereo_spread: 0.8,
        gain_slope_db: -2.0,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn rhythm_straight_dotted_triplet_ratios() {
    let straight = generate_rhythm_taps(&base_request(TapRhythmPattern::StraightGrid, 6))
        .expect("straight grid should succeed");
    let dotted = generate_rhythm_taps(&base_request(TapRhythmPattern::DottedSyncopation, 6))
        .expect("dotted grid should succeed");
    let triplet = generate_rhythm_taps(&base_request(TapRhythmPattern::TripletCascade, 6))
        .expect("triplet grid should succeed");

    for idx in 0..6 {
        let s = f64::from(straight[idx].delay_ms);
        let d = f64::from(dotted[idx].delay_ms);
        let t = f64::from(triplet[idx].delay_ms);
        assert!(
            ((d / s) - 1.5).abs() <= 1e-4,
            "dotted ratio mismatch at tap {idx}: {}",
            d / s
        );
        assert!(
            ((t / s) - (2.0 / 3.0)).abs() <= 1e-4,
            "triplet ratio mismatch at tap {idx}: {}",
            t / s
        );
    }
}

#[test]
fn rhythm_golden_ratio_accelerando_and_ritardando() {
    let accel_req = RhythmGridRequest {
        pattern: TapRhythmPattern::GoldenRatioAccelerando,
        active_tap_count: 6,
        bpm: 120.0,
        base_division: PlannerSyncNoteDivision::Quarter,
        swing_pct: 0.0,
        stereo_spread: 0.75,
        gain_slope_db: -1.5,
    };
    let accel = generate_rhythm_taps(&accel_req).expect("golden accelerando should succeed");

    let mut prev_gap = f64::from(accel[0].delay_ms);
    for idx in 1..6 {
        let gap = f64::from(accel[idx].delay_ms) - f64::from(accel[idx - 1].delay_ms);
        let ratio = prev_gap / gap;
        assert!(
            (ratio - GOLDEN_RATIO).abs() <= 1e-4,
            "accelerando ratio mismatch at tap {idx}: {ratio}"
        );
        prev_gap = gap;
    }

    let rit_req = RhythmGridRequest {
        pattern: TapRhythmPattern::GoldenRatioRitardando,
        active_tap_count: 6,
        bpm: 120.0,
        base_division: PlannerSyncNoteDivision::Sixteenth,
        swing_pct: 0.0,
        stereo_spread: 0.75,
        gain_slope_db: -1.5,
    };
    let rit = generate_rhythm_taps(&rit_req).expect("golden ritardando should succeed");

    let mut prev_rit_gap = f64::from(rit[0].delay_ms);
    for idx in 1..6 {
        let gap = f64::from(rit[idx].delay_ms) - f64::from(rit[idx - 1].delay_ms);
        let ratio = gap / prev_rit_gap;
        assert!(
            (ratio - GOLDEN_RATIO).abs() <= 1e-4,
            "ritardando ratio mismatch at tap {idx}: {ratio}"
        );
        prev_rit_gap = gap;
    }
}

#[test]
fn rhythm_crescendo_and_decrescendo_gain_monotonicity() {
    let cresc = generate_rhythm_taps(&base_request(TapRhythmPattern::CrescendoBuild, 10))
        .expect("crescendo should succeed");
    let decresc = generate_rhythm_taps(&base_request(TapRhythmPattern::DecrescendoTail, 10))
        .expect("decrescendo should succeed");

    for idx in 0..10 {
        assert!((MIN_TAP_GAIN_DB..=MAX_TAP_GAIN_DB).contains(&cresc[idx].gain_db));
        assert!((MIN_TAP_GAIN_DB..=MAX_TAP_GAIN_DB).contains(&decresc[idx].gain_db));
        if idx > 0 {
            assert!(
                cresc[idx].gain_db > cresc[idx - 1].gain_db,
                "crescendo not strictly increasing at {idx}"
            );
            assert!(
                decresc[idx].gain_db < decresc[idx - 1].gain_db,
                "decrescendo not strictly decreasing at {idx}"
            );
        }
    }
}

#[test]
fn rhythm_pingpong_polyrhythm_stereo_spread() {
    let spread = 0.65_f32;
    let req = RhythmGridRequest {
        pattern: TapRhythmPattern::PingPongPolyrhythm,
        active_tap_count: 8,
        bpm: 128.0,
        base_division: PlannerSyncNoteDivision::Eighth,
        swing_pct: 10.0,
        stereo_spread: spread,
        gain_slope_db: -2.0,
    };
    let taps = generate_rhythm_taps(&req).expect("pingpong should succeed");

    for (idx, tap) in taps.iter().enumerate().take(8) {
        let expected_pan = if idx % 2 == 0 { -spread } else { spread };
        assert!(
            (tap.pan - expected_pan).abs() <= 1e-6,
            "pingpong pan mismatch at {idx}: got {}, expected {expected_pan}",
            tap.pan
        );
    }
    for tap in taps.iter().skip(8) {
        assert!(!tap.enabled);
    }
}

#[test]
fn rhythm_invalid_bpm_and_tap_count_errors() {
    let mut bad_zero_bpm = base_request(TapRhythmPattern::StraightGrid, 4);
    bad_zero_bpm.bpm = 0.0;
    assert!(matches!(
        generate_rhythm_taps(&bad_zero_bpm),
        Err(ModFxPlannerError::InvalidBpm(_))
    ));

    let mut bad_neg_bpm = base_request(TapRhythmPattern::StraightGrid, 4);
    bad_neg_bpm.bpm = -90.0;
    assert!(matches!(
        generate_rhythm_taps(&bad_neg_bpm),
        Err(ModFxPlannerError::InvalidBpm(_))
    ));

    let mut bad_nan_bpm = base_request(TapRhythmPattern::StraightGrid, 4);
    bad_nan_bpm.bpm = f64::NAN;
    assert!(matches!(
        generate_rhythm_taps(&bad_nan_bpm),
        Err(ModFxPlannerError::InvalidBpm(_))
    ));

    let bad_zero_taps = base_request(TapRhythmPattern::StraightGrid, 0);
    assert!(matches!(
        generate_rhythm_taps(&bad_zero_taps),
        Err(ModFxPlannerError::InvalidActiveTapCount(0))
    ));

    let bad_too_many = base_request(
        TapRhythmPattern::StraightGrid,
        (MODFX_PLANNER_MAX_TAPS as u8) + 1,
    );
    assert!(matches!(
        generate_rhythm_taps(&bad_too_many),
        Err(ModFxPlannerError::InvalidActiveTapCount(17))
    ));
}

#[test]
fn synced_lfo_phase_precision_across_bpm_and_beats() {
    let mut patch = factory_preset_bank_24()
        .into_iter()
        .next()
        .expect("preset bank non-empty");
    patch.mod_stages[0].enabled = true;
    patch.mod_stages[0].kind = PlannerModEffectKind::PhaserAllpass;
    patch.mod_stages[0].tempo_sync = true;
    patch.mod_stages[0].sync_division = PlannerSyncNoteDivision::Half;
    patch.mod_stages[0].stereo_phase_deg = 135.0;

    patch.mod_stages[1].enabled = true;
    patch.mod_stages[1].kind = PlannerModEffectKind::StereoFlanger;
    patch.mod_stages[1].tempo_sync = true;
    patch.mod_stages[1].sync_division = PlannerSyncNoteDivision::QuarterDotted;
    patch.mod_stages[1].stereo_phase_deg = 90.0;

    for bpm in [60.0_f64, 120.0_f64, 174.0_f64] {
        for beat in [0.0_f64, 1.375_f64, 7.25_f64, 33.8_f64] {
            let plans = plan_synced_lfo_phases(&patch, bpm, 48_000, beat);
            for (stage_idx, plan) in plans.iter().enumerate() {
                let expected_diff = (f64::from(patch.mod_stages[stage_idx].stereo_phase_deg)
                    / 360.0)
                    .rem_euclid(1.0);
                let actual_diff =
                    (plan.initial_phase_r_norm - plan.initial_phase_l_norm).rem_euclid(1.0);
                assert!(
                    (actual_diff - expected_diff).abs() <= 1e-6,
                    "phase diff mismatch at bpm={bpm}, beat={beat}, stage={stage_idx}: got {actual_diff}, expected {expected_diff}"
                );
            }
        }
    }
}

#[test]
fn free_running_lfo_phase_inc_accuracy() {
    let mut patch = factory_preset_bank_24()
        .into_iter()
        .next()
        .expect("preset bank non-empty");
    patch.mod_stages[0].enabled = true;
    patch.mod_stages[0].kind = PlannerModEffectKind::BbdChorusDimension;
    patch.mod_stages[0].tempo_sync = false;
    patch.mod_stages[0].rate_hz = 1.75;
    patch.mod_stages[0].stereo_phase_deg = 90.0;

    let sample_rate = 48_000_u32;
    let plans = plan_synced_lfo_phases(&patch, 120.0, sample_rate, 0.0);
    let expected_inc = 1.75_f64 / f64::from(sample_rate);
    assert!((plans[0].rate_hz - 1.75).abs() <= 1e-9);
    assert!((plans[0].phase_inc_per_sample - expected_inc).abs() <= 1e-12);
}

#[test]
fn compile_plan_bbd_cutoff_monotonic_with_delay() {
    let mut patch = factory_preset_bank_24()
        .into_iter()
        .find(|p| p.color.mode == PlannerAnalogColorMode::VintageBbd)
        .expect("BBD preset should exist");
    patch.color.bbd_stages = 2048;
    patch.taps[0].enabled = true;
    patch.taps[0].time_mode = PlannerTapTimeMode::Milliseconds;

    let delays_ms = [40.0_f32, 70.0_f32, 110.0_f32, 160.0_f32, 300.0_f32];
    let mut prev_cutoff = f32::INFINITY;
    for delay_ms in delays_ms {
        patch.taps[0].delay_ms = delay_ms;
        let plan = compile_mod_fx_plan(&patch, 120.0, 48_000, 0.0)
            .expect("compile should succeed for BBD delay sweep");
        assert!(
            (MIN_BBD_CUTOFF_HZ..=MAX_BBD_CUTOFF_HZ).contains(&plan.bbd_cutoff_hz),
            "bbd cutoff out of bounds: {}",
            plan.bbd_cutoff_hz
        );
        assert!(
            plan.bbd_cutoff_hz <= prev_cutoff,
            "bbd cutoff should monotonically decrease with delay: prev={prev_cutoff}, cur={}",
            plan.bbd_cutoff_hz
        );
        prev_cutoff = plan.bbd_cutoff_hz;
    }

    patch.taps[0].delay_ms = 50.0;
    let short_plan = compile_mod_fx_plan(&patch, 120.0, 48_000, 0.0).expect("short delay ok");
    patch.taps[0].delay_ms = 140.0;
    let long_plan = compile_mod_fx_plan(&patch, 120.0, 48_000, 0.0).expect("long delay ok");
    assert!(short_plan.bbd_cutoff_hz > long_plan.bbd_cutoff_hz);
}

#[test]
fn compile_plan_hash_determinism() {
    let patch = factory_preset_bank_24()
        .into_iter()
        .next()
        .expect("preset bank non-empty");
    let baseline =
        compile_mod_fx_plan(&patch, 124.0, 48_000, 4.5).expect("baseline compile should succeed");

    for _ in 0..50 {
        let compiled = compile_mod_fx_plan(&patch, 124.0, 48_000, 4.5)
            .expect("repeated compile should succeed");
        assert_eq!(compiled.plan_hash_fnv1a64, baseline.plan_hash_fnv1a64);
        assert_eq!(compiled, baseline);
    }
}

#[test]
fn factory_presets_count_24_six_categories_unique_zh_cn() {
    let presets = factory_preset_bank_24();
    assert_eq!(presets.len(), MODFX_FACTORY_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut categories: BTreeMap<String, usize> = BTreeMap::new();

    for preset in &presets {
        assert!(!preset.patch_id.trim().is_empty());
        assert!(
            ids.insert(preset.patch_id.clone()),
            "duplicate patch_id: {}",
            preset.patch_id
        );
        assert!(
            !preset.patch_name_zh.trim().is_empty() && contains_cjk(&preset.patch_name_zh),
            "preset name must be non-empty zh-CN: {}",
            preset.patch_name_zh
        );
        assert!(
            names.insert(preset.patch_name_zh.clone()),
            "duplicate preset name: {}",
            preset.patch_name_zh
        );
        assert!(
            !preset.category_zh.trim().is_empty() && contains_cjk(&preset.category_zh),
            "preset category must be non-empty zh-CN: {}",
            preset.category_zh
        );
        *categories.entry(preset.category_zh.clone()).or_insert(0) += 1;
    }

    assert_eq!(categories.len(), 6);
    for (category, count) in categories {
        assert_eq!(count, 4, "category {category} should have 4 presets");
    }
}

#[test]
fn factory_presets_all_compile_cleanly_at_multiple_rates() {
    let presets = factory_preset_bank_24();
    for rate in [44_100_u32, 48_000_u32, 96_000_u32] {
        for preset in &presets {
            let plan = compile_mod_fx_plan(preset, 120.0, rate, 2.25)
                .expect("factory preset must compile cleanly");
            assert_eq!(plan.sample_rate, rate);
            assert!(plan.bpm.is_finite());
            assert!(plan.bbd_cutoff_hz.is_finite());
            assert!((MIN_BBD_CUTOFF_HZ..=MAX_BBD_CUTOFF_HZ).contains(&plan.bbd_cutoff_hz));
            for tap in &plan.taps {
                assert!(tap.delay_samples.is_finite());
                assert!(tap.gain_linear.is_finite());
                assert!(tap.pan_l.is_finite());
                assert!(tap.pan_r.is_finite());
                assert!(tap.polarity_sign.is_finite());
                assert!(tap.feedback_send.is_finite());
                assert!(tap.high_cut_hz.is_finite());
                assert!(tap.low_cut_hz.is_finite());
            }
            for lfo in &plan.lfo_plans {
                assert!(lfo.rate_hz.is_finite());
                assert!(lfo.phase_inc_per_sample.is_finite());
                assert!(lfo.initial_phase_l_norm.is_finite());
                assert!(lfo.initial_phase_r_norm.is_finite());
            }
        }
    }
}

#[test]
fn compile_plan_rejects_invalid_sample_rate_and_bbd_stages() {
    let mut patch = factory_preset_bank_24()
        .into_iter()
        .next()
        .expect("preset bank non-empty");
    assert!(matches!(
        compile_mod_fx_plan(&patch, 120.0, 0, 0.0),
        Err(ModFxPlannerError::InvalidSampleRate(0))
    ));
    patch.color.bbd_stages = 768;
    assert!(matches!(
        compile_mod_fx_plan(&patch, 120.0, 48_000, 0.0),
        Err(ModFxPlannerError::InvalidBbdStages(768))
    ));
}

#[test]
fn patch_dto_serde_roundtrip() {
    let preset = factory_preset_bank_24()
        .into_iter()
        .next()
        .expect("preset bank non-empty");
    let json = serde_json::to_string(&preset).expect("serialize preset");
    let decoded: PlannerModFxPatch = serde_json::from_str(&json).expect("deserialize preset");
    assert_eq!(decoded, preset);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("multitap_rhythm_mod_planner");
    let entries = fs::read_dir(&module_dir).expect("read module dir");

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let banned_u = ["un", "safe"].concat();
    let banned_e = ["ex", "tern"].concat();
    let banned_hm = ["Hash", "Map"].concat();
    let banned_hs = ["Hash", "Set"].concat();
    let prod_forbidden = [
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimple", "mented!("].concat(),
    ];

    let mut checked_files = 0_usize;
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("utf-8 filename");
        let content = fs::read_to_string(&path).expect("read rs source");

        assert!(
            !content.contains(&line_comment),
            "line comment forbidden in {file_name}"
        );
        assert!(
            !content.contains(&block_open) && !content.contains(&block_close),
            "block comment forbidden in {file_name}"
        );
        let has_banned_kw = content
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|tok| tok == banned_u || tok == banned_e);
        assert!(!has_banned_kw, "forbidden low-level keyword in {file_name}");
        assert!(
            !content.contains(&banned_hm) && !content.contains(&banned_hs),
            "forbidden non-deterministic collection in {file_name}"
        );

        if file_name != "tests.rs" {
            for needle in &prod_forbidden {
                assert!(
                    !content.contains(needle),
                    "production path forbidden token {needle} found in {file_name}"
                );
            }
        }
    }

    assert!(
        checked_files >= 7,
        "expected at least 7 module files, found {checked_files}"
    );
}
