use std::sync::Arc;
use std::thread;

use super::*;

fn assert_approx(actual: f64, target: f64, tol: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tol,
        "数值偏差超出容差: actual={actual}, target={target}, diff={diff}, tol={tol}"
    );
}

#[test]
fn all_nine_standard_profiles_validate_and_match_iec_k_system_constants() {
    let profiles = BallisticsProfile::all_standard_profiles();
    assert_eq!(profiles.len(), 9);
    for (standard, profile) in &profiles {
        assert_eq!(profile.standard, *standard);
        assert!(profile.validate().is_ok());
    }

    let iec1 = BallisticsProfile::for_standard(MeterStandard::Iec60268Type1);
    assert_approx(iec1.attack_ms, 5.0, 1.0e-9);
    assert_approx(iec1.release_db_per_sec, 20.0 / 1.7, 1.0e-9);
    assert_eq!(iec1.release_law, ReleaseLaw::LinearDbPerSecond);
    assert!(!iec1.standard.uses_rms_primary());
    assert!(!iec1.standard.uses_true_peak_primary());

    let iec2a = BallisticsProfile::for_standard(MeterStandard::Iec60268Type2a);
    assert_approx(iec2a.attack_ms, 10.0, 1.0e-9);
    assert_approx(iec2a.release_db_per_sec, 24.0 / 2.8, 1.0e-9);

    let iec2b = BallisticsProfile::for_standard(MeterStandard::Iec60268Type2b);
    assert_approx(iec2b.reference_dbfs, -18.0, 1.0e-9);

    let vu = BallisticsProfile::for_standard(MeterStandard::VuIec6026817);
    assert_approx(vu.attack_ms, 300.0, 1.0e-9);
    assert_approx(vu.release_tau_ms, 300.0, 1.0e-9);
    assert_eq!(vu.release_law, ReleaseLaw::ExponentialTimeConstant);
    assert!(vu.standard.uses_rms_primary());

    let k12 = BallisticsProfile::for_standard(MeterStandard::KSystemK12);
    let k14 = BallisticsProfile::for_standard(MeterStandard::KSystemK14);
    let k20 = BallisticsProfile::for_standard(MeterStandard::KSystemK20);
    assert_approx(k12.reference_dbfs, -12.0, 1.0e-9);
    assert_approx(k14.reference_dbfs, -14.0, 1.0e-9);
    assert_approx(k20.reference_dbfs, -20.0, 1.0e-9);
    assert!(k14.standard.uses_rms_primary());

    let peak = BallisticsProfile::for_standard(MeterStandard::DigitalSamplePeak);
    assert_approx(peak.attack_ms, 0.0, 1.0e-9);
    assert_approx(peak.release_db_per_sec, 24.0, 1.0e-9);

    let tp = BallisticsProfile::for_standard(MeterStandard::ItuBs1770TruePeak);
    assert!(tp.standard.uses_true_peak_primary());
    assert_approx(tp.attack_ms, 0.0, 1.0e-9);
}

#[test]
fn linear_dbfs_and_true_peak_4x_inter_sample_detection() {
    let unity_db = match linear_to_dbfs(1.0, -96.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性转分贝失败: {err}");
            return;
        }
    };
    assert_approx(unity_db, 0.0, 1.0e-9);

    let half_db = match linear_to_dbfs(0.5, -96.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性转分贝失败: {err}");
            return;
        }
    };
    assert_approx(half_db, -6.020599913, 1.0e-6);

    let silence_db = match linear_to_dbfs(0.0, -60.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "静音转分贝失败: {err}");
            return;
        }
    };
    assert_approx(silence_db, -60.0, 1.0e-9);

    let roundtrip = match dbfs_to_linear(-6.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "分贝转线性失败: {err}");
            return;
        }
    };
    assert_approx(roundtrip, 0.5011872336, 1.0e-6);

    let empty_tp = match compute_true_peak_4x_linear(&[]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "空切片真峰值计算失败: {err}");
            return;
        }
    };
    assert_approx(empty_tp, 0.0, 1.0e-9);

    let single_tp = match compute_true_peak_4x_linear(&[-0.42]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "单采样真峰值计算失败: {err}");
            return;
        }
    };
    assert_approx(single_tp, 0.42, 1.0e-9);

    let quarter_pi_wave = [
        0.707_106_78,
        0.707_106_78,
        -0.707_106_78,
        -0.707_106_78,
        0.707_106_78,
        0.707_106_78,
        -0.707_106_78,
        -0.707_106_78,
    ];
    let true_peak = match compute_true_peak_4x_linear(&quarter_pi_wave) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "4x 真峰值计算失败: {err}");
            return;
        }
    };
    assert!(true_peak > 0.88);
    assert_approx(true_peak, 1.25 * 0.707_106_78, 1.0e-6);
}

#[test]
fn ppm_linear_release_and_vu_exponential_ballistics_follow_time_constants() {
    let ppm_profile = BallisticsProfile::for_standard(MeterStandard::Iec60268Type1);
    let mut ppm = match MeterBallisticsProcessor::new(
        ppm_profile.clone(),
        PeakHoldConfig::default_broadcast(),
        ClipLatchConfig::default_digital(),
        1,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建 PPM 处理器失败: {err}");
            return;
        }
    };

    let hot_frame = DecimatedMeterFrame {
        first_sequence: 0,
        last_sequence: 0,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.05,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 1.0,
            true_peak_linear: 1.0,
            rms_linear: 0.7071,
            sum_squares: 0.5,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    };
    let snap_hot = match ppm.step_frame(&hot_frame) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "PPM 上升步进失败: {err}");
            return;
        }
    };
    assert!(snap_hot.channels[0].display_dbfs > -0.05);
    assert_approx(
        snap_hot.channels[0].calibrated_db,
        snap_hot.channels[0].display_dbfs - ppm_profile.reference_dbfs,
        1.0e-9,
    );

    let silence_frame = DecimatedMeterFrame {
        first_sequence: 1,
        last_sequence: 1,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 1.7,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 0.0,
            true_peak_linear: 0.0,
            rms_linear: 0.0,
            sum_squares: 0.0,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    };
    let snap_after_decay = match ppm.step_frame(&silence_frame) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "PPM 回落步进失败: {err}");
            return;
        }
    };
    assert_approx(
        snap_hot.channels[0].display_dbfs - snap_after_decay.channels[0].display_dbfs,
        20.0,
        1.0e-6,
    );

    let vu_profile = BallisticsProfile::for_standard(MeterStandard::VuIec6026817);
    let mut vu = match MeterBallisticsProcessor::new(
        vu_profile,
        PeakHoldConfig::default_broadcast(),
        ClipLatchConfig::default_digital(),
        1,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建 VU 处理器失败: {err}");
            return;
        }
    };
    let vu_step = DecimatedMeterFrame {
        first_sequence: 0,
        last_sequence: 0,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.3,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 1.0,
            true_peak_linear: 1.0,
            rms_linear: 1.0,
            sum_squares: 1.0,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    };
    let vu_snap = match vu.step_frame(&vu_step) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "VU 上升步进失败: {err}");
            return;
        }
    };
    let coeff = 1.0 - (-1.0_f64).exp();
    let target_vu = -48.0 + coeff * (0.0 - (-48.0));
    assert_approx(vu_snap.channels[0].display_dbfs, target_vu, 1.0e-6);

    let vu_release_snap = match vu.step_frame(&DecimatedMeterFrame {
        first_sequence: 1,
        last_sequence: 1,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.3,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 0.0,
            true_peak_linear: 0.0,
            rms_linear: 0.0,
            sum_squares: 0.0,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    }) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "VU 回落步进失败: {err}");
            return;
        }
    };
    let target_release = target_vu + coeff * (-48.0 - target_vu);
    assert_approx(
        vu_release_snap.channels[0].display_dbfs,
        target_release,
        1.0e-6,
    );
}

#[test]
fn peak_hold_decay_infinite_hold_and_clip_latch_lifecycle() {
    let profile = BallisticsProfile::for_standard(MeterStandard::DigitalSamplePeak);
    let peak_hold = PeakHoldConfig {
        hold_ms: 500.0,
        infinite_hold: false,
        decay_db_per_sec: 20.0,
        floor_dbfs: -96.0,
    };
    let clip_latch = ClipLatchConfig {
        threshold_dbfs: -0.1,
        consecutive_samples_required: 3,
        auto_reset_ms: Some(1000.0),
    };
    let mut proc_inst = match MeterBallisticsProcessor::new(profile, peak_hold, clip_latch, 1) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建处理器失败: {err}");
            return;
        }
    };

    let burst = DecimatedMeterFrame {
        first_sequence: 0,
        last_sequence: 0,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.016,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 1.0,
            true_peak_linear: 1.0,
            rms_linear: 0.8,
            sum_squares: 0.64,
            total_samples: 4,
            clipped_sample_count: 4,
            max_consecutive_clips: 4,
        }],
    };
    let s1 = match proc_inst.step_frame(&burst) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "峰值步进失败: {err}");
            return;
        }
    };
    assert_approx(s1.channels[0].peak_hold_dbfs, 0.0, 1.0e-9);
    assert!(s1.channels[0].clip_latched);
    assert_eq!(s1.channels[0].clip_count_total, 4);

    let quiet_300ms = DecimatedMeterFrame {
        first_sequence: 1,
        last_sequence: 1,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.3,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 0.0,
            true_peak_linear: 0.0,
            rms_linear: 0.0,
            sum_squares: 0.0,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    };
    let s2 = match proc_inst.step_frame(&quiet_300ms) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "保持期步进失败: {err}");
            return;
        }
    };
    assert_approx(s2.channels[0].peak_hold_dbfs, 0.0, 1.0e-9);
    assert!(s2.channels[0].clip_latched);

    let quiet_700ms = DecimatedMeterFrame {
        first_sequence: 2,
        last_sequence: 2,
        merged_blocks: 1,
        dropped_blocks_before_frame: 0,
        window_duration_sec: 0.7,
        channels: vec![DecimatedChannelStat {
            max_peak_linear: 0.0,
            true_peak_linear: 0.0,
            rms_linear: 0.0,
            sum_squares: 0.0,
            total_samples: 1,
            clipped_sample_count: 0,
            max_consecutive_clips: 0,
        }],
    };
    let s3 = match proc_inst.step_frame(&quiet_700ms) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "衰减期步进失败: {err}");
            return;
        }
    };
    assert_approx(s3.channels[0].peak_hold_dbfs, -10.0, 1.0e-6);
    assert!(!s3.channels[0].clip_latched);

    proc_inst.reset_all_peak_holds();
    proc_inst.reset_all_clip_latches();
    assert_approx(
        proc_inst.channel_states()[0].peak_hold_dbfs,
        proc_inst.channel_states()[0].display_dbfs,
        1.0e-9,
    );
    assert!(!proc_inst.channel_states()[0].clip_latched);
}

#[test]
fn decimation_policy_60hz_120hz_and_coalescing_conserves_rms_energy_and_cross_block_clips() {
    let policy_60 = match DecimationPolicy::new(48_000, 64, UiRefreshRate::Hz60, 2, 64, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建 60Hz 策略失败: {err}");
            return;
        }
    };
    let ratio_60 = match policy_60.audio_callbacks_per_ui_frame() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "计算 60Hz 降采样比失败: {err}");
            return;
        }
    };
    assert_approx(ratio_60, 12.5, 1.0e-9);
    let rec_60 = match policy_60.recommended_ring_capacity() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "计算推荐队列容量失败: {err}");
            return;
        }
    };
    assert_eq!(rec_60, 64);
    let interval_120 = match UiRefreshRate::Hz120.frame_interval_ms() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "计算 120Hz 帧间隔失败: {err}");
            return;
        }
    };
    assert_approx(interval_120, 1000.0 / 120.0, 1.0e-9);

    let b0 = match AudioBlockTelemetry::from_planar_block(
        10,
        48_000,
        0.95,
        false,
        &[&[0.2, 0.4, 0.98, 0.99], &[0.1, 0.1, 0.1, 0.1]],
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "构建块 0 失败: {err}");
            return;
        }
    };
    let b1 = match AudioBlockTelemetry::from_planar_block(
        11,
        48_000,
        0.95,
        false,
        &[&[0.97, 0.5, 0.3, 0.1], &[0.3, 0.3, 0.3, 0.3]],
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "构建块 1 失败: {err}");
            return;
        }
    };

    let merged = match coalesce_blocks(&[b0, b1], 2) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "合并块失败: {err}");
            return;
        }
    };
    assert_eq!(merged.first_sequence, 10);
    assert_eq!(merged.last_sequence, 11);
    assert_eq!(merged.merged_blocks, 2);
    assert_eq!(merged.dropped_blocks_before_frame, 2);
    assert_approx(merged.window_duration_sec, 8.0 / 48_000.0, 1.0e-12);

    assert_approx(merged.channels[0].max_peak_linear, 0.99, 1.0e-12);
    assert_eq!(merged.channels[0].clipped_sample_count, 3);
    assert_eq!(merged.channels[0].max_consecutive_clips, 3);

    let target_sum_sq_ch1 = 4.0 * 0.01 + 4.0 * 0.09;
    let target_rms_ch1 = (target_sum_sq_ch1 / 8.0_f64).sqrt();
    assert_approx(merged.channels[1].rms_linear, target_rms_ch1, 1.0e-12);
    assert_approx(merged.channels[1].max_peak_linear, 0.3, 1.0e-12);
}

#[test]
fn interleaved_block_and_lock_free_queue_overflow_and_strict_push() {
    let interleaved = [0.25, -0.5, 0.75, -0.25];
    let block =
        match AudioBlockTelemetry::from_interleaved_block(0, 48_000, 2, 0.95, true, &interleaved) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "交错音频块解析失败: {err}");
                return;
            }
        };
    assert_approx(block.channels[0].max_peak_linear, 0.75, 1.0e-12);
    assert_approx(block.channels[1].max_peak_linear, 0.5, 1.0e-12);

    let queue = match LockFreeMeterDecimationQueue::new(2, 2) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "创建无锁队列失败: {err}");
            return;
        }
    };
    assert_eq!(queue.capacity(), 2);
    assert_eq!(queue.channel_count(), 2);
    assert_eq!(queue.pending_blocks(), 0);

    assert_eq!(queue.try_push_block(&block), Ok(true));
    assert_eq!(queue.push_block_strict(&block), Ok(()));
    assert_eq!(queue.pending_blocks(), 2);
    assert_eq!(queue.try_push_block(&block), Ok(false));
    assert_eq!(
        queue.push_block_strict(&block),
        Err(MeterSpecError::BufferOverflow { dropped_blocks: 2 })
    );
    assert_eq!(queue.total_dropped_blocks(), 2);

    let drained = match queue.drain_and_decimate() {
        Ok(Some(f)) => f,
        other => {
            assert!(false, "预期拉取到合并帧，实际得到: {other:?}");
            return;
        }
    };
    assert_eq!(drained.merged_blocks, 2);
    assert_eq!(drained.dropped_blocks_before_frame, 2);
    assert_eq!(queue.pending_blocks(), 0);
    assert_eq!(queue.drain_and_decimate(), Ok(None));
}

#[test]
fn concurrent_spsc_audio_producer_and_ui_consumer_conserves_energy() {
    let queue = Arc::new(match LockFreeMeterDecimationQueue::new(128, 2) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "创建并发无锁队列失败: {err}");
            return;
        }
    });
    let total_blocks = 240_u64;
    let producer_queue = Arc::clone(&queue);
    let consumer_queue = Arc::clone(&queue);

    let producer = thread::spawn(move || {
        let mut pushed = 0_u64;
        for seq in 0..total_blocks {
            let amp = if seq % 2 == 0 { 0.5 } else { 0.25 };
            let left = [amp; 16];
            let right = [amp * 0.5; 16];
            let block = match AudioBlockTelemetry::from_planar_block(
                seq,
                48_000,
                0.95,
                false,
                &[&left, &right],
            ) {
                Ok(b) => b,
                Err(_) => return pushed,
            };
            loop {
                if let Ok(true) = producer_queue.try_push_block(&block) {
                    pushed += 1;
                    break;
                }
                thread::yield_now();
            }
        }
        pushed
    });

    let consumer = thread::spawn(move || {
        let mut consumed_blocks = 0_usize;
        let mut total_sum_sq_left = 0.0_f64;
        let mut max_peak_left = 0.0_f64;
        while (consumed_blocks as u64) < total_blocks {
            if let Ok(Some(frame)) = consumer_queue.drain_and_decimate() {
                consumed_blocks += frame.merged_blocks;
                total_sum_sq_left += frame.channels[0].sum_squares;
                if frame.channels[0].max_peak_linear > max_peak_left {
                    max_peak_left = frame.channels[0].max_peak_linear;
                }
            } else {
                thread::yield_now();
            }
        }
        (consumed_blocks, total_sum_sq_left, max_peak_left)
    });

    let pushed = match producer.join() {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "生产者线程异常退出");
            return;
        }
    };
    let (consumed_blocks, total_sum_sq_left, max_peak_left) = match consumer.join() {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "消费者线程异常退出");
            return;
        }
    };

    assert_eq!(pushed, total_blocks);
    assert_eq!(consumed_blocks as u64, total_blocks);
    let target_sum_sq = 120.0 * 16.0 * (0.25 + 0.0625);
    assert_approx(total_sum_sq_left, target_sum_sq, 1.0e-9);
    assert_approx(max_peak_left, 0.5, 1.0e-12);
}

#[test]
fn pipeline_and_multi_bus_table_end_to_end() {
    let policy = match DecimationPolicy::new(48_000, 128, UiRefreshRate::Hz120, 2, 32, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建管道策略失败: {err}");
            return;
        }
    };
    let profile = BallisticsProfile::for_standard(MeterStandard::ItuBs1770TruePeak);
    let peak_hold = PeakHoldConfig::default_mastering();
    let clip_latch = ClipLatchConfig::default_true_peak();

    let mut pipeline = match MeterDecimationPipeline::new(policy, profile, peak_hold, clip_latch) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建降采样管道失败: {err}");
            return;
        }
    };
    assert_eq!(pipeline.policy().channel_count, 2);
    assert_eq!(pipeline.queue().capacity(), 32);
    assert_eq!(
        pipeline.processor().profile().standard,
        MeterStandard::ItuBs1770TruePeak
    );

    let hot_left = [0.95_f64; 128];
    let quiet_right = [0.10_f64; 128];
    assert_eq!(
        pipeline.push_planar_audio(&[&hot_left, &quiet_right]),
        Ok(true)
    );
    assert_eq!(
        pipeline.push_planar_audio(&[&hot_left, &quiet_right]),
        Ok(true)
    );

    let snap = match pipeline.poll_ui_snapshot() {
        Ok(Some(s)) => s,
        other => {
            assert!(false, "预期拉取 UI 快照，实际得到: {other:?}");
            return;
        }
    };
    assert_eq!(snap.merged_blocks, 2);
    assert!(snap.channels[0].clip_latched);
    assert!(!snap.channels[1].clip_latched);

    let mut table = MultiBusMeterFrameTable::new();
    table.update_bus(String::from("master"), snap);
    assert_eq!(table.bus_count(), 1);
    assert!(table.get_bus("master").is_some());
    assert!(table.clipped_buses().contains("master"));

    pipeline.processor_mut().reset_all_clip_latches();
    assert!(!pipeline.processor().channel_states()[0].clip_latched);
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let cases: Vec<MeterSpecError> = vec![
        match linear_to_dbfs(f64::NAN, -96.0) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝 NaN");
                return;
            }
        },
        match linear_to_dbfs(-0.1, -96.0) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝负幅度");
                return;
            }
        },
        match DecimationPolicy::new(0, 128, UiRefreshRate::Hz60, 2, 16, false) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝 0 采样率");
                return;
            }
        },
        match UiRefreshRate::Custom(10).hz() {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝过低刷新率");
                return;
            }
        },
        match LockFreeMeterDecimationQueue::new(3, 2) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝非 2 次幂容量");
                return;
            }
        },
        match LockFreeMeterDecimationQueue::new(16, 0) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝 0 声道");
                return;
            }
        },
        match coalesce_blocks(&[], 0) {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝空窗口");
                return;
            }
        },
        match (BallisticsProfile {
            attack_ms: -1.0,
            ..BallisticsProfile::for_standard(MeterStandard::DigitalSamplePeak)
        })
        .validate()
        {
            Err(e) => e,
            Ok(_) => {
                assert!(false, "应拒绝负上升时间");
                return;
            }
        },
    ];

    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
