use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{AcousticFaultDiagProcessor, DENORMAL_FLOOR, FaultDiagDspConfig, FaultDiagDspError};

fn default_test_config() -> FaultDiagDspConfig {
    FaultDiagDspConfig {
        sample_rate_hz: 48_000.0,
        bandpass_low_hz: 1_500.0,
        bandpass_high_hz: 10_000.0,
        envelope_lpf_hz: 500.0,
        impact_threshold_linear: 0.08,
    }
}

fn fill_periodic_impulses(buf: &mut [f32], period: usize, carrier_hz: f32, sample_rate_hz: f32) {
    let mut i = 0usize;
    while i < buf.len() {
        let phase_in_period = i % period;
        if phase_in_period < 12 {
            let decay = (-0.25 * (phase_in_period as f32)).exp();
            let carrier = (TAU * carrier_hz * (i as f32) / sample_rate_hz).sin();
            buf[i] = 0.9 * decay * carrier;
        } else {
            buf[i] = 0.002 * (TAU * 50.0 * (i as f32) / sample_rate_hz).sin();
        }
        i += 1;
    }
}

#[test]
fn zero_alloc_rt_block() -> Result<(), FaultDiagDspError> {
    let cfg = default_test_config();
    let mut processor = AcousticFaultDiagProcessor::new(cfg)?;
    let mut input = [0.0_f32; 256];
    let mut env_out = [0.0_f32; 256];
    fill_periodic_impulses(&mut input, 64, 4_000.0, cfg.sample_rate_hz);

    let mut iter = 0usize;
    while iter < 1000 {
        let metrics = assert_no_alloc(|| processor.process_block(&input, &mut env_out))?;
        assert!(metrics.rms_linear.is_finite());
        assert!(metrics.kurtosis.is_finite());
        iter += 1;
    }
    Ok(())
}

#[test]
fn envelope_demod_periodic_impulses() -> Result<(), FaultDiagDspError> {
    let cfg = FaultDiagDspConfig {
        sample_rate_hz: 48_000.0,
        bandpass_low_hz: 1_500.0,
        bandpass_high_hz: 10_000.0,
        envelope_lpf_hz: 400.0,
        impact_threshold_linear: 0.06,
    };
    let mut processor = AcousticFaultDiagProcessor::new(cfg)?;
    let mut input = [0.0_f32; 4_800];
    let mut env_out = [0.0_f32; 4_800];
    fill_periodic_impulses(&mut input, 480, 4_000.0, cfg.sample_rate_hz);

    let metrics = processor.process_block(&input, &mut env_out)?;
    assert!(metrics.impact_event_count >= 5);
    assert!(metrics.peak_linear > 0.3);
    assert!(metrics.rms_linear > 0.0);

    let mut max_env = 0.0_f32;
    let mut min_env = f32::INFINITY;
    for &sample in &env_out[480..] {
        assert!(sample.is_finite());
        assert!(sample >= 0.0);
        if sample > max_env {
            max_env = sample;
        }
        if sample < min_env {
            min_env = sample;
        }
    }
    assert!(max_env > min_env * 3.0);
    Ok(())
}

#[test]
fn kurtosis_spike_sensitivity() -> Result<(), FaultDiagDspError> {
    let cfg = default_test_config();
    let mut processor = AcousticFaultDiagProcessor::new(cfg)?;

    let mut sine = [0.0_f32; 4_096];
    let mut i = 0usize;
    while i < sine.len() {
        sine[i] = 0.5 * (TAU * 1_000.0 * (i as f32) / cfg.sample_rate_hz).sin();
        i += 1;
    }
    let mut env_sine = [0.0_f32; 4_096];
    let sine_metrics = processor.process_block(&sine, &mut env_sine)?;

    processor.reset();
    let mut spikes = [0.0_f32; 4_096];
    let mut env_spikes = [0.0_f32; 4_096];
    fill_periodic_impulses(&mut spikes, 512, 4_000.0, cfg.sample_rate_hz);
    let spike_metrics = processor.process_block(&spikes, &mut env_spikes)?;

    assert!(sine_metrics.kurtosis < 2.5);
    assert!(spike_metrics.kurtosis >= 5.0);
    assert!(spike_metrics.kurtosis > sine_metrics.kurtosis * 3.0);
    assert!(spike_metrics.crest_factor > sine_metrics.crest_factor);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), FaultDiagDspError> {
    let cfg = default_test_config();
    let mut processor = AcousticFaultDiagProcessor::new(cfg)?;
    let input = [
        0.1,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-40_f32,
        -1.0e-30_f32,
        DENORMAL_FLOOR * 0.1,
        0.0,
        -0.0,
        0.2,
    ];
    let mut env_out = [0.0_f32; 10];
    let metrics = processor.process_block(&input, &mut env_out)?;
    assert_eq!(metrics.sanitized_sample_count, 6);
    assert!(metrics.rms_linear.is_finite());
    assert!(metrics.rms_dbfs.is_finite());
    assert!(metrics.peak_linear.is_finite());
    assert!(metrics.crest_factor.is_finite());
    assert!(metrics.kurtosis.is_finite());
    for &sample in &env_out {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.abs() >= DENORMAL_FLOOR);
    }
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), FaultDiagDspError> {
    let cfg = default_test_config();
    let mut rt_proc = AcousticFaultDiagProcessor::new(cfg)?;
    let mut offline_proc = AcousticFaultDiagProcessor::new(cfg)?;

    let mut full_input = [0.0_f32; 1_024];
    fill_periodic_impulses(&mut full_input, 128, 3_500.0, cfg.sample_rate_hz);

    let mut offline_env = [0.0_f32; 1_024];
    let _offline_metrics = offline_proc.process_block(&full_input, &mut offline_env)?;

    let mut rt_env = [0.0_f32; 1_024];
    let mut offset = 0usize;
    while offset < full_input.len() {
        let end = offset + 128;
        let _rt_metrics =
            rt_proc.process_block(&full_input[offset..end], &mut rt_env[offset..end])?;
        offset = end;
    }

    let mut max_diff = 0.0_f32;
    let mut idx = 0usize;
    while idx < full_input.len() {
        let diff = (rt_env[idx] - offline_env[idx]).abs();
        if diff > max_diff {
            max_diff = diff;
        }
        idx += 1;
    }
    assert!(max_diff <= 1.0e-6);
    Ok(())
}

#[test]
fn config_and_buffer_validation() -> Result<(), FaultDiagDspError> {
    let mut cfg = default_test_config();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        AcousticFaultDiagProcessor::new(cfg).err(),
        Some(FaultDiagDspError::InvalidSampleRate)
    );

    let mut cfg = default_test_config();
    cfg.bandpass_high_hz = cfg.bandpass_low_hz;
    assert_eq!(
        AcousticFaultDiagProcessor::new(cfg).err(),
        Some(FaultDiagDspError::InvalidBandpassRange)
    );

    let mut cfg = default_test_config();
    cfg.envelope_lpf_hz = cfg.sample_rate_hz * 0.5;
    assert_eq!(
        AcousticFaultDiagProcessor::new(cfg).err(),
        Some(FaultDiagDspError::InvalidEnvelopeCutoff)
    );

    let mut proc = AcousticFaultDiagProcessor::new(default_test_config())?;
    let input = [0.0_f32; 8];
    let mut output = [0.0_f32; 4];
    assert_eq!(
        proc.process_block(&input, &mut output).err(),
        Some(FaultDiagDspError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/acoustic_fault_diag_rt_dsp");
    let entries = fs::read_dir(&dir).map_err(|err| format!("读取目录失败: {err}"))?;

    let forbidden = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimple", "mented!("].concat(),
    ];
    let gen_kw = ["g", "en"].concat();

    let mut checked = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| format!("读取目录项失败: {err}"))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| format!("读取文件失败: {err}"))?;
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        for token in &forbidden {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {name} 命中禁用模式: {token}"));
            }
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == gen_kw {
                return Err(format!("文件 {name} 使用了保留字 {gen_kw}"));
            }
        }
        checked += 1;
    }
    assert!(checked >= 7);
    Ok(())
}
