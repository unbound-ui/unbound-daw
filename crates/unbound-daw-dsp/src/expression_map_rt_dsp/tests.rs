use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::expression_map_rt_dsp::{
    BlockProcessOutput, CC_EXPRESSION, CC_MODULATION, CC_VIBRATO, CcSampleTriple, CrossfadeLaw,
    DEFAULT_EVENT_RING_CAPACITY, DynamicLayerConfig, ExpressionMapRtConfig, ExpressionMapRtEngine,
    ExpressionMapRtError, FixedMidiEventRing, MIDI_CHANNEL_COUNT, RemoteKeyswitchPad,
    RingPushOutcome, RtMidiEventKind, RtMidiEventPriority, ScheduledRtMidiEvent,
    compute_layer_crossfade_gains,
};

#[test]
fn fixed_ring_preserves_keyswitch_program_cc_note_order_and_backpressure() {
    let mut ring: FixedMidiEventRing<8> = FixedMidiEventRing::new();
    assert_eq!(ring.capacity(), 8);
    assert!(ring.is_empty());

    assert_eq!(
        ring.push(ScheduledRtMidiEvent::new(
            64,
            0,
            RtMidiEventKind::NoteOn {
                pitch: 60,
                velocity: 100,
                slot_id: 2,
            },
        )),
        RingPushOutcome::Enqueued
    );
    assert_eq!(
        ring.push(ScheduledRtMidiEvent::new(
            64,
            0,
            RtMidiEventKind::ControlChange {
                controller: CC_MODULATION,
                value: 110,
            },
        )),
        RingPushOutcome::Enqueued
    );
    assert_eq!(
        ring.push(ScheduledRtMidiEvent::new(
            64,
            0,
            RtMidiEventKind::ProgramChange {
                bank_msb: Some(0),
                bank_lsb: Some(1),
                program: 4,
                slot_id: 2,
            },
        )),
        RingPushOutcome::Enqueued
    );
    assert_eq!(
        ring.push(ScheduledRtMidiEvent::new(
            64,
            0,
            RtMidiEventKind::Keyswitch {
                pitch: 24,
                velocity: 127,
                slot_id: 2,
            },
        )),
        RingPushOutcome::Enqueued
    );

    let first = ring.pop().unwrap();
    let second = ring.pop().unwrap();
    let third = ring.pop().unwrap();
    let fourth = ring.pop().unwrap();
    assert_eq!(first.kind.priority(), RtMidiEventPriority::Keyswitch);
    assert_eq!(second.kind.priority(), RtMidiEventPriority::ProgramChange);
    assert_eq!(third.kind.priority(), RtMidiEventPriority::Cc);
    assert_eq!(fourth.kind.priority(), RtMidiEventPriority::NoteOn);
    assert!(ring.is_empty());

    for i in 0..8_u64 {
        assert_eq!(
            ring.push(ScheduledRtMidiEvent::new(
                i,
                0,
                RtMidiEventKind::NoteOff {
                    pitch: 60,
                    velocity: 0,
                },
            )),
            RingPushOutcome::Enqueued
        );
    }
    assert!(ring.is_full());
    assert_eq!(
        ring.push(ScheduledRtMidiEvent::new(
            99,
            0,
            RtMidiEventKind::NoteOff {
                pitch: 60,
                velocity: 0,
            },
        )),
        RingPushOutcome::OverflowDropped { total_dropped: 1 }
    );
    assert_eq!(ring.dropped_count(), 1);
}

#[test]
fn block_scheduling_aligns_sample_offsets_and_priorities() {
    let cfg = ExpressionMapRtConfig::default();
    let mut engine: ExpressionMapRtEngine = ExpressionMapRtEngine::new(cfg).unwrap();
    assert_eq!(DEFAULT_EVENT_RING_CAPACITY, 2048);

    engine.schedule_event(ScheduledRtMidiEvent::new(
        10,
        1,
        RtMidiEventKind::NoteOn {
            pitch: 64,
            velocity: 96,
            slot_id: 7,
        },
    ));
    engine.schedule_event(ScheduledRtMidiEvent::new(
        10,
        1,
        RtMidiEventKind::Keyswitch {
            pitch: 26,
            velocity: 120,
            slot_id: 7,
        },
    ));
    engine.schedule_event(ScheduledRtMidiEvent::new(
        10,
        1,
        RtMidiEventKind::ControlChange {
            controller: CC_EXPRESSION,
            value: 90,
        },
    ));
    engine.schedule_event(ScheduledRtMidiEvent::new(
        10,
        1,
        RtMidiEventKind::ProgramChange {
            bank_msb: None,
            bank_lsb: None,
            program: 3,
            slot_id: 7,
        },
    ));
    engine.schedule_event(ScheduledRtMidiEvent::new(
        140,
        1,
        RtMidiEventKind::NoteOff {
            pitch: 64,
            velocity: 0,
        },
    ));

    let mut out = BlockProcessOutput::new();
    engine.process_block(0, &mut out);
    let emitted = out.emitted_slice();
    assert_eq!(emitted.len(), 4);
    assert_eq!(emitted[0].sample_offset, 10);
    assert_eq!(emitted[0].kind.priority(), RtMidiEventPriority::Keyswitch);
    assert_eq!(
        emitted[1].kind.priority(),
        RtMidiEventPriority::ProgramChange
    );
    assert_eq!(emitted[2].kind.priority(), RtMidiEventPriority::Cc);
    assert_eq!(emitted[3].kind.priority(), RtMidiEventPriority::NoteOn);
    assert_eq!(engine.active_slot(1), 7);
    assert_eq!(engine.pending_events(), 1);

    engine.process_block(BLOCK_FRAMES as u64, &mut out);
    assert_eq!(out.emitted_slice().len(), 1);
    assert_eq!(out.emitted_slice()[0].sample_offset, 12);
    assert_eq!(
        out.emitted_slice()[0].kind.priority(),
        RtMidiEventPriority::NoteOff
    );
}

#[test]
fn sixteen_channels_smooth_independently_and_crossfade_laws_hold() {
    let eq_cfg = DynamicLayerConfig {
        layer_count: 4,
        law: CrossfadeLaw::EqualPower,
        min_expression_gain: 0.0,
        vibrato_depth_scale: 1.0,
    };
    let eq_gains = compute_layer_crossfade_gains(
        CcSampleTriple {
            cc1: 0.5,
            cc11: 0.8,
            cc21: 0.4,
        },
        eq_cfg,
    );
    let energy: f32 = eq_gains.layer_gains.iter().map(|g| g * g).sum();
    assert!((energy - 1.0).abs() <= 1e-5);
    assert!((eq_gains.master_dynamic_gain - 0.8).abs() <= 1e-5);

    let lin_cfg = DynamicLayerConfig {
        layer_count: 4,
        law: CrossfadeLaw::Linear,
        min_expression_gain: 0.1,
        vibrato_depth_scale: 0.5,
    };
    let lin_gains = compute_layer_crossfade_gains(
        CcSampleTriple {
            cc1: 0.5,
            cc11: 0.5,
            cc21: 0.6,
        },
        lin_cfg,
    );
    let sum: f32 = lin_gains.layer_gains.iter().sum();
    assert!((sum - 1.0).abs() <= 1e-5);
    assert!((lin_gains.master_dynamic_gain - 0.55).abs() <= 1e-5);
    assert!((lin_gains.vibrato_amount - 0.3).abs() <= 1e-5);

    let cfg = ExpressionMapRtConfig {
        cc1_tau_ms: 4.0,
        cc11_tau_ms: 4.0,
        cc21_tau_ms: 4.0,
        ..ExpressionMapRtConfig::default()
    };
    let mut engine: ExpressionMapRtEngine = ExpressionMapRtEngine::new(cfg).unwrap();
    for ch in 0..MIDI_CHANNEL_COUNT {
        let val = ((ch as u8) * 8).min(127);
        engine.schedule_event(ScheduledRtMidiEvent::new(
            0,
            ch as u8,
            RtMidiEventKind::ControlChange {
                controller: CC_MODULATION,
                value: val,
            },
        ));
    }
    let mut out = BlockProcessOutput::new();
    for b in 0..24_u64 {
        engine.process_block(b * (BLOCK_FRAMES as u64), &mut out);
    }
    for (ch, env) in out.channels.iter().enumerate() {
        let expected = (((ch as u8) * 8).min(127) as f32) / 127.0;
        let actual = env.cc1[BLOCK_FRAMES - 1];
        assert!((actual - expected).abs() < 0.01);
    }
}

#[test]
fn remote_keyswitch_pad_injects_immediately_before_scheduled_notes() {
    let mut engine: ExpressionMapRtEngine =
        ExpressionMapRtEngine::new(ExpressionMapRtConfig::default()).unwrap();

    engine.schedule_event(ScheduledRtMidiEvent::new(
        0,
        2,
        RtMidiEventKind::NoteOn {
            pitch: 67,
            velocity: 112,
            slot_id: 0,
        },
    ));
    assert_eq!(
        engine.trigger_remote_pad(RemoteKeyswitchPad {
            slot_id: 42,
            channel: 2,
            keyswitch_pitch: 28,
            keyswitch_velocity: 127,
            program_change: Some(9),
            cc1_override: Some(120),
            cc11_override: Some(100),
            cc21_override: Some(64),
        }),
        RingPushOutcome::Enqueued
    );

    let mut out = BlockProcessOutput::new();
    engine.process_block(0, &mut out);
    assert_eq!(out.telemetry.remote_triggers_applied, 1);
    assert_eq!(engine.active_slot(2), 42);

    let emitted = out.emitted_slice();
    assert_eq!(emitted.len(), 6);
    assert_eq!(emitted[0].kind.priority(), RtMidiEventPriority::Keyswitch);
    assert!(emitted[0].from_remote);
    assert_eq!(
        emitted[1].kind.priority(),
        RtMidiEventPriority::ProgramChange
    );
    assert_eq!(emitted[2].kind.priority(), RtMidiEventPriority::Cc);
    assert_eq!(emitted[3].kind.priority(), RtMidiEventPriority::Cc);
    assert_eq!(emitted[4].kind.priority(), RtMidiEventPriority::Cc);
    assert_eq!(emitted[5].kind.priority(), RtMidiEventPriority::NoteOn);
    assert!(!emitted[5].from_remote);
}

#[test]
fn nan_inf_and_denormal_immunity_across_1200_blocks() {
    let mut engine: ExpressionMapRtEngine =
        ExpressionMapRtEngine::new(ExpressionMapRtConfig::default()).unwrap();

    engine
        .set_channel_cc_target_norm(0, CC_MODULATION, f64::NAN)
        .unwrap();
    engine
        .set_channel_cc_target_norm(0, CC_EXPRESSION, f64::INFINITY)
        .unwrap();
    engine
        .set_channel_cc_target_norm(0, CC_VIBRATO, f64::NEG_INFINITY)
        .unwrap();
    engine
        .set_channel_cc_target_norm(1, CC_MODULATION, 1e-320)
        .unwrap();

    let bad_gains = compute_layer_crossfade_gains(
        CcSampleTriple {
            cc1: f32::NAN,
            cc11: f32::INFINITY,
            cc21: f32::NEG_INFINITY,
        },
        DynamicLayerConfig::default(),
    );
    assert!(bad_gains.master_dynamic_gain.is_finite());
    assert!(bad_gains.vibrato_amount.is_finite());
    for g in bad_gains.layer_gains {
        assert!(g.is_finite() && !g.is_subnormal() && (0.0..=1.0).contains(&g));
    }

    let mut out = BlockProcessOutput::new();
    for block_idx in 0..1200_u64 {
        let start = block_idx * (BLOCK_FRAMES as u64);
        if block_idx % 10 == 0 {
            let ch = (block_idx % 16) as u8;
            let val = if block_idx % 20 == 0 { 0 } else { 127 };
            engine.schedule_event(ScheduledRtMidiEvent::new(
                start + (block_idx % 64),
                ch,
                RtMidiEventKind::ControlChange {
                    controller: CC_MODULATION,
                    value: val,
                },
            ));
        }
        engine.process_block(start, &mut out);
        assert_eq!(out.telemetry.frames_processed, BLOCK_FRAMES);
        for env in &out.channels {
            for i in 0..BLOCK_FRAMES {
                for v in [
                    env.cc1[i],
                    env.cc11[i],
                    env.cc21[i],
                    env.dynamic_gain[i],
                    env.primary_layer_gain[i],
                    env.secondary_layer_gain[i],
                    env.vibrato_amount[i],
                ] {
                    assert!(v.is_finite() && !v.is_subnormal());
                    assert!((0.0_f32..=1.0_f32).contains(&v));
                }
            }
        }
    }
}

#[test]
fn rt_hot_path_strictly_zero_heap_allocations() {
    let mut engine: ExpressionMapRtEngine =
        ExpressionMapRtEngine::new(ExpressionMapRtConfig::default()).unwrap();
    let mut out = BlockProcessOutput::new();

    assert_no_alloc(|| {
        for block_idx in 0..256_u64 {
            let start = block_idx * (BLOCK_FRAMES as u64);
            let ch = (block_idx % 16) as u8;
            let _ = engine.schedule_event(ScheduledRtMidiEvent::new(
                start + 4,
                ch,
                RtMidiEventKind::Keyswitch {
                    pitch: 24 + (ch % 12),
                    velocity: 120,
                    slot_id: (block_idx as u32) + 1,
                },
            ));
            let _ = engine.schedule_event(ScheduledRtMidiEvent::new(
                start + 4,
                ch,
                RtMidiEventKind::ControlChange {
                    controller: CC_MODULATION,
                    value: ((block_idx * 7) % 128) as u8,
                },
            ));
            let _ = engine.schedule_event(ScheduledRtMidiEvent::new(
                start + 4,
                ch,
                RtMidiEventKind::NoteOn {
                    pitch: 60 + (ch % 12),
                    velocity: 100,
                    slot_id: (block_idx as u32) + 1,
                },
            ));
            if block_idx % 16 == 0 {
                let _ = engine.trigger_remote_pad(RemoteKeyswitchPad {
                    slot_id: 99,
                    channel: ch,
                    keyswitch_pitch: 30,
                    keyswitch_velocity: 110,
                    program_change: Some(2),
                    cc1_override: Some(96),
                    cc11_override: Some(112),
                    cc21_override: Some(48),
                });
            }
            engine.process_block(start, &mut out);
        }
    });

    assert_eq!(out.telemetry.frames_processed, BLOCK_FRAMES);
}

#[test]
fn rt_chunked_matches_offline_equivalent_within_1e6() {
    let cfg = ExpressionMapRtConfig {
        sample_rate_hz: 48_000.0,
        cc1_tau_ms: 8.0,
        cc11_tau_ms: 6.0,
        cc21_tau_ms: 14.0,
        layer_config: DynamicLayerConfig {
            layer_count: 5,
            law: CrossfadeLaw::EqualPower,
            min_expression_gain: 0.05,
            vibrato_depth_scale: 0.85,
        },
    };

    let total_blocks = 24_usize;
    let total_frames = total_blocks * BLOCK_FRAMES;

    let mut events = Vec::new();
    for step in 0..48_u64 {
        let sample = step * 60 + 7;
        let ch = (step % 4) as u8;
        events.push(ScheduledRtMidiEvent::new(
            sample,
            ch,
            RtMidiEventKind::NoteOn {
                pitch: 60 + (step % 12) as u8,
                velocity: 100,
                slot_id: (step as u32) + 10,
            },
        ));
        events.push(ScheduledRtMidiEvent::new(
            sample,
            ch,
            RtMidiEventKind::Keyswitch {
                pitch: 24 + (step % 6) as u8,
                velocity: 127,
                slot_id: (step as u32) + 10,
            },
        ));
        events.push(ScheduledRtMidiEvent::new(
            sample,
            ch,
            RtMidiEventKind::ControlChange {
                controller: CC_MODULATION,
                value: ((step * 17) % 128) as u8,
            },
        ));
        events.push(ScheduledRtMidiEvent::new(
            sample + 3,
            ch,
            RtMidiEventKind::ControlChange {
                controller: CC_EXPRESSION,
                value: (32 + (step * 11) % 96) as u8,
            },
        ));
        events.push(ScheduledRtMidiEvent::new(
            sample + 5,
            ch,
            RtMidiEventKind::ControlChange {
                controller: CC_VIBRATO,
                value: ((step * 9) % 128) as u8,
            },
        ));
    }

    let remote_triggers = vec![
        (
            (BLOCK_FRAMES * 3) as u64,
            RemoteKeyswitchPad {
                slot_id: 500,
                channel: 0,
                keyswitch_pitch: 31,
                keyswitch_velocity: 120,
                program_change: Some(5),
                cc1_override: Some(115),
                cc11_override: Some(108),
                cc21_override: Some(40),
            },
        ),
        (
            (BLOCK_FRAMES * 11) as u64,
            RemoteKeyswitchPad {
                slot_id: 501,
                channel: 2,
                keyswitch_pitch: 32,
                keyswitch_velocity: 120,
                program_change: None,
                cc1_override: Some(44),
                cc11_override: Some(90),
                cc21_override: Some(72),
            },
        ),
    ];

    let offline =
        ExpressionMapRtEngine::<DEFAULT_EVENT_RING_CAPACITY>::render_offline_block_equivalent(
            cfg,
            &events,
            &remote_triggers,
            total_frames,
        )
        .unwrap();

    let mut rt_engine: ExpressionMapRtEngine = ExpressionMapRtEngine::new(cfg).unwrap();
    for ev in &events {
        assert_eq!(rt_engine.schedule_event(*ev), RingPushOutcome::Enqueued);
    }

    let mut out = BlockProcessOutput::new();
    let mut max_abs_diff = 0.0_f32;
    let mut rt_emitted_total = 0_usize;

    for block_idx in 0..total_blocks {
        let block_start = (block_idx * BLOCK_FRAMES) as u64;
        for &(trig_sample, pad) in &remote_triggers {
            if trig_sample == block_start {
                assert_eq!(rt_engine.trigger_remote_pad(pad), RingPushOutcome::Enqueued);
            }
        }
        rt_engine.process_block(block_start, &mut out);
        rt_emitted_total += out.emitted_len;

        for ch in 0..MIDI_CHANNEL_COUNT {
            for f in 0..BLOCK_FRAMES {
                let global_f = block_idx * BLOCK_FRAMES + f;
                let pairs = [
                    (out.channels[ch].cc1[f], offline.channels[ch].cc1[global_f]),
                    (
                        out.channels[ch].cc11[f],
                        offline.channels[ch].cc11[global_f],
                    ),
                    (
                        out.channels[ch].cc21[f],
                        offline.channels[ch].cc21[global_f],
                    ),
                    (
                        out.channels[ch].dynamic_gain[f],
                        offline.channels[ch].dynamic_gain[global_f],
                    ),
                    (
                        out.channels[ch].primary_layer_gain[f],
                        offline.channels[ch].primary_layer_gain[global_f],
                    ),
                    (
                        out.channels[ch].secondary_layer_gain[f],
                        offline.channels[ch].secondary_layer_gain[global_f],
                    ),
                    (
                        out.channels[ch].vibrato_amount[f],
                        offline.channels[ch].vibrato_amount[global_f],
                    ),
                ];
                for (a, b) in pairs {
                    let diff = (a - b).abs();
                    if diff > max_abs_diff {
                        max_abs_diff = diff;
                    }
                }
                assert_eq!(
                    out.channels[ch].primary_layer_index[f],
                    offline.channels[ch].primary_layer_index[global_f]
                );
                assert_eq!(
                    out.channels[ch].secondary_layer_index[f],
                    offline.channels[ch].secondary_layer_index[global_f]
                );
            }
        }
    }

    assert!(max_abs_diff <= 1e-6_f32, "max_abs_diff={max_abs_diff}");
    assert_eq!(rt_emitted_total, offline.emitted_events.len());
    assert_eq!(out.telemetry.active_slots, offline.active_slots);
}

#[test]
fn invalid_configurations_return_structured_errors() {
    let bad_sr = ExpressionMapRtConfig {
        sample_rate_hz: f64::NAN,
        ..ExpressionMapRtConfig::default()
    };
    assert!(matches!(
        ExpressionMapRtEngine::<64>::new(bad_sr),
        Err(ExpressionMapRtError::InvalidSampleRate(_))
    ));

    let bad_tau = ExpressionMapRtConfig {
        cc1_tau_ms: 0.5,
        ..ExpressionMapRtConfig::default()
    };
    assert!(matches!(
        ExpressionMapRtEngine::<64>::new(bad_tau),
        Err(ExpressionMapRtError::InvalidSmoothingTauMs(_))
    ));

    let bad_layers = ExpressionMapRtConfig {
        layer_config: DynamicLayerConfig {
            layer_count: 0,
            ..DynamicLayerConfig::default()
        },
        ..ExpressionMapRtConfig::default()
    };
    assert!(matches!(
        ExpressionMapRtEngine::<64>::new(bad_layers),
        Err(ExpressionMapRtError::InvalidLayerCount(0))
    ));

    let mut engine = ExpressionMapRtEngine::<64>::new(ExpressionMapRtConfig::default()).unwrap();
    assert!(matches!(
        engine.set_channel_cc_target_norm(16, CC_MODULATION, 0.5),
        Err(ExpressionMapRtError::InvalidChannel(16))
    ));

    let mut out = BlockProcessOutput::new();
    assert!(matches!(
        engine.process_block_frames(0, 0, &mut out),
        Err(ExpressionMapRtError::InvalidBlockFrames(0))
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/expression_map_rt_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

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
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for required in [
        "mod.rs",
        "event_ring.rs",
        "cc_smoother.rs",
        "crossfade_router.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(required), "missing {required}");
    }
    assert_eq!(checked_files.len(), 6);
}
