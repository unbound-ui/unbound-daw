use super::{
    KILN_DENORMAL_FLOOR, KILN_RT_MAX_FRAMES, KILN_RT_SPECTRUM_BINS, KilnRtDspConfig,
    KilnRtDspError, KilnSpallBurnerRtProcessor, validate_config,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn default_config() -> KilnRtDspConfig {
    KilnRtDspConfig {
        sample_rate_hz: 48_000.0,
        spall_bp_low_hz: 3_000.0,
        spall_bp_high_hz: 14_000.0,
        burner_rumble_high_hz: 180.0,
        spall_crest_threshold: 4.0,
        burner_surge_rms_threshold: 0.12,
        noise_floor_alpha: 0.02,
    }
}

#[test]
fn config_validation_chinese_errors() {
    let ok = default_config();
    assert!(validate_config(&ok).is_ok());

    let mut bad_sr = ok;
    bad_sr.sample_rate_hz = 500.0;
    let err_sr = KilnSpallBurnerRtProcessor::new(bad_sr);
    assert!(matches!(err_sr, Err(KilnRtDspError::InvalidSampleRate)));
    if let Err(err) = err_sr {
        let msg = err.to_string();
        assert!(msg.contains("采样率"));
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let mut bad_band = ok;
    bad_band.spall_bp_low_hz = 16_000.0;
    bad_band.spall_bp_high_hz = 8_000.0;
    let err_band = KilnSpallBurnerRtProcessor::new(bad_band);
    assert!(matches!(err_band, Err(KilnRtDspError::InvalidBandConfig)));
    if let Err(err) = err_band {
        let msg = err.to_string();
        assert!(msg.contains("频带"));
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let mut bad_thresh = ok;
    bad_thresh.spall_crest_threshold = 0.5;
    let err_thresh = KilnSpallBurnerRtProcessor::new(bad_thresh);
    assert!(matches!(
        err_thresh,
        Err(KilnRtDspError::InvalidThresholdConfig)
    ));
    if let Err(err) = err_thresh {
        let msg = err.to_string();
        assert!(msg.contains("门限"));
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let buf_err_msg = KilnRtDspError::InvalidDualChannelBuffer.to_string();
    assert!(buf_err_msg.contains("双通道缓冲"));
    assert!(!buf_err_msg.chars().any(|c| c.is_ascii_alphabetic()));
}

#[test]
fn zero_alloc_dual_block() -> Result<(), KilnRtDspError> {
    let cfg = default_config();
    let mut proc = KilnSpallBurnerRtProcessor::new(cfg)?;
    let mut shell = [0.0_f32; 256];
    let mut burner = [0.0_f32; 256];
    let mut idx = 0_usize;
    while idx < 256 {
        let t = (idx as f32) / cfg.sample_rate_hz;
        shell[idx] = 0.02 * (core::f32::consts::TAU * 6_000.0 * t).sin();
        burner[idx] = 0.05 * (core::f32::consts::TAU * 60.0 * t).sin();
        idx += 1;
    }

    let final_tel = assert_no_alloc(|| {
        let mut last = proc.process_dual_block(&shell, &burner)?;
        let mut block = 1_usize;
        while block < 1_000 {
            last = proc.process_dual_block(&shell, &burner)?;
            block += 1;
        }
        Ok::<_, KilnRtDspError>(last)
    })?;

    assert_eq!(final_tel.processed_samples, 256_000);
    assert_eq!(final_tel.overrun_count, 0);
    assert!(final_tel.spall_band_rms.is_finite());
    assert!(final_tel.burner_band_rms.is_finite());
    for bin_db in final_tel.spectrum_bins_db {
        assert!(bin_db.is_finite());
    }
    Ok(())
}

#[test]
fn spall_pulse_detection_accuracy() -> Result<(), KilnRtDspError> {
    let cfg = default_config();
    let mut proc = KilnSpallBurnerRtProcessor::new(cfg)?;
    let mut quiet_shell = [0.0_f32; 256];
    let burner = [0.01_f32; 256];
    let mut idx = 0_usize;
    while idx < 256 {
        let t = (idx as f32) / cfg.sample_rate_hz;
        quiet_shell[idx] = 0.005 * (core::f32::consts::TAU * 5_000.0 * t).sin();
        idx += 1;
    }

    let mut warmup = 0_usize;
    while warmup < 12 {
        let tel = proc.process_dual_block(&quiet_shell, &burner)?;
        if warmup >= 4 {
            assert_eq!(tel.spall_event_count_block, 0);
        }
        warmup += 1;
    }

    let mut total_detected = 0_u32;
    let mut max_crest = 0.0_f32;
    let expected_pulses = 4_u32;
    let mut pulse_idx = 0_u32;
    while pulse_idx < expected_pulses {
        let mut pulse_block = quiet_shell;
        let mut s = 16_usize;
        while s < 48 {
            let local_t = ((s - 16) as f32) / cfg.sample_rate_hz;
            let decay = (-((s - 16) as f32) * 0.12).exp();
            pulse_block[s] += 0.65 * decay * (core::f32::consts::TAU * 7_500.0 * local_t).sin();
            s += 1;
        }
        let tel = proc.process_dual_block(&pulse_block, &burner)?;
        total_detected = total_detected.saturating_add(tel.spall_event_count_block);
        if tel.spall_crest_factor > max_crest {
            max_crest = tel.spall_crest_factor;
        }

        let mut settle = 0_usize;
        while settle < 4 {
            let _ = proc.process_dual_block(&quiet_shell, &burner)?;
            settle += 1;
        }
        pulse_idx += 1;
    }

    assert_eq!(total_detected, expected_pulses);
    assert!(max_crest >= cfg.spall_crest_threshold);
    Ok(())
}

#[test]
fn burner_surge_flag_trigger() -> Result<(), KilnRtDspError> {
    let cfg = default_config();
    let mut proc = KilnSpallBurnerRtProcessor::new(cfg)?;
    let shell = [0.0_f32; 256];

    let mut calm_burner = [0.0_f32; 256];
    let mut high_freq_burner = [0.0_f32; 256];
    let mut surge_burner = [0.0_f32; 256];
    let mut idx = 0_usize;
    while idx < 256 {
        let t = (idx as f32) / cfg.sample_rate_hz;
        calm_burner[idx] = 0.03 * (core::f32::consts::TAU * 50.0 * t).sin();
        high_freq_burner[idx] = 0.5 * (core::f32::consts::TAU * 6_000.0 * t).sin();
        surge_burner[idx] = 0.45 * (core::f32::consts::TAU * 65.0 * t).sin();
        idx += 1;
    }

    let calm_tel = proc.process_dual_block(&shell, &calm_burner)?;
    assert!(!calm_tel.burner_surge_flag);

    let hf_tel = proc.process_dual_block(&shell, &high_freq_burner)?;
    assert!(!hf_tel.burner_surge_flag);

    let mut surge_tel = proc.process_dual_block(&shell, &surge_burner)?;
    let mut step = 0_usize;
    while step < 6 {
        surge_tel = proc.process_dual_block(&shell, &surge_burner)?;
        step += 1;
    }
    assert!(surge_tel.burner_surge_flag);
    assert!(surge_tel.burner_band_rms >= cfg.burner_surge_rms_threshold);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), KilnRtDspError> {
    let cfg = default_config();
    let mut proc = KilnSpallBurnerRtProcessor::new(cfg)?;

    let all_nan = [f32::NAN; 64];
    let mixed_dirty = [
        f32::INFINITY,
        f32::NEG_INFINITY,
        KILN_DENORMAL_FLOOR * 0.1,
        -KILN_DENORMAL_FLOOR * 0.25,
    ];
    let mut burner_dirty = [0.0_f32; 64];
    let mut idx = 0_usize;
    while idx < 64 {
        burner_dirty[idx] = mixed_dirty[idx % mixed_dirty.len()];
        idx += 1;
    }

    let tel = proc.process_dual_block(&all_nan, &burner_dirty)?;
    assert_eq!(tel.sanitized_sample_count, 128);
    assert!(tel.spall_band_rms.is_finite());
    assert!(tel.spall_peak_impact.is_finite());
    assert!(tel.spall_crest_factor.is_finite());
    assert!(tel.burner_band_rms.is_finite());
    assert_eq!(tel.spectrum_bins_db.len(), KILN_RT_SPECTRUM_BINS);
    for bin_db in tel.spectrum_bins_db {
        assert!(bin_db.is_finite());
    }
    Ok(())
}

#[test]
fn overrun_count_guard() -> Result<(), KilnRtDspError> {
    let cfg = default_config();
    let mut proc = KilnSpallBurnerRtProcessor::new(cfg)?;

    assert_eq!(
        proc.process_dual_block(&[], &[]),
        Err(KilnRtDspError::InvalidDualChannelBuffer)
    );
    assert_eq!(
        proc.process_dual_block(&[0.0; 16], &[0.0; 8]),
        Err(KilnRtDspError::InvalidDualChannelBuffer)
    );

    let oversized = [0.01_f32; KILN_RT_MAX_FRAMES + 64];
    let tel1 = proc.process_dual_block(&oversized, &oversized)?;
    assert_eq!(tel1.overrun_count, 1);
    assert_eq!(tel1.processed_samples, KILN_RT_MAX_FRAMES as u64);

    let tel2 = proc.process_dual_block(&oversized, &oversized)?;
    assert_eq!(tel2.overrun_count, 2);
    assert_eq!(tel2.processed_samples, (KILN_RT_MAX_FRAMES * 2) as u64);

    proc.reset();
    let normal = [0.01_f32; 128];
    let tel3 = proc.process_dual_block(&normal, &normal)?;
    assert_eq!(tel3.overrun_count, 0);
    assert_eq!(tel3.processed_samples, 128);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("kiln_spall_burner_rt_dsp");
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
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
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
        for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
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
