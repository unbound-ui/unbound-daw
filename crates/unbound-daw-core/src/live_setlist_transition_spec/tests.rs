use super::{
    FadeCurve, PreloadState, QuantizeGrid, SafetyLockController, SafetyLockMode, SetlistEntry,
    SetlistTransitionEngine, TailBudgetPolicy, TransitionError, compute_quantized_trigger,
};

fn build_entry(id: u64, title: &str, tempo_bpm: f64, grid: QuantizeGrid) -> SetlistEntry {
    match SetlistEntry::new(
        id,
        title,
        tempo_bpm,
        4,
        4_000,
        1_200,
        FadeCurve::EqualPower,
        64 * 1024 * 1024,
        grid,
    ) {
        Ok(entry) => entry,
        Err(err) => {
            assert!(false, "创建测试曲目失败: {err}");
            SetlistEntry {
                id: 0,
                title: String::new(),
                tempo_bpm: 120.0,
                beats_per_bar: 4,
                tail_budget_ms: 0,
                fade_out_ms: 0,
                fade_curve: FadeCurve::Linear,
                memory_bytes: 0,
                quantize_grid: QuantizeGrid::Immediate,
            }
        }
    }
}

fn build_engine(lock_mode: SafetyLockMode) -> SetlistTransitionEngine {
    match SetlistTransitionEngine::new(
        48_000,
        512 * 1024 * 1024,
        TailBudgetPolicy::default(),
        lock_mode,
    ) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "创建测试引擎失败: {err}");
            SetlistTransitionEngine {
                entries: std::collections::BTreeMap::new(),
                order: Vec::new(),
                preload_slots: std::collections::BTreeMap::new(),
                active_entry_id: None,
                memory_budget_bytes: 1,
                sample_rate_hz: 48_000,
                tail_policy: TailBudgetPolicy::default(),
                safety_lock: SafetyLockController {
                    mode: SafetyLockMode::Unlocked,
                },
            }
        }
    }
}

#[test]
fn quantized_trigger_bar_boundaries() {
    let exact = compute_quantized_trigger(8.0, 120.0, 4, 48_000, QuantizeGrid::NextBar);
    assert!(exact.is_ok());
    if let Ok(point) = exact {
        assert!((point.wait_beats - 0.0).abs() < 1e-9);
        assert_eq!(point.trigger_bar_index, 2);
        assert_eq!(point.trigger_sample_offset, 0);
    }

    let mid = compute_quantized_trigger(5.0, 120.0, 4, 48_000, QuantizeGrid::NextBar);
    assert!(mid.is_ok());
    if let Ok(point) = mid {
        assert!((point.wait_beats - 3.0).abs() < 1e-9);
        assert!((point.trigger_beat - 8.0).abs() < 1e-9);
        assert_eq!(point.trigger_bar_index, 2);
        assert!((point.wait_ms - 1_500.0).abs() < 1e-6);
        assert_eq!(point.trigger_sample_offset, 72_000);
    }

    let beat = compute_quantized_trigger(1.25, 120.0, 4, 48_000, QuantizeGrid::NextBeat);
    assert!(beat.is_ok());
    if let Ok(point) = beat {
        assert!((point.wait_beats - 0.75).abs() < 1e-9);
        assert!((point.trigger_beat - 2.0).abs() < 1e-9);
    }

    let two_bars = compute_quantized_trigger(5.0, 120.0, 4, 48_000, QuantizeGrid::NextTwoBars);
    assert!(two_bars.is_ok());
    if let Ok(point) = two_bars {
        assert!((point.trigger_beat - 8.0).abs() < 1e-9);
    }

    let four_bars = compute_quantized_trigger(1.0, 120.0, 4, 48_000, QuantizeGrid::NextFourBars);
    assert!(four_bars.is_ok());
    if let Ok(point) = four_bars {
        assert!((point.trigger_beat - 16.0).abs() < 1e-9);
    }

    let custom = compute_quantized_trigger(2.0, 120.0, 4, 48_000, QuantizeGrid::CustomBars(3));
    assert!(custom.is_ok());
    if let Ok(point) = custom {
        assert!((point.trigger_beat - 12.0).abs() < 1e-9);
    }

    let immediate = compute_quantized_trigger(3.5, 120.0, 4, 48_000, QuantizeGrid::Immediate);
    assert!(immediate.is_ok());
    if let Ok(point) = immediate {
        assert!((point.wait_beats - 0.0).abs() < 1e-9);
    }
}

#[test]
fn quantized_trigger_rejects_invalid_inputs() {
    assert_eq!(
        compute_quantized_trigger(f64::NAN, 120.0, 4, 48_000, QuantizeGrid::NextBar),
        Err(TransitionError::NonFinitePosition)
    );
    assert_eq!(
        compute_quantized_trigger(0.0, 10.0, 4, 48_000, QuantizeGrid::NextBar),
        Err(TransitionError::InvalidTempoBpm)
    );
    assert_eq!(
        compute_quantized_trigger(0.0, 120.0, 0, 48_000, QuantizeGrid::NextBar),
        Err(TransitionError::InvalidTimeSignature)
    );
    assert_eq!(
        compute_quantized_trigger(0.0, 120.0, 4, 4_000, QuantizeGrid::NextBar),
        Err(TransitionError::InvalidSampleRate)
    );
    assert_eq!(
        compute_quantized_trigger(0.0, 120.0, 4, 48_000, QuantizeGrid::CustomBars(0)),
        Err(TransitionError::InvalidQuantizeBars)
    );
}

#[test]
fn fade_curve_values_monotonic() {
    for curve in [
        FadeCurve::Linear,
        FadeCurve::EqualPower,
        FadeCurve::Exponential,
        FadeCurve::SCurve,
    ] {
        assert!((curve.gain_at(0.0) - 1.0).abs() < 1e-9);
        assert!(curve.gain_at(1.0).abs() < 1e-9);
        assert!(curve.gain_at(0.5) > 0.0 && curve.gain_at(0.5) < 1.0);
        assert_eq!(curve.gain_at(f64::NAN), 0.0);
    }
}

#[test]
fn entry_duration_and_validation() {
    let entry = build_entry(1, "序曲", 120.0, QuantizeGrid::NextBar);
    assert_eq!(entry.beat_duration_ms(), Ok(500.0));
    assert_eq!(entry.bar_duration_ms(), Ok(2_000.0));

    assert_eq!(
        SetlistEntry::new(
            2,
            "   ",
            120.0,
            4,
            4_000,
            1_000,
            FadeCurve::Linear,
            1024,
            QuantizeGrid::NextBar
        ),
        Err(TransitionError::InvalidEntryTitle)
    );
    assert_eq!(
        SetlistEntry::new(
            3,
            "超时尾音",
            120.0,
            4,
            40_000,
            1_000,
            FadeCurve::Linear,
            1024,
            QuantizeGrid::NextBar
        ),
        Err(TransitionError::InvalidTailBudget)
    );
    assert_eq!(
        SetlistEntry::new(
            4,
            "淡出超界",
            120.0,
            4,
            1_000,
            2_000,
            FadeCurve::Linear,
            1024,
            QuantizeGrid::NextBar
        ),
        Err(TransitionError::FadeExceedsTailBudget)
    );
}

#[test]
fn preload_lifecycle_and_transition_with_tail_drain() {
    let mut engine = build_engine(SafetyLockMode::Armed {
        required_hold_ms: 500,
    });
    assert_eq!(engine.entry_count(), 0);
    assert_eq!(
        engine.plan_transition(1, 0.0, 600, false),
        Err(TransitionError::EmptySetlist)
    );

    let e1 = build_entry(1, "第一首", 120.0, QuantizeGrid::NextBar);
    let e2 = build_entry(2, "第二首", 128.0, QuantizeGrid::NextBar);
    assert!(engine.add_entry(e1).is_ok());
    assert!(engine.add_entry(e2).is_ok());
    assert_eq!(engine.ordered_ids(), &[1, 2]);
    assert!(engine.entry(1).is_some());
    assert_eq!(engine.preload_state(1), Some(PreloadState::Idle));

    assert_eq!(
        engine.begin_preload(1),
        Ok(PreloadState::Preloading { progress_pct: 0 })
    );
    assert_eq!(
        engine.update_preload_progress(1, 50),
        Ok(PreloadState::Preloading { progress_pct: 50 })
    );
    assert_eq!(
        engine.update_preload_progress(1, 105),
        Err(TransitionError::InvalidProgress)
    );
    assert_eq!(engine.mark_preload_ready(1), Ok(PreloadState::Ready));

    assert_eq!(
        engine.plan_transition(1, 0.0, 200, false),
        Err(TransitionError::HoldDurationInsufficient)
    );

    let first_commit = engine.commit_transition(1, 0.0, 500, false);
    assert!(first_commit.is_ok());
    assert_eq!(engine.active_entry_id(), Some(1));
    assert_eq!(engine.preload_state(1), Some(PreloadState::Active));
    assert_eq!(
        engine.plan_transition(1, 4.0, 600, false),
        Err(TransitionError::SameTargetEntry { id: 1 })
    );
    assert_eq!(
        engine.plan_transition(2, 4.0, 600, false),
        Err(TransitionError::EntryNotPreloaded { id: 2 })
    );

    assert!(engine.begin_preload(2).is_ok());
    assert!(engine.mark_preload_ready(2).is_ok());
    let second_commit = engine.commit_transition(2, 5.0, 600, false);
    assert!(second_commit.is_ok());
    if let Ok(plan) = second_commit {
        assert_eq!(plan.from_entry_id, Some(1));
        assert_eq!(plan.to_entry_id, 2);
        assert!(plan.tail_drain.is_some());
    }
    assert_eq!(
        engine.preload_state(1),
        Some(PreloadState::TailDraining {
            remaining_ms: 4_000
        })
    );
    assert_eq!(engine.preload_state(2), Some(PreloadState::Active));

    let none_yet = engine.tick_draining_tails(1_500);
    assert!(none_yet.is_empty());
    assert_eq!(
        engine.preload_state(1),
        Some(PreloadState::TailDraining {
            remaining_ms: 2_500
        })
    );

    let released = engine.tick_draining_tails(2_500);
    assert_eq!(released, vec![1]);
    assert_eq!(engine.preload_state(1), Some(PreloadState::Idle));
}

#[test]
fn safety_lock_modes_and_fault_recovery() {
    let mut engine = build_engine(SafetyLockMode::HardLocked);
    assert_eq!(engine.safety_lock_mode(), SafetyLockMode::HardLocked);
    assert_eq!(
        engine.set_safety_lock_mode(SafetyLockMode::Armed {
            required_hold_ms: 50
        }),
        Err(TransitionError::InvalidSafetyLockHold)
    );

    let e1 = build_entry(10, "返场曲", 110.0, QuantizeGrid::NextBar);
    assert!(engine.add_entry(e1).is_ok());
    assert!(engine.begin_preload(10).is_ok());
    assert_eq!(engine.mark_preload_faulted(10), Ok(PreloadState::Faulted));
    assert_eq!(
        engine.begin_preload(10),
        Ok(PreloadState::Preloading { progress_pct: 0 })
    );
    assert!(engine.mark_preload_ready(10).is_ok());
    assert_eq!(
        engine.plan_transition(10, 0.0, 1_000, false),
        Err(TransitionError::SafetyLockBlocked)
    );
    assert!(engine.plan_transition(10, 0.0, 0, true).is_ok());
    assert!(engine.release_slot(10).is_ok());
    assert_eq!(engine.used_memory_bytes(), 0);
}

#[test]
fn slot_and_memory_budget_limits() {
    let engine_res = SetlistTransitionEngine::new(
        48_000,
        100 * 1024 * 1024,
        TailBudgetPolicy::default(),
        SafetyLockMode::Unlocked,
    );
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        for id in 1..=5 {
            assert!(
                engine
                    .add_entry(build_entry(id, "曲目", 120.0, QuantizeGrid::NextBar))
                    .is_ok()
            );
        }
        assert!(engine.begin_preload(1).is_ok());
        assert_eq!(
            engine.begin_preload(2),
            Err(TransitionError::MemoryBudgetExceeded)
        );
    }

    let mut slot_engine = build_engine(SafetyLockMode::Unlocked);
    for id in 1..=5 {
        assert!(
            slot_engine
                .add_entry(build_entry(id, "曲目", 120.0, QuantizeGrid::NextBar))
                .is_ok()
        );
    }
    for id in 1..=4 {
        assert!(slot_engine.begin_preload(id).is_ok());
    }
    assert_eq!(
        slot_engine.begin_preload(5),
        Err(TransitionError::PreloadSlotLimitExceeded)
    );
}

#[test]
fn error_display_is_chinese() {
    let errors = [
        TransitionError::InvalidTempoBpm,
        TransitionError::InvalidTimeSignature,
        TransitionError::InvalidSampleRate,
        TransitionError::InvalidQuantizeBars,
        TransitionError::EmptySetlist,
        TransitionError::SetlistFull,
        TransitionError::DuplicateEntryId { id: 1 },
        TransitionError::EntryNotFound { id: 2 },
        TransitionError::InvalidEntryTitle,
        TransitionError::InvalidTailBudget,
        TransitionError::InvalidFadeDuration,
        TransitionError::FadeExceedsTailBudget,
        TransitionError::InvalidMemoryBudget,
        TransitionError::PreloadSlotLimitExceeded,
        TransitionError::MemoryBudgetExceeded,
        TransitionError::EntryNotPreloaded { id: 3 },
        TransitionError::InvalidStateTransition,
        TransitionError::InvalidProgress,
        TransitionError::InvalidSafetyLockHold,
        TransitionError::SafetyLockBlocked,
        TransitionError::HoldDurationInsufficient,
        TransitionError::SameTargetEntry { id: 4 },
        TransitionError::NonFinitePosition,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
