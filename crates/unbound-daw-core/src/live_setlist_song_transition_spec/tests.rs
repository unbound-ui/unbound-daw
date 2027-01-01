use super::*;

fn default_budget() -> SpilloverBudgetConfig {
    SpilloverBudgetConfig {
        sample_rate_hz: 48_000,
        max_tail_ms: 4_000,
        max_active_tail_voices: 16,
        max_preload_memory_kb: 512_000,
        max_crossfade_ms: 2_000,
        max_concurrent_tails: 2,
        default_fade_curve: FadeCurveKind::EqualPower,
        require_preload_ready: true,
        prevent_retrigger_during_fade: true,
    }
}

fn make_song(
    id: &str,
    title: &str,
    bpm: f64,
    length_bars: u32,
    tail_decay_ms: u32,
    tail_voice_count: u32,
    preload_memory_kb: u64,
) -> SongEntrySpec {
    SongEntrySpec {
        song_id: id.to_string(),
        title: title.to_string(),
        bpm,
        time_signature: TimeSignatureSpec {
            numerator: 4,
            denominator: 4,
        },
        length_bars,
        tail_decay_ms,
        preload_memory_kb,
        default_trigger: SongTransitionTrigger::NextBar,
        default_tail_mode: TailSpilloverMode::BudgetedSpillover,
        crossfade_ms: 500,
        fade_curve: FadeCurveKind::EqualPower,
        tail_voice_count,
    }
}

#[test]
fn quantized_trigger_alignment_covers_all_modes() {
    let song = make_song("s1", "序曲", 120.0, 4, 2_000, 4, 64_000);
    let sr = 48_000;
    let beat = 24_000_u64;
    let bar = 96_000_u64;

    let immediate = compute_quantized_trigger_sample(
        10_000,
        12_345,
        &song,
        sr,
        SongTransitionTrigger::Immediate,
        None,
    );
    assert_eq!(immediate, Ok(10_000));

    let next_beat = compute_quantized_trigger_sample(
        10_000,
        beat + 6_000,
        &song,
        sr,
        SongTransitionTrigger::NextBeat,
        None,
    );
    assert_eq!(next_beat, Ok(10_000 + 18_000));

    let next_bar = compute_quantized_trigger_sample(
        50_000,
        bar + 30_000,
        &song,
        sr,
        SongTransitionTrigger::NextBar,
        None,
    );
    assert_eq!(next_bar, Ok(50_000 + 66_000));

    let exact_bar = compute_quantized_trigger_sample(
        50_000,
        bar * 2,
        &song,
        sr,
        SongTransitionTrigger::QuantizedBars { bars: 2 },
        None,
    );
    assert_eq!(exact_bar, Ok(50_000));

    let end_section = compute_quantized_trigger_sample(
        40_000,
        10_000,
        &song,
        sr,
        SongTransitionTrigger::EndOfSection,
        Some(15_000),
    );
    assert_eq!(end_section, Ok(55_000));

    let end_song = compute_quantized_trigger_sample(
        100_000,
        bar * 3,
        &song,
        sr,
        SongTransitionTrigger::EndOfSong,
        None,
    );
    assert_eq!(end_song, Ok(100_000 + bar));

    let missing_section = compute_quantized_trigger_sample(
        10_000,
        0,
        &song,
        sr,
        SongTransitionTrigger::EndOfSection,
        None,
    );
    assert_eq!(
        missing_section,
        Err(SongTransitionError::MissingSectionRemaining)
    );

    let manual = compute_quantized_trigger_sample(
        10_000,
        0,
        &song,
        sr,
        SongTransitionTrigger::ManualArmOnly,
        None,
    );
    assert_eq!(manual, Err(SongTransitionError::ManualArmOnlyTrigger));
}

#[test]
fn transition_commit_reclaims_oldest_tail_slots_under_budget() {
    let mut planner = match SetlistSongTransitionPlanner::new(default_budget()) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let s1 = make_song("s1", "第一首", 120.0, 16, 6_000, 6, 100_000);
    let s2 = make_song("s2", "第二首", 120.0, 16, 3_500, 6, 100_000);
    let s3 = make_song("s3", "第三首", 120.0, 16, 3_500, 6, 100_000);
    let s4 = make_song("s4", "第四首", 120.0, 16, 2_000, 4, 100_000);

    assert_eq!(planner.add_song(s1), Ok(()));
    assert_eq!(planner.add_song(s2), Ok(()));
    assert_eq!(planner.add_song(s3), Ok(()));
    assert_eq!(planner.add_song(s4), Ok(()));

    for id in ["s1", "s2", "s3", "s4"] {
        assert_eq!(
            planner.update_preload_status(id, PreloadStatus::WarmReady),
            Ok(())
        );
    }
    assert_eq!(planner.set_active_song_initial("s1"), Ok(()));

    let plan1 = match planner.plan_transition(
        "s2",
        0,
        0,
        None,
        Some(SongTransitionTrigger::Immediate),
        Some(TailSpilloverMode::BudgetedSpillover),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!(plan1.tail_truncated);
    assert_eq!(plan1.allowed_tail_samples, 192_000);
    assert_eq!(planner.commit_transition(&plan1), Ok(()));

    let plan2 = match planner.plan_transition(
        "s3",
        48_000,
        48_000,
        None,
        Some(SongTransitionTrigger::Immediate),
        Some(TailSpilloverMode::BudgetedSpillover),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!(plan2.reclaimed_slot_ids.is_empty());
    assert_eq!(planner.commit_transition(&plan2), Ok(()));

    let plan3 = match planner.plan_transition(
        "s4",
        96_000,
        48_000,
        None,
        Some(SongTransitionTrigger::Immediate),
        Some(TailSpilloverMode::BudgetedSpillover),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(plan3.reclaimed_slot_ids, vec!["s1".to_string()]);
    assert_eq!(planner.commit_transition(&plan3), Ok(()));
    assert_eq!(planner.preload_status("s1"), Some(PreloadStatus::WarmReady));
    assert_eq!(planner.active_song_id(), Some("s4"));
    assert_eq!(planner.active_tails().len(), 2);

    let pruned = planner.prune_finished_tails(500_000);
    assert_eq!(pruned, 2);
    assert!(planner.active_tails().is_empty());
}

#[test]
fn setlist_lock_preload_memory_and_retrigger_guards() {
    let mut budget = default_budget();
    budget.max_preload_memory_kb = 150_000;
    let mut planner = match SetlistSongTransitionPlanner::new(budget) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let s1 = make_song("s1", "曲目一", 120.0, 8, 1_500, 4, 80_000);
    let s2 = make_song("s2", "曲目二", 128.0, 8, 1_500, 4, 80_000);
    assert_eq!(planner.add_song(s1), Ok(()));
    assert_eq!(planner.add_song(s2), Ok(()));
    assert_eq!(
        planner.update_preload_status("s1", PreloadStatus::WarmReady),
        Ok(())
    );
    let mem_err = planner.update_preload_status("s2", PreloadStatus::WarmReady);
    assert_eq!(
        mem_err,
        Err(SongTransitionError::PreloadMemoryExceeded {
            used_kb: 160_000,
            budget_kb: 150_000,
        })
    );

    planner.set_locked(true);
    assert!(planner.is_locked());
    assert_eq!(
        planner.reorder_song("s1", 1),
        Err(SongTransitionError::SetlistLocked)
    );
    assert_eq!(
        planner.remove_song("s2"),
        Err(SongTransitionError::SetlistLocked)
    );
    planner.set_locked(false);
    assert_eq!(planner.reorder_song("s1", 1), Ok(()));
    assert_eq!(planner.songs()[1].song_id, "s1");

    assert_eq!(planner.set_active_song_initial("s1"), Ok(()));
    let blocked_not_ready = planner.plan_transition(
        "s2",
        0,
        0,
        None,
        Some(SongTransitionTrigger::Immediate),
        None,
    );
    assert_eq!(
        blocked_not_ready,
        Err(SongTransitionError::SongNotPreloaded {
            song_id: "s2".to_string(),
        })
    );

    assert_eq!(
        planner.remove_song("s2"),
        Ok(make_song("s2", "曲目二", 128.0, 8, 1_500, 4, 80_000))
    );
    let s3 = make_song("s3", "曲目三", 120.0, 8, 1_500, 4, 60_000);
    assert_eq!(planner.add_song(s3), Ok(()));
    assert_eq!(
        planner.update_preload_status("s3", PreloadStatus::WarmReady),
        Ok(())
    );
    let plan = match planner.plan_transition(
        "s3",
        10_000,
        0,
        None,
        Some(SongTransitionTrigger::Immediate),
        None,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(planner.commit_transition(&plan), Ok(()));
    let retrigger = planner.plan_transition(
        "s1",
        12_000,
        2_000,
        None,
        Some(SongTransitionTrigger::Immediate),
        None,
    );
    assert_eq!(
        retrigger,
        Err(SongTransitionError::TransitionBlockedDuringFade {
            active_song_id: "s3".to_string(),
        })
    );
}

#[test]
fn fade_curve_sampling_and_deterministic_audit_digest() {
    let linear_mid = match sample_fade_pair(FadeCurveKind::Linear, 0.5) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!((linear_mid.outgoing - 0.5).abs() < 1e-12);
    assert!((linear_mid.incoming - 0.5).abs() < 1e-12);

    let eq_mid = match sample_fade_pair(FadeCurveKind::EqualPower, 0.5) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let power_sum = eq_mid.outgoing * eq_mid.outgoing + eq_mid.incoming * eq_mid.incoming;
    assert!((power_sum - 1.0).abs() < 1e-12);

    let s_start = match sample_fade_pair(FadeCurveKind::SCurve, 0.0) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!((s_start.outgoing - 1.0).abs() < 1e-12);
    assert!(s_start.incoming.abs() < 1e-12);

    let exp_end = match sample_fade_pair(FadeCurveKind::Exponential, 1.0) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert!(exp_end.outgoing.abs() < 1e-12);
    assert!((exp_end.incoming - 1.0).abs() < 1e-12);

    assert_eq!(
        sample_fade_pair(FadeCurveKind::Linear, 1.2),
        Err(SongTransitionError::InvalidFadeProgress { progress: 1.2 })
    );

    let mut planner = match SetlistSongTransitionPlanner::new(default_budget()) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    assert_eq!(
        planner.add_song(make_song("a", "A曲", 120.0, 8, 1_000, 2, 10_000)),
        Ok(())
    );
    assert_eq!(
        planner.add_song(make_song("b", "B曲", 120.0, 8, 1_000, 2, 10_000)),
        Ok(())
    );
    assert_eq!(
        planner.update_preload_status("a", PreloadStatus::WarmReady),
        Ok(())
    );
    assert_eq!(
        planner.update_preload_status("b", PreloadStatus::WarmReady),
        Ok(())
    );
    assert_eq!(planner.set_active_song_initial("a"), Ok(()));
    assert_eq!(planner.arm_song("b"), Ok(()));

    let audit1 = planner.audit_snapshot();
    let audit2 = planner.audit_snapshot();
    assert_eq!(audit1, audit2);
    assert_eq!(audit1.digest_hex.len(), 16);
    assert_eq!(audit1.armed_song_id.as_deref(), Some("b"));
    planner.clear_arm();
    assert_eq!(planner.armed_song_id(), None);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let errors = [
        SongTransitionError::InvalidSampleRate {
            sample_rate_hz: 1_000,
        },
        SongTransitionError::InvalidTimeSignature {
            numerator: 0,
            denominator: 3,
        },
        SongTransitionError::InvalidBpm {
            song_id: "s1".to_string(),
            bpm: 10.0,
        },
        SongTransitionError::InvalidSongLength {
            song_id: "s1".to_string(),
        },
        SongTransitionError::InvalidQuantizeBars { bars: 0 },
        SongTransitionError::InvalidMaxConcurrentTails { value: 0 },
        SongTransitionError::InvalidPreloadMemoryBudget { value_kb: 0 },
        SongTransitionError::InvalidPreloadProgress {
            progress_permille: 1_200,
        },
        SongTransitionError::InvalidFadeProgress { progress: -0.1 },
        SongTransitionError::EmptySongId,
        SongTransitionError::EmptySongTitle {
            song_id: "s1".to_string(),
        },
        SongTransitionError::DuplicateSongId {
            song_id: "s1".to_string(),
        },
        SongTransitionError::SetlistFull { max_songs: 256 },
        SongTransitionError::SongNotFound {
            song_id: "x".to_string(),
        },
        SongTransitionError::InvalidReorderIndex { index: 5, len: 2 },
        SongTransitionError::SetlistLocked,
        SongTransitionError::SongNotPreloaded {
            song_id: "s2".to_string(),
        },
        SongTransitionError::PreloadMemoryExceeded {
            used_kb: 200,
            budget_kb: 100,
        },
        SongTransitionError::MissingSectionRemaining,
        SongTransitionError::ManualArmOnlyTrigger,
        SongTransitionError::TransitionBlockedDuringFade {
            active_song_id: "s1".to_string(),
        },
        SongTransitionError::TailVoiceBudgetExceeded {
            requested: 20,
            budget: 16,
        },
        SongTransitionError::NumericOverflow {
            context: "测试溢出",
        },
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert_eq!(format!("{err}"), msg);
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    assert!(!SongTransitionTrigger::NextBar.label_zh().is_empty());
    assert!(!TailSpilloverMode::BudgetedSpillover.label_zh().is_empty());
    assert!(!FadeCurveKind::EqualPower.label_zh().is_empty());
    assert!(!PreloadStatus::WarmReady.label_zh().is_empty());
}
