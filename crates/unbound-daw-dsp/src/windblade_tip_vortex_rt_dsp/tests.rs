use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{BiquadState, WindbladeRtTelemetry, WindbladeTipVortexProcessor};

fn assert_telemetry_finite(telemetry: WindbladeRtTelemetry) {
    assert!(telemetry.broadband_rms_db.is_finite());
    assert!(telemetry.tip_vortex_band_rms_db.is_finite());
    assert!(telemetry.erosion_band_rms_db.is_finite());
    assert!(telemetry.icing_band_rms_db.is_finite());
    assert!(telemetry.bpf_modulation_depth_db.is_finite());
    assert!(telemetry.acoustic_icing_index.is_finite());
    assert!(telemetry.acoustic_erosion_index.is_finite());
    assert!((0.0..=1.0).contains(&telemetry.acoustic_icing_index));
    assert!((0.0..=1.0).contains(&telemetry.acoustic_erosion_index));
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = amp * (TAU * freq_hz * (i as f32) / sample_rate_hz).sin();
        i += 1;
    }
}

#[test]
fn zero_alloc_rt_block() {
    let sr = 48_000.0_f32;
    let mut processor = WindbladeTipVortexProcessor::new(sr);
    let mut input = [0.0_f32; 256];
    fill_sine(&mut input, 1_400.0, sr, 0.5);

    let mut block = 0usize;
    while block < 1_024 {
        let telemetry = assert_no_alloc(|| processor.process_block(&input));
        assert_telemetry_finite(telemetry);
        block += 1;
    }
}

#[test]
fn band_frequency_responses() {
    let sr = 48_000.0_f32;
    let mut buf = [0.0_f32; 4_096];

    let mut proc_tip = WindbladeTipVortexProcessor::new(sr);
    fill_sine(&mut buf, 1_400.0, sr, 0.6);
    let t_tip = proc_tip.process_block(&buf);
    assert_telemetry_finite(t_tip);
    assert!(t_tip.tip_vortex_band_rms_db > t_tip.erosion_band_rms_db);
    assert!(t_tip.tip_vortex_band_rms_db > t_tip.icing_band_rms_db);

    let mut proc_ero = WindbladeTipVortexProcessor::new(sr);
    fill_sine(&mut buf, 4_000.0, sr, 0.6);
    let t_ero = proc_ero.process_block(&buf);
    assert_telemetry_finite(t_ero);
    assert!(t_ero.erosion_band_rms_db > t_ero.tip_vortex_band_rms_db);
    assert!(t_ero.erosion_band_rms_db > t_ero.icing_band_rms_db);
    assert!(t_ero.acoustic_erosion_index > 0.5);

    let mut proc_ice = WindbladeTipVortexProcessor::new(sr);
    fill_sine(&mut buf, 2_400.0, sr, 0.6);
    let t_ice = proc_ice.process_block(&buf);
    assert_telemetry_finite(t_ice);
    assert!(t_ice.icing_band_rms_db > t_ice.tip_vortex_band_rms_db);
    assert!(t_ice.icing_band_rms_db > t_ice.erosion_band_rms_db);
    assert!(t_ice.acoustic_icing_index > 0.5);
}

#[test]
fn bpf_amplitude_modulation_depth() {
    let sr = 48_000.0_f32;
    let mut processor = WindbladeTipVortexProcessor::new(sr);
    let mut buf = [0.0_f32; 4_800];
    let mut i = 0usize;
    while i < buf.len() {
        let t = (i as f32) / sr;
        let mod_env = 0.55 + 0.45 * (TAU * 12.0 * t).sin();
        buf[i] = mod_env * (TAU * 1_400.0 * t).sin();
        i += 1;
    }

    let telemetry = processor.process_block(&buf);
    assert_telemetry_finite(telemetry);
    assert!(telemetry.bpf_modulation_depth_db > 6.0);
}

#[test]
fn nan_inf_defense_and_empty_block() {
    let mut processor = WindbladeTipVortexProcessor::new(48_000.0);
    let mixed = [
        0.2,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.3,
        0.0,
        f32::NAN,
        0.1,
    ];
    let t1 = processor.process_block(&mixed);
    assert_telemetry_finite(t1);

    let t_empty = processor.process_block(&[]);
    assert_telemetry_finite(t_empty);
}

#[test]
fn invalid_sample_rate_fallback_and_reset() {
    for bad_sr in [0.0_f32, -100.0, f32::NAN, f32::INFINITY, 4_000.0] {
        let processor = WindbladeTipVortexProcessor::new(bad_sr);
        assert!((processor.sample_rate_hz() - 48_000.0).abs() <= f32::EPSILON);
    }

    let mut processor = WindbladeTipVortexProcessor::new(44_100.0);
    assert!((processor.sample_rate_hz() - 44_100.0).abs() <= f32::EPSILON);
    let mut buf = [0.0_f32; 512];
    fill_sine(&mut buf, 1_400.0, 44_100.0, 0.5);
    let first = processor.process_block(&buf);
    processor.reset();
    let second = processor.process_block(&buf);
    assert_eq!(first, second);
}

#[test]
fn biquad_identity_and_reset() {
    let mut biquad = BiquadState::identity();
    for x in [-0.75_f32, 0.0, 0.25, 0.9] {
        assert!((biquad.process_sample(x) - x).abs() <= f32::EPSILON);
    }
    biquad.z1 = 0.5;
    biquad.z2 = -0.25;
    biquad.reset();
    assert!((biquad.z1).abs() <= f32::EPSILON);
    assert!((biquad.z2).abs() <= f32::EPSILON);
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/windblade_tip_vortex_rt_dsp");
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
    assert!(checked >= 5);
    Ok(())
}
