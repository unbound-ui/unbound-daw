use super::*;

#[test]
fn order_modes_produce_target_base_sequences() -> Result<(), ArpSpecError> {
    let input = [64, 60, 67, 60];
    assert_eq!(
        build_base_order(&input, ArpOrderMode::Up)?,
        vec![60, 64, 67]
    );
    assert_eq!(
        build_base_order(&input, ArpOrderMode::Down)?,
        vec![67, 64, 60]
    );
    assert_eq!(
        build_base_order(&input, ArpOrderMode::UpDown)?,
        vec![60, 64, 67, 64]
    );
    assert_eq!(
        build_base_order(&input, ArpOrderMode::AsPlayed)?,
        vec![64, 60, 67]
    );
    Ok(())
}

#[test]
fn up_down_short_inputs_do_not_duplicate_endpoints() -> Result<(), ArpSpecError> {
    assert_eq!(build_base_order(&[60], ArpOrderMode::UpDown)?, vec![60]);
    assert_eq!(
        build_base_order(&[67, 60], ArpOrderMode::UpDown)?,
        vec![60, 67]
    );
    Ok(())
}

#[test]
fn labels_and_mode_flags_are_consistent() {
    assert_eq!(ArpOrderMode::Up.label_zh(), "上行");
    assert_eq!(ArpOrderMode::Down.label_zh(), "下行");
    assert_eq!(ArpOrderMode::UpDown.label_zh(), "往返");
    assert_eq!(ArpOrderMode::AsPlayed.label_zh(), "按序");
    assert!(ArpOrderMode::UpDown.is_bidirectional());
    assert!(!ArpOrderMode::Up.is_bidirectional());

    assert_eq!(LatchMode::Off.label_zh(), "关闭");
    assert_eq!(LatchMode::Hold.label_zh(), "锁定");
    assert_eq!(LatchMode::Toggle.label_zh(), "切换");
    assert!(!LatchMode::Off.retains_after_release());
    assert!(LatchMode::Hold.retains_after_release());
    assert!(LatchMode::Toggle.retains_after_release());
}

#[test]
fn octave_expansion_and_clamping_work() -> Result<(), ArpSpecError> {
    let config = ArpConfig {
        order: ArpOrderMode::Up,
        latch: LatchMode::Hold,
        octave_span: 3,
        gate_ratio_bps: 7_500,
        max_latched_notes: 8,
    };
    let steps = build_sequence(&[60, 120], &config)?;
    let outputs: Vec<u8> = steps.iter().map(|s| s.output_note).collect();
    assert_eq!(outputs, vec![60, 120, 72, 127, 84, 127]);
    assert_eq!(steps[0].step_index, 0);
    assert_eq!(steps[5].step_index, 5);
    assert_eq!(steps[4].octave_offset, 2);
    assert_eq!(steps[4].source_note, 60);
    assert_eq!(steps[4].gate_ratio_bps, 7_500);
    Ok(())
}

#[test]
fn gate_ticks_calculation_and_validation() -> Result<(), ArpSpecError> {
    assert_eq!(step_gate_ticks(480, 5_000)?, 240);
    assert_eq!(step_gate_ticks(480, 1_000)?, 48);
    assert_eq!(step_gate_ticks(480, 10_000)?, 480);
    assert_eq!(step_gate_ticks(1, 1_000)?, 1);
    assert_eq!(step_gate_ticks(0, 5_000)?, 0);
    assert_eq!(
        step_gate_ticks(480, 999),
        Err(ArpSpecError::InvalidGateRatioBps { value: 999 })
    );
    Ok(())
}

#[test]
fn latch_hold_and_toggle_behaviors() -> Result<(), ArpSpecError> {
    let mut hold_buf = LatchBuffer::new(4)?;
    hold_buf.note_on(64, LatchMode::Hold)?;
    hold_buf.note_on(60, LatchMode::Hold)?;
    hold_buf.note_off(64, LatchMode::Hold);
    hold_buf.note_off(60, LatchMode::Hold);
    assert_eq!(hold_buf.held_count(), 0);
    assert_eq!(hold_buf.active_count(), 2);
    assert_eq!(hold_buf.snapshot_as_played(), vec![64, 60]);
    assert_eq!(hold_buf.snapshot_sorted_asc(), vec![60, 64]);

    hold_buf.note_on(67, LatchMode::Hold)?;
    assert_eq!(hold_buf.snapshot_as_played(), vec![67]);

    let mut toggle_buf = LatchBuffer::new(2)?;
    toggle_buf.note_on(60, LatchMode::Toggle)?;
    toggle_buf.note_on(64, LatchMode::Toggle)?;
    assert_eq!(
        toggle_buf.note_on(67, LatchMode::Toggle),
        Err(ArpSpecError::CapacityExceeded { max: 2 })
    );
    toggle_buf.note_on(60, LatchMode::Toggle)?;
    assert_eq!(toggle_buf.snapshot_as_played(), vec![64]);
    toggle_buf.clear();
    assert_eq!(toggle_buf.active_count(), 0);
    Ok(())
}

#[test]
fn latch_off_releases_notes_immediately() -> Result<(), ArpSpecError> {
    let mut buf = LatchBuffer::new(4)?;
    buf.note_on(60, LatchMode::Off)?;
    buf.note_on(64, LatchMode::Off)?;
    assert_eq!(buf.active_count(), 2);
    buf.note_off(60, LatchMode::Off);
    assert_eq!(buf.snapshot_as_played(), vec![64]);
    Ok(())
}

#[test]
fn invalid_configs_and_inputs_report_chinese_errors() {
    let bad_octave = ArpConfig {
        octave_span: 5,
        ..ArpConfig::default()
    };
    let err = bad_octave.validate();
    assert_eq!(err, Err(ArpSpecError::InvalidOctaveSpan { value: 5 }));
    if let Err(e) = err {
        assert!(e.to_string().contains("八度跨度超出范围"));
    }

    let bad_gate = ArpConfig {
        gate_ratio_bps: 10_001,
        ..ArpConfig::default()
    };
    let err = bad_gate.validate();
    assert_eq!(
        err,
        Err(ArpSpecError::InvalidGateRatioBps { value: 10_001 })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("门限比例超出范围"));
    }

    let bad_cap = LatchBuffer::new(0);
    assert_eq!(
        bad_cap,
        Err(ArpSpecError::InvalidMaxLatchedNotes { value: 0 })
    );
    if let Err(e) = bad_cap {
        assert!(e.to_string().contains("锁定音符上限超出范围"));
    }

    let bad_note = build_base_order(&[128], ArpOrderMode::Up);
    assert_eq!(bad_note, Err(ArpSpecError::InvalidMidiNote { note: 128 }));
    if let Err(e) = bad_note {
        assert!(e.to_string().contains("无效的音符编号"));
    }

    let empty = build_base_order(&[], ArpOrderMode::Up);
    assert_eq!(empty, Err(ArpSpecError::EmptyInput));
    if let Err(e) = empty {
        assert!(e.to_string().contains("不能为空"));
    }
}
