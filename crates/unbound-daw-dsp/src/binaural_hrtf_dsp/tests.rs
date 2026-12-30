use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    AnalyticHrtfChannel, AnalyticHrtfConfig, BinauralHrtfEngine, BinauralMonitorMode,
    CHANNELS_ATMOS_714, ChannelLayoutKind, DownmixConfig, DownmixMode, EarlyReflectionNetwork,
    LfeCrossoverConfig, LfeCrossoverPreset, Lr4CrossoverChannel, RoomDimensions, SpatialDirection,
    downmix_51_to_20, downmix_714_block_to_20, downmix_714_to_20, downmix_714_to_51,
    pinna_notch_n1_hz, woodworth_itd_us,
};

const SR: f64 = 48_000.0;

#[test]
fn woodworth_itd_matches_acoustic_bounds() {
    let cfg = AnalyticHrtfConfig::default();
    let front = woodworth_itd_us(SpatialDirection::new(0.0, 0.0, 2.0), &cfg);
    let left_90 = woodworth_itd_us(SpatialDirection::new(90.0, 0.0, 2.0), &cfg);
    let right_90 = woodworth_itd_us(SpatialDirection::new(-90.0, 0.0, 2.0), &cfg);

    assert!(front.abs() <= 5.0, "front ITD out of bounds: {front}");
    assert!(
        (left_90 - 640.0).abs() <= 25.0,
        "+90 deg ITD out of bounds: {left_90}"
    );
    assert!(
        (right_90 + 640.0).abs() <= 25.0,
        "-90 deg ITD out of bounds: {right_90}"
    );
}

#[test]
fn impulse_cross_correlation_itd_matches_target() {
    let cfg = AnalyticHrtfConfig::default();
    let dir = SpatialDirection::new(90.0, 0.0, 2.0);
    let mut ch = AnalyticHrtfChannel::new(SR, cfg, dir).ok().unwrap();
    let len = 512usize;
    let mut out_l = vec![0.0; len];
    let mut out_r = vec![0.0; len];
    for i in 0..len {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = ch.process_sample(x);
        out_l[i] = l;
        out_r[i] = r;
    }

    let mut corrs = [0.0; 129];
    let mut best_idx = 64usize;
    let mut best_corr = f64::NEG_INFINITY;
    for (idx, lag) in (-64isize..=64).enumerate() {
        let mut corr = 0.0;
        for (i, sample_l) in out_l.iter().enumerate() {
            let j = i as isize + lag;
            if j >= 0 && (j as usize) < len {
                corr += sample_l * out_r[j as usize];
            }
        }
        corrs[idx] = corr;
        if corr > best_corr {
            best_corr = corr;
            best_idx = idx;
        }
    }

    let refined_lag = if best_idx > 0 && best_idx + 1 < corrs.len() {
        let y0 = corrs[best_idx - 1];
        let y1 = corrs[best_idx];
        let y2 = corrs[best_idx + 1];
        let denom = y0 - 2.0 * y1 + y2;
        let frac = if denom.abs() > 1e-18 {
            0.5 * (y0 - y2) / denom
        } else {
            0.0
        };
        (best_idx as f64 - 64.0) + frac
    } else {
        best_idx as f64 - 64.0
    };

    let measured_us = (refined_lag / SR) * 1_000_000.0;
    assert!(
        (measured_us - 640.0).abs() <= 25.0,
        "measured ITD lag {measured_us} us out of bounds"
    );

    ch.reset();
    ch.set_direction(SpatialDirection::new(0.0, 0.0, 2.0))
        .ok()
        .unwrap();
    let mut peak_l = 0usize;
    let mut peak_r = 0usize;
    let mut max_l = 0.0;
    let mut max_r = 0.0;
    for i in 0..len {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = ch.process_sample(x);
        if l.abs() > max_l {
            max_l = l.abs();
            peak_l = i;
        }
        if r.abs() > max_r {
            max_r = r.abs();
            peak_r = i;
        }
    }
    let front_us = ((peak_r as isize - peak_l as isize) as f64 / SR) * 1_000_000.0;
    assert!(front_us.abs() <= 5.0, "front peak lag {front_us} us");
}

#[test]
fn brown_duda_ild_at_4khz_exceeds_6db() {
    let cfg = AnalyticHrtfConfig::default();
    let dir = SpatialDirection::new(90.0, 0.0, 2.0);
    let mut ch = AnalyticHrtfChannel::new(SR, cfg, dir).ok().unwrap();

    let analytic_ild = ch.ild_db_at(4_000.0);
    assert!(
        analytic_ild >= 6.0,
        "analytic 4kHz ILD too low: {analytic_ild}"
    );

    let total = 4096usize;
    let skip = 1024usize;
    let mut sq_l = 0.0;
    let mut sq_r = 0.0;
    for i in 0..total {
        let x = (2.0 * PI * 4_000.0 * (i as f64) / SR).sin();
        let (l, r) = ch.process_sample(x);
        if i >= skip {
            sq_l += l * l;
            sq_r += r * r;
        }
    }
    let rms_l = (sq_l / (total - skip) as f64).sqrt();
    let rms_r = (sq_r / (total - skip) as f64).sqrt();
    let measured_ild = 20.0 * (rms_l / rms_r.max(1e-12)).log10();
    assert!(
        measured_ild >= 6.0,
        "measured 4kHz ILD too low: {measured_ild}"
    );
}

#[test]
fn pinna_notch_separation_between_low_and_high_elevation() {
    let low_hz = pinna_notch_n1_hz(-45.0, SR);
    let high_hz = pinna_notch_n1_hz(60.0, SR);
    assert!(
        high_hz - low_hz >= 1_000.0,
        "pinna notch separation {} Hz < 1000 Hz",
        high_hz - low_hz
    );

    let cfg = AnalyticHrtfConfig::default();
    let rear = AnalyticHrtfChannel::new(SR, cfg, SpatialDirection::new(180.0, 0.0, 2.0))
        .ok()
        .unwrap();
    let front = AnalyticHrtfChannel::new(SR, cfg, SpatialDirection::new(0.0, 0.0, 2.0))
        .ok()
        .unwrap();
    let rear_mag = rear.ear_magnitude_db(8_500.0, true);
    let front_mag = front.ear_magnitude_db(8_500.0, true);
    assert!(
        front_mag - rear_mag >= 4.0,
        "front-back notch delta too small: {}",
        front_mag - rear_mag
    );
}

#[test]
fn early_reflections_decay_monotonically_with_absorption() {
    let room = RoomDimensions::default();
    let mut reflective = EarlyReflectionNetwork::new(SR, 343.0, room, 0.1, 1.0)
        .ok()
        .unwrap();
    let mut absorbent = EarlyReflectionNetwork::new(SR, 343.0, room, 0.95, 1.0)
        .ok()
        .unwrap();

    let mut energy_low_abs = 0.0;
    let mut energy_high_abs = 0.0;
    for i in 0..4096 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (rl, rr) = reflective.process_sample(x, x);
        let (al, ar) = absorbent.process_sample(x, x);
        if i > 0 {
            energy_low_abs += rl * rl + rr * rr;
            energy_high_abs += al * al + ar * ar;
        }
    }
    assert!(energy_low_abs > energy_high_abs);
    assert!(energy_high_abs.is_finite());
    assert!(energy_low_abs.is_finite());
}

#[test]
fn downmix_itu_coefficients_and_lfe_switch() {
    assert_eq!(ChannelLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(ChannelLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayoutKind::Atmos714.channel_count(), 12);

    let mut frame = [0.0; CHANNELS_ATMOS_714];
    frame[3] = 1.0;

    let cfg_no_lfe = DownmixConfig {
        mode: DownmixMode::Atmos714To20,
        include_lfe: false,
        ..DownmixConfig::default()
    };
    let [l0, r0] = downmix_714_to_20(&frame, &cfg_no_lfe);
    assert!(l0.abs() < 1e-12 && r0.abs() < 1e-12);

    let cfg_with_lfe = DownmixConfig {
        mode: DownmixMode::Atmos714To20,
        include_lfe: true,
        ..DownmixConfig::default()
    };
    let [l1, r1] = downmix_714_to_20(&frame, &cfg_with_lfe);
    assert!(l1 > 0.1 && (l1 - r1).abs() < 1e-12);

    let full_scale = [1.0; CHANNELS_ATMOS_714];
    let mid_51 = downmix_714_to_51(&full_scale, &cfg_with_lfe);
    for ch in mid_51 {
        assert!((-1.000_001..=1.000_001).contains(&ch));
    }
    let [sl, sr] = downmix_51_to_20(&mid_51, &cfg_with_lfe);
    assert!(sl <= 1.000_001 && sr <= 1.000_001);

    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 4];
    let block = [full_scale; 4];
    assert!(downmix_714_block_to_20(&block, &cfg_with_lfe, &mut out_l, &mut out_r).is_ok());
}

#[test]
fn lr4_crossover_flatness_within_0_05_db() {
    for preset in [
        LfeCrossoverPreset::Hz60,
        LfeCrossoverPreset::Hz80,
        LfeCrossoverPreset::Hz100,
        LfeCrossoverPreset::Hz120,
    ] {
        let cfg = LfeCrossoverConfig::from_preset(preset);
        let xo = Lr4CrossoverChannel::new(SR, cfg).ok().unwrap();
        let mut max_err_db = 0.0_f64;
        for step in 0..=120 {
            let t = step as f64 / 120.0;
            let freq = 20.0 * (1000.0_f64).powf(t);
            let mag_db = xo.combined_magnitude_db(freq);
            max_err_db = max_err_db.max(mag_db.abs());
        }
        assert!(
            max_err_db <= 0.05,
            "LR4 {} Hz max flatness error {max_err_db} dB > 0.05 dB",
            preset.cutoff_hz()
        );
    }
}

#[test]
fn rt_hot_path_zero_alloc_and_chunk_equivalence() {
    let hrtf_cfg = AnalyticHrtfConfig::default();
    let lfe_cfg = LfeCrossoverConfig::default();
    let dm_cfg = DownmixConfig::default();

    let total_frames = 1024usize;
    let mut input = vec![[0.0; CHANNELS_ATMOS_714]; total_frames];
    for (i, frame) in input.iter_mut().enumerate() {
        let t = i as f64 / SR;
        frame[0] = (2.0 * PI * 440.0 * t).sin() * 0.35;
        frame[1] = (2.0 * PI * 660.0 * t).sin() * 0.35;
        frame[2] = (2.0 * PI * 1_000.0 * t).sin() * 0.25;
        frame[3] = (2.0 * PI * 55.0 * t).sin() * 0.4;
        frame[4] = (2.0 * PI * 3_500.0 * t).sin() * 0.2;
        frame[8] = (2.0 * PI * 5_000.0 * t).sin() * 0.15;
    }

    let mut offline_engine = BinauralHrtfEngine::new(SR, hrtf_cfg, lfe_cfg, dm_cfg)
        .ok()
        .unwrap();
    let (off_l, off_r, off_tel) = offline_engine.render_offline(&input).ok().unwrap();
    assert_eq!(off_tel.processed_frames, total_frames as u64);

    for chunk_size in [32usize, 64, 128, 256, 512] {
        let mut rt_engine = BinauralHrtfEngine::new(SR, hrtf_cfg, lfe_cfg, dm_cfg)
            .ok()
            .unwrap();
        let mut rt_l = vec![0.0; total_frames];
        let mut rt_r = vec![0.0; total_frames];
        let mut pos = 0usize;
        while pos < total_frames {
            let end = (pos + chunk_size).min(total_frames);
            let in_slice = &input[pos..end];
            let out_l_slice = &mut rt_l[pos..end];
            let out_r_slice = &mut rt_r[pos..end];
            let res =
                assert_no_alloc(|| rt_engine.process_block(in_slice, out_l_slice, out_r_slice));
            assert!(res.is_ok());
            pos = end;
        }
        let mut max_diff = 0.0_f64;
        for i in 0..total_frames {
            max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
            max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "chunk {chunk_size} max_abs_diff {max_diff} > 1e-6"
        );
    }

    let mut obj_engine = BinauralHrtfEngine::new(SR, hrtf_cfg, lfe_cfg, dm_cfg)
        .ok()
        .unwrap();
    let mono = [0.25; 128];
    let mut ol = [0.0; 128];
    let mut or = [0.0; 128];
    let dir = SpatialDirection::new(45.0, 15.0, 2.5);
    let obj_tel = assert_no_alloc(|| obj_engine.process_object_block(&mono, dir, &mut ol, &mut or));
    assert!(obj_tel.is_ok());
}

#[test]
fn nan_inf_and_denormal_immunity() {
    let mut engine = BinauralHrtfEngine::new(
        SR,
        AnalyticHrtfConfig::default(),
        LfeCrossoverConfig::default(),
        DownmixConfig::default(),
    )
    .ok()
    .unwrap();

    let mut poison = [[0.0; CHANNELS_ATMOS_714]; 64];
    poison[0][0] = f64::NAN;
    poison[1][1] = f64::INFINITY;
    poison[2][2] = f64::NEG_INFINITY;
    poison[3][3] = 1e-28;
    poison[4][4] = 1e-32;
    for frame in poison.iter_mut().skip(5) {
        frame[0] = 1e-25;
    }

    let mut out_l = [0.0; 64];
    let mut out_r = [0.0; 64];
    let tel = engine
        .process_block(&poison, &mut out_l, &mut out_r)
        .ok()
        .unwrap();
    assert!(tel.binaural_rms_l.is_finite());
    assert!(tel.binaural_rms_r.is_finite());
    assert!(tel.downmix_rms_l.is_finite());
    assert!(tel.downmix_rms_r.is_finite());
    assert!(tel.phase_correlation.is_finite());
    for i in 0..64 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }

    engine.set_monitor_mode(BinauralMonitorMode::DownmixStereo);
    let _ = engine
        .process_block(&poison, &mut out_l, &mut out_r)
        .ok()
        .unwrap();
    for i in 0..64 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/binaural_hrtf_dsp");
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
                    "forbidden token {forbidden} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "hrtf_analytic.rs",
        "early_reflections.rs",
        "downmix.rs",
        "lfe_crossover.rs",
        "engine.rs",
        "error.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
