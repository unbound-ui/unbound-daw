use super::*;

fn make_spec_with_three_levels() -> SubprojectProxySyncSpec {
    let mut spec = SubprojectProxySyncSpec::new();
    let r = spec.register_subproject(
        SubprojectId(1),
        String::from("主混音工程"),
        SampleRateHz(48_000),
        19_200,
        960_000,
        0x1111,
    );
    assert!(r.is_ok());
    let r = spec.register_subproject(
        SubprojectId(2),
        String::from("人声总线子工程"),
        SampleRateHz(48_000),
        9_600,
        480_000,
        0x2222,
    );
    assert!(r.is_ok());
    let r = spec.register_subproject(
        SubprojectId(3),
        String::from("主唱和声片段子工程"),
        SampleRateHz(48_000),
        4_800,
        240_000,
        0x3333,
    );
    assert!(r.is_ok());
    assert!(
        spec.link_child_subproject(SubprojectId(1), SubprojectId(2))
            .is_ok()
    );
    assert!(
        spec.link_child_subproject(SubprojectId(2), SubprojectId(3))
            .is_ok()
    );
    assert!(
        spec.attach_proxy_instance(
            ProxyInstanceId(10),
            SubprojectId(1),
            ParentTrackId(100),
            TickPosition(0),
            FramePosition(0),
            ProxyQualityProfile::BalancedPreview,
            TimestampSyncMode::StrictSampleLocked,
        )
        .is_ok()
    );
    assert!(
        spec.attach_proxy_instance(
            ProxyInstanceId(20),
            SubprojectId(2),
            ParentTrackId(200),
            TickPosition(480),
            FramePosition(24_000),
            ProxyQualityProfile::BalancedPreview,
            TimestampSyncMode::StrictSampleLocked,
        )
        .is_ok()
    );
    assert!(
        spec.attach_proxy_instance(
            ProxyInstanceId(30),
            SubprojectId(3),
            ParentTrackId(300),
            TickPosition(960),
            FramePosition(48_000),
            ProxyQualityProfile::DraftLowLatency,
            TimestampSyncMode::BeatTickAligned,
        )
        .is_ok()
    );
    spec
}

#[test]
fn cycle_detection_rejects_self_and_ancestor_loop() {
    let mut spec = make_spec_with_three_levels();
    assert_eq!(
        spec.link_child_subproject(SubprojectId(1), SubprojectId(1)),
        Err(SubprojectProxySyncError::CycleDetected {
            from: SubprojectId(1),
            to: SubprojectId(1),
        })
    );
    assert_eq!(
        spec.link_child_subproject(SubprojectId(3), SubprojectId(1)),
        Err(SubprojectProxySyncError::CycleDetected {
            from: SubprojectId(3),
            to: SubprojectId(1),
        })
    );
}

#[test]
fn nesting_depth_limit_is_enforced() {
    let mut spec = SubprojectProxySyncSpec::new();
    let max_depth = SubprojectProxySyncSpec::max_nesting_depth();
    for idx in 1..=(max_depth + 2) {
        let id = SubprojectId(idx as u64);
        assert!(
            spec.register_subproject(
                id,
                format!("层级子工程{}", idx),
                SampleRateHz(48_000),
                1_920,
                96_000,
                idx as u64,
            )
            .is_ok()
        );
    }
    for idx in 1..=max_depth {
        assert!(
            spec.link_child_subproject(SubprojectId(idx as u64), SubprojectId((idx + 1) as u64))
                .is_ok()
        );
    }
    let err = spec.link_child_subproject(
        SubprojectId((max_depth + 1) as u64),
        SubprojectId((max_depth + 2) as u64),
    );
    assert_eq!(
        err,
        Err(SubprojectProxySyncError::NestingDepthExceeded {
            max_depth,
            actual_depth: max_depth + 1,
        })
    );
}

#[test]
fn dirty_flag_propagates_upward_and_skips_locked_proxy() {
    let mut spec = make_spec_with_three_levels();
    assert!(spec.set_proxy_locked(ProxyInstanceId(20), true).is_ok());

    let report = spec.commit_subproject_revision(
        SubprojectId(3),
        ContentRevision(2),
        0x9999,
        DirtyReason::SourceClipEdited,
    );
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(report.max_depth_reached, 2);
    assert!(report.affected_subprojects.contains(&SubprojectId(1)));
    assert!(report.affected_subprojects.contains(&SubprojectId(2)));
    assert!(report.affected_subprojects.contains(&SubprojectId(3)));
    assert!(report.dirty_proxies.contains(&ProxyInstanceId(30)));
    assert!(report.dirty_proxies.contains(&ProxyInstanceId(10)));
    assert!(report.skipped_locked_proxies.contains(&ProxyInstanceId(20)));
    assert!(!report.dirty_proxies.contains(&ProxyInstanceId(20)));

    let leaf = spec.proxy_instance(ProxyInstanceId(30));
    assert!(leaf.is_some());
    if let Some(p) = leaf {
        assert_eq!(p.render_state, ProxyRenderState::Dirty);
        assert!(p.dirty_reasons.contains(&DirtyReason::SourceClipEdited));
    }

    let root = spec.proxy_instance(ProxyInstanceId(10));
    assert!(root.is_some());
    if let Some(p) = root {
        assert_eq!(p.render_state, ProxyRenderState::Dirty);
        assert!(
            p.dirty_reasons
                .contains(&DirtyReason::ChildSubprojectUpdated)
        );
    }
}

#[test]
fn stale_render_completion_stays_dirty_when_revision_advances() {
    let mut spec = make_spec_with_three_levels();
    assert!(
        spec.commit_subproject_revision(
            SubprojectId(3),
            ContentRevision(2),
            0xAAAA,
            DirtyReason::AutomationChanged,
        )
        .is_ok()
    );

    let job_id = match spec.enqueue_render_job(ProxyInstanceId(30)) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "入队失败：{}", e);
            return;
        }
    };
    assert!(spec.start_render_job(job_id).is_ok());
    assert!(spec.update_render_progress(job_id, 500).is_ok());

    assert!(
        spec.commit_subproject_revision(
            SubprojectId(3),
            ContentRevision(3),
            0xBBBB,
            DirtyReason::SourceClipEdited,
        )
        .is_ok()
    );

    let final_state = spec.complete_render_job(job_id, 240_500);
    assert_eq!(final_state, Ok(ProxyRenderState::Dirty));

    let job_id_2 = match spec.enqueue_render_job(ProxyInstanceId(30)) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "二次入队失败：{}", e);
            return;
        }
    };
    assert!(spec.start_render_job(job_id_2).is_ok());
    assert_eq!(
        spec.complete_render_job(job_id_2, 240_500),
        Ok(ProxyRenderState::Ready)
    );
}

#[test]
fn timestamp_sync_health_and_relink_corrects_drift_and_rate_mismatch() {
    let mut spec = make_spec_with_three_levels();

    let ok_check = spec.evaluate_sync_health(ProxyInstanceId(20), 24_001, 480);
    assert!(ok_check.is_ok());
    if let Ok(check) = ok_check {
        assert!(check.within_tolerance);
        assert_eq!(check.health, SyncHealthStatus::Synchronized);
    }

    let drifted_check = spec.evaluate_sync_health(ProxyInstanceId(20), 24_512, 492);
    assert!(drifted_check.is_ok());
    if let Ok(check) = drifted_check {
        assert!(!check.within_tolerance);
        assert_eq!(check.health, SyncHealthStatus::Drifted);
        assert_eq!(check.frame_drift, -512);
    }

    let receipt = spec.relink_and_resync_proxy(ProxyInstanceId(20), 24_512, 492);
    assert!(receipt.is_ok());
    if let Ok(r) = receipt {
        assert_eq!(r.outcome, RelinkOutcome::OffsetCorrected);
        assert_eq!(r.new_frame_offset, 512);
        assert_eq!(r.new_tick_offset, 12);
        assert!(!r.requires_rerender);
    }

    assert!(
        spec.change_subproject_sample_rate(SubprojectId(2), SampleRateHz(96_000))
            .is_ok()
    );
    let resample_receipt = spec.relink_and_resync_proxy(ProxyInstanceId(20), 24_512, 492);
    assert!(resample_receipt.is_ok());
    if let Ok(r) = resample_receipt {
        assert_eq!(r.outcome, RelinkOutcome::ResampledAndMarkedDirty);
        assert!(r.requires_rerender);
    }
}

#[test]
fn topological_render_order_places_leaves_before_parents() {
    let spec = make_spec_with_three_levels();
    let order = match spec.topological_render_order() {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "拓扑排序失败：{}", e);
            return;
        }
    };
    let pos_1 = order.iter().position(|id| *id == SubprojectId(1));
    let pos_2 = order.iter().position(|id| *id == SubprojectId(2));
    let pos_3 = order.iter().position(|id| *id == SubprojectId(3));
    assert!(pos_3 < pos_2 && pos_2 < pos_1);
}

#[test]
fn missing_source_blocks_relink_and_error_messages_are_chinese() {
    let mut spec = make_spec_with_three_levels();
    assert_eq!(spec.set_source_availability(SubprojectId(3), false), Ok(1));
    let receipt = spec.relink_and_resync_proxy(ProxyInstanceId(30), 48_000, 960);
    assert!(receipt.is_ok());
    if let Ok(r) = receipt {
        assert_eq!(r.outcome, RelinkOutcome::FailedMissingSource);
    }
    let summary = spec.summarize();
    assert_eq!(summary.disconnected_proxies, 1);

    let err_msg = SubprojectProxySyncError::CycleDetected {
        from: SubprojectId(3),
        to: SubprojectId(1),
    }
    .to_string();
    assert!(err_msg.contains("循环引用"));
}

#[test]
fn version_regression_and_failed_render_job_are_handled() {
    let mut spec = make_spec_with_three_levels();
    assert!(
        spec.commit_subproject_revision(
            SubprojectId(2),
            ContentRevision(5),
            0x5555,
            DirtyReason::ManualInvalidation,
        )
        .is_ok()
    );
    let reg = spec.commit_subproject_revision(
        SubprojectId(2),
        ContentRevision(4),
        0x4444,
        DirtyReason::SourceClipEdited,
    );
    assert_eq!(
        reg,
        Err(SubprojectProxySyncError::VersionRegression {
            subproject_id: SubprojectId(2),
            current: 5,
            incoming: 4,
        })
    );

    let job_id = match spec.enqueue_render_job(ProxyInstanceId(20)) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "入队失败：{}", e);
            return;
        }
    };
    assert!(spec.start_render_job(job_id).is_ok());
    assert!(
        spec.fail_render_job(job_id, String::from("磁盘空间不足"))
            .is_ok()
    );
    if let Some(inst) = spec.proxy_instance(ProxyInstanceId(20)) {
        assert_eq!(inst.render_state, ProxyRenderState::Failed);
        assert_eq!(inst.last_sync_health, SyncHealthStatus::ConflictPending);
    }
}
