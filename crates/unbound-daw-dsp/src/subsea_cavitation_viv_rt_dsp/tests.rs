use super::{
    DENORMAL_FLOOR, RT_ISO_BANDS, RT_MAX_BLOCK_FRAMES, RT_MAX_CHANNELS,
    SubseaCavitationVivProcessor, SubseaRtConfig, validate_config,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn default_config() -> SubseaRtConfig {
    SubseaRtConfig {
        sample_rate_hz: 48_000.0,
        cavitation_bp_low_hz: 2_000.0,
        cavitation_bp_high_hz: 12_000.0,
        envelope_lp_hz: 250.0,
        viv_track_min_hz: 2.0,
        viv_track_max_hz: 40.0,
        rms_smoothing_alpha: 0.25,
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    let ok = default_config();
    assert!(validate_config(&ok).is_ok());

    let mut bad_sr = ok;
    bad_sr.sample_rate_hz = 100.0;
    let err = validate_config(&bad_sr);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut bad_bp = ok;
    bad_bp.cavitation_bp_low_hz = 15_000.0;
    bad_bp.cavitation_bp_high_hz = 10_000.0;
    let err = validate_config(&bad_bp);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("空化带通"));
    }

    let mut bad_env = ok;
    bad_env.envelope_lp_hz = 30_000.0;
    let err = validate_config(&bad_env);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("包络低通"));
    }

    let mut bad_viv = ok;
    bad_viv.viv_track_min_hz = 50.0;
    bad_viv.viv_track_max_hz = 10.0;
    let err = validate_config(&bad_viv);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("VIV"));
    }

    let mut bad_alpha = ok;
    bad_alpha.rms_smoothing_alpha = 0.0;
    let err = validate_config(&bad_alpha);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("平滑系数"));
    }
}

#[test]
fn zero_heap_alloc_for_1000_consecutive_blocks() {
    let cfg = default_config();
    let mut proc = SubseaCavitationVivProcessor::new(cfg);
    let mut buf = [0.0_f32; RT_MAX_BLOCK_FRAMES * 2];
    for (i, slot) in buf.iter_mut().enumerate() {
        let t = ((i / 2) as f32) / cfg.sample_rate_hz;
        *slot = 0.2 * (core::f32::consts::TAU * 4_500.0 * t).sin();
    }

    assert_no_alloc(|| {
        for _ in 0..1_000 {
            let tel = proc.process_block(&buf, 2, RT_MAX_BLOCK_FRAMES);
            assert!(tel.broadband_rms_db.is_finite());
            assert!(tel.cavitation_band_db.is_finite());
            assert!(tel.envelope_modulation_index.is_finite());
            assert!(tel.estimated_bpf_hz.is_finite());
            assert!(tel.dominant_viv_freq_hz.is_finite());
            assert_eq!(tel.overrun_count, 0);
        }
    });
}

#[test]
fn synthetic_bpf_envelope_demodulation_accuracy() {
    let cfg = default_config();
    let mut proc = SubseaCavitationVivProcessor::new(cfg);
    let target_bpf_hz = 35.0_f32;
    let carrier_hz = 5_000.0_f32;
    let mut block = [0.0_f32; RT_MAX_BLOCK_FRAMES];

    let mut sample_idx = 0_usize;
    let mut last = proc.process_block(&[], 1, 0);
    for _ in 0..80 {
        for slot in &mut block {
            let t = (sample_idx as f32) / cfg.sample_rate_hz;
            let env = 0.5 * (1.0 + (core::f32::consts::TAU * target_bpf_hz * t).sin());
            *slot = 0.6 * env * (core::f32::consts::TAU * carrier_hz * t).sin();
            sample_idx += 1;
        }
        last = proc.process_block(&block, 1, RT_MAX_BLOCK_FRAMES);
    }

    assert!(last.cavitation_band_db > -30.0);
    assert!(last.envelope_modulation_index > 0.1);
    let err_hz = (last.estimated_bpf_hz - target_bpf_hz).abs();
    assert!(
        err_hz <= 1.5,
        "BPF 解调误差超出 1.5 Hz：期望 {} Hz，实测 {} Hz",
        target_bpf_hz,
        last.estimated_bpf_hz
    );
}

#[test]
fn viv_tone_tracking_and_lock_in() {
    let cfg = default_config();
    let mut proc = SubseaCavitationVivProcessor::new(cfg);
    let target_viv_hz = 12.0_f32;
    let mut block = [0.0_f32; RT_MAX_BLOCK_FRAMES];

    let mut sample_idx = 0_usize;
    let mut last = proc.process_block(&[], 1, 0);
    for _ in 0..160 {
        for slot in &mut block {
            let t = (sample_idx as f32) / cfg.sample_rate_hz;
            *slot = 0.4 * (core::f32::consts::TAU * target_viv_hz * t).sin();
            sample_idx += 1;
        }
        last = proc.process_block(&block, 1, RT_MAX_BLOCK_FRAMES);
    }

    assert!(last.viv_lock_in_flag);
    assert!(
        (last.dominant_viv_freq_hz - target_viv_hz).abs() <= 1.5,
        "VIV 追踪偏差过大：期望 {} Hz，实测 {} Hz",
        target_viv_hz,
        last.dominant_viv_freq_hz
    );
}

#[test]
fn iso_third_octave_bands_finite_and_sanitizes_dirty_inputs() {
    let cfg = default_config();
    let mut proc = SubseaCavitationVivProcessor::new(cfg);
    let dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        DENORMAL_FLOOR * 0.1,
        -DENORMAL_FLOOR * 0.05,
        0.3,
        -0.3,
        0.1,
    ];
    let tel = proc.process_block(&dirty, 1, dirty.len());
    assert!(tel.broadband_rms_db.is_finite());
    assert!(tel.cavitation_band_db.is_finite());
    assert!(tel.envelope_modulation_index.is_finite());
    assert!(tel.estimated_bpf_hz.is_finite());
    assert!(tel.dominant_viv_freq_hz.is_finite());
    assert_eq!(tel.iso_third_octave_db.len(), RT_ISO_BANDS);
    for val in tel.iso_third_octave_db {
        assert!(val.is_finite());
    }
}

#[test]
fn overrun_and_channel_bounds_do_not_crash() {
    let cfg = default_config();
    let mut proc = SubseaCavitationVivProcessor::new(cfg);
    let oversized = [0.0_f32; (RT_MAX_BLOCK_FRAMES + 64) * 2];
    let tel1 = proc.process_block(&oversized, 2, RT_MAX_BLOCK_FRAMES + 64);
    assert_eq!(tel1.overrun_count, 1);

    let tel2 = proc.process_block(&oversized, 0, 16);
    assert_eq!(tel2.overrun_count, 2);

    let tel3 = proc.process_block(&oversized, RT_MAX_CHANNELS + 1, 16);
    assert_eq!(tel3.overrun_count, 3);

    proc.reset();
    let tel4 = proc.process_block(&oversized, 2, RT_MAX_BLOCK_FRAMES);
    assert_eq!(tel4.overrun_count, 0);
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("subsea_cavitation_viv_rt_dsp");
    let slash_pair = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let forbidden_tokens = [
        slash_pair,
        block_open,
        block_close,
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
