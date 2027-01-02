use super::*;

#[test]
fn test_adat_smux2_and_smux4_channel_halving_mapping() {
    let mut controller = match OpticalChannelMuxController::new(
        OpticalPortMode::AdatLightpipe,
        OpticalSampleRate::Rate48000,
        OpticalClockSource::Internal,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化 ADAT 48kHz 控制器失败：{}", err);
            return;
        }
    };

    assert_eq!(
        controller.adat_mux_mode(),
        Some(AdatMuxMode::Standard1x),
        "48kHz 下 ADAT 应处于 1x 标准模式"
    );
    assert_eq!(
        controller.available_channel_count(),
        8,
        "ADAT 1x 标准模式应提供 8 个逻辑通道"
    );

    for ch in 1..=8u8 {
        let route_name = format!("总线输入_{ch}");
        let slots = match controller.bind_channel(ch, &route_name) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "绑定 ADAT 通道 {} 失败：{}", ch, err);
                return;
            }
        };
        assert_eq!(
            slots,
            vec![ch],
            "ADAT 1x 模式通道 {} 应一一映射物理槽位",
            ch
        );
    }

    let report_96k = match controller.set_sample_rate(OpticalSampleRate::Rate96000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "切换至 96kHz S/MUX2 失败：{}", err);
            return;
        }
    };

    assert_eq!(
        report_96k.adat_mux_mode,
        Some(AdatMuxMode::Smux2),
        "96kHz 应自动切换至 ADAT S/MUX2 模式"
    );
    assert_eq!(
        report_96k.available_channel_count, 4,
        "S/MUX2 模式下可用通道数应折半为 4"
    );
    assert_eq!(
        report_96k.active_mappings.get(&1),
        Some(&vec![1, 2]),
        "S/MUX2 逻辑通道 1 应占用物理槽位 1 与 2"
    );
    assert_eq!(
        report_96k.active_mappings.get(&4),
        Some(&vec![7, 8]),
        "S/MUX2 逻辑通道 4 应占用物理槽位 7 与 8"
    );
    assert_eq!(
        report_96k.degraded_channels,
        BTreeSet::from([5, 6, 7, 8]),
        "S/MUX2 下通道 5 至 8 必须标记为降级不可用"
    );
    assert_eq!(
        report_96k.alerts.len(),
        4,
        "从 8 通道降至 4 通道应产生 4 条降级告警"
    );
    assert!(
        report_96k.alerts[0].reason.contains("降级静默"),
        "降级告警文案应包含简体中文降级静默说明"
    );

    let report_192k = match controller.set_sample_rate(OpticalSampleRate::Rate192000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "切换至 192kHz S/MUX4 失败：{}", err);
            return;
        }
    };

    assert_eq!(
        report_192k.adat_mux_mode,
        Some(AdatMuxMode::Smux4),
        "192kHz 应自动切换至 ADAT S/MUX4 模式"
    );
    assert_eq!(
        report_192k.available_channel_count, 2,
        "S/MUX4 模式下可用通道数应再次折半为 2"
    );
    assert_eq!(
        report_192k.active_mappings.get(&1),
        Some(&vec![1, 2, 3, 4]),
        "S/MUX4 逻辑通道 1 应占用物理槽位 1 至 4"
    );
    assert_eq!(
        report_192k.active_mappings.get(&2),
        Some(&vec![5, 6, 7, 8]),
        "S/MUX4 逻辑通道 2 应占用物理槽位 5 至 8"
    );
    assert_eq!(
        report_192k.alerts.len(),
        2,
        "从 4 通道继续降至 2 通道应仅对新失活的通道 3 与 4 发出告警"
    );

    let report_back_48k = match controller.set_sample_rate(OpticalSampleRate::Rate48000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "切回 48kHz 失败：{}", err);
            return;
        }
    };
    assert_eq!(
        report_back_48k.restored_channels,
        BTreeSet::from([3, 4, 5, 6, 7, 8]),
        "采样率回落至 48kHz 后通道 3 至 8 应自动恢复活跃"
    );
    assert!(
        report_back_48k.degraded_channels.is_empty(),
        "恢复至 48kHz 后不应残留降级通道"
    );
}

#[test]
fn test_toslink_mode_switch_spdif_and_adat() {
    let mut controller = match OpticalChannelMuxController::new(
        OpticalPortMode::AdatLightpipe,
        OpticalSampleRate::Rate44100,
        OpticalClockSource::Internal,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化 ADAT 44.1kHz 控制器失败：{}", err);
            return;
        }
    };

    for ch in 1..=4u8 {
        let route_name = format!("鼓组通道_{ch}");
        assert!(
            controller.bind_channel(ch, &route_name).is_ok(),
            "绑定通道 {} 应当成功",
            ch
        );
    }

    let spdif_report = match controller.switch_port_mode(OpticalPortMode::Spdif) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "切换至 S/PDIF 模式失败：{}", err);
            return;
        }
    };
    assert_eq!(
        controller.port_mode(),
        OpticalPortMode::Spdif,
        "当前接口模式应更新为 S/PDIF"
    );
    assert_eq!(
        spdif_report.available_channel_count, 2,
        "S/PDIF 模式应固定提供 2 个通道"
    );
    assert_eq!(
        spdif_report.adat_mux_mode, None,
        "S/PDIF 模式下不应存在 ADAT 复用档位"
    );
    assert_eq!(
        spdif_report.degraded_channels,
        BTreeSet::from([3, 4]),
        "从 ADAT 切到 S/PDIF 时通道 3 与 4 应降级"
    );
    assert_eq!(spdif_report.alerts.len(), 2, "应为降级的 2 条通道生成告警");

    let rate_32k_spdif = controller.set_sample_rate(OpticalSampleRate::Rate32000);
    assert!(rate_32k_spdif.is_ok(), "S/PDIF 模式应支持 32kHz 采样率");

    let adat_32k_err = controller.switch_port_mode(OpticalPortMode::AdatLightpipe);
    assert!(
        matches!(
            adat_32k_err,
            Err(OpticalMuxError::UnsupportedSampleRate {
                mode: OpticalPortMode::AdatLightpipe,
                sample_rate: OpticalSampleRate::Rate32000,
            })
        ),
        "32kHz 下切换至 ADAT 模式必须被拦截"
    );
    if let Err(err) = adat_32k_err {
        assert!(
            err.to_string().contains("不支持采样率 32000 Hz"),
            "错误信息必须使用简体中文说明 32000 Hz 不被支持"
        );
    }
}

#[test]
fn test_sample_rate_and_channel_count_conflict_interception() {
    let mut controller = match OpticalChannelMuxController::new(
        OpticalPortMode::AdatLightpipe,
        OpticalSampleRate::Rate88200,
        OpticalClockSource::Internal,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化 ADAT 88.2kHz 控制器失败：{}", err);
            return;
        }
    };

    assert_eq!(
        controller.sample_rate().multiplier(),
        2,
        "88.2kHz 应属于 2 倍速采样率族"
    );
    assert!(
        controller.validate_requested_channels(4).is_ok(),
        "88.2kHz S/MUX2 允许申请 4 个通道"
    );

    let conflict = controller.validate_requested_channels(6);
    assert!(
        matches!(
            conflict,
            Err(OpticalMuxError::ChannelCountConflict {
                requested_channels: 6,
                available_channels: 4,
                ..
            })
        ),
        "88.2kHz S/MUX2 申请 6 通道必须触发通道数冲突"
    );
    if let Err(err) = conflict {
        assert!(
            err.to_string().contains("通道数冲突"),
            "冲突诊断文案必须为简体中文"
        );
    }

    let bind_conflict = controller.bind_channel(5, "超限人声轨");
    assert!(
        matches!(
            bind_conflict,
            Err(OpticalMuxError::ChannelCountConflict {
                requested_channels: 5,
                available_channels: 4,
                ..
            })
        ),
        "S/MUX2 模式下绑定逻辑通道 5 必须被拦截"
    );

    let out_of_range = controller.bind_channel(9, "非法通道");
    assert!(
        matches!(
            out_of_range,
            Err(OpticalMuxError::ChannelOutOfRange {
                logical_channel: 9,
                max_supported: 8,
            })
        ),
        "绑定逻辑通道 9 必须报越界错误"
    );

    let empty_id = controller.bind_channel(1, "   ");
    assert!(
        matches!(
            empty_id,
            Err(OpticalMuxError::EmptyRouteIdentifier { logical_channel: 1 })
        ),
        "空白路由标识必须被拦截"
    );
}

#[test]
fn test_iec60958_channel_status_roundtrip_consumer_and_professional() {
    let cases = [
        Iec60958ChannelStatus {
            usage: ChannelStatusUsage::Consumer,
            payload_kind: AudioPayloadKind::LinearPcm,
            pre_emphasis: PreEmphasisMode::None,
            scms: ScmsCopyProtection::Unrestricted,
            category_code: 0x01,
            source_number: 2,
            channel_number: 1,
            sample_rate: Some(OpticalSampleRate::Rate44100),
            clock_accuracy: ClockAccuracyLevel::Level2Normal,
            word_length: ChannelWordLength::Bit16,
        },
        Iec60958ChannelStatus {
            usage: ChannelStatusUsage::Consumer,
            payload_kind: AudioPayloadKind::LinearPcm,
            pre_emphasis: PreEmphasisMode::FiftyFifteenMicros,
            scms: ScmsCopyProtection::OriginalSingleCopy,
            category_code: 0x12,
            source_number: 5,
            channel_number: 2,
            sample_rate: Some(OpticalSampleRate::Rate96000),
            clock_accuracy: ClockAccuracyLevel::Level1High,
            word_length: ChannelWordLength::Bit24,
        },
        Iec60958ChannelStatus {
            usage: ChannelStatusUsage::Professional,
            payload_kind: AudioPayloadKind::NonLinearPcm,
            pre_emphasis: PreEmphasisMode::None,
            scms: ScmsCopyProtection::CopyProhibited,
            category_code: 0x00,
            source_number: 0,
            channel_number: 8,
            sample_rate: Some(OpticalSampleRate::Rate192000),
            clock_accuracy: ClockAccuracyLevel::Level3Variable,
            word_length: ChannelWordLength::Bit20,
        },
        Iec60958ChannelStatus {
            usage: ChannelStatusUsage::Professional,
            payload_kind: AudioPayloadKind::LinearPcm,
            pre_emphasis: PreEmphasisMode::FiftyFifteenMicros,
            scms: ScmsCopyProtection::UnrestrictedOriginal,
            category_code: 0x7F,
            source_number: 15,
            channel_number: 15,
            sample_rate: None,
            clock_accuracy: ClockAccuracyLevel::Level1High,
            word_length: ChannelWordLength::Bit22,
        },
    ];

    for (idx, status) in cases.iter().enumerate() {
        let encoded = match status.encode() {
            Ok(bytes) => bytes,
            Err(err) => {
                assert!(false, "用例 {} 编码通道状态位失败：{}", idx, err);
                return;
            }
        };
        let decoded = match Iec60958ChannelStatus::decode(encoded) {
            Ok(parsed) => parsed,
            Err(err) => {
                assert!(false, "用例 {} 解码通道状态位失败：{}", idx, err);
                return;
            }
        };
        assert_eq!(
            &decoded, status,
            "用例 {} 编解码往返结果必须与原始状态位完全一致",
            idx
        );
    }
}

#[test]
fn test_iec60958_channel_status_invalid_input_rejected() {
    let mut bad_category = Iec60958ChannelStatus::default_daw_pcm(OpticalSampleRate::Rate48000);
    bad_category.category_code = 0x80;
    assert!(
        matches!(
            bad_category.encode(),
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "超出 7 位的类别码必须编码失败"
    );

    let mut bad_source = Iec60958ChannelStatus::default_daw_pcm(OpticalSampleRate::Rate48000);
    bad_source.source_number = 16;
    assert!(
        matches!(
            bad_source.encode(),
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "超出 4 位的信号源编号必须编码失败"
    );

    let reserved_mode_err = Iec60958ChannelStatus::decode([0x40, 0x00, 0x00, 0x02, 0x0B]);
    assert!(
        matches!(
            reserved_mode_err,
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "非零状态位模式编码必须解码失败"
    );

    let reserved_emphasis_err = Iec60958ChannelStatus::decode([0x18, 0x00, 0x00, 0x02, 0x0B]);
    assert!(
        matches!(
            reserved_emphasis_err,
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "保留预加重编码必须解码失败"
    );

    let unknown_rate_err = Iec60958ChannelStatus::decode([0x00, 0x00, 0x00, 0x0F, 0x0B]);
    assert!(
        matches!(
            unknown_rate_err,
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "未知采样率编码必须解码失败"
    );

    let bad_word_len_err = Iec60958ChannelStatus::decode([0x00, 0x00, 0x00, 0x02, 0x0F]);
    assert!(
        matches!(
            bad_word_len_err,
            Err(OpticalMuxError::InvalidChannelStatusField { .. })
        ),
        "非法字长编码必须解码失败"
    );
}

#[test]
fn test_optical_clock_lock_acquisition_and_holdover_recovery() {
    let mut machine = OpticalClockLockMachine::new(
        OpticalClockSource::ExternalOpticalAdat,
        OpticalSampleRate::Rate48000,
        3,
        2,
        40,
    );

    assert_eq!(
        machine.source(),
        OpticalClockSource::ExternalOpticalAdat,
        "时钟源应记录为外部 ADAT 光纤时钟"
    );
    assert_eq!(
        machine.state(),
        OpticalClockLockState::Unlocked,
        "外部光纤时钟初始状态应为未锁定"
    );

    let good_sample = OpticalClockSample {
        carrier_present: true,
        detected_rate: Some(OpticalSampleRate::Rate48000),
        jitter_ppm: 12,
        crc_valid: true,
    };

    let t1 = machine.tick(good_sample);
    assert!(t1.output_muted, "捕获第 1 帧期间输出必须保持静音");
    assert_eq!(
        t1.current_state,
        OpticalClockLockState::Acquiring {
            stable_frames: 1,
            required_frames: 3,
        },
        "第 1 个有效帧应进入捕获状态 1/3"
    );

    let t2 = machine.tick(good_sample);
    assert!(t2.output_muted, "捕获第 2 帧期间输出必须保持静音");

    let t3 = machine.tick(good_sample);
    assert!(!t3.output_muted, "锁定完成后应解除静音");
    assert_eq!(
        t3.current_state,
        OpticalClockLockState::Locked {
            locked_rate: OpticalSampleRate::Rate48000,
            jitter_ppm: 12,
        },
        "连续 3 帧稳定后必须进入已锁定状态"
    );

    let transient_drop = OpticalClockSample {
        carrier_present: false,
        detected_rate: None,
        jitter_ppm: 0,
        crc_valid: false,
    };
    let t4 = machine.tick(transient_drop);
    assert!(!t4.output_muted, "单帧短暂保持期间不应立即切断输出");
    assert_eq!(
        t4.current_state,
        OpticalClockLockState::Holdover {
            last_locked_rate: OpticalSampleRate::Rate48000,
            missed_frames: 1,
            max_holdover_frames: 2,
        },
        "单帧失锁应进入保持状态 1/2"
    );

    let t5 = machine.tick(good_sample);
    assert!(!t5.output_muted, "保持期间载波恢复后应保持正常输出");
    assert!(
        matches!(t5.current_state, OpticalClockLockState::Locked { .. }),
        "保持超时前收到有效帧必须恢复锁定"
    );
    assert!(
        t5.diagnostics[0].contains("恢复锁定"),
        "恢复诊断文案必须使用简体中文"
    );
}

#[test]
fn test_optical_clock_loss_of_lock_fault_and_reset() {
    let mut controller = match OpticalChannelMuxController::new(
        OpticalPortMode::Spdif,
        OpticalSampleRate::Rate96000,
        OpticalClockSource::ExternalOpticalSpdif,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化 S/PDIF 96kHz 控制器失败：{}", err);
            return;
        }
    };

    let good_sample = OpticalClockSample {
        carrier_present: true,
        detected_rate: Some(OpticalSampleRate::Rate96000),
        jitter_ppm: 10,
        crc_valid: true,
    };
    for _ in 0..3 {
        let _ = controller.process_clock_sample(good_sample);
    }

    let lost_sample = OpticalClockSample {
        carrier_present: false,
        detected_rate: None,
        jitter_ppm: 0,
        crc_valid: false,
    };
    let hold = controller.process_clock_sample(lost_sample);
    assert!(
        matches!(hold.current_state, OpticalClockLockState::Holdover { .. }),
        "首次失锁应进入保持状态"
    );

    let fault = controller.process_clock_sample(lost_sample);
    assert!(fault.output_muted, "持续失锁超时后必须触发静音保护");
    assert_eq!(
        fault.current_state,
        OpticalClockLockState::Faulted {
            reason: OpticalClockFault::SignalLoss,
        },
        "持续失锁达到保持上限必须进入信号丢失故障态"
    );
    assert!(
        fault.diagnostics[0].contains("光纤载波信号持续丢失"),
        "故障诊断必须明确指出光纤载波信号持续丢失"
    );

    let stuck = controller.process_clock_sample(good_sample);
    assert!(
        matches!(stuck.current_state, OpticalClockLockState::Faulted { .. }),
        "未复位前即使载波返回也应维持故障锁存保护"
    );

    controller.reset_clock_lock();
    let snap = match controller.snapshot() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "读取控制器快照失败：{}", err);
            return;
        }
    };
    assert_eq!(
        snap.clock_state,
        OpticalClockLockState::Unlocked,
        "复位后外部光纤时钟应回到未锁定态以重新捕获"
    );
}

#[test]
fn test_optical_clock_rate_mismatch_and_controller_snapshot() {
    let mut controller = match OpticalChannelMuxController::new(
        OpticalPortMode::AdatLightpipe,
        OpticalSampleRate::Rate96000,
        OpticalClockSource::ExternalOpticalAdat,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败：{}", err);
            return;
        }
    };

    assert!(
        controller.bind_channel(1, "主唱话放").is_ok(),
        "绑定通道 1 应成功"
    );
    assert!(
        controller.bind_channel(2, "合成器左").is_ok(),
        "绑定通道 2 应成功"
    );

    let mut custom_status = Iec60958ChannelStatus::default_daw_pcm(OpticalSampleRate::Rate96000);
    custom_status.usage = ChannelStatusUsage::Professional;
    custom_status.word_length = ChannelWordLength::Bit24;
    let encoded_status = match controller.update_channel_status(custom_status) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "更新通道状态位失败：{}", err);
            return;
        }
    };

    let good_96k = OpticalClockSample {
        carrier_present: true,
        detected_rate: Some(OpticalSampleRate::Rate96000),
        jitter_ppm: 18,
        crc_valid: true,
    };
    for _ in 0..3 {
        let _ = controller.process_clock_sample(good_96k);
    }

    let mismatch_sample = OpticalClockSample {
        carrier_present: true,
        detected_rate: Some(OpticalSampleRate::Rate48000),
        jitter_ppm: 15,
        crc_valid: true,
    };
    let mismatch_transition = controller.process_clock_sample(mismatch_sample);
    assert!(
        mismatch_transition.output_muted,
        "外部采样率突变失配必须立即静音保护"
    );
    assert_eq!(
        mismatch_transition.current_state,
        OpticalClockLockState::Faulted {
            reason: OpticalClockFault::SampleRateMismatch {
                configured: OpticalSampleRate::Rate96000,
                detected: OpticalSampleRate::Rate48000,
            },
        },
        "采样率失配必须进入失配故障态"
    );
    assert!(
        mismatch_transition.diagnostics[0].contains("外部光纤采样率失配"),
        "采样率失配诊断信息必须使用简体中文"
    );

    let snap = match controller.snapshot() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "生成快照失败：{}", err);
            return;
        }
    };
    assert_eq!(snap.active_route_count, 2, "快照应统计到 2 条活跃路由");
    assert_eq!(snap.degraded_route_count, 0, "快照应统计到 0 条降级路由");
    assert_eq!(
        snap.encoded_channel_status, encoded_status,
        "快照中的状态位字节必须与最新编码一致"
    );
    assert_eq!(
        controller.route_bindings().len(),
        2,
        "路由绑定表应保留 2 条通道记录"
    );
}
