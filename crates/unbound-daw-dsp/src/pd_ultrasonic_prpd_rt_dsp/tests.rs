use super::{
    DSP_MAX_SENSORS, DSP_PRPD_CHARGE_BINS, DSP_PRPD_PHASE_BINS, DspGridFreq, PdDspError,
    PdUltrasonicParams, PdUltrasonicPrpdDsp,
};
use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

fn inject_damped_pulse(buf: &mut [f32], start: usize, amp: f32, freq_hz: f32, sr: f32) {
    let duration = ((sr * 0.000_25) as usize).max(16);
    for k in 0..duration {
        let idx = start + k;
        if idx >= buf.len() {
            break;
        }
        let t = (k as f32) / sr;
        let env = (-t * 18_000.0).exp();
        buf[idx] += amp * env * (TAU * freq_hz * t).sin();
    }
}

fn fill_grid_hum(buf: &mut [f32], freq_hz: f32, amp: f32, sr: f32) {
    for (i, slot) in buf.iter_mut().enumerate() {
        let t = (i as f32) / sr;
        *slot = amp * (TAU * freq_hz * t).sin();
    }
}

fn rms_f32(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = buf.iter().map(|&x| (x as f64) * (x as f64)).sum();
    (sum_sq / (buf.len() as f64)).sqrt() as f32
}

#[test]
fn process_block_zero_heap_alloc() {
    let sr = 192_000.0_f32;
    let mut dsp = PdUltrasonicPrpdDsp::new(sr);
    let params = PdUltrasonicParams {
        noise_gate_mv: 2.0,
        ..PdUltrasonicParams::default()
    };
    dsp.update_params(&params);

    let mut ch0 = [0.0_f32; 128];
    let mut ch1 = [0.0_f32; 128];
    let mut ch2 = [0.0_f32; 128];
    let mut ch3 = [0.0_f32; 128];
    inject_damped_pulse(&mut ch0, 16, 15.0, 38_000.0, sr);
    inject_damped_pulse(&mut ch1, 20, 14.0, 38_000.0, sr);
    inject_damped_pulse(&mut ch2, 24, 13.0, 38_000.0, sr);
    inject_damped_pulse(&mut ch3, 28, 12.0, 38_000.0, sr);

    let deg_per_block = (50.0_f64 * 360.0 * 128.0) / (sr as f64);

    let snap = assert_no_alloc(|| {
        for b in 0..512_usize {
            let phase = ((b as f64) * deg_per_block).rem_euclid(360.0) as f32;
            let mut refs: [&mut [f32]; DSP_MAX_SENSORS] = [&mut ch0, &mut ch1, &mut ch2, &mut ch3];
            dsp.process_block(&mut refs, phase);
        }
        dsp.telemetry_snapshot()
    });

    assert!(snap.peak_apparent_charge_pc.is_finite());
    assert!(snap.instantaneous_phase_deg.is_finite());
}

#[test]
fn rt_vs_offline_max_abs_diff_le_1e6() {
    let sr = 192_000.0_f32;
    let total_frames = 2048_usize;
    let chunk_frames = 128_usize;

    let params = PdUltrasonicParams {
        grid_freq: DspGridFreq::Hz50,
        noise_gate_mv: 4.0,
        calibration_pc_per_mv: 1.25,
        ..PdUltrasonicParams::default()
    };

    let mut offline_data = vec![vec![0.0_f32; total_frames]; DSP_MAX_SENSORS];
    for (ch, channel) in offline_data.iter_mut().enumerate().take(DSP_MAX_SENSORS) {
        for (i, slot) in channel.iter_mut().enumerate().take(total_frames) {
            let t = (i as f32) / sr;
            *slot = 0.5 * (TAU * 35_000.0 * t).sin();
        }
        inject_damped_pulse(channel, 200 + ch * 4, 25.0, 40_000.0, sr);
        inject_damped_pulse(channel, 1200 + ch * 4, 18.0, 42_000.0, sr);
    }

    let mut rt_data = offline_data.clone();

    let mut offline_dsp = PdUltrasonicPrpdDsp::new(sr);
    offline_dsp.update_params(&params);
    {
        let (a, rest) = offline_data.split_at_mut(1);
        let (b, rest) = rest.split_at_mut(1);
        let (c, d) = rest.split_at_mut(1);
        let mut refs: [&mut [f32]; 4] = [&mut a[0], &mut b[0], &mut c[0], &mut d[0]];
        offline_dsp.process_block(&mut refs, 15.0);
    }

    let mut rt_dsp = PdUltrasonicPrpdDsp::new(sr);
    rt_dsp.update_params(&params);
    let deg_per_sample = (50.0_f64 * 360.0) / (sr as f64);
    for start in (0..total_frames).step_by(chunk_frames) {
        let end = (start + chunk_frames).min(total_frames);
        let sync_phase = (15.0_f64 + (start as f64) * deg_per_sample).rem_euclid(360.0) as f32;
        let (a, rest) = rt_data.split_at_mut(1);
        let (b, rest) = rest.split_at_mut(1);
        let (c, d) = rest.split_at_mut(1);
        let mut refs: [&mut [f32]; 4] = [
            &mut a[0][start..end],
            &mut b[0][start..end],
            &mut c[0][start..end],
            &mut d[0][start..end],
        ];
        rt_dsp.process_block(&mut refs, sync_phase);
    }

    let mut max_abs_diff = 0.0_f32;
    for ch in 0..DSP_MAX_SENSORS {
        for i in 0..total_frames {
            let diff = (offline_data[ch][i] - rt_data[ch][i]).abs();
            if diff > max_abs_diff {
                max_abs_diff = diff;
            }
        }
    }

    assert!(
        max_abs_diff <= 1.0e-6,
        "实时分块与离线最大绝对误差超出阈值: {max_abs_diff}"
    );

    let off_snap = offline_dsp.telemetry_snapshot();
    let rt_snap = rt_dsp.telemetry_snapshot();
    assert_eq!(off_snap.prpd_grid, rt_snap.prpd_grid);
    assert!((off_snap.peak_apparent_charge_pc - rt_snap.peak_apparent_charge_pc).abs() <= 1.0e-5);
    assert!((off_snap.positive_half_peak_pc - rt_snap.positive_half_peak_pc).abs() <= 1.0e-5);
    assert!((off_snap.negative_half_peak_pc - rt_snap.negative_half_peak_pc).abs() <= 1.0e-5);
}

#[test]
fn bandpass_rejects_low_freq_hum() {
    let sr = 192_000.0_f32;
    for hum_hz in [50.0_f32, 60.0_f32] {
        let mut dsp = PdUltrasonicPrpdDsp::new(sr);
        let params = PdUltrasonicParams {
            grid_freq: if hum_hz == 50.0 {
                DspGridFreq::Hz50
            } else {
                DspGridFreq::Hz60
            },
            highpass_hz: 20_000.0,
            lowpass_hz: 60_000.0,
            noise_gate_mv: 50.0,
            ..PdUltrasonicParams::default()
        };
        dsp.update_params(&params);

        let total = 38_400_usize;
        let mut buf = vec![0.0_f32; total];
        fill_grid_hum(&mut buf, hum_hz, 100.0, sr);
        let in_rms = rms_f32(&buf[total / 2..]);

        dsp.process_single_channel(&mut buf, 0.0);
        let out_rms = rms_f32(&buf[total / 2..]);

        let attenuation_db = 20.0 * ((in_rms / out_rms.max(1.0e-12)).log10());
        assert!(
            attenuation_db >= 40.0,
            "{hum_hz} Hz 工频抑制不足: {attenuation_db} dB"
        );
    }
}

#[test]
fn pulse_detector_phase_resolution_and_charge_accuracy() {
    let sr = 192_000.0_f32;
    let mut dsp = PdUltrasonicPrpdDsp::new(sr);
    let params = PdUltrasonicParams {
        grid_freq: DspGridFreq::Hz50,
        highpass_hz: 15_000.0,
        lowpass_hz: 65_000.0,
        noise_gate_mv: 3.0,
        min_pulse_separation_us: 300.0,
        calibration_pc_per_mv: 2.0,
        phase_offset_deg: 0.0,
        max_charge_pc: 200.0,
        decay_factor: 0.999,
    };
    dsp.update_params(&params);

    let samples_per_cycle = (sr / 50.0) as usize;
    let mut buf = vec![0.0_f32; samples_per_cycle];

    let pos_idx = (samples_per_cycle as f32 * (60.0 / 360.0)) as usize;
    let neg_idx = (samples_per_cycle as f32 * (240.0 / 360.0)) as usize;

    inject_damped_pulse(&mut buf, pos_idx, 30.0, 40_000.0, sr);
    inject_damped_pulse(&mut buf, neg_idx, 20.0, 40_000.0, sr);

    dsp.process_single_channel(&mut buf, 0.0);
    let snap = dsp.telemetry_snapshot();

    assert!(snap.positive_half_peak_pc > 0.0, "正半周应检测到局放脉冲");
    assert!(snap.negative_half_peak_pc > 0.0, "负半周应检测到局放脉冲");
    assert!(snap.positive_half_peak_pc > snap.negative_half_peak_pc);
    assert!(snap.peak_apparent_charge_pc > 20.0);
    assert!(snap.pulse_rate_pps > 0.0);

    let mut pos_bin_hits = 0_u32;
    let mut neg_bin_hits = 0_u32;
    for p in 0..DSP_PRPD_PHASE_BINS {
        let phase_center = (p as f32 + 0.5) * (360.0 / DSP_PRPD_PHASE_BINS as f32);
        let col_sum: u32 = (0..DSP_PRPD_CHARGE_BINS)
            .map(|c| snap.prpd_grid[p * DSP_PRPD_CHARGE_BINS + c])
            .sum();
        if col_sum > 0 {
            if (phase_center - 60.0).abs() <= 5.0 {
                pos_bin_hits += col_sum;
            }
            if (phase_center - 240.0).abs() <= 5.0 {
                neg_bin_hits += col_sum;
            }
        }
    }

    assert!(pos_bin_hits >= 1, "60度相位 ±5度范围内应命中正半周局放脉冲");
    assert!(
        neg_bin_hits >= 1,
        "240度相位 ±5度范围内应命中负半周局放脉冲"
    );
}

#[test]
fn nan_inf_denormal_immunity() {
    let sr = 192_000.0_f32;
    let mut dsp = PdUltrasonicPrpdDsp::new(sr);

    let bad_params = PdUltrasonicParams {
        grid_freq: DspGridFreq::Hz50,
        highpass_hz: f32::NAN,
        lowpass_hz: f32::INFINITY,
        noise_gate_mv: f32::NEG_INFINITY,
        min_pulse_separation_us: f32::NAN,
        calibration_pc_per_mv: f32::INFINITY,
        phase_offset_deg: f32::NAN,
        max_charge_pc: f32::NEG_INFINITY,
        decay_factor: f32::NAN,
    };
    dsp.update_params(&bad_params);

    let subnormal = f32::from_bits(1);
    let mut ch0 = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        0.0,
        1.0,
        -1.0,
        subnormal,
    ];
    let mut ch1 = [
        subnormal,
        f32::NAN,
        2.0,
        f32::INFINITY,
        -subnormal,
        f32::NEG_INFINITY,
        0.5,
        0.0,
    ];
    let mut refs: [&mut [f32]; 2] = [&mut ch0, &mut ch1];
    dsp.process_block(&mut refs, f32::NAN);

    for s in ch0.iter().chain(ch1.iter()) {
        assert!(s.is_finite(), "输出不得包含 NaN 或 Inf");
        assert!(!s.is_subnormal(), "输出不得包含次正规数");
    }

    let snap = dsp.telemetry_snapshot();
    assert!(snap.instantaneous_phase_deg.is_finite());
    assert!(snap.noise_floor_mv.is_finite());
    assert!(snap.peak_apparent_charge_pc.is_finite());
    assert!(snap.pulse_rate_pps.is_finite());
    assert!(snap.positive_half_peak_pc.is_finite());
    assert!(snap.negative_half_peak_pc.is_finite());
    assert!(snap.active_sensor_peaks_mv.iter().all(|v| v.is_finite()));
    assert!(snap.sensor_tdoa_us.iter().all(|v| v.is_finite()));
}

#[test]
fn tdoa_cross_channel_delay_estimation() {
    let sr = 192_000.0_f32;
    let mut dsp = PdUltrasonicPrpdDsp::new(sr);
    let params = PdUltrasonicParams {
        noise_gate_mv: 2.0,
        ..PdUltrasonicParams::default()
    };
    dsp.update_params(&params);

    let delays_samples = [0_usize, 8, 16, 24];
    let len = 256_usize;
    let mut ch0 = vec![0.0_f32; len];
    let mut ch1 = vec![0.0_f32; len];
    let mut ch2 = vec![0.0_f32; len];
    let mut ch3 = vec![0.0_f32; len];

    inject_damped_pulse(&mut ch0, 64 + delays_samples[0], 30.0, 40_000.0, sr);
    inject_damped_pulse(&mut ch1, 64 + delays_samples[1], 30.0, 40_000.0, sr);
    inject_damped_pulse(&mut ch2, 64 + delays_samples[2], 30.0, 40_000.0, sr);
    inject_damped_pulse(&mut ch3, 64 + delays_samples[3], 30.0, 40_000.0, sr);

    let mut refs: [&mut [f32]; 4] = [&mut ch0, &mut ch1, &mut ch2, &mut ch3];
    dsp.process_block(&mut refs, 0.0);

    let snap = dsp.telemetry_snapshot();
    let sample_period_us = 1_000_000.0_f32 / sr;
    assert_eq!(snap.sensor_tdoa_us[0], 0.0);

    for ch in 1..DSP_MAX_SENSORS {
        let expected_us = (delays_samples[ch] as f32) * sample_period_us;
        let err_us = (snap.sensor_tdoa_us[ch] - expected_us).abs();
        assert!(
            err_us <= sample_period_us + 0.01,
            "通道 {ch} TDOA 偏差过大: got={}, expected={expected_us}, err={err_us}",
            snap.sensor_tdoa_us[ch]
        );
    }
}

#[test]
fn error_display_is_simplified_chinese() {
    let errors = [
        PdDspError::InvalidSampleRate,
        PdDspError::NonFiniteParameter,
        PdDspError::InvalidPassbandRange,
        PdDspError::InvalidCalibrationValue,
        PdDspError::InvalidDecayFactor,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pd_ultrasonic_prpd_rt_dsp");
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
    assert_eq!(checked, 7);
    Ok(())
}
