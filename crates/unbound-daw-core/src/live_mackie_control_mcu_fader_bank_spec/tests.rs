use super::*;

fn sample_tracks(count: usize) -> Vec<McuTrackStripModel> {
    (0..count)
        .map(|idx| {
            let db = if idx % 5 == 0 {
                McuFaderDb::NegInf
            } else {
                McuFaderDb::Finite(-12.0 + (idx % 6) as f64 * 2.5)
            };
            McuTrackStripModel::new(idx, format!("Trk{:02}", idx + 1), db)
        })
        .collect()
}

#[test]
fn protocol_constants_match_mcu_spec() {
    assert_eq!(strips_per_unit(), 8);
    assert_eq!(pitch_bend_max(), 16383);
    assert_eq!(pitch_bend_unity_0db(), 12288);
    assert_eq!(lcd_rows(), 2);
    assert_eq!(lcd_cols(), 56);
    assert_eq!(lcd_strip_width(), 7);
}

#[test]
fn cascade_topology_validates_and_maps_offsets() {
    assert_eq!(
        McuCascadeTopology::new(Vec::new()),
        Err(McuSpecError::EmptyTopology)
    );
    assert_eq!(
        McuCascadeTopology::new(vec![McuUnitSpec::extender(1, "扩展器1")]),
        Err(McuSpecError::MissingMainUnit)
    );
    assert_eq!(
        McuCascadeTopology::new(vec![
            McuUnitSpec::main(1, "主控1"),
            McuUnitSpec::main(2, "主控2"),
        ]),
        Err(McuSpecError::MultipleMainUnits {
            first_id: 1,
            second_id: 2,
        })
    );
    assert_eq!(
        McuCascadeTopology::new(vec![
            McuUnitSpec::extender(1, "左扩展"),
            McuUnitSpec::main(1, "主控"),
        ]),
        Err(McuSpecError::DuplicateUnitId { unit_id: 1 })
    );

    let Ok(topo) = McuCascadeTopology::new(vec![
        McuUnitSpec::extender(10, "左扩展器"),
        McuUnitSpec::main(20, "主控台"),
        McuUnitSpec::extender(30, "右扩展器"),
    ]) else {
        assert!(false, "三台级联拓扑构建不应失败");
        return;
    };

    assert_eq!(topo.unit_count(), 3);
    assert_eq!(topo.total_visible_strips(), 24);
    assert_eq!(topo.main_unit_id(), 20);
    assert_eq!(topo.resolve_track_index(10, 0, 4, 32), Ok(Some(4)));
    assert_eq!(topo.resolve_track_index(20, 0, 4, 32), Ok(Some(12)));
    assert_eq!(topo.resolve_track_index(30, 7, 4, 32), Ok(Some(27)));
    assert_eq!(topo.resolve_track_index(30, 7, 16, 32), Ok(None));
    assert_eq!(
        topo.resolve_track_index(20, 8, 0, 32),
        Err(McuSpecError::InvalidStripIndex { strip_index: 8 })
    );
    assert_eq!(
        topo.slot_by_id(99),
        Err(McuSpecError::UnknownUnitId { unit_id: 99 })
    );
    assert_eq!(topo.locate_track_strip(14, 4), Some((20, 2)));
    assert_eq!(topo.locate_track_strip(3, 4), None);
    assert_eq!(topo.locate_track_strip(28, 4), None);
}

#[test]
fn bank_pager_supports_bank_and_channel_nudge_with_clamping() {
    let mut pager = McuBankPager::new(16, 28, McuPagingPolicy::ClampToWindow);
    assert_eq!(pager.window_width(), 16);
    assert_eq!(pager.total_tracks(), 28);
    assert_eq!(pager.policy(), McuPagingPolicy::ClampToWindow);
    assert_eq!(pager.max_offset(), 12);
    assert_eq!(pager.bank_offset(), 0);
    assert!(!pager.bank_left());
    assert!(!pager.channel_left());

    assert!(pager.bank_right());
    assert_eq!(pager.bank_offset(), 8);
    assert!(pager.bank_right());
    assert_eq!(pager.bank_offset(), 12);
    assert!(!pager.bank_right());

    assert!(pager.channel_left());
    assert_eq!(pager.bank_offset(), 11);
    assert!(pager.channel_right());
    assert_eq!(pager.bank_offset(), 12);

    assert!(pager.focus_track(2));
    assert_eq!(pager.bank_offset(), 2);
    assert!(pager.focus_track(25));
    assert_eq!(pager.bank_offset(), 10);
    assert!(!pager.focus_track(99));

    assert!(pager.set_total_tracks(16));
    assert_eq!(pager.bank_offset(), 0);

    let mut aligned = McuBankPager::new(8, 20, McuPagingPolicy::BankAligned);
    assert_eq!(aligned.max_offset(), 16);
    assert!(aligned.focus_track(18));
    assert_eq!(aligned.bank_offset(), 16);
    assert!(aligned.bank_left());
    assert_eq!(aligned.bank_offset(), 8);
    assert!(aligned.focus_track(3));
    assert_eq!(aligned.bank_offset(), 0);
}

#[test]
fn pitch_bend_midi_codec_and_db_curve_round_trip() {
    let Ok(bytes) = encode_pitch_bend_midi(McuFaderTarget::Strip(3), 12288) else {
        assert!(false, "编码 0dB PitchBend 不应失败");
        return;
    };
    assert_eq!(bytes, [0xE3, 0x00, 0x60]);
    assert_eq!(
        decode_pitch_bend_midi(bytes),
        Ok((McuFaderTarget::Strip(3), 12288))
    );

    let Ok(master_bytes) = encode_pitch_bend_midi(McuFaderTarget::Master, 16383) else {
        assert!(false, "编码主推子 PitchBend 不应失败");
        return;
    };
    assert_eq!(master_bytes, [0xE8, 0x7F, 0x7F]);
    assert_eq!(
        decode_pitch_bend_midi(master_bytes),
        Ok((McuFaderTarget::Master, 16383))
    );

    assert_eq!(
        encode_pitch_bend_midi(McuFaderTarget::Strip(0), 16384),
        Err(McuSpecError::InvalidPitchBendValue { value: 16384 })
    );
    assert_eq!(
        decode_pitch_bend_midi([0xB0, 0x00, 0x00]),
        Err(McuSpecError::InvalidMidiStatus { status: 0xB0 })
    );
    assert_eq!(
        decode_pitch_bend_midi([0xE0, 0x80, 0x00]),
        Err(McuSpecError::InvalidMidiDataByte { byte: 0x80 })
    );
    assert_eq!(
        decode_pitch_bend_midi([0xE0, 0x00, 0x81]),
        Err(McuSpecError::InvalidMidiDataByte { byte: 0x81 })
    );
    assert_eq!(
        decode_pitch_bend_midi([0xE9, 0x00, 0x00]),
        Err(McuSpecError::InvalidMidiStatus { status: 0xE9 })
    );

    assert_eq!(pitch_bend_to_db(0), Ok(McuFaderDb::NegInf));
    assert_eq!(db_to_pitch_bend(McuFaderDb::NegInf), Ok(0));
    assert_eq!(pitch_bend_to_db(12288), Ok(McuFaderDb::Finite(0.0)));
    assert_eq!(db_to_pitch_bend(McuFaderDb::Finite(0.0)), Ok(12288));
    assert_eq!(pitch_bend_to_db(16383), Ok(McuFaderDb::Finite(10.0)));
    assert_eq!(db_to_pitch_bend(McuFaderDb::Finite(10.0)), Ok(16383));
    assert_eq!(db_to_pitch_bend(McuFaderDb::Finite(-95.0)), Ok(0));
    assert_eq!(db_to_pitch_bend(McuFaderDb::Finite(15.0)), Ok(16383));

    assert!(McuFaderDb::from_f64(f64::NAN).is_err());
    assert!(McuFaderDb::from_f64(f64::INFINITY).is_err());
    assert_eq!(
        McuFaderDb::from_f64(f64::NEG_INFINITY),
        Ok(McuFaderDb::NegInf)
    );
    assert_eq!(McuFaderDb::NegInf.as_f64(), f64::NEG_INFINITY);
    assert_eq!(McuFaderDb::Finite(-6.0).as_f64(), -6.0);
    assert!(db_to_pitch_bend(McuFaderDb::Finite(f64::NAN)).is_err());

    let mut prev_db = -1000.0;
    for raw in (1u16..=16383).step_by(37) {
        let Ok(db) = pitch_bend_to_db(raw) else {
            assert!(false, "合法 14-bit 值转换 dB 失败");
            return;
        };
        let db_val = db.as_f64();
        assert!(db_val > prev_db);
        prev_db = db_val;

        let Ok(back) = db_to_pitch_bend(db) else {
            assert!(false, "dB 反向映射 14-bit 失败");
            return;
        };
        assert!(raw.abs_diff(back) <= 1);
    }

    assert_eq!(pitch_bend_to_normalized(0), Ok(0.0));
    assert_eq!(pitch_bend_to_normalized(16383), Ok(1.0));
    assert_eq!(normalized_to_pitch_bend(0.5), Ok(8192));
    assert!(normalized_to_pitch_bend(-0.1).is_err());
    assert!(normalized_to_pitch_bend(1.1).is_err());
    assert!(normalized_to_pitch_bend(f64::NAN).is_err());
}

#[test]
fn touch_latch_suppresses_feedback_loop_and_flushes_after_guard() {
    let Ok(touch_on) = encode_touch_midi(McuFaderTarget::Strip(2), true) else {
        assert!(false, "编码触摸按下事件失败");
        return;
    };
    assert_eq!(touch_on, [0x90, 0x6A, 0x7F]);
    assert_eq!(
        decode_touch_midi(touch_on),
        Ok((McuFaderTarget::Strip(2), true))
    );

    let Ok(touch_off) = encode_touch_midi(McuFaderTarget::Master, false) else {
        assert!(false, "编码主推子松手事件失败");
        return;
    };
    assert_eq!(touch_off, [0x90, 0x70, 0x00]);
    assert_eq!(
        decode_touch_midi(touch_off),
        Ok((McuFaderTarget::Master, false))
    );
    assert_eq!(
        decode_touch_midi([0x90, 0x67, 0x7F]),
        Err(McuSpecError::InvalidTouchNote { note: 0x67 })
    );

    let mut guard = TouchLatchGuard::new(TouchLatchMode::TouchSuppress, 50, true);
    assert_eq!(guard.mode(), TouchLatchMode::TouchSuppress);
    assert_eq!(guard.release_guard_ms(), 50);

    let target = McuFaderTarget::Strip(2);
    assert_eq!(guard.on_touch_event(target, true, 100), Ok(None));

    let Ok(suppressed) = guard.on_daw_fader_update(target, 11000, 110) else {
        assert!(false, "触摸期间处理 DAW 更新不应报错");
        return;
    };
    assert!(matches!(
        suppressed,
        MotorWritebackDecision::SuppressFeedbackLoop {
            held_value_14bit: 11000,
            ..
        }
    ));
    assert_eq!(guard.total_suppressed_writebacks(), 1);

    assert_eq!(guard.on_hardware_fader_move(target, 9000, 120), Ok(()));
    assert_eq!(guard.on_touch_event(target, false, 130), Ok(None));

    let Ok(still_guarded) = guard.on_daw_fader_update(target, 12288, 150) else {
        assert!(false, "防抖窗口内处理 DAW 更新不应报错");
        return;
    };
    assert!(matches!(
        still_guarded,
        MotorWritebackDecision::SuppressFeedbackLoop {
            held_value_14bit: 12288,
            ..
        }
    ));

    let Ok(not_yet) = guard.tick(179) else {
        assert!(false, "未到期 tick 不应报错");
        return;
    };
    assert!(not_yet.is_empty());

    let Ok(flushed) = guard.tick(180) else {
        assert!(false, "到期 tick 不应报错");
        return;
    };
    assert_eq!(flushed.len(), 1);
    assert!(matches!(
        flushed[0],
        MotorWritebackDecision::SendPitchBend {
            target: McuFaderTarget::Strip(2),
            value_14bit: 12288,
            ..
        }
    ));

    let Ok(noop) = guard.on_daw_fader_update(target, 12288, 200) else {
        assert!(false, "同值更新不应报错");
        return;
    };
    assert_eq!(noop, MotorWritebackDecision::NoOpUnchanged);

    assert_eq!(
        guard.tick(199),
        Err(McuSpecError::NonMonotonicTimestamp {
            previous_ms: 200,
            current_ms: 199,
        })
    );
}

#[test]
fn latch_hold_and_readonly_modes_behave_accurately() {
    let mut guard = TouchLatchGuard::new(TouchLatchMode::LatchHold, 0, false);
    let target = McuFaderTarget::Strip(0);
    assert_eq!(guard.on_touch_event(target, true, 10), Ok(None));
    assert_eq!(guard.on_touch_event(target, false, 20), Ok(None));

    let Ok(held) = guard.on_daw_fader_update(target, 7000, 30) else {
        assert!(false, "锁存模式更新不应失败");
        return;
    };
    assert!(matches!(
        held,
        MotorWritebackDecision::SuppressFeedbackLoop { .. }
    ));

    let Ok(Some(released_flush)) = guard.release_latch(target, 40) else {
        assert!(false, "解除锁存应立即补发挂起的电机位置");
        return;
    };
    assert!(matches!(
        released_flush,
        MotorWritebackDecision::SendPitchBend {
            value_14bit: 7000,
            ..
        }
    ));

    guard.set_mode(TouchLatchMode::ReadOnlyPassThrough);
    assert_eq!(guard.on_touch_event(target, true, 50), Ok(None));
    let Ok(passed) = guard.on_daw_fader_update(target, 8000, 60) else {
        assert!(false, "只读直通模式不应失败");
        return;
    };
    assert!(matches!(
        passed,
        MotorWritebackDecision::SendPitchBend {
            value_14bit: 8000,
            ..
        }
    ));
}

#[test]
fn lcd_56x2_diff_refresh_and_sysex_coalescing() {
    let mut lcd = McuLcdDiffEngine::new(McuUnitRole::Main, 8);
    assert_eq!(lcd.role(), McuUnitRole::Main);

    assert_eq!(
        lcd.write_strip_cell(0, 0, "Kick", LcdTextAlign::Left),
        Ok(())
    );
    assert_eq!(
        lcd.write_strip_cell(0, 1, "Snare", LcdTextAlign::Center),
        Ok(())
    );
    assert_eq!(
        lcd.write_strip_cell(1, 7, " 0.0 dB", LcdTextAlign::Right),
        Ok(())
    );
    assert_eq!(lcd.write_at(0, 20, "中文测试"), Ok(()));

    let Ok(row0) = lcd.read_target_row(0) else {
        assert!(false, "读取第 0 行目标缓冲失败");
        return;
    };
    assert_eq!(row0.len(), 56);
    assert!(row0.starts_with("Kick    Snare "));
    assert_eq!(&row0[20..24], "????");

    let Ok((packets, stats)) = lcd.flush_diff() else {
        assert!(false, "首次差分刷新失败");
        return;
    };
    assert_eq!(packets.len(), 2);
    assert!(stats.saved_wire_bytes > 0);

    for pkt in &packets {
        let Ok((role, offset, payload)) = decode_lcd_sysex(&pkt.sysex_bytes) else {
            assert!(false, "回环解码 LCD SysEx 失败");
            return;
        };
        assert_eq!(role, McuUnitRole::Main);
        assert_eq!(offset, pkt.offset);
        assert_eq!(payload.len(), pkt.payload_len);
    }

    let Ok(shadow0) = lcd.read_shadow_row(0) else {
        assert!(false, "读取影子缓冲失败");
        return;
    };
    assert_eq!(shadow0, row0);

    let Ok((empty_packets, empty_stats)) = lcd.flush_diff() else {
        assert!(false, "空差分刷新失败");
        return;
    };
    assert!(empty_packets.is_empty());
    assert_eq!(empty_stats.dirty_cell_count, 0);

    lcd.invalidate_all();
    let Ok((full_packets, full_stats)) = lcd.flush_diff() else {
        assert!(false, "全量强刷失败");
        return;
    };
    assert_eq!(full_packets.len(), 1);
    assert_eq!(full_packets[0].offset, 0);
    assert_eq!(full_packets[0].payload_len, 112);
    assert_eq!(full_stats.total_wire_bytes, 120);

    lcd.clear_target();
    let Ok((clear_packets, _)) = lcd.flush_diff() else {
        assert!(false, "清屏差分刷新失败");
        return;
    };
    assert!(!clear_packets.is_empty());

    assert!(encode_lcd_sysex(McuUnitRole::Extender, 112, b"A").is_err());
    assert!(encode_lcd_sysex(McuUnitRole::Extender, 0, b"").is_err());
    assert!(encode_lcd_sysex(McuUnitRole::Extender, 110, b"ABC").is_err());
    assert!(encode_lcd_sysex(McuUnitRole::Extender, 0, &[0x0A]).is_err());
    assert!(decode_lcd_sysex(&[0xF0, 0x00, 0xF7]).is_err());
    assert!(decode_lcd_sysex(&[0xF0, 0x00, 0x00, 0x66, 0x19, 0x12, 0x00, b'A', 0xF7]).is_err());
}

#[test]
fn controller_end_to_end_cascade_bank_paging_touch_and_lcd() {
    let Ok(topo) = McuCascadeTopology::new(vec![
        McuUnitSpec::extender(1, "左侧扩展器"),
        McuUnitSpec::main(2, "主控台"),
    ]) else {
        assert!(false, "双台级联拓扑构建失败");
        return;
    };
    let mut tracks = sample_tracks(20);
    tracks[0] = tracks[0].clone().with_pan_label("L 25%");

    let mut ctrl = McuFaderBankController::new(
        topo,
        tracks,
        McuPagingPolicy::ClampToWindow,
        TouchLatchMode::TouchSuppress,
    );
    assert_eq!(ctrl.topology().unit_count(), 2);
    assert_eq!(ctrl.tracks().len(), 20);
    assert_eq!(ctrl.master_db(), McuFaderDb::Finite(0.0));

    let Ok(initial_msgs) = ctrl.sync_visible_bank(10) else {
        assert!(false, "初始化同步可见 Bank 失败");
        return;
    };
    assert!(!initial_msgs.is_empty());

    let Ok(ext_row0) = ctrl.unit_lcd(1).and_then(|l| l.read_shadow_row(0)) else {
        assert!(false, "读取扩展器 LCD 第 0 行失败");
        return;
    };
    assert!(ext_row0.starts_with("Trk01  Trk02  "));

    let Ok(main_row0) = ctrl.unit_lcd(2).and_then(|l| l.read_shadow_row(0)) else {
        assert!(false, "读取主控台 LCD 第 0 行失败");
        return;
    };
    assert!(main_row0.starts_with("Trk09  Trk10  "));

    let Ok(touch_bytes) = encode_touch_midi(McuFaderTarget::Strip(0), true) else {
        assert!(false, "编码触摸消息失败");
        return;
    };
    let Ok((touch_actions, _)) = ctrl.handle_inbound(McuInboundEvent::HardwareTouch {
        unit_id: 2,
        midi_bytes: touch_bytes,
        now_ms: 20,
    }) else {
        assert!(false, "处理硬件触摸事件失败");
        return;
    };
    assert_eq!(
        touch_actions,
        vec![McuControllerAction::TouchStateUpdated {
            unit_id: 2,
            target: McuFaderTarget::Strip(0),
            touched: true,
        }]
    );

    let Ok((decision, daw_msgs)) = ctrl.apply_daw_track_db(8, McuFaderDb::Finite(-3.0), 30) else {
        assert!(false, "DAW 更新被触摸通道失败");
        return;
    };
    assert!(matches!(
        decision,
        MotorWritebackDecision::SuppressFeedbackLoop { .. }
    ));
    assert!(
        daw_msgs
            .iter()
            .all(|m| matches!(m, McuOutboundMessage::LcdSysEx { .. }))
    );

    let Ok(move_bytes) = encode_pitch_bend_midi(McuFaderTarget::Strip(0), 14336) else {
        assert!(false, "编码推子移动消息失败");
        return;
    };
    let Ok((move_actions, move_out)) = ctrl.handle_inbound(McuInboundEvent::HardwareFaderMove {
        unit_id: 2,
        midi_bytes: move_bytes,
        now_ms: 40,
    }) else {
        assert!(false, "处理推子移动事件失败");
        return;
    };
    assert_eq!(
        move_actions,
        vec![McuControllerAction::TrackFaderChanged {
            track_index: 8,
            fader_db: McuFaderDb::Finite(5.0),
            value_14bit: 14336,
        }]
    );
    assert!(!move_out.is_empty());

    let Ok(release_bytes) = encode_touch_midi(McuFaderTarget::Strip(0), false) else {
        assert!(false, "编码松手消息失败");
        return;
    };
    assert!(
        ctrl.handle_inbound(McuInboundEvent::HardwareTouch {
            unit_id: 2,
            midi_bytes: release_bytes,
            now_ms: 50,
        })
        .is_ok()
    );
    let Ok(catchup) = ctrl.tick(100) else {
        assert!(false, "时钟推进补发电机位置失败");
        return;
    };
    assert_eq!(catchup.len(), 1);
    assert!(matches!(
        catchup[0],
        McuOutboundMessage::MotorPitchBend {
            unit_id: 2,
            target: McuFaderTarget::Strip(0),
            ..
        }
    ));

    let Ok((bank_actions, bank_out)) =
        ctrl.handle_inbound(McuInboundEvent::BankRight { now_ms: 110 })
    else {
        assert!(false, "Bank 右翻失败");
        return;
    };
    assert_eq!(
        bank_actions,
        vec![McuControllerAction::BankOffsetChanged {
            previous_offset: 0,
            new_offset: 4,
        }]
    );
    assert_eq!(ctrl.bank_offset(), 4);
    assert!(!bank_out.is_empty());

    let Ok((ch_left_actions, _)) =
        ctrl.handle_inbound(McuInboundEvent::ChannelLeft { now_ms: 120 })
    else {
        assert!(false, "单通道左移失败");
        return;
    };
    assert_eq!(
        ch_left_actions,
        vec![McuControllerAction::BankOffsetChanged {
            previous_offset: 4,
            new_offset: 3,
        }]
    );

    let Ok((ch_right_actions, _)) =
        ctrl.handle_inbound(McuInboundEvent::ChannelRight { now_ms: 130 })
    else {
        assert!(false, "单通道右移失败");
        return;
    };
    assert_eq!(
        ch_right_actions,
        vec![McuControllerAction::BankOffsetChanged {
            previous_offset: 3,
            new_offset: 4,
        }]
    );

    let Ok((bank_left_actions, _)) = ctrl.handle_inbound(McuInboundEvent::BankLeft { now_ms: 140 })
    else {
        assert!(false, "Bank 左翻失败");
        return;
    };
    assert_eq!(
        bank_left_actions,
        vec![McuControllerAction::BankOffsetChanged {
            previous_offset: 4,
            new_offset: 0,
        }]
    );

    let Ok(ext_master_pb) = encode_pitch_bend_midi(McuFaderTarget::Master, 12288) else {
        assert!(false, "编码主推子消息失败");
        return;
    };
    assert_eq!(
        ctrl.handle_inbound(McuInboundEvent::HardwareFaderMove {
            unit_id: 1,
            midi_bytes: ext_master_pb,
            now_ms: 150,
        }),
        Err(McuSpecError::InvalidMasterOnExtender { unit_id: 1 })
    );
    let Ok((master_actions, _)) = ctrl.handle_inbound(McuInboundEvent::HardwareFaderMove {
        unit_id: 2,
        midi_bytes: ext_master_pb,
        now_ms: 160,
    }) else {
        assert!(false, "主控台主推子移动失败");
        return;
    };
    assert_eq!(
        master_actions,
        vec![McuControllerAction::MasterFaderChanged {
            fader_db: McuFaderDb::Finite(0.0),
            value_14bit: 12288,
        }]
    );

    let diag = ctrl.diagnostics();
    assert_eq!(diag.unit_count, 2);
    assert_eq!(diag.total_visible_strips, 16);
    assert_eq!(diag.total_tracks, 20);
    assert_eq!(diag.total_suppressed_writebacks, 1);
    assert!(diag.summary_zh.contains("防回写拦截 1 次"));
    assert!(ctrl.unit_touch_guard(2).is_ok());

    let Ok(single) = McuCascadeTopology::single_main(0) else {
        assert!(false, "单台主控拓扑构建失败");
        return;
    };
    let mut small_ctrl = McuFaderBankController::new(
        single,
        sample_tracks(2),
        McuPagingPolicy::ClampToWindow,
        TouchLatchMode::TouchSuppress,
    );
    let Ok(unmapped_pb) = encode_pitch_bend_midi(McuFaderTarget::Strip(5), 5000) else {
        assert!(false, "编码未映射通道消息失败");
        return;
    };
    let Ok((unmapped_actions, _)) = small_ctrl.handle_inbound(McuInboundEvent::HardwareFaderMove {
        unit_id: 0,
        midi_bytes: unmapped_pb,
        now_ms: 10,
    }) else {
        assert!(false, "未映射通道事件不应报错");
        return;
    };
    assert_eq!(
        unmapped_actions,
        vec![McuControllerAction::UnmappedStripIgnored {
            unit_id: 0,
            local_strip: 5,
        }]
    );
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = [
        McuSpecError::EmptyTopology,
        McuSpecError::DuplicateUnitId { unit_id: 1 },
        McuSpecError::MissingMainUnit,
        McuSpecError::MultipleMainUnits {
            first_id: 1,
            second_id: 2,
        },
        McuSpecError::UnknownUnitId { unit_id: 9 },
        McuSpecError::InvalidStripIndex { strip_index: 9 },
        McuSpecError::InvalidMasterOnExtender { unit_id: 1 },
        McuSpecError::InvalidPitchBendValue { value: 20000 },
        McuSpecError::InvalidMidiStatus { status: 0xC0 },
        McuSpecError::InvalidMidiDataByte { byte: 0xFF },
        McuSpecError::InvalidDbValue { value: f64::NAN },
        McuSpecError::InvalidNormalizedValue { value: 2.0 },
        McuSpecError::InvalidTouchNote { note: 0x10 },
        McuSpecError::InvalidLcdCoordinate { row: 3, col: 0 },
        McuSpecError::InvalidLcdSysex {
            reason: "测试原因".to_string(),
        },
        McuSpecError::NonMonotonicTimestamp {
            previous_ms: 100,
            current_ms: 50,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
