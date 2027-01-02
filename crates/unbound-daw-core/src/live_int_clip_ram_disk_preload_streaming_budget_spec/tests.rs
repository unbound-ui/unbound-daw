use super::{
    BudgetPressureLevel, ClipAudioProfile, ClipResidencyMode, ClipTier, PreloadBudgetConfig,
    PreloadBudgetEngine, PreloadBudgetError, SeamlessSwitchRequest, SwitchReadiness,
    SwitchTriggerAction, ThrashDegradeStage, ThrashTelemetry,
};

fn base_config() -> PreloadBudgetConfig {
    PreloadBudgetConfig {
        total_ram_budget_bytes: 2 * 1024 * 1024,
        reserved_engine_bytes: 256 * 1024,
        max_disk_bandwidth_bps: 2 * 1024 * 1024,
        disk_safety_margin_permille: 200,
        head_buffer_ms: 250,
        stream_chunk_bytes: 64 * 1024,
        thrash_fault_rate_elevated: 30,
        thrash_fault_rate_critical: 100,
        thrash_fault_rate_emergency: 200,
        elevated_ram_permille: 700,
        critical_ram_permille: 850,
        emergency_ram_permille: 950,
        min_crossfade_ms: 15,
    }
}

fn make_clip(
    id: &str,
    duration_ms: u64,
    tier: ClipTier,
    pinned_ram: bool,
    weight: u16,
) -> ClipAudioProfile {
    ClipAudioProfile {
        clip_id: id.to_string(),
        scene_index: 0,
        track_index: 0,
        sample_rate_hz: 48_000,
        channels: 2,
        bytes_per_sample: 2,
        duration_ms,
        tier,
        pinned_ram,
        loop_enabled: true,
        last_triggered_ms: 1000,
        estimated_trigger_weight: weight,
    }
}

#[test]
fn config_and_clip_validation_return_chinese_errors() {
    let mut bad = base_config();
    bad.reserved_engine_bytes = bad.total_ram_budget_bytes;
    let err = PreloadBudgetEngine::new(bad);
    assert!(matches!(err, Err(PreloadBudgetError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("引擎保留内存"));
    }

    let mut engine = PreloadBudgetEngine::new(base_config()).ok();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        let mut bad_clip = make_clip("bad", 1000, ClipTier::ActivePlaying, false, 500);
        bad_clip.bytes_per_sample = 5;
        let res = eng.register_clip(bad_clip);
        assert!(matches!(
            res,
            Err(PreloadBudgetError::InvalidClipProfile(_))
        ));
    }
}

#[test]
fn duplicate_and_missing_clip_errors() {
    let mut engine = PreloadBudgetEngine::new(base_config()).ok().take();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        assert!(
            eng.register_clip(make_clip(
                "clip_a",
                1000,
                ClipTier::ActivePlaying,
                false,
                900
            ))
            .is_ok()
        );
        let dup = eng.register_clip(make_clip("clip_a", 1000, ClipTier::HotStandby, false, 100));
        assert!(matches!(dup, Err(PreloadBudgetError::DuplicateClipId(_))));
        let missing = eng.remove_clip("not_exists");
        assert!(matches!(missing, Err(PreloadBudgetError::ClipNotFound(_))));
    }
}

#[test]
fn allocation_prioritizes_pinned_and_active_clips() {
    let mut engine = PreloadBudgetEngine::new(base_config()).ok().take();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        assert!(
            eng.register_clip(make_clip("pin_drum", 2000, ClipTier::HotStandby, true, 100))
                .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "active_vox",
                4000,
                ClipTier::ActivePlaying,
                false,
                950
            ))
            .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "armed_bass",
                6000,
                ClipTier::ArmedNextScene,
                false,
                800
            ))
            .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "cold_fx",
                10_000,
                ClipTier::ColdArchive,
                false,
                50
            ))
            .is_ok()
        );

        let plan = eng.compute_allocation_plan();
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(
                p.entries.get("pin_drum").map(|e| e.mode),
                Some(ClipResidencyMode::RamResident)
            );
            assert_eq!(
                p.entries.get("active_vox").map(|e| e.mode),
                Some(ClipResidencyMode::RamResident)
            );
            assert_eq!(
                p.entries.get("armed_bass").map(|e| e.mode),
                Some(ClipResidencyMode::HybridHeadPlusStream)
            );
            assert_eq!(
                p.entries.get("cold_fx").map(|e| e.mode),
                Some(ClipResidencyMode::DiskStreamOnly)
            );
            assert_eq!(p.over_committed_pinned_bytes, 0);
            assert_ne!(p.plan_fingerprint, 0);
        }
    }
}

#[test]
fn pinned_overcommit_is_reported() {
    let mut cfg = base_config();
    cfg.total_ram_budget_bytes = 512 * 1024;
    cfg.reserved_engine_bytes = 128 * 1024;
    let mut engine = PreloadBudgetEngine::new(cfg).ok().take();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        assert!(
            eng.register_clip(make_clip(
                "huge_pin",
                5000,
                ClipTier::ActivePlaying,
                true,
                1000
            ))
            .is_ok()
        );
        let plan = eng.compute_allocation_plan();
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert!(p.over_committed_pinned_bytes > 0);
            assert_eq!(p.ram_pressure, BudgetPressureLevel::Emergency);
        }
    }
}

#[test]
fn thrash_degradation_preserves_active_and_pinned_clips() {
    let mut engine = PreloadBudgetEngine::new(base_config()).ok().take();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        assert!(
            eng.register_clip(make_clip(
                "active_1",
                1000,
                ClipTier::ActivePlaying,
                false,
                900
            ))
            .is_ok()
        );
        assert!(
            eng.register_clip(make_clip("pin_1", 1000, ClipTier::HotStandby, true, 700))
                .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "standby_1",
                1000,
                ClipTier::HotStandby,
                false,
                400
            ))
            .is_ok()
        );
        assert!(
            eng.register_clip(make_clip("cold_1", 4000, ClipTier::ColdArchive, false, 50))
                .is_ok()
        );

        if let Ok(plan) = eng.compute_allocation_plan() {
            let healthy = ThrashTelemetry {
                page_faults_per_sec: 5,
                disk_read_latency_ms: 8,
                stream_underrun_count: 0,
                active_ram_used_bytes: plan.used_ram_bytes / 2,
                active_disk_bps: 100_000,
            };
            let d_ok = eng.evaluate_thrash_degrade(&plan, &healthy);
            assert_eq!(d_ok.stage, ThrashDegradeStage::Healthy);
            assert_eq!(d_ok.prefetch_scale_permille, 1000);

            let emergency = ThrashTelemetry {
                page_faults_per_sec: 260,
                disk_read_latency_ms: 180,
                stream_underrun_count: 5,
                active_ram_used_bytes: plan.usable_ram_bytes,
                active_disk_bps: plan.usable_disk_bps,
            };
            let d_em = eng.evaluate_thrash_degrade(&plan, &emergency);
            assert_eq!(d_em.stage, ThrashDegradeStage::EmergencyDropNonActive);
            assert!(d_em.preserved_active_clips.contains("active_1"));
            assert!(d_em.preserved_active_clips.contains("pin_1"));
            assert!(d_em.dropped_clips.contains("standby_1"));
            assert!(d_em.dropped_clips.contains("cold_1"));
            assert!(d_em.estimated_ram_freed_bytes > 0);
        }
    }
}

#[test]
fn seamless_switch_plans_cover_ready_prewarm_and_fallback() {
    let mut engine = PreloadBudgetEngine::new(base_config()).ok().take();
    assert!(engine.is_some());
    if let Some(eng) = engine.as_mut() {
        assert!(
            eng.register_clip(make_clip("ram_a", 1000, ClipTier::ActivePlaying, true, 900))
                .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "ram_b",
                1000,
                ClipTier::ArmedNextScene,
                false,
                850
            ))
            .is_ok()
        );
        assert!(
            eng.register_clip(make_clip(
                "stream_c",
                10_000,
                ClipTier::ColdArchive,
                false,
                100
            ))
            .is_ok()
        );

        if let Ok(plan) = eng.compute_allocation_plan() {
            let calm = ThrashTelemetry {
                page_faults_per_sec: 2,
                disk_read_latency_ms: 5,
                stream_underrun_count: 0,
                active_ram_used_bytes: 512 * 1024,
                active_disk_bps: 100_000,
            };

            let ready = eng.plan_seamless_switch(
                &plan,
                &calm,
                &SeamlessSwitchRequest {
                    outgoing_clip_id: Some("ram_a".to_string()),
                    incoming_clip_id: "ram_b".to_string(),
                    time_to_boundary_ms: 100,
                    buffered_head_bytes: 0,
                    estimated_disk_startup_ms: 40,
                    quantized_launch: true,
                },
            );
            assert!(ready.is_ok());
            if let Ok(sw) = ready {
                assert_eq!(sw.readiness, SwitchReadiness::SeamlessReady);
                assert_eq!(sw.action, SwitchTriggerAction::QuantizedSeamless);
                assert!(sw.allow_zero_glitch_switch);
            }

            let prewarm = eng.plan_seamless_switch(
                &plan,
                &calm,
                &SeamlessSwitchRequest {
                    outgoing_clip_id: Some("ram_a".to_string()),
                    incoming_clip_id: "stream_c".to_string(),
                    time_to_boundary_ms: 200,
                    buffered_head_bytes: 0,
                    estimated_disk_startup_ms: 60,
                    quantized_launch: true,
                },
            );
            assert!(prewarm.is_ok());
            if let Ok(sw) = prewarm {
                assert_eq!(sw.readiness, SwitchReadiness::WaitForHeadBuffer);
                assert_eq!(sw.action, SwitchTriggerAction::DeferWithPrewarm);
                assert_eq!(sw.prewarm_deadline_ms, 140);
                assert!(sw.missing_head_bytes > 0);
            }

            let fallback = eng.plan_seamless_switch(
                &plan,
                &calm,
                &SeamlessSwitchRequest {
                    outgoing_clip_id: Some("ram_a".to_string()),
                    incoming_clip_id: "stream_c".to_string(),
                    time_to_boundary_ms: 10,
                    buffered_head_bytes: 0,
                    estimated_disk_startup_ms: 60,
                    quantized_launch: false,
                },
            );
            assert!(fallback.is_ok());
            if let Ok(sw) = fallback {
                assert_eq!(sw.readiness, SwitchReadiness::FallbackCrossfadeStream);
                assert_eq!(sw.action, SwitchTriggerAction::FallbackRamTailCrossfade);
                assert!(!sw.allow_zero_glitch_switch);
            }
        }
    }
}

#[test]
fn fingerprint_is_deterministic_across_insertion_order() {
    let mut e1 = PreloadBudgetEngine::new(base_config()).ok().take();
    let mut e2 = PreloadBudgetEngine::new(base_config()).ok().take();
    assert!(e1.is_some() && e2.is_some());
    if let (Some(a), Some(b)) = (e1.as_mut(), e2.as_mut()) {
        assert!(
            a.register_clip(make_clip("c1", 1000, ClipTier::ActivePlaying, false, 900))
                .is_ok()
        );
        assert!(
            a.register_clip(make_clip("c2", 2000, ClipTier::HotStandby, false, 400))
                .is_ok()
        );

        assert!(
            b.register_clip(make_clip("c2", 2000, ClipTier::HotStandby, false, 400))
                .is_ok()
        );
        assert!(
            b.register_clip(make_clip("c1", 1000, ClipTier::ActivePlaying, false, 900))
                .is_ok()
        );

        let p1 = a.compute_allocation_plan();
        let p2 = b.compute_allocation_plan();
        assert!(p1.is_ok() && p2.is_ok());
        if let (Ok(r1), Ok(r2)) = (p1, p2) {
            assert_eq!(r1.plan_fingerprint, r2.plan_fingerprint);
            assert_eq!(r1.used_ram_bytes, r2.used_ram_bytes);
            assert_eq!(r1.used_disk_bps, r2.used_disk_bps);
        }
    }
}
