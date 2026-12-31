use super::{
    FNV1A_64_OFFSET_BASIS, HandEngagement, MeasureTurnMetric, PageSide, PageTurnPlannerConfig,
    SCORE_PAGE_TURN_PLANNER_KEY, ScorePageMarginsSpec, ScorePageTurnError, SpreadSymmetryMode,
    TurnSafetyStatus, classify_turn_safety, compute_turn_window_ms, fnv1a_64_update,
    format_digest_hex, plan_score_page_turns, validate_spread_symmetry,
};
use std::collections::BTreeMap;

fn busy_measure(measure_number: u32) -> MeasureTurnMetric {
    MeasureTurnMetric {
        measure_number,
        note_density: 12,
        trailing_rest_permille: 0,
        leading_rest_permille: 0,
        left_hand_busy_permille: 900,
        right_hand_busy_permille: 900,
        tempo_bpm: 120,
        beats_per_bar: 4,
        beat_unit: 4,
        is_section_end: false,
        is_forced_page_break: false,
    }
}

fn rest_measure(measure_number: u32) -> MeasureTurnMetric {
    MeasureTurnMetric {
        measure_number,
        note_density: 2,
        trailing_rest_permille: 1000,
        leading_rest_permille: 500,
        left_hand_busy_permille: 0,
        right_hand_busy_permille: 0,
        tempo_bpm: 120,
        beats_per_bar: 4,
        beat_unit: 4,
        is_section_end: true,
        is_forced_page_break: false,
    }
}

#[test]
fn dp_selects_rest_measure_for_physical_turn() -> Result<(), ScorePageTurnError> {
    let mut measures = Vec::new();
    for m in 1..=36 {
        if m == 14 || m == 28 {
            measures.push(rest_measure(m));
        } else {
            measures.push(busy_measure(m));
        }
    }
    let config = PageTurnPlannerConfig {
        min_measures_per_page: 8,
        target_measures_per_page: 16,
        max_measures_per_page: 22,
        min_density_per_page: 40,
        target_density_per_page: 180,
        max_density_per_page: 300,
        min_safe_turn_ms: 1500,
        preferred_turn_ms: 2000,
        ..PageTurnPlannerConfig::default()
    };

    let plan = plan_score_page_turns(&measures, &config)?;
    assert!(plan.turn_points.contains_key(&14));
    assert_eq!(plan.turn_points.get(&14), Some(&1));
    assert_eq!(plan.unsafe_turn_count, 0);
    assert_eq!(plan.digest_hex.len(), 16);
    Ok(())
}

#[test]
fn spread_parity_turns_only_on_right_recto_pages() -> Result<(), ScorePageTurnError> {
    let mut measures = Vec::new();
    for m in 1..=48 {
        if m % 12 == 0 {
            measures.push(rest_measure(m));
        } else {
            measures.push(busy_measure(m));
        }
    }
    let config = PageTurnPlannerConfig {
        min_measures_per_page: 8,
        target_measures_per_page: 12,
        max_measures_per_page: 16,
        min_density_per_page: 30,
        target_density_per_page: 140,
        max_density_per_page: 260,
        spread_mode: SpreadSymmetryMode::EnforceOpenSpreadTurns,
        ..PageTurnPlannerConfig::default()
    };

    let plan = plan_score_page_turns(&measures, &config)?;
    for (&page_number, page) in &plan.pages {
        let expected_side = PageSide::from_page_number(page_number);
        assert_eq!(page.side, expected_side);
        if page.requires_physical_turn {
            assert_eq!(page.side, PageSide::RightRecto);
        }
    }
    for check in plan.spread_checks.values() {
        assert!(check.is_symmetric);
    }
    Ok(())
}

#[test]
fn deterministic_digest_and_btreemap_ordering() -> Result<(), ScorePageTurnError> {
    let mut measures = Vec::new();
    for m in 1..=30 {
        if m == 15 {
            measures.push(rest_measure(m));
        } else {
            measures.push(busy_measure(m));
        }
    }
    let config = PageTurnPlannerConfig {
        min_measures_per_page: 6,
        target_measures_per_page: 14,
        max_measures_per_page: 20,
        min_density_per_page: 20,
        target_density_per_page: 160,
        max_density_per_page: 280,
        ..PageTurnPlannerConfig::default()
    };

    let first = plan_score_page_turns(&measures, &config)?;
    let second = plan_score_page_turns(&measures, &config)?;
    assert_eq!(first, second);
    assert_eq!(first.digest_fnv1a64, second.digest_fnv1a64);
    assert_eq!(first.digest_hex, format_digest_hex(first.digest_fnv1a64));

    let keys: Vec<u16> = first.pages.keys().copied().collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    Ok(())
}

#[test]
fn strict_safe_turn_threshold_rejects_busy_only_score() {
    let measures: Vec<MeasureTurnMetric> = (1..=24).map(busy_measure).collect();
    let config = PageTurnPlannerConfig {
        min_measures_per_page: 6,
        target_measures_per_page: 12,
        max_measures_per_page: 14,
        min_density_per_page: 20,
        target_density_per_page: 140,
        max_density_per_page: 200,
        min_safe_turn_ms: 1500,
        preferred_turn_ms: 2500,
        strict_safe_turns: true,
        ..PageTurnPlannerConfig::default()
    };

    let result = plan_score_page_turns(&measures, &config);
    assert_eq!(
        result,
        Err(ScorePageTurnError::NoFeasiblePagination { measure_count: 24 })
    );
}

#[test]
fn symmetric_spread_margin_validation_rejects_asymmetry() {
    let bad_inner = ScorePageMarginsSpec {
        top_um: 15_000,
        bottom_um: 15_000,
        outer_um: 14_000,
        inner_gutter_um: 20_000,
        right_outer_override_um: None,
        right_inner_override_um: Some(18_000),
    };
    assert_eq!(
        bad_inner.validate(),
        Err(ScorePageTurnError::AsymmetricSpreadMargins {
            left_inner_um: 20_000,
            right_inner_um: 18_000,
        })
    );

    let bad_outer = ScorePageMarginsSpec {
        top_um: 15_000,
        bottom_um: 15_000,
        outer_um: 14_000,
        inner_gutter_um: 20_000,
        right_outer_override_um: Some(12_000),
        right_inner_override_um: None,
    };
    assert_eq!(
        bad_outer.validate(),
        Err(ScorePageTurnError::AsymmetricOuterMargins {
            left_outer_um: 14_000,
            right_outer_um: 12_000,
        })
    );

    let empty_pages = BTreeMap::new();
    assert_eq!(
        validate_spread_symmetry(&empty_pages, &bad_inner),
        Err(ScorePageTurnError::AsymmetricSpreadMargins {
            left_inner_um: 20_000,
            right_inner_um: 18_000,
        })
    );
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let config = PageTurnPlannerConfig::default();
    let empty_err = plan_score_page_turns(&[], &config);
    assert_eq!(empty_err, Err(ScorePageTurnError::EmptyMeasureSequence));
    if let Err(err) = empty_err {
        let msg = err.to_string();
        assert!(msg.contains("小节序列为空"));
    }

    let bad_seq = vec![busy_measure(1), busy_measure(3)];
    let seq_err = plan_score_page_turns(&bad_seq, &config);
    assert_eq!(
        seq_err,
        Err(ScorePageTurnError::NonContiguousMeasureNumber {
            expected: 2,
            actual: 3,
        })
    );
    if let Err(err) = seq_err {
        let msg = err.to_string();
        assert!(msg.contains("小节编号不连续"));
    }

    let mut bad_tempo = busy_measure(1);
    bad_tempo.tempo_bpm = 10;
    let tempo_err = plan_score_page_turns(&[bad_tempo], &config);
    if let Err(err) = tempo_err {
        assert!(err.to_string().contains("速度值无效"));
    }

    let mut bad_sig = busy_measure(1);
    bad_sig.beat_unit = 3;
    let sig_err = plan_score_page_turns(&[bad_sig], &config);
    if let Err(err) = sig_err {
        assert!(err.to_string().contains("拍号无效"));
    }

    let mut bad_permille = busy_measure(1);
    bad_permille.trailing_rest_permille = 1001;
    let permille_err = plan_score_page_turns(&[bad_permille], &config);
    if let Err(err) = permille_err {
        assert!(err.to_string().contains("千分比超出范围"));
    }
}

#[test]
fn hand_engagement_and_turn_window_classification() {
    let free = rest_measure(1);
    let next = rest_measure(2);
    assert_eq!(free.hand_engagement(), HandEngagement::BothFree);
    assert_eq!(free.duration_ms(), 2000);
    let window_free = compute_turn_window_ms(&free, Some(&next));
    assert_eq!(window_free, 3000);
    assert_eq!(
        classify_turn_safety(&free, Some(&next), window_free, 1500, 2500),
        TurnSafetyStatus::SafeRest
    );

    let mut left_free = busy_measure(1);
    left_free.left_hand_busy_permille = 100;
    left_free.right_hand_busy_permille = 800;
    left_free.trailing_rest_permille = 800;
    left_free.tempo_bpm = 60;
    assert_eq!(left_free.hand_engagement(), HandEngagement::LeftOnlyFree);
    let window_left = compute_turn_window_ms(&left_free, Some(&busy_measure(2)));
    assert!(window_left >= 1500);
    assert_eq!(
        classify_turn_safety(&left_free, Some(&busy_measure(2)), window_left, 1500, 2500),
        TurnSafetyStatus::SafeSingleHandFree
    );

    let busy = busy_measure(1);
    assert_eq!(busy.hand_engagement(), HandEngagement::BothBusy);
    let window_busy = compute_turn_window_ms(&busy, Some(&busy_measure(2)));
    assert_eq!(window_busy, 0);
    assert_eq!(
        classify_turn_safety(&busy, Some(&busy_measure(2)), window_busy, 1500, 2500),
        TurnSafetyStatus::UnsafeBusyTurn
    );
}

#[test]
fn forced_page_break_is_respected() -> Result<(), ScorePageTurnError> {
    let mut measures: Vec<MeasureTurnMetric> = (1..=20).map(busy_measure).collect();
    measures[9].is_forced_page_break = true;
    measures[9].trailing_rest_permille = 1000;
    measures[9].left_hand_busy_permille = 0;
    measures[9].right_hand_busy_permille = 0;

    let config = PageTurnPlannerConfig {
        min_measures_per_page: 4,
        target_measures_per_page: 10,
        max_measures_per_page: 16,
        min_density_per_page: 16,
        target_density_per_page: 120,
        max_density_per_page: 240,
        ..PageTurnPlannerConfig::default()
    };

    let plan = plan_score_page_turns(&measures, &config)?;
    let first_page = plan.pages.get(&1);
    assert_eq!(first_page.map(|p| p.end_measure), Some(10));
    assert!(plan.turn_points.contains_key(&10));
    Ok(())
}

#[test]
fn fnv1a_digest_helper_is_stable() {
    let h1 = fnv1a_64_update(
        FNV1A_64_OFFSET_BASIS,
        SCORE_PAGE_TURN_PLANNER_KEY.as_bytes(),
    );
    let h2 = fnv1a_64_update(
        FNV1A_64_OFFSET_BASIS,
        SCORE_PAGE_TURN_PLANNER_KEY.as_bytes(),
    );
    assert_eq!(h1, h2);
    assert_ne!(h1, FNV1A_64_OFFSET_BASIS);
    assert_eq!(format_digest_hex(h1).len(), 16);
}
