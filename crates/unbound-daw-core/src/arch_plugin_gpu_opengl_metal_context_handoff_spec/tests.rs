use super::{
    ColorSpaceKind, ContextIsolationMode, ContextOwner, DeviceLostReason, FramePacingDecision,
    FrameRatePolicy, FrameSubmission, GpuBackendKind, GpuHandoffError, HandoffPhase,
    HostGpuBudgetConfig, PixelFormatKind, PlatformSurfaceHandleKind, PluginGpuHandoffCoordinator,
    PluginGpuRegistration, PluginInstanceId, RecoveryAction, RecoveryPolicy, SurfaceDescriptor,
    SyncFenceToken, ThrottleTier, WindowVisibilityState,
};

fn make_surface(
    handle_kind: PlatformSurfaceHandleKind,
    color_space: ColorSpaceKind,
    pixel_format: PixelFormatKind,
) -> SurfaceDescriptor {
    SurfaceDescriptor {
        width: 1280,
        height: 720,
        scale_factor_milli: 2000,
        handle_kind,
        color_space,
        pixel_format,
    }
}

fn make_registration(
    id: u64,
    backend: GpuBackendKind,
    isolation_mode: ContextIsolationMode,
    handle_kind: PlatformSurfaceHandleKind,
    visibility: WindowVisibilityState,
    priority_weight: u32,
) -> PluginGpuRegistration {
    PluginGpuRegistration {
        plugin_id: PluginInstanceId(id),
        plugin_label: format!("SynthPlugin-{id}"),
        backend,
        isolation_mode,
        surface: make_surface(
            handle_kind,
            ColorSpaceKind::Srgb,
            PixelFormatKind::Bgra8Unorm,
        ),
        recovery_policy: RecoveryPolicy::default(),
        frame_rate_policy: FrameRatePolicy::default(),
        visibility,
        priority_weight,
    }
}

fn build_coordinator() -> PluginGpuHandoffCoordinator {
    match PluginGpuHandoffCoordinator::new(HostGpuBudgetConfig::default(), 64) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化协调器失败：{err}");
            loop {}
        }
    }
}

fn register_and_activate(
    coord: &mut PluginGpuHandoffCoordinator,
    reg: PluginGpuRegistration,
    now_ms: u64,
) -> SyncFenceToken {
    let id = reg.plugin_id;
    let reg_res = coord.register_plugin(reg, now_ms);
    assert!(reg_res.is_ok());
    let prep_res = coord.begin_prepare(id, now_ms + 1);
    assert_eq!(prep_res, Ok(HandoffPhase::Preparing));
    match coord.complete_prepare(id, now_ms + 2) {
        Ok(fence) => fence,
        Err(err) => {
            assert!(false, "激活插件渲染上下文失败：{err}");
            SyncFenceToken::initial(0)
        }
    }
}

#[test]
fn validates_backend_surface_and_color_space_rules() {
    let mut coord = build_coordinator();

    let bad_metal = make_registration(
        1,
        GpuBackendKind::Metal,
        ContextIsolationMode::OutOfProcessSharedSurface,
        PlatformSurfaceHandleKind::Win32Hwnd,
        WindowVisibilityState::Focused,
        10,
    );
    let err = coord.register_plugin(bad_metal, 100);
    assert!(matches!(
        err,
        Err(GpuHandoffError::IncompatibleBackendSurface {
            backend: GpuBackendKind::Metal,
            handle_kind: PlatformSurfaceHandleKind::Win32Hwnd,
        })
    ));

    let mut bad_hdr = make_registration(
        2,
        GpuBackendKind::Vulkan,
        ContextIsolationMode::SharedHostDeviceIsolatedQueue,
        PlatformSurfaceHandleKind::SharedTextureHandle,
        WindowVisibilityState::Focused,
        10,
    );
    bad_hdr.surface.color_space = ColorSpaceKind::Rec2020Pq;
    bad_hdr.surface.pixel_format = PixelFormatKind::Rgba8Unorm;
    assert!(matches!(
        coord.register_plugin(bad_hdr, 100),
        Err(GpuHandoffError::InvalidConfiguration(_))
    ));

    let bad_gl_shared = make_registration(
        3,
        GpuBackendKind::OpenGlCompat,
        ContextIsolationMode::SharedHostDeviceIsolatedQueue,
        PlatformSurfaceHandleKind::LinuxX11Window,
        WindowVisibilityState::Focused,
        10,
    );
    assert!(matches!(
        coord.register_plugin(bad_gl_shared, 100),
        Err(GpuHandoffError::InvalidConfiguration(_))
    ));

    let valid_hdr = PluginGpuRegistration {
        plugin_id: PluginInstanceId(4),
        plugin_label: "MasteringAnalyzer".to_string(),
        backend: GpuBackendKind::Metal,
        isolation_mode: ContextIsolationMode::SharedHostDeviceIsolatedQueue,
        surface: make_surface(
            PlatformSurfaceHandleKind::MacOsCaMetalLayer,
            ColorSpaceKind::DisplayP3,
            PixelFormatKind::Rgba16Float,
        ),
        recovery_policy: RecoveryPolicy::default(),
        frame_rate_policy: FrameRatePolicy::default(),
        visibility: WindowVisibilityState::Focused,
        priority_weight: 20,
    };
    let snap = coord.register_plugin(valid_hdr, 100);
    assert!(snap.is_ok());
    assert_eq!(coord.host_budget_config().host_refresh_hz, 60);
    assert_eq!(GpuBackendKind::OpenGlCore.display_name(), "OpenGL Core");
    assert_eq!(GpuBackendKind::Vulkan.display_name(), "Vulkan");
}

#[test]
fn enforces_opengl_thread_affinity_and_safe_handoff_fence() {
    let mut coord = build_coordinator();
    let id = PluginInstanceId(10);
    let reg = make_registration(
        10,
        GpuBackendKind::OpenGlCore,
        ContextIsolationMode::InProcessDedicatedContext,
        PlatformSurfaceHandleKind::Win32Hwnd,
        WindowVisibilityState::Focused,
        15,
    );
    let initial_fence = register_and_activate(&mut coord, reg, 1_000);
    assert_eq!(
        initial_fence,
        SyncFenceToken {
            epoch: 1,
            sequence: 0
        }
    );

    assert_eq!(coord.acquire_plugin_context(id, 42), Ok(()));
    assert_eq!(
        coord.acquire_plugin_context(id, 99),
        Err(GpuHandoffError::ThreadAffinityViolation {
            plugin_id: id,
            bound_thread_id: 42,
            caller_thread_id: 99,
        })
    );
    assert_eq!(
        coord.request_quiesce_handoff(id, 1_010),
        Err(GpuHandoffError::ContextStillBoundOnThread {
            plugin_id: id,
            bound_thread_id: 42,
        })
    );

    assert_eq!(
        coord.release_plugin_context(id, 99),
        Err(GpuHandoffError::ThreadAffinityViolation {
            plugin_id: id,
            bound_thread_id: 42,
            caller_thread_id: 99,
        })
    );
    assert_eq!(coord.release_plugin_context(id, 42), Ok(()));

    let ticket = match coord.request_quiesce_handoff(id, 1_020) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "静默交接申请失败：{err}");
            return;
        }
    };
    assert!(ticket.requires_thread_release);
    assert_eq!(ticket.epoch, 1);
    assert_eq!(
        ticket.fence_token,
        SyncFenceToken {
            epoch: 1,
            sequence: 1
        }
    );

    let wrong_fence = SyncFenceToken {
        epoch: 1,
        sequence: 99,
    };
    assert_eq!(
        coord.complete_handoff_to_host(id, wrong_fence, 1_025),
        Err(GpuHandoffError::FenceTokenMismatch {
            plugin_id: id,
            required: ticket.fence_token,
            actual: wrong_fence,
        })
    );

    assert_eq!(
        coord.complete_handoff_to_host(id, ticket.fence_token, 1_030),
        Ok(HandoffPhase::HostCompositing)
    );
    if let Ok(snap) = coord.snapshot_plugin(id) {
        assert_eq!(snap.phase, HandoffPhase::HostCompositing);
        assert_eq!(snap.owner, ContextOwner::HostCompositor);
        assert_eq!(snap.active_fence, ticket.fence_token);
    } else {
        assert!(false, "读取插件快照失败");
    }

    assert_eq!(
        coord.resume_plugin_rendering(id, 1_040),
        Ok(ticket.fence_token)
    );
    assert!(!coord.audit_entries().is_empty());
}

#[test]
fn handles_device_lost_backoff_degradation_and_quarantine() {
    let mut coord = build_coordinator();
    let id = PluginInstanceId(20);
    let mut reg = make_registration(
        20,
        GpuBackendKind::Vulkan,
        ContextIsolationMode::OutOfProcessSharedSurface,
        PlatformSurfaceHandleKind::LinuxWaylandSubsurface,
        WindowVisibilityState::Focused,
        10,
    );
    reg.recovery_policy = RecoveryPolicy {
        max_recoveries_in_window: 2,
        sliding_window_ms: 10_000,
        base_backoff_ms: 200,
        max_backoff_ms: 1_000,
        allow_software_fallback: true,
        require_non_blocking_audio_invariant: true,
    };
    let _ = register_and_activate(&mut coord, reg, 1_000);

    let blocked_err = coord.report_device_lost(id, DeviceLostReason::VulkanDeviceLost, true, 1_100);
    assert_eq!(
        blocked_err,
        Err(GpuHandoffError::AudioThreadBlockingForbidden(id))
    );

    let plan1 = match coord.report_device_lost(
        id,
        DeviceLostReason::DisplayReconfiguration,
        false,
        1_100,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "首次丢设备上报失败：{err}");
            return;
        }
    };
    assert_eq!(plan1.action, RecoveryAction::RecreateSurfaceOnly);
    assert_eq!(plan1.backoff_delay_ms, 200);
    assert_eq!(plan1.next_epoch, 2);
    assert!(plan1.audio_dsp_uninterrupted);

    let new_surface = make_surface(
        PlatformSurfaceHandleKind::LinuxWaylandSubsurface,
        ColorSpaceKind::Srgb,
        PixelFormatKind::Bgra8Unorm,
    );
    assert_eq!(
        coord.complete_recovery(id, new_surface.clone(), 1_200),
        Err(GpuHandoffError::BackoffNotElapsed {
            plugin_id: id,
            earliest_retry_ms: 1_300,
            now_ms: 1_200,
        })
    );
    assert_eq!(
        coord.complete_recovery(id, new_surface.clone(), 1_300),
        Ok(SyncFenceToken {
            epoch: 2,
            sequence: 0
        })
    );

    let plan2 =
        match coord.report_device_lost(id, DeviceLostReason::WindowsTdrTimeout, false, 1_500) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "第二次丢设备上报失败：{err}");
                return;
            }
        };
    assert_eq!(plan2.action, RecoveryAction::RecreateContextAndSurface);
    assert_eq!(plan2.backoff_delay_ms, 400);
    assert_eq!(plan2.next_epoch, 3);
    assert_eq!(
        coord.complete_recovery(id, new_surface.clone(), 1_900),
        Ok(SyncFenceToken {
            epoch: 3,
            sequence: 0
        })
    );

    let plan3 = match coord.report_device_lost(
        id,
        DeviceLostReason::MetalCommandBufferHang,
        false,
        2_000,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "第三次丢设备降级失败：{err}");
            return;
        }
    };
    assert_eq!(plan3.action, RecoveryAction::DegradeToSoftwareFallback);
    assert_eq!(plan3.target_backend, GpuBackendKind::SoftwareFallback);
    assert_eq!(
        plan3.target_isolation,
        ContextIsolationMode::SoftwareBlitFallback
    );
    assert_eq!(plan3.backoff_delay_ms, 800);
    assert_eq!(
        coord.complete_recovery(id, new_surface, 2_800),
        Ok(SyncFenceToken {
            epoch: 4,
            sequence: 0
        })
    );

    let plan4 =
        match coord.report_device_lost(id, DeviceLostReason::DriverUpdateOrReset, false, 3_000) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "软件回退故障熔断失败：{err}");
                return;
            }
        };
    assert_eq!(plan4.action, RecoveryAction::QuarantinePluginEditor);
    assert_eq!(plan4.backoff_delay_ms, 0);

    let quarantined = coord.list_plugin_ids_by_phase(HandoffPhase::Quarantined);
    assert!(quarantined.contains(&id));

    let dropped = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 3_100,
            render_duration_us: 100,
            fence_token: SyncFenceToken {
                epoch: 4,
                sequence: 1,
            },
        },
    );
    assert_eq!(dropped, Ok(FramePacingDecision::DropQuarantined));
}

#[test]
fn isolates_frame_rate_throttles_overruns_and_recovers() {
    let mut coord = build_coordinator();
    let id = PluginInstanceId(30);
    let mut reg = make_registration(
        30,
        GpuBackendKind::Metal,
        ContextIsolationMode::OutOfProcessSharedSurface,
        PlatformSurfaceHandleKind::MacOsNsView,
        WindowVisibilityState::Focused,
        10,
    );
    reg.frame_rate_policy = FrameRatePolicy {
        focused_fps_cap: 60,
        unfocused_fps_cap: 30,
        background_meter_fps_cap: 15,
        overrun_strikes_to_throttle: 2,
        clean_frames_to_step_up: 2,
    };
    let fence = register_and_activate(&mut coord, reg, 1_000);

    let d1 = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_010,
            render_duration_us: 2_000,
            fence_token: fence.next_sequence(),
        },
    );
    assert_eq!(
        d1,
        Ok(FramePacingDecision::Accept {
            effective_fps_cap: 60,
            throttle_tier: ThrottleTier::Normal,
            overrun_detected: false,
        })
    );

    let d_fast = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_015,
            render_duration_us: 1_000,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 2,
            },
        },
    );
    assert_eq!(
        d_fast,
        Ok(FramePacingDecision::DropRateLimited {
            next_allowed_ms: 1_026,
            effective_fps_cap: 60,
        })
    );

    let _ = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_030,
            render_duration_us: 25_000,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 3,
            },
        },
    );
    let d_throttle = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_060,
            render_duration_us: 25_000,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 4,
            },
        },
    );
    assert_eq!(
        d_throttle,
        Ok(FramePacingDecision::Accept {
            effective_fps_cap: 30,
            throttle_tier: ThrottleTier::ThrottledHalf,
            overrun_detected: true,
        })
    );

    let _ = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_100,
            render_duration_us: 1_000,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 5,
            },
        },
    );
    let d_recover = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_150,
            render_duration_us: 1_000,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 6,
            },
        },
    );
    assert_eq!(
        d_recover,
        Ok(FramePacingDecision::Accept {
            effective_fps_cap: 60,
            throttle_tier: ThrottleTier::Normal,
            overrun_detected: false,
        })
    );

    assert_eq!(
        coord.update_visibility(id, WindowVisibilityState::VisibleUnfocused, 1_200),
        Ok(30)
    );
    assert_eq!(
        coord.update_visibility(id, WindowVisibilityState::BackgroundMeterOnly, 1_210),
        Ok(15)
    );
    assert_eq!(
        coord.update_visibility(id, WindowVisibilityState::OccludedOrMinimized, 1_220),
        Ok(0)
    );
    let d_suspended = coord.evaluate_frame_submission(
        id,
        FrameSubmission {
            timestamp_ms: 1_300,
            render_duration_us: 500,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 7,
            },
        },
    );
    assert_eq!(d_suspended, Ok(FramePacingDecision::DropSuspended));
}

#[test]
fn rebalances_gpu_budget_and_reports_diagnostics() {
    let mut coord = build_coordinator();
    let p1 = make_registration(
        101,
        GpuBackendKind::Vulkan,
        ContextIsolationMode::OutOfProcessSharedSurface,
        PlatformSurfaceHandleKind::Win32Hwnd,
        WindowVisibilityState::Focused,
        10,
    );
    let p2 = make_registration(
        102,
        GpuBackendKind::OpenGlCore,
        ContextIsolationMode::InProcessDedicatedContext,
        PlatformSurfaceHandleKind::Win32Hwnd,
        WindowVisibilityState::VisibleUnfocused,
        10,
    );
    let p3 = make_registration(
        103,
        GpuBackendKind::SoftwareFallback,
        ContextIsolationMode::SoftwareBlitFallback,
        PlatformSurfaceHandleKind::SharedTextureHandle,
        WindowVisibilityState::BackgroundMeterOnly,
        10,
    );

    let _ = register_and_activate(&mut coord, p1, 100);
    let _ = register_and_activate(&mut coord, p2, 110);
    let _ = register_and_activate(&mut coord, p3, 120);

    let budgets = coord.rebalance_gpu_budgets();
    let b1 = budgets
        .get(&PluginInstanceId(101))
        .copied()
        .map_or(0, |v| v);
    let b2 = budgets
        .get(&PluginInstanceId(102))
        .copied()
        .map_or(0, |v| v);
    let b3 = budgets
        .get(&PluginInstanceId(103))
        .copied()
        .map_or(0, |v| v);
    assert!(b1 > b2);
    assert!(b2 > b3);
    assert_eq!(
        b1 + b2 + b3,
        coord.host_budget_config().available_plugin_pool_us()
    );

    let diag = coord.snapshot_diagnostics();
    assert_eq!(diag.total_plugins, 3);
    assert_eq!(diag.active_rendering_plugins, 3);
    assert_eq!(diag.recovering_plugins, 0);
    assert_eq!(diag.quarantined_plugins, 0);
    assert_eq!(diag.software_fallback_plugins, 1);
    assert_eq!(diag.host_reserved_gpu_us, 5_000);
    assert_eq!(
        diag.total_allocated_plugin_budget_us,
        coord.host_budget_config().available_plugin_pool_us()
    );

    assert_eq!(
        coord.destroy_plugin(PluginInstanceId(102), 500),
        Ok(HandoffPhase::Destroyed)
    );
    let diag_after = coord.snapshot_diagnostics();
    assert_eq!(diag_after.active_rendering_plugins, 2);
}

#[test]
fn covers_error_display_and_edge_guards() {
    let bad_coord = PluginGpuHandoffCoordinator::new(
        HostGpuBudgetConfig {
            host_refresh_hz: 60,
            total_frame_gpu_budget_us: 5_000,
            host_reserved_gpu_us: 5_000,
        },
        16,
    );
    assert!(bad_coord.is_err());

    let mut coord = build_coordinator();
    let missing = PluginInstanceId(999);
    assert!(matches!(
        coord.snapshot_plugin(missing),
        Err(GpuHandoffError::PluginNotFound(PluginInstanceId(999)))
    ));

    let reg = make_registration(
        50,
        GpuBackendKind::OpenGlCompat,
        ContextIsolationMode::InProcessDedicatedContext,
        PlatformSurfaceHandleKind::LinuxX11Window,
        WindowVisibilityState::Focused,
        5,
    );
    let _ = register_and_activate(&mut coord, reg.clone(), 500);
    assert_eq!(
        coord.register_plugin(reg, 510),
        Err(GpuHandoffError::DuplicatePlugin(PluginInstanceId(50)))
    );

    assert_eq!(
        coord.complete_handoff_to_host(
            PluginInstanceId(50),
            SyncFenceToken {
                epoch: 1,
                sequence: 1
            },
            520,
        ),
        Err(GpuHandoffError::NoPendingHandoffTicket(PluginInstanceId(
            50
        )))
    );

    let non_mono = coord.evaluate_frame_submission(
        PluginInstanceId(50),
        FrameSubmission {
            timestamp_ms: 400,
            render_duration_us: 500,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 1,
            },
        },
    );
    assert!(matches!(
        non_mono,
        Err(GpuHandoffError::NonMonotonicTimestamp { .. })
    ));

    let stale_epoch = coord.evaluate_frame_submission(
        PluginInstanceId(50),
        FrameSubmission {
            timestamp_ms: 530,
            render_duration_us: 500,
            fence_token: SyncFenceToken {
                epoch: 9,
                sequence: 1,
            },
        },
    );
    assert!(matches!(
        stale_epoch,
        Err(GpuHandoffError::FenceTokenMismatch { .. })
    ));

    let oom_plan = coord.report_device_lost(
        PluginInstanceId(50),
        DeviceLostReason::OutOfDeviceMemory,
        false,
        540,
    );
    assert!(oom_plan.is_ok());

    let not_renderable = coord.evaluate_frame_submission(
        PluginInstanceId(50),
        FrameSubmission {
            timestamp_ms: 550,
            render_duration_us: 500,
            fence_token: SyncFenceToken {
                epoch: 1,
                sequence: 1,
            },
        },
    );
    assert_eq!(
        not_renderable,
        Ok(FramePacingDecision::DropNotRenderable {
            phase: HandoffPhase::Recovering,
        })
    );

    let display_text = format!(
        "{}",
        GpuHandoffError::InvalidConfiguration("示例错误".to_string())
    );
    assert!(display_text.contains("配置校验失败"));
    assert_eq!(
        ThrottleTier::StaticSnapshot.step_down(),
        ThrottleTier::StaticSnapshot
    );
    assert_eq!(
        ThrottleTier::StaticSnapshot.step_up(),
        ThrottleTier::ThrottledQuarter
    );
    assert_eq!(ThrottleTier::ThrottledQuarter.apply_to_fps(60), 15);
    assert_eq!(ThrottleTier::StaticSnapshot.apply_to_fps(60), 1);
    assert_eq!(GpuBackendKind::OpenGlCompat.display_name(), "OpenGL Compat");
    assert_eq!(GpuBackendKind::Metal.display_name(), "Metal");
    assert_eq!(
        GpuBackendKind::SoftwareFallback.display_name(),
        "软件光栅回退"
    );
}
