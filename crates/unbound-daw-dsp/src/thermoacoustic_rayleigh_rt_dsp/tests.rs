use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use super::config::{
    COMBUSTOR_SPECTRUM_BINS, MAX_RT_COMBUSTOR_MODES, THERMOACOUST_DENORMAL_FLOOR,
    ThermoacousticDspError, ThermoacousticRtConfig, ThermoacousticRtTelemetry,
};
use super::processor::ThermoacousticRayleighRtProcessor;

const SAMPLE_RATE_HZ: f32 = 16_000.0;
const BLOCK_LEN: usize = 256;

fn default_config() -> ThermoacousticRtConfig {
    let mut freqs = [0.0_f32; MAX_RT_COMBUSTOR_MODES];
    freqs[0] = 200.0;
    freqs[1] = 400.0;
    freqs[2] = 650.0;
    freqs[3] = 1_000.0;
    ThermoacousticRtConfig {
        sample_rate_hz: SAMPLE_RATE_HZ,
        active_mode_count: 4,
        mode_center_freqs_hz: freqs,
        iq_smoothing_alpha: 0.02,
        rayleigh_window_alpha: 0.01,
        pressure_warn_kpa_rms: 4.5,
        pressure_trip_kpa_rms: 10.0,
        rayleigh_alert_threshold: 0.35,
    }
}

fn fill_sine_pair(
    pressure: &mut [f32],
    heat_release: &mut [f32],
    freq_hz: f32,
    p_amp: f32,
    q_amp: f32,
    phase_offset_rad: f32,
    start_sample: usize,
) {
    for (idx, (p_out, q_out)) in pressure.iter_mut().zip(heat_release.iter_mut()).enumerate() {
        let t = (start_sample + idx) as f32 / SAMPLE_RATE_HZ;
        let angle = TAU * freq_hz * t;
        *p_out = p_amp * angle.cos();
        *q_out = q_amp * (angle + phase_offset_rad).cos();
    }
}

#[test]
fn config_and_buffer_validation_rejects_invalid_inputs() -> Result<(), ThermoacousticDspError> {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        ThermoacousticRayleighRtProcessor::new(bad_sr).err(),
        Some(ThermoacousticDspError::InvalidSampleRate)
    );

    let mut bad_mode = default_config();
    bad_mode.active_mode_count = 0;
    assert_eq!(
        ThermoacousticRayleighRtProcessor::new(bad_mode).err(),
        Some(ThermoacousticDspError::InvalidModeConfig)
    );

    let mut nyquist_mode = default_config();
    nyquist_mode.mode_center_freqs_hz[0] = SAMPLE_RATE_HZ * 0.5;
    assert_eq!(
        ThermoacousticRayleighRtProcessor::new(nyquist_mode).err(),
        Some(ThermoacousticDspError::InvalidModeConfig)
    );

    let mut bad_thresh = default_config();
    bad_thresh.pressure_trip_kpa_rms = bad_thresh.pressure_warn_kpa_rms;
    assert_eq!(
        ThermoacousticRayleighRtProcessor::new(bad_thresh).err(),
        Some(ThermoacousticDspError::InvalidThresholdConfig)
    );

    let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let p = [0.0_f32; 16];
    let q = [0.0_f32; 8];
    assert_eq!(
        proc.process_dual_block(&p, &q).err(),
        Some(ThermoacousticDspError::InvalidDualChannelBuffer)
    );
    assert_eq!(
        proc.process_dual_block(&[], &[]).err(),
        Some(ThermoacousticDspError::InvalidDualChannelBuffer)
    );
    Ok(())
}

#[test]
fn zero_alloc_rt_rayleigh_block() -> Result<(), ThermoacousticDspError> {
    let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let mut p_buf = [0.0_f32; BLOCK_LEN];
    let mut q_buf = [0.0_f32; BLOCK_LEN];
    let mut last = ThermoacousticRtTelemetry::default();

    for block_idx in 0..1_000_usize {
        fill_sine_pair(
            &mut p_buf,
            &mut q_buf,
            200.0,
            6.0,
            1.0,
            0.0,
            block_idx * BLOCK_LEN,
        );
        last = assert_no_alloc(|| proc.process_dual_block(&p_buf, &q_buf))?;
    }

    assert_eq!(last.processed_samples, (1_000 * BLOCK_LEN) as u64);
    assert!(last.global_rayleigh_index >= 0.95);
    assert_eq!(last.spectrum_bins_db.len(), COMBUSTOR_SPECTRUM_BINS);
    Ok(())
}

#[test]
fn in_phase_vs_out_of_phase_rayleigh_index_accuracy() -> Result<(), ThermoacousticDspError> {
    let mut p_buf = [0.0_f32; BLOCK_LEN];
    let mut q_buf = [0.0_f32; BLOCK_LEN];
    let cases = [
        (0.0_f32, 0.95_f32, 1.0_f32),
        (core::f32::consts::PI, -1.0_f32, -0.95_f32),
        (core::f32::consts::FRAC_PI_2, -0.05_f32, 0.05_f32),
    ];

    for (phase, min_r, max_r) in cases {
        let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
        let mut tel = ThermoacousticRtTelemetry::default();
        for block_idx in 0..20_usize {
            fill_sine_pair(
                &mut p_buf,
                &mut q_buf,
                200.0,
                5.0,
                1.0,
                phase,
                block_idx * BLOCK_LEN,
            );
            tel = proc.process_dual_block(&p_buf, &q_buf)?;
        }
        assert!(
            tel.global_rayleigh_index >= min_r && tel.global_rayleigh_index <= max_r,
            "相位 {phase} 对应全局瑞利指数越界：{}",
            tel.global_rayleigh_index
        );
        assert!(
            tel.mode_rayleigh_index[0] >= min_r && tel.mode_rayleigh_index[0] <= max_r,
            "相位 {phase} 对应模态瑞利指数越界：{}",
            tel.mode_rayleigh_index[0]
        );
    }
    Ok(())
}

#[test]
fn multi_mode_iq_selectivity() -> Result<(), ThermoacousticDspError> {
    let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let mut p_buf = [0.0_f32; BLOCK_LEN];
    let mut q_buf = [0.0_f32; BLOCK_LEN];
    let mut tel = ThermoacousticRtTelemetry::default();

    for block_idx in 0..30_usize {
        fill_sine_pair(
            &mut p_buf,
            &mut q_buf,
            400.0,
            8.0,
            1.0,
            0.0,
            block_idx * BLOCK_LEN,
        );
        tel = proc.process_dual_block(&p_buf, &q_buf)?;
    }

    assert_eq!(tel.dominant_mode_index, 1);
    let target_rms = tel.mode_amplitudes_kpa_rms[1];
    assert!(target_rms > 4.5);
    for idx in [0_usize, 2_usize, 3_usize] {
        let adj_rms = tel.mode_amplitudes_kpa_rms[idx].max(1.0e-6);
        let rejection_db = 20.0 * (target_rms / adj_rms).log10();
        assert!(
            rejection_db >= 20.0,
            "模态 {idx} 邻频抑制不足：{rejection_db:.2} dB"
        );
    }
    Ok(())
}

#[test]
fn lco_precursor_and_trip_alert_triggers() -> Result<(), ThermoacousticDspError> {
    let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let mut p_buf = [0.0_f32; BLOCK_LEN];
    let mut q_buf = [0.0_f32; BLOCK_LEN];

    let mut tel_low = ThermoacousticRtTelemetry::default();
    for block_idx in 0..20_usize {
        fill_sine_pair(
            &mut p_buf,
            &mut q_buf,
            200.0,
            2.0,
            1.0,
            0.0,
            block_idx * BLOCK_LEN,
        );
        tel_low = proc.process_dual_block(&p_buf, &q_buf)?;
    }
    assert!(!tel_low.precursor_alert_active);
    assert!(!tel_low.trip_alert_active);

    proc.reset();
    let mut tel_warn = ThermoacousticRtTelemetry::default();
    for block_idx in 0..25_usize {
        fill_sine_pair(
            &mut p_buf,
            &mut q_buf,
            200.0,
            8.0,
            1.0,
            0.0,
            block_idx * BLOCK_LEN,
        );
        tel_warn = proc.process_dual_block(&p_buf, &q_buf)?;
    }
    assert!(tel_warn.precursor_alert_active);
    assert!(!tel_warn.trip_alert_active);

    proc.reset();
    let mut tel_trip = ThermoacousticRtTelemetry::default();
    for block_idx in 0..25_usize {
        fill_sine_pair(
            &mut p_buf,
            &mut q_buf,
            200.0,
            18.0,
            1.0,
            0.0,
            block_idx * BLOCK_LEN,
        );
        tel_trip = proc.process_dual_block(&p_buf, &q_buf)?;
    }
    assert!(tel_trip.precursor_alert_active);
    assert!(tel_trip.trip_alert_active);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), ThermoacousticDspError> {
    let mut proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let subnormal = THERMOACOUST_DENORMAL_FLOOR * 0.1;
    let p_buf = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, subnormal, 1.0];
    let q_buf = [0.5, f32::NAN, subnormal, 0.25, f32::NEG_INFINITY];

    let tel = proc.process_dual_block(&p_buf, &q_buf)?;

    assert_eq!(tel.sanitized_sample_count, 7);
    assert!(tel.broadband_pressure_kpa_rms.is_finite());
    assert!(tel.global_rayleigh_index.is_finite());
    assert!(tel.dominant_mode_kpa_rms.is_finite());
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), ThermoacousticDspError> {
    const TOTAL_SAMPLES: usize = 2_048;
    let mut p_all = vec![0.0_f32; TOTAL_SAMPLES];
    let mut q_all = vec![0.0_f32; TOTAL_SAMPLES];
    fill_sine_pair(&mut p_all, &mut q_all, 200.0, 7.0, 1.2, 0.35, 0);

    let mut offline_proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let offline_tel = offline_proc.process_dual_block(&p_all, &q_all)?;

    let mut rt_proc = ThermoacousticRayleighRtProcessor::new(default_config())?;
    let mut rt_tel = ThermoacousticRtTelemetry::default();
    for offset in (0..TOTAL_SAMPLES).step_by(BLOCK_LEN) {
        rt_tel = rt_proc.process_dual_block(
            &p_all[offset..offset + BLOCK_LEN],
            &q_all[offset..offset + BLOCK_LEN],
        )?;
    }

    assert!(
        (rt_tel.broadband_pressure_kpa_rms - offline_tel.broadband_pressure_kpa_rms).abs()
            <= 1.0e-6
    );
    assert!((rt_tel.global_rayleigh_index - offline_tel.global_rayleigh_index).abs() <= 1.0e-6);
    for idx in 0..MAX_RT_COMBUSTOR_MODES {
        assert!(
            (rt_tel.mode_amplitudes_kpa_rms[idx] - offline_tel.mode_amplitudes_kpa_rms[idx]).abs()
                <= 1.0e-6
        );
        assert!(
            (rt_tel.mode_rayleigh_index[idx] - offline_tel.mode_rayleigh_index[idx]).abs()
                <= 1.0e-6
        );
    }
    assert_eq!(rt_tel.processed_samples, offline_tel.processed_samples);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("thermoacoustic_rayleigh_rt_dsp");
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
        ["Draw2dColor::", "Rgba"].concat(),
    ];
    let kw_reserved = ["g", "en"].concat();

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
                "源码卫生检查失败：{path:?} 包含禁用标记 {token}"
            );
        }
        for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
            assert_ne!(
                word,
                kw_reserved.as_str(),
                "源码卫生检查失败：{path:?} 使用保留字 {kw_reserved}"
            );
        }
        checked += 1;
    }
    assert!(checked >= 6, "源码文件数量异常：{checked}");
    Ok(())
}
