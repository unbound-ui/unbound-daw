use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    DEFAULT_CROSSFADE_SAMPLES, EqualPowerLoopCrossfader, MAX_CROSSFADE_SAMPLES,
    MIN_CROSSFADE_SAMPLES, RtClipDescriptor, RtLaunchCommand, RtSlotPlayState, SESSION_MAX_TRACKS,
    SampleAccurateLaunchScheduler, SessionAudioClipBuffer, SessionLaunchDspConfig,
    SessionLaunchDspEngine, SessionQuantizeGrid, TapTempoPhaseSmoother, compute_legato_start_frame,
};

fn build_sine_clip(
    frames: usize,
    freq_hz: f64,
    sample_rate_hz: f64,
    amp: f32,
) -> SessionAudioClipBuffer {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let phase = TAU * freq_hz * (i as f64) / sample_rate_hz;
        left.push((phase.sin() as f32) * amp);
        right.push((phase.cos() as f32) * amp);
    }
    SessionAudioClipBuffer::new(left, right)
}

fn build_constant_clip(frames: usize, left_val: f32, right_val: f32) -> SessionAudioClipBuffer {
    SessionAudioClipBuffer::new(vec![left_val; frames], vec![right_val; frames])
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/session_launch_engine_dsp");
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

    assert!(checked_files.len() >= 8);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("config.rs"));
    assert!(checked_files.contains("crossfader.rs"));
    assert!(checked_files.contains("tap_tempo.rs"));
    assert!(checked_files.contains("scheduler.rs"));
    assert!(checked_files.contains("telemetry.rs"));
    assert!(checked_files.contains("engine.rs"));
    assert!(checked_files.contains("tests.rs"));
}

#[test]
fn equal_power_crossfade_identity_and_ripple_within_0_05_db() {
    for &len in &[
        MIN_CROSSFADE_SAMPLES,
        DEFAULT_CROSSFADE_SAMPLES,
        1_024,
        MAX_CROSSFADE_SAMPLES,
    ] {
        let mut fader = EqualPowerLoopCrossfader::new(len);
        fader.start(len);
        let mut max_ripple_db = 0.0_f64;
        for _ in 0..len {
            let (g_out, g_in) = fader.next_gains();
            let power = g_out * g_out + g_in * g_in;
            let ripple_db = (10.0 * power.log10()).abs();
            if ripple_db > max_ripple_db {
                max_ripple_db = ripple_db;
            }
        }
        assert!(!fader.is_active());
        assert!(
            max_ripple_db <= 0.05,
            "power ripple {max_ripple_db} dB exceeded 0.05 dB for len={len}"
        );
    }

    let sr = 48_000.0;
    let total = 4_096;
    let clip_a = build_constant_clip(total, 0.5, 0.0);
    let clip_b = build_constant_clip(total, 0.0, 0.5);
    let bank = [clip_a, clip_b];
    let mut engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());

    let mut out_l = vec![0.0_f64; 1_024];
    let mut out_r = vec![0.0_f64; 1_024];
    let launch_a = [RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip: RtClipDescriptor::new(1, 0, 0, total as u64, total as u64, true),
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 64,
        sample_offset_in_block: 0,
    }];
    engine.process_block_f64(&launch_a, &bank, &mut out_l, &mut out_r);

    let mut xfade_l = vec![0.0_f64; 1_024];
    let mut xfade_r = vec![0.0_f64; 1_024];
    let launch_b = [RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip: RtClipDescriptor::new(2, 1, 0, total as u64, total as u64, true),
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 240,
        sample_offset_in_block: 100,
    }];
    engine.process_block_f64(&launch_b, &bank, &mut xfade_l, &mut xfade_r);

    let target_power = 0.25_f64;
    let mut max_db_dev = 0.0_f64;
    let mut max_step_delta = 0.0_f64;
    for i in 100..340 {
        let p = xfade_l[i] * xfade_l[i] + xfade_r[i] * xfade_r[i];
        let dev_db = (10.0 * (p / target_power).log10()).abs();
        if dev_db > max_db_dev {
            max_db_dev = dev_db;
        }
        let step_l = (xfade_l[i] - xfade_l[i - 1]).abs();
        let step_r = (xfade_r[i] - xfade_r[i - 1]).abs();
        max_step_delta = max_step_delta.max(step_l).max(step_r);
    }
    assert!(
        max_db_dev <= 0.05,
        "transient energy ripple {max_db_dev} dB exceeded 0.05 dB"
    );
    assert!(
        max_step_delta < 0.01,
        "unexpected click/pop step delta {max_step_delta}"
    );
    let _ = sr;
}

#[test]
fn legato_sample_accurate_phase_alignment_in_block() {
    assert_eq!(compute_legato_start_frame(1_500, 200, 1_000), 700);
    assert_eq!(compute_legato_start_frame(500, 100, 0), 100);

    let bank = [
        build_sine_clip(8_192, 220.0, 48_000.0, 0.4),
        build_sine_clip(8_192, 330.0, 48_000.0, 0.4),
    ];
    let mut engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());
    let mut l = [0.0_f64; 128];
    let mut r = [0.0_f64; 128];

    let cmd_start = [RtLaunchCommand::LaunchClip {
        track_slot: 3,
        clip: RtClipDescriptor::new(10, 0, 100, 1_000, 8_192, true),
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 64,
        sample_offset_in_block: 0,
    }];
    engine.process_block_f64(&cmd_start, &bank, &mut l, &mut r);
    for _ in 0..3 {
        engine.process_block_f64(&[], &bank, &mut l, &mut r);
    }

    let n_star = 37_u32;
    let expected_pa_at_n_star = 4 * 128 + u64::from(n_star);
    let dest_start = 500_u64;
    let dest_len = 400_u64;
    let expected_pb_start = compute_legato_start_frame(expected_pa_at_n_star, dest_start, dest_len);
    let remaining_in_block = 128 - u64::from(n_star);
    let expected_frame_end =
        dest_start + ((expected_pb_start - dest_start + remaining_in_block) % dest_len);

    let cmd_legato = [RtLaunchCommand::LaunchClip {
        track_slot: 3,
        clip: RtClipDescriptor::new(20, 1, dest_start, dest_len, 8_192, true),
        quantize: SessionQuantizeGrid::None,
        legato: true,
        crossfade_samples: 64,
        sample_offset_in_block: n_star,
    }];
    engine.process_block_f64(&cmd_legato, &bank, &mut l, &mut r);

    assert_eq!(engine.slot_read_frame(3), Some(expected_frame_end));
    assert_eq!(engine.telemetry().slots[3].active_clip_id, 20);
}

#[test]
fn tap_tempo_outlier_rejection_and_phase_lock() {
    let sr = 48_000_u32;
    let mut tap = TapTempoPhaseSmoother::new(120_000, sr, 40.0, 0.35);

    let target_interval_samples = 22_154_u64;
    let mut sample_pos = 0_u64;
    assert!(!tap.register_tap(sample_pos));

    for _ in 0..4 {
        for _ in 0..target_interval_samples {
            let _ = tap.advance_sample();
            sample_pos += 1;
        }
        assert!(tap.register_tap(sample_pos));
    }

    let bpm_after_valid = tap.target_bpm_milli();
    assert!(
        (129_000..=131_000).contains(&bpm_after_valid),
        "unexpected estimated bpm_milli: {bpm_after_valid}"
    );

    assert!(!tap.register_tap(sample_pos + 4_800));
    assert_eq!(tap.target_bpm_milli(), bpm_after_valid);

    let mut prev_bpm = tap.current_bpm();
    let mut max_bpm_step = 0.0_f64;
    for _ in 0..24_000 {
        let bpm = tap.advance_sample();
        let step = (bpm - prev_bpm).abs();
        if step > max_bpm_step {
            max_bpm_step = step;
        }
        prev_bpm = bpm;
        sample_pos += 1;
    }
    assert!(max_bpm_step < 0.05, "tempo jump detected: {max_bpm_step}");
    assert!((tap.current_bpm() - 130.0).abs() < 1.0);
    assert!(tap.phase_error_beats() >= -0.5 && tap.phase_error_beats() < 0.5);

    let before_lock = tap.phase_error_beats().abs();
    for _ in 0..96_000 {
        let _ = tap.advance_sample();
    }
    assert!(tap.phase_error_beats().abs() <= before_lock + 1e-9);
    assert!(tap.is_phase_locked());

    assert!(!tap.register_tap(sample_pos + 200_000));
    assert_eq!(tap.interval_count(), 0);
}

#[test]
fn zero_alloc_full_32_track_concurrent_stress() {
    let bank: Vec<SessionAudioClipBuffer> = (0..8)
        .map(|i| build_sine_clip(4_096, 110.0 + (i as f64) * 55.0, 48_000.0, 0.02))
        .collect();

    let mut engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());
    let mut launch_cmds = [RtLaunchCommand::ResetTransport {
        sample_offset_in_block: 0,
    }; SESSION_MAX_TRACKS];
    let mut switch_cmds = [RtLaunchCommand::ResetTransport {
        sample_offset_in_block: 0,
    }; SESSION_MAX_TRACKS];

    for slot in 0..SESSION_MAX_TRACKS {
        launch_cmds[slot] = RtLaunchCommand::LaunchClip {
            track_slot: slot as u8,
            clip: RtClipDescriptor::new(
                (slot as u64) + 1,
                (slot % bank.len()) as u16,
                0,
                2_048,
                4_096,
                true,
            ),
            quantize: SessionQuantizeGrid::None,
            legato: false,
            crossfade_samples: 128,
            sample_offset_in_block: (slot as u32) * 3,
        };
        switch_cmds[slot] = RtLaunchCommand::LaunchClip {
            track_slot: slot as u8,
            clip: RtClipDescriptor::new(
                (slot as u64) + 101,
                ((slot + 1) % bank.len()) as u16,
                128,
                1_536,
                4_096,
                true,
            ),
            quantize: SessionQuantizeGrid::None,
            legato: true,
            crossfade_samples: 240,
            sample_offset_in_block: (slot as u32) * 2,
        };
    }

    let tap_cmd = [RtLaunchCommand::TapTempo {
        sample_offset_in_block: 16,
    }];
    let stop_all = [RtLaunchCommand::StopAll {
        quantize: SessionQuantizeGrid::None,
        crossfade_samples: 128,
        sample_offset_in_block: 32,
    }];

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    assert_no_alloc(|| {
        engine.process_block(&launch_cmds, &bank, &mut out_l, &mut out_r);
        for block in 0..24 {
            if block == 4 || block == 12 || block == 20 {
                engine.process_block(&tap_cmd, &bank, &mut out_l, &mut out_r);
            } else if block == 10 {
                engine.process_block(&switch_cmds, &bank, &mut out_l, &mut out_r);
            } else {
                engine.process_block(&[], &bank, &mut out_l, &mut out_r);
            }
        }
        engine.process_block(&stop_all, &bank, &mut out_l, &mut out_r);
        for _ in 0..4 {
            engine.process_block(&[], &bank, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(engine.telemetry().active_slot_count, 0);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn rt_vs_offline_parity_across_block_sizes() {
    let total_frames = 4_096_usize;
    let bank = vec![
        build_sine_clip(8_192, 180.0, 48_000.0, 0.25),
        build_sine_clip(8_192, 270.0, 48_000.0, 0.25),
        build_sine_clip(8_192, 360.0, 48_000.0, 0.20),
    ];

    let global_events: Vec<(usize, RtLaunchCommand)> = vec![
        (
            0,
            RtLaunchCommand::LaunchClip {
                track_slot: 0,
                clip: RtClipDescriptor::new(1, 0, 0, 1_200, 8_192, true),
                quantize: SessionQuantizeGrid::None,
                legato: false,
                crossfade_samples: 128,
                sample_offset_in_block: 0,
            },
        ),
        (
            73,
            RtLaunchCommand::LaunchClip {
                track_slot: 1,
                clip: RtClipDescriptor::new(2, 1, 64, 1_600, 8_192, true),
                quantize: SessionQuantizeGrid::Sixteenth,
                legato: false,
                crossfade_samples: 192,
                sample_offset_in_block: 73,
            },
        ),
        (
            300,
            RtLaunchCommand::TapTempo {
                sample_offset_in_block: 300,
            },
        ),
        (
            900,
            RtLaunchCommand::LaunchClip {
                track_slot: 0,
                clip: RtClipDescriptor::new(3, 2, 128, 1_000, 8_192, true),
                quantize: SessionQuantizeGrid::None,
                legato: true,
                crossfade_samples: 240,
                sample_offset_in_block: 900,
            },
        ),
        (
            1_800,
            RtLaunchCommand::SetTargetBpm {
                bpm_milli: 132_000,
                immediate: false,
                sample_offset_in_block: 1_800,
            },
        ),
        (
            2_700,
            RtLaunchCommand::StopTrack {
                track_slot: 1,
                quantize: SessionQuantizeGrid::None,
                crossfade_samples: 160,
                sample_offset_in_block: 2_700,
            },
        ),
    ];

    let offline_cmds: Vec<RtLaunchCommand> = global_events.iter().map(|(_, c)| *c).collect();
    let mut offline_engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());
    let mut ref_l = vec![0.0_f64; total_frames];
    let mut ref_r = vec![0.0_f64; total_frames];
    offline_engine.process_block_f64(&offline_cmds, &bank, &mut ref_l, &mut ref_r);

    for &block_size in &[32_usize, 64, 128, 256] {
        let mut rt_engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());
        let mut rt_l = vec![0.0_f64; total_frames];
        let mut rt_r = vec![0.0_f64; total_frames];

        let mut offset = 0_usize;
        while offset < total_frames {
            let end = (offset + block_size).min(total_frames);
            let mut block_cmds = Vec::new();
            for &(global_pos, cmd) in &global_events {
                if global_pos >= offset && global_pos < end {
                    let local = (global_pos - offset) as u32;
                    let shifted = match cmd {
                        RtLaunchCommand::LaunchClip {
                            track_slot,
                            clip,
                            quantize,
                            legato,
                            crossfade_samples,
                            ..
                        } => RtLaunchCommand::LaunchClip {
                            track_slot,
                            clip,
                            quantize,
                            legato,
                            crossfade_samples,
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::StopTrack {
                            track_slot,
                            quantize,
                            crossfade_samples,
                            ..
                        } => RtLaunchCommand::StopTrack {
                            track_slot,
                            quantize,
                            crossfade_samples,
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::StopAll {
                            quantize,
                            crossfade_samples,
                            ..
                        } => RtLaunchCommand::StopAll {
                            quantize,
                            crossfade_samples,
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::TapTempo { .. } => RtLaunchCommand::TapTempo {
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::SetTargetBpm {
                            bpm_milli,
                            immediate,
                            ..
                        } => RtLaunchCommand::SetTargetBpm {
                            bpm_milli,
                            immediate,
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::SetGlobalQuantize { quantize, .. } => {
                            RtLaunchCommand::SetGlobalQuantize {
                                quantize,
                                sample_offset_in_block: local,
                            }
                        }
                        RtLaunchCommand::SetTimeSignature {
                            numerator,
                            denominator,
                            ..
                        } => RtLaunchCommand::SetTimeSignature {
                            numerator,
                            denominator,
                            sample_offset_in_block: local,
                        },
                        RtLaunchCommand::ResetTransport { .. } => RtLaunchCommand::ResetTransport {
                            sample_offset_in_block: local,
                        },
                    };
                    block_cmds.push(shifted);
                }
            }
            rt_engine.process_block_f64(
                &block_cmds,
                &bank,
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            );
            offset = end;
        }

        let mut max_abs_diff = 0.0_f64;
        for i in 0..total_frames {
            let dl = (ref_l[i] - rt_l[i]).abs();
            let dr = (ref_r[i] - rt_r[i]).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff={max_abs_diff} exceeded 1e-6 for block_size={block_size}"
        );
    }
}

#[test]
fn extreme_input_nan_inf_denormal_and_zero_loop_immunity() {
    let mut dirty_l = vec![0.25_f32; 512];
    let mut dirty_r = vec![-0.25_f32; 512];
    dirty_l[10] = f32::NAN;
    dirty_r[11] = f32::INFINITY;
    dirty_l[12] = f32::NEG_INFINITY;
    dirty_l[13] = f32::from_bits(1);
    dirty_r[14] = f32::from_bits((1_u32 << 31) | 1);
    dirty_l[15] = 1e-25_f32;

    let bank = [SessionAudioClipBuffer::new(dirty_l, dirty_r)];
    let bad_cfg = SessionLaunchDspConfig {
        sample_rate_hz: 0,
        block_frames: 0,
        default_crossfade_samples: 0,
        initial_bpm_milli: 0,
        time_signature_numerator: 0,
        time_signature_denominator: 0,
        default_global_quantize: SessionQuantizeGrid::Global,
        tempo_smooth_tau_ms: f64::NAN,
        phase_lock_gain: f64::INFINITY,
    };
    let mut engine = SessionLaunchDspEngine::new(bad_cfg);

    let cmds = [
        RtLaunchCommand::LaunchClip {
            track_slot: 0,
            clip: RtClipDescriptor::new(1, 0, 0, 512, 512, true),
            quantize: SessionQuantizeGrid::None,
            legato: false,
            crossfade_samples: 0,
            sample_offset_in_block: 0,
        },
        RtLaunchCommand::LaunchClip {
            track_slot: 1,
            clip: RtClipDescriptor::new(2, 0, 0, 0, 512, true),
            quantize: SessionQuantizeGrid::None,
            legato: true,
            crossfade_samples: 65_000,
            sample_offset_in_block: 5,
        },
        RtLaunchCommand::LaunchClip {
            track_slot: 99,
            clip: RtClipDescriptor::new(3, 99, 0, 128, 128, true),
            quantize: SessionQuantizeGrid::None,
            legato: false,
            crossfade_samples: 128,
            sample_offset_in_block: 9999,
        },
    ];

    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    engine.process_block(&cmds, &bank, &mut out_l, &mut out_r);

    for i in 0..256 {
        assert!(out_l[i].is_finite(), "non-finite left at {i}");
        assert!(out_r[i].is_finite(), "non-finite right at {i}");
        assert!(!out_l[i].is_subnormal(), "subnormal left at {i}");
        assert!(!out_r[i].is_subnormal(), "subnormal right at {i}");
    }
    assert!(engine.sanitized_anomaly_count() >= 3);
}

#[test]
fn quantized_launch_countdown_and_telemetry_snapshot() {
    let bank = [build_sine_clip(4_096, 440.0, 48_000.0, 0.3)];
    let mut engine = SessionLaunchDspEngine::new(SessionLaunchDspConfig::default());

    let cmd = [RtLaunchCommand::LaunchClip {
        track_slot: 2,
        clip: RtClipDescriptor::new(77, 0, 0, 2_048, 4_096, true),
        quantize: SessionQuantizeGrid::Quarter,
        legato: false,
        crossfade_samples: 128,
        sample_offset_in_block: 0,
    }];
    let mut l = [0.0_f32; 128];
    let mut r = [0.0_f32; 128];
    engine.process_block(&cmd, &bank, &mut l, &mut r);

    let snap = *engine.telemetry();
    assert_eq!(snap.queued_slot_count, 1);
    assert_eq!(snap.slots[2].state, RtSlotPlayState::QueuedLaunch);
    assert_eq!(snap.slots[2].queued_clip_id, 77);
    assert!(snap.slots[2].countdown_samples > 0);
    assert!(snap.slots[2].countdown_beats > 0.0);

    for _ in 0..200 {
        engine.process_block(&[], &bank, &mut l, &mut r);
    }

    let snap_after = *engine.telemetry();
    assert_eq!(snap_after.queued_slot_count, 0);
    assert_eq!(snap_after.active_slot_count, 1);
    assert_eq!(snap_after.slots[2].active_clip_id, 77);
    assert_eq!(snap_after.slots[2].state, RtSlotPlayState::Playing);
    assert!(snap_after.slots[2].play_progress >= 0.0 && snap_after.slots[2].play_progress <= 1.0);
    assert!(snap_after.slots[2].peak_left > 0.0 || snap_after.slots[2].peak_right > 0.0);

    assert_eq!(
        SampleAccurateLaunchScheduler::compute_quantized_target_tick(
            1_000,
            SessionQuantizeGrid::Bar1,
            SessionQuantizeGrid::Quarter,
            4,
            4,
        ),
        3_840
    );
    assert_eq!(
        SampleAccurateLaunchScheduler::compute_quantized_target_tick(
            1_000,
            SessionQuantizeGrid::Global,
            SessionQuantizeGrid::Quarter,
            4,
            4,
        ),
        1_920
    );
    assert_eq!(
        SampleAccurateLaunchScheduler::compute_quantized_target_tick(
            1_000,
            SessionQuantizeGrid::None,
            SessionQuantizeGrid::Bar1,
            4,
            4,
        ),
        1_000
    );
}
