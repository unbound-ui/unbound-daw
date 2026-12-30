use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;

use super::{
    ActiveBusSource, DEFAULT_SAMPLE_RATE_HZ, LiveLowLatencyBypassKernel, LowLatencyMode,
    equal_power_gains, sanitize_block_in_place, sanitize_sample,
};

#[test]
fn evaluate_insert_bypass_normal_pdc_keeps_all() {
    let mode = LowLatencyMode::NormalPdc;
    for latency in [0, 1, 64, 128, 129, 2048, u32::MAX] {
        assert!(!LiveLowLatencyBypassKernel::evaluate_insert_bypass(
            mode, latency
        ));
    }
}

#[test]
fn evaluate_insert_bypass_threshold_boundary_accuracy() {
    let mode = LowLatencyMode::LiveBypassHighLatency {
        threshold_samples: 128,
    };
    for kept in [0, 1, 64, 127, 128] {
        assert!(!LiveLowLatencyBypassKernel::evaluate_insert_bypass(
            mode, kept
        ));
    }
    for bypassed in [129, 130, 256, 1024, u32::MAX] {
        assert!(LiveLowLatencyBypassKernel::evaluate_insert_bypass(
            mode, bypassed
        ));
    }
}

#[test]
fn evaluate_insert_bypass_emergency_direct_bypasses_all() {
    let mode = LowLatencyMode::EmergencyDirect;
    for latency in [0, 1, 64, 128, 512] {
        assert!(LiveLowLatencyBypassKernel::evaluate_insert_bypass(
            mode, latency
        ));
    }
}

#[test]
fn apply_insert_latencies_updates_mask_and_telemetry() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 2, 256);
    kernel.set_low_latency_mode(LowLatencyMode::LiveBypassHighLatency {
        threshold_samples: 128,
    });
    let latencies = [0, 64, 128, 129, 512, 1024];
    let mut mask = [false; 6];
    let summary = kernel.apply_insert_latencies(&latencies, &mut mask);

    assert_eq!(mask, [false, false, false, true, true, true]);
    assert_eq!(summary.effective_latency_samples, 192);
    assert_eq!(summary.active_insert_count, 3);
    assert_eq!(summary.bypassed_insert_count, 3);

    let telemetry = kernel.telemetry();
    assert_eq!(telemetry.effective_latency_samples, 192);
    assert_eq!(telemetry.bypassed_insert_count, 3);
}

#[test]
fn equal_power_gains_preserve_unit_energy() {
    let start = equal_power_gains(0.0);
    assert!((start.outgoing - 1.0).abs() <= 1.0e-6);
    assert!(start.incoming.abs() <= 1.0e-6);

    let end = equal_power_gains(1.0);
    assert!(end.outgoing.abs() <= 1.0e-6);
    assert!((end.incoming - 1.0).abs() <= 1.0e-6);

    for step in 0..=1000 {
        let p = step as f32 / 1000.0;
        let g = equal_power_gains(p);
        let energy = g.outgoing * g.outgoing + g.incoming * g.incoming;
        assert!((energy - 1.0).abs() <= 1.0e-4);
    }
}

#[test]
fn song_crossfade_progresses_and_completes_smoothly() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 2, 256);
    kernel.begin_song_crossfade(10.0);

    let out_a = [1.0_f32; 256];
    let out_b = [0.5_f32; 256];
    let in_a = [-1.0_f32; 256];
    let in_b = [-0.5_f32; 256];
    let mut dst_l = [0.0_f32; 256];
    let mut dst_r = [0.0_f32; 256];

    let t1 = {
        let mut out_slices: [&mut [f32]; 2] = [&mut dst_l, &mut dst_r];
        kernel.process_song_crossfade(&[&out_a, &out_b], &[&in_a, &in_b], &mut out_slices)
    };
    assert!(t1.crossfade_progress > 0.5 && t1.crossfade_progress < 0.6);

    let t2 = {
        let mut out_slices: [&mut [f32]; 2] = [&mut dst_l, &mut dst_r];
        kernel.process_song_crossfade(&[&out_a, &out_b], &[&in_a, &in_b], &mut out_slices)
    };
    assert!((t2.crossfade_progress - 1.0).abs() <= 1.0e-6);
    assert!((dst_l[255] - (-1.0)).abs() <= 1.0e-5);
    assert!((dst_r[255] - (-0.5)).abs() <= 1.0e-5);
}

#[test]
fn song_crossfade_zero_duration_switches_immediately() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 64);
    kernel.begin_song_crossfade(0.0);

    let outgoing = [0.8_f32; 64];
    let incoming = [-0.4_f32; 64];
    let mut dst = [0.0_f32; 64];
    let telemetry = {
        let mut out_slices: [&mut [f32]; 1] = [&mut dst];
        kernel.process_song_crossfade(&[&outgoing], &[&incoming], &mut out_slices)
    };
    assert!((telemetry.crossfade_progress - 1.0).abs() <= 1.0e-6);
    for &sample in &dst {
        assert!((sample - (-0.4)).abs() <= 1.0e-5);
    }
}

#[test]
fn ab_switch_clickless_on_1khz_in_phase_sine() {
    let sample_rate = 48_000.0_f32;
    let block = 256usize;
    let mut kernel = LiveLowLatencyBypassKernel::new(sample_rate, 2, block);

    let mut primary_l = [0.0_f32; 256];
    let mut primary_r = [0.0_f32; 256];
    let mut standby_l = [0.0_f32; 256];
    let mut standby_r = [0.0_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    kernel.command_bus_switch(ActiveBusSource::StandbyBus, 10.0);
    let mut last_telemetry = kernel.telemetry();
    for block_idx in 0..3 {
        for i in 0..block {
            let n = (block_idx * block + i) as f32;
            let s = (TAU * 1000.0 * n / sample_rate).sin();
            primary_l[i] = s;
            primary_r[i] = s;
            standby_l[i] = s;
            standby_r[i] = s;
        }
        let mut out_slices: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
        last_telemetry = kernel.process_ab_switch(
            &[&primary_l, &primary_r],
            &[&standby_l, &standby_r],
            &mut out_slices,
        );
    }

    assert_eq!(last_telemetry.active_bus, ActiveBusSource::StandbyBus);
    assert!(last_telemetry.peak_delta_on_switch <= 0.05);
    assert_eq!(last_telemetry.sanitized_non_finite_count, 0);
}

#[test]
fn ab_switch_bidirectional_and_mid_ramp_reversal() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 240);
    let primary = [0.75_f32; 240];
    let standby = [-0.75_f32; 240];
    let mut out = [0.0_f32; 240];

    kernel.command_bus_switch(ActiveBusSource::StandbyBus, 10.0);
    let mid = {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        kernel.process_ab_switch(&[&primary], &[&standby], &mut out_slices)
    };
    assert_eq!(mid.active_bus, ActiveBusSource::PrimaryBus);
    assert!(mid.peak_delta_on_switch <= 0.05);

    kernel.command_bus_switch(ActiveBusSource::PrimaryBus, 10.0);
    let mut final_t = mid;
    for _ in 0..3 {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        final_t = kernel.process_ab_switch(&[&primary], &[&standby], &mut out_slices);
    }
    assert_eq!(final_t.active_bus, ActiveBusSource::PrimaryBus);
    assert!(final_t.peak_delta_on_switch <= 0.05);
    assert!((out[239] - 0.75).abs() <= 1.0e-5);
}

#[test]
fn ab_switch_zero_ms_switches_bus_immediately() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 32);
    kernel.command_bus_switch(ActiveBusSource::StandbyBus, 0.0);

    let primary = [0.9_f32; 32];
    let standby = [-0.25_f32; 32];
    let mut out = [0.0_f32; 32];
    let telemetry = {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        kernel.process_ab_switch(&[&primary], &[&standby], &mut out_slices)
    };

    assert_eq!(telemetry.active_bus, ActiveBusSource::StandbyBus);
    for &sample in &out {
        assert!((sample - (-0.25)).abs() <= 1.0e-5);
    }
}

#[test]
fn sanitizer_flushes_nan_inf_and_denormals_on_ab_switch() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 8);
    let primary = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35,
        -1.0e-38,
        0.5,
        0.0,
        -0.25,
    ];
    let standby = [
        0.0,
        f32::NAN,
        1.0e-32,
        f32::INFINITY,
        0.0,
        0.5,
        -1.0e-34,
        -0.25,
    ];
    let mut out = [0.0_f32; 8];
    let telemetry = {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        kernel.process_ab_switch(&[&primary], &[&standby], &mut out_slices)
    };

    for &sample in &out {
        assert!(sample.is_finite());
    }
    assert_eq!(out[0], 0.0);
    assert_eq!(out[1], 0.0);
    assert_eq!(out[2], 0.0);
    assert_eq!(out[3], 0.0);
    assert_eq!(out[4], 0.0);
    assert!((out[5] - 0.5).abs() <= 1.0e-6);
    assert_eq!(telemetry.sanitized_non_finite_count, 5);
    assert_eq!(kernel.sanitized_denormal_count(), 4);
}

#[test]
fn sanitizer_flushes_anomalies_on_song_crossfade() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 6);
    kernel.begin_song_crossfade(2.0);
    let outgoing = [f32::NAN, f32::INFINITY, 1.0e-36, 0.4, -0.4, 0.2];
    let incoming = [f32::NEG_INFINITY, 0.1, -1.0e-33, f32::NAN, 0.4, 0.2];
    let mut out = [0.0_f32; 6];

    let telemetry = {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        kernel.process_song_crossfade(&[&outgoing], &[&incoming], &mut out_slices)
    };
    for &sample in &out {
        assert!(sample.is_finite());
    }
    assert_eq!(telemetry.sanitized_non_finite_count, 4);
    assert_eq!(kernel.sanitized_denormal_count(), 2);

    let mut block_ch = [f32::NAN, 1.0e-35, 0.5];
    let rep = sanitize_block_in_place(&mut [&mut block_ch], 1, 3);
    assert_eq!(rep.non_finite_count, 1);
    assert_eq!(rep.denormal_flushed_count, 1);
    assert_eq!(block_ch, [0.0, 0.0, 0.5]);
    assert_eq!(sanitize_sample(0.0), (0.0, false, false));
}

#[test]
fn rt_zero_alloc_on_ab_switch_and_song_crossfade() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 2, 128);
    let primary_l = [0.25_f32; 128];
    let primary_r = [-0.25_f32; 128];
    let standby_l = [0.5_f32; 128];
    let standby_r = [-0.5_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    let latencies = [32_u32, 128, 256, 512];
    let mut mask = [false; 4];

    assert_no_alloc(|| {
        kernel.set_low_latency_mode(LowLatencyMode::LiveBypassHighLatency {
            threshold_samples: 128,
        });
        let _ = kernel.apply_insert_latencies(&latencies, &mut mask);
        kernel.command_bus_switch(ActiveBusSource::StandbyBus, 5.0);
        {
            let mut out_slices: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
            let _ = kernel.process_ab_switch(
                &[&primary_l, &primary_r],
                &[&standby_l, &standby_r],
                &mut out_slices,
            );
        }
        kernel.begin_song_crossfade(5.0);
        {
            let mut out_slices: [&mut [f32]; 2] = [&mut out_l, &mut out_r];
            let _ = kernel.process_song_crossfade(
                &[&primary_l, &primary_r],
                &[&standby_l, &standby_r],
                &mut out_slices,
            );
        }
        kernel.reset();
    });
}

#[test]
fn mismatched_channel_and_frame_lengths_are_safe() {
    let mut kernel = LiveLowLatencyBypassKernel::new(-1.0, 2, 16);
    assert!((kernel.sample_rate_hz() - DEFAULT_SAMPLE_RATE_HZ).abs() <= 1.0e-6);
    assert_eq!(kernel.max_channels(), 2);
    assert_eq!(kernel.max_block_frames(), 16);

    let short_primary = [0.5_f32; 4];
    let mut out_l = [9.0_f32; 8];
    let mut out_r = [9.0_f32; 6];
    let mut out_extra = [9.0_f32; 8];
    let mut out_slices: [&mut [f32]; 3] = [&mut out_l, &mut out_r, &mut out_extra];

    let _ = kernel.process_ab_switch(&[&short_primary], &[], &mut out_slices);
    assert!((out_l[0] - 0.5).abs() <= 1.0e-6);
    assert_eq!(out_l[4], 0.0);
    assert_eq!(out_r[0], 0.0);
    assert_eq!(out_extra[0], 9.0);
}

#[test]
fn reset_restores_clean_initial_state() {
    let mut kernel = LiveLowLatencyBypassKernel::new(48_000.0, 1, 32);
    kernel.set_low_latency_mode(LowLatencyMode::EmergencyDirect);
    let mut mask = [false; 2];
    let _ = kernel.apply_insert_latencies(&[64, 256], &mut mask);
    kernel.command_bus_switch(ActiveBusSource::StandbyBus, 0.0);
    kernel.begin_song_crossfade(0.0);

    let primary = [f32::NAN; 32];
    let standby = [0.5_f32; 32];
    let mut out = [0.0_f32; 32];
    {
        let mut out_slices: [&mut [f32]; 1] = [&mut out];
        let _ = kernel.process_ab_switch(&[&primary], &[&standby], &mut out_slices);
    }

    kernel.reset();
    let telemetry = kernel.telemetry();
    assert_eq!(kernel.low_latency_mode(), LowLatencyMode::NormalPdc);
    assert_eq!(telemetry.effective_latency_samples, 0);
    assert_eq!(telemetry.bypassed_insert_count, 0);
    assert_eq!(telemetry.active_bus, ActiveBusSource::PrimaryBus);
    assert_eq!(telemetry.crossfade_progress, 0.0);
    assert_eq!(telemetry.sanitized_non_finite_count, 0);
    assert_eq!(telemetry.peak_delta_on_switch, 0.0);
    assert_eq!(kernel.sanitized_denormal_count(), 0);
}

#[test]
fn source_hygiene_guard() {
    let sources: [(&str, &str); 6] = [
        ("mod.rs", include_str!("mod.rs")),
        ("sanitizer.rs", include_str!("sanitizer.rs")),
        ("latency_guard.rs", include_str!("latency_guard.rs")),
        ("song_crossfader.rs", include_str!("song_crossfader.rs")),
        (
            "redundancy_ab_switch.rs",
            include_str!("redundancy_ab_switch.rs"),
        ),
        ("tests.rs", include_str!("tests.rs")),
    ];

    let forbidden: [&str; 12] = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "wrap"),
        concat!("ex", "pect("),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unim", "plemented!"),
    ];

    for (name, content) in sources {
        for token in forbidden {
            assert!(
                !content.contains(token),
                "forbidden token found in {name}: {token}"
            );
        }
    }
}
