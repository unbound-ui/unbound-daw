use super::{CRYO_DENORMAL_FLOOR, CryoRtDspConfig, CryoRtDspError, CryoSeismicAcousticRtProcessor};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn default_config() -> CryoRtDspConfig {
    CryoRtDspConfig {
        sample_rate_hz: 1_000.0,
        calving_band_low_hz: 1.0,
        calving_band_high_hz: 10.0,
        icequake_band_high_hz: 80.0,
        permafrost_ae_high_hz: 400.0,
        sta_alpha: 0.08,
        lta_alpha: 0.002,
        sta_lta_trigger_threshold: 3.5,
        tremor_flatness_threshold: 0.35,
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    for (i, slot) in buf.iter_mut().enumerate() {
        let t = (i as f32) / sample_rate_hz;
        *slot = amp * (core::f32::consts::TAU * freq_hz * t).sin();
    }
}

fn fill_lcg_noise(buf: &mut [f32], amp: f32, seed: u64) {
    let mut state = seed;
    for slot in buf.iter_mut() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let centered = ((state >> 40) as f32) / ((1_u32 << 24) as f32) * 2.0 - 1.0;
        *slot = centered * amp;
    }
}

#[test]
fn config_and_empty_buffer_validation() {
    let mut cfg = default_config();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        CryoSeismicAcousticRtProcessor::new(cfg).err(),
        Some(CryoRtDspError::InvalidSampleRate)
    );

    cfg = default_config();
    cfg.calving_band_high_hz = cfg.calving_band_low_hz;
    assert_eq!(
        CryoSeismicAcousticRtProcessor::new(cfg).err(),
        Some(CryoRtDspError::InvalidFrequencyBands)
    );

    cfg = default_config();
    cfg.permafrost_ae_high_hz = cfg.sample_rate_hz * 0.5;
    assert_eq!(
        CryoSeismicAcousticRtProcessor::new(cfg).err(),
        Some(CryoRtDspError::InvalidFrequencyBands)
    );

    cfg = default_config();
    cfg.lta_alpha = cfg.sta_alpha;
    assert_eq!(
        CryoSeismicAcousticRtProcessor::new(cfg).err(),
        Some(CryoRtDspError::InvalidDetectorConfig)
    );

    let ok = CryoSeismicAcousticRtProcessor::new(default_config());
    assert!(ok.is_ok());
    if let Ok(mut proc) = ok {
        assert_eq!(
            proc.process_block(&[]).err(),
            Some(CryoRtDspError::EmptyInputBuffer)
        );
    }
}

#[test]
fn zero_alloc_rt_cryo_block() -> Result<(), CryoRtDspError> {
    let mut proc = CryoSeismicAcousticRtProcessor::new(default_config())?;
    let mut block = [0.0_f32; 256];
    fill_sine(&mut block, 4.0, 1_000.0, 0.3);

    let last = assert_no_alloc(|| {
        let mut telemetry = None;
        for _ in 0..1_000 {
            if let Ok(t) = proc.process_block(&block) {
                telemetry = Some(t);
            }
        }
        telemetry
    });

    assert!(last.is_some());
    if let Some(t) = last {
        assert_eq!(t.processed_samples, 256_000);
        assert!(t.calving_energy_accumulator.is_finite());
        assert!(t.spectral_flatness.is_finite());
    }
    Ok(())
}

#[test]
fn icequake_sta_lta_impulse_detection() -> Result<(), CryoRtDspError> {
    let mut proc = CryoSeismicAcousticRtProcessor::new(default_config())?;
    let mut quiet = [0.0_f32; 2_000];
    fill_lcg_noise(&mut quiet, 0.01, 42);
    let bg = proc.process_block(&quiet)?;
    assert!(bg.sta_lta_ratio < 3.5);

    let mut impulse = [0.0_f32; 128];
    fill_sine(&mut impulse, 35.0, 1_000.0, 0.8);
    let hit = proc.process_block(&impulse)?;
    assert!(hit.sta_lta_ratio >= 3.5);
    assert!(hit.icequake_impulse_detected);
    assert!(hit.icequake_band_rms_dbfs > bg.icequake_band_rms_dbfs + 15.0);
    Ok(())
}

#[test]
fn calving_low_freq_energy_integration() -> Result<(), CryoRtDspError> {
    let mut proc = CryoSeismicAcousticRtProcessor::new(default_config())?;
    let mut low = [0.0_f32; 1_000];
    fill_sine(&mut low, 3.0, 1_000.0, 0.6);

    let t1 = proc.process_block(&low)?;
    let t2 = proc.process_block(&low)?;
    assert!(t1.calving_energy_accumulator > 0.5);
    assert!(t2.calving_energy_accumulator > t1.calving_energy_accumulator);
    assert!(t2.calving_band_rms_dbfs > t2.permafrost_ae_rms_dbfs + 12.0);

    proc.reset();
    let mut quiet = [0.0_f32; 64];
    fill_sine(&mut quiet, 200.0, 1_000.0, 0.01);
    let after_reset = proc.process_block(&quiet)?;
    assert!(after_reset.calving_energy_accumulator < 1.0e-3);
    assert_eq!(after_reset.processed_samples, 64);
    Ok(())
}

#[test]
fn subglacial_tremor_low_flatness_selectivity() -> Result<(), CryoRtDspError> {
    let cfg = default_config();
    let mut tremor_proc = CryoSeismicAcousticRtProcessor::new(cfg)?;
    let mut noise_proc = CryoSeismicAcousticRtProcessor::new(cfg)?;

    let mut tremor_buf = [0.0_f32; 4_000];
    fill_sine(&mut tremor_buf, 4.0, 1_000.0, 0.5);
    let mut noise_buf = [0.0_f32; 4_000];
    fill_lcg_noise(&mut noise_buf, 0.5, 1_337);

    let tremor_t = tremor_proc.process_block(&tremor_buf)?;
    let noise_t = noise_proc.process_block(&noise_buf)?;

    assert!(tremor_t.tremor_active);
    assert!(
        noise_t.spectral_flatness - tremor_t.spectral_flatness >= 0.35,
        "预期窄带震颤平坦度显著低于白噪：tremor={}, noise={}",
        tremor_t.spectral_flatness,
        noise_t.spectral_flatness
    );
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), CryoRtDspError> {
    let mut proc = CryoSeismicAcousticRtProcessor::new(default_config())?;
    let dirty = [
        0.0_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        CRYO_DENORMAL_FLOOR * 0.1,
        -CRYO_DENORMAL_FLOOR * 0.1,
        0.25_f32,
        -0.25_f32,
    ];
    let t = proc.process_block(&dirty)?;
    assert_eq!(t.sanitized_sample_count, 5);
    assert_eq!(t.processed_samples, 8);
    assert!(t.calving_band_rms_dbfs.is_finite());
    assert!(t.tremor_band_rms_dbfs.is_finite());
    assert!(t.icequake_band_rms_dbfs.is_finite());
    assert!(t.permafrost_ae_rms_dbfs.is_finite());
    assert!(t.sta_lta_ratio.is_finite());
    assert!(t.spectral_centroid_hz.is_finite());
    assert!(t.spectral_flatness.is_finite());
    assert!(t.calving_energy_accumulator.is_finite());
    for bin in t.spectrum_bins_dbfs {
        assert!(bin.is_finite());
    }
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), CryoRtDspError> {
    let cfg = default_config();
    let mut offline_proc = CryoSeismicAcousticRtProcessor::new(cfg)?;
    let mut rt_proc = CryoSeismicAcousticRtProcessor::new(cfg)?;

    let mut signal = [0.0_f32; 2_048];
    fill_lcg_noise(&mut signal, 0.08, 2_026);
    for (i, slot) in signal.iter_mut().enumerate() {
        let t = (i as f32) / cfg.sample_rate_hz;
        *slot += 0.25 * (core::f32::consts::TAU * 4.0 * t).sin();
    }

    let offline_t = offline_proc.process_block(&signal)?;
    let mut rt_last = None;
    for chunk in signal.chunks(256) {
        rt_last = Some(rt_proc.process_block(chunk)?);
    }

    assert!(rt_last.is_some());
    if let Some(rt_t) = rt_last {
        assert_eq!(offline_t.processed_samples, rt_t.processed_samples);
        assert_eq!(
            offline_t.sanitized_sample_count,
            rt_t.sanitized_sample_count
        );
        assert!((offline_t.sta_lta_ratio - rt_t.sta_lta_ratio).abs() <= 1.0e-6);
        assert!(
            (offline_t.calving_energy_accumulator - rt_t.calving_energy_accumulator).abs()
                <= 1.0e-6
        );
        assert!((offline_t.spectral_centroid_hz - rt_t.spectral_centroid_hz).abs() <= 1.0e-6);
        assert!((offline_t.spectral_flatness - rt_t.spectral_flatness).abs() <= 1.0e-6);
        for (a, b) in offline_t
            .spectrum_bins_dbfs
            .iter()
            .zip(rt_t.spectrum_bins_dbfs.iter())
        {
            assert!((a - b).abs() <= 1.0e-6);
        }
    }
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cryo_seismic_acoustic_rt_dsp");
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
    assert_eq!(checked, 6);
    Ok(())
}
