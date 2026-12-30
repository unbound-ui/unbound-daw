use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use super::comp_seam_renderer::{
    CompSeamCurve, CompSeamFade, CompSeamRenderer, CompSeamSegment, find_zero_crossing_offset,
};
use super::input_safety_guard::{HpfCutoff, InputSafetyConfig, InputSafetyGuard};
use super::input_tuner::{DEFAULT_A4_HZ, InputTunerAnalyzer};
use super::metronome_synth::{
    MetronomeConfig, MetronomeMode, MetronomeSoundPreset, MetronomeSubdivision, MetronomeSynth,
};
use super::punch_crossfade::{PunchCrossfadeConfig, PunchCrossfadeProcessor};

#[test]
fn metronome_rt_zero_alloc_and_offline_parity() {
    let mut cfg = MetronomeConfig::new(48_000).unwrap();
    cfg.preset = MetronomeSoundPreset::Woodblock;
    cfg.mode = MetronomeMode::Always;
    cfg.subdivision = MetronomeSubdivision::Eighth;

    let total_frames = 48_000;
    let mut offline_l = vec![0.0_f32; total_frames];
    let mut offline_r = vec![0.0_f32; total_frames];
    let mut synth_offline = MetronomeSynth::new(cfg).unwrap();
    synth_offline.render_block(
        0,
        120_000,
        4,
        4,
        true,
        false,
        &mut offline_l,
        &mut offline_r,
    );

    let peak = offline_l.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    assert!(peak > 0.1, "metronome should emit audible clicks");

    let mut synth_rt = MetronomeSynth::new(cfg).unwrap();
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let block_sizes = [64, 128, 256, 512];

    assert_no_alloc(|| {
        let mut cursor = 0;
        let mut b_idx = 0;
        while cursor < total_frames {
            let chunk = block_sizes[b_idx % block_sizes.len()].min(total_frames - cursor);
            synth_rt.render_block(
                cursor as u64,
                120_000,
                4,
                4,
                true,
                false,
                &mut rt_l[cursor..cursor + chunk],
                &mut rt_r[cursor..cursor + chunk],
            );
            cursor += chunk;
            b_idx += 1;
        }
    });

    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        max_diff = max_diff.max((rt_l[i] - offline_l[i]).abs());
        max_diff = max_diff.max((rt_r[i] - offline_r[i]).abs());
    }
    assert!(max_diff <= 1e-6, "max_diff={max_diff}");
}

#[test]
fn comp_seam_renderer_zero_alloc_parity_and_click_reduction() {
    let total = 8_192;
    let take_a: Vec<f32> = (0..total)
        .map(|i| (TAU * 220.0 * (i as f64) / 48_000.0).sin() as f32)
        .collect();
    let take_b: Vec<f32> = (0..total)
        .map(|i| -(TAU * 220.0 * (i as f64) / 48_000.0).sin() as f32)
        .collect();

    let center = 4_096;
    let offset = find_zero_crossing_offset(&take_a, &take_a, &take_b, &take_b, center, 240);
    let snapped = (center as isize + offset) as usize;
    let fade_half = 128;

    let renderer = CompSeamRenderer::new(
        vec![
            CompSeamSegment {
                start_frame: 0,
                end_frame: snapped,
                take_index: 0,
            },
            CompSeamSegment {
                start_frame: snapped,
                end_frame: total,
                take_index: 1,
            },
        ],
        vec![CompSeamFade {
            seam_start: snapped - fade_half,
            seam_end: snapped + fade_half,
            outgoing_take: 0,
            incoming_take: 1,
            curve: CompSeamCurve::EqualPower,
        }],
    );

    let takes_l: [&[f32]; 2] = [&take_a, &take_b];
    let takes_r: [&[f32]; 2] = [&take_a, &take_b];

    let mut off_l = vec![0.0_f32; total];
    let mut off_r = vec![0.0_f32; total];
    renderer.render_block(0, &takes_l, &takes_r, &mut off_l, &mut off_r);

    let mut rt_l = vec![0.0_f32; total];
    let mut rt_r = vec![0.0_f32; total];
    assert_no_alloc(|| {
        let mut pos = 0;
        for &bs in [64, 128, 256, 512].iter().cycle() {
            if pos >= total {
                break;
            }
            let len = bs.min(total - pos);
            renderer.render_block(
                pos,
                &takes_l,
                &takes_r,
                &mut rt_l[pos..pos + len],
                &mut rt_r[pos..pos + len],
            );
            pos += len;
        }
    });

    let max_diff = rt_l
        .iter()
        .zip(off_l.iter())
        .fold(0.0_f32, |m, (&a, &b)| m.max((a - b).abs()));
    assert!(max_diff <= 1e-6);

    let hard_step = (take_b[center] - take_a[center - 1]).abs();
    let max_seam_step = (snapped - fade_half..snapped + fade_half)
        .map(|i| (off_l[i] - off_l[i - 1]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_seam_step < hard_step.max(0.1),
        "max_seam_step={max_seam_step}, hard_step={hard_step}"
    );
}

#[test]
fn punch_crossfade_zero_alloc_and_smooth_edges() {
    let total = 4_096;
    let existing = vec![0.5_f32; total];
    let punch = vec![-0.5_f32; total];
    let proc = PunchCrossfadeProcessor::new(PunchCrossfadeConfig {
        punch_in_frame: 1_024,
        punch_out_frame: 3_072,
        fade_in_frames: 256,
        fade_out_frames: 256,
    });
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];

    assert_no_alloc(|| {
        proc.process_block(
            0, &existing, &existing, &punch, &punch, &mut out_l, &mut out_r,
        );
    });

    assert!((out_l[100] - 0.5).abs() < 1e-5);
    assert!((out_l[2_000] + 0.5).abs() < 1e-5);
    assert!((out_l[3_900] - 0.5).abs() < 1e-5);
    for i in 1..total {
        assert!((out_l[i] - out_l[i - 1]).abs() < 0.02);
    }
}

#[test]
fn input_tuner_yin_accuracy_and_zero_alloc() {
    let sr = 48_000_u32;
    for target_hz in [82.41_f64, 440.0_f64, 1_318.5_f64] {
        let mut tuner = InputTunerAnalyzer::new(sr, DEFAULT_A4_HZ).unwrap();
        let signal: Vec<f32> = (0..8_192)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                let s = (TAU * target_hz * t).sin() + 0.3 * (TAU * 2.0 * target_hz * t).sin();
                (s * 0.5) as f32
            })
            .collect();

        let mut reading = tuner.last_reading();
        assert_no_alloc(|| {
            for chunk in signal.chunks(256) {
                reading = tuner.push_block(chunk);
            }
        });
        assert!(reading.locked, "tuner should lock on {target_hz} Hz");
        let cents_err = (1_200.0 * (f64::from(reading.freq_hz) / target_hz).log2()).abs();
        assert!(
            cents_err <= 1.5,
            "target={target_hz}Hz measured={}Hz err={cents_err:.3} cents",
            reading.freq_hz
        );
    }
}

#[test]
fn input_safety_guard_clamps_plus_6db_overload_and_zero_alloc() {
    let mut cfg = InputSafetyConfig::new(48_000).unwrap();
    cfg.hpf = HpfCutoff::Hz80;
    cfg.soft_clip_enabled = true;
    let mut guard = InputSafetyGuard::new(cfg).unwrap();

    let mut left: Vec<f32> = (0..2_048)
        .map(|i| (2.0 * (TAU * 440.0 * (i as f64) / 48_000.0).sin()) as f32)
        .collect();
    let mut right = left.clone();

    assert_no_alloc(|| {
        guard.process_block(&mut left, &mut right);
    });

    let max_peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f32, |m, &x| m.max(x.abs()));
    assert!(max_peak <= 0.99, "max_peak={max_peak}");
    assert!(left.iter().all(|x| x.is_finite()));
    assert!(guard.clipped_sample_count() > 0);
}
