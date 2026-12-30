use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::smoother::DENORMAL_FLUSH_THRESHOLD;
use crate::surface_takeover_dsp::{
    BIT14_MAX, DEFAULT_SAMPLE_RATE_HZ, FeedbackSuppressReason, FixedEventRing, HardwareInputEvent,
    HardwareInputKind, HighResSmoother, MAX_SURFACE_CHANNELS, MotorFeedbackConfig,
    MotorFeedbackController, MotorFeedbackFrame, RelativeAccelCurve, RelativeEncoderConfig,
    SURFACE_TAKEOVER_BLOCK_FRAMES, SmootherConfig, SmootherMode, SurfaceChannelConfig,
    SurfaceTakeoverBank, SurfaceTakeoverChannel, TakeoverConfig, TakeoverEngine, TakeoverMode,
    TakeoverStatus, apply_accel_curve, decode_relative_ticks, render_channel_offline_reference,
    u14_to_unit, unit_to_u14,
};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

#[test]
fn rt_zero_alloc_under_assert_no_alloc() {
    let cfg = SurfaceChannelConfig {
        takeover: TakeoverConfig {
            mode: TakeoverMode::PickUp,
            ..TakeoverConfig::default()
        },
        smoother: SmootherConfig {
            mode: SmootherMode::CriticallyDamped,
            ..SmootherConfig::default()
        },
        feedback: MotorFeedbackConfig::default(),
        initial_value: 0.5,
    };
    let mut bank = SurfaceTakeoverBank::new(MAX_SURFACE_CHANNELS, cfg, DEFAULT_SAMPLE_RATE_HZ);
    let mut out_values = [0.0_f64; BLOCK_FRAMES];
    let mut out_feedback = [None; BLOCK_FRAMES];
    let events = [
        HardwareInputEvent::new(0, HardwareInputKind::Absolute14Bit(4_000)),
        HardwareInputEvent::new(16, HardwareInputKind::TouchChanged(true)),
        HardwareInputEvent::new(32, HardwareInputKind::Absolute14Bit(9_000)),
        HardwareInputEvent::new(64, HardwareInputKind::TouchChanged(false)),
        HardwareInputEvent::new(96, HardwareInputKind::HostTargetChanged(0.75)),
    ];

    assert_no_alloc(|| {
        for block in 0..32_usize {
            let ch_idx = block % MAX_SURFACE_CHANNELS;
            if let Some(ch) = bank.channel_mut(ch_idx) {
                if block == 8 {
                    ch.set_takeover_mode(TakeoverMode::ValueScaling);
                } else if block == 16 {
                    ch.set_takeover_mode(TakeoverMode::RelativeTwosComp);
                } else if block == 24 {
                    ch.set_takeover_mode(TakeoverMode::Jump);
                }
                let _ = ch.enqueue_event(HardwareInputEvent::new(
                    8,
                    HardwareInputKind::RelativeRawByte(2),
                ));
            }
            let _ = bank.process_block_channel(ch_idx, &events, &mut out_values, &mut out_feedback);
            let _ = bank.telemetry_snapshot();
        }
    });

    assert!(out_values[BLOCK_FRAMES - 1].is_finite());
}

#[test]
fn rt_block_vs_offline_parity_within_1e_6() {
    let modes = [SmootherMode::OnePole, SmootherMode::CriticallyDamped];
    let takeover_modes = [
        TakeoverMode::Jump,
        TakeoverMode::PickUp,
        TakeoverMode::ValueScaling,
        TakeoverMode::RelativeTwosComp,
    ];
    let num_blocks = 32_usize;
    let total_frames = num_blocks * SURFACE_TAKEOVER_BLOCK_FRAMES;

    for smoother_mode in modes {
        for takeover_mode in takeover_modes {
            let cfg = SurfaceChannelConfig {
                takeover: TakeoverConfig {
                    mode: takeover_mode,
                    ..TakeoverConfig::default()
                },
                smoother: SmootherConfig {
                    mode: smoother_mode,
                    tau_ms: 8.0,
                    ..SmootherConfig::default()
                },
                feedback: MotorFeedbackConfig::default(),
                initial_value: 0.4,
            };

            let global_events = [
                HardwareInputEvent::new(10, HardwareInputKind::Absolute14Bit(3_000)),
                HardwareInputEvent::new(140, HardwareInputKind::Absolute14Bit(7_500)),
                HardwareInputEvent::new(300, HardwareInputKind::TouchChanged(true)),
                HardwareInputEvent::new(450, HardwareInputKind::Absolute14Bit(12_000)),
                HardwareInputEvent::new(600, HardwareInputKind::TouchChanged(false)),
                HardwareInputEvent::new(900, HardwareInputKind::HostTargetChanged(0.2)),
                HardwareInputEvent::new(1_200, HardwareInputKind::RelativeRawByte(3)),
                HardwareInputEvent::new(1_800, HardwareInputKind::Absolute14Bit(15_500)),
                HardwareInputEvent::new(2_400, HardwareInputKind::HostTargetChanged(0.85)),
                HardwareInputEvent::new(3_100, HardwareInputKind::Absolute14Bit(1_000)),
            ];

            let mut offline_values = vec![0.0_f64; total_frames];
            let mut offline_feedback = vec![None; total_frames];
            let offline_fb_count = render_channel_offline_reference(
                0,
                cfg,
                DEFAULT_SAMPLE_RATE_HZ,
                total_frames,
                &global_events,
                &mut offline_values,
                &mut offline_feedback,
            );

            let mut rt_channel = SurfaceTakeoverChannel::new(0, cfg, DEFAULT_SAMPLE_RATE_HZ);
            let mut rt_values = vec![0.0_f64; total_frames];
            let mut rt_feedback = vec![None; total_frames];
            let mut rt_fb_count = 0_usize;

            for blk in 0..num_blocks {
                let start = blk * BLOCK_FRAMES;
                let end = start + BLOCK_FRAMES;
                let mut local_events =
                    [HardwareInputEvent::new(usize::MAX, HardwareInputKind::TouchChanged(false));
                        16];
                let mut local_len = 0_usize;
                for ev in global_events {
                    if ev.sample_offset >= start && ev.sample_offset < end && local_len < 16 {
                        local_events[local_len] =
                            HardwareInputEvent::new(ev.sample_offset - start, ev.kind);
                        local_len += 1;
                    }
                }
                let mut blk_vals = [0.0_f64; BLOCK_FRAMES];
                let mut blk_fb = [None; BLOCK_FRAMES];
                rt_fb_count += rt_channel.process_block(
                    &local_events[..local_len],
                    &mut blk_vals,
                    &mut blk_fb,
                );
                rt_values[start..end].copy_from_slice(&blk_vals);
                rt_feedback[start..end].copy_from_slice(&blk_fb);
            }

            let mut max_abs_diff = 0.0_f64;
            for i in 0..total_frames {
                let diff = (rt_values[i] - offline_values[i]).abs();
                if diff > max_abs_diff {
                    max_abs_diff = diff;
                }
                assert_eq!(rt_feedback[i], offline_feedback[i]);
            }
            assert_eq!(rt_fb_count, offline_fb_count);
            assert!(
                max_abs_diff <= 1e-6,
                "max_abs_diff {max_abs_diff} exceeded 1e-6 for {:?}/{:?}",
                smoother_mode,
                takeover_mode
            );
        }
    }
}

#[test]
fn takeover_jump_pickup_and_value_scaling_behavior() {
    let mut jump = TakeoverEngine::new(
        TakeoverConfig {
            mode: TakeoverMode::Jump,
            ..TakeoverConfig::default()
        },
        0.2,
    );
    let out = jump.apply_hardware_absolute(0.8);
    assert!((out - 0.8).abs() <= 1e-12);
    assert_eq!(jump.status(), TakeoverStatus::Locked);

    let mut pickup = TakeoverEngine::new(
        TakeoverConfig {
            mode: TakeoverMode::PickUp,
            pickup_tolerance: 0.01,
            ..TakeoverConfig::default()
        },
        0.6,
    );
    pickup.set_software_target(0.6);
    let v1 = pickup.apply_hardware_absolute(0.2);
    assert!((v1 - 0.6).abs() <= 1e-12);
    assert_eq!(pickup.status(), TakeoverStatus::AwaitingMoveUp);
    assert!(!pickup.is_locked());

    let v2 = pickup.apply_hardware_absolute(0.4);
    assert!((v2 - 0.6).abs() <= 1e-12);
    assert_eq!(pickup.status(), TakeoverStatus::AwaitingMoveUp);

    let v3 = pickup.apply_hardware_absolute(0.65);
    assert!((v3 - 0.65).abs() <= 1e-12);
    assert_eq!(pickup.status(), TakeoverStatus::Locked);
    assert!(pickup.is_locked());

    pickup.set_software_target(0.3);
    let v4 = pickup.apply_hardware_absolute(0.5);
    assert!((v4 - 0.3).abs() <= 1e-12);
    assert_eq!(pickup.status(), TakeoverStatus::AwaitingMoveDown);

    let mut scaling = TakeoverEngine::new(
        TakeoverConfig {
            mode: TakeoverMode::ValueScaling,
            scaling_snap_tolerance: 0.005,
            ..TakeoverConfig::default()
        },
        0.8,
    );
    scaling.set_software_target(0.8);
    let s0 = scaling.apply_hardware_absolute(0.2);
    assert!((s0 - 0.8).abs() <= 1e-12);
    assert_eq!(scaling.status(), TakeoverStatus::Scaling);

    let s1 = scaling.apply_hardware_absolute(0.6);
    assert!(s1 > 0.8 && s1 < 1.0);
    assert_eq!(scaling.status(), TakeoverStatus::Scaling);

    let s2 = scaling.apply_hardware_absolute(1.0);
    assert!((s2 - 1.0).abs() <= 1e-12);
    assert_eq!(scaling.status(), TakeoverStatus::Locked);
}

#[test]
fn relative_encoder_modes_and_acceleration() {
    assert_eq!(decode_relative_ticks(TakeoverMode::RelativeTwosComp, 1), 1);
    assert_eq!(decode_relative_ticks(TakeoverMode::RelativeTwosComp, 5), 5);
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeTwosComp, 127),
        -1
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeTwosComp, 120),
        -8
    );
    assert_eq!(decode_relative_ticks(TakeoverMode::RelativeTwosComp, 0), 0);

    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeBinaryOffset, 64),
        0
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeBinaryOffset, 67),
        3
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeBinaryOffset, 60),
        -4
    );

    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeSignMag, 0x01),
        1
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeSignMag, 0x06),
        6
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeSignMag, 0x41),
        -1
    );
    assert_eq!(
        decode_relative_ticks(TakeoverMode::RelativeSignMag, 0x45),
        -5
    );

    for curve in [
        RelativeAccelCurve::Linear,
        RelativeAccelCurve::Quadratic,
        RelativeAccelCurve::SoftKnee,
    ] {
        let cfg = RelativeEncoderConfig {
            step_size: 0.01,
            accel_curve: curve,
            accel_gain: 0.5,
            max_step_delta: 0.25,
        };
        let d1 = apply_accel_curve(1, cfg);
        let d4 = apply_accel_curve(4, cfg);
        let dn4 = apply_accel_curve(-4, cfg);
        assert!(d1 > 0.0);
        assert!(d4 > d1 * 4.0 - 1e-12);
        assert!((d4 + dn4).abs() <= 1e-12);
        assert!(d4 <= 0.25 + 1e-12);
    }

    let mut enc = TakeoverEngine::new(
        TakeoverConfig {
            mode: TakeoverMode::RelativeSignMag,
            ..TakeoverConfig::default()
        },
        0.5,
    );
    let up = enc.apply_relative_byte(0x04);
    assert!(up > 0.5 && up <= 1.0);
    let down = enc.apply_relative_byte(0x44);
    assert!((down - 0.5).abs() <= 1e-12);
}

#[test]
fn high_res_14bit_jitter_and_spike_suppression() {
    let cfg = SmootherConfig {
        mode: SmootherMode::CriticallyDamped,
        tau_ms: 10.0,
        adc_deadband: 2.0 / f64::from(BIT14_MAX),
        median_window: 3,
        spike_clamp_delta: 1.0,
    };
    let mut smoother = HighResSmoother::new(cfg, DEFAULT_SAMPLE_RATE_HZ, u14_to_unit(8_192));

    for i in 0..40_u16 {
        let raw = if i % 2 == 0 { 8_193 } else { 8_191 };
        let _ = smoother.push_target(u14_to_unit(raw));
        let _ = smoother.next_sample();
    }
    assert!(smoother.jitter_suppressed_count() >= 30);
    assert!((smoother.filtered_target() - u14_to_unit(8_192)).abs() <= 1e-9);

    let _ = smoother.push_target(u14_to_unit(16_000));
    assert!(
        (smoother.filtered_target() - u14_to_unit(8_192)).abs() <= 1e-3,
        "single-sample spike should be rejected by 3-tap median filter"
    );

    let _ = smoother.push_target(0.0);
    assert_eq!(smoother.filtered_target(), 0.0);
    let _ = smoother.push_target(1.0);
    assert_eq!(smoother.filtered_target(), 1.0);

    let mut prev = smoother.current();
    let mut max_step = 0.0_f64;
    for _ in 0..2_400 {
        let cur = smoother.next_sample();
        let step = (cur - prev).abs();
        if step > max_step {
            max_step = step;
        }
        prev = cur;
    }
    assert!(max_step < 0.02);
    assert!((prev - 1.0).abs() < 0.002);
}

#[test]
fn motor_feedback_rate_limit_and_anti_loopback_stress() {
    let sr = DEFAULT_SAMPLE_RATE_HZ;
    let fb_cfg = MotorFeedbackConfig {
        min_interval_ms: 8.0,
        hysteresis_deadband: 2.5 / f64::from(BIT14_MAX),
        touch_release_hold_ms: 16.0,
        echo_suppress_window_ms: 12.0,
        max_oscillation_reversals: 4,
    };
    let mut ctrl = MotorFeedbackController::new(0, fb_cfg, sr, 0.5);
    let min_samples = ctrl.min_interval_samples();
    assert_eq!(min_samples, 384);

    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0x5A17_0760));
    let mut last_emit: Option<u64> = None;
    let mut emitted_frames: Vec<MotorFeedbackFrame> = Vec::new();
    let mut host_target = 0.5_f64;

    for sample in 0..48_000_u64 {
        if sample % 1_500 == 0 {
            ctrl.set_touched(true, sample);
        } else if sample % 1_500 == 600 {
            ctrl.set_touched(false, sample);
        }

        if sample % 256 == 0 {
            let phase = (sample as f64) / 48_000.0;
            host_target =
                (0.5 + 0.4 * (phase * core::f64::consts::TAU * 2.0).sin()).clamp(0.0, 1.0);
        }

        let jitter = rng.next_f64_bipolar() * (1.5 / f64::from(BIT14_MAX));
        let noisy_target = (host_target + jitter).clamp(0.0, 1.0);

        if let Some(frame) = ctrl.poll_sample(noisy_target, sample) {
            assert!(!ctrl.is_touched());
            assert!(frame.target_normalized.is_finite());
            assert!(frame.target_14bit <= BIT14_MAX);
            if let Some(prev) = last_emit {
                let dt = frame.emit_sample - prev;
                assert!(
                    dt >= min_samples,
                    "feedback interval {dt} violated minimum {min_samples}"
                );
            }
            last_emit = Some(frame.emit_sample);
            emitted_frames.push(frame);
            ctrl.notify_hardware_move(u14_to_unit(frame.target_14bit), sample);
        }
    }

    assert!(!emitted_frames.is_empty());
    assert!(emitted_frames.len() <= (48_000 / 384) + 1);

    let mut osc_ctrl = MotorFeedbackController::new(1, fb_cfg, sr, 0.5);
    let mut osc_emits = 0_u32;
    for step in 0..40_u64 {
        let sample = step * 400;
        let target = if step % 2 == 0 { 0.55 } else { 0.45 };
        if osc_ctrl.poll_sample(target, sample).is_some() {
            osc_emits += 1;
        }
    }
    assert!(osc_emits < 40);
    assert_eq!(
        osc_ctrl.last_suppress_reason(),
        FeedbackSuppressReason::LoopGuard
    );
}

#[test]
fn nan_inf_denormal_immunity_stress() {
    let cfg = SurfaceChannelConfig {
        takeover: TakeoverConfig {
            mode: TakeoverMode::Jump,
            pickup_tolerance: f64::NAN,
            scaling_snap_tolerance: f64::INFINITY,
            relative: RelativeEncoderConfig {
                step_size: f64::NAN,
                accel_curve: RelativeAccelCurve::SoftKnee,
                accel_gain: f64::NEG_INFINITY,
                max_step_delta: f64::INFINITY,
            },
        },
        smoother: SmootherConfig {
            mode: SmootherMode::CriticallyDamped,
            tau_ms: f64::NAN,
            adc_deadband: f64::INFINITY,
            median_window: 99,
            spike_clamp_delta: f64::NEG_INFINITY,
        },
        feedback: MotorFeedbackConfig {
            min_interval_ms: f64::NAN,
            hysteresis_deadband: f64::INFINITY,
            touch_release_hold_ms: f64::NEG_INFINITY,
            echo_suppress_window_ms: f64::NAN,
            max_oscillation_reversals: 0,
        },
        initial_value: f64::NAN,
    };

    let mut ch = SurfaceTakeoverChannel::new(0, cfg, f64::NAN);
    let bad_events = [
        HardwareInputEvent::new(0, HardwareInputKind::AbsoluteNormalized(f64::NAN)),
        HardwareInputEvent::new(1, HardwareInputKind::AbsoluteNormalized(f64::INFINITY)),
        HardwareInputEvent::new(2, HardwareInputKind::AbsoluteNormalized(f64::NEG_INFINITY)),
        HardwareInputEvent::new(3, HardwareInputKind::HostTargetChanged(f64::NAN)),
        HardwareInputEvent::new(4, HardwareInputKind::AbsoluteNormalized(1e-310)),
        HardwareInputEvent::new(5, HardwareInputKind::HostTargetChanged(0.5)),
        HardwareInputEvent::new(20, HardwareInputKind::HostTargetChanged(0.0)),
    ];

    let mut vals = [0.0_f64; BLOCK_FRAMES];
    let mut fbs = [None; BLOCK_FRAMES];
    let _ = ch.process_block(&bad_events, &mut vals, &mut fbs);
    for v in vals {
        assert!(v.is_finite());
        assert!((0.0..=1.0).contains(&v));
        assert!(v == 0.0 || v.abs() >= DENORMAL_FLUSH_THRESHOLD);
    }

    for _ in 0..200 {
        let _ = ch.process_block(&[], &mut vals, &mut fbs);
    }
    for v in vals {
        assert!(v.is_finite());
        assert!(v == 0.0 || v.abs() >= DENORMAL_FLUSH_THRESHOLD);
    }
    assert_eq!(vals[BLOCK_FRAMES - 1], 0.0);
    assert_eq!(unit_to_u14(f64::NAN), 0);
    assert_eq!(unit_to_u14(f64::INFINITY), 0);
}

#[test]
fn fixed_event_ring_capacity_and_fifo_order() {
    let mut ring = FixedEventRing::<4>::new();
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), 4);

    for i in 0..4_usize {
        assert!(ring.push(HardwareInputEvent::new(
            i,
            HardwareInputKind::Absolute14Bit(i as u16)
        )));
    }
    assert!(ring.is_full());
    assert!(!ring.push(HardwareInputEvent::new(
        99,
        HardwareInputKind::Absolute14Bit(99)
    )));

    assert_eq!(
        ring.pop(),
        Some(HardwareInputEvent::new(
            0,
            HardwareInputKind::Absolute14Bit(0)
        ))
    );
    assert!(ring.push(HardwareInputEvent::new(
        4,
        HardwareInputKind::Absolute14Bit(4)
    )));

    for expected in 1..=4_usize {
        assert_eq!(
            ring.pop(),
            Some(HardwareInputEvent::new(
                expected,
                HardwareInputKind::Absolute14Bit(expected as u16)
            ))
        );
    }
    assert!(ring.is_empty());
    assert_eq!(ring.pop(), None);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/surface_takeover_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let universal_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unim", "plemented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        for forbidden in universal_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert_eq!(checked_files.len(), 7);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("types.rs"));
    assert!(checked_files.contains("takeover.rs"));
    assert!(checked_files.contains("smoother_14bit.rs"));
    assert!(checked_files.contains("feedback.rs"));
    assert!(checked_files.contains("processor.rs"));
    assert!(checked_files.contains("tests.rs"));
}
