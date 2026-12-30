use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::params::{
    FOH_PEQ_BANDS_PER_WAY, FOH_WAY_COUNT, FohDualLimiterConfig, FohPeqBandConfig,
    FohProcessorConfig, FohSpeakerDspError, FohWayConfig, FohWayRole, PeqFilterKind,
    linear_to_dbfs,
};
use super::{FohSpeakerDspError as RootError, FohSpeakerMgmtDsp};

fn bypassed_limiter_config() -> FohProcessorConfig {
    let mut cfg = FohProcessorConfig::default();
    for way in &mut cfg.ways {
        way.limiter.enabled = false;
    }
    cfg
}

fn measure_steady_rms(signal: &[f32], skip: usize) -> f64 {
    let slice = &signal[skip..];
    let sum_sq: f64 = slice.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum_sq / (slice.len() as f64)).sqrt()
}

fn make_sine(sr: u32, freq_hz: f64, frames: usize, amp: f32) -> Vec<f32> {
    (0..frames)
        .map(|n| amp * ((2.0 * PI * freq_hz * (n as f64) / (sr as f64)).sin() as f32))
        .collect()
}

#[test]
fn lr4_four_way_crossover_flat_sum_response() -> Result<(), FohSpeakerDspError> {
    let sr = 48_000_u32;
    let cfg = bypassed_limiter_config();
    let test_freqs = [
        20.0, 40.0, 80.0, 160.0, 315.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 16_000.0,
        20_000.0,
    ];

    for &freq in &test_freqs {
        let period = ((sr as f64) / freq).round().max(1.0) as usize;
        let skip = (sr as usize).max(period * 6);
        let measure_cycles = ((0.2 * freq).ceil() as usize).max(8);
        let measure_len = period * measure_cycles;
        let frames = skip + measure_len;
        let input = make_sine(sr, freq, frames, 0.5);
        let ([w0, w1, w2, w3], _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &input)?;
        let summed: Vec<f32> = (0..frames).map(|i| w0[i] + w1[i] + w2[i] + w3[i]).collect();
        let in_rms = measure_steady_rms(&input, skip);
        let out_rms = measure_steady_rms(&summed, skip);
        let diff_db = 20.0 * (out_rms / in_rms).log10();
        assert!(
            diff_db.abs() <= 0.08,
            "freq {freq} Hz sum flatness {diff_db:.4} dB exceeded +-0.08 dB"
        );

        if (freq - 80.0).abs() < 1e-6 {
            let sub_db = 20.0 * (measure_steady_rms(&w0, skip) / in_rms).log10();
            let lm_db = 20.0 * (measure_steady_rms(&w1, skip) / in_rms).log10();
            assert!((sub_db + 6.02).abs() <= 0.1, "80Hz sub={sub_db:.3} dB");
            assert!((lm_db + 6.02).abs() <= 0.1, "80Hz lm={lm_db:.3} dB");
        }
        if (freq - 500.0).abs() < 1e-6 {
            let lm_db = 20.0 * (measure_steady_rms(&w1, skip) / in_rms).log10();
            let hm_db = 20.0 * (measure_steady_rms(&w2, skip) / in_rms).log10();
            assert!((lm_db + 6.02).abs() <= 0.1, "500Hz lm={lm_db:.3} dB");
            assert!((hm_db + 6.02).abs() <= 0.1, "500Hz hm={hm_db:.3} dB");
        }
        if (freq - 2_500.0).abs() < 1e-6 {
            let hm_db = 20.0 * (measure_steady_rms(&w2, skip) / in_rms).log10();
            let hf_db = 20.0 * (measure_steady_rms(&w3, skip) / in_rms).log10();
            assert!((hm_db + 6.02).abs() <= 0.1, "2500Hz hm={hm_db:.3} dB");
            assert!((hf_db + 6.02).abs() <= 0.1, "2500Hz hf={hf_db:.3} dB");
        }
    }
    Ok(())
}

#[test]
fn fractional_delay_alignment_and_polarity() -> Result<(), FohSpeakerDspError> {
    let sr = 48_000_u32;
    let delay_ms_cases = [0.0_f32, 0.25, 12.37, 125.5, 250.0];
    let total_frames = 16_384;
    let mut impulse = vec![0.0_f32; total_frames];
    impulse[64] = 1.0;

    for &delay_ms in &delay_ms_cases {
        let mut cfg = bypassed_limiter_config();
        for way in &mut cfg.ways {
            way.hpf_enabled = false;
            way.lpf_enabled = false;
            way.delay_ms = delay_ms;
        }
        let ([w0, _, _, _], _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &impulse)?;
        let expected_pos = 64.0 + (delay_ms as f64) * (sr as f64) * 0.001;
        let mut peak_idx = 0usize;
        let mut peak_val = 0.0_f32;
        for (i, &s) in w0.iter().enumerate() {
            if s.abs() > peak_val {
                peak_val = s.abs();
                peak_idx = i;
            }
        }
        let err_samples = ((peak_idx as f64) - expected_pos).abs();
        assert!(
            err_samples <= 0.5,
            "delay {delay_ms} ms peak at {peak_idx}, expected {expected_pos:.2}"
        );
    }

    let mut cfg = bypassed_limiter_config();
    for (idx, way) in cfg.ways.iter_mut().enumerate() {
        way.hpf_enabled = false;
        way.lpf_enabled = false;
        way.polarity_inverted = idx == 1;
    }
    let sine = make_sine(sr, 1_000.0, 2_048, 0.8);
    let ([w0, w1, _, _], _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &sine)?;
    let max_res = w0
        .iter()
        .zip(w1.iter())
        .map(|(&a, &b)| (a + b).abs())
        .fold(0.0_f32, f32::max);
    let res_db = linear_to_dbfs(max_res);
    assert!(
        res_db <= -100.0,
        "polarity cancellation residual {res_db:.2} dBFS > -100 dBFS"
    );
    Ok(())
}

#[test]
fn dual_thermal_rms_and_peak_excursion_limiter() -> Result<(), FohSpeakerDspError> {
    let sr = 48_000_u32;
    let mut cfg = FohProcessorConfig::default();
    for way in &mut cfg.ways {
        way.hpf_enabled = false;
        way.lpf_enabled = false;
        way.limiter = FohDualLimiterConfig {
            rms_thermal_threshold_dbfs: -12.0,
            rms_attack_ms: 10.0,
            rms_release_ms: 120.0,
            peak_excursion_ceiling_dbfs: -1.0,
            peak_release_ms: 40.0,
            enabled: true,
        };
    }

    let overload = make_sine(sr, 1_000.0, 12_000, 0.9);
    let (_, telemetry) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &overload)?;
    assert!(telemetry.ways[0].limiter_engaged);
    assert!(telemetry.ways[0].thermal_gr_db > 1.0);

    let mut pulse = vec![0.0_f32; 2_048];
    pulse[256] = 3.981_071_7;
    pulse[257] = -3.981_071_7;
    let ([w0, w1, w2, w3], _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &pulse)?;
    let ceiling_limit_db = -1.0_f32 + 0.1_f32;
    for way in [&w0, &w1, &w2, &w3] {
        let max_abs = way.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
        let peak_db = linear_to_dbfs(max_abs);
        assert!(
            peak_db <= ceiling_limit_db,
            "transient peak {peak_db:.3} dBFS exceeded ceiling {ceiling_limit_db:.3} dBFS"
        );
    }
    Ok(())
}

#[test]
fn process_block_zero_heap_alloc_and_rt_offline_parity() -> Result<(), FohSpeakerDspError> {
    let sr = 48_000_u32;
    let mut cfg = FohProcessorConfig::default();
    cfg.air_absorption_shelf_db = 2.5;
    for (w, way) in cfg.ways.iter_mut().enumerate() {
        way.delay_ms = 1.5 + (w as f32) * 0.75;
        way.gain_db = -1.0 + (w as f32) * 0.5;
        for b in 0..FOH_PEQ_BANDS_PER_WAY {
            way.peq_bands[b] = FohPeqBandConfig {
                kind: if b % 4 == 0 {
                    PeqFilterKind::AllPassSecondOrder
                } else if b % 4 == 1 {
                    PeqFilterKind::LowShelf
                } else if b % 4 == 2 {
                    PeqFilterKind::HighShelf
                } else {
                    PeqFilterKind::Bell
                },
                freq_hz: 60.0 * (1.8_f32).powi(b as i32),
                gain_db: if b % 2 == 0 { 1.5 } else { -1.5 },
                q: 1.4,
            };
        }
    }

    let mut engine = FohSpeakerMgmtDsp::new(sr, cfg)?;
    let input_block = make_sine(sr, 440.0, 128, 0.4);
    let mut o0 = [0.0_f32; 128];
    let mut o1 = [0.0_f32; 128];
    let mut o2 = [0.0_f32; 128];
    let mut o3 = [0.0_f32; 128];

    let alloc_res = assert_no_alloc(|| -> Result<(), FohSpeakerDspError> {
        for _ in 0..512 {
            let _ = engine.process_block(
                &input_block,
                [&mut o0[..], &mut o1[..], &mut o2[..], &mut o3[..]],
            )?;
        }
        Ok(())
    });
    alloc_res?;

    let total_len = 2_048;
    let full_input = make_sine(sr, 330.0, total_len, 0.35);
    let (offline_ways, _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &full_input)?;
    for &block_size in &[32usize, 64, 128, 256, 512] {
        let mut rt = FohSpeakerMgmtDsp::new(sr, cfg)?;
        let mut r0 = vec![0.0_f32; total_len];
        let mut r1 = vec![0.0_f32; total_len];
        let mut r2 = vec![0.0_f32; total_len];
        let mut r3 = vec![0.0_f32; total_len];
        let mut pos = 0usize;
        while pos < total_len {
            let end = (pos + block_size).min(total_len);
            rt.process_block(
                &full_input[pos..end],
                [
                    &mut r0[pos..end],
                    &mut r1[pos..end],
                    &mut r2[pos..end],
                    &mut r3[pos..end],
                ],
            )?;
            pos = end;
        }
        for (rt_w, off_w) in [&r0, &r1, &r2, &r3].iter().zip(offline_ways.iter()) {
            let max_diff = rt_w
                .iter()
                .zip(off_w.iter())
                .map(|(&a, &b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                max_diff <= 1.0e-6,
                "block_size={block_size} max_abs_diff={max_diff}"
            );
        }
    }

    let mut dirty_input = vec![0.0_f32; 512];
    dirty_input[0] = f32::NAN;
    dirty_input[1] = f32::INFINITY;
    dirty_input[2] = f32::NEG_INFINITY;
    dirty_input[3] = 1.0e-40_f32;
    dirty_input[4] = -1.0e-42_f32;
    dirty_input[10] = 0.25;
    let (clean_ways, _) = FohSpeakerMgmtDsp::render_offline(sr, cfg, &dirty_input)?;
    for way in &clean_ways {
        for &s in way {
            assert!(s.is_finite());
        }
    }
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cfg = FohProcessorConfig::default();
    let e1 = FohSpeakerMgmtDsp::new(32_000, cfg).err();
    assert_eq!(e1, Some(RootError::UnsupportedSampleRate(32_000)));
    if let Some(err) = e1 {
        let msg = err.to_string();
        assert!(msg.contains("采样率"));
    }

    let mut bad_delay = cfg;
    bad_delay.ways[2].delay_ms = 300.0;
    let e2 = FohSpeakerMgmtDsp::new(48_000, bad_delay).err();
    assert!(matches!(
        e2,
        Some(FohSpeakerDspError::InvalidDelayMs { .. })
    ));
    if let Some(err) = e2 {
        assert!(err.to_string().contains("延时"));
    }

    let mut bad_xover = cfg;
    bad_xover.ways[0].lpf_hz = 24_000.0;
    let e3 = FohSpeakerMgmtDsp::new(48_000, bad_xover).err();
    assert!(matches!(
        e3,
        Some(FohSpeakerDspError::InvalidCrossoverFreq { .. })
    ));
    if let Some(err) = e3 {
        assert!(err.to_string().contains("分频频率"));
    }

    let mut bad_nan = cfg;
    bad_nan.input_trim_db = f32::NAN;
    let e4 = FohSpeakerMgmtDsp::new(48_000, bad_nan).err();
    assert!(matches!(
        e4,
        Some(FohSpeakerDspError::NonFiniteConfig("input_trim_db"))
    ));
    if let Some(err) = e4 {
        assert!(err.to_string().contains("非有限"));
    }

    let mut engine_opt = FohSpeakerMgmtDsp::new(48_000, cfg).ok();
    if let Some(engine) = engine_opt.as_mut() {
        let input = [0.0_f32; 8];
        let mut b0 = [0.0_f32; 8];
        let mut b1 = [0.0_f32; 8];
        let mut b2 = [0.0_f32; 4];
        let mut b3 = [0.0_f32; 8];
        let res = engine.process_block(&input, [&mut b0, &mut b1, &mut b2, &mut b3]);
        assert_eq!(res, Err(FohSpeakerDspError::BufferLengthMismatch));
        if let Err(err) = res {
            assert!(err.to_string().contains("缓冲区长度"));
        }
    }
}

#[test]
fn mute_master_mute_update_and_reset() -> Result<(), FohSpeakerDspError> {
    let mut cfg = bypassed_limiter_config();
    cfg.ways[0].muted = true;
    let input = make_sine(48_000, 60.0, 256, 0.5);
    let mut engine = FohSpeakerMgmtDsp::new(48_000, cfg)?;
    let mut w0 = [0.0_f32; 256];
    let mut w1 = [0.0_f32; 256];
    let mut w2 = [0.0_f32; 256];
    let mut w3 = [0.0_f32; 256];
    let _ = engine.process_block(&input, [&mut w0, &mut w1, &mut w2, &mut w3])?;
    assert!(w0.iter().all(|&s| s == 0.0));

    cfg.master_mute = true;
    cfg.ways[0].muted = false;
    engine.update_config(cfg)?;
    let _ = engine.process_block(&input, [&mut w0, &mut w1, &mut w2, &mut w3])?;
    for buf in [&w0, &w1, &w2, &w3] {
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    engine.reset();
    let snap = engine.telemetry_snapshot();
    assert_eq!(snap.clipped_samples, 0);
    assert_eq!(snap.ways.len(), FOH_WAY_COUNT);
    assert_eq!(cfg.ways[0].role, FohWayRole::Sub);
    let _ = FohWayConfig::default_for_role(FohWayRole::HighFreq);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("foh_speaker_mgmt_rt_dsp");
    let entries = fs::read_dir(&dir)?;
    let t_slash = ["/", "/"].concat();
    let t_block_open = ["/", "*"].concat();
    let t_block_close = ["*", "/"].concat();
    let t_u = ["un", "safe"].concat();
    let t_e = ["ex", "tern"].concat();
    let t_hm = ["Hash", "Map"].concat();
    let t_hs = ["Hash", "Set"].concat();
    let forbidden_all = [
        t_u.as_str(),
        t_e.as_str(),
        t_hm.as_str(),
        t_hs.as_str(),
        t_slash.as_str(),
        t_block_open.as_str(),
        t_block_close.as_str(),
    ];
    let t_uw = ["un", "wrap("].concat();
    let t_ex = ["ex", "pect("].concat();
    let t_pn = ["pa", "nic!("].concat();
    let t_td = ["to", "do!("].concat();
    let t_ui = ["unimple", "mented!("].concat();
    let forbidden_prod = [
        t_uw.as_str(),
        t_ex.as_str(),
        t_pn.as_str(),
        t_td.as_str(),
        t_ui.as_str(),
    ];

    let mut checked = 0usize;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let content = fs::read_to_string(&path)?;
        for pat in &forbidden_all {
            assert!(
                !content.contains(pat),
                "forbidden token found in {name}: {pat}"
            );
        }
        if name != "tests.rs" {
            for pat in &forbidden_prod {
                assert!(
                    !content.contains(pat),
                    "forbidden prod token found in {name}: {pat}"
                );
            }
        }
        checked += 1;
    }
    assert!(checked >= 7);
    Ok(())
}
