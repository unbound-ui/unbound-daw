use super::{
    AlertKind, AlertSeverity, CatchUpMode, JitterGrade, LockLossPolicy, MidiClockPllSynchronizer,
    MidiSyncMessage, OutlierReason, PllSyncConfig, SyncError, SyncLockState, TransportState,
    bpm_to_period_us, period_us_to_bpm,
};

fn build_sync(config: PllSyncConfig) -> MidiClockPllSynchronizer {
    match MidiClockPllSynchronizer::new(config) {
        Ok(sync) => sync,
        Err(err) => {
            assert!(false, "初始化同步器失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_bounds_in_chinese() {
    let mut bad_bpm = PllSyncConfig::default();
    bad_bpm.initial_bpm = 900.0;
    let err = MidiClockPllSynchronizer::new(bad_bpm).err();
    assert!(matches!(err, Some(SyncError::InvalidConfig(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("同步配置无效"));
    }

    let mut bad_bw = PllSyncConfig::default();
    bad_bw.loop_bandwidth_hz = 0.01;
    assert!(MidiClockPllSynchronizer::new(bad_bw).is_err());

    let mut bad_damping = PllSyncConfig::default();
    bad_damping.damping_ratio = 3.0;
    assert!(MidiClockPllSynchronizer::new(bad_damping).is_err());

    let mut bad_history = PllSyncConfig::default();
    bad_history.max_alert_history = 0;
    assert!(MidiClockPllSynchronizer::new(bad_history).is_err());
}

#[test]
fn midi_byte_decoding_and_spp_conversion() {
    assert_eq!(
        MidiSyncMessage::from_bytes(&[0xF8]),
        Ok(MidiSyncMessage::TimingClock)
    );
    assert_eq!(
        MidiSyncMessage::from_bytes(&[0xFA]),
        Ok(MidiSyncMessage::Start)
    );
    assert_eq!(
        MidiSyncMessage::from_bytes(&[0xFB]),
        Ok(MidiSyncMessage::Continue)
    );
    assert_eq!(
        MidiSyncMessage::from_bytes(&[0xFC]),
        Ok(MidiSyncMessage::Stop)
    );
    assert_eq!(
        MidiSyncMessage::from_bytes(&[0xF2, 0x04, 0x01]),
        Ok(MidiSyncMessage::SongPositionPointer {
            lsb: 0x04,
            msb: 0x01
        })
    );
    assert_eq!(MidiSyncMessage::spp_sixteenths(0x04, 0x01), Ok(132));
    assert_eq!(MidiSyncMessage::spp_to_ticks(0x04, 0x01), Ok(792));

    let empty_err = MidiSyncMessage::from_bytes(&[]).err();
    assert!(matches!(empty_err, Some(SyncError::InvalidMidiByte(_))));
    let short_spp = MidiSyncMessage::from_bytes(&[0xF2, 0x01]).err();
    assert!(matches!(short_spp, Some(SyncError::InvalidMidiByte(_))));
    let high_bit_spp = MidiSyncMessage::from_bytes(&[0xF2, 0x80, 0x00]).err();
    assert!(matches!(high_bit_spp, Some(SyncError::InvalidMidiByte(_))));
    let unknown_status = MidiSyncMessage::from_bytes(&[0x90, 0x3C, 0x64]).err();
    assert!(matches!(
        unknown_status,
        Some(SyncError::InvalidMidiByte(_))
    ));
}

#[test]
fn pll_converges_smoothly_under_usb_jitter() {
    let mut cfg = PllSyncConfig::default();
    cfg.initial_bpm = 115.0;
    let mut sync = build_sync(cfg);
    assert_eq!(sync.config().initial_bpm, 115.0);
    assert_eq!(sync.lock_state(), SyncLockState::Unlocked);

    let target_bpm = 128.0;
    let true_period = bpm_to_period_us(target_bpm);
    let jitter_pattern: [i64; 8] = [-380, 420, -290, 310, -450, 260, -180, 330];

    let start_res = sync.handle_raw_bytes(&[0xFA], 0);
    assert!(start_res.is_ok());
    assert_eq!(sync.transport_state(), TransportState::ArmedStart);

    for idx in 0..96u64 {
        let base_ts = (idx as f64) * true_period;
        let jitter = jitter_pattern[(idx as usize) % jitter_pattern.len()] as f64;
        let ts_us = (base_ts + jitter).max(0.0) as u64 + 10_000;
        let outcome = match sync.handle_raw_bytes(&[0xF8], ts_us) {
            Ok(Some(v)) => v,
            _ => {
                assert!(false, "时钟脉冲处理应返回有效结果");
                return;
            }
        };
        assert!(outcome.accepted);
        assert_eq!(outcome.outlier_reason, None);
    }

    assert_eq!(sync.lock_state(), SyncLockState::Locked);
    assert_eq!(sync.transport_state(), TransportState::Running);
    let diff_bpm = (sync.filtered_bpm() - target_bpm).abs();
    assert!(diff_bpm < 0.8, "收敛后速度偏差过大：{}", diff_bpm);
    assert!((sync.filtered_period_us() - true_period).abs() < 200.0);

    let snap = sync.diagnostics_snapshot();
    assert_eq!(snap.lock_state, SyncLockState::Locked);
    assert!(snap.active_alert_kinds.contains(&AlertKind::LockAcquired));
    assert_eq!(snap.jitter.rejected_outliers, 0);
    assert!(
        snap.jitter.grade == JitterGrade::StudioTight
            || snap.jitter.grade == JitterGrade::Acceptable
    );
    assert!(snap.summary.contains("平滑速度"));
}

#[test]
fn outlier_usb_burst_and_spike_are_rejected_without_destabilizing_bpm() {
    let mut sync = build_sync(PllSyncConfig::default());
    let period = bpm_to_period_us(120.0);
    let mut ts = 100_000u64;

    assert!(sync.handle_message(MidiSyncMessage::Start, ts).is_ok());
    for _ in 0..24 {
        assert!(
            sync.handle_message(MidiSyncMessage::TimingClock, ts)
                .is_ok()
        );
        ts += period as u64;
    }
    assert_eq!(sync.lock_state(), SyncLockState::Locked);
    let locked_bpm = sync.filtered_bpm();

    let burst_ts = ts - (period as u64) + 1_200;
    let burst_outcome = match sync.handle_message(MidiSyncMessage::TimingClock, burst_ts) {
        Ok(Some(v)) => v,
        _ => {
            assert!(false, "突发离群脉冲应返回拦截结果");
            return;
        }
    };
    assert!(!burst_outcome.accepted);
    assert_eq!(
        burst_outcome.outlier_reason,
        Some(OutlierReason::UsbBurstTooClose)
    );
    assert!((sync.filtered_bpm() - locked_bpm).abs() < 0.01);

    let spike_ts = ts + ((period * 2.2) as u64);
    let spike_outcome = match sync.handle_message(MidiSyncMessage::TimingClock, spike_ts) {
        Ok(Some(v)) => v,
        _ => {
            assert!(false, "延迟尖峰脉冲应返回拦截结果");
            return;
        }
    };
    assert!(!spike_outcome.accepted);
    assert_eq!(
        spike_outcome.outlier_reason,
        Some(OutlierReason::DelayedSpike)
    );

    let backwards_err = sync.handle_message(MidiSyncMessage::TimingClock, spike_ts - 10);
    assert!(matches!(backwards_err, Err(SyncError::InvalidTimestamp(_))));

    let snap = sync.diagnostics_snapshot();
    assert_eq!(snap.jitter.rejected_outliers, 3);
    assert_eq!(
        snap.jitter
            .outlier_breakdown
            .get(&OutlierReason::UsbBurstTooClose),
        Some(&1)
    );
    assert_eq!(
        snap.jitter
            .outlier_breakdown
            .get(&OutlierReason::DelayedSpike),
        Some(&1)
    );
    assert_eq!(
        snap.jitter
            .outlier_breakdown
            .get(&OutlierReason::NonMonotonicTimestamp),
        Some(&1)
    );
}

#[test]
fn spp_transport_smooth_slew_and_crossfade_jump_catch_up() {
    let mut sync = build_sync(PllSyncConfig::default());
    let period = bpm_to_period_us(120.0);
    let period_u64 = period as u64;

    assert!(
        sync.handle_message(
            MidiSyncMessage::SongPositionPointer { lsb: 4, msb: 0 },
            1_000
        )
        .is_ok()
    );
    assert!((sync.song_position_ticks() - 24.0).abs() < 0.001);
    assert!((sync.song_position_beats() - 1.0).abs() < 0.001);

    assert!(
        sync.handle_message(MidiSyncMessage::Continue, 2_000)
            .is_ok()
    );
    assert_eq!(sync.transport_state(), TransportState::ArmedContinue);
    assert!(
        sync.handle_message(MidiSyncMessage::TimingClock, 3_000)
            .is_ok()
    );
    assert_eq!(sync.transport_state(), TransportState::Running);

    assert!(
        sync.handle_message(
            MidiSyncMessage::SongPositionPointer { lsb: 5, msb: 0 },
            3_500
        )
        .is_ok()
    );
    let snap_mid = sync.diagnostics_snapshot();
    assert_eq!(snap_mid.catch_up.mode, CatchUpMode::SmoothSlew);
    assert!(snap_mid.catch_up.active_rate_ratio > 1.0);

    let mut block_start = 4_000u64;
    let mut next_clock_ts = 3_000u64 + period_u64;
    let block_len = 20_000u64;
    for _ in 0..160 {
        let block_end = block_start + block_len;
        while next_clock_ts <= block_end {
            assert!(
                sync.handle_message(MidiSyncMessage::TimingClock, next_clock_ts)
                    .is_ok()
            );
            next_clock_ts += period_u64;
        }
        let plan = match sync.advance_audio_block(block_start, block_end) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "音频块推进失败：{}", err);
                return;
            }
        };
        assert!(plan.end_tick > plan.start_tick);
        assert!(plan.end_beat > plan.start_beat);
        assert!(plan.tempo_ratio <= 1.0501);
        block_start = block_end;
        if plan.catch_up_mode == CatchUpMode::Aligned {
            break;
        }
    }
    assert_eq!(
        sync.diagnostics_snapshot().catch_up.mode,
        CatchUpMode::Aligned
    );
    assert_eq!(sync.diagnostics_snapshot().catch_up.completed_catch_ups, 1);

    assert!(
        sync.handle_message(
            MidiSyncMessage::SongPositionPointer { lsb: 40, msb: 0 },
            block_start + 100
        )
        .is_ok()
    );
    let jump_plan = match sync.advance_audio_block(block_start, block_start + 6_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "交叉淡化推进失败：{}", err);
            return;
        }
    };
    assert!(jump_plan.crossfade_active);
    assert_eq!(jump_plan.catch_up_mode, CatchUpMode::CrossfadeJump);

    let after_fade = match sync.advance_audio_block(block_start + 6_000, block_start + 20_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "交叉淡化收尾失败：{}", err);
            return;
        }
    };
    assert_eq!(after_fade.catch_up_mode, CatchUpMode::Aligned);

    assert!(
        sync.handle_message(MidiSyncMessage::Stop, block_start + 21_000)
            .is_ok()
    );
    assert_eq!(sync.transport_state(), TransportState::Stopped);
    assert!((period_us_to_bpm(period) - 120.0).abs() < 0.001);
}

#[test]
fn flywheel_maintenance_recovery_and_sync_loss_alerting() {
    let mut cfg = PllSyncConfig::default();
    cfg.flywheel_max_duration_us = 200_000;
    cfg.lock_loss_policy = LockLossPolicy::GracefulFadeStop;
    let mut sync = build_sync(cfg);
    let period = bpm_to_period_us(120.0) as u64;
    let mut ts = 10_000u64;

    assert!(sync.handle_message(MidiSyncMessage::Start, ts).is_ok());
    for _ in 0..16 {
        assert!(
            sync.handle_message(MidiSyncMessage::TimingClock, ts)
                .is_ok()
        );
        ts += period;
    }
    assert_eq!(sync.lock_state(), SyncLockState::Locked);

    let flywheel_end = ts + (period * 4);
    let fw_plan = match sync.advance_audio_block(ts, flywheel_end) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "惯性飞轮推进失败：{}", err);
            return;
        }
    };
    assert_eq!(fw_plan.lock_state, SyncLockState::Flywheel);
    assert_eq!(fw_plan.transport_state, TransportState::Running);
    assert!(!fw_plan.fade_out_recommended);
    assert!(
        sync.diagnostics_snapshot()
            .active_alert_kinds
            .contains(&AlertKind::FlywheelEntered)
    );

    let recover_ts = flywheel_end + period;
    let rec = match sync.handle_message(MidiSyncMessage::TimingClock, recover_ts) {
        Ok(Some(v)) => v,
        _ => {
            assert!(false, "飞轮恢复脉冲处理失败");
            return;
        }
    };
    assert!(rec.accepted);
    assert_eq!(rec.lock_state, SyncLockState::Acquiring);
    assert!(
        sync.diagnostics_snapshot()
            .active_alert_kinds
            .contains(&AlertKind::FlywheelRecovered)
    );

    let loss_block_1 = recover_ts + (period * 4);
    assert!(sync.advance_audio_block(recover_ts, loss_block_1).is_ok());
    assert_eq!(sync.lock_state(), SyncLockState::Flywheel);

    let loss_block_2 = loss_block_1 + 250_000;
    let lost_plan = match sync.advance_audio_block(loss_block_1, loss_block_2) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "失锁超时推进失败：{}", err);
            return;
        }
    };
    assert_eq!(lost_plan.lock_state, SyncLockState::Lost);
    assert!(lost_plan.fade_out_recommended);
    assert_eq!(lost_plan.transport_state, TransportState::Stopped);

    let snap = sync.diagnostics_snapshot();
    assert!(snap.active_alert_kinds.contains(&AlertKind::SyncLost));
    assert!(snap.recent_alerts.iter().any(|a| {
        a.kind == AlertKind::SyncLost
            && a.severity == AlertSeverity::Critical
            && a.message.contains("失锁")
    }));

    let bad_window = sync.advance_audio_block(loss_block_2, loss_block_2);
    assert!(matches!(bad_window, Err(SyncError::InvalidAudioWindow(_))));
}

#[test]
fn sudden_tempo_step_reacquires_after_consecutive_outliers() {
    let mut cfg = PllSyncConfig::default();
    cfg.initial_bpm = 100.0;
    cfg.reacquire_outlier_threshold = 4;
    let mut sync = build_sync(cfg);
    let slow_period = bpm_to_period_us(100.0) as u64;
    let fast_period = bpm_to_period_us(180.0) as u64;
    let mut ts = 50_000u64;

    assert!(sync.handle_message(MidiSyncMessage::Start, ts).is_ok());
    for _ in 0..16 {
        assert!(
            sync.handle_message(MidiSyncMessage::TimingClock, ts)
                .is_ok()
        );
        ts += slow_period;
    }
    assert_eq!(sync.lock_state(), SyncLockState::Locked);

    let mut step_ts = ts - slow_period;
    for _ in 0..4 {
        step_ts += fast_period;
        assert!(
            sync.handle_message(MidiSyncMessage::TimingClock, step_ts)
                .is_ok()
        );
    }
    let snap = sync.diagnostics_snapshot();
    assert!(
        snap.active_alert_kinds
            .contains(&AlertKind::TempoStepReacquire)
    );
    assert!((sync.filtered_bpm() - 180.0).abs() < 1.0);
}
