use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;
use std::fs;
use std::path::Path;

use super::{
    GrainChewMicroseismicRtProcessor, SILO_DENORMAL_FLOOR, SILO_SPECTRUM_BINS, SiloRtDspConfig,
    SiloRtDspError,
};

fn default_test_config(sample_rate_hz: f32) -> SiloRtDspConfig {
    SiloRtDspConfig {
        sample_rate_hz,
        chew_band_low_hz: 1_000.0,
        chew_band_high_hz: 8_000.0,
        wall_seismic_high_hz: 200.0,
        chew_threshold_factor: 4.0,
        stick_slip_accel_threshold: 0.25,
        noise_floor_ema_alpha: 0.002,
    }
}

fn fill_chew_pulses(buf: &mut [f32], fs_hz: f32, pulse_count: usize) {
    let mut i = 0_usize;
    while i < buf.len() {
        buf[i] = 0.0;
        i += 1;
    }
    let burst_len = ((fs_hz * 0.003).round() as usize).max(8);
    let stride = buf.len() / (pulse_count + 1);
    let mut p = 0_usize;
    while p < pulse_count {
        let start = (p + 1) * stride;
        let mut k = 0_usize;
        while k < burst_len && start + k < buf.len() {
            let phase = (k as f32) / (burst_len as f32);
            let win = (PI * phase).sin();
            let t = (k as f32) / fs_hz;
            buf[start + k] = 0.45 * win * (2.0 * PI * 3_500.0 * t).sin();
            k += 1;
        }
        p += 1;
    }
}

fn fill_wall_stick_slip_events(buf: &mut [f32], fs_hz: f32, event_count: usize, amp: f32) {
    let mut i = 0_usize;
    while i < buf.len() {
        buf[i] = 0.0;
        i += 1;
    }
    let burst_len = ((fs_hz * 0.025).round() as usize).max(16);
    let stride = buf.len() / (event_count + 1);
    let mut e = 0_usize;
    while e < event_count {
        let start = (e + 1) * stride;
        let mut k = 0_usize;
        while k < burst_len && start + k < buf.len() {
            let t = (k as f32) / fs_hz;
            let env = (-t * 140.0).exp();
            buf[start + k] = amp * env * (2.0 * PI * 65.0 * t).sin();
            k += 1;
        }
        e += 1;
    }
}

#[test]
fn zero_alloc_rt_dual_block() {
    let cfg = default_test_config(24_000.0);
    let proc_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let mut grain = [0.0_f32; 256];
    let mut wall = [0.0_f32; 256];
    fill_chew_pulses(&mut grain, 24_000.0, 2);
    fill_wall_stick_slip_events(&mut wall, 24_000.0, 1, 0.4);

    let mut ok_blocks = 0_usize;
    assert_no_alloc(|| {
        let mut iter = 0_usize;
        while iter < 1000 {
            if processor.process_dual_block(&grain, &wall).is_ok() {
                ok_blocks += 1;
            }
            iter += 1;
        }
    });
    assert_eq!(ok_blocks, 1000);
}

#[test]
fn chew_pulse_counting_accuracy() {
    let fs_hz = 24_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let proc_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let total_samples = (fs_hz as usize) * 2;
    let mut grain = vec![0.0_f32; total_samples];
    let wall = vec![0.0_f32; total_samples];
    fill_chew_pulses(&mut grain, fs_hz, 20);

    let tel_res = processor.process_dual_block(&grain, &wall);
    assert!(tel_res.is_ok(), "处理咀嚼脉冲失败");
    let Ok(tel) = tel_res else {
        return;
    };

    let pulse_err = (tel.chew_pulse_count_block as i32 - 20).abs();
    assert!(
        pulse_err <= 1,
        "咀嚼脉冲计数误差超限：实际 {}，期望 20",
        tel.chew_pulse_count_block
    );
    assert!(tel.chew_pulse_rate_per_min > 500.0);
    assert!(tel.chew_band_rms > 0.0);
    assert!(!tel.arching_alert_active);
}

#[test]
fn wall_stick_slip_event_detection() {
    let fs_hz = 24_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let proc_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let total_samples = (fs_hz as usize) * 2;
    let grain = vec![0.0_f32; total_samples];
    let mut quiet_wall = vec![0.0_f32; total_samples];
    fill_wall_stick_slip_events(&mut quiet_wall, fs_hz, 5, 0.05);

    let quiet_res = processor.process_dual_block(&grain, &quiet_wall);
    assert!(quiet_res.is_ok(), "处理静置仓壁信号失败");
    let Ok(quiet_tel) = quiet_res else {
        return;
    };
    assert_eq!(quiet_tel.stick_slip_event_count, 0);
    assert!(!quiet_tel.arching_alert_active);

    processor.reset();
    let mut active_wall = vec![0.0_f32; total_samples];
    fill_wall_stick_slip_events(&mut active_wall, fs_hz, 6, 0.65);

    let active_res = processor.process_dual_block(&grain, &active_wall);
    assert!(active_res.is_ok(), "处理黏滑冲击信号失败");
    let Ok(active_tel) = active_res else {
        return;
    };
    assert!(
        active_tel.stick_slip_event_count >= 5,
        "黏滑事件检出不足：{}",
        active_tel.stick_slip_event_count
    );
    assert!(active_tel.wall_peak_accel >= cfg.stick_slip_accel_threshold);
    assert!(active_tel.wall_microseismic_rms > 0.0);
    assert!(active_tel.arching_alert_active);
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let cfg = default_test_config(24_000.0);
    let proc_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(proc_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };

    let mut grain = [0.0_f32; 256];
    let mut wall = [0.0_f32; 256];
    grain[0] = f32::NAN;
    grain[1] = f32::INFINITY;
    grain[2] = f32::NEG_INFINITY;
    grain[3] = SILO_DENORMAL_FLOOR * 0.1;
    wall[4] = f32::NAN;
    wall[5] = f32::INFINITY;
    wall[6] = -SILO_DENORMAL_FLOOR * 0.25;

    let tel_res = processor.process_dual_block(&grain, &wall);
    assert!(tel_res.is_ok(), "非有限数净化处理失败");
    let Ok(tel) = tel_res else {
        return;
    };

    assert_eq!(tel.sanitized_sample_count, 7);
    assert!(tel.chew_band_rms.is_finite());
    assert!(tel.chew_noise_floor.is_finite());
    assert!(tel.chew_pulse_rate_per_min.is_finite());
    assert!(tel.wall_microseismic_rms.is_finite());
    assert!(tel.wall_peak_accel.is_finite());
    let mut bin = 0_usize;
    while bin < SILO_SPECTRUM_BINS {
        assert!(tel.spectrum_bins_db[bin].is_finite());
        bin += 1;
    }
}

#[test]
fn rt_vs_offline_consistency() {
    let fs_hz = 24_000.0_f32;
    let cfg = default_test_config(fs_hz);
    let rt_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(rt_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut rt_proc) = rt_res else {
        return;
    };
    let offline_res = GrainChewMicroseismicRtProcessor::new(cfg);
    assert!(offline_res.is_ok(), "初始化离线处理器失败");
    let Ok(mut offline_proc) = offline_res else {
        return;
    };

    let total = 4_096_usize;
    let mut grain = vec![0.0_f32; total];
    let mut wall = vec![0.0_f32; total];
    fill_chew_pulses(&mut grain, fs_hz, 8);
    fill_wall_stick_slip_events(&mut wall, fs_hz, 4, 0.55);

    let offline_tel_res = offline_proc.process_dual_block(&grain, &wall);
    assert!(offline_tel_res.is_ok(), "离线整块处理失败");
    let Ok(offline_tel) = offline_tel_res else {
        return;
    };

    let chunk = 128_usize;
    let mut rt_pulse_sum = 0_u32;
    let mut last_rt = None;
    let mut offset = 0_usize;
    while offset < total {
        let end = (offset + chunk).min(total);
        let step_res = rt_proc.process_dual_block(&grain[offset..end], &wall[offset..end]);
        assert!(step_res.is_ok(), "实时分块处理失败");
        if let Ok(tel) = step_res {
            rt_pulse_sum = rt_pulse_sum.saturating_add(tel.chew_pulse_count_block);
            last_rt = Some(tel);
        }
        offset = end;
    }

    assert!(last_rt.is_some(), "未生成实时遥测");
    let Some(rt_tel) = last_rt else {
        return;
    };

    assert!((rt_tel.chew_band_rms - offline_tel.chew_band_rms).abs() <= 1.0e-6);
    assert!((rt_tel.chew_noise_floor - offline_tel.chew_noise_floor).abs() <= 1.0e-6);
    assert!((rt_tel.chew_pulse_rate_per_min - offline_tel.chew_pulse_rate_per_min).abs() <= 1.0e-6);
    assert!((rt_tel.wall_microseismic_rms - offline_tel.wall_microseismic_rms).abs() <= 1.0e-6);
    assert!((rt_tel.wall_peak_accel - offline_tel.wall_peak_accel).abs() <= 1.0e-6);
    assert_eq!(rt_pulse_sum, offline_tel.chew_pulse_count_block);
    assert_eq!(
        rt_tel.stick_slip_event_count,
        offline_tel.stick_slip_event_count
    );
    assert_eq!(
        rt_tel.arching_alert_active,
        offline_tel.arching_alert_active
    );
    assert_eq!(
        rt_tel.sanitized_sample_count,
        offline_tel.sanitized_sample_count
    );
    assert_eq!(rt_tel.processed_samples, offline_tel.processed_samples);
    let mut bin = 0_usize;
    while bin < SILO_SPECTRUM_BINS {
        assert!((rt_tel.spectrum_bins_db[bin] - offline_tel.spectrum_bins_db[bin]).abs() <= 1.0e-6);
        bin += 1;
    }
}

#[test]
fn invalid_config_and_buffer_errors() {
    let bad_sr = default_test_config(500.0);
    assert_eq!(
        GrainChewMicroseismicRtProcessor::new(bad_sr).err(),
        Some(SiloRtDspError::InvalidSampleRate)
    );

    let mut bad_band = default_test_config(16_000.0);
    bad_band.chew_band_high_hz = 8_500.0;
    assert_eq!(
        GrainChewMicroseismicRtProcessor::new(bad_band).err(),
        Some(SiloRtDspError::InvalidBandConfig)
    );

    let mut bad_thresh = default_test_config(24_000.0);
    bad_thresh.chew_threshold_factor = 1.0;
    assert_eq!(
        GrainChewMicroseismicRtProcessor::new(bad_thresh).err(),
        Some(SiloRtDspError::InvalidThresholdConfig)
    );

    let proc_res = GrainChewMicroseismicRtProcessor::new(default_test_config(24_000.0));
    assert!(proc_res.is_ok(), "初始化实时处理器失败");
    let Ok(mut processor) = proc_res else {
        return;
    };
    assert_eq!(processor.config().sample_rate_hz, 24_000.0);
    assert_eq!(
        processor.process_dual_block(&[], &[]).err(),
        Some(SiloRtDspError::InvalidDualChannelBuffer)
    );
    assert_eq!(
        processor.process_dual_block(&[0.0; 8], &[0.0; 4]).err(),
        Some(SiloRtDspError::InvalidDualChannelBuffer)
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("grain_chew_microseismic_rt_dsp");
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
    let kw_tm = ["trans", "mute"].concat();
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
            !content.contains(&kw_tm),
            "发现禁用类型转换: {}",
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
