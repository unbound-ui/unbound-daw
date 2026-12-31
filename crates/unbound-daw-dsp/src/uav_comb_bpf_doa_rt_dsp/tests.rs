use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;
use std::fs;
use std::path::Path;

use super::{
    UAV_RT_DENORMAL_FLOOR, UAV_RT_FFT_SIZE, UavCombBpfDoaRtProcessor, UavCombDoaDspConfig,
    UavCombDoaDspError,
};

fn default_test_config(sample_rate_hz: f32) -> UavCombDoaDspConfig {
    UavCombDoaDspConfig {
        sample_rate_hz,
        baseline_m: 0.35,
        speed_of_sound_m_s: 343.42,
        bandpass_low_hz: 120.0,
        bandpass_high_hz: 2400.0,
        target_bpf_min_hz: 150.0,
        target_bpf_max_hz: 260.0,
        harmonic_count: 4,
        comb_snr_alert_db: 10.0,
        doa_smoothing_alpha: 0.35,
    }
}

fn fill_bpf_harmonic_pair(
    ch0: &mut [f32],
    ch1: &mut [f32],
    fs_hz: f32,
    bpf_hz: f32,
    harmonics: usize,
    delay_samples: f32,
) {
    let mut i = 0_usize;
    while i < ch0.len() && i < ch1.len() {
        let t0 = (i as f32) / fs_hz;
        let t1 = ((i as f32) - delay_samples) / fs_hz;
        let mut s0 = 0.0_f32;
        let mut s1 = 0.0_f32;
        let mut k = 1_usize;
        while k <= harmonics {
            let amp = 0.5 / (k as f32);
            let freq = bpf_hz * (k as f32);
            s0 += amp * (2.0 * PI * freq * t0).sin();
            s1 += amp * (2.0 * PI * freq * t1).sin();
            k += 1;
        }
        ch0[i] = s0;
        ch1[i] = s1;
        i += 1;
    }
}

fn next_lcg_unit(state: &mut u64) -> f32 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    let bits = ((*state >> 32) as u32) as f32;
    (bits / (u32::MAX as f32)) * 2.0 - 1.0
}

#[test]
fn zero_alloc_rt_uav_comb_doa_block() {
    let cfg = default_test_config(16_000.0);
    let proc_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };
    let mut ch0 = [0.0_f32; UAV_RT_FFT_SIZE];
    let mut ch1 = [0.0_f32; UAV_RT_FFT_SIZE];
    fill_bpf_harmonic_pair(&mut ch0, &mut ch1, 16_000.0, 200.0, 4, 2.0);

    let mut ok_count = 0_usize;
    assert_no_alloc(|| {
        let mut iter = 0_usize;
        while iter < 1000 {
            if processor.process_array_block(&ch0, &ch1).is_ok() {
                ok_count += 1;
            }
            iter += 1;
        }
    });
    assert_eq!(ok_count, 1000);
}

#[test]
fn bpf_harmonic_comb_detection_accuracy() {
    let fs_hz = 16_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let proc_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };
    let mut ch0 = [0.0_f32; UAV_RT_FFT_SIZE * 4];
    let mut ch1 = [0.0_f32; UAV_RT_FFT_SIZE * 4];
    fill_bpf_harmonic_pair(&mut ch0, &mut ch1, fs_hz, 200.0, 4, 0.0);

    let tel_res = processor.process_array_block(&ch0, &ch1);
    assert!(tel_res.is_ok(), "处理合成谐波信号失败");
    let Ok(tel) = tel_res else {
        return;
    };
    let freq_err = (tel.detected_bpf_hz - 200.0).abs();
    assert!(freq_err <= 5.0, "基频误差超限: {freq_err}");
    assert!(
        tel.comb_snr_db >= 10.0,
        "梳状信噪比不足: {}",
        tel.comb_snr_db
    );
    assert!(
        tel.matched_harmonics >= 2,
        "匹配谐波数不足: {}",
        tel.matched_harmonics
    );
    assert!(tel.uav_alert_active, "未触发无人机入侵告警");
}

#[test]
fn doa_gcc_phat_azimuth_accuracy() {
    let fs_hz = 48_000.0_f32;
    let baseline_m = 0.35_f32;
    let c = 343.42_f32;
    let target_deg = 24.0_f32;
    let true_tdoa_s = (baseline_m * target_deg.to_radians().sin()) / c;
    let true_delay_samples = true_tdoa_s * fs_hz;

    let mut cfg = default_test_config(fs_hz);
    cfg.baseline_m = baseline_m;
    cfg.speed_of_sound_m_s = c;
    cfg.doa_smoothing_alpha = 0.5;
    let proc_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let total = UAV_RT_FFT_SIZE * 12;
    let mut ch0 = vec![0.0_f32; total];
    let mut ch1 = vec![0.0_f32; total];
    fill_bpf_harmonic_pair(&mut ch0, &mut ch1, fs_hz, 400.0, 4, true_delay_samples);

    let tel_res = processor.process_array_block(&ch0, &ch1);
    assert!(tel_res.is_ok(), "处理方位角测试信号失败");
    let Ok(tel) = tel_res else {
        return;
    };
    let az_err = (tel.estimated_azimuth_deg - target_deg).abs();
    assert!(
        az_err <= 3.0,
        "方位角估计误差超限: 估计 {}°，目标 {}°",
        tel.estimated_azimuth_deg,
        target_deg
    );
}

#[test]
fn uncorrelated_noise_suppresses_alert() {
    let fs_hz = 16_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let proc_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let mut state0 = 0x1234_5678_9abc_def0_u64;
    let mut state1 = 0x0fed_cba9_8765_4321_u64;
    let mut ch0 = [0.0_f32; UAV_RT_FFT_SIZE * 8];
    let mut ch1 = [0.0_f32; UAV_RT_FFT_SIZE * 8];
    let mut i = 0_usize;
    while i < ch0.len() {
        ch0[i] = 0.25 * next_lcg_unit(&mut state0);
        ch1[i] = 0.25 * next_lcg_unit(&mut state1);
        i += 1;
    }

    let tel_res = processor.process_array_block(&ch0, &ch1);
    assert!(tel_res.is_ok(), "处理白噪声失败");
    let Ok(tel) = tel_res else {
        return;
    };
    assert!(
        !tel.uav_alert_active,
        "独立白噪声不应触发无人机告警: snr={}",
        tel.comb_snr_db
    );
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let fs_hz = 16_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let proc_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let mut ch0 = [0.0_f32; UAV_RT_FFT_SIZE];
    let mut ch1 = [0.0_f32; UAV_RT_FFT_SIZE];
    ch0[0] = f32::NAN;
    ch0[1] = f32::INFINITY;
    ch0[2] = f32::NEG_INFINITY;
    ch0[3] = UAV_RT_DENORMAL_FLOOR * 0.1;
    ch1[4] = f32::NAN;
    ch1[5] = -UAV_RT_DENORMAL_FLOOR * 0.25;

    let tel_res = processor.process_array_block(&ch0, &ch1);
    assert!(tel_res.is_ok(), "净化处理失败");
    let Ok(tel) = tel_res else {
        return;
    };
    assert_eq!(tel.sanitized_sample_count, 6);
    assert!(tel.detected_bpf_hz.is_finite());
    assert!(tel.comb_snr_db.is_finite());
    assert!(tel.estimated_azimuth_deg.is_finite());
    assert!(tel.estimated_tdoa_samples.is_finite());
}

#[test]
fn rt_vs_offline_consistency() {
    let fs_hz = 16_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let rt_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(rt_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut rt_proc) = rt_res else {
        return;
    };
    let offline_res = UavCombBpfDoaRtProcessor::new(cfg);
    assert!(offline_res.is_ok(), "初始化离线处理器失败");
    let Ok(mut offline_proc) = offline_res else {
        return;
    };

    let total = UAV_RT_FFT_SIZE * 6;
    let mut ch0 = vec![0.0_f32; total];
    let mut ch1 = vec![0.0_f32; total];
    fill_bpf_harmonic_pair(&mut ch0, &mut ch1, fs_hz, 205.0, 4, 1.5);

    let offline_tel_res = offline_proc.process_array_block(&ch0, &ch1);
    assert!(offline_tel_res.is_ok(), "离线整块处理失败");
    let Ok(offline_tel) = offline_tel_res else {
        return;
    };

    let chunk = 64_usize;
    let mut last_rt = None;
    let mut offset = 0_usize;
    while offset < total {
        let end = (offset + chunk).min(total);
        let step_res = rt_proc.process_array_block(&ch0[offset..end], &ch1[offset..end]);
        assert!(step_res.is_ok(), "实时分块处理失败");
        if let Ok(t) = step_res {
            last_rt = Some(t);
        }
        offset = end;
    }

    assert!(last_rt.is_some(), "未产生实时遥测");
    let Some(rt_tel) = last_rt else {
        return;
    };
    assert!((rt_tel.detected_bpf_hz - offline_tel.detected_bpf_hz).abs() <= 1.0e-6);
    assert!((rt_tel.comb_snr_db - offline_tel.comb_snr_db).abs() <= 1.0e-6);
    assert!((rt_tel.estimated_tdoa_samples - offline_tel.estimated_tdoa_samples).abs() <= 1.0e-6);
    assert!((rt_tel.estimated_azimuth_deg - offline_tel.estimated_azimuth_deg).abs() <= 1.0e-6);
    assert_eq!(rt_tel.matched_harmonics, offline_tel.matched_harmonics);
    assert_eq!(rt_tel.uav_alert_active, offline_tel.uav_alert_active);
    assert_eq!(rt_tel.processed_samples, offline_tel.processed_samples);
}

#[test]
fn invalid_config_and_buffer_errors() {
    let mut bad_sr = default_test_config(4_000.0);
    assert_eq!(
        UavCombBpfDoaRtProcessor::new(bad_sr).err(),
        Some(UavCombDoaDspError::InvalidSampleRate)
    );
    bad_sr = default_test_config(16_000.0);
    bad_sr.baseline_m = 0.0;
    assert_eq!(
        UavCombBpfDoaRtProcessor::new(bad_sr).err(),
        Some(UavCombDoaDspError::InvalidArrayOrBandpassConfig)
    );
    let mut bad_comb = default_test_config(16_000.0);
    bad_comb.harmonic_count = 0;
    assert_eq!(
        UavCombBpfDoaRtProcessor::new(bad_comb).err(),
        Some(UavCombDoaDspError::InvalidCombFilterConfig)
    );
    let proc_res = UavCombBpfDoaRtProcessor::new(default_test_config(16_000.0));
    assert!(proc_res.is_ok(), "初始化处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };
    assert_eq!(
        processor.process_array_block(&[0.0; 4], &[0.0; 3]).err(),
        Some(UavCombDoaDspError::InvalidDualChannelBuffer)
    );
    assert_eq!(
        processor.process_array_block(&[], &[]).err(),
        Some(UavCombDoaDspError::InvalidDualChannelBuffer)
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("uav_comb_bpf_doa_rt_dsp");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok(), "无法读取模块目录");
    let Ok(entries) = entries_res else {
        return;
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_ui = ["unimple", "mented!("].concat();
    let kw_rgba = ["Draw2dColor::", "Rgba"].concat();
    let kw_gen = ["g", "en"].concat();

    let mut file_count = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok(), "无法读取源码文件");
        let Ok(content) = content_res else {
            return;
        };
        assert!(
            !content.contains(&slash_slash),
            "发现单行注释: {}",
            path.display()
        );
        assert!(
            !content.contains(&slash_star) && !content.contains(&star_slash),
            "发现块注释: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_u),
            "发现禁用关键字: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_e),
            "发现外部链接关键字: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_hm) && !content.contains(&kw_hs),
            "发现禁用集合类型: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_uw),
            "发现禁用解包调用: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_ex),
            "发现禁用断言调用: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_pn),
            "发现禁用中止宏: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_td),
            "发现禁用待办宏: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_ui),
            "发现禁用未实现宏: {}",
            path.display()
        );
        assert!(
            !content.contains(&kw_rgba),
            "发现禁用颜色变体: {}",
            path.display()
        );
        for token in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            assert!(token != kw_gen, "发现禁用保留字: {}", path.display());
        }
    }
    assert_eq!(file_count, 6);
}
