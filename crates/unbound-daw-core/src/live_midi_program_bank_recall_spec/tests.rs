use super::*;

fn make_state(
    ch: u8,
    msb: u8,
    lsb: u8,
    program: u8,
    label: &str,
) -> Result<ChannelProgramState, ProgramBankRecallError> {
    let channel = MidiChannel::try_new(ch)?;
    let address = BankProgramAddress::try_new(msb, lsb, program)?;
    ChannelProgramState::try_new(channel, address, label.to_string(), false, 100, 127)
}

fn make_snapshot(id: &str, name: &str, states: Vec<ChannelProgramState>) -> ProgramBankSnapshot {
    let mut channels = BTreeMap::new();
    for state in states {
        channels.insert(state.channel.value(), state);
    }
    ProgramBankSnapshot {
        id: id.to_string(),
        name: name.to_string(),
        song_index: 1,
        cue_index: 1,
        channels,
        created_revision: 1,
    }
}

#[test]
fn channel_and_address_validation() -> Result<(), ProgramBankRecallError> {
    assert!(MidiChannel::try_new(0).is_err());
    assert!(MidiChannel::try_new(17).is_err());
    let ch = MidiChannel::try_new(16)?;
    assert_eq!(ch.value(), 16);
    assert_eq!(ch.zero_based(), 15);

    assert!(BankProgramAddress::try_new(128, 0, 0).is_err());
    assert!(BankProgramAddress::try_new(0, 128, 0).is_err());
    assert!(BankProgramAddress::try_new(0, 0, 128).is_err());

    let addr = BankProgramAddress::try_new(2, 5, 42)?;
    assert_eq!(addr.bank_14bit(), (2 << 7) | 5);
    let msgs = addr.to_full_messages(MidiChannel::try_new(3)?);
    assert_eq!(msgs[0].status_byte(), 0xB2);
    assert_eq!(msgs[0].data1, 0);
    assert_eq!(msgs[0].data2, Some(2));
    assert_eq!(msgs[1].status_byte(), 0xB2);
    assert_eq!(msgs[1].data1, 32);
    assert_eq!(msgs[1].data2, Some(5));
    assert_eq!(msgs[2].status_byte(), 0xC2);
    assert_eq!(msgs[2].data1, 42);
    assert_eq!(msgs[2].data2, None);
    Ok(())
}

#[test]
fn enum_display_texts_are_simplified_chinese() {
    assert_eq!(MidiMessageKind::ControlChange.to_string(), "控制器变更");
    assert_eq!(MidiMessageKind::ProgramChange.to_string(), "音色切换");
    assert_eq!(RecallTimingMode::Immediate.to_string(), "立即发送");
    assert_eq!(RecallTimingMode::QuantizedBeat.to_string(), "按拍量化");
    assert_eq!(RecallTimingMode::QuantizedBar.to_string(), "按小节量化");
    assert_eq!(
        RecallTimingMode::SafeTailBoundary.to_string(),
        "尾音安全边界"
    );
    assert_eq!(SnapshotFieldKind::BankMsb.to_string(), "音色库高位");
    assert_eq!(SnapshotFieldKind::Program.to_string(), "音色编号");
}

#[test]
fn recall_dedup_lock_and_rollback() -> Result<(), ProgramBankRecallError> {
    let policy = RecallDispatchPolicy {
        timing_mode: RecallTimingMode::SafeTailBoundary,
        dedup_identical_address: true,
        send_bank_select: true,
        max_messages_per_tick: 12,
        cooldown_ms: 50,
    };
    let mut engine = LiveMidiProgramBankRecallEngine::new(policy, 2)?;
    let s1 = make_snapshot(
        "snap-1",
        "主歌钢琴",
        vec![
            make_state(1, 0, 1, 0, "三角钢琴")?,
            make_state(2, 0, 2, 10, "温暖铺底")?,
        ],
    );
    let s2 = make_snapshot(
        "snap-2",
        "副歌合成",
        vec![
            make_state(1, 0, 1, 0, "三角钢琴")?,
            make_state(2, 1, 3, 25, "宏大铜管")?,
            make_state(3, 0, 0, 40, "领奏合成")?,
        ],
    );
    engine.register_snapshot(s1)?;
    engine.register_snapshot(s2)?;

    let plan1 = engine.execute_recall("snap-1", 100)?;
    assert_eq!(plan1.messages.len(), 6);
    assert_eq!(engine.active_snapshot_id(), Some("snap-1"));

    let cooldown_err = engine.execute_recall("snap-2", 120);
    assert_eq!(
        cooldown_err,
        Err(ProgramBankRecallError::CooldownActive { remaining_ms: 30 })
    );

    engine.lock_channel(MidiChannel::try_new(3)?);
    let plan2 = engine.execute_recall("snap-2", 200)?;
    assert_eq!(plan2.messages.len(), 3);
    assert!(plan2.skipped_channels.contains(&1));
    assert!(plan2.skipped_channels.contains(&3));
    assert!(
        engine
            .current_channel_state(MidiChannel::try_new(3)?)
            .is_none()
    );

    let rb = engine.rollback(300)?;
    assert_eq!(rb.target_snapshot_id, "snap-1");
    assert_eq!(engine.active_snapshot_id(), Some("snap-1"));
    assert_eq!(
        engine
            .current_channel_state(MidiChannel::try_new(2)?)
            .map(|s| s.address.program),
        Some(10)
    );
    assert_eq!(engine.audit_log().len(), 3);
    assert!(engine.audit_log()[2].was_rollback);
    Ok(())
}

#[test]
fn show_protection_and_rate_limiting() -> Result<(), ProgramBankRecallError> {
    let policy = RecallDispatchPolicy {
        timing_mode: RecallTimingMode::Immediate,
        dedup_identical_address: false,
        send_bank_select: true,
        max_messages_per_tick: 4,
        cooldown_ms: 0,
    };
    let mut engine = LiveMidiProgramBankRecallEngine::new(policy, 1)?;
    let snap = make_snapshot(
        "snap-a",
        "开场编排",
        vec![
            make_state(1, 0, 0, 1, "音色甲")?,
            make_state(2, 0, 0, 2, "音色乙")?,
        ],
    );
    engine.register_snapshot(snap)?;
    engine.set_show_protected(true);

    assert_eq!(
        engine.set_channel_state(make_state(1, 0, 0, 9, "禁止")?),
        Err(ProgramBankRecallError::LiveShowProtected)
    );
    assert_eq!(
        engine.remove_snapshot("snap-a"),
        Err(ProgramBankRecallError::LiveShowProtected)
    );
    assert_eq!(
        engine.update_policy(policy),
        Err(ProgramBankRecallError::LiveShowProtected)
    );

    let plan = engine.plan_recall("snap-a")?;
    assert_eq!(plan.messages.len(), 4);
    assert_eq!(plan.deferred_messages, 2);
    Ok(())
}

#[test]
fn snapshot_diff_and_digest_determinism() -> Result<(), ProgramBankRecallError> {
    let mut engine = LiveMidiProgramBankRecallEngine::new(RecallDispatchPolicy::default(), 4)?;
    let s1 = make_snapshot("s1", "场景一", vec![make_state(1, 0, 0, 5, "原声")?]);
    let s2 = make_snapshot("s2", "场景二", vec![make_state(1, 0, 2, 5, "合唱")?]);
    engine.register_snapshot(s1.clone())?;
    engine.register_snapshot(s2)?;

    let diffs = engine.diff_snapshots("s1", "s2")?;
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs[0].channel, 1);
    assert!(
        diffs[0]
            .changed_fields
            .contains(&SnapshotFieldKind::BankLsb)
    );
    assert!(
        diffs[0]
            .changed_fields
            .contains(&SnapshotFieldKind::PatchLabel)
    );
    assert!(
        !diffs[0]
            .changed_fields
            .contains(&SnapshotFieldKind::Program)
    );

    assert_eq!(s1.canonical_digest(), s1.canonical_digest());
    let d_before = engine.state_digest();
    engine.execute_recall("s1", 10)?;
    let d_after = engine.state_digest();
    assert_ne!(d_before, d_after);

    let captured =
        engine.capture_current_snapshot("cap-1".to_string(), "现场捕获".to_string(), 2, 1)?;
    assert_eq!(captured.channels.len(), 1);
    Ok(())
}
