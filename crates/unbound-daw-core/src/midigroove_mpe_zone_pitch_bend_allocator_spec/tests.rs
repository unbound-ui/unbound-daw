use super::*;

#[test]
fn zone_layout_validation_and_mcm_messages() {
    let dual = MpeZoneLayout::dual(7, 7).expect("合法双分区布局应成功");
    assert!(dual.validate().is_ok());
    assert_eq!(dual.zone_for_member_channel(1), Some(MpeZoneKind::Lower));
    assert_eq!(dual.zone_for_member_channel(7), Some(MpeZoneKind::Lower));
    assert_eq!(dual.zone_for_member_channel(8), Some(MpeZoneKind::Upper));
    assert_eq!(dual.zone_for_member_channel(14), Some(MpeZoneKind::Upper));
    assert_eq!(dual.is_master_channel(0), Some(MpeZoneKind::Lower));
    assert_eq!(dual.is_master_channel(15), Some(MpeZoneKind::Upper));

    let err = MpeZoneLayout::dual(8, 7).expect_err("重叠双分区必须报错");
    assert!(err.message_zh().contains("重叠"));

    let lower = dual.zone_config(MpeZoneKind::Lower).expect("应存在下分区");
    let msgs = lower.mcm_rpn_messages();
    assert_eq!(msgs.len(), 4);
    assert_eq!(msgs[0].status, 0xB0);
    assert_eq!(msgs[2].data2, 7);
}

#[test]
fn pitch_bend_14_roundtrip_and_semitone_conversion() {
    let center = PitchBend14::center();
    assert_eq!(center.raw(), 8192);
    assert_eq!(center.signed_offset(), 0);
    assert!((center.to_semitones(48) - 0.0).abs() < 1e-6);

    let up = PitchBend14::from_semitones(24.0, 48).expect("半音转弯音应成功");
    assert!((up.to_semitones(48) - 24.0).abs() < 0.05);

    let (lsb, msb) = up.lsb_msb();
    let rebuilt = PitchBend14::from_lsb_msb(lsb, msb).expect("LSB/MSB 重建应成功");
    assert_eq!(rebuilt.raw(), up.raw());

    let bad = PitchBend14::from_raw(16384).expect_err("超界原始弯音必须报错");
    assert!(bad.message_zh().contains("弯音"));
}

#[test]
fn independent_member_pitch_bend_and_master_bend_combine() {
    let layout = MpeZoneLayout::single_lower(4).expect("单下分区应成功");
    let mut alloc = MpeZoneAllocator::new(layout, AllocationStrategy::LeastUsedRoundRobin)
        .expect("创建分配器应成功");

    let n1 = alloc
        .note_on(MpeZoneKind::Lower, 60, 100, 1)
        .expect("音符 1 分配应成功");
    let n2 = alloc
        .note_on(MpeZoneKind::Lower, 64, 100, 2)
        .expect("音符 2 分配应成功");
    assert_ne!(n1.channel, n2.channel);

    let bend_up = PitchBend14::from_semitones(12.0, 48).expect("计算弯音应成功");
    let r1 = alloc
        .set_member_pitch_bend(n1.channel, bend_up)
        .expect("设置成员弯音应成功");
    assert_eq!(r1.len(), 1);
    assert!((r1[0].effective_midi_pitch - 72.0).abs() < 0.05);

    let n2_report = alloc
        .effective_pitch_report(n2.note_id)
        .expect("查询音符 2 音高应成功");
    assert!((n2_report.effective_midi_pitch - 64.0).abs() < 1e-6);

    let master_up = PitchBend14::from_semitones(2.0, 2).expect("主弯音计算应成功");
    let all_reports = alloc
        .set_master_pitch_bend(MpeZoneKind::Lower, master_up)
        .expect("设置主弯音应成功");
    assert_eq!(all_reports.len(), 2);
    let r1_after = alloc
        .effective_pitch_report(n1.note_id)
        .expect("查询音符 1 应成功");
    let r2_after = alloc
        .effective_pitch_report(n2.note_id)
        .expect("查询音符 2 应成功");
    assert!((r1_after.effective_midi_pitch - 74.0).abs() < 0.05);
    assert!((r2_after.effective_midi_pitch - 66.0).abs() < 0.05);
}

#[test]
fn voice_stealing_oldest_active_when_pool_exhausted() {
    let layout = MpeZoneLayout::single_lower(2).expect("创建 2 通道分区应成功");
    let mut alloc = MpeZoneAllocator::new(layout, AllocationStrategy::StealOldestActive)
        .expect("创建分配器应成功");

    let n1 = alloc
        .note_on(MpeZoneKind::Lower, 60, 90, 10)
        .expect("分配 n1 应成功");
    let n2 = alloc
        .note_on(MpeZoneKind::Lower, 64, 90, 20)
        .expect("分配 n2 应成功");
    let n3 = alloc
        .note_on(MpeZoneKind::Lower, 67, 90, 30)
        .expect("分配 n3 应触发抢占");

    assert_eq!(n3.channel, n1.channel);
    assert_eq!(n3.stolen_note_ids, vec![n1.note_id]);
    assert!(alloc.note(n1.note_id).is_none());
    assert!(alloc.note(n2.note_id).is_some());
    assert!(alloc.audit_invariants().is_valid);
}

#[test]
fn sustain_release_reconfigure_and_audit() {
    let layout = MpeZoneLayout::dual(3, 3).expect("创建双分区应成功");
    let mut alloc = MpeZoneAllocator::new(layout, AllocationStrategy::SamePitchReuse)
        .expect("创建分配器应成功");

    alloc
        .set_master_sustain(MpeZoneKind::Lower, true, 1)
        .expect("开启延音应成功");
    let n1 = alloc
        .note_on(MpeZoneKind::Lower, 60, 100, 2)
        .expect("分配 n1 应成功");
    let rel = alloc
        .note_off(n1.note_id, 5)
        .expect("延音期间释放应进入延音保持");
    assert_eq!(rel.lifecycle, NoteLifecycle::Sustained);

    let transitioned = alloc
        .set_master_sustain(MpeZoneKind::Lower, false, 8)
        .expect("释放延音应成功");
    assert_eq!(transitioned, vec![n1.note_id]);

    let n_upper = alloc
        .note_on(MpeZoneKind::Upper, 72, 110, 9)
        .expect("上分区分配应成功");
    assert!(n_upper.channel >= 12 && n_upper.channel <= 14);

    let shrunk = MpeZoneLayout::dual(1, 2).expect("收缩布局应成功");
    let displaced = alloc.reconfigure_layout(shrunk).expect("重配布局应成功");
    assert!(!displaced.is_empty() || alloc.audit_invariants().is_valid);

    let report = alloc.audit_invariants();
    assert!(report.is_valid);
    let manifest = alloc.export_manifest();
    assert!(manifest.starts_with("MPE_ZONE_PITCH_BEND_ALLOCATOR_SPEC_V1\n"));
}
