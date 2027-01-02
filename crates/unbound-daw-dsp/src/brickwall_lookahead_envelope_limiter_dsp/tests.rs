use super::*;

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_math_helpers_db_roundtrip() {
    let levels = [-24.0f32, -12.0, -6.0, -0.3, 0.0, 6.0, 18.0];
    for db in levels {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(approx_eq(db, back, 1.0e-3), "分贝与线性往返换算误差超限");
    }
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-5), "零分贝应等于一");
    assert!(
        approx_eq(db_to_linear(-6.0206), 0.5, 1.0e-3),
        "负六点零二分贝应接近零点五"
    );
    assert!(approx_eq(exp_f32(0.0), 1.0, 1.0e-6), "零次幂应等于一");
    assert!(approx_eq(ln_f32(1.0), 0.0, 1.0e-6), "一的自然对数应为零");
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let default_cfg = BrickwallLimiterConfig::default();
    assert!(default_cfg.validate().is_ok(), "默认配置必须有效");
    assert_eq!(
        BrickwallLimiterConfig::max_lookahead_capacity(),
        512,
        "最大前瞻容量应为五百一十二"
    );

    let mut bad_sr = default_cfg;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_sr).err(),
        Some(LimiterError::InvalidSampleRate)
    );
    assert_eq!(
        LimiterError::InvalidSampleRate.message(),
        "采样率无效或超出支持范围"
    );

    let mut bad_ceil = default_cfg;
    bad_ceil.ceiling_db = 1.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_ceil).err(),
        Some(LimiterError::InvalidCeilingDb)
    );

    let mut bad_thresh = default_cfg;
    bad_thresh.ceiling_db = -2.0;
    bad_thresh.threshold_db = -1.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_thresh).err(),
        Some(LimiterError::InvalidThresholdDb)
    );

    let mut bad_gain = default_cfg;
    bad_gain.input_gain_db = 40.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_gain).err(),
        Some(LimiterError::InvalidInputGainDb)
    );

    let mut bad_lookahead = default_cfg;
    bad_lookahead.sample_rate_hz = 96_000.0;
    bad_lookahead.lookahead_ms = 8.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_lookahead).err(),
        Some(LimiterError::InvalidLookaheadMs)
    );

    let mut bad_rel = default_cfg;
    bad_rel.fast_release_ms = 80.0;
    bad_rel.slow_release_ms = 50.0;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_rel).err(),
        Some(LimiterError::InvalidReleaseMs)
    );

    let mut bad_link = default_cfg;
    bad_link.stereo_link = 1.5;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_link).err(),
        Some(LimiterError::InvalidStereoLink)
    );

    let mut bad_adapt = default_cfg;
    bad_adapt.adaptive_sensitivity = -0.1;
    assert_eq!(
        BrickwallLookaheadLimiter::new(bad_adapt).err(),
        Some(LimiterError::InvalidAdaptiveSensitivity)
    );
}

#[test]
fn test_monotonic_peak_queue_sliding_window() {
    let mut queue = MonotonicPeakQueue::new(4);
    assert!(queue.is_empty(), "初始化队列应为空");
    assert_eq!(queue.window_size(), 4, "窗口长度应为四");

    let seq = [0.2f32, 0.8, 0.5, 0.3, 0.1, 0.9, 0.4, 0.2, 0.1, 0.05];
    let ref_max = [0.2f32, 0.8, 0.8, 0.8, 0.8, 0.9, 0.9, 0.9, 0.9, 0.4];

    for (idx, (&val, &target)) in seq.iter().zip(ref_max.iter()).enumerate() {
        let got = queue.push(idx as u64, val);
        assert!(
            approx_eq(got, target, 1.0e-6),
            "滑动窗口最大值与参考值不匹配"
        );
    }
    assert!(queue.len() <= 4, "队列元素数不得超过窗口长度");
    queue.reset();
    assert!(queue.is_empty(), "重置后队列应为空");
    assert_eq!(queue.current_max(), 0.0, "空队列峰值应为零");
}

#[test]
fn test_lookahead_latency_matches_impulse_delay() {
    let cfg = BrickwallLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_db: -0.3,
        threshold_db: -0.3,
        input_gain_db: 0.0,
        lookahead_ms: 2.0,
        fast_release_ms: 15.0,
        slow_release_ms: 250.0,
        adaptive_sensitivity: 0.5,
        stereo_link: 1.0,
        hard_clip_guard: true,
    };
    let mut limiter = match BrickwallLookaheadLimiter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "初始化有效限制器失败");
            return;
        }
    };
    let latency = limiter.latency_samples();
    assert_eq!(latency, 96, "四十八千赫兹下两毫秒前瞻应为九十六采样");

    let mut impulse_pos = None;
    for i in 0..(latency + 16) {
        let sample = if i == 0 { 0.25 } else { 0.0 };
        let (out_l, out_r) = match limiter.process_frame(sample, sample) {
            Ok(pair) => pair,
            Err(_) => {
                assert!(false, "处理合法脉冲采样失败");
                return;
            }
        };
        if out_l.abs() > 0.1 {
            impulse_pos = Some(i);
            assert!(approx_eq(out_l, 0.25, 1.0e-5), "低于阈值时左声道应无衰减");
            assert!(approx_eq(out_r, 0.25, 1.0e-5), "低于阈值时右声道应无衰减");
        }
    }
    assert_eq!(
        impulse_pos,
        Some(latency),
        "脉冲输出位置必须严格等于前瞻延迟采样数"
    );
}

#[test]
fn test_brickwall_ceiling_strictly_enforced_without_overshoot() {
    let cfg = BrickwallLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_db: -1.0,
        threshold_db: -1.0,
        input_gain_db: 12.0,
        lookahead_ms: 3.0,
        fast_release_ms: 15.0,
        slow_release_ms: 250.0,
        adaptive_sensitivity: 0.65,
        stereo_link: 1.0,
        hard_clip_guard: false,
    };
    let mut limiter = match BrickwallLookaheadLimiter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "创建砖墙限制器失败");
            return;
        }
    };
    let ceiling_lin = db_to_linear(-1.0);
    let mut left = [0.0f32; 512];
    let mut right = [0.0f32; 512];
    for i in 0..512 {
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        left[i] = if i == 40 {
            3.5
        } else if (120..220).contains(&i) {
            sign * 1.8
        } else {
            sign * 0.15
        };
        right[i] = left[i] * 0.7;
    }

    let snap = match limiter.process_stereo_block(&mut left, &mut right) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "批量处理立体声块失败");
            return;
        }
    };

    for i in 0..512 {
        assert!(
            left[i].abs() <= ceiling_lin + 1.0e-4,
            "左声道前瞻限幅输出超过天花板"
        );
        assert!(
            right[i].abs() <= ceiling_lin + 1.0e-4,
            "右声道前瞻限幅输出超过天花板"
        );
    }
    assert!(
        snap.max_gain_reduction_db < -6.0,
        "强过载下应产生显著增益衰减"
    );
    assert_eq!(snap.processed_frames, 512, "处理帧计数应为五百一十二");
}

#[test]
fn test_dual_stage_program_adaptive_release_reduces_pumping() {
    let base_cfg = BrickwallLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_db: -0.3,
        threshold_db: -0.3,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        fast_release_ms: 8.0,
        slow_release_ms: 400.0,
        adaptive_sensitivity: 0.9,
        stereo_link: 1.0,
        hard_clip_guard: true,
    };

    let mut transient_lim = match BrickwallLookaheadLimiter::new(base_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "创建瞬态测试限制器失败");
            return;
        }
    };
    let mut sustained_lim = match BrickwallLookaheadLimiter::new(base_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "创建持续信号测试限制器失败");
            return;
        }
    };

    for i in 0..1600 {
        let s_trans = if i < 24 { 4.0 } else { 0.0 };
        let _ = transient_lim.process_frame(s_trans, s_trans);
    }

    for i in 0..6400 {
        let s_sust = if i < 4800 { 4.0 } else { 0.0 };
        let _ = sustained_lim.process_frame(s_sust, s_sust);
    }

    let snap_trans = transient_lim.meter_snapshot();
    let snap_sust = sustained_lim.meter_snapshot();

    assert!(
        snap_sust.slow_release_gr_db > snap_trans.slow_release_gr_db + 3.0,
        "持续过载后慢级释放包络应明显高于短瞬态"
    );
    assert!(
        snap_sust.gain_reduction_db < snap_trans.gain_reduction_db - 2.0,
        "持续过载释放阶段应保持更平缓的增益恢复以降低抽吸感"
    );
}

#[test]
fn test_stereo_link_vs_dual_mono_gain_behavior() {
    let linked_cfg = BrickwallLimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_db: -0.5,
        threshold_db: -0.5,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        fast_release_ms: 15.0,
        slow_release_ms: 200.0,
        adaptive_sensitivity: 0.5,
        stereo_link: 1.0,
        hard_clip_guard: true,
    };
    let mut unlinked_cfg = linked_cfg;
    unlinked_cfg.stereo_link = 0.0;

    let mut linked = match BrickwallLookaheadLimiter::new(linked_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "创建立体声耦合限制器失败");
            return;
        }
    };
    let mut unlinked = match BrickwallLookaheadLimiter::new(unlinked_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "创建独立双单声道限制器失败");
            return;
        }
    };

    let mut linked_r_out = 0.0f32;
    let mut unlinked_r_out = 0.0f32;
    for _ in 0..256 {
        if let Ok((_, r)) = linked.process_frame(4.0, 0.2) {
            linked_r_out = r;
        }
        if let Ok((_, r)) = unlinked.process_frame(4.0, 0.2) {
            unlinked_r_out = r;
        }
    }

    assert!(
        linked_r_out < 0.08,
        "全耦合模式下右声道应随左声道同步衰减以保持声像稳定"
    );
    assert!(
        approx_eq(unlinked_r_out, 0.2, 1.0e-3),
        "零耦合模式下未超阈值右声道应保持原始电平"
    );
}

#[test]
fn test_error_handling_non_finite_and_buffer_mismatch_and_zero_lookahead() {
    let cfg = BrickwallLimiterConfig {
        lookahead_ms: 0.0,
        hard_clip_guard: true,
        ..BrickwallLimiterConfig::default()
    };
    let mut limiter = match BrickwallLookaheadLimiter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "零前瞻配置初始化失败");
            return;
        }
    };
    assert_eq!(limiter.latency_samples(), 0, "零前瞻配置延迟应为零");
    assert_eq!(
        limiter.diagnostic_summary(),
        "限幅待机：输出电平低于天花板且未发生衰减"
    );

    assert_eq!(
        limiter.process_frame(f32::NAN, 0.0).err(),
        Some(LimiterError::NonFiniteSample)
    );
    assert_eq!(
        limiter.process_frame(0.0, f32::INFINITY).err(),
        Some(LimiterError::NonFiniteSample)
    );

    let mut left = [0.0f32; 8];
    let mut right = [0.0f32; 4];
    assert_eq!(
        limiter.process_stereo_block(&mut left, &mut right).err(),
        Some(LimiterError::BufferLengthMismatch)
    );

    let (out_l, out_r) = match limiter.process_frame(5.0, -5.0) {
        Ok(pair) => pair,
        Err(_) => {
            assert!(false, "零前瞻严格限幅处理失败");
            return;
        }
    };
    let ceiling_lin = db_to_linear(cfg.ceiling_db);
    assert!(
        out_l.abs() <= ceiling_lin + 1.0e-6,
        "左声道应受天花板严格限制"
    );
    assert!(
        out_r.abs() <= ceiling_lin + 1.0e-6,
        "右声道应受天花板严格限制"
    );

    let mut updated = cfg;
    updated.lookahead_ms = 2.0;
    assert!(limiter.update_config(updated).is_ok(), "热更新配置应成功");
    assert_eq!(limiter.latency_samples(), 96, "热更新后前瞻延迟应同步更新");
    assert_eq!(limiter.config(), updated, "读取配置应与更新值一致");
    limiter.reset();
    assert_eq!(
        limiter.meter_snapshot().processed_frames,
        0,
        "重置后帧数应归零"
    );
}
