use super::*;

fn sample_ranker() -> CommandPaletteRanker {
    let Ok(mut ranker) = CommandPaletteRanker::new(FuzzyWeightConfig::default()) else {
        return CommandPaletteRanker {
            config: FuzzyWeightConfig::default(),
            commands: BTreeMap::new(),
            usage: BTreeMap::new(),
            last_clock_ms: 0,
        };
    };
    let entries = vec![
        CommandEntry::new("transport.play", "播放/停止", CommandCategory::Transport)
            .with_alias("Play Toggle")
            .with_keyword("start stop space")
            .with_shortcut("Space"),
        CommandEntry::new("edit.quantize", "量化 MIDI 音符", CommandCategory::Midi)
            .with_alias("Quantize Notes")
            .with_keyword("grid snap timing")
            .with_shortcut("Q")
            .with_context(CommandContext::PianoRoll),
        CommandEntry::new("track.add_audio", "新建音频轨道", CommandCategory::Track)
            .with_alias("Add Audio Track")
            .with_keyword("new channel rec")
            .with_shortcut("Ctrl+T")
            .with_context(CommandContext::Arrangement),
        CommandEntry::new("mixer.normalize", "混音响度归一化", CommandCategory::Mixer)
            .with_alias("Normalize Loudness")
            .with_keyword("lufs gain")
            .with_context(CommandContext::Mixer),
        CommandEntry::new("export.stems", "导出分轨 Stems", CommandCategory::Export)
            .with_alias("Export Stems")
            .with_keyword("bounce wav render")
            .with_base_priority(20),
        CommandEntry::new("edit.disabled", "已禁用命令", CommandCategory::Edit)
            .with_available(false),
    ];
    for entry in entries {
        let _ = ranker.register_command(entry);
    }
    ranker
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = FuzzyWeightConfig::default();
    cfg.half_life_ms = 0;
    assert_eq!(
        CommandPaletteRanker::new(cfg.clone()),
        Err(PaletteError::InvalidDecayHalfLife)
    );
    let err_msg = PaletteError::InvalidDecayHalfLife.to_string();
    assert!(err_msg.contains("衰减半衰期"));

    let mut cfg2 = FuzzyWeightConfig::default();
    cfg2.max_results = 0;
    assert_eq!(
        CommandPaletteRanker::new(cfg2),
        Err(PaletteError::InvalidQueryLimit)
    );
}

#[test]
fn register_command_validates_id_and_title_and_duplicates() {
    let mut ranker = sample_ranker();
    let empty_id = CommandEntry::new("   ", "空标识", CommandCategory::System);
    assert_eq!(
        ranker.register_command(empty_id),
        Err(PaletteError::EmptyCommandId)
    );

    let empty_title = CommandEntry::new("sys.blank", "  ", CommandCategory::System);
    assert_eq!(
        ranker.register_command(empty_title),
        Err(PaletteError::EmptyTitle("sys.blank".to_string()))
    );

    let dup = CommandEntry::new("transport.play", "重复播放", CommandCategory::Transport);
    assert_eq!(
        ranker.register_command(dup),
        Err(PaletteError::DuplicateCommandId(
            "transport.play".to_string()
        ))
    );
}

#[test]
fn exact_and_prefix_beats_scattered_subsequence() {
    let cfg = FuzzyWeightConfig::default();
    let query: Vec<char> = normalize_query("play").chars().collect();
    let exact = fuzzy_score_candidate("Play", &query, &cfg);
    let prefix = fuzzy_score_candidate("Play Toggle", &query, &cfg);
    let scattered = fuzzy_score_candidate("Plugin Array Layout", &query, &cfg);

    assert!(exact.is_some());
    assert!(prefix.is_some());
    assert!(scattered.is_some());
    if let (Some(e), Some(p), Some(s)) = (exact, prefix, scattered) {
        assert!(e.exact);
        assert!(p.prefix);
        assert!(!s.prefix);
        assert!(e.score > p.score);
        assert!(p.score > s.score);
    }
}

#[test]
fn chinese_unicode_subsequence_matching_works() {
    let ranker = sample_ranker();
    let query = PaletteQuery::new("量化音符", 1_000);
    let report = ranker.query(&query);
    assert!(report.is_ok());
    if let Ok(ok) = report {
        assert_eq!(ok.results.len(), 1);
        assert_eq!(ok.results[0].id, "edit.quantize");
        assert_eq!(ok.results[0].matched_field, Some(MatchFieldKind::Title));
    }
}

#[test]
fn camel_case_boundary_bonus_prefers_initials() {
    let cfg = FuzzyWeightConfig::default();
    let query: Vec<char> = normalize_query("at").chars().collect();
    let camel = fuzzy_score_candidate("addTrack", &query, &cfg);
    let mid = fuzzy_score_candidate("format", &query, &cfg);
    assert!(camel.is_some());
    assert!(mid.is_some());
    if let (Some(c), Some(m)) = (camel, mid) {
        assert!(c.score > m.score);
    }
}

#[test]
fn frecency_decays_monotonically_with_half_life() {
    let half_life = 86_400_000u64;
    let d0 = decay_factor_permille(0, half_life);
    let d_half = decay_factor_permille(half_life / 2, half_life);
    let d1 = decay_factor_permille(half_life, half_life);
    let d2 = decay_factor_permille(half_life * 2, half_life);
    let d12 = decay_factor_permille(half_life * 12, half_life);

    assert_eq!(d0, 1000);
    assert!(d_half > d1);
    assert_eq!(d1, 500);
    assert_eq!(d2, 250);
    assert_eq!(d12, 0);
}

#[test]
fn execution_history_boosts_frecency_and_respects_clock_order() {
    let mut ranker = sample_ranker();
    let first = ranker.record_execution("export.stems", 10_000, CommandContext::Global, 2);
    assert!(first.is_ok());

    let regressed = ranker.record_execution("export.stems", 9_999, CommandContext::Global, 1);
    assert_eq!(
        regressed,
        Err(PaletteError::ClockRegression {
            previous_ms: 10_000,
            current_ms: 9_999,
        })
    );

    let report = ranker.query(&PaletteQuery::new("", 10_500));
    assert!(report.is_ok());
    if let Ok(ok) = report {
        assert_eq!(ok.results[0].id, "export.stems");
        assert!(ok.results[0].frecency_score > 0);
        assert_eq!(ok.results[0].usage_count, 1);
    }
}

#[test]
fn context_bonus_and_pinned_command_affect_ranking() {
    let mut ranker = sample_ranker();
    let piano_report =
        ranker.query(&PaletteQuery::new("", 20_000).with_context(CommandContext::PianoRoll));
    assert!(piano_report.is_ok());
    if let Ok(ok) = piano_report {
        assert_eq!(ok.results[0].id, "edit.quantize");
        assert!(ok.results[0].context_bonus > 0);
    }

    assert!(ranker.set_pinned("mixer.normalize", true).is_ok());
    let pinned_report =
        ranker.query(&PaletteQuery::new("", 20_000).with_context(CommandContext::PianoRoll));
    assert!(pinned_report.is_ok());
    if let Ok(ok) = pinned_report {
        assert_eq!(ok.results[0].id, "mixer.normalize");
        assert!(ok.results[0].pinned);
    }
}

#[test]
fn category_and_availability_filters_update_diagnostics() {
    let ranker = sample_ranker();
    let query = PaletteQuery::new("", 1_000).with_category_filter(CommandCategory::Export);
    let report = ranker.query(&query);
    assert!(report.is_ok());
    if let Ok(ok) = report {
        assert_eq!(ok.diagnostics.scanned_commands, 6);
        assert_eq!(ok.diagnostics.filtered_unavailable, 1);
        assert_eq!(ok.diagnostics.filtered_category, 4);
        assert_eq!(ok.results.len(), 1);
        assert_eq!(ok.results[0].id, "export.stems");
    }

    let include_disabled = PaletteQuery::new("已禁用", 1_000).with_include_unavailable(true);
    let report2 = ranker.query(&include_disabled);
    assert!(report2.is_ok());
    if let Ok(ok) = report2 {
        assert_eq!(ok.results.len(), 1);
        assert_eq!(ok.results[0].id, "edit.disabled");
    }
}

#[test]
fn query_limit_and_length_guard_and_prune_history() {
    let mut ranker = sample_ranker();
    let _ = ranker.record_execution("transport.play", 1_000, CommandContext::Global, 1);
    let _ = ranker.record_execution("track.add_audio", 50_000, CommandContext::Arrangement, 1);
    let removed = ranker.prune_history(10_000);
    assert_eq!(removed, 1);
    assert_eq!(ranker.tracked_usage_count(), 1);

    let limited = ranker.query(&PaletteQuery::new("", 60_000).with_limit(2));
    assert!(limited.is_ok());
    if let Ok(ok) = limited {
        assert_eq!(ok.results.len(), 2);
        assert_eq!(ok.diagnostics.truncated_by_limit, 3);
    }

    let too_long = "a".repeat(200);
    let err = ranker.query(&PaletteQuery::new(too_long, 60_000));
    assert_eq!(
        err,
        Err(PaletteError::InvalidQueryLength {
            max_chars: 128,
            actual: 200,
        })
    );
}

#[test]
fn snapshot_roundtrip_preserves_state() {
    let mut ranker = sample_ranker();
    let _ = ranker.record_execution("edit.quantize", 5_000, CommandContext::PianoRoll, 3);
    let snapshot = ranker.export_snapshot();
    let restored = CommandPaletteRanker::from_snapshot(snapshot);
    assert!(restored.is_ok());
    if let Ok(r) = restored {
        assert_eq!(r.command_count(), ranker.command_count());
        assert_eq!(r.tracked_usage_count(), ranker.tracked_usage_count());
        assert_eq!(
            r.compute_frecency("edit.quantize", 6_000, CommandContext::PianoRoll),
            ranker.compute_frecency("edit.quantize", 6_000, CommandContext::PianoRoll)
        );
    }
}

#[test]
fn unregister_and_shortcut_matching() {
    let mut ranker = sample_ranker();
    let report = ranker.query(&PaletteQuery::new("Ctrl+T", 1_000));
    assert!(report.is_ok());
    if let Ok(ok) = report {
        assert_eq!(ok.results.len(), 1);
        assert_eq!(ok.results[0].id, "track.add_audio");
        assert_eq!(ok.results[0].matched_field, Some(MatchFieldKind::Shortcut));
    }

    assert!(ranker.unregister_command("track.add_audio").is_ok());
    assert_eq!(
        ranker.unregister_command("track.add_audio"),
        Err(PaletteError::CommandNotFound("track.add_audio".to_string()))
    );
}
