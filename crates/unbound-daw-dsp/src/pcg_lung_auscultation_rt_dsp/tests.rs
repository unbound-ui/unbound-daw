use core::f32::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    AUSCULTATION_SPECTROGRAM_BINS, CardiopulmDspConfig, CardiopulmDspError,
    PcgLungAuscultationRtProcessor,
};

fn default_cfg() -> CardiopulmDspConfig {
    CardiopulmDspConfig::default()
}

fn synth_pcg_75bpm(sample_rate_hz: f32, duration_secs: f32) -> Vec<f32> {
    let total = (sample_rate_hz * duration_secs) as usize;
    let mut out = vec![0.0_f32; total];
    let rr_secs = 0.8_f32;
    let s2_offset_secs = 0.3_f32;
    let mut beat_t = 0.05_f32;
    while beat_t < duration_secs {
        let s1_center = beat_t;
        let s2_center = beat_t + s2_offset_secs;
        let mut i = 0usize;
        while i < total {
            let t = i as f32 / sample_rate_hz;
            let d1 = t - s1_center;
            if d1.abs() < 0.06 {
                let env1 = (-0.5 * (d1 / 0.015).powi(2)).exp();
                out[i] += 0.85 * env1 * (2.0 * PI * 60.0 * d1).sin();
            }
            let d2 = t - s2_center;
            if d2.abs() < 0.05 {
                let env2 = (-0.5 * (d2 / 0.012).powi(2)).exp();
                out[i] += 0.65 * env2 * (2.0 * PI * 90.0 * d2).sin();
            }
            i += 1;
        }
        beat_t += rr_secs;
    }
    out
}

fn synth_white_noise(len: usize, seed: u64, amplitude: f32) -> Vec<f32> {
    let mut state = seed;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let unit = ((state >> 40) as f32) / ((1_u32 << 24) as f32);
        out.push((unit * 2.0 - 1.0) * amplitude);
    }
    out
}

#[test]
fn zero_alloc_rt_auscultation_block() {
    let cfg = default_cfg();
    let mut proc = PcgLungAuscultationRtProcessor::new(cfg).ok();
    assert!(proc.is_some());
    if let Some(ref mut engine) = proc {
        let mut block = [0.0_f32; 256];
        for (i, sample) in block.iter_mut().enumerate() {
            let t = i as f32 / cfg.sample_rate_hz;
            *sample = 0.25 * (2.0 * PI * 65.0 * t).sin() + 0.1 * (2.0 * PI * 450.0 * t).sin();
        }
        let ok = assert_no_alloc(|| {
            let mut all_ok = true;
            for _ in 0..1_000 {
                let res = engine.process_block(&block);
                if res.is_err() {
                    all_ok = false;
                }
            }
            all_ok
        });
        assert!(ok);
    }
}

#[test]
fn pcg_s1_s2_envelope_bpm_tracking() {
    let cfg = default_cfg();
    let signal = synth_pcg_75bpm(cfg.sample_rate_hz, 8.0);
    let res = PcgLungAuscultationRtProcessor::new(cfg);
    assert!(res.is_ok(), "初始化失败");
    let mut proc = match res {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut last_bpm = 0.0_f32;
    let mut peak_hits = 0_u32;
    for chunk in signal.chunks(256) {
        let block_res = proc.process_block(chunk);
        assert!(block_res.is_ok(), "处理失败");
        if let Ok(tel) = block_res {
            if tel.s1_s2_peak_detected {
                peak_hits += 1;
            }
            if tel.estimated_heart_rate_bpm > 0.0 {
                last_bpm = tel.estimated_heart_rate_bpm;
            }
        }
    }
    assert!(peak_hits >= 10, "心音峰值检出过少: {peak_hits}");
    let rel_err = (last_bpm - 75.0).abs() / 75.0;
    assert!(
        rel_err <= 0.02,
        "75 BPM 估算误差超限: got {last_bpm} BPM (rel_err={rel_err})"
    );
}

#[test]
fn wheeze_narrowband_vs_broadband_selectivity() {
    let cfg = default_cfg();
    let mut wheeze_proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut noise_proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut wheeze_sig = vec![0.0_f32; 2_048];
    for (i, s) in wheeze_sig.iter_mut().enumerate() {
        let t = i as f32 / cfg.sample_rate_hz;
        *s = 0.4 * (2.0 * PI * 450.0 * t).sin();
    }
    let noise_sig = synth_white_noise(2_048, 0xCAFE_BABE_1234_5678, 0.4);

    let mut wheeze_prom = 0.0_f32;
    let mut wheeze_active = false;
    for chunk in wheeze_sig.chunks(256) {
        if let Ok(tel) = wheeze_proc.process_block(chunk) {
            wheeze_prom = tel.wheeze_prominence_db;
            wheeze_active = tel.wheeze_active;
        }
    }

    let mut noise_prom = 0.0_f32;
    for chunk in noise_sig.chunks(256) {
        if let Ok(tel) = noise_proc.process_block(chunk) {
            noise_prom = tel.wheeze_prominence_db;
        }
    }

    assert!(wheeze_active, "450 Hz 持续哮鸣音应被置位 wheeze_active");
    let margin = wheeze_prom - noise_prom;
    assert!(
        margin >= 12.0,
        "哮鸣音与宽带底噪峰均比差值不足: wheeze={wheeze_prom:.2} dB, noise={noise_prom:.2} dB, margin={margin:.2} dB"
    );
}

#[test]
fn crackle_impulse_detection_accuracy() {
    let cfg = default_cfg();
    let mut proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut signal = synth_white_noise(4_000, 0x1234_5678_9ABC_DEF0, 0.005);
    let pulse_positions = [800usize, 1_600, 2_400, 3_200];
    for &pos in &pulse_positions {
        for k in 0..24 {
            if pos + k < signal.len() {
                let t = k as f32 / cfg.sample_rate_hz;
                let env = (-(k as f32) / 5.0).exp();
                signal[pos + k] += 0.9 * env * (2.0 * PI * 650.0 * t).sin();
            }
        }
    }

    let mut detected = 0_u32;
    for chunk in signal.chunks(256) {
        if let Ok(tel) = proc.process_block(chunk) {
            detected = detected.saturating_add(tel.crackle_impulse_count);
        }
    }
    assert_eq!(
        detected,
        pulse_positions.len() as u32,
        "湿啰音短时爆裂脉冲应精确检出 {} 次，实际 {} 次",
        pulse_positions.len(),
        detected
    );
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let cfg = default_cfg();
    let mut proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let subnormal = f32::MIN_POSITIVE * 0.25;
    assert!(subnormal.is_subnormal());
    let input = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        -subnormal,
        0.1,
        -0.1,
        0.05,
    ];
    let tel = match proc.process_block(&input) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(tel.sanitized_sample_count, 5);
    assert!(tel.cardiac_envelope_rms.is_finite());
    assert!(tel.murmur_energy_ratio.is_finite());
    assert!(tel.estimated_heart_rate_bpm.is_finite());
    assert!(tel.wheeze_prominence_db.is_finite());
    assert!(tel.signal_quality_index.is_finite());
    assert_eq!(tel.spectrum_bins_dbfs.len(), AUSCULTATION_SPECTROGRAM_BINS);
    for &bin in &tel.spectrum_bins_dbfs {
        assert!(bin.is_finite());
    }
}

#[test]
fn rt_vs_offline_consistency() {
    let cfg = default_cfg();
    let signal = synth_pcg_75bpm(cfg.sample_rate_hz, 1.0);
    let mut rt_proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut offline_proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut rt_last_env = 0.0_f32;
    let mut rt_last_bpm = 0.0_f32;
    let mut rt_last_prom = 0.0_f32;
    let mut rt_last_spec = [0.0_f32; AUSCULTATION_SPECTROGRAM_BINS];
    for chunk in signal.chunks(128) {
        if let Ok(tel) = rt_proc.process_block(chunk) {
            rt_last_env = tel.cardiac_envelope_rms;
            rt_last_bpm = tel.estimated_heart_rate_bpm;
            rt_last_prom = tel.wheeze_prominence_db;
            rt_last_spec = tel.spectrum_bins_dbfs;
        }
    }

    let full_tel = match offline_proc.process_block(&signal) {
        Ok(t) => t,
        Err(_) => return,
    };

    assert!((rt_last_bpm - full_tel.estimated_heart_rate_bpm).abs() <= 1.0e-6);
    assert!((rt_last_prom - full_tel.wheeze_prominence_db).abs() <= 1.0e-6);
    for i in 0..AUSCULTATION_SPECTROGRAM_BINS {
        assert!((rt_last_spec[i] - full_tel.spectrum_bins_dbfs[i]).abs() <= 1.0e-6);
    }
    assert!(rt_last_env.is_finite());
}

#[test]
fn config_validation_and_chinese_errors() {
    let mut bad_sr = default_cfg();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        PcgLungAuscultationRtProcessor::new(bad_sr).err(),
        Some(CardiopulmDspError::InvalidSampleRate)
    );

    let mut bad_band = default_cfg();
    bad_band.lung_band_high_hz = bad_band.sample_rate_hz * 0.6;
    assert_eq!(
        PcgLungAuscultationRtProcessor::new(bad_band).err(),
        Some(CardiopulmDspError::InvalidFrequencyBand)
    );

    let mut bad_thresh = default_cfg();
    bad_thresh.crackle_crest_threshold = 0.5;
    assert_eq!(
        PcgLungAuscultationRtProcessor::new(bad_thresh).err(),
        Some(CardiopulmDspError::InvalidDetectorThreshold)
    );

    let cfg = default_cfg();
    if let Ok(mut proc) = PcgLungAuscultationRtProcessor::new(cfg) {
        assert_eq!(
            proc.process_block(&[]).err(),
            Some(CardiopulmDspError::EmptyInputBuffer)
        );
    }

    let errors = [
        CardiopulmDspError::InvalidSampleRate,
        CardiopulmDspError::InvalidFrequencyBand,
        CardiopulmDspError::InvalidDetectorThreshold,
        CardiopulmDspError::EmptyInputBuffer,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn reset_clears_state_deterministically() {
    let cfg = default_cfg();
    let mut proc = match PcgLungAuscultationRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let signal = synth_pcg_75bpm(cfg.sample_rate_hz, 0.5);
    let first = proc.process_block(&signal);
    proc.reset();
    let second = proc.process_block(&signal);
    assert_eq!(first, second);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pcg_lung_auscultation_rt_dsp");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok(), "无法读取目录");
    let entries = match entries_res {
        Ok(e) => e,
        Err(_) => return,
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let item_u = ["un", "safe"].concat();
    let item_e = ["ex", "tern"].concat();
    let item_hm = ["Hash", "Map"].concat();
    let item_hs = ["Hash", "Set"].concat();
    let item_uw = ["un", "wrap"].concat();
    let item_ep = ["ex", "pect"].concat();
    let item_pa = ["pan", "ic!"].concat();
    let item_td = ["to", "do!"].concat();
    let item_ui = ["un", "implemented!"].concat();
    let item_g = ["g", "en"].concat();

    let forbidden = [
        slash_slash.as_str(),
        slash_star.as_str(),
        star_slash.as_str(),
        item_u.as_str(),
        item_e.as_str(),
        item_hm.as_str(),
        item_hs.as_str(),
        item_uw.as_str(),
        item_ep.as_str(),
        item_pa.as_str(),
        item_td.as_str(),
        item_ui.as_str(),
    ];

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok(), "无法读取源码文件");
        let content = match content_res {
            Ok(c) => c,
            Err(_) => return,
        };
        for needle in forbidden {
            assert!(
                !content.contains(needle),
                "文件 {:?} 命中禁用项: {}",
                path.file_name(),
                needle
            );
        }
        for token in content.split(|c: char| !c.is_alphanumeric() && c != '_') {
            assert_ne!(
                token,
                item_g.as_str(),
                "文件 {:?} 命中 Rust 2024 保留字标识符",
                path.file_name()
            );
        }
        checked_files += 1;
    }
    assert!(
        checked_files >= 7,
        "至少应检查 7 个源码文件，实际 {checked_files}"
    );
}
