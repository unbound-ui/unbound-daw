use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    ForensicAuditionMode, ForensicEnfDspError, ForensicEnfEnhanceRtConfig,
    ForensicEnfEnhanceRtProcessor, MAX_FORENSIC_NOTCH_HARMONICS, MAX_FORENSIC_RT_BLOCK_FRAMES,
};

fn base_config() -> ForensicEnfEnhanceRtConfig {
    ForensicEnfEnhanceRtConfig {
        sample_rate_hz: 48_000.0,
        nominal_grid_hz: 50.0,
        notch_harmonics: MAX_FORENSIC_NOTCH_HARMONICS,
        notch_q: 15.0,
        notch_enabled: true,
        speech_hpf_hz: 300.0,
        speech_lpf_hz: 3_400.0,
        presence_boost_db: 0.0,
        limiter_enabled: true,
        audition_mode: ForensicAuditionMode::EnhancedSpeech,
        ab_crossfade_ms: 10.0,
    }
}

fn dft_magnitude(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let n = samples.len();
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let w = core::f64::consts::TAU * (freq_hz as f64) / (sample_rate_hz as f64);
    let mut i = 0usize;
    while i < n {
        let angle = w * (i as f64);
        let s = samples[i] as f64;
        re += s * angle.cos();
        im -= s * angle.sin();
        i += 1;
    }
    ((re * re + im * im).sqrt() / (n as f64)) as f32
}

#[test]
fn rt_zero_heap_allocation_guard() {
    let mut cfg = base_config();
    cfg.presence_boost_db = 3.0;
    let mut proc = match ForensicEnfEnhanceRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut input = [0.0_f32; 256];
    let mut output = [0.0_f32; 256];
    let mut idx = 0usize;
    while idx < input.len() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        input[idx] = 0.2 * (TAU * 50.03 * t).sin() + 0.15 * (TAU * 1_000.0 * t).sin();
        idx += 1;
    }

    let mut total_frames = 0_u64;
    let mut iter = 0usize;
    while iter < 1_000 {
        let res = assert_no_alloc(|| proc.process_mono_block_rt(&input, &mut output));
        match res {
            Ok(tel) => total_frames = tel.processed_frames,
            Err(e) => {
                assert!(false, "实时处理失败: {e}");
                return;
            }
        }
        iter += 1;
    }
    assert_eq!(total_frames, 256_000);
}

#[test]
fn rt_and_offline_reference_match_within_1e6() {
    let cfg = base_config();
    let total_len = 5_000usize;
    let mut signal = vec![0.0_f32; total_len];
    let mut idx = 0usize;
    while idx < total_len {
        let t = (idx as f32) / cfg.sample_rate_hz;
        signal[idx] = 0.25 * (TAU * 50.02 * t).sin()
            + 0.1 * (TAU * 150.0 * t).sin()
            + 0.2 * (TAU * 1_000.0 * t).sin();
        idx += 1;
    }

    let (offline, offline_tel) =
        match ForensicEnfEnhanceRtProcessor::render_offline_reference(cfg, &signal) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "离线参考渲染失败: {e}");
                return;
            }
        };

    let mut rt_proc = match ForensicEnfEnhanceRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "实时处理器初始化失败: {e}");
            return;
        }
    };
    let mut rt_out = vec![0.0_f32; total_len];
    let mut offset = 0usize;
    while offset < total_len {
        let end = (offset + 256).min(total_len);
        let res = rt_proc.process_mono_block_rt(&signal[offset..end], &mut rt_out[offset..end]);
        assert!(res.is_ok());
        offset = end;
    }

    let mut max_err = 0.0_f32;
    let mut i = 0usize;
    while i < total_len {
        let err = (rt_out[i] - offline[i]).abs();
        if err > max_err {
            max_err = err;
        }
        i += 1;
    }
    assert!(max_err <= 1.0e-6, "RT 与离线误差超出上限: {max_err}");
    assert_eq!(offline_tel.processed_frames, total_len as u64);
}

#[test]
fn notch_attenuation_and_enf_tracking_accuracy() {
    let cfg = base_config();
    let sr = cfg.sample_rate_hz;
    let total_len = 48_000usize;
    let enf_true_hz = 50.03_f32;
    let mut signal = vec![0.0_f32; total_len];
    let mut i = 0usize;
    while i < total_len {
        let t = (i as f32) / sr;
        signal[i] = 0.3 * (TAU * enf_true_hz * t).sin() + 0.3 * (TAU * 1_000.0 * t).sin();
        i += 1;
    }

    let (enhanced, tel) =
        match ForensicEnfEnhanceRtProcessor::render_offline_reference(cfg, &signal) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "渲染失败: {e}");
                return;
            }
        };

    let tail_start = 24_000usize;
    let in_50 = dft_magnitude(&signal[tail_start..], enf_true_hz, sr);
    let out_50 = dft_magnitude(&enhanced[tail_start..], enf_true_hz, sr);
    let atten_50_db = 20.0 * (in_50 / out_50.max(1.0e-9)).log10();

    let in_1k = dft_magnitude(&signal[tail_start..], 1_000.0, sr);
    let out_1k = dft_magnitude(&enhanced[tail_start..], 1_000.0, sr);
    let atten_1k_db = 20.0 * (in_1k / out_1k.max(1.0e-9)).log10();

    assert!(atten_50_db >= 20.0, "50 Hz 工频衰减不足: {atten_50_db} dB");
    assert!(
        atten_1k_db <= 1.5,
        "1 kHz 语音通带衰减过大: {atten_1k_db} dB"
    );

    let enf_err_hz = (tel.estimated_enf_hz - enf_true_hz).abs();
    assert!(
        enf_err_hz <= 0.05,
        "ENF 跟踪误差超出上限: est={}, true={}, err={enf_err_hz}",
        tel.estimated_enf_hz,
        enf_true_hz
    );
}

#[test]
fn original_read_only_passes_through_unmodified() {
    let mut cfg = base_config();
    cfg.audition_mode = ForensicAuditionMode::OriginalReadOnly;
    let input = [0.1_f32, -0.25, 0.5, -0.75, 0.0, 0.33, -0.12, 0.99];
    let (out, _tel) = match ForensicEnfEnhanceRtProcessor::render_offline_reference(cfg, &input) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "原件透传失败: {e}");
            return;
        }
    };
    let mut i = 0usize;
    while i < input.len() {
        assert_eq!(out[i], input[i]);
        i += 1;
    }
}

#[test]
fn nan_inf_subnormal_sanitization_and_error_checks() {
    let cfg = base_config();
    let mut proc = match ForensicEnfEnhanceRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let input = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        0.1,
        -0.1,
        0.0,
        0.2,
    ];
    let mut output = [0.0_f32; 8];
    let tel = match proc.process_mono_block_rt(&input, &mut output) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "异常样本处理失败: {e}");
            return;
        }
    };
    assert_eq!(tel.sanitized_sample_count, 4);
    let mut i = 0usize;
    while i < output.len() {
        assert!(output[i].is_finite());
        i += 1;
    }

    let mut bad_sr = cfg;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        ForensicEnfEnhanceRtProcessor::new(bad_sr).err(),
        Some(ForensicEnfDspError::InvalidSampleRate)
    );

    let mut bad_grid = cfg;
    bad_grid.nominal_grid_hz = 55.0;
    assert_eq!(
        ForensicEnfEnhanceRtProcessor::new(bad_grid).err(),
        Some(ForensicEnfDspError::InvalidNominalGridFrequency)
    );

    let mut bad_hpf = cfg;
    bad_hpf.speech_hpf_hz = 4_000.0;
    bad_hpf.speech_lpf_hz = 3_000.0;
    assert_eq!(
        ForensicEnfEnhanceRtProcessor::new(bad_hpf).err(),
        Some(ForensicEnfDspError::InvalidFilterParameter)
    );

    let oversized = vec![0.0_f32; MAX_FORENSIC_RT_BLOCK_FRAMES + 1];
    let mut oversized_out = vec![0.0_f32; MAX_FORENSIC_RT_BLOCK_FRAMES + 1];
    assert_eq!(
        proc.process_mono_block_rt(&oversized, &mut oversized_out)
            .err(),
        Some(ForensicEnfDspError::BufferShapeMismatch)
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("forensic_enf_enhance_rt_dsp");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "读取目录失败: {err}");
            return;
        }
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let banned_prod = [
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimp", "lemented!("].concat(),
    ];
    let banned_all = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
    ];

    for entry_res in entries {
        let entry = match entry_res {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "遍历目录失败: {err}");
                return;
            }
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "读取源码失败 {name}: {err}");
                return;
            }
        };
        assert!(!content.contains(&slash_slash), "{name} 含有行注释");
        assert!(!content.contains(&slash_star), "{name} 含有块注释起始");
        assert!(!content.contains(&star_slash), "{name} 含有块注释结束");
        for tok in &banned_all {
            assert!(!content.contains(tok), "{name} 含有违禁标识符 {tok}");
        }
        if name != "tests.rs" {
            for tok in &banned_prod {
                assert!(!content.contains(tok), "{name} 生产路径含有 {tok}");
            }
        }
        let reserved_kw = ["g", "en"].concat();
        for line in content.lines() {
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                assert_ne!(word, reserved_kw, "{name} 使用了 Rust 2024 保留关键字");
            }
        }
    }
}
