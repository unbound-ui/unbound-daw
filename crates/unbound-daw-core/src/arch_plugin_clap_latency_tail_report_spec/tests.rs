use super::{
    ClapActivationState, ClapExtensionKind, ClapThreadKind, LatencyReport, LatencyTailValidator,
    RecalcDispatchMode, RecalcTriggerReason, RecalcTriggerRequest, SpecError, SpecPolicy, TailKind,
    TailReport, classify_tail, tail_to_raw,
};

fn base_latency(plugin_id: &str, samples: u32, seq: u64) -> LatencyReport {
    LatencyReport {
        plugin_id: plugin_id.to_owned(),
        reported_samples: samples,
        sample_rate_hz: 48_000,
        thread: ClapThreadKind::MainThread,
        activation_state: ClapActivationState::ActiveProcessing,
        host_changed_notified: true,
        sequence: seq,
    }
}

fn base_tail(plugin_id: &str, raw_tail_samples: u32, seq: u64) -> TailReport {
    TailReport {
        plugin_id: plugin_id.to_owned(),
        raw_tail_samples,
        sample_rate_hz: 48_000,
        thread: ClapThreadKind::MainThread,
        activation_state: ClapActivationState::ActiveProcessing,
        host_changed_notified: true,
        has_feedback_or_reverb: raw_tail_samples == u32::MAX,
        sequence: seq,
    }
}

#[test]
fn latency_report_accepts_valid_main_thread_update() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let out = validator.apply_latency_report(&base_latency("org.unbound.eq", 240, 1));
    assert!(out.is_ok());
    if let Ok(res) = out {
        assert_eq!(res.current_samples, 240);
        assert!(res.changed);
        assert!(res.recalc_required);
        assert_eq!(res.latency_ms_scaled_1000, 5_000);
    }
    assert_eq!(validator.summary().dirty_plugins, 1);
}

#[test]
fn latency_report_rejects_audio_thread_host_notify() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let mut report = base_latency("org.unbound.comp", 128, 1);
    report.thread = ClapThreadKind::AudioThread;
    let err = validator.apply_latency_report(&report);
    assert_eq!(
        err,
        Err(SpecError::NonMainThreadHostNotify {
            plugin_id: "org.unbound.comp".to_owned(),
            extension: ClapExtensionKind::Latency,
            thread: ClapThreadKind::AudioThread,
        })
    );
}

#[test]
fn latency_report_rejects_unnotified_change_during_active_processing() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let mut report = base_latency("org.unbound.lim", 512, 1);
    report.host_changed_notified = false;
    let err = validator.apply_latency_report(&report);
    assert_eq!(
        err,
        Err(SpecError::UnnotifiedLatencyChange {
            plugin_id: "org.unbound.lim".to_owned(),
            old_samples: 0,
            new_samples: 512,
        })
    );
}

#[test]
fn latency_report_rejects_invalid_sample_rate_and_limit() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let mut bad_sr = base_latency("org.unbound.sr", 64, 1);
    bad_sr.sample_rate_hz = 4_000;
    assert_eq!(
        validator.apply_latency_report(&bad_sr),
        Err(SpecError::InvalidSampleRate {
            sample_rate_hz: 4_000,
            min: 8_000,
            max: 768_000,
        })
    );

    let bad_lat = base_latency("org.unbound.big", 500_000, 1);
    assert_eq!(
        validator.apply_latency_report(&bad_lat),
        Err(SpecError::LatencyExceedsLimit {
            plugin_id: "org.unbound.big".to_owned(),
            reported: 500_000,
            max: 480_000,
        })
    );
}

#[test]
fn latency_report_rejects_non_monotonic_sequence() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    assert!(
        validator
            .apply_latency_report(&base_latency("org.unbound.seq", 100, 5))
            .is_ok()
    );
    assert_eq!(
        validator.apply_latency_report(&base_latency("org.unbound.seq", 120, 5)),
        Err(SpecError::NonMonotonicSequence {
            plugin_id: "org.unbound.seq".to_owned(),
            last_seq: 5,
            new_seq: 5,
        })
    );
}

#[test]
fn tail_classification_and_infinite_sentinel_round_trip() {
    assert_eq!(classify_tail(u32::MAX), TailKind::Infinite);
    assert_eq!(tail_to_raw(TailKind::Infinite), u32::MAX);
    assert_eq!(classify_tail(96_000), TailKind::Finite { samples: 96_000 });
    assert_eq!(tail_to_raw(TailKind::Finite { samples: 96_000 }), 96_000);
}

#[test]
fn tail_report_handles_infinite_tail_and_offline_bounce_policy() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let out = validator.apply_tail_report(&base_tail("org.unbound.reverb", u32::MAX, 1));
    assert!(out.is_ok());
    if let Ok(res) = out {
        assert_eq!(res.current_tail, TailKind::Infinite);
        assert_eq!(res.effective_bounce_tail_samples, 960_000);
    }
    assert_eq!(validator.summary().infinite_tail_plugins, 1);

    let bounce_policy = SpecPolicy {
        offline_bounce_mode: true,
        forbid_infinite_tail_in_bounce: true,
        ..SpecPolicy::default()
    };
    let mut bounce_validator = LatencyTailValidator::new(bounce_policy);
    assert_eq!(
        bounce_validator.apply_tail_report(&base_tail("org.unbound.reverb", u32::MAX, 1)),
        Err(SpecError::InfiniteTailForbiddenInBounce {
            plugin_id: "org.unbound.reverb".to_owned(),
        })
    );
}

#[test]
fn tail_report_rejects_suspicious_near_sentinel_value() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let suspicious = u32::MAX - 10;
    assert_eq!(
        validator.apply_tail_report(&base_tail("org.unbound.badtail", suspicious, 1)),
        Err(SpecError::SuspiciousTailSentinel {
            plugin_id: "org.unbound.badtail".to_owned(),
            reported: suspicious,
        })
    );
}

#[test]
fn tail_report_rejects_background_thread_notify_and_unnotified_change() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    let mut bg = base_tail("org.unbound.bg", 48_000, 1);
    bg.thread = ClapThreadKind::BackgroundThread;
    assert_eq!(
        validator.apply_tail_report(&bg),
        Err(SpecError::NonMainThreadHostNotify {
            plugin_id: "org.unbound.bg".to_owned(),
            extension: ClapExtensionKind::Tail,
            thread: ClapThreadKind::BackgroundThread,
        })
    );

    let mut unnotified = base_tail("org.unbound.quiet", 48_000, 1);
    unnotified.host_changed_notified = false;
    assert_eq!(
        validator.apply_tail_report(&unnotified),
        Err(SpecError::UnnotifiedTailChange {
            plugin_id: "org.unbound.quiet".to_owned(),
            old_raw: 0,
            new_raw: 48_000,
        })
    );
}

#[test]
fn recalc_trigger_validates_thread_debounce_and_redundancy() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    assert!(
        validator
            .apply_latency_report(&base_latency("org.unbound.dyn", 64, 1))
            .is_ok()
    );

    let bad_target = RecalcTriggerRequest {
        plugin_id: "org.unbound.dyn".to_owned(),
        reason: RecalcTriggerReason::LatencyChanged,
        origin_thread: ClapThreadKind::MainThread,
        target_thread: ClapThreadKind::AudioThread,
        old_latency_samples: 64,
        new_latency_samples: 128,
        old_tail_samples: 0,
        new_tail_samples: 0,
        is_audio_thread_realtime: false,
        debounce_elapsed_us: 2_000,
        sequence: 1,
    };
    assert_eq!(
        validator.validate_recalc_trigger(&bad_target),
        Err(SpecError::InvalidRecalcTargetThread {
            plugin_id: "org.unbound.dyn".to_owned(),
            target_thread: ClapThreadKind::AudioThread,
        })
    );

    let redundant = RecalcTriggerRequest {
        target_thread: ClapThreadKind::MainThread,
        new_latency_samples: 64,
        ..bad_target.clone()
    };
    assert_eq!(
        validator.validate_recalc_trigger(&redundant),
        Err(SpecError::RedundantRecalcTrigger {
            plugin_id: "org.unbound.dyn".to_owned(),
            reason: RecalcTriggerReason::LatencyChanged,
        })
    );

    let early = RecalcTriggerRequest {
        target_thread: ClapThreadKind::MainThread,
        debounce_elapsed_us: 200,
        ..bad_target.clone()
    };
    assert_eq!(
        validator.validate_recalc_trigger(&early),
        Err(SpecError::DebounceWindowNotElapsed {
            plugin_id: "org.unbound.dyn".to_owned(),
            elapsed_us: 200,
            min_us: 1_000,
        })
    );

    let deferred = RecalcTriggerRequest {
        origin_thread: ClapThreadKind::AudioThread,
        target_thread: ClapThreadKind::MainThread,
        is_audio_thread_realtime: true,
        debounce_elapsed_us: 2_000,
        old_tail_samples: 48_000,
        new_tail_samples: u32::MAX,
        ..bad_target
    };
    let plan = validator.validate_recalc_trigger(&deferred);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.dispatch_mode, RecalcDispatchMode::DeferredToMainThread);
        assert_eq!(p.latency_delta, 64);
        assert!(p.tail_became_infinite);
        assert!(!p.tail_cleared_infinite);
        assert!(p.needs_graph_pdc_rebuild);
    }
}

#[test]
fn chain_compensation_and_acknowledge_recalc_work_end_to_end() {
    let mut validator = LatencyTailValidator::new(SpecPolicy::default());
    assert!(
        validator
            .apply_latency_report(&base_latency("p.a", 120, 1))
            .is_ok()
    );
    assert!(
        validator
            .apply_tail_report(&base_tail("p.a", 24_000, 1))
            .is_ok()
    );
    assert!(
        validator
            .apply_latency_report(&base_latency("p.b", 380, 1))
            .is_ok()
    );
    assert!(
        validator
            .apply_tail_report(&base_tail("p.b", u32::MAX, 1))
            .is_ok()
    );

    let chain = validator.compute_chain_compensation(&["p.a", "p.b"]);
    assert!(chain.is_ok());
    if let Ok(summary) = chain {
        assert_eq!(summary.plugin_count, 2);
        assert_eq!(summary.total_latency_samples, 500);
        assert_eq!(summary.max_finite_tail_samples, 24_000);
        assert!(summary.has_infinite_tail);
        assert_eq!(summary.dirty_plugins.len(), 2);
    }

    assert!(validator.acknowledge_recalc("p.a").is_ok());
    assert_eq!(validator.summary().dirty_plugins, 1);

    assert_eq!(
        validator.compute_chain_compensation(&["p.missing"]),
        Err(SpecError::PluginNotTracked {
            plugin_id: "p.missing".to_owned(),
        })
    );
}
