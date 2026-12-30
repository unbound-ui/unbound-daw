use super::*;
use crate::BLOCK_FRAMES;
use assert_no_alloc::assert_no_alloc;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

fn synth_percussion_loop(
    sample_rate: u32,
    bpm_milli: u32,
    bar_count: usize,
    hit_step_positions: &[usize],
) -> (Vec<f32>, Vec<usize>) {
    let bpm = f64::from(bpm_milli) * 0.001;
    let frames_per_beat = f64::from(sample_rate) * 60.0 / bpm;
    let frames_per_step = frames_per_beat / 4.0;
    let total_frames = (frames_per_beat * 4.0 * (bar_count as f64)).round() as usize;
    let mut buf = vec![0.0_f32; total_frames];
    let mut expected_frames = Vec::with_capacity(hit_step_positions.len());

    let mut lcg: u64 = 0x517C_C1B7_2722_0A95;
    for (idx, &step) in hit_step_positions.iter().enumerate() {
        let start = ((step as f64) * frames_per_step).round() as usize;
        if start >= total_frames {
            continue;
        }
        expected_frames.push(start);
        let hit_len = ((f64::from(sample_rate) * 0.075).round() as usize).min(total_frames - start);
        let amp = if idx % 4 == 0 {
            0.95_f64
        } else if idx % 2 == 0 {
            0.78_f64
        } else {
            0.62_f64
        };
        let base_freq = match idx % 3 {
            0 => 72.0_f64,
            1 => 210.0_f64,
            _ => 3200.0_f64,
        };
        for k in 0..hit_len {
            let t = (k as f64) / f64::from(sample_rate);
            lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
            let noise = ((lcg >> 33) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;
            let body = (2.0 * PI * base_freq * t).sin() * (-t * 42.0).exp();
            let snap = noise * (-t * 160.0).exp() * 0.45;
            let sample = ((body * 0.8 + snap) * amp) as f32;
            buf[start + k] = (buf[start + k] + sample).clamp(-1.0, 1.0);
        }
    }

    (buf, expected_frames)
}

#[test]
fn synthetic_loop_transient_detection_recall_precision_and_zero_cross_snap() {
    let sr = 44_100_u32;
    let bpm_milli = 120_000_u32;
    let steps = [0_usize, 2, 4, 6, 8, 10, 12, 14];
    let (loop_buf, expected) = synth_percussion_loop(sr, bpm_milli, 1, &steps);

    let cfg = DrumSlicerConfig {
        sample_rate: sr,
        sensitivity: 0.65,
        flux_weight: 0.55,
        min_slice_ms: 80.0,
        zero_cross_window_ms: 2.0,
        max_slices: 16,
        source_bpm_milli: bpm_milli,
        target_bpm_milli: bpm_milli,
    };

    let mut engine = DrumLoopSlicerEngine::new(DEFAULT_FFT_SIZE);
    let result = engine.analyze_and_map_16_pads(&loop_buf, &cfg);

    assert_eq!(result.detected_bar_count, 1);
    let slices = result.active_slices();
    assert_eq!(
        slices.len(),
        expected.len(),
        "expected {} slices, got {}",
        expected.len(),
        slices.len()
    );

    let tolerance_frames = (f64::from(sr) * 0.008).round() as usize;
    let mut matched = 0_usize;
    for (i, (&exp_frame, slice)) in expected.iter().zip(slices.iter()).enumerate() {
        assert_eq!(slice.index, i as u8);
        assert_eq!(slice.assigned_pad, i as u8);
        assert_eq!(slice.assigned_midi_pitch, DEFAULT_BASE_MIDI_PITCH + i as u8);
        assert!(slice.start_frame < slice.end_frame);
        assert!(slice.peak_linear > 0.2);

        if slice.start_frame.abs_diff(exp_frame) <= tolerance_frames {
            matched += 1;
        }

        let s_idx = slice.start_frame;
        if s_idx > 0 && s_idx < loop_buf.len() {
            let prev = loop_buf[s_idx - 1];
            let curr = loop_buf[s_idx];
            let has_sign_flip = (prev <= 0.0 && curr >= 0.0) || (prev >= 0.0 && curr <= 0.0);
            let near_zero = curr.abs() <= 0.08;
            assert!(
                has_sign_flip || near_zero,
                "slice {i} start_frame={s_idx} failed zero-cross check: prev={prev}, curr={curr}"
            );
        }
    }
    assert_eq!(matched, expected.len());
}

#[test]
fn snap_to_zero_crossing_prefers_nearest_rising_edge() {
    let mut wave = [0.0_f32; 64];
    for (i, slot) in wave.iter_mut().enumerate() {
        *slot = (2.0 * PI * (i as f64) / 16.0).sin() as f32;
    }

    let snapped = DrumLoopSlicerEngine::snap_to_zero_crossing(&wave, 15, 6);
    assert_eq!(snapped, 16);
    assert!(wave[snapped - 1] < 0.0 && wave[snapped].abs() <= 1e-6);

    let dc_wave = [0.5_f32, 0.4, 0.1, 0.02, 0.25, 0.6];
    let min_amp_snapped = DrumLoopSlicerEngine::snap_to_zero_crossing(&dc_wave, 2, 3);
    assert_eq!(min_amp_snapped, 3);
}

#[test]
fn auto_map_caps_to_16_pads_in_chronological_order() {
    let sr = 44_100_u32;
    let bpm_milli = 120_000_u32;
    let steps: Vec<usize> = (0..24).collect();
    let (loop_buf, _) = synth_percussion_loop(sr, bpm_milli, 2, &steps);

    let cfg = DrumSlicerConfig {
        sample_rate: sr,
        sensitivity: 0.75,
        flux_weight: 0.5,
        min_slice_ms: 50.0,
        zero_cross_window_ms: 2.0,
        max_slices: 16,
        source_bpm_milli: bpm_milli,
        target_bpm_milli: bpm_milli,
    };

    let mut engine = DrumLoopSlicerEngine::new(512);
    let result = engine.analyze_and_map_16_pads(&loop_buf, &cfg);
    assert_eq!(result.detected_bar_count, 2);
    assert_eq!(result.slice_count, 16);

    let slices = result.active_slices();
    for i in 0..slices.len() {
        assert_eq!(slices[i].assigned_pad, i as u8);
        assert_eq!(
            slices[i].assigned_midi_pitch,
            DEFAULT_BASE_MIDI_PITCH + (i as u8)
        );
        if i + 1 < slices.len() {
            assert!(slices[i].start_frame < slices[i + 1].start_frame);
            assert_eq!(slices[i].end_frame, slices[i + 1].start_frame);
        } else {
            assert_eq!(slices[i].end_frame, loop_buf.len());
        }
    }
}

#[test]
fn wsola_stretch_ratios_bounded_finite_and_click_free() {
    let sr = 44_100_u32;
    let (loop_buf, _) = synth_percussion_loop(sr, 120_000, 1, &[0, 4, 8, 12]);
    let cfg = DrumSlicerConfig::default();
    let mut engine = DrumLoopSlicerEngine::new(512);
    let result = engine.analyze_and_map_16_pads(&loop_buf, &cfg);
    assert!(result.slice_count >= 4);

    let slice = result.slices[0];
    let src_len = slice.len_frames();
    let mut out = vec![0.0_f32; src_len * 2];

    for &ratio in &[0.75_f32, 1.0_f32, 1.25_f32] {
        let written = engine.render_resynced_slice(&loop_buf, &slice, ratio, &mut out);
        let expected_len = ((src_len as f64) * f64::from(ratio)).round() as usize;
        assert_eq!(written, expected_len);

        let rendered = &out[..written];
        assert!(rendered.iter().all(|v| v.is_finite()));

        let max_abs = rendered.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
        assert!(
            max_abs > 0.1 && max_abs <= 1.3,
            "ratio={ratio}: max_abs={max_abs} out of expected range"
        );

        let tail_start = written.saturating_sub(16);
        let last_sample = rendered[written - 1].abs();
        assert!(
            last_sample < 0.02,
            "ratio={ratio}: tail click detected, last_sample={last_sample}"
        );
        for i in (tail_start + 1)..written {
            let jump = (rendered[i] - rendered[i - 1]).abs();
            assert!(
                jump < 0.25,
                "ratio={ratio}: tail discontinuity jump={jump} at {i}"
            );
        }
    }
}

#[test]
fn assert_no_alloc_covers_analysis_resync_and_midi_export() {
    let sr = 44_100_u32;
    let (loop_buf, _) = synth_percussion_loop(sr, 120_000, 1, &[0, 4, 8, 12]);
    let cfg = DrumSlicerConfig {
        sample_rate: sr,
        source_bpm_milli: 120_000,
        target_bpm_milli: 135_000,
        ..DrumSlicerConfig::default()
    };

    let mut engine = DrumLoopSlicerEngine::new(512);
    let mut out_slice = vec![0.0_f32; 32_768];
    let mut rt_block = [0.0_f32; BLOCK_FRAMES];

    let (slice_count, written_frames, midi_count) = assert_no_alloc(|| {
        let res = engine.analyze_and_map_16_pads(&loop_buf, &cfg);
        let ratio = cfg.stretch_ratio();
        let written =
            engine.render_resynced_slice(&loop_buf, &res.slices[0], ratio, &mut out_slice);
        let (_events, ev_count) =
            DrumLoopSlicerEngine::export_midi_groove_events(&res, loop_buf.len(), &cfg, 960);
        let triggered = engine.trigger_pad(0);
        if triggered {
            let _ = engine.process_active_slice_block(&loop_buf, ratio, &mut rt_block);
        }
        (res.slice_count, written, ev_count)
    });

    assert!(slice_count >= 4);
    assert!(written_frames > 0);
    assert_eq!(midi_count, usize::from(slice_count));
    assert!(rt_block.iter().all(|v| v.is_finite()));
}

#[test]
fn midi_groove_export_aligns_to_target_bpm_and_is_deterministic() {
    let sr = 44_100_u32;
    let ppq = 960_u32;
    let (loop_buf, _) = synth_percussion_loop(sr, 120_000, 1, &[0, 4, 8, 12]);
    let cfg = DrumSlicerConfig {
        sample_rate: sr,
        source_bpm_milli: 120_000,
        target_bpm_milli: 140_000,
        ..DrumSlicerConfig::default()
    };

    let mut engine_a = DrumLoopSlicerEngine::new(512);
    let mut engine_b = DrumLoopSlicerEngine::new(512);
    let res_a = engine_a.analyze_and_map_16_pads(&loop_buf, &cfg);
    let res_b = engine_b.analyze_and_map_16_pads(&loop_buf, &cfg);
    assert_eq!(res_a, res_b);

    let (events_a, count_a) =
        DrumLoopSlicerEngine::export_midi_groove_events(&res_a, loop_buf.len(), &cfg, ppq);
    let (events_b, count_b) =
        DrumLoopSlicerEngine::export_midi_groove_events(&res_b, loop_buf.len(), &cfg, ppq);
    assert_eq!(count_a, count_b);
    assert_eq!(events_a[..count_a], events_b[..count_b]);
    assert!(count_a >= 4);

    let last = events_a[count_a - 1];
    let total_exported_ticks = last.tick + last.duration_ticks;
    let expected_bar_ticks = i64::from(ppq) * 4;
    assert!(
        (total_exported_ticks - expected_bar_ticks).abs() <= 2,
        "total_exported_ticks={total_exported_ticks}, expected={expected_bar_ticks}"
    );

    for ev in &events_a[..count_a] {
        assert!(ev.tick >= 0);
        assert!(ev.duration_ticks >= 1);
        assert!((1..=127).contains(&ev.velocity));
        assert!(ev.midi_pitch >= DEFAULT_BASE_MIDI_PITCH);
    }
}

#[test]
fn chaos_inputs_silence_and_nan_inf_are_safe() {
    let mut engine = DrumLoopSlicerEngine::new(0);
    let cfg = DrumSlicerConfig {
        sample_rate: 0,
        sensitivity: f32::NAN,
        flux_weight: f32::INFINITY,
        min_slice_ms: -10.0,
        zero_cross_window_ms: f32::NEG_INFINITY,
        max_slices: 0,
        source_bpm_milli: 0,
        target_bpm_milli: 0,
    };

    let empty_res = engine.analyze_and_map_16_pads(&[], &cfg);
    assert_eq!(empty_res.slice_count, 0);
    assert_eq!(empty_res.detected_bar_count, 0);

    let silence = vec![0.0_f32; 4096];
    let silence_res = engine.analyze_and_map_16_pads(&silence, &cfg);
    assert_eq!(silence_res.slice_count, 0);

    let mut chaos = vec![0.0_f32; 2048];
    chaos[0] = f32::NAN;
    chaos[1] = f32::INFINITY;
    chaos[2] = f32::NEG_INFINITY;
    chaos[3] = 1e-35_f32;
    chaos[100] = 0.8;
    chaos[101] = -0.6;
    let chaos_res = engine.analyze_and_map_16_pads(&chaos, &cfg);
    let mut out = vec![0.0_f32; 4096];
    if chaos_res.slice_count > 0 {
        let written =
            engine.render_resynced_slice(&chaos, &chaos_res.slices[0], f32::NAN, &mut out);
        assert!(out[..written].iter().all(|v| v.is_finite()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/drum_slicer_dsp");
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

    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("types.rs"));
    assert!(checked_files.contains("fft.rs"));
    assert!(checked_files.contains("detector.rs"));
    assert!(checked_files.contains("wsola.rs"));
    assert!(checked_files.contains("tests.rs"));
}
