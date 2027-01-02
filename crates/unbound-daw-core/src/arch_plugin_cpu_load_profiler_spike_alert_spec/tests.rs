use super::*;

fn sample_plugin(id: &str, name: &str, kind: PluginProcessKind) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: String::from(id),
        display_name: String::from(name),
        kind,
        track_index: 1,
        slot_index: 0,
        bypassed: false,
    }
}

fn new_default_profiler() -> Result<PluginCpuLoadProfiler, ProfilerError> {
    PluginCpuLoadProfiler::new(BufferBudget::default(), AlertThresholds::default())
}

#[test]
fn buffer_budget_computes_duration_and_headroom() {
    let budget = BufferBudget {
        sample_rate_hz: 48_000,
        block_size_samples: 240,
        safety_headroom_bps: 2_000,
    };
    assert_eq!(budget.validate(), Ok(()));
    assert_eq!(budget.block_duration_ns(), 5_000_000);
    assert_eq!(budget.usable_budget_ns(), 4_000_000);
    assert_eq!(budget.load_bps_for_elapsed(2_000_000), 5_000);
    assert_eq!(budget.load_bps_for_elapsed(4_000_000), 10_000);
}

#[test]
fn buffer_budget_rejects_out_of_range_values() {
    let bad_rate = BufferBudget {
        sample_rate_hz: 4_000,
        ..BufferBudget::default()
    };
    assert!(matches!(
        bad_rate.validate(),
        Err(ProfilerError::InvalidBufferConfig {
            field: "采样率",
            ..
        })
    ));

    let bad_block = BufferBudget {
        block_size_samples: 8,
        ..BufferBudget::default()
    };
    assert!(matches!(
        bad_block.validate(),
        Err(ProfilerError::InvalidBufferConfig {
            field: "块大小",
            ..
        })
    ));

    let bad_headroom = BufferBudget {
        safety_headroom_bps: 6_000,
        ..BufferBudget::default()
    };
    assert!(matches!(
        bad_headroom.validate(),
        Err(ProfilerError::InvalidBufferConfig {
            field: "安全余量基点",
            ..
        })
    ));
}

#[test]
fn alert_thresholds_validation_and_classification() {
    let thresholds = AlertThresholds::default();
    assert_eq!(thresholds.validate(), Ok(()));
    assert_eq!(thresholds.classify_bps(4_999), SpikeAlertLevel::Nominal);
    assert_eq!(thresholds.classify_bps(5_000), SpikeAlertLevel::Elevated);
    assert_eq!(thresholds.classify_bps(7_000), SpikeAlertLevel::Warning);
    assert_eq!(thresholds.classify_bps(8_500), SpikeAlertLevel::Critical);
    assert_eq!(thresholds.classify_bps(10_000), SpikeAlertLevel::Overload);

    let invalid = AlertThresholds {
        elevated_bps: 7_500,
        warning_bps: 7_000,
        ..AlertThresholds::default()
    };
    assert!(matches!(
        invalid.validate(),
        Err(ProfilerError::InvalidThresholdOrder { .. })
    ));
}

#[test]
fn register_duplicate_and_unregister_plugin() {
    let mut profiler = match new_default_profiler() {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let desc = sample_plugin("eq-main", "主均衡器", PluginProcessKind::AudioEffect);
    assert_eq!(profiler.register_plugin(desc.clone()), Ok(()));
    assert_eq!(profiler.plugin_count(), 1);
    assert!(matches!(
        profiler.register_plugin(desc),
        Err(ProfilerError::DuplicatePlugin { .. })
    ));
    let removed = profiler.unregister_plugin("eq-main");
    assert!(removed.is_ok());
    assert_eq!(profiler.plugin_count(), 0);
}

#[test]
fn consecutive_warnings_escalate_to_critical() {
    let budget = BufferBudget {
        sample_rate_hz: 48_000,
        block_size_samples: 480,
        safety_headroom_bps: 0,
    };
    let thresholds = AlertThresholds {
        consecutive_spikes_for_escalation: 3,
        cooldown_blocks: 2,
        ..AlertThresholds::default()
    };
    let mut profiler = match PluginCpuLoadProfiler::new(budget, thresholds) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let reg = profiler.register_plugin(sample_plugin(
        "comp-1",
        "总线压缩",
        PluginProcessKind::AudioEffect,
    ));
    assert_eq!(reg, Ok(()));

    let e1 = profiler.record_sample(
        "comp-1",
        TimingSample {
            block_index: 1,
            elapsed_ns: 7_200_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(
        e1,
        Ok(Some(ref ev)) if ev.level == SpikeAlertLevel::Warning
    ));

    let e2 = profiler.record_sample(
        "comp-1",
        TimingSample {
            block_index: 2,
            elapsed_ns: 7_300_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(e2, Ok(None)));

    let e3 = profiler.record_sample(
        "comp-1",
        TimingSample {
            block_index: 3,
            elapsed_ns: 7_400_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(
        e3,
        Ok(Some(ref ev)) if ev.level == SpikeAlertLevel::Critical
    ));
}

#[test]
fn cooldown_prevents_alert_flapping_then_recovers() {
    let budget = BufferBudget {
        sample_rate_hz: 48_000,
        block_size_samples: 480,
        safety_headroom_bps: 0,
    };
    let thresholds = AlertThresholds {
        cooldown_blocks: 2,
        ..AlertThresholds::default()
    };
    let mut profiler = match PluginCpuLoadProfiler::new(budget, thresholds) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let reg = profiler.register_plugin(sample_plugin(
        "rev-1",
        "混响",
        PluginProcessKind::AudioEffect,
    ));
    assert_eq!(reg, Ok(()));

    let _ = profiler.record_sample(
        "rev-1",
        TimingSample {
            block_index: 1,
            elapsed_ns: 8_800_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );

    let hold1 = profiler.record_sample(
        "rev-1",
        TimingSample {
            block_index: 2,
            elapsed_ns: 1_000_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(hold1, Ok(None)));

    let hold2 = profiler.record_sample(
        "rev-1",
        TimingSample {
            block_index: 3,
            elapsed_ns: 1_000_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(hold2, Ok(None)));

    let recovered = profiler.record_sample(
        "rev-1",
        TimingSample {
            block_index: 4,
            elapsed_ns: 1_000_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(
        recovered,
        Ok(Some(ref ev)) if ev.level == SpikeAlertLevel::Nominal
    ));
}

#[test]
fn xrun_forces_overload_and_denormal_elevates() {
    let budget = BufferBudget {
        sample_rate_hz: 48_000,
        block_size_samples: 480,
        safety_headroom_bps: 0,
    };
    let mut profiler = match PluginCpuLoadProfiler::new(budget, AlertThresholds::default()) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        profiler.register_plugin(sample_plugin(
            "synth-1",
            "合成器",
            PluginProcessKind::Instrument
        )),
        Ok(())
    );
    let denorm_ev = profiler.record_sample(
        "synth-1",
        TimingSample {
            block_index: 1,
            elapsed_ns: 500_000,
            xrun_detected: false,
            denormal_detected: true,
        },
    );
    assert!(matches!(
        denorm_ev,
        Ok(Some(ref ev)) if ev.level == SpikeAlertLevel::Elevated
    ));

    let xrun_ev = profiler.record_sample(
        "synth-1",
        TimingSample {
            block_index: 2,
            elapsed_ns: 600_000,
            xrun_detected: true,
            denormal_detected: false,
        },
    );
    assert!(matches!(
        xrun_ev,
        Ok(Some(ref ev)) if ev.level == SpikeAlertLevel::Overload && ev.action == AlertAction::ForceSafetyMute
    ));
}

#[test]
fn snapshot_percentiles_top_consumers_and_host_summary() {
    let budget = BufferBudget {
        sample_rate_hz: 48_000,
        block_size_samples: 480,
        safety_headroom_bps: 0,
    };
    let mut profiler = match PluginCpuLoadProfiler::new(budget, AlertThresholds::default()) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        profiler.register_plugin(sample_plugin("a", "插件甲", PluginProcessKind::AudioEffect)),
        Ok(())
    );
    assert_eq!(
        profiler.register_plugin(sample_plugin("b", "插件乙", PluginProcessKind::Instrument)),
        Ok(())
    );
    for idx in 1..=20u64 {
        let res = profiler.record_sample(
            "a",
            TimingSample {
                block_index: idx,
                elapsed_ns: idx * 100_000,
                xrun_detected: false,
                denormal_detected: false,
            },
        );
        assert!(res.is_ok());
    }
    let _ = profiler.record_sample(
        "b",
        TimingSample {
            block_index: 1,
            elapsed_ns: 8_600_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );

    let snap_a = profiler.snapshot("a");
    assert!(snap_a.is_ok());
    if let Ok(s) = snap_a {
        assert_eq!(s.sample_count, 20);
        assert_eq!(s.p95_elapsed_ns, 1_900_000);
        assert_eq!(s.p99_elapsed_ns, 2_000_000);
    }

    let top = profiler.top_consumers(1);
    assert_eq!(top.len(), 1);
    assert_eq!(top[0].plugin_id, "b");

    let summary = profiler.host_summary();
    assert_eq!(summary.active_plugin_count, 2);
    assert!(summary.flagged_plugins.contains("b"));
    assert_eq!(summary.highest_level, SpikeAlertLevel::Overload);

    let drained = profiler.drain_alerts();
    assert!(!drained.is_empty());
    assert!(profiler.drain_alerts().is_empty());
}

#[test]
fn backwards_block_index_and_bypass_handling() {
    let mut profiler = match new_default_profiler() {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        profiler.register_plugin(sample_plugin("lim", "限幅器", PluginProcessKind::Utility)),
        Ok(())
    );
    let _ = profiler.record_sample(
        "lim",
        TimingSample {
            block_index: 5,
            elapsed_ns: 1_000_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    let err = profiler.record_sample(
        "lim",
        TimingSample {
            block_index: 4,
            elapsed_ns: 1_000_000,
            xrun_detected: false,
            denormal_detected: false,
        },
    );
    assert!(matches!(err, Err(ProfilerError::InvalidSample { .. })));

    assert_eq!(profiler.set_bypassed("lim", true), Ok(()));
    let bypassed_ev = profiler.record_sample(
        "lim",
        TimingSample {
            block_index: 6,
            elapsed_ns: 99_000_000,
            xrun_detected: true,
            denormal_detected: true,
        },
    );
    assert!(matches!(bypassed_ev, Ok(None)));
    assert_eq!(profiler.host_summary().active_plugin_count, 0);
}
