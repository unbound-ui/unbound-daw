use super::{
    AERO_DENORMAL_FLOOR, AeroBeamformDspConfig, AeroBeamformDspError, AeroBeamformRtProcessor,
    MAX_AERO_DELAY_SAMPLES, MAX_AERO_RT_CHANNELS, REF_PRESSURE_PA,
    convected_propagation_delay_samples, process_offline_array,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_bipolar_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let bits = (z ^ (z >> 31)) >> 40;
        let unit = (bits as f32) / ((1_u32 << 24) as f32);
        unit * 2.0 - 1.0
    }
}

fn fill_delayed_sine(
    buf: &mut [f32],
    freq_hz: f32,
    sample_rate_hz: f32,
    amp: f32,
    arrival_delay: usize,
) {
    for (idx, slot) in buf.iter_mut().enumerate() {
        if idx < arrival_delay {
            *slot = 0.0;
        } else {
            let t = ((idx - arrival_delay) as f32) / sample_rate_hz;
            *slot = amp * (core::f32::consts::TAU * freq_hz * t).sin();
        }
    }
}

fn uniform_config(channel_count: usize, enable_dr: bool) -> AeroBeamformDspConfig {
    let mut cfg = AeroBeamformDspConfig {
        sample_rate_hz: 48_000.0,
        channel_count,
        mach_number: 0.2,
        enable_diagonal_removal: enable_dr,
        delay_samples: [0; MAX_AERO_RT_CHANNELS],
        channel_weights: [0.0; MAX_AERO_RT_CHANNELS],
        tone_prominence_threshold_db: 6.0,
    };
    let w = 1.0_f32 / (channel_count as f32);
    for slot in cfg.channel_weights.iter_mut().take(channel_count) {
        *slot = w;
    }
    cfg
}

#[test]
fn zero_alloc_rt_beamform_block() -> Result<(), AeroBeamformDspError> {
    let mut cfg = uniform_config(8, true);
    for (ch, slot) in cfg.delay_samples.iter_mut().enumerate().take(8) {
        *slot = ch * 4;
    }
    let mut proc = AeroBeamformRtProcessor::new(cfg)?;

    let mut ch_bufs = [[0.0_f32; 256]; 8];
    for (ch, buf) in ch_bufs.iter_mut().enumerate() {
        fill_delayed_sine(buf, 1_500.0, cfg.sample_rate_hz, 0.25, ch);
    }
    let slices: [&[f32]; 8] = [
        &ch_bufs[0],
        &ch_bufs[1],
        &ch_bufs[2],
        &ch_bufs[3],
        &ch_bufs[4],
        &ch_bufs[5],
        &ch_bufs[6],
        &ch_bufs[7],
    ];
    let mut out = [0.0_f32; 256];

    let last_tel = assert_no_alloc(|| {
        let mut res = Ok(super::AeroBeamformTelemetry::default());
        for _ in 0..1000 {
            res = proc.process_array_block(&slices, &mut out);
            if res.is_err() {
                break;
            }
        }
        res
    })?;

    assert_eq!(last_tel.processed_samples, 256_000);
    assert_eq!(last_tel.sanitized_sample_count, 0);
    assert!(last_tel.beam_rms_pa.is_finite());
    assert!(last_tel.oaspl_db.is_finite());
    assert!(last_tel.diagonal_removed_power.is_finite());
    Ok(())
}

#[test]
fn convected_delay_and_sum_coherent_gain() -> Result<(), AeroBeamformDspError> {
    let channel_count = 8_usize;
    let arrival_delays = [0_usize, 3, 6, 9, 12, 15, 18, 21];
    let max_arrival = 21_usize;

    let mut cfg = uniform_config(channel_count, false);
    for ch in 0..channel_count {
        cfg.delay_samples[ch] = max_arrival - arrival_delays[ch];
        cfg.channel_weights[ch] = 1.0;
    }
    let mut proc = AeroBeamformRtProcessor::new(cfg)?;

    let total_len = 2048_usize;
    let mut ch_storage = vec![vec![0.0_f32; total_len]; channel_count];
    for ch in 0..channel_count {
        fill_delayed_sine(
            &mut ch_storage[ch],
            1_000.0,
            cfg.sample_rate_hz,
            0.2,
            arrival_delays[ch],
        );
    }
    let ch_refs: Vec<&[f32]> = ch_storage.iter().map(Vec::as_slice).collect();
    let mut out = vec![0.0_f32; total_len];
    let tel = proc.process_array_block(&ch_refs, &mut out)?;

    let steady = &out[64..];
    let rms_out = (steady
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / (steady.len() as f64))
        .sqrt();
    let expected_single_rms = 0.2_f64 / core::f64::consts::SQRT_2;
    let measured_gain_db = 20.0 * (rms_out / expected_single_rms).log10();
    let expected_gain_db = 20.0 * (channel_count as f64).log10();
    assert!(
        (measured_gain_db - expected_gain_db).abs() <= 0.1,
        "同相叠加增益误差超限：实测 {measured_gain_db:.4} dB，理论 {expected_gain_db:.4} dB"
    );
    assert!(tel.tonal_alert_active);

    let tau_zero_mach = convected_propagation_delay_samples(
        [0.0, 0.0, 0.0],
        [0.343, 0.0, 0.0],
        0.0,
        343.0,
        48_000.0,
    )?;
    let tau_downstream = convected_propagation_delay_samples(
        [0.0, 0.0, 0.0],
        [0.343, 0.0, 0.0],
        0.3,
        343.0,
        48_000.0,
    )?;
    let tau_upstream = convected_propagation_delay_samples(
        [0.0, 0.0, 0.0],
        [-0.343, 0.0, 0.0],
        0.3,
        343.0,
        48_000.0,
    )?;
    assert_eq!(tau_zero_mach, 48);
    assert!(tau_downstream < tau_zero_mach);
    assert!(tau_upstream > tau_zero_mach);
    Ok(())
}

#[test]
fn diagonal_removal_suppresses_incoherent_self_noise() -> Result<(), AeroBeamformDspError> {
    let channel_count = 16_usize;
    let total_len = 4096_usize;
    let mut ch_storage = vec![vec![0.0_f32; total_len]; channel_count];
    for (ch, buf) in ch_storage.iter_mut().enumerate() {
        let mut rng = SplitMix64::new(0xA310_0001_u64.wrapping_add((ch as u64) * 0x1000_0037));
        for slot in buf.iter_mut() {
            *slot = rng.next_bipolar_f32() * 0.5;
        }
    }
    let ch_refs: Vec<&[f32]> = ch_storage.iter().map(Vec::as_slice).collect();

    let cfg_no_dr = uniform_config(channel_count, false);
    let cfg_with_dr = uniform_config(channel_count, true);

    let mut out_no_dr = vec![0.0_f32; total_len];
    let mut out_with_dr = vec![0.0_f32; total_len];

    let tel_no_dr = process_offline_array(cfg_no_dr, &ch_refs, &mut out_no_dr)?;
    let tel_with_dr = process_offline_array(cfg_with_dr, &ch_refs, &mut out_with_dr)?;

    let full_power = f64::from(tel_no_dr.beam_rms_pa) * f64::from(tel_no_dr.beam_rms_pa);
    let dr_power = f64::from(tel_with_dr.diagonal_removed_power).max(1.0e-12);
    let suppression_db = 10.0 * (full_power / dr_power).log10();

    assert!(
        suppression_db >= 6.0,
        "对角卸载自噪抑制不足：实测 {suppression_db:.2} dB，门限 >= 6.0 dB"
    );
    assert!(tel_no_dr.oaspl_db - tel_with_dr.oaspl_db >= 6.0);
    assert!(tel_with_dr.self_noise_power > 0.0);
    assert!(!tel_with_dr.tonal_alert_active);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), AeroBeamformDspError> {
    let cfg = uniform_config(4, true);
    let mut proc = AeroBeamformRtProcessor::new(cfg)?;

    let subnormal = f32::MIN_POSITIVE * 0.25;
    let below_floor = AERO_DENORMAL_FLOOR * 0.1;
    let ch0 = [f32::NAN, 0.1, subnormal, 0.2, -below_floor, 0.3];
    let ch1 = [f32::INFINITY, 0.1, 0.15, f32::NEG_INFINITY, 0.2, 0.3];
    let ch2 = [0.05, 0.1, 0.15, 0.2, 0.25, 0.3];
    let ch3 = [0.05, 0.1, 0.15, 0.2, 0.25, 0.3];
    let slices: [&[f32]; 4] = [&ch0, &ch1, &ch2, &ch3];
    let mut out = [0.0_f32; 6];

    let tel = proc.process_array_block(&slices, &mut out)?;
    assert_eq!(tel.sanitized_sample_count, 5);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(tel.beam_rms_pa.is_finite());
    assert!(tel.oaspl_db.is_finite());
    assert!(tel.diagonal_removed_power.is_finite());
    assert!(tel.self_noise_power.is_finite());
    assert!(tel.peak_pressure_pa.is_finite());
    assert_eq!(REF_PRESSURE_PA, 2.0e-5);
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), AeroBeamformDspError> {
    let channel_count = 8_usize;
    let total_len = 2048_usize;
    let block_len = 256_usize;

    let mut cfg = uniform_config(channel_count, true);
    for (ch, slot) in cfg.delay_samples.iter_mut().enumerate().take(channel_count) {
        *slot = ch * 7;
    }

    let mut ch_storage = vec![vec![0.0_f32; total_len]; channel_count];
    for (ch, buf) in ch_storage.iter_mut().enumerate() {
        let mut rng = SplitMix64::new(0x55AA_1234_u64.wrapping_add((ch as u64) * 97));
        for (idx, slot) in buf.iter_mut().enumerate() {
            let t = (idx as f32) / cfg.sample_rate_hz;
            let tone = 0.25 * (core::f32::consts::TAU * 820.0 * t).sin();
            *slot = tone + 0.05 * rng.next_bipolar_f32();
        }
    }

    let full_refs: Vec<&[f32]> = ch_storage.iter().map(Vec::as_slice).collect();
    let mut offline_out = vec![0.0_f32; total_len];
    let offline_tel = process_offline_array(cfg, &full_refs, &mut offline_out)?;

    let mut rt_proc = AeroBeamformRtProcessor::new(cfg)?;
    let mut rt_out = vec![0.0_f32; total_len];
    for block_start in (0..total_len).step_by(block_len) {
        let block_end = block_start + block_len;
        let block_refs: [&[f32]; 8] = [
            &ch_storage[0][block_start..block_end],
            &ch_storage[1][block_start..block_end],
            &ch_storage[2][block_start..block_end],
            &ch_storage[3][block_start..block_end],
            &ch_storage[4][block_start..block_end],
            &ch_storage[5][block_start..block_end],
            &ch_storage[6][block_start..block_end],
            &ch_storage[7][block_start..block_end],
        ];
        let _ = rt_proc.process_array_block(&block_refs, &mut rt_out[block_start..block_end])?;
    }

    let mut max_err = 0.0_f32;
    for (&a, &b) in rt_out.iter().zip(offline_out.iter()) {
        let err = (a - b).abs();
        if err > max_err {
            max_err = err;
        }
    }
    assert!(
        max_err <= 1.0e-6,
        "实时分块与离线整块一致性误差超限：{max_err}"
    );
    assert_eq!(offline_tel.processed_samples, total_len as u64);

    rt_proc.reset();
    let mut rt_out_repeat = vec![0.0_f32; total_len];
    let repeat_tel = rt_proc.process_array_block(&full_refs, &mut rt_out_repeat)?;
    assert_eq!(rt_out_repeat, offline_out);
    assert_eq!(repeat_tel, offline_tel);
    Ok(())
}

#[test]
fn config_validation_and_error_messages() -> Result<(), AeroBeamformDspError> {
    let bad_sr = AeroBeamformDspConfig {
        sample_rate_hz: 4_000.0,
        ..AeroBeamformDspConfig::default()
    };
    assert_eq!(
        AeroBeamformRtProcessor::new(bad_sr).err(),
        Some(AeroBeamformDspError::InvalidSampleRate)
    );
    assert!(
        !AeroBeamformDspError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    let bad_ch = AeroBeamformDspConfig {
        channel_count: 1,
        ..AeroBeamformDspConfig::default()
    };
    assert_eq!(
        AeroBeamformRtProcessor::new(bad_ch).err(),
        Some(AeroBeamformDspError::InvalidChannelCount)
    );
    assert!(
        !AeroBeamformDspError::InvalidChannelCount
            .message_zh()
            .is_empty()
    );

    let bad_mach = AeroBeamformDspConfig {
        mach_number: 0.85,
        ..AeroBeamformDspConfig::default()
    };
    assert_eq!(
        AeroBeamformRtProcessor::new(bad_mach).err(),
        Some(AeroBeamformDspError::InvalidMachNumber)
    );
    assert!(
        !AeroBeamformDspError::InvalidMachNumber
            .message_zh()
            .is_empty()
    );

    let mut bad_delay = AeroBeamformDspConfig::default();
    bad_delay.delay_samples[0] = MAX_AERO_DELAY_SAMPLES;
    assert_eq!(
        AeroBeamformRtProcessor::new(bad_delay).err(),
        Some(AeroBeamformDspError::DelayOutOfRange)
    );
    assert!(
        !AeroBeamformDspError::DelayOutOfRange
            .message_zh()
            .is_empty()
    );

    let mut proc = AeroBeamformRtProcessor::new(AeroBeamformDspConfig::default())?;
    let a = [0.0_f32; 8];
    let mut out = [0.0_f32; 8];
    let mismatch = proc.process_array_block(&[&a], &mut out);
    assert_eq!(
        mismatch.err(),
        Some(AeroBeamformDspError::BufferLengthMismatch)
    );
    assert!(
        !AeroBeamformDspError::BufferLengthMismatch
            .message_zh()
            .is_empty()
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("aero_beamform_rt_dsp");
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
    assert_eq!(checked, 6);
    Ok(())
}
