use super::{
    DAM_DENORMAL_FLOOR, DAM_SPECTRUM_BINS, DamMicroseismicAeRtProcessor, DamRtDspConfig,
    DamRtDspError,
};
use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

fn default_config() -> DamRtDspConfig {
    DamRtDspConfig {
        sample_rate_hz: 48_000.0,
        sta_window_samples: 16,
        lta_window_samples: 256,
        trigger_ratio: 4.0,
        seepage_alert_rms: 0.08,
    }
}

#[test]
fn config_and_empty_input_return_chinese_errors() {
    let ok = default_config();
    assert!(DamMicroseismicAeRtProcessor::new(ok).is_ok());

    let mut bad_sr = ok;
    bad_sr.sample_rate_hz = 0.0;
    let err_sr = DamMicroseismicAeRtProcessor::new(bad_sr);
    assert_eq!(err_sr.err(), Some(DamRtDspError::InvalidSampleRate));
    if let Err(err) = DamMicroseismicAeRtProcessor::new(bad_sr) {
        assert!(err.to_string().contains("采样率"));
    }

    let mut bad_win = ok;
    bad_win.sta_window_samples = 256;
    bad_win.lta_window_samples = 128;
    let err_win = DamMicroseismicAeRtProcessor::new(bad_win);
    assert_eq!(err_win.err(), Some(DamRtDspError::InvalidWindowConfig));
    if let Err(err) = DamMicroseismicAeRtProcessor::new(bad_win) {
        assert!(err.to_string().contains("窗口"));
    }

    if let Ok(mut proc) = DamMicroseismicAeRtProcessor::new(ok) {
        let err_empty = proc.process_block(&[]);
        assert_eq!(err_empty, Err(DamRtDspError::EmptyInputBuffer));
        if let Err(err) = err_empty {
            assert!(err.to_string().contains("缓冲为空"));
        }
    }
}

#[test]
fn zero_alloc_process_block() {
    let cfg = default_config();
    let proc_res = DamMicroseismicAeRtProcessor::new(cfg);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let mut block = [0.0_f32; 256];
    for (idx, slot) in block.iter_mut().enumerate() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *slot = 0.12 * (TAU * 1_500.0 * t).sin() + 0.03 * (TAU * 6_000.0 * t).sin();
    }

    assert_no_alloc(|| {
        for _ in 0..1_000 {
            let res = proc.process_block(&block);
            assert!(res.is_ok());
            if let Ok(tel) = res {
                assert!(tel.seepage_band_rms.is_finite());
                assert!(tel.microseismic_rms.is_finite());
                assert!(tel.sta_lta_ratio.is_finite());
                assert!(tel.ra_value_estimate.is_finite());
                assert!(tel.af_khz_estimate.is_finite());
                for bin in tel.spectrum_bins_db {
                    assert!(bin.is_finite());
                }
            }
        }
    });

    let final_res = proc.process_block(&block);
    assert!(final_res.is_ok());
    if let Ok(tel) = final_res {
        assert_eq!(tel.processed_samples, 1_001 * 256);
        assert_eq!(tel.sanitized_sample_count, 0);
        assert!(tel.seepage_piping_active);
    }
}

#[test]
fn sta_lta_ae_impulse_trigger() {
    let cfg = default_config();
    let proc_res = DamMicroseismicAeRtProcessor::new(cfg);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let mut bg = [0.0_f32; 256];
    for (idx, slot) in bg.iter_mut().enumerate() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *slot = 0.005 * (TAU * 1_200.0 * t).sin();
    }

    for _ in 0..4 {
        let res = proc.process_block(&bg);
        assert!(res.is_ok());
        if let Ok(tel) = res {
            assert!(!tel.ae_event_triggered);
        }
    }

    let mut impulse = bg;
    for (idx, slot) in impulse.iter_mut().enumerate().skip(80).take(32) {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *slot += 0.05 * (TAU * 4_500.0 * t).sin();
    }

    let res = proc.process_block(&impulse);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.ae_event_triggered);
        assert!(tel.sta_lta_ratio >= cfg.trigger_ratio);
        assert!(tel.ra_value_estimate > 0.0);
        assert!(tel.af_khz_estimate > 0.0);
    }
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let cfg = default_config();
    let proc_res = DamMicroseismicAeRtProcessor::new(cfg);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MIN_POSITIVE * 0.25,
        -DAM_DENORMAL_FLOOR * 0.1,
        0.15,
        -0.15,
        0.05,
        -0.05,
        0.0,
    ];

    let res = proc.process_block(&dirty);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert_eq!(tel.sanitized_sample_count, 5);
        assert_eq!(tel.processed_samples, dirty.len() as u64);
        assert!(tel.seepage_band_rms.is_finite());
        assert!(tel.microseismic_rms.is_finite());
        assert!(tel.sta_lta_ratio.is_finite());
        assert!(tel.ra_value_estimate.is_finite());
        assert!(tel.af_khz_estimate.is_finite());
        assert_eq!(tel.spectrum_bins_db.len(), DAM_SPECTRUM_BINS);
        for bin in tel.spectrum_bins_db {
            assert!(bin.is_finite());
        }
    }
}

#[test]
fn reset_clears_state() {
    let cfg = default_config();
    let proc_res = DamMicroseismicAeRtProcessor::new(cfg);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let dirty_burst = [f32::NAN, 0.5, -0.5, 0.5, -0.5, f32::INFINITY, 0.4, -0.4];
    let first = proc.process_block(&dirty_burst);
    assert!(first.is_ok());
    if let Ok(tel) = first {
        assert_eq!(tel.sanitized_sample_count, 2);
        assert!(tel.processed_samples > 0);
    }

    proc.reset();

    let silence = [0.0_f32; 64];
    let after_reset = proc.process_block(&silence);
    assert!(after_reset.is_ok());
    if let Ok(tel) = after_reset {
        assert_eq!(tel.sanitized_sample_count, 0);
        assert_eq!(tel.processed_samples, silence.len() as u64);
        assert_eq!(tel.seepage_band_rms, 0.0);
        assert_eq!(tel.microseismic_rms, 0.0);
        assert_eq!(tel.sta_lta_ratio, 0.0);
        assert!(!tel.ae_event_triggered);
        assert!(!tel.seepage_piping_active);
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("dam_microseismic_ae_rt_dsp");
    let forbidden_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["unreach", "able!"].concat(),
    ];
    let gen_kw = ["g", "en"].concat();

    let mut checked = 0_usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        for token in &forbidden_tokens {
            assert!(
                !text.contains(token.as_str()),
                "源码卫生检查失败：{:?} 包含禁用标记 {}",
                path,
                token
            );
        }
        for word in text.split(|ch: char| !ch.is_alphanumeric() && ch != '_') {
            assert_ne!(
                word,
                gen_kw.as_str(),
                "源码卫生检查失败：{:?} 使用保留字 {}",
                path,
                gen_kw
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
    Ok(())
}
