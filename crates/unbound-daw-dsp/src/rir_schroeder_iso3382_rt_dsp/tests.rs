use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

use super::{
    DSP_OCTAVE_BANDS, DSP_OCTAVE_CENTERS_HZ, RirAnalyzerDspConfig, RirDspError,
    RirSchroederRtEngine,
};

fn default_config() -> RirAnalyzerDspConfig {
    RirAnalyzerDspConfig {
        sample_rate_hz: 48000.0,
        direct_window_ms: 5.0,
        early_c50_ms: 50.0,
        early_c80_ms: 80.0,
        noise_floor_dbfs: -90.0,
    }
}

fn synthesize_band_decay(
    sample_rate_hz: f32,
    freq_hz: f32,
    rt60_s: f32,
    duration_s: f32,
) -> Vec<f32> {
    let total = (sample_rate_hz * duration_s) as usize;
    let decay_rate = 3.0 * std::f32::consts::LN_10 / rt60_s;
    let omega = 2.0 * std::f32::consts::PI * freq_hz / sample_rate_hz;
    let mut out = Vec::with_capacity(total);
    let mut idx = 0usize;
    while idx < total {
        let t = idx as f32 / sample_rate_hz;
        let env = (-decay_rate * t).exp();
        let val = env * (omega * idx as f32).sin();
        out.push(val);
        idx += 1;
    }
    out
}

#[test]
fn config_validation_rejects_invalid_inputs() -> Result<(), RirDspError> {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 8000.0;
    assert_eq!(
        RirSchroederRtEngine::new(bad_sr).err(),
        Some(RirDspError::InvalidSampleRate)
    );

    bad_sr.sample_rate_hz = f32::NAN;
    assert_eq!(
        RirSchroederRtEngine::new(bad_sr).err(),
        Some(RirDspError::InvalidSampleRate)
    );

    let mut bad_win = default_config();
    bad_win.early_c50_ms = 4.0;
    assert_eq!(
        RirSchroederRtEngine::new(bad_win).err(),
        Some(RirDspError::InvalidWindowOrder)
    );

    let mut bad_floor = default_config();
    bad_floor.noise_floor_dbfs = 0.0;
    assert_eq!(
        RirSchroederRtEngine::new(bad_floor).err(),
        Some(RirDspError::InvalidNoiseFloor)
    );

    let mut engine = RirSchroederRtEngine::new(default_config())?;
    assert_eq!(
        engine.ingest_rir_block(&[]).err(),
        Some(RirDspError::EmptyInputBlock)
    );
    Ok(())
}

#[test]
fn zero_alloc_rt_ingest_block() -> Result<(), RirDspError> {
    let mut engine = RirSchroederRtEngine::new(default_config())?;
    let block = [0.25f32; 128];
    let mut block_idx = 0usize;
    let mut ok = true;
    assert_no_alloc(|| {
        while block_idx < 1024 {
            if engine.ingest_rir_block(&block).is_err() {
                ok = false;
            }
            block_idx += 1;
        }
    });
    assert!(ok);
    Ok(())
}

#[test]
fn known_exponential_decay_rt60_accuracy() -> Result<(), RirDspError> {
    let cfg = default_config();
    let target_rt60 = 2.0f32;
    let mut engine = RirSchroederRtEngine::new(cfg)?;
    let signal = synthesize_band_decay(
        cfg.sample_rate_hz,
        DSP_OCTAVE_CENTERS_HZ[3],
        target_rt60,
        3.0,
    );
    engine.ingest_rir_block(&signal)?;

    let tel = engine.snapshot_telemetry();
    let t30 = tel.estimated_t30_s[3];
    let t20 = tel.estimated_t20_s[3];
    let edt = tel.estimated_edt_s[3];
    assert!(
        (t30 - target_rt60).abs() <= 0.03,
        "1kHz T30 误差超出门限：实测 {t30}，目标 {target_rt60}"
    );
    assert!(
        (t20 - target_rt60).abs() <= 0.05,
        "1kHz T20 误差超出门限：实测 {t20}，目标 {target_rt60}"
    );
    assert!(
        (edt - target_rt60).abs() <= 0.08,
        "1kHz EDT 误差超出门限：实测 {edt}，目标 {target_rt60}"
    );
    Ok(())
}

#[test]
fn c80_d50_ts_impulse_validation() -> Result<(), RirDspError> {
    let cfg = default_config();
    let mut engine = RirSchroederRtEngine::new(cfg)?;
    let mut impulse = vec![0.0f32; 48000];
    impulse[0] = 1.0;
    engine.ingest_rir_block(&impulse)?;

    let tel = engine.snapshot_telemetry();
    let mut band = 0usize;
    while band < DSP_OCTAVE_BANDS {
        assert!(
            tel.definition_d50_ratio[band] >= 0.99,
            "频带 {band} D50 低于 0.99：实测 {}",
            tel.definition_d50_ratio[band]
        );
        assert!(
            tel.clarity_c80_db[band] >= 20.0,
            "频带 {band} C80 偏低：实测 {}",
            tel.clarity_c80_db[band]
        );
        assert!(
            tel.peak_to_noise_inr_db[band] > 35.0,
            "频带 {band} INR 偏低：实测 {}",
            tel.peak_to_noise_inr_db[band]
        );
        band += 1;
    }
    assert!(
        tel.center_time_ts_ms[3] <= 1.0,
        "1kHz Ts 超出 1.0 ms：实测 {}",
        tel.center_time_ts_ms[3]
    );
    assert!(
        tel.center_time_ts_ms[4] <= 1.0,
        "2kHz Ts 超出 1.0 ms：实测 {}",
        tel.center_time_ts_ms[4]
    );
    assert!(
        tel.center_time_ts_ms[5] <= 1.0,
        "4kHz Ts 超出 1.0 ms：实测 {}",
        tel.center_time_ts_ms[5]
    );
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), RirDspError> {
    let mut engine = RirSchroederRtEngine::new(default_config())?;
    let samples = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35f32,
        0.5f32,
        -0.25f32,
        0.0f32,
    ];
    engine.ingest_rir_block(&samples)?;

    let tel = engine.snapshot_telemetry();
    assert_eq!(tel.sanitized_sample_count, 4);
    let mut band = 0usize;
    while band < DSP_OCTAVE_BANDS {
        assert!(tel.band_energy_dbfs[band].is_finite());
        assert!(tel.estimated_edt_s[band].is_finite());
        assert!(tel.estimated_t20_s[band].is_finite());
        assert!(tel.estimated_t30_s[band].is_finite());
        assert!(tel.clarity_c80_db[band].is_finite());
        assert!(tel.definition_d50_ratio[band].is_finite());
        assert!(tel.center_time_ts_ms[band].is_finite());
        assert!(tel.peak_to_noise_inr_db[band].is_finite());
        band += 1;
    }
    Ok(())
}

#[test]
fn rt_block_vs_offline_consistency() -> Result<(), RirDspError> {
    let cfg = default_config();
    let signal = synthesize_band_decay(cfg.sample_rate_hz, 1000.0, 1.5, 2.0);

    let mut offline = RirSchroederRtEngine::new(cfg)?;
    offline.ingest_rir_block(&signal)?;
    let offline_tel = offline.snapshot_telemetry();

    let mut rt = RirSchroederRtEngine::new(cfg)?;
    for chunk in signal.chunks(128) {
        rt.ingest_rir_block(chunk)?;
    }
    let rt_tel = rt.snapshot_telemetry();

    let mut band = 0usize;
    while band < DSP_OCTAVE_BANDS {
        assert!(
            (offline_tel.band_energy_dbfs[band] - rt_tel.band_energy_dbfs[band]).abs() <= 1.0e-6
        );
        assert!((offline_tel.estimated_edt_s[band] - rt_tel.estimated_edt_s[band]).abs() <= 1.0e-6);
        assert!((offline_tel.estimated_t20_s[band] - rt_tel.estimated_t20_s[band]).abs() <= 1.0e-6);
        assert!((offline_tel.estimated_t30_s[band] - rt_tel.estimated_t30_s[band]).abs() <= 1.0e-6);
        assert!((offline_tel.clarity_c80_db[band] - rt_tel.clarity_c80_db[band]).abs() <= 1.0e-6);
        assert!(
            (offline_tel.definition_d50_ratio[band] - rt_tel.definition_d50_ratio[band]).abs()
                <= 1.0e-6
        );
        assert!(
            (offline_tel.center_time_ts_ms[band] - rt_tel.center_time_ts_ms[band]).abs() <= 1.0e-6
        );
        assert!(
            (offline_tel.peak_to_noise_inr_db[band] - rt_tel.peak_to_noise_inr_db[band]).abs()
                <= 1.0e-6
        );
        band += 1;
    }

    rt.reset();
    let cleared = rt.snapshot_telemetry();
    assert_eq!(cleared.sanitized_sample_count, 0);
    assert_eq!(cleared.estimated_t30_s, [0.0; DSP_OCTAVE_BANDS]);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rir_schroeder_iso3382_rt_dsp");
    let s_s = ["/", "/"].concat();
    let b_o = ["/", "*"].concat();
    let b_c = ["*", "/"].concat();
    let k_u = ["un", "safe"].concat();
    let k_e = ["ex", "tern"].concat();
    let k_hm = ["Hash", "Map"].concat();
    let k_hs = ["Hash", "Set"].concat();
    let k_uw = [".un", "wrap("].concat();
    let k_ex = [".ex", "pect("].concat();
    let k_pn = ["pan", "ic!("].concat();
    let k_td = ["to", "do!("].concat();
    let k_ui = ["unimple", "mented!("].concat();
    let k_gn = ["g", "en"].concat();

    let forbidden = [
        s_s, b_o, b_c, k_u, k_e, k_hm, k_hs, k_uw, k_ex, k_pn, k_td, k_ui,
    ];

    for entry_res in fs::read_dir(&dir)? {
        let entry = entry_res?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        for needle in &forbidden {
            assert!(
                !content.contains(needle),
                "文件 {:?} 触发禁用词红线：{}",
                path,
                needle
            );
        }
        let tokens = content.split(|ch: char| !ch.is_alphanumeric() && ch != '_');
        for tok in tokens {
            assert_ne!(tok, k_gn, "文件 {:?} 出现禁用保留字", path);
        }
    }
    Ok(())
}
