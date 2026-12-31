use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    AudiometryOaeDspConfig, AudiometryOaeDspError, AudiometryOaeProbeRtProcessor,
    MAX_PROBE_FREQ_HZ, OAE_DENORMAL_FLOOR, OaeProbeTelemetry, sanitize_sample,
};

fn default_config() -> AudiometryOaeDspConfig {
    AudiometryOaeDspConfig {
        sample_rate_hz: 48_000.0,
        f1_hz: 2_000.0,
        f2_hz: 2_400.0,
        l1_amplitude: 0.25,
        l2_amplitude: 0.15,
        envelope_smoothing_alpha: 0.005,
    }
}

fn assert_telemetry_finite(t: OaeProbeTelemetry) {
    assert!(t.dp_freq_hz.is_finite());
    assert!(t.dp_level_dbfs.is_finite());
    assert!(t.noise_floor_dbfs.is_finite());
    assert!(t.snr_db.is_finite());
    assert!(t.teoae_reproducibility.is_finite());
    assert!((0.0..=1.0).contains(&t.teoae_reproducibility));
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = amp * (TAU * freq_hz * (i as f32) / sample_rate_hz).cos();
        i += 1;
    }
}

#[test]
fn zero_alloc_rt_probe_block() -> Result<(), AudiometryOaeDspError> {
    let cfg = default_config();
    let mut processor = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let mut mic_in = [0.0_f32; 256];
    let mut probe_out = [0.0_f32; 256];
    fill_sine(&mut mic_in, 1_600.0, cfg.sample_rate_hz, 0.2);

    let mut block = 0usize;
    while block < 1_000 {
        let telemetry = assert_no_alloc(|| processor.process_block(&mic_in, &mut probe_out))?;
        assert_telemetry_finite(telemetry);
        assert!(probe_out.iter().all(|sample| sample.is_finite()));
        block += 1;
    }
    Ok(())
}

#[test]
fn dpoae_2f1_minus_f2_selectivity() -> Result<(), AudiometryOaeDspError> {
    let cfg = default_config();
    let dp_freq = 2.0 * cfg.f1_hz - cfg.f2_hz;
    let total_len = 8_192usize;

    let mut dp_in = vec![0.0_f32; total_len];
    let mut adj_in = vec![0.0_f32; total_len];
    let mut out_a = vec![0.0_f32; total_len];
    let mut out_b = vec![0.0_f32; total_len];

    fill_sine(&mut dp_in, dp_freq, cfg.sample_rate_hz, 0.5);
    fill_sine(&mut adj_in, dp_freq + 300.0, cfg.sample_rate_hz, 0.5);

    let mut proc_dp = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let mut proc_adj = AudiometryOaeProbeRtProcessor::new(cfg)?;

    let tel_dp = proc_dp.process_block(&dp_in, &mut out_a)?;
    let tel_adj = proc_adj.process_block(&adj_in, &mut out_b)?;

    assert_telemetry_finite(tel_dp);
    assert_telemetry_finite(tel_adj);
    assert!((tel_dp.dp_freq_hz - dp_freq).abs() <= 1.0e-4);
    assert!(tel_dp.dp_level_dbfs - tel_adj.dp_level_dbfs >= 20.0);
    assert!(tel_dp.snr_db > tel_adj.snr_db);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), AudiometryOaeDspError> {
    let cfg = default_config();
    let mut processor = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let subnormal = f32::MIN_POSITIVE * 0.5;
    let below_floor = OAE_DENORMAL_FLOOR * 0.1;
    let mic_in = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        below_floor,
        -below_floor,
        0.0,
        0.25,
    ];
    let mut probe_out = [0.0_f32; 8];
    let tel = processor.process_block(&mic_in, &mut probe_out)?;
    assert_telemetry_finite(tel);
    assert_eq!(tel.sanitized_sample_count, 6);
    assert_eq!(tel.processed_samples, 8);
    assert!(probe_out.iter().all(|s| s.is_finite()));

    let (clean_zero, flagged) = sanitize_sample(0.0);
    assert_eq!(clean_zero, 0.0);
    assert!(!flagged);
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), AudiometryOaeDspError> {
    let cfg = default_config();
    let len = 1_024usize;
    let mut mic_in = vec![0.0_f32; len];
    fill_sine(&mut mic_in, 1_600.0, cfg.sample_rate_hz, 0.35);

    let mut offline_out = vec![0.0_f32; len];
    let mut offline_proc = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let offline_tel = offline_proc.process_block(&mic_in, &mut offline_out)?;

    let mut rt_out = vec![0.0_f32; len];
    let mut rt_proc = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let mut rt_tel = OaeProbeTelemetry::default();
    let chunk = 128usize;
    let mut offset = 0usize;
    while offset < len {
        rt_tel = rt_proc.process_block(
            &mic_in[offset..offset + chunk],
            &mut rt_out[offset..offset + chunk],
        )?;
        offset += chunk;
    }

    assert!((rt_tel.dp_freq_hz - offline_tel.dp_freq_hz).abs() <= 1.0e-6);
    assert!((rt_tel.dp_level_dbfs - offline_tel.dp_level_dbfs).abs() <= 1.0e-6);
    assert!((rt_tel.noise_floor_dbfs - offline_tel.noise_floor_dbfs).abs() <= 1.0e-6);
    assert!((rt_tel.snr_db - offline_tel.snr_db).abs() <= 1.0e-6);
    assert!((rt_tel.teoae_reproducibility - offline_tel.teoae_reproducibility).abs() <= 1.0e-6);
    assert_eq!(rt_tel.processed_samples, offline_tel.processed_samples);

    let mut i = 0usize;
    while i < len {
        assert!((rt_out[i] - offline_out[i]).abs() <= 1.0e-6);
        i += 1;
    }
    Ok(())
}

#[test]
fn invalid_config_and_buffer_errors() -> Result<(), AudiometryOaeDspError> {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 8_000.0;
    assert_eq!(
        AudiometryOaeProbeRtProcessor::new(bad_sr).err(),
        Some(AudiometryOaeDspError::InvalidSampleRate)
    );
    bad_sr.sample_rate_hz = f32::NAN;
    assert_eq!(
        AudiometryOaeProbeRtProcessor::new(bad_sr).err(),
        Some(AudiometryOaeDspError::InvalidSampleRate)
    );

    let mut bad_freq = default_config();
    bad_freq.f1_hz = 3_000.0;
    bad_freq.f2_hz = 2_400.0;
    assert_eq!(
        AudiometryOaeProbeRtProcessor::new(bad_freq).err(),
        Some(AudiometryOaeDspError::InvalidStimulusFrequencies)
    );
    bad_freq.f1_hz = 10_000.0;
    bad_freq.f2_hz = MAX_PROBE_FREQ_HZ + 100.0;
    assert_eq!(
        AudiometryOaeProbeRtProcessor::new(bad_freq).err(),
        Some(AudiometryOaeDspError::InvalidStimulusFrequencies)
    );

    let cfg = default_config();
    let mut processor = AudiometryOaeProbeRtProcessor::new(cfg)?;
    let mic = [0.0_f32; 16];
    let mut out = [0.0_f32; 8];
    assert_eq!(
        processor.process_block(&mic, &mut out),
        Err(AudiometryOaeDspError::BufferLengthMismatch)
    );

    let mut full_out_a = [0.0_f32; 64];
    let mut full_out_b = [0.0_f32; 64];
    let mut full_in = [0.0_f32; 64];
    fill_sine(&mut full_in, 1_600.0, cfg.sample_rate_hz, 0.25);
    let tel_a = processor.process_block(&full_in, &mut full_out_a)?;
    processor.reset();
    let tel_b = processor.process_block(&full_in, &mut full_out_b)?;
    assert_eq!(tel_a, tel_b);
    assert_eq!(full_out_a, full_out_b);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/audiometry_oae_probe_rt_dsp");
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
        ["trans", "mute"].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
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
    assert!(checked >= 6);
    Ok(())
}
