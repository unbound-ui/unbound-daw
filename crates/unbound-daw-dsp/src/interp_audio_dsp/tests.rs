use assert_no_alloc::assert_no_alloc;

use crate::interp_audio_dsp::config::{
    DEFAULT_HPF_HZ, InterpDspConfig, InterpDspError, MAX_NOTCH_BANDS, MonitorRouteTarget,
    NotchBandConfig,
};
use crate::interp_audio_dsp::processor::InterpAudioProcessor;
use crate::interp_audio_dsp::shock_limiter::{dbfs_to_linear, linear_to_dbfs};

fn make_sine_buffer(len: usize, freq_hz: f32, sample_rate_hz: f32, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for idx in 0..len {
        let phase = std::f32::consts::TAU * freq_hz * (idx as f32) / sample_rate_hz;
        out.push(phase.sin() * amp);
    }
    out
}

fn measure_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    for s in samples {
        let v = f64::from(*s);
        sum_sq += v * v;
    }
    (sum_sq / (samples.len() as f64)).sqrt() as f32
}

#[test]
fn zero_alloc_rt_audio_block() {
    let config = InterpDspConfig::default();
    let Ok(mut proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化同传 DSP 处理器失败");
        return;
    };
    let floor = make_sine_buffer(256, 440.0, config.sample_rate_hz, 0.25);
    let relay = make_sine_buffer(256, 660.0, config.sample_rate_hz, 0.25);
    let mut out = vec![0.0_f32; 256];

    let result = assert_no_alloc(|| proc.process_block(&floor, &relay, &mut out));
    assert!(result.is_ok());
}

#[test]
fn equal_power_crossfade_clickless() {
    let config = InterpDspConfig {
        sample_rate_hz: 48000.0,
        crossfade_ms: 8.0,
        ..InterpDspConfig::default()
    };
    let Ok(mut proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化同传 DSP 处理器失败");
        return;
    };
    let len = 1024;
    let floor = vec![0.15_f32; len];
    let relay = vec![-0.15_f32; len];
    let mut out = vec![0.0_f32; len];

    let warmup = proc.process_block(&floor, &relay, &mut out);
    assert!(warmup.is_ok());

    proc.set_route(MonitorRouteTarget::Relay);
    let switched = proc.process_block(&floor, &relay, &mut out);
    assert!(switched.is_ok());
    if let Ok(meter) = switched {
        assert!((meter.crossfade_position - 1.0).abs() < 1.0e-5);
    }

    let mut max_diff = 0.0_f32;
    for idx in 1..len {
        let diff = (out[idx] - out[idx - 1]).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff <= 0.02, "交叉淡变相邻采样阶跃超限：{}", max_diff);
}

#[test]
fn cough_mute_soft_ramp_zipper_free() {
    let config = InterpDspConfig {
        sample_rate_hz: 48000.0,
        cough_ramp_ms: 10.0,
        ..InterpDspConfig::default()
    };
    let Ok(mut proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化同传 DSP 处理器失败");
        return;
    };
    let len = 1024;
    let floor = make_sine_buffer(len, 1000.0, config.sample_rate_hz, 0.5);
    let relay = vec![0.0_f32; len];
    let mut out = vec![0.0_f32; len];

    let first = proc.process_block(&floor, &relay, &mut out);
    assert!(first.is_ok());
    let active_rms = measure_rms(&out[256..]);

    proc.set_cough_muted(true);
    let ramp = proc.process_block(&floor, &relay, &mut out);
    assert!(ramp.is_ok());
    if let Ok(meter) = ramp {
        assert!(meter.cough_gain_linear == 0.0);
    }

    let muted_block = proc.process_block(&floor, &relay, &mut out);
    assert!(muted_block.is_ok());
    let muted_rms = measure_rms(&out);
    let atten_db = linear_to_dbfs(active_rms) - linear_to_dbfs(muted_rms);
    assert!(atten_db >= 90.0, "咳嗽静音衰减不足：{} dB", atten_db);
}

#[test]
fn shock_limiter_true_peak_clamp() {
    let ceiling_dbfs = -3.0_f32;
    let config = InterpDspConfig {
        sample_rate_hz: 48000.0,
        shock_ceiling_dbfs: ceiling_dbfs,
        shock_release_ms: 60.0,
        ..InterpDspConfig::default()
    };
    let Ok(mut proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化同传 DSP 处理器失败");
        return;
    };
    let len = 512;
    let mut floor = vec![0.0_f32; len];
    let relay = vec![0.0_f32; len];
    let mut out = vec![0.0_f32; len];
    let spike = dbfs_to_linear(12.0);
    floor[100] = spike;
    floor[101] = -spike;

    let result = proc.process_block(&floor, &relay, &mut out);
    assert!(result.is_ok());
    if let Ok(meter) = result {
        assert!(
            meter.output_peak_dbfs <= ceiling_dbfs + 0.1,
            "防声震峰值超限：{} dBFS",
            meter.output_peak_dbfs
        );
        assert!(meter.shock_trigger_count >= 1);
        assert!(meter.shock_gain_reduction_db > 10.0);
    }
}

#[test]
fn hpf_100hz_and_notch_attenuation() {
    let mut notch_bands = [NotchBandConfig::default(); MAX_NOTCH_BANDS];
    notch_bands[0] = NotchBandConfig {
        enabled: true,
        center_hz: 2000.0,
        q_factor: 8.0,
        attenuation_db: 18.0,
    };
    let config = InterpDspConfig {
        sample_rate_hz: 48000.0,
        hpf_cutoff_hz: DEFAULT_HPF_HZ,
        notch_bands,
        ..InterpDspConfig::default()
    };
    let Ok(mut proc_low) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化低频测试处理器失败");
        return;
    };
    let len = 4800;
    let low_tone = make_sine_buffer(len, 30.0, config.sample_rate_hz, 0.4);
    let zeros = vec![0.0_f32; len];
    let mut out = vec![0.0_f32; len];

    let low_res = proc_low.process_block(&low_tone, &zeros, &mut out);
    assert!(low_res.is_ok());
    let low_in_rms = measure_rms(&low_tone[2400..]);
    let low_out_rms = measure_rms(&out[2400..]);
    let low_atten_db = linear_to_dbfs(low_in_rms) - linear_to_dbfs(low_out_rms);
    assert!(
        low_atten_db >= 12.0,
        "100 Hz HPF 在 30 Hz 衰减不足：{} dB",
        low_atten_db
    );

    let Ok(mut proc_notch) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化陷波测试处理器失败");
        return;
    };
    let howl_tone = make_sine_buffer(len, 2000.0, config.sample_rate_hz, 0.4);
    let notch_res = proc_notch.process_block(&howl_tone, &zeros, &mut out);
    assert!(notch_res.is_ok());
    let notch_in_rms = measure_rms(&howl_tone[2400..]);
    let notch_out_rms = measure_rms(&out[2400..]);
    let notch_atten_db = linear_to_dbfs(notch_in_rms) - linear_to_dbfs(notch_out_rms);
    assert!(
        notch_atten_db >= 12.0,
        "2000 Hz 啸叫陷波衰减不足：{} dB",
        notch_atten_db
    );
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let config = InterpDspConfig::default();
    let Ok(mut proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化同传 DSP 处理器失败");
        return;
    };
    let floor = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-38_f32, 0.1];
    let relay = [0.0, 0.0, 0.0, 0.0, 0.0];
    let mut out = [1.0_f32; 5];

    let result = proc.process_block(&floor, &relay, &mut out);
    assert!(result.is_ok());
    for s in out {
        assert!(s.is_finite());
    }
    if let Ok(meter) = result {
        assert!(meter.sanitized_sample_count >= 4);
    }
}

#[test]
fn rt_vs_offline_bit_consistency() {
    let mut notch_bands = [NotchBandConfig::default(); MAX_NOTCH_BANDS];
    notch_bands[0] = NotchBandConfig {
        enabled: true,
        center_hz: 1500.0,
        q_factor: 6.0,
        attenuation_db: 12.0,
    };
    let config = InterpDspConfig {
        sample_rate_hz: 48000.0,
        notch_bands,
        ..InterpDspConfig::default()
    };
    let len = 1024;
    let floor = make_sine_buffer(len, 440.0, config.sample_rate_hz, 0.35);
    let relay = make_sine_buffer(len, 880.0, config.sample_rate_hz, 0.35);

    let Ok(mut offline_proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化离线处理器失败");
        return;
    };
    let mut offline_out = vec![0.0_f32; len];
    assert!(
        offline_proc
            .process_block(&floor, &relay, &mut offline_out)
            .is_ok()
    );

    let Ok(mut rt_proc) = InterpAudioProcessor::new(config) else {
        assert!(false, "初始化实时处理器失败");
        return;
    };
    let mut rt_out = vec![0.0_f32; len];
    let mut offset = 0;
    while offset < len {
        let end = (offset + 64).min(len);
        assert!(
            rt_proc
                .process_block(
                    &floor[offset..end],
                    &relay[offset..end],
                    &mut rt_out[offset..end]
                )
                .is_ok()
        );
        offset = end;
    }

    let mut max_err = 0.0_f32;
    for idx in 0..len {
        let err = (rt_out[idx] - offline_out[idx]).abs();
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err <= 1.0e-6, "RT 与离线误差超限：{}", max_err);
}

#[test]
fn config_validation_and_zh_errors() {
    let bad_sr = InterpDspConfig {
        sample_rate_hz: 4000.0,
        ..InterpDspConfig::default()
    };
    assert_eq!(
        InterpAudioProcessor::new(bad_sr).err(),
        Some(InterpDspError::InvalidSampleRate)
    );
    assert!(
        InterpDspError::InvalidSampleRate
            .to_string()
            .contains("采样率")
    );

    let bad_xfade = InterpDspConfig {
        crossfade_ms: 12.0,
        ..InterpDspConfig::default()
    };
    assert_eq!(
        InterpAudioProcessor::new(bad_xfade).err(),
        Some(InterpDspError::CrossfadeDurationOutOfRange)
    );
    assert!(
        InterpDspError::CrossfadeDurationOutOfRange
            .to_string()
            .contains("交叉淡变")
    );

    let bad_cough = InterpDspConfig {
        cough_ramp_ms: 30.0,
        ..InterpDspConfig::default()
    };
    assert_eq!(
        InterpAudioProcessor::new(bad_cough).err(),
        Some(InterpDspError::CoughRampOutOfRange)
    );

    let bad_ceiling = InterpDspConfig {
        shock_ceiling_dbfs: 0.0,
        ..InterpDspConfig::default()
    };
    assert_eq!(
        InterpAudioProcessor::new(bad_ceiling).err(),
        Some(InterpDspError::ShockCeilingOutOfRange)
    );

    let mismatch = InterpDspError::BufferLengthMismatch {
        expected: 128,
        actual: 64,
    };
    assert!(mismatch.to_string().contains("缓冲区长度"));
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("interp_audio_dsp");
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "读取目录失败：{}", err);
            return;
        }
    };

    let slash2 = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let p_a = format!("{}{}", "un", "safe");
    let p_b = format!("{}{}", "ex", "tern");
    let p_c = format!("{}{}", "trans", "mute");
    let p_d = format!("{}{}", "Hash", "Map");
    let p_e = format!("{}{}", "Hash", "Set");
    let p_f = format!("{}{}", "un", "wrap(");
    let p_g = format!("{}{}", "ex", "pect(");
    let p_h = format!("{}{}", "pa", "nic!(");
    let p_i = format!("{}{}", "to", "do!(");
    let p_j = format!("{}{}", "un", "implemented!(");
    let p_k = format!("{}{}", "g", "en");

    let banned = [
        slash2.as_str(),
        block_open.as_str(),
        block_close.as_str(),
        p_a.as_str(),
        p_b.as_str(),
        p_c.as_str(),
        p_d.as_str(),
        p_e.as_str(),
        p_f.as_str(),
        p_g.as_str(),
        p_h.as_str(),
        p_i.as_str(),
        p_j.as_str(),
    ];

    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            assert!(false, "读取源文件失败：{:?}", path);
            return;
        };
        for needle in banned {
            assert!(
                !content.contains(needle),
                "文件 {:?} 触发禁止模式：{}",
                path,
                needle
            );
        }
        for token in content.split(|ch: char| !ch.is_alphanumeric() && ch != '_') {
            assert!(
                token != p_k,
                "文件 {:?} 使用了 Rust 2024 保留字标识符",
                path
            );
        }
    }
}
