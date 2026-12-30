use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::adaptive_music_rt_dsp::{
    ADAPTIVE_MAX_ACTIVE_STINGERS, ADAPTIVE_MAX_PENDING_COMMANDS, ADAPTIVE_MAX_SEGMENTS,
    ADAPTIVE_MAX_STINGER_SLOTS, ADAPTIVE_MAX_VERTICAL_LAYERS, ADAPTIVE_NO_SEGMENT_ID,
    AdaptiveDspError, AdaptiveMusicRtEngine, CrossfadeCurveKind, LayerRtpcMapping,
    RtAdaptiveCommand, RtpcCurveInterpolation, RtpcCurvePoint, SegmentTimingConfig,
    StingerDuckConfig, evaluate_crossfade_gains,
};
use crate::{BLOCK_FRAMES, RenderSeed};

fn make_sine_buffer(
    len: usize,
    freq_hz: f64,
    sample_rate_hz: f64,
    amp: f32,
    phase: f64,
) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let p = TAU * freq_hz * (i as f64) / sample_rate_hz + phase;
            (p.sin() as f32) * amp
        })
        .collect()
}

fn make_constant_buffer(len: usize, value: f32) -> Vec<f32> {
    vec![value; len]
}

#[test]
fn equal_power_crossfade_energy_within_0_05_db_and_zero_clicks() {
    let sr = 48_000.0_f64;
    let fade_samples = 512_u32;
    let total_frames = 2_048_usize;

    let mut max_power_dev_db = 0.0_f64;
    for k in 0..=fade_samples {
        let u = f64::from(k) / f64::from(fade_samples);
        let g = evaluate_crossfade_gains(u, CrossfadeCurveKind::EqualPowerCosSin);
        let power = g.out_gain * g.out_gain + g.in_gain * g.in_gain;
        let dev_db = (10.0 * power.log10()).abs();
        if dev_db > max_power_dev_db {
            max_power_dev_db = dev_db;
        }
    }
    assert!(
        max_power_dev_db <= 0.05,
        "equal power deviation {max_power_dev_db} dB exceeded 0.05 dB"
    );

    let mut engine = AdaptiveMusicRtEngine::new(sr as f32, RenderSeed::new(11))
        .ok()
        .unwrap();
    let seg0_l = make_sine_buffer(4_096, 750.0, sr, 0.5, 0.0);
    let seg0_r = make_sine_buffer(4_096, 750.0, sr, 0.5, 0.0);
    let seg1_l = make_sine_buffer(4_096, 750.0, sr, 0.5, std::f64::consts::FRAC_PI_2);
    let seg1_r = make_sine_buffer(4_096, 750.0, sr, 0.5, std::f64::consts::FRAC_PI_2);
    engine
        .load_segment_layer_buffer(0, 0, &seg0_l, &seg0_r)
        .ok()
        .unwrap();
    engine
        .load_segment_layer_buffer(1, 0, &seg1_l, &seg1_r)
        .ok()
        .unwrap();

    let cmds = [RtAdaptiveCommand::schedule_transition(1, 512, fade_samples)];
    let (out_l, _out_r, tel) = engine
        .render_offline_reference(&cmds, total_frames)
        .ok()
        .unwrap();
    assert_eq!(tel.active_segment_id, 1);
    assert!(!tel.is_crossfading);

    let max_step_pre = (1..512)
        .map(|i| (out_l[i] - out_l[i - 1]).abs())
        .fold(0.0_f32, f32::max);
    let boundary_start_step = (out_l[512] - out_l[511]).abs();
    let boundary_end_step = (out_l[1_024] - out_l[1_023]).abs();
    assert!(
        boundary_start_step <= max_step_pre * 1.25 + 1e-4,
        "click at crossfade start: {boundary_start_step} vs {max_step_pre}"
    );
    assert!(
        boundary_end_step <= max_step_pre * 1.25 + 1e-4,
        "click at crossfade end: {boundary_end_step} vs {max_step_pre}"
    );

    let pre_rms = (out_l[128..384]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / 256.0)
        .sqrt();
    let mid_rms = (out_l[640..896]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / 256.0)
        .sqrt();
    let rms_diff_db = (20.0 * (mid_rms / pre_rms).log10()).abs();
    assert!(
        rms_diff_db <= 0.05,
        "crossfade quadrature RMS fluctuation {rms_diff_db} dB exceeded 0.05 dB"
    );
}

#[test]
fn sample_accurate_horizontal_switch_and_bridge_segment_stitching() {
    let mut engine = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(22))
        .ok()
        .unwrap();

    let seg0 = make_constant_buffer(2_048, 0.25);
    let bridge = make_constant_buffer(512, 0.50);
    let seg2 = make_constant_buffer(2_048, 0.75);

    engine
        .load_segment_layer_buffer(0, 0, &seg0, &seg0)
        .ok()
        .unwrap();
    engine
        .load_segment_layer_buffer(1, 0, &bridge, &bridge)
        .ok()
        .unwrap();
    engine
        .load_segment_layer_buffer(2, 0, &seg2, &seg2)
        .ok()
        .unwrap();
    engine
        .set_segment_timing(
            1,
            SegmentTimingConfig {
                entry_cue_sample: 0,
                exit_cue_sample: 256,
                loop_enabled: false,
            },
        )
        .ok()
        .unwrap();

    let instant_cmds = [RtAdaptiveCommand::schedule_transition(2, 100, 0)];
    let (out_l, _, tel) = engine
        .render_offline_reference(&instant_cmds, 200)
        .ok()
        .unwrap();
    assert!((out_l[99] - 0.25).abs() < 1e-6);
    assert!((out_l[100] - 0.75).abs() < 1e-6);
    assert_eq!(tel.active_segment_id, 2);

    let bridge_cmds = [RtAdaptiveCommand::schedule_bridge_transition(1, 2, 128, 32)];
    let (bridge_l, _, bridge_tel) = engine
        .render_offline_reference(&bridge_cmds, 600)
        .ok()
        .unwrap();
    assert!((bridge_l[127] - 0.25).abs() < 1e-6);
    assert!((bridge_l[200] - 0.50).abs() < 1e-5);
    assert!((bridge_l[500] - 0.75).abs() < 1e-5);
    assert_eq!(bridge_tel.active_segment_id, 2);
    assert_eq!(bridge_tel.pending_dest_segment_id, ADAPTIVE_NO_SEGMENT_ID);
}

#[test]
fn vertical_16_layers_rtpc_smoother_zero_zipper_and_mute_solo() {
    let mut engine = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(33))
        .ok()
        .unwrap();
    engine.set_layer_smooth_ms(5.0).ok().unwrap();

    for layer_idx in 0..ADAPTIVE_MAX_VERTICAL_LAYERS {
        let buf = make_constant_buffer(4_096, 0.05);
        engine
            .load_segment_layer_buffer(0, layer_idx, &buf, &buf)
            .ok()
            .unwrap();
        let interp = match layer_idx % 5 {
            0 => RtpcCurveInterpolation::Linear,
            1 => RtpcCurveInterpolation::SCurve,
            2 => RtpcCurveInterpolation::Logarithmic,
            3 => RtpcCurveInterpolation::Exponential,
            _ => RtpcCurveInterpolation::Step,
        };
        let mapping = LayerRtpcMapping::from_points(
            0,
            &[
                RtpcCurvePoint {
                    x_norm: 0.0,
                    y_gain: 0.0,
                    interp,
                },
                RtpcCurvePoint {
                    x_norm: 1.0,
                    y_gain: 1.0,
                    interp: RtpcCurveInterpolation::Linear,
                },
            ],
            None,
        )
        .ok()
        .unwrap();
        engine
            .set_layer_rtpc_mapping(layer_idx, mapping)
            .ok()
            .unwrap();
    }

    let cmds = [
        RtAdaptiveCommand::set_rtpc(0, 1.0, 64),
        RtAdaptiveCommand::set_layer_mute(0, true, 1_500),
        RtAdaptiveCommand::set_layer_solo(1, true, 2_500),
    ];
    let (out_l, _, tel) = engine.render_offline_reference(&cmds, 4_000).ok().unwrap();

    assert!(out_l[63].abs() < 1e-6);
    let mut max_step = 0.0_f32;
    for i in 64..1_000 {
        let diff = (out_l[i] - out_l[i - 1]).abs();
        if diff > max_step {
            max_step = diff;
        }
    }
    assert!(
        max_step < 0.01,
        "zipper noise detected: max_step={max_step}"
    );
    assert!((out_l[1_499] - 0.80).abs() < 0.03);
    assert!((out_l[2_499] - 0.75).abs() < 0.03);
    assert!((out_l[3_999] - 0.05).abs() < 0.01);
    assert!(tel.layer_rms_linear[1] > tel.layer_rms_linear[0]);
    let mut tail_l = [0.0_f32; BLOCK_FRAMES];
    let mut tail_r = [0.0_f32; BLOCK_FRAMES];
    let tel_tail = engine.process_block(&mut tail_l, &mut tail_r);
    assert!((tel_tail.layer_rms_linear[1] - 0.05).abs() < 1e-3);
    assert!(tel_tail.layer_rms_linear[0] < 1e-4);
}

#[test]
fn stinger_pool_8_voices_quantized_overlay_and_smooth_ducking() {
    let mut engine = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(44))
        .ok()
        .unwrap();
    engine.set_duck_smooth_ms(5.0).ok().unwrap();

    let music = make_constant_buffer(4_096, 0.5);
    engine
        .load_segment_layer_buffer(0, 0, &music, &music)
        .ok()
        .unwrap();

    for slot in 0..9_usize {
        let stinger = make_constant_buffer(1_000, 0.05);
        engine
            .load_stinger_buffer(slot, &stinger, &stinger)
            .ok()
            .unwrap();
        engine
            .set_stinger_duck_config(
                slot,
                StingerDuckConfig {
                    duck_db: -6.0,
                    allow_retrigger: slot != 8,
                },
            )
            .ok()
            .unwrap();
    }

    let mut cmds = Vec::new();
    for slot in 0..8_u32 {
        cmds.push(RtAdaptiveCommand::trigger_stinger(
            slot,
            1.0,
            200 + u64::from(slot) * 10,
        ));
    }
    cmds.push(RtAdaptiveCommand::trigger_stinger(8, 1.0, 300));
    cmds.push(RtAdaptiveCommand::trigger_stinger(8, 1.0, 310));

    let (out_l, _, tel_end) = engine.render_offline_reference(&cmds, 3_500).ok().unwrap();
    assert!((out_l[199] - 0.5).abs() < 1e-6);

    let mut engine_mid = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(44))
        .ok()
        .unwrap();
    engine_mid.set_duck_smooth_ms(5.0).ok().unwrap();
    engine_mid
        .load_segment_layer_buffer(0, 0, &music, &music)
        .ok()
        .unwrap();
    for slot in 0..9_usize {
        let stinger = make_constant_buffer(1_000, 0.05);
        engine_mid
            .load_stinger_buffer(slot, &stinger, &stinger)
            .ok()
            .unwrap();
        engine_mid
            .set_stinger_duck_config(
                slot,
                StingerDuckConfig {
                    duck_db: -6.0,
                    allow_retrigger: slot != 8,
                },
            )
            .ok()
            .unwrap();
    }
    let (_, _, tel_mid) = engine_mid
        .render_offline_reference(&cmds, 800)
        .ok()
        .unwrap();
    assert_eq!(
        tel_mid.active_stinger_count,
        ADAPTIVE_MAX_ACTIVE_STINGERS as u8
    );
    assert!(tel_mid.stinger_duck_gain_db < -4.0);
    assert_eq!(tel_end.active_stinger_count, 0);
    assert!(tel_end.stinger_duck_gain_db > -0.2);
}

#[test]
fn denormal_nan_and_inf_immunity_across_full_pipeline() {
    let mut engine = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(55))
        .ok()
        .unwrap();

    let dirty_l = vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-40_f32,
        -1.0e-42_f32,
        0.25,
        0.0,
        -0.25,
    ];
    let dirty_r = vec![
        f32::NEG_INFINITY,
        f32::NAN,
        1.0e-41_f32,
        f32::INFINITY,
        0.5,
        -1.0e-40_f32,
        f32::NAN,
        0.1,
    ];
    engine
        .load_segment_layer_buffer(0, 0, &dirty_l, &dirty_r)
        .ok()
        .unwrap();
    engine
        .load_stinger_buffer(0, &dirty_l, &dirty_r)
        .ok()
        .unwrap();

    let cmds = [
        RtAdaptiveCommand::set_rtpc(0, f32::NAN, 0),
        RtAdaptiveCommand::trigger_stinger(0, f32::INFINITY, 2),
    ];
    let (out_l, out_r, tel) = engine.render_offline_reference(&cmds, 256).ok().unwrap();

    for i in 0..256 {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
    }
    assert!(tel.master_peak_l.is_finite() && tel.master_peak_r.is_finite());
    assert!(tel.stinger_duck_gain_db.is_finite());
}

#[test]
fn rt_hot_path_zero_heap_allocations_full_load() {
    let sr = 48_000.0_f64;
    let mut engine = AdaptiveMusicRtEngine::new(sr as f32, RenderSeed::new(66))
        .ok()
        .unwrap();

    for seg in 0..3_usize {
        for layer in 0..ADAPTIVE_MAX_VERTICAL_LAYERS {
            let freq = 110.0 + (seg as f64) * 55.0 + (layer as f64) * 20.0;
            let buf_l = make_sine_buffer(2_048, freq, sr, 0.03, 0.0);
            let buf_r = make_sine_buffer(2_048, freq, sr, 0.03, 0.3);
            engine
                .load_segment_layer_buffer(seg, layer, &buf_l, &buf_r)
                .ok()
                .unwrap();
        }
    }
    for layer in 0..ADAPTIVE_MAX_VERTICAL_LAYERS {
        let mapping = LayerRtpcMapping::from_points(
            layer % 4,
            &[
                RtpcCurvePoint {
                    x_norm: 0.0,
                    y_gain: 0.2,
                    interp: RtpcCurveInterpolation::SCurve,
                },
                RtpcCurvePoint {
                    x_norm: 1.0,
                    y_gain: 1.0,
                    interp: RtpcCurveInterpolation::Linear,
                },
            ],
            None,
        )
        .ok()
        .unwrap();
        engine.set_layer_rtpc_mapping(layer, mapping).ok().unwrap();
    }
    for stinger_slot in 0..ADAPTIVE_MAX_ACTIVE_STINGERS {
        let s = make_sine_buffer(512, 880.0 + (stinger_slot as f64) * 60.0, sr, 0.08, 0.0);
        engine
            .load_stinger_buffer(stinger_slot, &s, &s)
            .ok()
            .unwrap();
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block in 0..64_u64 {
            let block_start = block * (BLOCK_FRAMES as u64);
            if block == 4 {
                assert!(
                    engine.push_rt_command(RtAdaptiveCommand::schedule_bridge_transition(
                        1,
                        2,
                        block_start + 37,
                        256,
                    ))
                );
            }
            if block % 5 == 0 {
                let norm = ((block % 10) as f32) / 10.0;
                assert!(engine.push_rt_command(RtAdaptiveCommand::set_rtpc(
                    (block % 4) as u32,
                    norm,
                    block_start + 13,
                )));
            }
            if block % 4 == 0 {
                assert!(engine.push_rt_command(RtAdaptiveCommand::trigger_stinger(
                    (block % 8) as u32,
                    0.8,
                    block_start + 19,
                )));
            }
            if block == 20 {
                assert!(engine.push_rt_command(RtAdaptiveCommand::set_layer_mute(
                    3,
                    true,
                    block_start + 5,
                )));
            }
            if block == 30 {
                assert!(engine.push_rt_command(RtAdaptiveCommand::set_layer_solo(
                    2,
                    true,
                    block_start + 7,
                )));
            }
            if block == 40 {
                assert!(engine.push_rt_command(RtAdaptiveCommand::set_layer_solo(
                    2,
                    false,
                    block_start + 9,
                )));
            }

            let tel = engine.process_block(&mut out_l, &mut out_r);
            assert!(tel.master_peak_l.is_finite() && tel.master_peak_r.is_finite());
            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
                assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
            }
        }
    });
}

#[test]
fn rt_chunked_matches_offline_reference_within_1e6() {
    let sr = 48_000.0_f64;
    let total_frames = 4_096_usize;

    let build_engine = || {
        let mut engine = AdaptiveMusicRtEngine::new(sr as f32, RenderSeed::new(77))
            .ok()
            .unwrap();
        for seg in 0..3_usize {
            for layer in 0..4_usize {
                let freq = 220.0 + (seg as f64) * 110.0 + (layer as f64) * 45.0;
                let buf_l = make_sine_buffer(2_048, freq, sr, 0.15, 0.0);
                let buf_r = make_sine_buffer(2_048, freq * 1.01, sr, 0.15, 0.25);
                engine
                    .load_segment_layer_buffer(seg, layer, &buf_l, &buf_r)
                    .ok()
                    .unwrap();
            }
        }
        let mapping = LayerRtpcMapping::from_points(
            0,
            &[
                RtpcCurvePoint {
                    x_norm: 0.0,
                    y_gain: 0.1,
                    interp: RtpcCurveInterpolation::SCurve,
                },
                RtpcCurvePoint {
                    x_norm: 1.0,
                    y_gain: 1.0,
                    interp: RtpcCurveInterpolation::Linear,
                },
            ],
            None,
        )
        .ok()
        .unwrap();
        engine.set_layer_rtpc_mapping(1, mapping).ok().unwrap();
        engine.set_layer_pan(2, -0.4).ok().unwrap();
        engine.set_layer_pan(3, 0.4).ok().unwrap();
        let stinger = make_sine_buffer(600, 1_320.0, sr, 0.2, 0.0);
        engine
            .load_stinger_buffer(0, &stinger, &stinger)
            .ok()
            .unwrap();
        engine
            .set_segment_timing(
                1,
                SegmentTimingConfig {
                    entry_cue_sample: 0,
                    exit_cue_sample: 512,
                    loop_enabled: false,
                },
            )
            .ok()
            .unwrap();
        engine
    };

    let commands = [
        RtAdaptiveCommand::set_rtpc(0, 0.85, 137),
        RtAdaptiveCommand::trigger_stinger(0, 0.9, 311),
        RtAdaptiveCommand::schedule_bridge_transition(1, 2, 703, 192),
        RtAdaptiveCommand::set_layer_mute(0, true, 1_517),
        RtAdaptiveCommand::set_rtpc(0, 0.25, 2_219),
        RtAdaptiveCommand::trigger_stinger(0, 0.6, 2_901),
        RtAdaptiveCommand::stop_all(3_700),
    ];

    let mut offline_engine = build_engine();
    let (ref_l, ref_r, _) = offline_engine
        .render_offline_reference(&commands, total_frames)
        .ok()
        .unwrap();

    for block_size in [32_usize, 64, 128, 256] {
        let mut rt_engine = build_engine();
        for &cmd in &commands {
            assert!(rt_engine.push_rt_command(cmd));
        }
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut offset = 0_usize;
        while offset < total_frames {
            let chunk = block_size.min(total_frames - offset);
            let _ = rt_engine.process_block(
                &mut rt_l[offset..offset + chunk],
                &mut rt_r[offset..offset + chunk],
            );
            offset += chunk;
        }
        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            let dl = (rt_l[i] - ref_l[i]).abs();
            let dr = (rt_r[i] - ref_r[i]).abs();
            max_diff = max_diff.max(dl).max(dr);
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} exceeded 1e-6 tolerance: max_diff={max_diff}"
        );
    }
}

#[test]
fn validation_and_error_guards() {
    assert_eq!(
        AdaptiveMusicRtEngine::new(0.0, RenderSeed::new(1)).err(),
        Some(AdaptiveDspError::InvalidSampleRate {
            sample_rate_hz: 0.0
        })
    );
    assert!(AdaptiveMusicRtEngine::new(f32::NAN, RenderSeed::new(1)).is_err());

    let mut engine = AdaptiveMusicRtEngine::new(48_000.0, RenderSeed::new(1))
        .ok()
        .unwrap();
    let sample = [0.1_f32; 8];
    assert_eq!(
        engine.load_segment_layer_buffer(ADAPTIVE_MAX_SEGMENTS, 0, &sample, &sample),
        Err(AdaptiveDspError::SegmentSlotOutOfRange {
            slot: ADAPTIVE_MAX_SEGMENTS,
            max: ADAPTIVE_MAX_SEGMENTS,
        })
    );
    assert_eq!(
        engine.load_segment_layer_buffer(0, ADAPTIVE_MAX_VERTICAL_LAYERS, &sample, &sample),
        Err(AdaptiveDspError::LayerIndexOutOfRange {
            layer: ADAPTIVE_MAX_VERTICAL_LAYERS,
            max: ADAPTIVE_MAX_VERTICAL_LAYERS,
        })
    );
    assert_eq!(
        engine.load_segment_layer_buffer(0, 0, &sample, &[0.1_f32; 4]),
        Err(AdaptiveDspError::ChannelLengthMismatch {
            left_len: 8,
            right_len: 4,
        })
    );
    assert_eq!(
        engine.load_segment_layer_buffer(0, 0, &[], &[]),
        Err(AdaptiveDspError::EmptyAudioBuffer)
    );
    assert_eq!(
        engine.load_stinger_buffer(ADAPTIVE_MAX_STINGER_SLOTS, &sample, &sample),
        Err(AdaptiveDspError::StingerSlotOutOfRange {
            slot: ADAPTIVE_MAX_STINGER_SLOTS,
            max: ADAPTIVE_MAX_STINGER_SLOTS,
        })
    );
    assert_eq!(
        engine.render_offline_reference(&[], 0).err(),
        Some(AdaptiveDspError::InvalidRenderLength { frames: 0 })
    );

    assert!(
        LayerRtpcMapping::from_points(
            0,
            &[
                RtpcCurvePoint {
                    x_norm: 0.5,
                    y_gain: 0.5,
                    interp: RtpcCurveInterpolation::Linear,
                },
                RtpcCurvePoint {
                    x_norm: 0.5,
                    y_gain: 1.0,
                    interp: RtpcCurveInterpolation::Linear,
                },
            ],
            None,
        )
        .is_err()
    );

    for i in 0..ADAPTIVE_MAX_PENDING_COMMANDS {
        assert!(engine.push_rt_command(RtAdaptiveCommand::set_rtpc(0, 0.5, i as u64)));
    }
    assert!(!engine.push_rt_command(RtAdaptiveCommand::set_rtpc(0, 0.5, 9_999)));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/adaptive_music_rt_dsp");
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

    for expected in [
        "mod.rs",
        "config.rs",
        "crossfader.rs",
        "layer_mixer.rs",
        "stinger_pool.rs",
        "scheduler.rs",
        "engine.rs",
        "error.rs",
        "tests.rs",
    ] {
        assert!(
            checked_files.contains(expected),
            "missing expected file {expected}"
        );
    }
    assert_eq!(checked_files.len(), 9);
}
