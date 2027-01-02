use std::collections::{BTreeMap, BTreeSet};

use super::{
    AutomationBlockSlicer, AutomationEvent, AutomationInterpolation, AutomationPipelineEngine,
    AutomationSpecError, BlockSlice, BufferSlotState, CommitOrigin, CrossBlockRampState,
    DecibelMappingConfig, DoubleBufferCommitContract, LockFreeSnapshotQueue,
    ParameterAutomationRegistry, ParameterCurve, ParameterDescriptor, ParameterId,
    ParameterSmootherState, ParameterSnapshot, QueueOverflowPolicy, SmoothingAlgorithm,
    SmoothingPolicy, SnapshotVersion, SteppedEnumConfig, audit_zipper_noise,
    compute_smoothing_coefficients, compute_snapshot_checksum, db_to_linear_gain,
    linear_gain_to_db,
};

fn build_sample_registry() -> Result<ParameterAutomationRegistry, AutomationSpecError> {
    let mut registry = ParameterAutomationRegistry::new();

    registry.register(ParameterDescriptor {
        id: ParameterId::new(1)?,
        name: String::from("主输出增益"),
        curve: ParameterCurve::Decibel(DecibelMappingConfig::new(-96.0, 12.0, 0.75, true)?),
        default_normalized: 0.75,
        smoothing_policy: SmoothingPolicy::new(
            SmoothingAlgorithm::OnePoleExponential,
            12.0,
            Some(0.01),
        )?,
        automatable: true,
    })?;

    registry.register(ParameterDescriptor {
        id: ParameterId::new(2)?,
        name: String::from("低通截止频率"),
        curve: ParameterCurve::Logarithmic {
            min: 20.0,
            max: 20_000.0,
        },
        default_normalized: 0.5,
        smoothing_policy: SmoothingPolicy::new(
            SmoothingAlgorithm::CriticallyDampedSecondOrder,
            15.0,
            Some(0.008),
        )?,
        automatable: true,
    })?;

    registry.register(ParameterDescriptor {
        id: ParameterId::new(3)?,
        name: String::from("干湿混合比例"),
        curve: ParameterCurve::Linear {
            min: 0.0,
            max: 100.0,
        },
        default_normalized: 0.5,
        smoothing_policy: SmoothingPolicy::new(SmoothingAlgorithm::LinearRamp, 10.0, None)?,
        automatable: true,
    })?;

    registry.register(ParameterDescriptor {
        id: ParameterId::new(4)?,
        name: String::from("滤波器模式"),
        curve: ParameterCurve::Stepped(SteppedEnumConfig::new(vec![
            String::from("低通"),
            String::from("带通"),
            String::from("高通"),
            String::from("陷波"),
        ])?),
        default_normalized: 0.0,
        smoothing_policy: SmoothingPolicy::instant(),
        automatable: true,
    })?;

    Ok(registry)
}

#[test]
fn test_linear_and_logarithmic_bidirectional_lossless_mapping() -> Result<(), AutomationSpecError> {
    let linear = ParameterCurve::Linear {
        min: -24.0,
        max: 24.0,
    };
    let log = ParameterCurve::Logarithmic {
        min: 20.0,
        max: 20_000.0,
    };

    for idx in 0..=100 {
        let norm = idx as f64 / 100.0;
        for curve in [&linear, &log] {
            let plain = curve.normalized_to_plain(norm)?;
            let restored = curve.plain_to_normalized(plain)?;
            assert!((norm - restored).abs() < 1.0e-11);
        }
    }

    let log_mid = log.normalized_to_plain(0.5)?;
    assert!((log_mid - 632.455_532_033_675_9).abs() < 1.0e-6);

    assert!(matches!(
        ParameterCurve::Logarithmic {
            min: 0.0,
            max: 1000.0
        }
        .validate(),
        Err(AutomationSpecError::InvalidRange(..))
    ));
    assert!(matches!(
        ParameterCurve::Linear {
            min: 10.0,
            max: 10.0
        }
        .validate(),
        Err(AutomationSpecError::InvalidRange(..))
    ));
    Ok(())
}

#[test]
fn test_decibel_fader_and_linear_gain_roundtrip() -> Result<(), AutomationSpecError> {
    let cfg = DecibelMappingConfig::new(-96.0, 12.0, 0.75, true)?;
    assert!(cfg.normalized_to_db(0.75)?.abs() < 1.0e-12);
    assert!((cfg.normalized_to_linear_gain(0.75)? - 1.0).abs() < 1.0e-12);
    assert_eq!(cfg.normalized_to_linear_gain(0.0)?, 0.0);
    assert_eq!(cfg.linear_gain_to_normalized(0.0)?, 0.0);

    for step in 1..=40 {
        let norm = step as f64 / 40.0;
        let db = cfg.normalized_to_db(norm)?;
        assert!((norm - cfg.db_to_normalized(db)?).abs() < 1.0e-12);
        let gain = cfg.normalized_to_linear_gain(norm)?;
        assert!((norm - cfg.linear_gain_to_normalized(gain)?).abs() < 1.0e-10);
    }

    assert_eq!(db_to_linear_gain(f64::NAN), 0.0);
    assert_eq!(linear_gain_to_db(0.0, -96.0), -96.0);
    assert!((linear_gain_to_db(2.0, -96.0) - 6.020_599_913_279_624).abs() < 1.0e-9);

    let unipolar = DecibelMappingConfig::new(-60.0, 0.0, 1.0, false)?;
    assert!((unipolar.normalized_to_db(0.5)? + 30.0).abs() < 1.0e-12);
    assert!((unipolar.db_to_normalized(-30.0)? - 0.5).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_stepped_enum_lossless_quantization() -> Result<(), AutomationSpecError> {
    let cfg = SteppedEnumConfig::new(vec![
        String::from("旁通"),
        String::from("暖色"),
        String::from("明亮"),
        String::from("饱和"),
        String::from("失真"),
    ])?;

    for idx in 0..5 {
        let norm = cfg.index_to_normalized(idx)?;
        assert_eq!(cfg.normalized_to_index(norm)?, idx);
    }

    assert_eq!(cfg.label_for_normalized(0.5)?, "明亮");
    assert!(matches!(
        SteppedEnumConfig::new(vec![String::from("唯一项")]),
        Err(AutomationSpecError::InvalidConfig(_))
    ));
    Ok(())
}

#[test]
fn test_smoothing_coefficients_and_anti_zipper_convergence() -> Result<(), AutomationSpecError> {
    let sr = 48_000.0;

    let lin_policy = SmoothingPolicy::new(SmoothingAlgorithm::LinearRamp, 10.0, None)?;
    let lin_coeffs = compute_smoothing_coefficients(&lin_policy, sr)?;
    assert_eq!(lin_coeffs.ramp_samples, 480);

    let mut lin_smoother = ParameterSmootherState::new(0.0)?;
    lin_smoother.set_target(1.0, &lin_coeffs, &lin_policy)?;
    let lin_block: Vec<f64> = (0..480)
        .map(|_| lin_smoother.advance_sample(&lin_coeffs, &lin_policy))
        .collect();
    assert!(!lin_smoother.active);
    assert!((lin_smoother.current - 1.0).abs() < 1.0e-12);
    assert!(audit_zipper_noise(&lin_block, 0.005)?.passed);

    let exp_policy =
        SmoothingPolicy::new(SmoothingAlgorithm::OnePoleExponential, 10.0, Some(0.006))?;
    let exp_coeffs = compute_smoothing_coefficients(&exp_policy, sr)?;
    let mut exp_smoother = ParameterSmootherState::new(0.0)?;
    exp_smoother.set_target(1.0, &exp_coeffs, &exp_policy)?;
    let exp_block: Vec<f64> = (0..1200)
        .map(|_| exp_smoother.advance_sample(&exp_coeffs, &exp_policy))
        .collect();
    assert!(audit_zipper_noise(&exp_block, 0.006_000_1)?.passed);
    assert!(exp_smoother.current > 0.999);

    let cd_policy =
        SmoothingPolicy::new(SmoothingAlgorithm::CriticallyDampedSecondOrder, 12.0, None)?;
    let cd_coeffs = compute_smoothing_coefficients(&cd_policy, sr)?;
    let mut cd_smoother = ParameterSmootherState::new(0.1)?;
    cd_smoother.set_target(0.9, &cd_coeffs, &cd_policy)?;
    let cd_block: Vec<f64> = (0..1500)
        .map(|_| cd_smoother.advance_sample(&cd_coeffs, &cd_policy))
        .collect();
    for pair in cd_block.windows(2) {
        assert!(pair[1] + 1.0e-12 >= pair[0]);
        assert!(pair[1] <= 0.9 + 1.0e-12);
    }
    Ok(())
}

#[test]
fn test_block_slicer_sample_accurate_partition_and_dedup() -> Result<(), AutomationSpecError> {
    let slicer = AutomationBlockSlicer::new(1, 64)?;
    let p1 = ParameterId::new(1)?;
    let p2 = ParameterId::new(2)?;

    let events = vec![
        AutomationEvent {
            parameter_id: p1,
            sample_offset: 32,
            target_normalized: 0.4,
            ramp_duration_samples: 0,
            interpolation: AutomationInterpolation::Linear,
            sequence_id: 1,
        },
        AutomationEvent {
            parameter_id: p1,
            sample_offset: 32,
            target_normalized: 0.65,
            ramp_duration_samples: 64,
            interpolation: AutomationInterpolation::Linear,
            sequence_id: 2,
        },
        AutomationEvent {
            parameter_id: p2,
            sample_offset: 96,
            target_normalized: 0.9,
            ramp_duration_samples: 128,
            interpolation: AutomationInterpolation::Exponential { curvature: 2.0 },
            sequence_id: 3,
        },
    ];

    let slices = slicer.slice_block(128, &events)?;
    assert_eq!(slices.len(), 3);
    assert_eq!((slices[0].start_sample, slices[0].end_sample), (0, 32));
    assert_eq!((slices[1].start_sample, slices[1].end_sample), (32, 96));
    assert_eq!(slices[1].boundary_events[0].sequence_id, 2);
    assert_eq!((slices[2].start_sample, slices[2].end_sample), (96, 128));
    assert_eq!(
        slices.iter().map(BlockSlice::sample_count).sum::<u32>(),
        128
    );

    let unordered = vec![
        AutomationEvent {
            parameter_id: p1,
            sample_offset: 64,
            target_normalized: 0.5,
            ramp_duration_samples: 0,
            interpolation: AutomationInterpolation::Step,
            sequence_id: 1,
        },
        AutomationEvent {
            parameter_id: p1,
            sample_offset: 16,
            target_normalized: 0.6,
            ramp_duration_samples: 0,
            interpolation: AutomationInterpolation::Step,
            sequence_id: 2,
        },
    ];
    assert!(matches!(
        slicer.slice_block(128, &unordered),
        Err(AutomationSpecError::UnorderedTimestamp(64, 16))
    ));
    Ok(())
}

#[test]
fn test_cross_block_ramp_continuity_across_three_blocks() -> Result<(), AutomationSpecError> {
    let p1 = ParameterId::new(1)?;
    let mut ramp = CrossBlockRampState::new(p1, 0.2, 0.8, 300, AutomationInterpolation::Linear)?;
    let mut full_curve = Vec::with_capacity(300);

    for _block in 0..3 {
        for _sample in 0..100 {
            full_curve.push(ramp.advance_one_sample());
        }
    }

    assert!(ramp.is_complete());
    assert!((full_curve[299] - 0.8).abs() < 1.0e-12);
    assert!(audit_zipper_noise(&full_curve, 0.003)?.passed);

    let mut exp_ramp = CrossBlockRampState::new(
        p1,
        0.0,
        1.0,
        100,
        AutomationInterpolation::Exponential { curvature: 3.0 },
    )?;
    let mut prev = 0.0;
    for _ in 0..100 {
        let cur = exp_ramp.advance_one_sample();
        assert!(cur >= prev);
        prev = cur;
    }
    assert!((prev - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_double_buffer_commit_coalescing_and_version_contract() -> Result<(), AutomationSpecError> {
    let p1 = ParameterId::new(1)?;
    let p2 = ParameterId::new(2)?;
    let mut init = BTreeMap::new();
    init.insert(p1, 0.5);
    init.insert(p2, 0.25);

    let mut contract = DoubleBufferCommitContract::new(init)?;
    assert_eq!(
        contract.slot_states,
        [
            BufferSlotState::ActiveInAudio,
            BufferSlotState::WritableByUi
        ]
    );

    let mut u1 = BTreeMap::new();
    u1.insert(p1, 0.7);
    assert_eq!(
        contract.ui_commit_delta(CommitOrigin::UiGesture, 1024, &u1, None)?,
        SnapshotVersion(1)
    );

    let mut u2 = BTreeMap::new();
    u2.insert(p2, 0.9);
    assert_eq!(
        contract.ui_commit_delta(CommitOrigin::UiGesture, 1088, &u2, None)?,
        SnapshotVersion(2)
    );

    assert!(matches!(
        contract.ui_commit_delta(CommitOrigin::UiGesture, 1100, &u2, Some(SnapshotVersion(2))),
        Err(AutomationSpecError::StaleVersionCommit(2, 2))
    ));

    let acquired = contract.audio_try_acquire_latest()?;
    assert!(acquired.is_some());
    if let Some(snap) = acquired {
        assert_eq!(snap.version, SnapshotVersion(2));
        assert_eq!(snap.values.get(&p1).copied(), Some(0.7));
        assert_eq!(snap.values.get(&p2).copied(), Some(0.9));
        assert!(snap.changed_ids.contains(&p1));
        assert!(snap.changed_ids.contains(&p2));
    }

    assert!(matches!(
        contract.audio_try_acquire_latest(),
        Err(AutomationSpecError::AudioReadInProgress)
    ));
    contract.audio_release_read();

    assert!(contract.audio_try_acquire_latest()?.is_none());
    contract.audio_release_read();

    assert_eq!(contract.metrics.total_ui_commits, 2);
    assert_eq!(contract.metrics.coalesced_ui_commits, 1);
    assert_eq!(contract.metrics.total_audio_acquires, 1);
    Ok(())
}

#[test]
fn test_lock_free_snapshot_queue_overflow_policies_and_checksum() -> Result<(), AutomationSpecError>
{
    let p1 = ParameterId::new(1)?;
    let p2 = ParameterId::new(2)?;

    let make_snap = |ver: u64,
                     v1: f64,
                     changed: ParameterId|
     -> Result<ParameterSnapshot, AutomationSpecError> {
        let mut values = BTreeMap::new();
        values.insert(p1, v1);
        values.insert(p2, 0.5);
        let mut changed_ids = BTreeSet::new();
        changed_ids.insert(changed);
        ParameterSnapshot::build(
            SnapshotVersion(ver),
            CommitOrigin::AutomationLane,
            ver * 128,
            values,
            changed_ids,
        )
    };

    let mut reject_q = LockFreeSnapshotQueue::new(2, QueueOverflowPolicy::RejectNew)?;
    reject_q.push(make_snap(1, 0.1, p1)?)?;
    reject_q.push(make_snap(2, 0.2, p2)?)?;
    assert!(matches!(
        reject_q.push(make_snap(3, 0.3, p1)?),
        Err(AutomationSpecError::BufferFull(2))
    ));

    let mut drop_q = LockFreeSnapshotQueue::new(2, QueueOverflowPolicy::DropOldest)?;
    drop_q.push(make_snap(1, 0.1, p1)?)?;
    drop_q.push(make_snap(2, 0.2, p1)?)?;
    drop_q.push(make_snap(3, 0.3, p2)?)?;
    assert_eq!(drop_q.dropped_count, 1);
    assert_eq!(drop_q.pop().map(|s| s.version), Some(SnapshotVersion(2)));

    let mut coal_q = LockFreeSnapshotQueue::new(2, QueueOverflowPolicy::CoalesceLatest)?;
    coal_q.push(make_snap(1, 0.1, p1)?)?;
    coal_q.push(make_snap(2, 0.2, p1)?)?;
    coal_q.push(make_snap(3, 0.8, p2)?)?;
    assert_eq!(coal_q.coalesced_count, 1);
    let latest = coal_q.drain_latest();
    assert!(latest.is_some());
    if let Some(snap) = latest {
        assert_eq!(snap.version, SnapshotVersion(3));
        assert!(snap.changed_ids.contains(&p1));
        assert!(snap.changed_ids.contains(&p2));
    }

    let mut corrupted = make_snap(4, 0.4, p1)?;
    assert_eq!(
        corrupted.checksum,
        compute_snapshot_checksum(
            corrupted.version,
            corrupted.host_sample_time,
            &corrupted.values
        )
    );
    corrupted.checksum ^= 0xff;
    assert!(matches!(
        corrupted.verify_checksum(),
        Err(AutomationSpecError::ChecksumMismatch(..))
    ));
    Ok(())
}

#[test]
fn test_end_to_end_pipeline_ui_handoff_and_cross_block_automation()
-> Result<(), AutomationSpecError> {
    let registry = build_sample_registry()?;
    assert_eq!(registry.len(), 4);

    for id in registry.parameter_ids() {
        let desc = registry.get(id)?;
        for idx in 0..=32 {
            let norm = idx as f64 / 32.0;
            assert!(desc.roundtrip_error(norm)? < 1.0e-10);
        }
    }

    let slicer = AutomationBlockSlicer::new(1, 128)?;
    let mut engine = AutomationPipelineEngine::new(
        48_000.0,
        registry,
        slicer,
        16,
        QueueOverflowPolicy::CoalesceLatest,
    )?;
    engine.zipper_threshold = 0.012;

    let p_gain = ParameterId::new(1)?;
    let p_cutoff = ParameterId::new(2)?;
    let p_mode = ParameterId::new(4)?;

    let mut ui_updates = BTreeMap::new();
    ui_updates.insert(p_gain, 0.9);
    ui_updates.insert(p_mode, 0.68);
    assert_eq!(
        engine.ui_commit_parameters(CommitOrigin::UiGesture, &ui_updates)?,
        SnapshotVersion(1)
    );

    let block1_events = vec![AutomationEvent {
        parameter_id: p_cutoff,
        sample_offset: 64,
        target_normalized: 0.95,
        ramp_duration_samples: 256,
        interpolation: AutomationInterpolation::Linear,
        sequence_id: 10,
    }];

    let out1 = engine.process_audio_block(128, &block1_events)?;
    assert_eq!(out1.applied_snapshot_version, Some(SnapshotVersion(1)));
    assert_eq!(out1.active_cross_block_ramps, 1);
    assert_eq!(out1.slices.len(), 2);

    if let Some(gain_audit) = out1.zipper_audits.get(&p_gain) {
        assert!(gain_audit.passed);
    }
    if let Some(mode_traj) = out1.trajectories.get(&p_mode) {
        assert_eq!(mode_traj.len(), 128);
        assert!((mode_traj[0] - (2.0 / 3.0)).abs() < 1.0e-12);
    }

    let out2 = engine.process_audio_block(128, &[])?;
    assert_eq!(out2.applied_snapshot_version, None);
    assert_eq!(out2.active_cross_block_ramps, 1);

    let out3 = engine.process_audio_block(128, &[])?;
    assert_eq!(out3.active_cross_block_ramps, 0);
    assert_eq!(engine.host_sample_clock, 384);
    assert_eq!(engine.double_buffer.metrics.total_audio_acquires, 1);
    assert_eq!(engine.snapshot_queue.enqueued_count, 1);
    assert!(engine.snapshot_queue.pop().is_some());
    assert_eq!(engine.snapshot_queue.len, 0);
    Ok(())
}

#[test]
fn test_chinese_error_messages_and_boundary_guards() {
    let err_id = ParameterId::new(0);
    assert!(matches!(
        err_id,
        Err(AutomationSpecError::InvalidParameterId(0))
    ));
    if let Err(err) = err_id {
        assert!(err.to_string().contains("无效的插件参数标识"));
    }

    let err_sr = compute_smoothing_coefficients(&SmoothingPolicy::instant(), 100.0);
    assert!(matches!(err_sr, Err(AutomationSpecError::InvalidConfig(_))));
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("采样率"));
    }

    let err_q = LockFreeSnapshotQueue::new(0, QueueOverflowPolicy::RejectNew);
    assert!(matches!(err_q, Err(AutomationSpecError::InvalidConfig(_))));
    if let Err(err) = err_q {
        assert!(err.to_string().contains("无锁快照队列容量"));
    }
}
