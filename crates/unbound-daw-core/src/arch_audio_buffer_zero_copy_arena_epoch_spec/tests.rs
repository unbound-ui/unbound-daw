use super::{
    ArenaConfig, ArenaEpochCoordinator, ArenaEpochError, BackpressureLevel, BufferLayout, Epoch,
    ParticipantRole, ReclamationOutcome, SampleFormat, SlabState, align_up,
};

#[test]
fn config_and_layout_validation_reports_chinese_errors() -> Result<(), ArenaEpochError> {
    let valid = ArenaConfig::studio_default();
    valid.validate()?;

    let mut bad_align = ArenaConfig::studio_default();
    bad_align.block_alignment = 48;
    let err = bad_align.validate().err();
    assert!(matches!(
        err,
        Some(ArenaEpochError::InvalidAlignment { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("对齐字节数无效"));
    }

    let mut bad_grace = ArenaConfig::studio_default();
    bad_grace.grace_epochs = 0;
    let err = bad_grace.validate().err();
    assert!(matches!(err, Some(ArenaEpochError::InvalidConfig { .. })));

    let mut bad_stale = ArenaConfig::studio_default();
    bad_stale.grace_epochs = 3;
    bad_stale.stale_epoch_lag_threshold = 3;
    let err = bad_stale.validate().err();
    assert!(matches!(err, Some(ArenaEpochError::InvalidConfig { .. })));

    let layout = BufferLayout::new(256, 2, SampleFormat::F32, 64)?;
    assert_eq!(layout.raw_bytes()?, 2048);
    assert_eq!(layout.aligned_bytes()?, 2048);
    assert_eq!(align_up(100, 64)?, 128);

    let bad_ch = BufferLayout::new(128, 0, SampleFormat::F32, 64).err();
    assert!(matches!(
        bad_ch,
        Some(ArenaEpochError::InvalidLayout { .. })
    ));
    Ok(())
}

#[test]
fn zero_copy_share_and_subslice_enforce_bounds_and_alignment() -> Result<(), ArenaEpochError> {
    let config = ArenaConfig::studio_default();
    let mut coord = ArenaEpochCoordinator::new(config)?;
    let writer = coord.register_participant("渲染主线程", ParticipantRole::AudioRealtime)?;
    let meter = coord.register_participant("电平表", ParticipantRole::MeterReader)?;
    let ui = coord.register_participant("波形界面", ParticipantRole::WaveformUi)?;

    let layout = BufferLayout::new(512, 2, SampleFormat::F32, 64)?;
    let slice = coord.allocate_slab_for_layout(&layout, "主总线输出块")?;
    let w_lease = coord.acquire_write_lease(writer, &slice)?;

    let conflict = coord.acquire_write_lease(meter, &slice).err();
    assert!(matches!(
        conflict,
        Some(ArenaEpochError::WriteLeaseConflict { .. })
    ));

    let read_leases = coord.seal_and_share_zero_copy(writer, w_lease, &[meter, ui])?;
    assert_eq!(read_leases.len(), 2);

    let slab = coord.slab(slice.slab_id);
    assert!(matches!(slab.map(|s| s.state), Some(SlabState::Sealed)));
    assert_eq!(slab.map(|s| s.active_readers), Some(2));

    let sub = slice.subslice(64, 128, coord.global_epoch())?;
    assert_eq!(sub.offset_bytes, 512);
    assert_eq!(sub.len_bytes, 1024);

    let unaligned = slice.subslice(1, 64, coord.global_epoch()).err();
    assert!(matches!(
        unaligned,
        Some(ArenaEpochError::UnalignedOffset { .. })
    ));

    let oob = slice.subslice(480, 64, coord.global_epoch()).err();
    assert!(matches!(
        oob,
        Some(ArenaEpochError::SliceOutOfBounds { .. })
    ));

    coord.release_lease(meter, read_leases[0])?;
    coord.release_lease(ui, read_leases[1])?;
    assert_eq!(coord.active_lease_count(), 0);
    Ok(())
}

#[test]
fn epoch_grace_period_and_stale_pin_block_premature_reclaim() -> Result<(), ArenaEpochError> {
    let mut config = ArenaConfig::studio_default();
    config.grace_epochs = 2;
    config.stale_epoch_lag_threshold = 4;
    let mut coord = ArenaEpochCoordinator::new(config)?;

    let dsp = coord.register_participant("DSP分析器", ParticipantRole::DspWorker)?;
    let pinned_ep = coord.pin_participant(dsp)?;
    assert_eq!(pinned_ep, Epoch::new(1));

    let layout = BufferLayout::new(256, 2, SampleFormat::F32, 64)?;
    let slice = coord.allocate_slab_for_layout(&layout, "混响尾音")?;
    coord.seal_slab(slice.slab_id)?;
    let eligible = coord.retire_slab(slice.slab_id, "块已切换")?;
    assert_eq!(eligible, Epoch::new(3));

    let report_early = coord.reclaim_eligible();
    assert_eq!(report_early.waiting_grace, 1);
    assert_eq!(report_early.recycled, 0);

    coord.advance_epoch()?;
    coord.advance_epoch()?;
    let report_blocked = coord.reclaim_eligible();
    assert_eq!(report_blocked.blocked_by_pin, 1);
    assert_eq!(report_blocked.recycled, 0);
    assert_eq!(
        report_blocked.decisions[0].outcome,
        ReclamationOutcome::BlockedByPinnedParticipant
    );

    coord.advance_epoch()?;
    coord.advance_epoch()?;
    let stale = coord.stale_participants();
    assert_eq!(stale, vec![dsp]);

    coord.repin_participant(dsp)?;
    assert!(coord.stale_participants().is_empty());

    coord.unpin_participant(dsp)?;
    let report_ok = coord.reclaim_eligible();
    assert_eq!(report_ok.recycled, 1);
    assert_eq!(report_ok.freed_bytes, layout.aligned_bytes()?);
    Ok(())
}

#[test]
fn active_read_lease_prevents_reclamation_and_aba_generation_increments()
-> Result<(), ArenaEpochError> {
    let mut config = ArenaConfig::studio_default();
    config.grace_epochs = 2;
    let mut coord = ArenaEpochCoordinator::new(config)?;

    let reader = coord.register_participant("波形读取", ParticipantRole::WaveformUi)?;
    let layout = BufferLayout::new(128, 2, SampleFormat::F32, 64)?;
    let old_slice = coord.allocate_slab_for_layout(&layout, "旧世代")?;
    coord.seal_slab(old_slice.slab_id)?;
    let lease_id = coord.acquire_read_lease(reader, &old_slice)?;
    coord.retire_slab(old_slice.slab_id, "等待读取完成")?;

    coord.advance_epoch()?;
    coord.advance_epoch()?;
    let blocked = coord.reclaim_eligible();
    assert_eq!(blocked.blocked_by_lease, 1);
    assert_eq!(
        blocked.decisions[0].outcome,
        ReclamationOutcome::BlockedByActiveLease
    );

    coord.release_lease(reader, lease_id)?;
    let reclaimed = coord.reclaim_eligible();
    assert_eq!(reclaimed.recycled, 1);
    assert_eq!(coord.free_slab_count(), 1);

    let new_slice = coord.allocate_slab_for_layout(&layout, "新世代")?;
    assert_eq!(new_slice.slab_id, old_slice.slab_id);
    assert_eq!(new_slice.generation, 2);

    coord.seal_slab(new_slice.slab_id)?;
    let gen_err = coord.acquire_read_lease(reader, &old_slice).err();
    assert!(matches!(
        gen_err,
        Some(ArenaEpochError::GenerationMismatch { .. })
    ));
    Ok(())
}

#[test]
fn backpressure_and_audit_report_reflect_arena_health() -> Result<(), ArenaEpochError> {
    let mut config = ArenaConfig::studio_default();
    config.max_slabs = 4;
    config.max_retired_slabs = 4;
    config.min_spare_slabs = 1;
    config.auto_recycle_reclaimed = false;
    let mut coord = ArenaEpochCoordinator::new(config)?;

    let layout = BufferLayout::new(64, 2, SampleFormat::F32, 64)?;
    let s1 = coord.allocate_slab_for_layout(&layout, "块1")?;
    let s2 = coord.allocate_slab_for_layout(&layout, "块2")?;
    let s3 = coord.allocate_slab_for_layout(&layout, "块3")?;
    assert_eq!(coord.backpressure_level(), BackpressureLevel::Critical);

    let s4 = coord.allocate_slab_for_layout(&layout, "块4")?;
    assert_eq!(coord.backpressure_level(), BackpressureLevel::Exhausted);

    let exhausted = coord.allocate_slab_for_layout(&layout, "溢出块").err();
    assert!(matches!(
        exhausted,
        Some(ArenaEpochError::SlabPoolExhausted { max_slabs: 4 })
    ));

    coord.retire_slab(s1.slab_id, "回收1")?;
    coord.retire_slab(s2.slab_id, "回收2")?;
    coord.advance_epoch()?;
    coord.advance_epoch()?;
    let report = coord.reclaim_eligible();
    assert_eq!(report.reclaimed, 2);
    assert_eq!(report.recycled, 0);

    let audit = coord.audit_invariants();
    assert!(audit.is_clean);
    assert_eq!(audit.reclaimed_slab_count, 2);
    assert_eq!(audit.active_slab_count, 2);
    assert_eq!(s3.slab_id.value(), 3);
    assert_eq!(s4.slab_id.value(), 4);

    let summary = coord.render_summary_zh();
    assert!(summary.contains("音频缓冲零拷贝内存区纪元回收状态"));
    assert!(summary.contains("指纹："));
    Ok(())
}

#[test]
fn participant_lifecycle_and_reentrant_pin_depth() -> Result<(), ArenaEpochError> {
    let mut coord = ArenaEpochCoordinator::new(ArenaConfig::studio_default())?;
    let p = coord.register_participant("磁盘流", ParticipantRole::DiskStreamer)?;

    let e1 = coord.pin_participant(p)?;
    coord.advance_epoch()?;
    let e2 = coord.pin_participant(p)?;
    assert_eq!(e1, e2);

    let pin_err = coord.unregister_participant(p).err();
    assert!(matches!(
        pin_err,
        Some(ArenaEpochError::ParticipantAlreadyPinned { .. })
    ));

    coord.unpin_participant(p)?;
    assert!(coord.participant(p).is_some_and(|slot| slot.is_pinned()));

    coord.unpin_participant(p)?;
    assert!(coord.participant(p).is_some_and(|slot| !slot.is_pinned()));

    let extra_unpin = coord.unpin_participant(p).err();
    assert!(matches!(
        extra_unpin,
        Some(ArenaEpochError::ParticipantNotPinned { .. })
    ));

    coord.unregister_participant(p)?;
    assert!(coord.participant(p).is_none());
    Ok(())
}
