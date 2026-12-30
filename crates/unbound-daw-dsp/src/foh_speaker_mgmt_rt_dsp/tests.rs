use core::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    FOH_PEQ_BANDS_PER_WAY, FOH_WAY_COUNT, FohDualLimiterConfig, FohPeqBandConfig,
    FohProcessorConfig, FohSpeakerDspError, FohSpeakerMgmtDsp, PeqFilterKind,
};

fn db_from_amp(amp: f64) -> f64 {
    20.0 * amp.max(1.0e-12).log10()
}

fn measure_steady_rms(signal: &[f32], skip: usize) -> f64 {
    let slice = &signal[skip.min(signal.len())..];
    if slice.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    for &s in slice {
        let v = s as f64;
        sum_sq += v * v;
    }
    (sum_sq / slice.len() as f64).sqrt()
}

fn measure_steady_rms_cycles(
    signal: &[f32],
    skip: usize,
    sample_rate_hz: u32,
    freq_hz: f64,
) -> f64 {
    let available = signal.len().saturating_sub(skip);
    if available == 0 {
        return 0.0;
    }
    let period = sample_rate_hz as f64 / freq_hz;
    let whole_cycles = (available as f64 / period).floor().max(1.0);
    let count = ((whole_cycles * period).round() as usize).min(available);
    let slice = &signal[skip..skip + count];
    let mut sum_sq = 0.0_f64;
    for &s in slice {
        let v = s as f64;
        sum_sq += v * v;
    }
    (sum_sq / slice.len() as f64).sqrt()
}

fn make_sine(sample_rate_hz: u32, freq_hz: f64, frames: usize, amp: f64) -> Vec<f32> {
    let sr = sample_rate_hz as f64;
    (0..frames)
        .map(|i| (amp * (TAU * freq_hz * i as f64 / sr).sin()) as f32)
        .collect()
}

fn make_flat_sum_config() -> FohProcessorConfig {
    FohProcessorConfig::default()
}

#[test]
fn lr4_four_way_crossover_flat_sum_response() {
    let sr = 48_000_u32;
    let config = make_flat_sum_config();
    let freqs = [
        25.0, 40.0, 80.0, 125.0, 250.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 16_000.0,
        19_500.0,
    ];
    let frames = 16_384_usize;
    let skip = 8_192_usize;

    for &f in &freqs {
        let input = make_sine(sr, f, frames, 0.5);
        let Ok((ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, config, &input) else {
            panic!("离线渲染失败");
        };
        let mut summed = vec![0.0_f32; frames];
        for i in 0..frames {
            summed[i] = ways[0][i] + ways[1][i] + ways[2][i] + ways[3][i];
        }
        let in_rms = measure_steady_rms_cycles(&input, skip, sr, f);
        let out_rms = measure_steady_rms_cycles(&summed, skip, sr, f);
        let err_db = db_from_amp(out_rms / in_rms);
        assert!(
            err_db.abs() <= 0.08,
            "freq {f} Hz sum error {err_db} dB exceeds +-0.08 dB"
        );
    }

    let crossovers = [(80.0_f64, 0_usize, 1_usize), (500.0, 1, 2), (2_500.0, 2, 3)];
    for (fc, lo_idx, hi_idx) in crossovers {
        let input = make_sine(sr, fc, frames, 0.5);
        let Ok((ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, config, &input) else {
            panic!("分频点离线渲染失败");
        };
        let in_rms = measure_steady_rms_cycles(&input, skip, sr, fc);
        let lo_db = db_from_amp(measure_steady_rms_cycles(&ways[lo_idx], skip, sr, fc) / in_rms);
        let hi_db = db_from_amp(measure_steady_rms_cycles(&ways[hi_idx], skip, sr, fc) / in_rms);
        assert!(
            (lo_db + 6.02).abs() <= 0.12,
            "fc {fc} low way gain {lo_db} dB not near -6.02 dB"
        );
        assert!(
            (hi_db + 6.02).abs() <= 0.12,
            "fc {fc} high way gain {hi_db} dB not near -6.02 dB"
        );
    }
}

#[test]
fn fractional_delay_alignment_and_polarity() {
    let sr = 48_000_u32;
    let test_delays = [0.0_f32, 0.01, 1.25, 17.33, 125.5, 250.0];
    let frames = 14_000_usize;
    let mut impulse = vec![0.0_f32; frames];
    impulse[100] = 1.0;

    for &delay_ms in &test_delays {
        let mut config = make_flat_sum_config();
        for w in &mut config.ways {
            w.hpf_enabled = false;
            w.lpf_enabled = false;
        }
        config.ways[0].delay_ms = delay_ms;
        let Ok((ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, config, &impulse) else {
            panic!("延时渲染失败");
        };
        let mut peak_idx = 0_usize;
        let mut peak_val = 0.0_f32;
        for (i, &s) in ways[0].iter().enumerate() {
            if s.abs() > peak_val {
                peak_val = s.abs();
                peak_idx = i;
            }
        }
        let expected = 100.0 + delay_ms as f64 * 0.001 * sr as f64;
        let err = (peak_idx as f64 - expected).abs();
        assert!(
            err <= 0.51,
            "delay {delay_ms} ms peak at {peak_idx}, expected {expected}, err {err}"
        );
    }

    let mut pol_cfg = make_flat_sum_config();
    for w in &mut pol_cfg.ways {
        w.hpf_enabled = false;
        w.lpf_enabled = false;
    }
    pol_cfg.ways[1].polarity_inverted = true;
    let sine = make_sine(sr, 440.0, 4096, 0.8);
    let Ok((ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, pol_cfg, &sine) else {
        panic!("极性反转渲染失败");
    };
    let mut max_residual = 0.0_f64;
    for i in 0..4096 {
        let r = (ways[0][i] + ways[1][i]).abs() as f64;
        if r > max_residual {
            max_residual = r;
        }
    }
    let residual_db = db_from_amp(max_residual);
    assert!(
        residual_db <= -100.0,
        "polarity cancel residual {residual_db} dBFS exceeds -100 dBFS"
    );
}

#[test]
fn dual_thermal_rms_and_peak_excursion_limiter() {
    let sr = 48_000_u32;
    let mut config = make_flat_sum_config();
    for w in &mut config.ways {
        w.hpf_enabled = false;
        w.lpf_enabled = false;
        w.limiter = FohDualLimiterConfig {
            rms_thermal_threshold_dbfs: -12.0,
            rms_attack_ms: 20.0,
            rms_release_ms: 150.0,
            peak_excursion_ceiling_dbfs: -1.0,
            peak_release_ms: 30.0,
            enabled: true,
        };
    }

    let frames = 24_000_usize;
    let hot_sine = make_sine(sr, 1_000.0, frames, 0.9);
    let Ok((ways, tel)) = FohSpeakerMgmtDsp::render_offline(sr, config, &hot_sine) else {
        panic!("热保护限幅渲染失败");
    };
    assert!(tel.ways[0].limiter_engaged);
    assert!(tel.ways[0].thermal_gr_db > 1.0);
    let steady_rms_db = db_from_amp(measure_steady_rms(&ways[0], 12_000));
    assert!(
        steady_rms_db < -3.0,
        "thermal limiter did not reduce steady RMS: {steady_rms_db} dBFS"
    );

    let mut pulse = vec![0.0_f32; 2_048];
    pulse[256] = 3.981_071_7;
    pulse[512] = -3.981_071_7;
    let Ok((pw, ptel)) = FohSpeakerMgmtDsp::render_offline(sr, config, &pulse) else {
        panic!("峰值限幅渲染失败");
    };
    let ceiling_lin = 10.0_f64.powf((-1.0 + 0.1) * 0.05);
    let mut max_abs = 0.0_f64;
    for &s in &pw[0] {
        let a = s.abs() as f64;
        if a > max_abs {
            max_abs = a;
        }
    }
    assert!(
        max_abs <= ceiling_lin,
        "peak output {max_abs} exceeded ceiling {ceiling_lin}"
    );
    assert!(ptel.ways[0].peak_gr_db > 6.0);
}

#[test]
fn process_block_zero_heap_alloc_and_rt_offline_parity() {
    let sr = 48_000_u32;
    let mut config = make_flat_sum_config();
    config.air_absorption_shelf_db = 2.0;
    let rich_peq: [FohPeqBandConfig; FOH_PEQ_BANDS_PER_WAY] = [
        FohPeqBandConfig {
            kind: PeqFilterKind::Bell,
            freq_hz: 120.0,
            gain_db: 1.5,
            q: 1.2,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::LowShelf,
            freq_hz: 90.0,
            gain_db: -1.0,
            q: 0.707,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::Bell,
            freq_hz: 400.0,
            gain_db: -2.0,
            q: 2.0,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::Bell,
            freq_hz: 1_200.0,
            gain_db: 1.0,
            q: 1.5,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::AllPassSecondOrder,
            freq_hz: 600.0,
            gain_db: 0.0,
            q: 1.0,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::Bell,
            freq_hz: 3_200.0,
            gain_db: 2.0,
            q: 1.8,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::HighShelf,
            freq_hz: 8_000.0,
            gain_db: 1.5,
            q: 0.707,
        },
        FohPeqBandConfig {
            kind: PeqFilterKind::AllPassSecondOrder,
            freq_hz: 2_200.0,
            gain_db: 0.0,
            q: 0.9,
        },
    ];
    for (idx, w) in config.ways.iter_mut().enumerate() {
        w.peq_bands = rich_peq;
        w.delay_ms = (idx as f32) * 1.37;
        w.limiter = FohDualLimiterConfig {
            rms_thermal_threshold_dbfs: -8.0,
            rms_attack_ms: 30.0,
            rms_release_ms: 200.0,
            peak_excursion_ceiling_dbfs: -0.5,
            peak_release_ms: 40.0,
            enabled: true,
        };
    }

    let Ok(mut dsp) = FohSpeakerMgmtDsp::new(sr, config) else {
        panic!("DSP 初始化失败");
    };
    let in_block = make_sine(sr, 330.0, 128, 0.75);
    let mut o0 = vec![0.0_f32; 128];
    let mut o1 = vec![0.0_f32; 128];
    let mut o2 = vec![0.0_f32; 128];
    let mut o3 = vec![0.0_f32; 128];

    assert_no_alloc(|| {
        for _ in 0..512 {
            let res = dsp.process_block(&in_block, [&mut o0, &mut o1, &mut o2, &mut o3]);
            assert!(res.is_ok());
        }
    });

    let total_frames = 4_096_usize;
    let mut signal = make_sine(sr, 220.0, total_frames, 0.6);
    for (i, s) in signal.iter_mut().enumerate() {
        if i % 97 == 0 {
            *s += 0.35;
        }
    }
    let Ok((offline_ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, config, &signal) else {
        panic!("离线参考渲染失败");
    };

    for &block_size in &[32_usize, 64, 128, 256, 512] {
        let Ok(mut rt) = FohSpeakerMgmtDsp::new(sr, config) else {
            panic!("RT DSP 初始化失败");
        };
        let mut rt_ways = [
            vec![0.0_f32; total_frames],
            vec![0.0_f32; total_frames],
            vec![0.0_f32; total_frames],
            vec![0.0_f32; total_frames],
        ];
        let mut offset = 0_usize;
        while offset < total_frames {
            let end = (offset + block_size).min(total_frames);
            let [w0, w1, w2, w3] = &mut rt_ways;
            let res = rt.process_block(
                &signal[offset..end],
                [
                    &mut w0[offset..end],
                    &mut w1[offset..end],
                    &mut w2[offset..end],
                    &mut w3[offset..end],
                ],
            );
            assert!(res.is_ok());
            offset = end;
        }
        let mut max_diff = 0.0_f32;
        for w in 0..FOH_WAY_COUNT {
            for i in 0..total_frames {
                let d = (rt_ways[w][i] - offline_ways[w][i]).abs();
                if d > max_diff {
                    max_diff = d;
                }
            }
        }
        assert!(
            max_diff <= 1.0e-6,
            "block_size {block_size} max_diff {max_diff} exceeds 1e-6"
        );
    }

    let nasty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -1.0e-42_f32,
        0.25,
        -0.25,
        0.0,
    ];
    let Ok((clean_ways, _)) = FohSpeakerMgmtDsp::render_offline(sr, config, &nasty) else {
        panic!("异常输入渲染失败");
    };
    for way in &clean_ways {
        for &s in way {
            assert!(s.is_finite());
        }
    }
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cfg = make_flat_sum_config();
    assert_eq!(
        FohSpeakerMgmtDsp::new(32_000, cfg).err(),
        Some(FohSpeakerDspError::UnsupportedSampleRate(32_000))
    );

    let mut bad_delay = cfg;
    bad_delay.ways[2].delay_ms = 251.0;
    assert_eq!(
        FohSpeakerMgmtDsp::new(48_000, bad_delay).err(),
        Some(FohSpeakerDspError::InvalidDelayMs {
            way: 2,
            delay_ms: 251.0
        })
    );

    let mut bad_xo = cfg;
    bad_xo.ways[0].lpf_hz = 40_000.0;
    assert_eq!(
        FohSpeakerMgmtDsp::new(48_000, bad_xo).err(),
        Some(FohSpeakerDspError::InvalidCrossoverFreq {
            way: 0,
            freq_hz: 40_000.0
        })
    );

    let mut bad_nan = cfg;
    bad_nan.input_trim_db = f32::NAN;
    let Some(err) = FohSpeakerMgmtDsp::new(48_000, bad_nan).err() else {
        panic!("应返回 NonFiniteConfig 错误");
    };
    assert!(err.to_string().contains("非有限"));

    let Ok(mut dsp) = FohSpeakerMgmtDsp::new(48_000, cfg) else {
        panic!("DSP 初始化失败");
    };
    let mut b0 = [0.0_f32; 8];
    let mut b1 = [0.0_f32; 8];
    let mut b2 = [0.0_f32; 8];
    let mut b3 = [0.0_f32; 4];
    assert_eq!(
        dsp.process_block(&[0.0; 8], [&mut b0, &mut b1, &mut b2, &mut b3])
            .err(),
        Some(FohSpeakerDspError::BufferLengthMismatch)
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("foh_speaker_mgmt_rt_dsp");
    let Ok(entries) = fs::read_dir(&dir) else {
        panic!("无法读取模块目录");
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_ui = ["unimple", "mented!("].concat();

    let mut file_count = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let Ok(content) = fs::read_to_string(&path) else {
            panic!("无法读取源码文件");
        };
        let is_tests = path.file_name().and_then(|n| n.to_str()) == Some("tests.rs");
        assert!(
            !content.contains(&slash_slash),
            "发现单行注释: {}",
            path.display()
        );
        assert!(
            !content.contains(&slash_star) && !content.contains(&star_slash),
            "发现块注释: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_u),
            "发现禁用关键字: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_e),
            "发现外部链接关键字: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_hm) && !content.contains(&kw_hs),
            "发现禁用集合类型: {}",
            path.display()
        );
        if !is_tests {
            assert!(
                !content.contains(&kw_uw)
                    && !content.contains(&kw_ex)
                    && !content.contains(&kw_pn)
                    && !content.contains(&kw_td)
                    && !content.contains(&kw_ui),
                "生产路径发现禁用宏或解包: {}",
                path.display()
            );
        }
    }
    assert!(file_count >= 7);
}
