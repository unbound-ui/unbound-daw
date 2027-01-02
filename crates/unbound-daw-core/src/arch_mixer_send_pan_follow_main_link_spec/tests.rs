use super::{
    MainChannelPanState, MixerSendPanLinkController, PanLaw, SendChannelFormat, SendPanDriftStatus,
    SendPanLinkError, SendPanLinkMode, SendPanSlot, StereoPanTopology,
};
use core::f64::consts::FRAC_1_SQRT_2;
use std::collections::BTreeSet;

fn approx(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn pan_laws_center_and_extremes_are_exact() -> Result<(), SendPanLinkError> {
    let m3 = PanLaw::Minus3Db.compute_gains(0.0)?;
    assert!(approx(m3.left, FRAC_1_SQRT_2, 1e-6));
    assert!(approx(m3.right, FRAC_1_SQRT_2, 1e-6));
    assert!(approx(m3.power_sum(), 1.0, 1e-6));

    let m45 = PanLaw::Minus4Point5Db.compute_gains(0.0)?;
    assert!(approx(m45.left, 0.594_603_557_5, 1e-6));
    assert!(approx(m45.right, 0.594_603_557_5, 1e-6));

    let m6 = PanLaw::Minus6Db.compute_gains(0.0)?;
    assert!(approx(m6.left, 0.5, 1e-6));
    assert!(approx(m6.right, 0.5, 1e-6));
    assert!(approx(m6.voltage_sum(), 1.0, 1e-6));

    let lin = PanLaw::Linear.compute_gains(0.0)?;
    assert!(approx(lin.left, 1.0, 1e-6));
    assert!(approx(lin.right, 1.0, 1e-6));

    let hard_left = PanLaw::Minus3Db.compute_gains(-1.0)?;
    assert!(approx(hard_left.left, 1.0, 1e-6));
    assert!(approx(hard_left.right, 0.0, 1e-6));

    let hard_right = PanLaw::Minus6Db.compute_gains(1.0)?;
    assert!(approx(hard_right.left, 0.0, 1e-6));
    assert!(approx(hard_right.right, 1.0, 1e-6));

    assert_eq!(PanLaw::Minus3Db.center_attenuation_db(), -3.0);
    assert_eq!(PanLaw::Minus4Point5Db.center_attenuation_db(), -4.5);
    assert_eq!(PanLaw::Minus6Db.center_attenuation_db(), -6.0);
    assert_eq!(PanLaw::Linear.center_attenuation_db(), 0.0);
    Ok(())
}

#[test]
fn follow_main_and_inverted_mirror_propagate_updates() -> Result<(), SendPanLinkError> {
    let main = MainChannelPanState::with_balance(0.4, PanLaw::Minus3Db)?;
    let mut ctrl = MixerSendPanLinkController::new(main);

    let follow = SendPanSlot::new(
        1,
        "混响发送",
        SendChannelFormat::Stereo,
        SendPanLinkMode::FollowMain,
        1.0,
        &main,
    )?;
    let mirror = SendPanSlot::new(
        2,
        "延时镜像",
        SendChannelFormat::Stereo,
        SendPanLinkMode::InvertedMirror,
        0.8,
        &main,
    )?;
    let mono_follow = SendPanSlot::new(
        3,
        "单声道并轨",
        SendChannelFormat::Mono,
        SendPanLinkMode::FollowMain,
        1.0,
        &main,
    )?;

    ctrl.register_slot(follow)?;
    ctrl.register_slot(mirror)?;
    ctrl.register_slot(mono_follow)?;

    assert!(approx(
        ctrl.slot(1)?.effective_topology.resolve_effective_pan()?,
        0.4,
        1e-9
    ));
    assert!(approx(
        ctrl.slot(2)?.effective_topology.resolve_effective_pan()?,
        -0.4,
        1e-9
    ));

    let next_main = MainChannelPanState::with_balance(-0.6, PanLaw::Minus6Db)?;
    let report = ctrl.update_main_state(next_main)?;
    assert_eq!(report.total_slots, 3);
    assert_eq!(report.updated_slot_ids.len(), 3);
    assert!(report.skipped_override_slot_ids.is_empty());

    assert!(approx(
        ctrl.slot(1)?.effective_topology.resolve_effective_pan()?,
        -0.6,
        1e-9
    ));
    assert!(approx(
        ctrl.slot(2)?.effective_topology.resolve_effective_pan()?,
        0.6,
        1e-9
    ));
    assert_eq!(ctrl.slot(1)?.effective_pan_law, PanLaw::Minus6Db);
    assert_eq!(ctrl.slot(2)?.effective_pan_law, PanLaw::Minus6Db);
    assert_eq!(ctrl.slot(3)?.effective_pan_law, PanLaw::Minus6Db);

    let (ml, mr) = ctrl.slot(3)?.render_frame(1.0, 1.0)?;
    assert!(ml > mr);
    Ok(())
}

#[test]
fn independent_override_blocks_propagation_and_falls_back_cleanly() -> Result<(), SendPanLinkError>
{
    let main = MainChannelPanState::with_balance(-0.2, PanLaw::Minus3Db)?;
    let mut ctrl = MixerSendPanLinkController::new(main);

    let slot = SendPanSlot::new(
        10,
        "大厅发送",
        SendChannelFormat::Stereo,
        SendPanLinkMode::InvertedMirror,
        1.0,
        &main,
    )?;
    ctrl.register_slot(slot)?;

    ctrl.override_slot(
        10,
        StereoPanTopology::Balance { balance: 0.75 },
        Some(PanLaw::Minus4Point5Db),
    )?;
    assert_eq!(ctrl.slot(10)?.mode, SendPanLinkMode::Independent);
    assert!(ctrl.slot(10)?.override_state.active);
    assert_eq!(ctrl.slot(10)?.effective_pan_law, PanLaw::Minus4Point5Db);

    let report = ctrl.propagate_pan_law(PanLaw::Linear)?;
    assert!(report.skipped_override_slot_ids.contains(&10));
    assert_eq!(ctrl.slot(10)?.effective_pan_law, PanLaw::Minus4Point5Db);
    assert!(approx(
        ctrl.slot(10)?.effective_topology.resolve_effective_pan()?,
        0.75,
        1e-9
    ));

    ctrl.fallback_slot(10)?;
    assert_eq!(ctrl.slot(10)?.mode, SendPanLinkMode::InvertedMirror);
    assert!(!ctrl.slot(10)?.override_state.active);
    assert_eq!(ctrl.slot(10)?.effective_pan_law, PanLaw::Linear);
    assert!(approx(
        ctrl.slot(10)?.effective_topology.resolve_effective_pan()?,
        0.2,
        1e-9
    ));

    let err = ctrl.fallback_slot(10);
    assert_eq!(
        err,
        Err(SendPanLinkError::FallbackWithoutOverride { slot_id: 10 })
    );
    Ok(())
}

#[test]
fn dual_pan_and_balance_equal_power_folding() -> Result<(), SendPanLinkError> {
    let dual = StereoPanTopology::DualPan {
        left_pan: -1.0,
        right_pan: 1.0,
    };
    let identity = dual.compute_stereo_matrix(PanLaw::Minus3Db)?;
    let (ol, or) = identity.apply_stereo_frame(0.7, -0.3);
    assert!(approx(ol, 0.7, 1e-6));
    assert!(approx(or, -0.3, 1e-6));

    let swapped = StereoPanTopology::DualPan {
        left_pan: 1.0,
        right_pan: -1.0,
    };
    let swap_mat = swapped.compute_stereo_matrix(PanLaw::Minus3Db)?;
    let (sl, sr) = swap_mat.apply_stereo_frame(0.7, -0.3);
    assert!(approx(sl, -0.3, 1e-6));
    assert!(approx(sr, 0.7, 1e-6));

    let asym = StereoPanTopology::DualPan {
        left_pan: -0.8,
        right_pan: 0.2,
    };
    let asym_inv = asym.inverted()?;
    assert!(approx(asym.resolve_effective_pan()?, -0.3, 1e-9));
    assert!(approx(asym_inv.resolve_effective_pan()?, 0.3, 1e-9));

    let bal_ep = StereoPanTopology::Balance { balance: 0.0 }.compute_equal_power_send_matrix()?;
    assert!(approx(bal_ep.l_to_l, 1.0, 1e-6));
    assert!(approx(bal_ep.r_to_r, 1.0, 1e-6));
    assert!(approx(bal_ep.total_power_factor(), 1.0, 1e-6));

    let mono_fold = bal_ep.equal_power_mono_fold(1.0, 1.0);
    assert!(approx(mono_fold, 2.0 * FRAC_1_SQRT_2, 1e-6));
    Ok(())
}

#[test]
fn batch_sync_audit_snapshot_and_diff() -> Result<(), SendPanLinkError> {
    let main = MainChannelPanState::with_balance(0.0, PanLaw::Minus3Db)?;
    let mut ctrl = MixerSendPanLinkController::new(main);

    for slot_id in 1..=3u32 {
        let mode = if slot_id == 2 {
            SendPanLinkMode::InvertedMirror
        } else {
            SendPanLinkMode::FollowMain
        };
        let slot = SendPanSlot::new(
            slot_id,
            format!("发送槽-{slot_id}"),
            SendChannelFormat::Stereo,
            mode,
            1.0,
            &main,
        )?;
        ctrl.register_slot(slot)?;
    }

    ctrl.slot_mut(3)?.effective_topology = StereoPanTopology::Balance { balance: 0.5 };
    let drifted_snap = ctrl.capture_audit_snapshot(0.01)?;
    assert_eq!(drifted_snap.drifted_count, 1);
    assert_eq!(drifted_snap.drifted_slot_ids(), BTreeSet::from([3]));
    assert!(!drifted_snap.all_clean());
    assert_eq!(drifted_snap.entry(3)?.status, SendPanDriftStatus::Drifted);

    let batch_ids = BTreeSet::from([1, 3]);
    let batch_report = ctrl.sync_batch(&batch_ids)?;
    assert_eq!(batch_report.total_slots, 2);
    assert_eq!(batch_report.updated_slot_ids, BTreeSet::from([3]));

    let clean_snap = ctrl.capture_audit_snapshot(0.01)?;
    assert!(clean_snap.all_clean());
    assert_eq!(clean_snap.synced_count, 2);
    assert_eq!(clean_snap.mirrored_count, 1);

    let diffs = MixerSendPanLinkController::diff_snapshots(&drifted_snap, &clean_snap)?;
    assert!(approx(diffs[&3], -0.5, 1e-9));
    assert!(approx(diffs[&1], 0.0, 1e-9));
    Ok(())
}

#[test]
fn chinese_error_messages_and_validation() {
    let cases = [
        SendPanLinkError::InvalidPanValue { value: 1.5 },
        SendPanLinkError::InvalidDualPanRange {
            left: -1.2,
            right: 0.0,
        },
        SendPanLinkError::InvalidSendLevel { value: -0.5 },
        SendPanLinkError::InvalidOffsetValue { value: 3.0 },
        SendPanLinkError::InvalidTolerance { value: -0.1 },
        SendPanLinkError::EmptySlotLabel,
        SendPanLinkError::EmptyBatch,
        SendPanLinkError::SlotNotFound { slot_id: 99 },
        SendPanLinkError::DuplicateSlotId { slot_id: 7 },
        SendPanLinkError::FallbackWithoutOverride { slot_id: 4 },
        SendPanLinkError::SnapshotSlotMissing { slot_id: 8 },
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(PanLaw::Minus3Db.compute_gains(f64::NAN).is_err());
    assert!(MainChannelPanState::with_balance(2.0, PanLaw::Linear).is_err());
}
