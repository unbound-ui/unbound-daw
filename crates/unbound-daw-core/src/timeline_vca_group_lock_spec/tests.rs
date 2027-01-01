use super::*;

fn setup_engine() -> TimelineVcaLockEngine {
    let mut engine = match TimelineVcaLockEngine::new(GroupLockConfig::default()) {
        Ok(e) => e,
        Err(_) => std::process::abort(),
    };
    let _ = engine.add_track(1, -6.0);
    let _ = engine.add_track(2, -12.0);
    let _ = engine.add_track(3, 0.0);
    engine
}

#[test]
fn test_config_validation_chinese_errors() {
    let bad_range = GroupLockConfig {
        min_fader_db: 6.0,
        max_fader_db: -6.0,
        ..GroupLockConfig::default()
    };
    let err = TimelineVcaLockEngine::new(bad_range).err();
    assert!(matches!(err, Some(VcaLockError::InvalidFaderRange { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("推子分贝范围无效"));
    }

    let bad_depth = GroupLockConfig {
        max_vca_depth: 0,
        ..GroupLockConfig::default()
    };
    let err = TimelineVcaLockEngine::new(bad_depth).err();
    assert!(matches!(err, Some(VcaLockError::InvalidVcaDepth { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("嵌套层级无效"));
    }

    let bad_limit = GroupLockConfig {
        max_groups: 0,
        ..GroupLockConfig::default()
    };
    let err = TimelineVcaLockEngine::new(bad_limit).err();
    assert!(matches!(err, Some(VcaLockError::InvalidGroupLimit { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("上限无效"));
    }
}

#[test]
fn test_vca_nested_fader_offset_and_clamping() {
    let mut engine = setup_engine();
    let r1 = engine.add_vca(VcaNode {
        vca_id: 10,
        name: "总控VCA".to_string(),
        fader_db: -3.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: None,
    });
    assert!(r1.is_ok());

    let r2 = engine.add_vca(VcaNode {
        vca_id: 11,
        name: "鼓组VCA".to_string(),
        fader_db: -4.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: Some(10),
    });
    assert!(r2.is_ok());

    let r3 = engine.create_group(TrackGroup {
        group_id: 100,
        name: "鼓组编组".to_string(),
        link_mask: GroupLinkMask::default(),
        members: vec![1, 2],
        vca_id: Some(11),
        enabled: true,
        muted: false,
        soloed: false,
        snap_back_policy: SnapBackPolicy::Immediate,
    });
    assert!(r3.is_ok());

    let eval1 = engine.evaluate_track(1);
    assert!(eval1.is_ok());
    if let Ok(res) = eval1 {
        assert!((res.vca_offset_db - (-7.0)).abs() < 1e-6);
        assert!((res.effective_fader_db - (-13.0)).abs() < 1e-6);
        assert!(!res.clamped);
    }

    let _ = engine.set_vca_fader(10, -90.0);
    let eval2 = engine.evaluate_track(2);
    assert!(eval2.is_ok());
    if let Ok(res) = eval2 {
        assert!((res.effective_fader_db - (-96.0)).abs() < 1e-6);
        assert!(res.clamped);
    }
}

#[test]
fn test_vca_depth_exceeded_and_self_cycle_rejected() {
    let mut cfg = GroupLockConfig::default();
    cfg.max_vca_depth = 2;
    let Ok(mut engine) = TimelineVcaLockEngine::new(cfg) else {
        return;
    };
    let _ = engine.add_vca(VcaNode {
        vca_id: 1,
        name: "一级".to_string(),
        fader_db: 0.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: None,
    });
    let _ = engine.add_vca(VcaNode {
        vca_id: 2,
        name: "二级".to_string(),
        fader_db: 0.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: Some(1),
    });
    let deep = engine.add_vca(VcaNode {
        vca_id: 3,
        name: "三级".to_string(),
        fader_db: 0.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: Some(2),
    });
    assert!(matches!(deep, Err(VcaLockError::VcaDepthExceeded { .. })));

    let self_cycle = engine.add_vca(VcaNode {
        vca_id: 9,
        name: "自环".to_string(),
        fader_db: 0.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: Some(9),
    });
    assert!(matches!(
        self_cycle,
        Err(VcaLockError::VcaCycleDetected { vca_id: 9 })
    ));
}

#[test]
fn test_mute_solo_arbitration_matrix() {
    let mut engine = setup_engine();
    let _ = engine.add_vca(VcaNode {
        vca_id: 20,
        name: "人声VCA".to_string(),
        fader_db: 0.0,
        muted: true,
        soloed: false,
        bypassed: false,
        parent_vca_id: None,
    });
    let _ = engine.create_group(TrackGroup {
        group_id: 200,
        name: "人声组".to_string(),
        link_mask: GroupLinkMask::default(),
        members: vec![1],
        vca_id: Some(20),
        enabled: true,
        muted: false,
        soloed: false,
        snap_back_policy: SnapBackPolicy::Immediate,
    });

    if let Ok(r) = engine.evaluate_track(1) {
        assert_eq!(r.verdict, MuteSoloVerdict::MutedByVca);
        assert!(!r.verdict.is_audible());
    }

    let _ = engine.set_track_mute_solo(3, false, false, true);
    let _ = engine.set_track_mute_solo(2, false, true, false);
    if let Ok(r1) = engine.evaluate_track(1) {
        assert_eq!(r1.verdict, MuteSoloVerdict::MutedByOtherSolo);
    }
    if let Ok(r2) = engine.evaluate_track(2) {
        assert_eq!(r2.verdict, MuteSoloVerdict::Audible);
    }
    if let Ok(r3) = engine.evaluate_track(3) {
        assert_eq!(r3.verdict, MuteSoloVerdict::AudibleViaSoloSafe);
        assert!(r3.verdict.is_audible());
    }

    let _ = engine.set_vca_mute_solo(20, true, true, false);
    if let Ok(r1) = engine.evaluate_track(1) {
        assert_eq!(r1.verdict, MuteSoloVerdict::Audible);
    }
}

#[test]
fn test_detach_trim_and_snap_back_immediate_and_adopt() {
    let mut engine = setup_engine();
    let _ = engine.add_vca(VcaNode {
        vca_id: 30,
        name: "弦乐VCA".to_string(),
        fader_db: -6.0,
        muted: false,
        soloed: false,
        bypassed: false,
        parent_vca_id: None,
    });
    let _ = engine.create_group(TrackGroup {
        group_id: 300,
        name: "弦乐组".to_string(),
        link_mask: GroupLinkMask::default(),
        members: vec![1, 2],
        vca_id: Some(30),
        enabled: true,
        muted: false,
        soloed: false,
        snap_back_policy: SnapBackPolicy::Immediate,
    });

    assert!(engine.apply_local_trim(1, 2.0).is_err());

    assert!(engine.detach_track(1, DetachReason::ManualOverride).is_ok());
    assert!(matches!(
        engine.detach_track(1, DetachReason::PhaseAudit),
        Err(VcaLockError::TrackAlreadyDetached { track_id: 1 })
    ));
    assert!(engine.apply_local_trim(1, 3.0).is_ok());

    if let Ok(r) = engine.evaluate_track(1) {
        assert_eq!(r.lock_mode, LockMode::TemporarilyUnlinked);
        assert!((r.vca_offset_db - 0.0).abs() < 1e-6);
        assert!((r.effective_fader_db - (-3.0)).abs() < 1e-6);
    }

    assert!(engine.snap_back_track(1, SnapBackPolicy::Immediate).is_ok());
    if let Ok(r) = engine.evaluate_track(1) {
        assert_eq!(r.lock_mode, LockMode::Locked);
        assert!((r.local_trim_db - 0.0).abs() < 1e-6);
        assert!((r.effective_fader_db - (-12.0)).abs() < 1e-6);
    }

    assert!(engine.enter_relative_trim(2).is_ok());
    assert!(engine.apply_local_trim(2, 4.0).is_ok());
    assert!(
        engine
            .snap_back_track(2, SnapBackPolicy::AdoptCurrentAsBase)
            .is_ok()
    );
    if let Ok(r) = engine.evaluate_track(2) {
        assert_eq!(r.lock_mode, LockMode::Locked);
        assert!((r.base_fader_db - (-8.0)).abs() < 1e-6);
        assert!((r.local_trim_db - 0.0).abs() < 1e-6);
        assert!((r.effective_fader_db - (-14.0)).abs() < 1e-6);
    }
}

#[test]
fn test_smooth_ramp_and_auto_timeout_snap_back() {
    let cfg = GroupLockConfig {
        max_detach_ticks: 3,
        auto_snap_on_timeout: true,
        ..GroupLockConfig::default()
    };
    let Ok(mut engine) = TimelineVcaLockEngine::new(cfg) else {
        return;
    };
    let _ = engine.add_track(1, 0.0);
    let _ = engine.add_track(2, 0.0);

    let _ = engine.detach_track(1, DetachReason::AutomationTrim);
    let _ = engine.apply_local_trim(1, -4.0);
    assert!(
        engine
            .snap_back_track(1, SnapBackPolicy::SmoothRamp { steps: 4 })
            .is_ok()
    );
    if let Some(t) = engine.track(1) {
        assert_eq!(t.lock_mode, LockMode::RampingBack);
    }

    engine.advance_tick(2);
    if let Some(t) = engine.track(1) {
        assert!((t.local_trim_db - (-2.0)).abs() < 1e-6);
        assert_eq!(t.lock_mode, LockMode::RampingBack);
    }

    let _ = engine.detach_track(2, DetachReason::SoloInspection);
    let _ = engine.apply_local_trim(2, 5.0);
    engine.advance_tick(2);
    if let Some(t) = engine.track(1) {
        assert!((t.local_trim_db - 0.0).abs() < 1e-6);
        assert_eq!(t.lock_mode, LockMode::Locked);
    }
    if let Some(t) = engine.track(2) {
        assert_eq!(t.lock_mode, LockMode::TemporarilyUnlinked);
    }

    engine.advance_tick(1);
    if let Some(t) = engine.track(2) {
        assert_eq!(t.lock_mode, LockMode::Locked);
        assert!((t.local_trim_db - 0.0).abs() < 1e-6);
    }
}

#[test]
fn test_relink_group_and_deterministic_digest() {
    let mut engine = setup_engine();
    let _ = engine.create_group(TrackGroup {
        group_id: 400,
        name: "合成器组".to_string(),
        link_mask: GroupLinkMask::default(),
        members: vec![1, 2, 3],
        vca_id: None,
        enabled: true,
        muted: false,
        soloed: false,
        snap_back_policy: SnapBackPolicy::Immediate,
    });
    let _ = engine.detach_track(1, DetachReason::ManualOverride);
    let _ = engine.apply_local_trim(1, 2.0);
    let _ = engine.enter_relative_trim(2);
    let _ = engine.apply_local_trim(2, -1.0);

    let d1 = engine.state_digest();
    let d2 = engine.state_digest();
    assert_eq!(d1, d2);

    let relinked = engine.relink_group(400, SnapBackPolicy::Immediate);
    assert!(matches!(relinked, Ok(2)));
    let d3 = engine.state_digest();
    assert_ne!(d1, d3);
}
