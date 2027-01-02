use super::*;

fn must_engine(cfg: HumanizeSpecConfig) -> DrumHumanizeEngine {
    match DrumHumanizeEngine::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化引擎失败：{}", err);
            loop {}
        }
    }
}

fn must_process(engine: &DrumHumanizeEngine, hits: &[DrumHitInput]) -> HumanizeResult {
    match engine.process(hits) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "执行人性化处理失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_deterministic_seed_reproducibility() {
    let cfg_a = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 96.0, 20270101);
    let cfg_b = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 96.0, 20270101);
    let engine_a = must_engine(cfg_a);
    let engine_b = must_engine(cfg_b);

    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::Kick, 0, 110),
        DrumHitInput::new(2, DrumKitPiece::ClosedHiHat, 240, 88),
        DrumHitInput::new(3, DrumKitPiece::Snare, 480, 105),
        DrumHitInput::new(4, DrumKitPiece::ClosedHiHat, 720, 85),
        DrumHitInput::new(5, DrumKitPiece::Kick, 960, 108),
        DrumHitInput::new(6, DrumKitPiece::Snare, 1440, 102),
    ];

    let res_a = must_process(&engine_a, &hits);
    let res_b = must_process(&engine_b, &hits);

    assert_eq!(res_a.hits, res_b.hits);
    assert_eq!(res_a.audit, res_b.audit);
    assert_eq!(res_a.audit.seed, 20270101);
}

#[test]
fn test_instrument_microtiming_laid_back_rush_and_pocket() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(960, 120.0, 42);
    cfg.instrument_rules.insert(
        DrumKitPiece::Kick,
        InstrumentMicrotimingRule::pocket(0.0, 0.0),
    );
    cfg.instrument_rules.insert(
        DrumKitPiece::Snare,
        InstrumentMicrotimingRule::laid_back(15.0, 0.0, 0.0),
    );
    cfg.instrument_rules.insert(
        DrumKitPiece::ClosedHiHat,
        InstrumentMicrotimingRule::rush(8.0, 0.0, 0.0),
    );
    cfg.gravity_curve.velocity_jitter_sigma = 0.0;

    let engine = must_engine(cfg);
    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::Kick, 1920, 100),
        DrumHitInput::new(2, DrumKitPiece::Snare, 2880, 100),
        DrumHitInput::new(3, DrumKitPiece::ClosedHiHat, 3840, 90),
    ];

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 3);

    let kick = &res.hits[0];
    let snare = &res.hits[1];
    let hat = &res.hits[2];

    assert_eq!(kick.applied_offset_ticks, 0);
    assert!(snare.applied_offset_ms > 14.0 && snare.applied_offset_ms < 16.0);
    assert!(snare.humanized_tick > snare.original_tick);
    assert!(hat.applied_offset_ms < -7.0 && hat.applied_offset_ms > -9.0);
    assert!(hat.humanized_tick < hat.original_tick);
}

#[test]
fn test_negative_tick_guardrail_clamps_rush_at_zero() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 7);
    cfg.instrument_rules.insert(
        DrumKitPiece::ClosedHiHat,
        InstrumentMicrotimingRule::rush(25.0, 0.0, 0.0),
    );
    let engine = must_engine(cfg);

    let hits = vec![DrumHitInput::new(10, DrumKitPiece::ClosedHiHat, 0, 90)];
    let res = must_process(&engine, &hits);

    assert_eq!(res.hits.len(), 1);
    assert_eq!(res.hits[0].humanized_tick, 0);
    assert!(res.hits[0].clamped_non_negative);
    assert_eq!(res.audit.negative_tick_clamp_count, 1);
}

#[test]
fn test_order_guardrail_prevents_same_piece_inversion() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 99);
    cfg.instrument_rules.insert(
        DrumKitPiece::Snare,
        InstrumentMicrotimingRule::pocket(18.0, 40.0),
    );
    cfg.limb_config.enabled = false;
    cfg.guardrails.preserve_per_instrument_order = true;
    cfg.guardrails.min_same_piece_gap_ticks = 2;

    let engine = must_engine(cfg);
    let mut hits = Vec::new();
    let mut idx = 0_u64;
    while idx < 16 {
        hits.push(DrumHitInput::new(
            idx + 1,
            DrumKitPiece::Snare,
            1000 + idx * 8,
            95,
        ));
        idx += 1;
    }

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 16);

    let mut prev_tick = 0_u64;
    for (pos, h) in res.hits.iter().enumerate() {
        if pos > 0 {
            assert!(h.humanized_tick >= prev_tick + 2);
        }
        prev_tick = h.humanized_tick;
    }
    assert!(res.audit.order_guard_adjust_count > 0);
}

#[test]
fn test_metric_gravity_curve_accent_hierarchy() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 11);
    cfg.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg.instrument_rules.clear();
    cfg.gravity_curve.velocity_jitter_sigma = 0.0;
    cfg.fatigue_model.enabled = false;

    let engine = must_engine(cfg);
    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::ClosedHiHat, 0, 100),
        DrumHitInput::new(2, DrumKitPiece::ClosedHiHat, 120, 100),
        DrumHitInput::new(3, DrumKitPiece::ClosedHiHat, 240, 100),
        DrumHitInput::new(4, DrumKitPiece::ClosedHiHat, 480, 100),
        DrumHitInput::new(5, DrumKitPiece::ClosedHiHat, 960, 100),
    ];

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 5);
    assert_eq!(res.hits[0].beat_tier, BeatAccentTier::Downbeat);
    assert_eq!(res.hits[1].beat_tier, BeatAccentTier::SubdivisionSixteenth);
    assert_eq!(res.hits[2].beat_tier, BeatAccentTier::SubdivisionEighth);
    assert_eq!(res.hits[3].beat_tier, BeatAccentTier::WeakBeat);
    assert_eq!(res.hits[4].beat_tier, BeatAccentTier::SecondaryStrong);

    assert!(res.hits[0].humanized_velocity > res.hits[4].humanized_velocity);
    assert!(res.hits[4].humanized_velocity > res.hits[3].humanized_velocity);
    assert!(res.hits[3].humanized_velocity > res.hits[2].humanized_velocity);
    assert!(res.hits[2].humanized_velocity > res.hits[1].humanized_velocity);
}

#[test]
fn test_fast_roll_fatigue_velocity_decay_and_recovery() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 55);
    cfg.instrument_rules.clear();
    cfg.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg.gravity_curve.downbeat_gain = 1.0;
    cfg.gravity_curve.secondary_strong_gain = 1.0;
    cfg.gravity_curve.weak_beat_gain = 1.0;
    cfg.gravity_curve.eighth_offbeat_gain = 1.0;
    cfg.gravity_curve.sixteenth_sub_gain = 1.0;
    cfg.gravity_curve.off_grid_gain = 1.0;
    cfg.gravity_curve.velocity_jitter_sigma = 0.0;
    cfg.limb_config.same_limb_min_retrigger_ms = 20.0;
    cfg.fatigue_model.enabled = true;
    cfg.fatigue_model.fast_interval_threshold_ms = 120.0;
    cfg.fatigue_model.fatigue_per_hit = 0.25;
    cfg.fatigue_model.max_fatigue_attenuation = 0.45;
    cfg.fatigue_model.alternate_hand_relief = 0.85;

    let engine = must_engine(cfg);
    let mut hits = Vec::new();
    let mut idx = 0_u64;
    while idx < 8 {
        hits.push(DrumHitInput::new(
            idx + 1,
            DrumKitPiece::Snare,
            idx * 50,
            110,
        ));
        idx += 1;
    }
    hits.push(DrumHitInput::new(99, DrumKitPiece::Snare, 3840, 110));

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 9);

    let first_vel = res.hits[0].humanized_velocity;
    let roll_end_vel = res.hits[7].humanized_velocity;
    let recovered_vel = res.hits[8].humanized_velocity;

    assert!(roll_end_vel < first_vel);
    assert!(res.hits[7].fatigue_factor < 0.90);
    assert!(recovered_vel > roll_end_vel);
    assert!(res.hits[8].fatigue_factor > 0.98);
}

#[test]
fn test_hands_overload_drops_lowest_priority_piece() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 123);
    cfg.instrument_rules.clear();
    cfg.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg.limb_config.enabled = true;
    cfg.limb_config.simultaneous_window_ms = 20.0;
    cfg.limb_config.resolution_policy = ConflictResolutionPolicy::DropLowerPriority;

    let engine = must_engine(cfg);
    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::Snare, 480, 110),
        DrumHitInput::new(2, DrumKitPiece::ClosedHiHat, 480, 92),
        DrumHitInput::new(3, DrumKitPiece::CrashLeft, 480, 105),
        DrumHitInput::new(4, DrumKitPiece::HighTom, 480, 80),
    ];

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 2);
    assert_eq!(res.audit.total_dropped_hits, 2);

    let kept_pieces: Vec<DrumKitPiece> = res.hits.iter().map(|h| h.piece).collect();
    assert!(kept_pieces.contains(&DrumKitPiece::Snare));
    assert!(kept_pieces.contains(&DrumKitPiece::CrashLeft));

    for rec in &res.audit.conflict_records {
        assert_eq!(rec.conflict_kind, LimbConflictKind::HandsOverload);
        assert!(rec.reason_zh.contains("双臂同时超载冲突"));
        assert!(!rec.competing_hit_ids.is_empty());
    }
}

#[test]
fn test_feet_overload_and_double_kick_expansion() {
    let mut cfg_single = HumanizeSpecConfig::tight_rock_drive_preset(480, 120.0, 77);
    cfg_single.instrument_rules.clear();
    cfg_single.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg_single.limb_config.allow_double_kick = false;
    cfg_single.limb_config.same_limb_min_retrigger_ms = 50.0;

    let engine_single = must_engine(cfg_single.clone());
    let rapid_kicks = vec![
        DrumHitInput::new(1, DrumKitPiece::Kick, 480, 115),
        DrumHitInput::new(2, DrumKitPiece::Kick, 500, 110),
    ];
    let res_single = must_process(&engine_single, &rapid_kicks);
    assert_eq!(res_single.hits.len(), 1);
    assert_eq!(res_single.audit.total_dropped_hits, 1);

    let mut cfg_double = cfg_single;
    cfg_double.limb_config.allow_double_kick = true;
    let engine_double = must_engine(cfg_double);
    let res_double = must_process(&engine_double, &rapid_kicks);
    assert_eq!(res_double.hits.len(), 2);
    assert_eq!(res_double.audit.total_dropped_hits, 0);
}

#[test]
fn test_defer_within_window_policy_recovers_retrigger_conflict() {
    let mut cfg = HumanizeSpecConfig::tight_rock_drive_preset(480, 120.0, 88);
    cfg.instrument_rules.clear();
    cfg.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg.limb_config.allow_double_kick = false;
    cfg.limb_config.simultaneous_window_ms = 5.0;
    cfg.limb_config.same_limb_min_retrigger_ms = 40.0;
    cfg.limb_config.resolution_policy = ConflictResolutionPolicy::DeferWithinWindow;

    let engine = must_engine(cfg);
    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::Kick, 480, 110),
        DrumHitInput::new(2, DrumKitPiece::Kick, 500, 105),
    ];

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 2);
    assert_eq!(res.audit.total_dropped_hits, 0);
    assert_eq!(res.audit.limb_defer_count, 1);
    assert!(res.hits[1].deferred_for_limb_ms > 0.0);
    assert!(res.hits[1].humanized_tick > 500);
}

#[test]
fn test_both_hands_hit_conflict_with_concurrent_hand_piece() {
    let mut cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 303);
    cfg.instrument_rules.clear();
    cfg.default_rule = InstrumentMicrotimingRule::pocket(0.0, 0.0);
    cfg.limb_config.simultaneous_window_ms = 15.0;

    let engine = must_engine(cfg);
    let mut both_hands_tom = DrumHitInput::new(2, DrumKitPiece::FloorTom, 960, 115);
    both_hands_tom.require_both_hands = true;

    let hits = vec![
        DrumHitInput::new(1, DrumKitPiece::Snare, 960, 110),
        both_hands_tom,
    ];

    let res = must_process(&engine, &hits);
    assert_eq!(res.hits.len(), 1);
    assert_eq!(res.hits[0].hit_id, 1);
    assert_eq!(res.audit.conflict_records.len(), 1);
    assert_eq!(
        res.audit.conflict_records[0].conflict_kind,
        LimbConflictKind::BothHandsBlocked
    );
    assert!(
        res.audit.conflict_records[0]
            .reason_zh
            .contains("需要双手齐奏")
    );
}

#[test]
fn test_audit_report_distribution_stats_and_chinese_summary() {
    let cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 100.0, 9001);
    let engine = must_engine(cfg);

    let mut hits = Vec::new();
    let mut bar = 0_u64;
    while bar < 4 {
        let base = bar * 1920;
        hits.push(DrumHitInput::new(
            bar * 10 + 1,
            DrumKitPiece::Kick,
            base,
            112,
        ));
        hits.push(DrumHitInput::new(
            bar * 10 + 2,
            DrumKitPiece::ClosedHiHat,
            base + 240,
            85,
        ));
        hits.push(DrumHitInput::new(
            bar * 10 + 3,
            DrumKitPiece::Snare,
            base + 480,
            106,
        ));
        hits.push(DrumHitInput::new(
            bar * 10 + 4,
            DrumKitPiece::ClosedHiHat,
            base + 720,
            84,
        ));
        hits.push(DrumHitInput::new(
            bar * 10 + 5,
            DrumKitPiece::Kick,
            base + 960,
            109,
        ));
        hits.push(DrumHitInput::new(
            bar * 10 + 6,
            DrumKitPiece::Snare,
            base + 1440,
            104,
        ));
        bar += 1;
    }

    let res = must_process(&engine, &hits);
    assert_eq!(res.audit.total_input_hits, 24);
    assert_eq!(res.audit.total_kept_hits, 24);
    assert_eq!(res.audit.global_timing_offset_ms_stats.count, 24);
    assert!(res.audit.global_timing_offset_ms_stats.variance >= 0.0);

    let snare_summary = match res.audit.per_piece_summaries.get(&DrumKitPiece::Snare) {
        Some(s) => s,
        None => {
            assert!(false, "缺少军鼓分乐器审计统计");
            return;
        }
    };
    let hat_summary = match res
        .audit
        .per_piece_summaries
        .get(&DrumKitPiece::ClosedHiHat)
    {
        Some(s) => s,
        None => {
            assert!(false, "缺少闭踩镲分乐器审计统计");
            return;
        }
    };

    assert!(snare_summary.timing_offset_ms_stats.mean > 8.0);
    assert!(hat_summary.timing_offset_ms_stats.mean < -2.0);
    assert!(
        res.audit
            .diagnostic_summary_zh
            .contains("打击乐人性化审计完成")
    );
    assert!(res.audit.diagnostic_summary_zh.contains("种子 9001"));
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut bad_ppq = HumanizeSpecConfig::neo_soul_laid_back_preset(0, 120.0, 1);
    match DrumHumanizeEngine::new(bad_ppq.clone()) {
        Err(err) => assert!(err.to_string().contains("每四分音符分辨率")),
        Ok(_) => assert!(false, "PPQ 为 0 应当返回校验错误"),
    }

    bad_ppq.ppq = 480;
    bad_ppq.bpm = 500.0;
    match DrumHumanizeEngine::new(bad_ppq) {
        Err(err) => assert!(err.to_string().contains("速度（BPM）")),
        Ok(_) => assert!(false, "BPM 超限应当返回校验错误"),
    }

    let valid_cfg = HumanizeSpecConfig::neo_soul_laid_back_preset(480, 120.0, 1);
    let engine = must_engine(valid_cfg);

    let bad_vel_hits = vec![DrumHitInput::new(5, DrumKitPiece::Kick, 0, 0)];
    match engine.process(&bad_vel_hits) {
        Err(err) => assert!(err.to_string().contains("超出合法 MIDI 范围")),
        Ok(_) => assert!(false, "力度 0 应当返回校验错误"),
    }

    let dup_hits = vec![
        DrumHitInput::new(7, DrumKitPiece::Kick, 0, 100),
        DrumHitInput::new(7, DrumKitPiece::Snare, 480, 100),
    ];
    match engine.process(&dup_hits) {
        Err(err) => assert!(err.to_string().contains("重复的打击乐事件编号")),
        Ok(_) => assert!(false, "重复事件编号应当返回校验错误"),
    }
}

#[test]
fn test_midi_note_roundtrip_and_empty_input_handling() {
    let pieces = [
        DrumKitPiece::Kick,
        DrumKitPiece::Snare,
        DrumKitPiece::SnareRimshot,
        DrumKitPiece::SnareGhost,
        DrumKitPiece::ClosedHiHat,
        DrumKitPiece::OpenHiHat,
        DrumKitPiece::PedalHiHat,
        DrumKitPiece::Ride,
        DrumKitPiece::CrashLeft,
        DrumKitPiece::CrashRight,
        DrumKitPiece::HighTom,
        DrumKitPiece::FloorTom,
    ];
    for piece in pieces {
        let note = piece.default_midi_note();
        assert_eq!(DrumKitPiece::from_midi_note(note), Some(piece));
        assert!(!piece.chinese_name().is_empty());
    }

    let engine = must_engine(HumanizeSpecConfig::tight_rock_drive_preset(480, 120.0, 0));
    let res = must_process(&engine, &[]);
    assert!(res.hits.is_empty());
    assert_eq!(res.audit.total_input_hits, 0);
    assert_eq!(res.audit.total_kept_hits, 0);
    assert_eq!(res.audit.total_dropped_hits, 0);
}
