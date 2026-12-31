use super::{
    BoreholeDspError, BoreholeRtTelemetry, MudPulseEncodingMode, MudPulseMwdSonicRtProcessor,
    MudPulseSonicDspConfig,
};
use assert_no_alloc::assert_no_alloc;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

fn default_config(mode: MudPulseEncodingMode) -> MudPulseSonicDspConfig {
    MudPulseSonicDspConfig {
        sample_rate_hz: 1_000.0,
        mud_encoding: mode,
        symbol_rate_baud: 2.0,
        mud_bandpass_low_hz: 0.25,
        mud_bandpass_high_hz: 12.0,
        pump_stroke_notch_hz: 25.0,
        cbl_gate_start_samples: 32,
        cbl_gate_len_samples: 64,
        free_pipe_ref_amplitude: 100.0,
        stc_min_slowness_us_m: 150.0,
        stc_max_slowness_us_m: 550.0,
    }
}

fn synthesize_manchester(
    bits: &[u8],
    sample_rate_hz: f32,
    baud: f32,
    positive_mode: bool,
) -> Vec<f32> {
    let samples_per_symbol = (sample_rate_hz / baud) as usize;
    let half = samples_per_symbol / 2;
    let mut out = Vec::with_capacity(bits.len() * samples_per_symbol);
    for &bit in bits {
        let sign = match (positive_mode, bit != 0) {
            (true, true) | (false, false) => 1.0_f32,
            (true, false) | (false, true) => -1.0_f32,
        };
        for idx in 0..samples_per_symbol {
            let phase = (idx as f32) / (samples_per_symbol as f32);
            let value = if idx < half {
                sign * (std::f32::consts::PI * phase * 2.0).sin()
            } else {
                -sign * (std::f32::consts::PI * (phase - 0.5) * 2.0).sin()
            };
            out.push(value);
        }
    }
    out
}

fn synthesize_bpsk(bits: &[u8], sample_rate_hz: f32, baud: f32) -> Vec<f32> {
    let samples_per_symbol = (sample_rate_hz / baud) as usize;
    let carrier_hz = baud * 2.0;
    let mut out = Vec::with_capacity(bits.len() * samples_per_symbol);
    let mut sample_idx = 0_usize;
    for &bit in bits {
        let polarity = if bit != 0 { 1.0_f32 } else { -1.0_f32 };
        for _ in 0..samples_per_symbol {
            let t = (sample_idx as f32) / sample_rate_hz;
            out.push(polarity * (TAU * carrier_hz * t).sin());
            sample_idx += 1;
        }
    }
    out
}

#[test]
fn zero_alloc_rt_well_block() -> Result<(), BoreholeDspError> {
    let config = default_config(MudPulseEncodingMode::PositivePulseManchester);
    let mut processor = MudPulseMwdSonicRtProcessor::new(config)?;
    let mut mud = [0.0_f32; 256];
    let mut sonic = [0.0_f32; 256];
    for idx in 0..256 {
        let t = (idx as f32) / 1_000.0;
        mud[idx] = (TAU * 2.0 * t).sin();
        sonic[idx] = (TAU * 120.0 * t).sin() * 40.0;
    }

    let mut last_tel = BoreholeRtTelemetry::default();
    let res = assert_no_alloc(|| {
        for _ in 0..1_000 {
            match processor.process_well_block(&mud, &sonic) {
                Ok(tel) => last_tel = tel,
                Err(err) => return Err(err),
            }
        }
        Ok(())
    });
    res?;
    assert_eq!(last_tel.processed_samples, 256_000);
    assert!(last_tel.cbl_first_arrival_mv.is_finite());
    assert!(last_tel.stc_peak_coherence.is_finite());
    Ok(())
}

#[test]
fn manchester_and_bpsk_mud_pulse_bit_recovery() -> Result<(), BoreholeDspError> {
    let preamble_bits: [u8; 8] = [1, 0, 1, 0, 0, 1, 0, 1];
    let target_word: u16 = 0x00a5;

    let modes = [
        (MudPulseEncodingMode::PositivePulseManchester, true, false),
        (MudPulseEncodingMode::NegativePulseManchester, false, false),
        (MudPulseEncodingMode::ContinuousWaveBpsk, true, true),
    ];

    for (mode, pos_mode, is_bpsk) in modes {
        let mut cfg = default_config(mode);
        cfg.pump_stroke_notch_hz = 120.0;
        cfg.mud_bandpass_low_hz = 0.2;
        cfg.mud_bandpass_high_hz = 16.0;
        let mut processor = MudPulseMwdSonicRtProcessor::new(cfg)?;
        let mud = if is_bpsk {
            synthesize_bpsk(&preamble_bits, cfg.sample_rate_hz, cfg.symbol_rate_baud)
        } else {
            synthesize_manchester(
                &preamble_bits,
                cfg.sample_rate_hz,
                cfg.symbol_rate_baud,
                pos_mode,
            )
        };
        let sonic = vec![0.0_f32; mud.len()];
        let tel = processor.process_well_block(&mud, &sonic)?;
        assert_eq!(tel.decoded_bit_count, preamble_bits.len() as u32);
        assert_eq!(tel.last_decoded_word & 0x00ff, target_word);
        assert!(tel.mud_frame_locked);
    }
    Ok(())
}

#[test]
fn pump_stroke_notch_suppression() -> Result<(), BoreholeDspError> {
    let mut cfg = default_config(MudPulseEncodingMode::PositivePulseManchester);
    cfg.sample_rate_hz = 1_000.0;
    cfg.mud_bandpass_low_hz = 0.2;
    cfg.mud_bandpass_high_hz = 80.0;
    cfg.pump_stroke_notch_hz = 25.0;

    let mut proc_notch = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let total = 4_000_usize;
    let mut pump_tone = vec![0.0_f32; total];
    let mut pass_tone = vec![0.0_f32; total];
    for idx in 0..total {
        let t = (idx as f32) / cfg.sample_rate_hz;
        pump_tone[idx] = (TAU * cfg.pump_stroke_notch_hz * t).sin();
        pass_tone[idx] = (TAU * 2.0 * t).sin();
    }
    let sonic = vec![0.0_f32; total];
    let tel_pump = proc_notch.process_well_block(&pump_tone, &sonic)?;

    let mut proc_pass = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let tel_pass = proc_pass.process_well_block(&pass_tone, &sonic)?;

    let ratio = (tel_pass.mud_symbol_energy.max(1.0e-6)) / (tel_pump.mud_symbol_energy.max(1.0e-6));
    let suppression_db = 20.0 * ratio.log10();
    assert!(suppression_db >= 24.0);
    Ok(())
}

#[test]
fn cbl_gate_first_arrival_amplitude_accuracy() -> Result<(), BoreholeDspError> {
    let mut cfg = default_config(MudPulseEncodingMode::PositivePulseManchester);
    cfg.cbl_gate_start_samples = 40;
    cfg.cbl_gate_len_samples = 48;
    cfg.free_pipe_ref_amplitude = 100.0;

    let mut processor = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let mud = vec![0.0_f32; 256];
    let mut sonic = vec![0.0_f32; 256];
    sonic[10] = 250.0;
    sonic[55] = -62.5;
    sonic[200] = 180.0;

    let tel = processor.process_well_block(&mud, &sonic)?;
    let rel_err = (tel.cbl_first_arrival_mv - 62.5).abs() / 62.5;
    assert!(rel_err <= 0.01);

    processor.reset();
    let mut free_pipe = vec![0.0_f32; 256];
    free_pipe[60] = 100.0;
    let free_tel = processor.process_well_block(&mud, &free_pipe)?;
    assert!((free_tel.cbl_estimated_bond_index - 0.0).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), BoreholeDspError> {
    let cfg = default_config(MudPulseEncodingMode::PositivePulseManchester);
    let mut processor = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let mut mud = vec![0.1_f32; 128];
    let mut sonic = vec![10.0_f32; 128];
    mud[0] = f32::NAN;
    mud[1] = f32::INFINITY;
    mud[2] = f32::NEG_INFINITY;
    mud[3] = 1.0e-30;
    sonic[4] = f32::NAN;
    sonic[5] = f32::NEG_INFINITY;
    sonic[6] = 1.0e-32;

    let tel = processor.process_well_block(&mud, &sonic)?;
    assert_eq!(tel.sanitized_sample_count, 7);
    assert!(tel.mud_symbol_energy.is_finite());
    assert!(tel.mud_carrier_snr_db.is_finite());
    assert!(tel.cbl_first_arrival_mv.is_finite());
    assert!(tel.cbl_estimated_bond_index.is_finite());
    assert!(tel.stc_peak_slowness_us_m.is_finite());
    assert!(tel.stc_peak_coherence.is_finite());
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), BoreholeDspError> {
    let cfg = default_config(MudPulseEncodingMode::PositivePulseManchester);
    let total = 1_024_usize;
    let mut mud = vec![0.0_f32; total];
    let mut sonic = vec![0.0_f32; total];
    for idx in 0..total {
        let t = (idx as f32) / cfg.sample_rate_hz;
        mud[idx] = (TAU * 2.0 * t).sin() + 0.1 * (TAU * 25.0 * t).sin();
        sonic[idx] = (TAU * 80.0 * t).sin() * 25.0;
    }

    let mut offline_proc = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let offline_tel = offline_proc.process_well_block(&mud, &sonic)?;

    let mut rt_proc = MudPulseMwdSonicRtProcessor::new(cfg)?;
    let mut rt_tel = BoreholeRtTelemetry::default();
    for chunk_idx in 0..4 {
        let start = chunk_idx * 256;
        let end = start + 256;
        rt_tel = rt_proc.process_well_block(&mud[start..end], &sonic[start..end])?;
    }

    assert_eq!(offline_tel.processed_samples, rt_tel.processed_samples);
    assert_eq!(offline_tel.decoded_bit_count, rt_tel.decoded_bit_count);
    assert_eq!(offline_tel.last_decoded_word, rt_tel.last_decoded_word);
    assert_eq!(offline_tel.mud_frame_locked, rt_tel.mud_frame_locked);
    assert!((offline_tel.stc_peak_coherence - rt_tel.stc_peak_coherence).abs() <= 1.0e-6);
    assert!((offline_tel.stc_peak_slowness_us_m - rt_tel.stc_peak_slowness_us_m).abs() <= 1.0e-6);
    for idx in 0..offline_tel.vdl_envelope_bins.len() {
        assert!(
            (offline_tel.vdl_envelope_bins[idx] - rt_tel.vdl_envelope_bins[idx]).abs() <= 1.0e-6
        );
    }
    Ok(())
}

#[test]
fn invalid_config_and_buffer_rejection() {
    let mut bad_sr = default_config(MudPulseEncodingMode::PositivePulseManchester);
    bad_sr.sample_rate_hz = 500.0;
    assert_eq!(
        MudPulseMwdSonicRtProcessor::new(bad_sr).err(),
        Some(BoreholeDspError::InvalidSampleRate)
    );

    let mut bad_mud = default_config(MudPulseEncodingMode::PositivePulseManchester);
    bad_mud.mud_bandpass_high_hz = 0.1;
    assert_eq!(
        MudPulseMwdSonicRtProcessor::new(bad_mud).err(),
        Some(BoreholeDspError::InvalidMudDemodConfig)
    );

    let mut bad_gate = default_config(MudPulseEncodingMode::PositivePulseManchester);
    bad_gate.cbl_gate_len_samples = 0;
    assert_eq!(
        MudPulseMwdSonicRtProcessor::new(bad_gate).err(),
        Some(BoreholeDspError::InvalidSonicGateConfig)
    );

    let cfg = default_config(MudPulseEncodingMode::PositivePulseManchester);
    let Ok(mut processor) = MudPulseMwdSonicRtProcessor::new(cfg) else {
        report_test_error("配置初始化失败");
        return;
    };
    assert_eq!(
        processor.process_well_block(&[], &[]),
        Err(BoreholeDspError::InvalidInputBuffer)
    );
    assert_eq!(
        processor.process_well_block(&[1.0, 2.0], &[1.0]),
        Err(BoreholeDspError::InvalidInputBuffer)
    );
}

fn report_test_error(message: &str) {
    assert!(message.is_empty(), "{message}");
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("mud_pulse_mwd_sonic_rt_dsp");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let gen_kw = concat!("g", "en");

    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let mut checked_files = 0_usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        let name = path.display();
        for token in forbidden_tokens {
            if content.contains(token) {
                return Err(format!("文件 {name} 命中禁用标记 {token}"));
            }
        }
        for raw_word in content.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if raw_word == gen_kw {
                return Err(format!("文件 {name} 命中保留关键字 {gen_kw}"));
            }
        }
        checked_files += 1;
    }
    assert!(checked_files >= 5);
    Ok(())
}
