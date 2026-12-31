use super::*;

#[test]
fn test_all_frame_rates_frame_index_roundtrip() -> Result<(), String> {
    for rate in FrameRate::all() {
        let samples: [u64; 6] = [
            0,
            1,
            1_798,
            1_800,
            DROP_FRAME_2997_PER_10_MIN,
            rate.frames_per_day() - 1,
        ];
        for idx in samples {
            let tc = SmpteTimecode::from_frame_index(idx, rate).map_err(|e| e.to_string())?;
            let back = tc.to_frame_index().map_err(|e| e.to_string())?;
            if back != idx {
                return Err(format!("帧率 {} 往返不一致: {idx} != {back}", rate.label()));
            }
            let text = tc.format_display();
            let parsed = SmpteTimecode::parse(&text, rate).map_err(|e| e.to_string())?;
            if parsed != tc {
                return Err(format!("时间码文本往返不一致: {text}"));
            }
        }
    }
    Ok(())
}

#[test]
fn test_drop_frame_2997_exact_boundaries() -> Result<(), String> {
    let tc_before =
        SmpteTimecode::new(0, 0, 59, 29, FrameRate::Fps2997Df).map_err(|e| e.to_string())?;
    let tc_after =
        SmpteTimecode::new(0, 1, 0, 2, FrameRate::Fps2997Df).map_err(|e| e.to_string())?;
    let i_before = tc_before.to_frame_index().map_err(|e| e.to_string())?;
    let i_after = tc_after.to_frame_index().map_err(|e| e.to_string())?;
    if i_before != 1_799 || i_after != 1_800 {
        return Err(format!("丢帧边界错误: {i_before}, {i_after}"));
    }

    let tc_ten =
        SmpteTimecode::new(0, 10, 0, 0, FrameRate::Fps2997Df).map_err(|e| e.to_string())?;
    let i_ten = tc_ten.to_frame_index().map_err(|e| e.to_string())?;
    if i_ten != DROP_FRAME_2997_PER_10_MIN {
        return Err(format!("10 分钟丢帧总数错误: {i_ten}"));
    }

    let tc_hour =
        SmpteTimecode::new(1, 0, 0, 0, FrameRate::Fps2997Df).map_err(|e| e.to_string())?;
    let i_hour = tc_hour.to_frame_index().map_err(|e| e.to_string())?;
    if i_hour != DROP_FRAME_2997_PER_HOUR {
        return Err(format!("1 小时丢帧总数错误: {i_hour}"));
    }

    let dropped_err = SmpteTimecode::new(0, 1, 0, 0, FrameRate::Fps2997Df);
    if !matches!(dropped_err, Err(SyncLockError::DroppedFrameNumber { .. })) {
        return Err("必须拒绝 00:01:00;00 非法丢帧编号".to_string());
    }
    let dropped_err2 = SmpteTimecode::new(0, 1, 0, 1, FrameRate::Fps2997Df);
    if !matches!(dropped_err2, Err(SyncLockError::DroppedFrameNumber { .. })) {
        return Err("必须拒绝 00:01:00;01 非法丢帧编号".to_string());
    }
    Ok(())
}

#[test]
fn test_drop_frame_full_day_bijection_sweep() -> Result<(), String> {
    let mut idx = 0u64;
    while idx < DROP_FRAME_2997_PER_DAY {
        let tc = SmpteTimecode::from_frame_index(idx, FrameRate::Fps2997Df)
            .map_err(|e| e.to_string())?;
        let back = tc.to_frame_index().map_err(|e| e.to_string())?;
        if back != idx {
            return Err(format!("全天双射失败: idx={idx}, back={back}"));
        }
        idx += 997;
    }
    Ok(())
}

#[test]
fn test_sample_position_and_cross_rate_conversion() -> Result<(), String> {
    let tc_24 = SmpteTimecode::new(0, 1, 0, 0, FrameRate::Fps24).map_err(|e| e.to_string())?;
    let pos_48k = tc_24
        .to_sample_position(48_000)
        .map_err(|e| e.to_string())?;
    if pos_48k != 2_880_000 {
        return Err(format!("24fps 1 分钟 @ 48kHz 采样位置错误: {pos_48k}"));
    }
    let back = SmpteTimecode::from_sample_position(pos_48k, 48_000, FrameRate::Fps24)
        .map_err(|e| e.to_string())?;
    if back != tc_24 {
        return Err("采样位置往返时间码不一致".to_string());
    }

    let tc_25 = tc_24
        .convert_frame_rate(FrameRate::Fps25)
        .map_err(|e| e.to_string())?;
    if tc_25 != SmpteTimecode::new(0, 1, 0, 0, FrameRate::Fps25).map_err(|e| e.to_string())? {
        return Err(format!("24 -> 25 转换异常: {}", tc_25.format_display()));
    }

    let err = tc_24.to_sample_position(0);
    if !matches!(err, Err(SyncLockError::InvalidSampleRate { .. })) {
        return Err("采样率 0 必须报错".to_string());
    }
    Ok(())
}

#[test]
fn test_ltc_frame_roundtrip_and_sync_word() -> Result<(), String> {
    let user_bits = [0x12, 0x34, 0x56, 0x78];
    for rate in FrameRate::all() {
        let tc = match rate {
            FrameRate::Fps2997Df => SmpteTimecode::new(12, 34, 56, 28, rate),
            _ => SmpteTimecode::new(12, 34, 56, 23, rate),
        }
        .map_err(|e| e.to_string())?;
        let ltc = LtcFrame::encode(tc, user_bits, true).map_err(|e| e.to_string())?;
        if ltc.sync_word() != LTC_SYNC_WORD {
            return Err("LTC 同步字不匹配".to_string());
        }
        let (decoded_tc, decoded_ub, cf) = ltc.decode(rate).map_err(|e| e.to_string())?;
        if decoded_tc != tc || decoded_ub != user_bits || !cf {
            return Err(format!("LTC 往返失败: rate={}", rate.label()));
        }
    }
    let mut bad = [0u8; 10];
    bad[8] = 0xAA;
    bad[9] = 0x55;
    if !matches!(
        LtcFrame::from_raw_bytes(bad),
        Err(SyncLockError::InvalidLtcSyncWord { .. })
    ) {
        return Err("非法 LTC 同步字必须被拒绝".to_string());
    }
    Ok(())
}

#[test]
fn test_mtc_quarter_frame_and_full_frame_sysex_roundtrip() -> Result<(), String> {
    for rate in FrameRate::all() {
        let prefer_23976 = rate == FrameRate::Fps23976;
        let tc = match rate {
            FrameRate::Fps2997Df => SmpteTimecode::new(5, 17, 42, 19, rate),
            _ => SmpteTimecode::new(5, 17, 42, 15, rate),
        }
        .map_err(|e| e.to_string())?;
        let qfs = encode_mtc_quarter_frames(tc).map_err(|e| e.to_string())?;
        let mut decoded_qfs = Vec::with_capacity(8);
        for qf in qfs {
            let bytes = qf.to_midi_bytes().map_err(|e| e.to_string())?;
            let back_qf = MtcQuarterFrame::from_midi_bytes(bytes).map_err(|e| e.to_string())?;
            decoded_qfs.push(back_qf);
        }
        let decoded_tc =
            decode_mtc_quarter_frames(&decoded_qfs, prefer_23976).map_err(|e| e.to_string())?;
        if decoded_tc != tc {
            return Err(format!("MTC 四分之一帧往返失败: {}", rate.label()));
        }

        let sysex = MtcFullFrameSysex::encode(tc, 0x7F).map_err(|e| e.to_string())?;
        let raw = sysex.raw_bytes();
        let parsed = MtcFullFrameSysex::from_bytes(raw).map_err(|e| e.to_string())?;
        let (dev_id, sysex_tc) = parsed.decode(prefer_23976).map_err(|e| e.to_string())?;
        if dev_id != 0x7F || sysex_tc != tc {
            return Err(format!("MTC 全帧 SysEx 往返失败: {}", rate.label()));
        }
    }
    let empty_err = decode_mtc_quarter_frames(&[], false);
    if !matches!(
        empty_err,
        Err(SyncLockError::InvalidMtcQuarterFrameCount { count: 0 })
    ) {
        return Err("MTC 四分之一帧数量错误必须被拒绝".to_string());
    }
    Ok(())
}

#[test]
fn test_lock_state_machine_full_lifecycle() -> Result<(), String> {
    let config = LockConfig {
        acquire_error_threshold_us: 200.0,
        acquire_stable_count: 3,
        lock_loss_threshold_us: 1_000.0,
        holdover_timeout_frames: 4,
        max_holdover_drift_ppm: 300.0,
    };
    let mut sm = LockPhaseStateMachine::new(config).map_err(|e| e.to_string())?;
    if sm.state() != LockState::Unlocked {
        return Err("初始状态应为 Unlocked".to_string());
    }

    let t1 = sm
        .update(LockObservation {
            signal_present: true,
            phase_error_us: 120.0,
            estimated_drift_ppm: 12.0,
            delta_frames: 1,
        })
        .map_err(|e| e.to_string())?;
    if sm.state() != LockState::Acquiring || t1.is_none() {
        return Err("首次收到信号应进入 Acquiring".to_string());
    }

    sm.update(LockObservation {
        signal_present: true,
        phase_error_us: 80.0,
        estimated_drift_ppm: 10.0,
        delta_frames: 1,
    })
    .map_err(|e| e.to_string())?;
    let t_lock = sm
        .update(LockObservation {
            signal_present: true,
            phase_error_us: 50.0,
            estimated_drift_ppm: 9.0,
            delta_frames: 1,
        })
        .map_err(|e| e.to_string())?;
    if sm.state() != LockState::Locked || t_lock.is_none() || sm.lock_entries() != 1 {
        return Err("连续稳定 3 帧后应进入 Locked".to_string());
    }

    sm.update(LockObservation {
        signal_present: false,
        phase_error_us: 0.0,
        estimated_drift_ppm: 9.0,
        delta_frames: 1,
    })
    .map_err(|e| e.to_string())?;
    if sm.state() != LockState::Holdover || sm.holdover_entries() != 1 {
        return Err("信号中断应进入 Holdover".to_string());
    }

    for _ in 0..4 {
        sm.update(LockObservation {
            signal_present: false,
            phase_error_us: 0.0,
            estimated_drift_ppm: 9.0,
            delta_frames: 1,
        })
        .map_err(|e| e.to_string())?;
    }
    if sm.state() != LockState::Unlocked || sm.loss_count() != 1 {
        return Err("Holdover 超时后应退回 Unlocked".to_string());
    }
    Ok(())
}

#[test]
fn test_clock_drift_estimator_and_smooth_catchup() -> Result<(), String> {
    let mut est = ClockDriftEstimator::new(8, 500.0).map_err(|e| e.to_string())?;
    for i in 0..8u64 {
        let remote = i * 1_000_000;
        let local = remote + i * 50;
        est.push(ClockSample {
            remote_time_us: remote,
            local_time_us: local,
        })
        .map_err(|e| e.to_string())?;
    }
    let drift = est.estimate().map_err(|e| e.to_string())?;
    if (drift.drift_ppm - 50.0).abs() > 1e-6 || drift.residual_rms_us > 1e-6 {
        return Err(format!("漂移估算不准确: {:?}", drift));
    }

    let mut ctrl = CatchUpController::new(CatchUpPolicy::default()).map_err(|e| e.to_string())?;
    let d_dead = ctrl
        .compute(LockState::Locked, 10.0, 50.0)
        .map_err(|e| e.to_string())?;
    if d_dead.mode != CatchUpMode::DeadbandHold {
        return Err("死区内应保持 DeadbandHold".to_string());
    }

    let d_slew = ctrl
        .compute(LockState::Locked, 400.0, 50.0)
        .map_err(|e| e.to_string())?;
    if d_slew.mode != CatchUpMode::SmoothSlew {
        return Err("中度误差应采用 SmoothSlew".to_string());
    }
    if d_slew.applied_correction_ppm > 25.0 + 1e-9 {
        return Err(format!(
            "单步斜率超过限速: {}",
            d_slew.applied_correction_ppm
        ));
    }

    let d_hold = ctrl
        .compute(LockState::Holdover, 0.0, 50.0)
        .map_err(|e| e.to_string())?;
    if d_hold.mode != CatchUpMode::HoldoverExtrapolate {
        return Err("保持模式应采用 HoldoverExtrapolate".to_string());
    }

    let d_snap = ctrl
        .compute(LockState::Acquiring, 30_000.0, 0.0)
        .map_err(|e| e.to_string())?;
    if d_snap.mode != CatchUpMode::HardSnap || ctrl.current_slew_ppm() != 0.0 {
        return Err("超大误差应触发 HardSnap 并清零斜率".to_string());
    }
    Ok(())
}

#[test]
fn test_deterministic_btreemap_and_fnv1a_digest() -> Result<(), String> {
    let tc = SmpteTimecode::new(1, 2, 3, 4, FrameRate::Fps2997Df).map_err(|e| e.to_string())?;
    let sm = LockPhaseStateMachine::new(LockConfig::default()).map_err(|e| e.to_string())?;
    let mut ctrl = CatchUpController::new(CatchUpPolicy::default()).map_err(|e| e.to_string())?;
    let decision = ctrl
        .compute(LockState::Locked, 0.0, 12.5)
        .map_err(|e| e.to_string())?;

    let snap_a =
        build_sync_audit_snapshot(tc, 48_000, &sm, 12.5, decision).map_err(|e| e.to_string())?;
    let snap_b =
        build_sync_audit_snapshot(tc, 48_000, &sm, 12.5, decision).map_err(|e| e.to_string())?;

    if !snap_a.verify() || snap_a.digest != snap_b.digest || snap_a.digest_hex != snap_b.digest_hex
    {
        return Err("FNV-1a 摘要必须确定性一致且通过自校验".to_string());
    }
    if fnv1a_64_bytes(b"") != FNV1A_64_OFFSET_BASIS {
        return Err("空字节 FNV-1a 哈希应等于 offset basis".to_string());
    }
    let mut tampered = snap_a.entries.clone();
    tampered.insert("timecode".to_string(), "01:02:03;05".to_string());
    if compute_btreemap_digest(&tampered) == snap_a.digest {
        return Err("篡改摘要条目必须导致 FNV-1a 哈希变化".to_string());
    }
    Ok(())
}

#[test]
fn test_chinese_error_messages() {
    let err = SyncLockError::InvalidSampleRate { sample_rate_hz: 0 };
    let msg = err.to_string();
    assert!(msg.contains("采样率"));
    let err2 = SyncLockError::DroppedFrameNumber {
        minute: 1,
        frame: 0,
    };
    assert!(err2.to_string().contains("丢帧"));
}
