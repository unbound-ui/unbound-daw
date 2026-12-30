use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    CINEMA_PEQ_BANDS_PER_CHANNEL, CinemaBChainDspError, CinemaBChainRtConfig,
    CinemaBChainRtProcessor, CinemaPeqBandRt, MAX_CINEMA_RT_CHANNELS, PinkNoiseTestMode,
};

fn build_loaded_12ch_config(sample_rate_hz: f32) -> CinemaBChainRtConfig {
    let mut cfg = CinemaBChainRtConfig::new_flat(sample_rate_hz, MAX_CINEMA_RT_CHANNELS);
    cfg.noise_mode = PinkNoiseTestMode::BandLimitedScreen500To2000Hz;
    cfg.noise_target_channel = 1;
    cfg.noise_level_dbfs = -20.0;
    let mut ch = 0usize;
    while ch < MAX_CINEMA_RT_CHANNELS {
        let ch_cfg = &mut cfg.channels[ch];
        ch_cfg.trim_db = if ch < 3 { -1.5 } else { -3.0 };
        ch_cfg.delay_ms = (ch as f32) * 4.25;
        ch_cfg.screen_hf_shelf_db = if ch < 3 { 2.5 } else { -1.0 };
        ch_cfg.screen_hf_shelf_hz = 4000.0;
        ch_cfg.is_lfe_channel = ch == 3;
        ch_cfg.lfe_inband_boost_db = if ch == 3 { 10.0 } else { 0.0 };
        let mut band = 0usize;
        while band < CINEMA_PEQ_BANDS_PER_CHANNEL {
            ch_cfg.peq_bands[band] = CinemaPeqBandRt {
                enabled: true,
                freq_hz: 63.0 * (2.0_f32.powf((band as f32) * 0.85)),
                gain_db: if band % 2 == 0 { 1.5 } else { -1.5 },
                q_factor: 1.4,
            };
            band += 1;
        }
        ch += 1;
    }
    cfg
}

#[test]
fn rt_zero_alloc_1000x256_full_load() {
    let cfg = build_loaded_12ch_config(48_000.0);
    let mut proc = match CinemaBChainRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化处理器失败: {err}");
            return;
        }
    };

    const BLOCK: usize = 256;
    let mut in_data = [[0.0_f32; BLOCK]; MAX_CINEMA_RT_CHANNELS];
    let mut out_data = [[0.0_f32; BLOCK]; MAX_CINEMA_RT_CHANNELS];

    let mut ch = 0usize;
    while ch < MAX_CINEMA_RT_CHANNELS {
        let mut i = 0usize;
        while i < BLOCK {
            in_data[ch][i] = ((i as f32) * 0.07 + (ch as f32) * 0.3).sin() * 0.1;
            i += 1;
        }
        ch += 1;
    }

    let in_slices: [&[f32]; MAX_CINEMA_RT_CHANNELS] = [
        &in_data[0],
        &in_data[1],
        &in_data[2],
        &in_data[3],
        &in_data[4],
        &in_data[5],
        &in_data[6],
        &in_data[7],
        &in_data[8],
        &in_data[9],
        &in_data[10],
        &in_data[11],
    ];

    let [o0, o1, o2, o3, o4, o5, o6, o7, o8, o9, o10, o11] = &mut out_data;
    let mut out_slices: [&mut [f32]; MAX_CINEMA_RT_CHANNELS] = [
        o0.as_mut_slice(),
        o1.as_mut_slice(),
        o2.as_mut_slice(),
        o3.as_mut_slice(),
        o4.as_mut_slice(),
        o5.as_mut_slice(),
        o6.as_mut_slice(),
        o7.as_mut_slice(),
        o8.as_mut_slice(),
        o9.as_mut_slice(),
        o10.as_mut_slice(),
        o11.as_mut_slice(),
    ];

    let mut total_frames = 0u64;
    let mut iter = 0usize;
    while iter < 1000 {
        let res = assert_no_alloc(|| proc.process_block_rt(&in_slices, &mut out_slices));
        match res {
            Ok(tel) => {
                total_frames = tel.processed_frames;
                assert_eq!(tel.active_channels, MAX_CINEMA_RT_CHANNELS);
            }
            Err(err) => assert!(false, "实时处理失败: {err}"),
        }
        iter += 1;
    }
    assert_eq!(total_frames, 1000 * 256);
}

#[test]
fn rt_matches_offline_reference_within_1e6() {
    let cfg = build_loaded_12ch_config(48_000.0);
    let total_frames = 2048usize;
    let mut full_inputs = vec![vec![0.0_f32; total_frames]; MAX_CINEMA_RT_CHANNELS];
    let mut ch = 0usize;
    while ch < MAX_CINEMA_RT_CHANNELS {
        let mut i = 0usize;
        while i < total_frames {
            full_inputs[ch][i] = ((i as f32) * 0.05 + (ch as f32) * 0.4).sin() * 0.15;
            i += 1;
        }
        ch += 1;
    }
    let full_in_refs: Vec<&[f32]> = full_inputs.iter().map(|v| v.as_slice()).collect();
    let (offline_out, offline_tel) =
        match CinemaBChainRtProcessor::render_offline_reference(cfg, &full_in_refs) {
            Ok(pair) => pair,
            Err(err) => {
                assert!(false, "离线参考渲染失败: {err}");
                return;
            }
        };

    let mut rt_proc = match CinemaBChainRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "实时处理器初始化失败: {err}");
            return;
        }
    };
    let mut rt_out = vec![vec![0.0_f32; total_frames]; MAX_CINEMA_RT_CHANNELS];
    let chunk = 256usize;
    let mut offset = 0usize;
    while offset < total_frames {
        let in_refs: Vec<&[f32]> = full_inputs
            .iter()
            .map(|v| &v[offset..offset + chunk])
            .collect();
        let mut out_vecs = vec![vec![0.0_f32; chunk]; MAX_CINEMA_RT_CHANNELS];
        let mut out_refs: Vec<&mut [f32]> = out_vecs.iter_mut().map(|v| v.as_mut_slice()).collect();
        let res = rt_proc.process_block_rt(&in_refs, &mut out_refs);
        assert!(res.is_ok());
        ch = 0;
        while ch < MAX_CINEMA_RT_CHANNELS {
            let mut i = 0usize;
            while i < chunk {
                rt_out[ch][offset + i] = out_vecs[ch][i];
                i += 1;
            }
            ch += 1;
        }
        offset += chunk;
    }

    let mut max_err = 0.0_f32;
    ch = 0;
    while ch < MAX_CINEMA_RT_CHANNELS {
        let mut i = 0usize;
        while i < total_frames {
            let diff = (rt_out[ch][i] - offline_out[ch][i]).abs();
            if diff > max_err {
                max_err = diff;
            }
            i += 1;
        }
        ch += 1;
    }
    assert!(max_err <= 1e-6, "RT 与离线误差过大: {max_err}");
    assert_eq!(offline_tel.processed_frames, total_frames as u64);
}

#[test]
fn lfe_lr4_lowpass_attenuates_200hz_by_at_least_12db() {
    let sample_rate_hz = 48_000.0_f32;
    let mut cfg = CinemaBChainRtConfig::new_flat(sample_rate_hz, 1);
    cfg.channels[0].is_lfe_channel = true;
    cfg.channels[0].lfe_inband_boost_db = 0.0;

    let frames = 4096usize;
    let mut sine_60 = vec![0.0_f32; frames];
    let mut sine_200 = vec![0.0_f32; frames];
    let mut i = 0usize;
    while i < frames {
        let t = (i as f32) / sample_rate_hz;
        sine_60[i] = (TAU * 60.0 * t).sin() * 0.5;
        sine_200[i] = (TAU * 200.0 * t).sin() * 0.5;
        i += 1;
    }

    let (out_60, _) = match CinemaBChainRtProcessor::render_offline_reference(cfg, &[&sine_60]) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "60Hz 测试失败: {err}");
            return;
        }
    };
    let (out_200, _) = match CinemaBChainRtProcessor::render_offline_reference(cfg, &[&sine_200]) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "200Hz 测试失败: {err}");
            return;
        }
    };

    let mut sq_60 = 0.0_f32;
    let mut sq_200 = 0.0_f32;
    let start = 2048usize;
    i = start;
    while i < frames {
        sq_60 += out_60[0][i] * out_60[0][i];
        sq_200 += out_200[0][i] * out_200[0][i];
        i += 1;
    }
    let rms_60 = (sq_60 / ((frames - start) as f32)).sqrt();
    let rms_200 = (sq_200 / ((frames - start) as f32)).sqrt();
    let attenuation_db = 20.0 * (rms_60 / rms_200.max(1e-9)).log10();
    assert!(
        attenuation_db >= 12.0,
        "LFE 200Hz 衰减不足: {attenuation_db:.2} dB"
    );
}

#[test]
fn pink_noise_off_is_zero_and_on_converges_to_target_dbfs() {
    let sample_rate_hz = 48_000.0_f32;
    let target_dbfs = -20.0_f32;
    let frames = 24_000usize;
    let zeros = vec![0.0_f32; frames];

    let cfg_off = CinemaBChainRtConfig::new_flat(sample_rate_hz, 2);
    let (out_off, _) =
        match CinemaBChainRtProcessor::render_offline_reference(cfg_off, &[&zeros, &zeros]) {
            Ok(res) => res,
            Err(err) => {
                assert!(false, "关闭噪声测试失败: {err}");
                return;
            }
        };
    let mut i = 0usize;
    while i < frames {
        assert_eq!(out_off[0][i], 0.0);
        assert_eq!(out_off[1][i], 0.0);
        i += 1;
    }

    let modes = [
        PinkNoiseTestMode::BandLimitedScreen500To2000Hz,
        PinkNoiseTestMode::BandLimitedLfe20To120Hz,
        PinkNoiseTestMode::FullBandPink,
    ];
    let mut m_idx = 0usize;
    while m_idx < modes.len() {
        let mut cfg_on = CinemaBChainRtConfig::new_flat(sample_rate_hz, 2);
        cfg_on.noise_mode = modes[m_idx];
        cfg_on.noise_target_channel = 1;
        cfg_on.noise_level_dbfs = target_dbfs;

        let (out_on, _) =
            match CinemaBChainRtProcessor::render_offline_reference(cfg_on, &[&zeros, &zeros]) {
                Ok(res) => res,
                Err(err) => {
                    assert!(false, "开启噪声测试失败: {err}");
                    return;
                }
            };
        let mut sum_sq = 0.0_f32;
        let skip = 4096usize;
        i = skip;
        while i < frames {
            assert_eq!(out_on[0][i], 0.0);
            sum_sq += out_on[1][i] * out_on[1][i];
            i += 1;
        }
        let rms = (sum_sq / ((frames - skip) as f32)).sqrt();
        let rms_dbfs = 20.0 * rms.max(1e-9).log10();
        let diff_db = (rms_dbfs - target_dbfs).abs();
        assert!(
            diff_db <= 1.5,
            "模式 {:?} 粉红噪声 RMS 偏差过大: 实际 {rms_dbfs:.2} dBFS, 目标 {target_dbfs:.2} dBFS",
            modes[m_idx]
        );
        m_idx += 1;
    }
}

#[test]
fn sanitizes_nan_inf_and_denormals_accurately() {
    let cfg = CinemaBChainRtConfig::new_flat(48_000.0, 1);
    let mut proc = match CinemaBChainRtProcessor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "处理器初始化失败: {err}");
            return;
        }
    };

    let mut input = [0.0_f32; 64];
    input[0] = f32::NAN;
    input[1] = f32::INFINITY;
    input[2] = f32::NEG_INFINITY;
    input[3] = 1e-30_f32;
    input[4] = f32::from_bits(1);
    input[5] = 0.25_f32;
    let mut output = [0.0_f32; 64];

    let tel = match proc.process_block_rt(&[&input], &mut [&mut output]) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "处理失败: {err}");
            return;
        }
    };

    assert_eq!(tel.sanitized_sample_count, 5);
    let mut i = 0usize;
    while i < output.len() {
        assert!(output[i].is_finite());
        i += 1;
    }
    assert!((output[5] - 0.25_f32).abs() <= 1e-6);
}

#[test]
fn fractional_delay_and_validation_errors_are_chinese() {
    let mut bad_sr = CinemaBChainRtConfig::new_flat(22_050.0, 2);
    assert_eq!(
        CinemaBChainRtProcessor::new(bad_sr).err(),
        Some(CinemaBChainDspError::InvalidSampleRate)
    );
    bad_sr.sample_rate_hz = 48_000.0;
    bad_sr.channel_count = 0;
    assert_eq!(
        CinemaBChainRtProcessor::new(bad_sr).err(),
        Some(CinemaBChainDspError::InvalidChannelCount)
    );
    let mut bad_delay = CinemaBChainRtConfig::new_flat(48_000.0, 1);
    bad_delay.channels[0].delay_ms = 120.0;
    assert_eq!(
        CinemaBChainRtProcessor::new(bad_delay).err(),
        Some(CinemaBChainDspError::InvalidParameter)
    );

    let sr_msg = format!("{}", CinemaBChainDspError::InvalidSampleRate);
    assert!(sr_msg.contains("采样率"));

    let mut cfg = CinemaBChainRtConfig::new_flat(48_000.0, 1);
    cfg.channels[0].delay_ms = 10.0;
    let mut input = [0.0_f32; 1024];
    input[0] = 1.0;
    let (out, _) = match CinemaBChainRtProcessor::render_offline_reference(cfg, &[&input]) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "延时测试失败: {err}");
            return;
        }
    };
    assert!((out[0][480] - 1.0).abs() <= 1e-6);
    assert!(out[0][0].abs() <= 1e-6);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cinema_bchain_rt_dsp");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "无法读取模块目录: {err}");
            return;
        }
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let forbidden_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let gen_ident_patterns = [
        ["let ", "gen "].concat(),
        ["let mut ", "gen "].concat(),
        ["fn ", "gen("].concat(),
    ];

    let mut checked_files = 0usize;
    for entry in entries {
        let path = match entry {
            Ok(e) => e.path(),
            Err(err) => {
                assert!(false, "目录项读取失败: {err}");
                return;
            }
        };
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "读取源码失败: {err}");
                return;
            }
        };
        assert!(
            !content.contains(&slash_slash),
            "检测到禁止的注释符号于 {:?}",
            path
        );
        assert!(
            !content.contains(&slash_star),
            "检测到禁止的块注释符号于 {:?}",
            path
        );
        assert!(
            !content.contains(&star_slash),
            "检测到禁止的块注释结束符于 {:?}",
            path
        );

        let mut i = 0usize;
        while i < forbidden_tokens.len() {
            assert!(
                !content.contains(&forbidden_tokens[i]),
                "检测到禁止关键字 {} 于 {:?}",
                forbidden_tokens[i],
                path
            );
            i += 1;
        }
        let mut g = 0usize;
        while g < gen_ident_patterns.len() {
            assert!(
                !content.contains(&gen_ident_patterns[g]),
                "检测到保留字标识符 {} 于 {:?}",
                gen_ident_patterns[g],
                path
            );
            g += 1;
        }
        checked_files += 1;
    }
    assert!(checked_files >= 5, "源码文件数量不足");
}
