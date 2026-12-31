use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    CetaceanClickWhistleRtProcessor, CetaceanPamDspConfig, CetaceanPamDspError, PAM_BAND_COUNT,
    PAM_DENORMAL_FLOOR,
};

fn base_config() -> CetaceanPamDspConfig {
    CetaceanPamDspConfig {
        sample_rate_hz: 96_000.0,
        click_tk_threshold: 0.05,
        moan_energy_ratio_threshold: 6.0,
        moan_low_alpha: 0.02,
        noise_floor_alpha: 0.005,
        shutdown_hold_samples: 512,
    }
}

#[test]
fn zero_alloc_rt_pam_block() -> Result<(), String> {
    let cfg = base_config();
    let mut processor =
        CetaceanClickWhistleRtProcessor::new(cfg).map_err(|err| format!("初始化失败：{err}"))?;
    let mut block = [0.0_f32; 256];
    let mut idx = 0usize;
    while idx < block.len() {
        let t = idx as f32 / cfg.sample_rate_hz;
        block[idx] = 0.002 * (TAU * 350.0 * t).sin();
        idx += 1;
    }
    block[64] = 0.4;
    let mut total_processed = 0_u64;
    let mut iter = 0usize;
    while iter < 1_000 {
        let tel = assert_no_alloc(|| processor.process_block(&block))
            .map_err(|err| format!("实时块处理失败：{err}"))?;
        total_processed = tel.processed_samples;
        iter += 1;
    }
    assert_eq!(total_processed, 256_000);
    assert_eq!(PAM_BAND_COUNT, 8);
    Ok(())
}

#[test]
fn odontocete_click_tk_detection() -> Result<(), String> {
    let cfg = base_config();
    let mut processor =
        CetaceanClickWhistleRtProcessor::new(cfg).map_err(|err| format!("初始化失败：{err}"))?;
    let mut signal = [0.0_f32; 2_048];
    signal[100] = 0.8;
    signal[1_060] = 0.8;
    let tel = processor
        .process_block(&signal)
        .map_err(|err| format!("脉冲检测处理失败：{err}"))?;
    assert!(tel.click_detected);
    assert_eq!(tel.click_count_in_block, 2);
    assert!(tel.click_peak_tk >= 0.6);
    assert!((tel.estimated_ici_ms - 9.989_583).abs() < 0.05);
    assert!(tel.exclusion_alert_active);
    Ok(())
}

#[test]
fn mysticete_moan_low_band_ratio() -> Result<(), String> {
    let mut cfg = base_config();
    cfg.click_tk_threshold = 10.0;
    cfg.moan_energy_ratio_threshold = 5.0;
    cfg.moan_low_alpha = 0.05;
    cfg.noise_floor_alpha = 0.001;
    let mut processor =
        CetaceanClickWhistleRtProcessor::new(cfg).map_err(|err| format!("初始化失败：{err}"))?;
    let mut moan = [0.0_f32; 1_024];
    let mut idx = 0usize;
    while idx < moan.len() {
        let t = idx as f32 / cfg.sample_rate_hz;
        moan[idx] = 0.05 * (TAU * 120.0 * t).sin();
        idx += 1;
    }
    let tel = processor
        .process_block(&moan)
        .map_err(|err| format!("鸣叫检测处理失败：{err}"))?;
    assert!(!tel.click_detected);
    assert!(tel.moan_detected);
    assert!(tel.moan_energy_ratio >= cfg.moan_energy_ratio_threshold);
    assert!(tel.exclusion_alert_active);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), String> {
    let cfg = base_config();
    let mut processor =
        CetaceanClickWhistleRtProcessor::new(cfg).map_err(|err| format!("初始化失败：{err}"))?;
    let dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        PAM_DENORMAL_FLOOR * 0.5,
        -(PAM_DENORMAL_FLOOR * 0.1),
        0.0,
        0.01,
    ];
    let tel = processor
        .process_block(&dirty)
        .map_err(|err| format!("净化测试失败：{err}"))?;
    assert_eq!(tel.sanitized_sample_count, 5);
    assert!(tel.click_peak_tk.is_finite());
    assert!(tel.moan_energy_ratio.is_finite());
    assert!(tel.estimated_ici_ms.is_finite());
    Ok(())
}

#[test]
fn shutdown_hold_window_behavior() -> Result<(), String> {
    let mut cfg = base_config();
    cfg.shutdown_hold_samples = 256;
    cfg.moan_energy_ratio_threshold = 500.0;
    let mut processor =
        CetaceanClickWhistleRtProcessor::new(cfg).map_err(|err| format!("初始化失败：{err}"))?;
    let mut trigger_block = [0.0_f32; 128];
    trigger_block[10] = 0.7;
    let first = processor
        .process_block(&trigger_block)
        .map_err(|err| format!("触发块处理失败：{err}"))?;
    assert!(first.click_detected);
    assert!(first.exclusion_alert_active);

    let silence_128 = [0.0_f32; 128];
    let second = processor
        .process_block(&silence_128)
        .map_err(|err| format!("保持块处理失败：{err}"))?;
    assert!(!second.click_detected);
    assert!(!second.moan_detected);
    assert!(second.exclusion_alert_active);

    let third = processor
        .process_block(&silence_128)
        .map_err(|err| format!("释放块处理失败：{err}"))?;
    assert!(!third.exclusion_alert_active);

    processor.reset();
    let after_reset = processor
        .process_block(&silence_128)
        .map_err(|err| format!("复位块处理失败：{err}"))?;
    assert_eq!(after_reset.processed_samples, 128);
    assert!(!after_reset.exclusion_alert_active);
    Ok(())
}

#[test]
fn config_and_empty_buffer_validation() -> Result<(), String> {
    let mut bad_sr = base_config();
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        CetaceanClickWhistleRtProcessor::new(bad_sr).err(),
        Some(CetaceanPamDspError::InvalidSampleRate)
    );

    let mut bad_thr = base_config();
    bad_thr.click_tk_threshold = 0.0;
    assert_eq!(
        CetaceanClickWhistleRtProcessor::new(bad_thr).err(),
        Some(CetaceanPamDspError::InvalidThreshold)
    );

    let mut bad_alpha = base_config();
    bad_alpha.noise_floor_alpha = 1.5;
    assert_eq!(
        CetaceanClickWhistleRtProcessor::new(bad_alpha).err(),
        Some(CetaceanPamDspError::InvalidSmoothingAlpha)
    );

    let mut processor = CetaceanClickWhistleRtProcessor::new(base_config())
        .map_err(|err| format!("初始化失败：{err}"))?;
    assert_eq!(
        processor.process_block(&[]).err(),
        Some(CetaceanPamDspError::EmptyInputBuffer)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cetacean_click_whistle_rt_dsp");
    let entries = fs::read_dir(&dir).map_err(|err| format!("读取目录失败：{err}"))?;
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let banned_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimp", "lemented!("].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();
    for entry_res in entries {
        let entry = entry_res.map_err(|err| format!("遍历目录失败：{err}"))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content =
            fs::read_to_string(&path).map_err(|err| format!("读取源码失败 {name}：{err}"))?;
        assert!(!content.contains(&slash_slash), "{name} 含有行注释");
        assert!(!content.contains(&slash_star), "{name} 含有块注释起始");
        assert!(!content.contains(&star_slash), "{name} 含有块注释结束");
        for tok in &banned_tokens {
            assert!(!content.contains(tok), "{name} 含有违禁标识 {tok}");
        }
        for line in content.lines() {
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                assert_ne!(word, reserved_kw, "{name} 使用了保留关键字");
            }
        }
    }
    Ok(())
}
