use super::{
    BufferHealthZone, DiagnosticFlag, FeedbackFixedPointFormat, FeedbackPllConfig,
    FeedbackPllState, IsochronousFeedbackPipeline, JitterBufferConfig, JitterBufferState,
    PipelineTickInput, PllLockState, Uac2BusSpeed, Uac2FeedbackEndpointConfig,
    Uac2FeedbackSpecError, Uac2FeedbackWord,
};

fn default_hs_48k_endpoint() -> Uac2FeedbackEndpointConfig {
    Uac2FeedbackEndpointConfig {
        bus_speed: Uac2BusSpeed::HighSpeed,
        nominal_sample_rate_hz: 48_000,
        b_refresh: 5,
        channel_count: 2,
        bytes_per_sample: 4,
        max_drift_ppm: 500.0,
        max_packet_jitter_us: 250.0,
    }
}

fn default_pll_config() -> FeedbackPllConfig {
    FeedbackPllConfig {
        loop_bandwidth_hz: 4.0,
        damping_factor: 0.85,
        lock_threshold_ppm: 5.0,
        lock_confirm_updates: 6,
        holdover_limit_updates: 4,
        max_step_ppm: 250.0,
    }
}

#[test]
fn test_q16_16_high_speed_encode_decode_accuracy() {
    let word_48k = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, 6.0) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(word_48k.format(), FeedbackFixedPointFormat::Q16_16);
    assert_eq!(word_48k.raw(), 0x0006_0000);
    let bytes = word_48k.to_le_bytes();
    assert_eq!(bytes, vec![0x00, 0x00, 0x06, 0x00]);
    let decoded = match Uac2FeedbackWord::decode_le_bytes(FeedbackFixedPointFormat::Q16_16, &bytes)
    {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(decoded, word_48k);
    assert!((decoded.effective_sample_rate_hz(Uac2BusSpeed::HighSpeed) - 48_000.0).abs() < 1e-6);
    assert!(decoded.drift_ppm(Uac2BusSpeed::HighSpeed, 48_000).abs() < 1e-6);

    let word_44k1 = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, 5.5125) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!((word_44k1.samples_per_interval() - 5.5125).abs() < 2e-5);
    assert!(word_44k1.drift_ppm(Uac2BusSpeed::HighSpeed, 44_100).abs() < 5.0);
}

#[test]
fn test_q10_14_full_speed_encode_decode_and_length_error() {
    let word = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q10_14, 44.1) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(word.format(), FeedbackFixedPointFormat::Q10_14);
    let bytes = word.to_le_bytes();
    assert_eq!(bytes.len(), 3);
    let decoded = match Uac2FeedbackWord::decode_le_bytes(FeedbackFixedPointFormat::Q10_14, &bytes)
    {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(decoded.raw(), word.raw());
    assert!((decoded.effective_sample_rate_hz(Uac2BusSpeed::FullSpeed) - 44_100.0).abs() < 1.0);

    let bad = Uac2FeedbackWord::decode_le_bytes(FeedbackFixedPointFormat::Q10_14, &[0x01, 0x02]);
    assert_eq!(
        bad,
        Err(Uac2FeedbackSpecError::InvalidFeedbackByteLength {
            expected: 3,
            actual: 2
        })
    );
    if let Err(err) = bad {
        assert!(err.to_string().contains("字节长度不匹配"));
    }

    let out_of_range = Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q10_14, -1.0);
    assert!(matches!(
        out_of_range,
        Err(Uac2FeedbackSpecError::FeedbackValueOutOfRange { .. })
    ));
}

#[test]
fn test_endpoint_config_validation_and_chinese_errors() {
    let mut cfg = default_hs_48k_endpoint();
    assert!(cfg.validate().is_ok());

    cfg.nominal_sample_rate_hz = 32_000;
    let err_rate = cfg.validate();
    assert!(matches!(
        err_rate,
        Err(Uac2FeedbackSpecError::UnsupportedSampleRate(32_000))
    ));
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("不支持的音频采样率"));
    }

    cfg = default_hs_48k_endpoint();
    cfg.b_refresh = 0;
    assert!(matches!(
        cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidRefreshExponent(0))
    ));

    cfg = default_hs_48k_endpoint();
    cfg.channel_count = 0;
    assert!(matches!(
        cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidChannelCount(0))
    ));

    cfg = default_hs_48k_endpoint();
    cfg.bytes_per_sample = 1;
    assert!(matches!(
        cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidBytesPerSample(1))
    ));

    cfg = default_hs_48k_endpoint();
    cfg.max_drift_ppm = 9_000.0;
    assert!(matches!(
        cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidDriftLimitPpm(_))
    ));

    cfg = default_hs_48k_endpoint();
    cfg.max_packet_jitter_us = -10.0;
    assert!(matches!(
        cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPacketJitterUs(_))
    ));
}

#[test]
fn test_packet_sizing_and_recommended_jitter_buffer() {
    let cfg = default_hs_48k_endpoint();
    assert_eq!(cfg.feedback_period_intervals(), 32);
    assert!((cfg.feedback_period_ms() - 4.0).abs() < 1e-9);
    assert!((cfg.nominal_samples_per_interval() - 6.0).abs() < 1e-9);
    assert_eq!(cfg.min_samples_per_packet(), 4);
    assert_eq!(cfg.max_samples_per_packet(), 8);
    assert_eq!(cfg.max_packet_size_bytes(), 64);

    let jb = match cfg.recommended_jitter_buffer_config() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(jb.validate().is_ok());
    assert!(jb.low_watermark_frames < jb.target_fill_frames);
    assert!(jb.target_fill_frames < jb.high_watermark_frames);
    assert!(jb.high_watermark_frames < jb.capacity_frames);
}

#[test]
fn test_pll_acquires_lock_on_positive_drift() {
    let ep = default_hs_48k_endpoint();
    let mut pll = match FeedbackPllState::new(ep.clone(), default_pll_config()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(pll.lock_state(), PllLockState::Acquiring);
    let target_ppm = 150.0;
    let samples_per_interval = 6.0 * (1.0 + target_ppm / 1_000_000.0);
    let word =
        match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, samples_per_interval) {
            Ok(w) => w,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };

    for _ in 0..80 {
        let rep = pll.observe_feedback_word(word);
        assert!(rep.accepted);
        assert!(rep.diagnostic_zh.contains("反馈更新已采纳"));
    }

    assert_eq!(pll.lock_state(), PllLockState::Locked);
    assert!((pll.estimated_drift_ppm() - target_ppm).abs() < 3.0);
    assert_eq!(pll.accepted_updates(), 80);
    assert_eq!(pll.rejected_updates(), 0);
}

#[test]
fn test_pll_negative_drift_and_fractional_packet_accumulator() {
    let ep = default_hs_48k_endpoint();
    let mut pll = match FeedbackPllState::new(ep.clone(), default_pll_config()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let target_ppm = -200.0;
    let samples_per_interval = 6.0 * (1.0 + target_ppm / 1_000_000.0);
    let word =
        match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, samples_per_interval) {
            Ok(w) => w,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    for _ in 0..100 {
        let rep = pll.observe_feedback_word(word);
        assert!(rep.accepted);
    }
    assert_eq!(pll.lock_state(), PllLockState::Locked);

    let mut total_frames: u64 = 0;
    let intervals: u64 = 8_000;
    for _ in 0..intervals {
        total_frames += u64::from(pll.schedule_packet_frames(0.0));
    }
    let expected = pll.effective_sample_rate_hz();
    assert!(((total_frames as f64) - expected).abs() <= 2.0);
}

#[test]
fn test_pll_rejects_outliers_enters_holdover_and_unlocked_then_recovers() {
    let ep = default_hs_48k_endpoint();
    let mut pll = match FeedbackPllState::new(ep.clone(), default_pll_config()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let nominal_word = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, 6.0) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    for _ in 0..15 {
        let _ = pll.observe_feedback_word(nominal_word);
    }
    assert_eq!(pll.lock_state(), PllLockState::Locked);

    let zero_word =
        match Uac2FeedbackWord::decode_le_bytes(FeedbackFixedPointFormat::Q16_16, &[0, 0, 0, 0]) {
            Ok(w) => w,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    let r1 = pll.observe_feedback_word(zero_word);
    assert!(!r1.accepted);
    assert_eq!(r1.lock_state, PllLockState::Holdover);
    assert!(r1.diagnostic_zh.contains("全零等时反馈字"));

    let extreme_word = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, 6.5) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let r2 = pll.observe_feedback_word(extreme_word);
    assert!(!r2.accepted);
    assert_eq!(r2.lock_state, PllLockState::Holdover);

    let r3 = pll.observe_missing_feedback();
    assert!(!r3.accepted);
    assert_eq!(r3.lock_state, PllLockState::Holdover);

    let r4 = pll.observe_missing_feedback();
    assert!(!r4.accepted);
    assert_eq!(r4.lock_state, PllLockState::Unlocked);
    assert_eq!(pll.rejected_updates(), 4);

    for _ in 0..12 {
        let rep = pll.observe_feedback_word(nominal_word);
        assert!(rep.accepted);
    }
    assert_eq!(pll.lock_state(), PllLockState::Locked);
}

#[test]
fn test_jitter_buffer_deadband_and_watermark_nudges() {
    let cfg = JitterBufferConfig {
        capacity_frames: 120,
        target_fill_frames: 60,
        low_watermark_frames: 30,
        high_watermark_frames: 90,
        deadband_frames: 4,
        max_nudge_ppm: 100.0,
    };
    let mut jb = match JitterBufferState::new(cfg) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(jb.config().capacity_frames, 120);
    let init_cmd = jb.evaluate_adjustment();
    assert_eq!(init_cmd.zone, BufferHealthZone::Nominal);
    assert!((init_cmd.ratio_nudge_ppm - 0.0).abs() < 1e-9);

    let cmd_deadband = jb.apply_interval_transfer(4, 6);
    assert_eq!(cmd_deadband.zone, BufferHealthZone::Nominal);
    assert!((cmd_deadband.ratio_nudge_ppm - 0.0).abs() < 1e-9);

    let cmd_low = jb.apply_interval_transfer(0, 35);
    assert_eq!(cmd_low.zone, BufferHealthZone::LowDrift);
    assert!(cmd_low.ratio_nudge_ppm > 0.0);

    let cmd_high = jb.apply_interval_transfer(85, 0);
    assert_eq!(cmd_high.zone, BufferHealthZone::OverrunRisk);
    assert!(cmd_high.ratio_nudge_ppm < 0.0);
}

#[test]
fn test_jitter_buffer_underrun_overrun_counters_and_zone_map() {
    let cfg = JitterBufferConfig {
        capacity_frames: 40,
        target_fill_frames: 20,
        low_watermark_frames: 10,
        high_watermark_frames: 30,
        deadband_frames: 2,
        max_nudge_ppm: 80.0,
    };
    let mut jb = match JitterBufferState::new(cfg) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let u_cmd = jb.apply_interval_transfer(0, 30);
    assert_eq!(u_cmd.zone, BufferHealthZone::UnderrunRisk);
    assert_eq!(jb.underrun_events(), 1);
    assert_eq!(jb.current_fill_frames(), 0);
    assert_eq!(jb.min_observed_fill(), 0);

    let o_cmd = jb.apply_interval_transfer(60, 0);
    assert_eq!(o_cmd.zone, BufferHealthZone::OverrunRisk);
    assert_eq!(jb.overrun_events(), 1);
    assert_eq!(jb.current_fill_frames(), 40);
    assert_eq!(jb.max_observed_fill(), 40);

    assert_eq!(
        jb.zone_ticks()
            .get(&BufferHealthZone::UnderrunRisk)
            .copied(),
        Some(1)
    );
    assert_eq!(
        jb.zone_ticks().get(&BufferHealthZone::OverrunRisk).copied(),
        Some(1)
    );
}

#[test]
fn test_high_speed_48k_end_to_end_pipeline_zero_xrun() {
    let ep = default_hs_48k_endpoint();
    let jb_cfg = match ep.recommended_jitter_buffer_config() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut pipeline =
        match IsochronousFeedbackPipeline::new(ep.clone(), default_pll_config(), jb_cfg) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    assert_eq!(pipeline.endpoint().nominal_sample_rate_hz, 48_000);

    let drift_ppm = 120.0;
    let device_rate = 6.0 * (1.0 + drift_ppm / 1_000_000.0);
    let fb_word = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q16_16, device_rate) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let fb_bytes = fb_word.to_le_bytes();
    let period = ep.feedback_period_intervals() as u64;
    let mut device_frac = 0.0_f64;

    for idx in 1..=3_200_u64 {
        device_frac += device_rate;
        let consumed = device_frac.floor() as u32;
        device_frac -= f64::from(consumed);
        let is_fb = idx % period == 0;
        let tick = match pipeline.process_interval(PipelineTickInput {
            feedback_packet_bytes: if is_fb { Some(&fb_bytes) } else { None },
            expect_feedback_this_interval: is_fb,
            device_consumed_frames: consumed,
        }) {
            Ok(t) => t,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
        assert!(tick.diagnostic_zh.contains("高速总线"));
        if is_fb {
            assert!(tick.pll_report.is_some());
        }
    }

    let summary = pipeline.audit_summary();
    assert_eq!(summary.lock_state, PllLockState::Locked);
    assert_eq!(summary.underrun_events, 0);
    assert_eq!(summary.overrun_events, 0);
    assert_eq!(summary.accepted_feedback_updates, 100);
    assert_eq!(summary.rejected_feedback_updates, 0);
    assert!((summary.estimated_drift_ppm - drift_ppm).abs() < 4.0);
    assert!(summary.verdict_zh.contains("零欠载零溢出"));
    assert_eq!(pipeline.pll().lock_state(), PllLockState::Locked);
    assert_eq!(pipeline.jitter_buffer().underrun_events(), 0);
}

#[test]
fn test_full_speed_44k1_pipeline_with_missed_feedback_packets() {
    let ep = Uac2FeedbackEndpointConfig {
        bus_speed: Uac2BusSpeed::FullSpeed,
        nominal_sample_rate_hz: 44_100,
        b_refresh: 3,
        channel_count: 2,
        bytes_per_sample: 3,
        max_drift_ppm: 400.0,
        max_packet_jitter_us: 500.0,
    };
    let jb_cfg = match ep.recommended_jitter_buffer_config() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut pipeline =
        match IsochronousFeedbackPipeline::new(ep.clone(), default_pll_config(), jb_cfg) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    let drift_ppm = -80.0;
    let device_rate = 44.1 * (1.0 + drift_ppm / 1_000_000.0);
    let fb_word = match Uac2FeedbackWord::encode(FeedbackFixedPointFormat::Q10_14, device_rate) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let fb_bytes = fb_word.to_le_bytes();
    let period = ep.feedback_period_intervals() as u64;
    let mut device_frac = 0.0_f64;

    for idx in 1..=800_u64 {
        device_frac += device_rate;
        let consumed = device_frac.floor() as u32;
        device_frac -= f64::from(consumed);
        let is_fb = idx % period == 0;
        let drop_this = idx == 400;
        let res = pipeline.process_interval(PipelineTickInput {
            feedback_packet_bytes: if is_fb && !drop_this {
                Some(&fb_bytes)
            } else {
                None
            },
            expect_feedback_this_interval: is_fb,
            device_consumed_frames: consumed,
        });
        assert!(res.is_ok());
    }

    let summary = pipeline.audit_summary();
    assert_eq!(summary.bus_speed, Uac2BusSpeed::FullSpeed);
    assert_eq!(summary.underrun_events, 0);
    assert_eq!(summary.overrun_events, 0);
    assert_eq!(summary.rejected_feedback_updates, 1);
    assert!(
        summary
            .diagnostic_flags
            .contains(&DiagnosticFlag::FeedbackPacketRejected)
    );
    assert!(
        summary
            .diagnostic_flags
            .contains(&DiagnosticFlag::PllHoldoverActive)
    );
    assert_eq!(
        DiagnosticFlag::PllHoldoverActive.label_zh(),
        "锁相环曾进入保持态"
    );
    assert_eq!(summary.lock_state, PllLockState::Locked);
}

#[test]
fn test_invalid_pll_and_jitter_buffer_configs_and_diagnostic_labels() {
    let mut pll_cfg = default_pll_config();
    pll_cfg.loop_bandwidth_hz = 0.0;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    pll_cfg = default_pll_config();
    pll_cfg.damping_factor = 0.1;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    pll_cfg = default_pll_config();
    pll_cfg.lock_threshold_ppm = 0.0;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    pll_cfg = default_pll_config();
    pll_cfg.lock_confirm_updates = 0;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    pll_cfg = default_pll_config();
    pll_cfg.holdover_limit_updates = 0;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    pll_cfg = default_pll_config();
    pll_cfg.max_step_ppm = -5.0;
    assert!(matches!(
        pll_cfg.validate(),
        Err(Uac2FeedbackSpecError::InvalidPllConfig(_))
    ));

    let bad_jb = JitterBufferConfig {
        capacity_frames: 4,
        target_fill_frames: 2,
        low_watermark_frames: 1,
        high_watermark_frames: 3,
        deadband_frames: 1,
        max_nudge_ppm: 50.0,
    };
    assert!(matches!(
        bad_jb.validate(),
        Err(Uac2FeedbackSpecError::InvalidJitterBufferConfig(_))
    ));

    let err_nf = Uac2FeedbackSpecError::NonFiniteObservation("测试非有限值".to_string());
    assert!(err_nf.to_string().contains("非有限数值"));
    assert_eq!(DiagnosticFlag::PllUnlocked.label_zh(), "锁相环曾发生失锁");
    assert_eq!(
        DiagnosticFlag::BufferUnderrunOccurred.label_zh(),
        "抖动缓冲发生欠载"
    );
    assert_eq!(
        DiagnosticFlag::BufferOverrunOccurred.label_zh(),
        "抖动缓冲发生溢出"
    );
    assert_eq!(
        DiagnosticFlag::HighClockDriftObserved.label_zh(),
        "观测到显著时钟漂移"
    );
    assert_eq!(
        DiagnosticFlag::FeedbackPacketRejected.label_zh(),
        "存在被拒反馈包"
    );
}
