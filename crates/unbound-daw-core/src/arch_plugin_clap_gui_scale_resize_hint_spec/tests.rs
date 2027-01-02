use super::*;

fn default_hints() -> ClapGuiHints {
    ClapGuiHints {
        can_resize: true,
        preserve_aspect_ratio: true,
        aspect_ratio: Some(AspectRatio {
            width: 16,
            height: 9,
        }),
        min_size: ClapGuiSize {
            width: 320,
            height: 180,
        },
        max_size: ClapGuiSize {
            width: 1920,
            height: 1080,
        },
        preferred_size: ClapGuiSize {
            width: 640,
            height: 360,
        },
        snap_step: 8,
    }
}

#[test]
fn test_aspect_ratio_reduction_and_validation() {
    let ratio = AspectRatio::new(1920, 1080);
    assert_eq!(
        ratio,
        Ok(AspectRatio {
            width: 16,
            height: 9
        })
    );
    let err = AspectRatio::new(0, 9);
    assert!(matches!(err, Err(ClapGuiError::InvalidAspectRatio { .. })));
}

#[test]
fn test_adjust_size_locks_aspect_ratio_and_clamps() {
    let hints = default_hints();
    let adjusted = hints.adjust_size(ClapGuiSize {
        width: 1000,
        height: 400,
    });
    assert!(adjusted.is_ok());
    if let Ok(size) = adjusted {
        assert!(size.width >= 320 && size.width <= 1920);
        assert!(size.height >= 180 && size.height <= 1080);
        let ratio = f64::from(size.width) / f64::from(size.height);
        assert!((ratio - (16.0 / 9.0)).abs() < 0.05);
    }

    let clamped = hints.adjust_size(ClapGuiSize {
        width: 100,
        height: 60,
    });
    assert_eq!(
        clamped,
        Ok(ClapGuiSize {
            width: 320,
            height: 180
        })
    );
}

#[test]
fn test_scale_negotiation_discrete_and_fallback() {
    let mut tiers = BTreeSet::new();
    tiers.insert(1000);
    tiers.insert(1500);
    tiers.insert(2000);

    let policy = ScalePolicy {
        min_scale: 1.0,
        max_scale: 3.0,
        discrete_tiers_milli: tiers,
        allow_fractional: false,
        plugin_supports_set_scale: true,
    };

    let res = negotiate_scale(ClapGuiApi::Win32, 1.4, &policy, true);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!((r.effective_scale - 1.5).abs() < 1e-6);
        assert!(r.snapped_to_tier);
        assert!(!r.used_fallback_unity);
        assert!(r.called_plugin_set_scale);
    }

    let fallback = negotiate_scale(ClapGuiApi::X11, 2.0, &policy, false);
    assert!(fallback.is_ok());
    if let Ok(r) = fallback {
        assert!((r.effective_scale - 1.0).abs() < 1e-6);
        assert!(r.used_fallback_unity);
    }

    let cocoa = negotiate_scale(ClapGuiApi::Cocoa, 2.0, &policy, false);
    assert!(cocoa.is_ok());
    if let Ok(r) = cocoa {
        assert!(!r.called_plugin_set_scale);
        assert!(!r.used_fallback_unity);
    }
}

#[test]
fn test_invalid_scale_returns_chinese_error() {
    let policy = ScalePolicy::default();
    let res = negotiate_scale(ClapGuiApi::Win32, f64::NAN, &policy, true);
    assert!(res.is_err());
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("缩放因子"));
    }
}

#[test]
fn test_deferred_resize_and_flush_on_show() {
    let session_res = ClapGuiSession::new(
        ClapGuiApi::Win32,
        default_hints(),
        ScalePolicy::default(),
        ScalePreserveMode::PreserveLogicalSize,
    );
    assert!(session_res.is_ok());
    let Ok(mut session) = session_res else {
        return;
    };

    assert!(session.create().is_ok());
    let deferred = session.request_resize(
        ClapGuiSize {
            width: 800,
            height: 450,
        },
        BounceReason::UserDrag,
    );
    assert!(deferred.is_ok());
    if let Ok(rec) = deferred {
        assert_eq!(rec.outcome, BounceOutcome::DeferredUntilVisible);
    }

    let flushed = session.show();
    assert!(flushed.is_ok());
    if let Ok(Some(rec)) = flushed {
        assert_eq!(rec.outcome, BounceOutcome::Accepted);
        assert_eq!(
            rec.applied,
            ClapGuiSize {
                width: 800,
                height: 450
            }
        );
    }
}

#[test]
fn test_bounce_loop_detection() {
    let session_res = ClapGuiSession::new(
        ClapGuiApi::Wayland,
        default_hints(),
        ScalePolicy::default(),
        ScalePreserveMode::PreserveLogicalSize,
    );
    assert!(session_res.is_ok());
    let Ok(mut session) = session_res else {
        return;
    };
    session.set_max_bounce_depth(2);
    assert!(session.create().is_ok());
    assert!(session.show().is_ok());

    let bad_req = ClapGuiSize {
        width: 500,
        height: 400,
    };
    assert!(session.trigger_bounce_step(bad_req).is_ok());
    assert!(session.trigger_bounce_step(bad_req).is_ok());
    let loop_err = session.trigger_bounce_step(bad_req);
    assert!(matches!(
        loop_err,
        Err(ClapGuiError::BounceLoopDetected { depth: 3, limit: 2 })
    ));
}

#[test]
fn test_monitor_switch_updates_physical_size_and_audit() {
    let session_res = ClapGuiSession::new(
        ClapGuiApi::Win32,
        default_hints(),
        ScalePolicy::default(),
        ScalePreserveMode::PreserveLogicalSize,
    );
    assert!(session_res.is_ok());
    let Ok(mut session) = session_res else {
        return;
    };
    assert!(
        session
            .register_monitor(MonitorProfile {
                monitor_id: String::from("hidpi-4k"),
                scale_factor: 2.0,
                work_area: ClapGuiSize {
                    width: 1920,
                    height: 1080,
                },
            })
            .is_ok()
    );
    assert!(session.create().is_ok());
    assert!(session.show().is_ok());

    let switched = session.switch_monitor("hidpi-4k", true);
    assert!(switched.is_ok());
    let report = session.audit_report();
    assert_eq!(report.current_scale_milli, 2000);
    assert_eq!(
        report.current_logical_size,
        ClapGuiSize {
            width: 640,
            height: 360
        }
    );
    assert_eq!(
        report.current_physical_size,
        ClapGuiSize {
            width: 1280,
            height: 720
        }
    );
    assert!(report.fingerprint_fnv1a64 != 0);
}
