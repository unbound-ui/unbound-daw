use assert_no_alloc::assert_no_alloc;

use super::latency_calibrator::{LoopbackLatencyCalibrator, apply_latency_compensation};
use super::monitor_router::{InputMonitorMode, InputMonitorRouter, MonitorTransportState};
use super::punch_capture_driver::PunchCaptureDriver;
use super::slab_ring_pool::{
    DEFAULT_CAPTURE_RING_FRAMES, PreRollHandleRing, PreallocatedCapturePool,
};

#[test]
fn capture_pool_and_preroll_zero_alloc_and_480k_stress_zero_drops() {
    let (mut producer, mut consumer) = PreallocatedCapturePool::create_default().unwrap();
    let mut pre_roll = PreRollHandleRing::new(24_000).unwrap();

    let block_frames = 512;
    let in_l = vec![0.25_f32; block_frames];
    let in_r = vec![-0.25_f32; block_frames];

    assert_no_alloc(|| {
        let written = producer.push_block(&in_l, &in_r);
        assert_eq!(written, block_frames);
        pre_roll.push_block(&in_l, &in_r);
    });

    assert_eq!(DEFAULT_CAPTURE_RING_FRAMES, 262_144);
    assert_eq!(pre_roll.available_frames(), block_frames);

    let mut total_sent = block_frames;
    let target_total = 480_000;
    while total_sent < target_total {
        let chunk = block_frames.min(target_total - total_sent);
        let written = producer.push_block(&in_l[..chunk], &in_r[..chunk]);
        assert_eq!(written, chunk);
        total_sent += chunk;
        let _ = consumer.drain_into_slabs();
        while let Some(slab) = consumer.pop_filled_slab() {
            consumer.recycle_slab(slab);
        }
    }
    let _ = consumer.drain_into_slabs();
    while let Some(slab) = consumer.pop_filled_slab() {
        consumer.recycle_slab(slab);
    }

    assert_eq!(producer.stats().dropped_frames, 0);
    assert_eq!(producer.stats().first_xrun_frame, None);
    assert_eq!(consumer.total_drained_frames(), target_total as u64);
}

#[test]
fn loopback_latency_calibrator_accuracy_within_one_sample_with_noise() {
    let sr = 48_000_u32;
    let cal = LoopbackLatencyCalibrator::new(sr, 1_024).unwrap();
    let probe = cal.generate_probe_signal();

    for expected_lag in [384_usize, 512, 1_024, 1_337] {
        let total = expected_lag + probe.len() + 512;
        let mut recorded = vec![0.0_f32; total];
        let mut lcg: u64 = 0x5EED_CAFE_u64.wrapping_add(expected_lag as u64);
        for sample in &mut recorded {
            lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = (((lcg >> 33) as f64) / (u32::MAX as f64) - 0.5) * 0.02;
            *sample = white as f32;
        }
        for (i, &s) in probe.iter().enumerate() {
            recorded[expected_lag + i] += s * 0.85;
        }

        let res = cal
            .measure_round_trip_latency(&probe, &recorded, 2_048)
            .unwrap();
        let err = (res.round_trip_frames as isize - expected_lag as isize).unsigned_abs();
        assert!(
            err <= 1,
            "expected={expected_lag}, measured={}, err={err}",
            res.round_trip_frames
        );
        assert!(
            res.confidence >= 0.90,
            "confidence={} < 0.90 for lag={expected_lag}",
            res.confidence
        );
    }

    let rec = vec![1.0_f32; 2_000];
    let (comp_l, _comp_r, trimmed, prepended) = apply_latency_compensation(&rec, &rec, 512);
    assert_eq!(trimmed, 512);
    assert_eq!(prepended, 0);
    assert_eq!(comp_l.len(), 1_488);
}

#[test]
fn monitor_router_zero_alloc_smooth_auto_switch_and_hardware_bypass() {
    let mut router = InputMonitorRouter::new(48_000).unwrap();
    let n = 512;
    let input = vec![0.8_f32; n];
    let playback = vec![-0.8_f32; n];
    let mut out_l = vec![0.0_f32; n];
    let mut out_r = vec![0.0_f32; n];

    assert_no_alloc(|| {
        router.process_block(
            InputMonitorMode::Auto,
            MonitorTransportState::Playing,
            &input,
            &input,
            &playback,
            &playback,
            &mut out_l,
            &mut out_r,
        );
        router.process_block(
            InputMonitorMode::Auto,
            MonitorTransportState::PunchActive,
            &input,
            &input,
            &playback,
            &playback,
            &mut out_l,
            &mut out_r,
        );
    });

    for i in 1..n {
        assert!((out_l[i] - out_l[i - 1]).abs() < 0.02);
    }
    assert!((out_l[n - 1] - 0.8).abs() < 1e-4);

    router.process_block(
        InputMonitorMode::HardwareDirectBypass,
        MonitorTransportState::Recording,
        &input,
        &input,
        &playback,
        &playback,
        &mut out_l,
        &mut out_r,
    );
    assert!(out_l.iter().all(|&s| s == 0.0));
    assert!(out_r.iter().all(|&s| s == 0.0));
}

#[test]
fn punch_capture_driver_rt_zero_alloc() {
    let (producer, mut consumer) = PreallocatedCapturePool::create(8_192, 16, 512).unwrap();
    let mut driver = PunchCaptureDriver::new(producer, 2_048, 48_000).unwrap();
    let input = vec![0.3_f32; 256];
    let playback = vec![0.0_f32; 256];
    let mut out_l = vec![0.0_f32; 256];
    let mut out_r = vec![0.0_f32; 256];

    assert_no_alloc(|| {
        driver.process_rt_block(
            InputMonitorMode::Auto,
            MonitorTransportState::Recording,
            true,
            &input,
            &input,
            &playback,
            &playback,
            &mut out_l,
            &mut out_r,
        );
    });
    assert_eq!(driver.pre_roll().available_frames(), 256);
    assert_eq!(consumer.drain_into_slabs(), 256);
}
