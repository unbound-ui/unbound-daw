use super::{
    CancellationProtectionConfig, CancellationProtectionMode, CombFlangerConfig, CombFlangerError,
    CombFlangerThroughZeroDsp, FlangerLfoWaveform, WetPolarityMode,
};

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let mut i = 0_usize;
    while i < buf.len() {
        let turns = freq_hz * (i as f32) / sample_rate_hz;
        buf[i] = amp * super::sin_turns(turns);
        i += 1;
    }
}

fn windowed_min_max_rms(samples: &[f32], start: usize, win: usize) -> (f32, f32) {
    let mut min_rms = f32::MAX;
    let mut max_rms = 0.0_f32;
    let mut pos = start;
    while pos + win <= samples.len() {
        let mut energy = 0.0_f32;
        let mut k = 0_usize;
        while k < win {
            let v = samples[pos + k];
            energy += v * v;
            k += 1;
        }
        let rms = super::sqrt_approx(energy / (win as f32));
        if rms < min_rms {
            min_rms = rms;
        }
        if rms > max_rms {
            max_rms = rms;
        }
        pos += win;
    }
    (min_rms, max_rms)
}

fn slice_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut energy = 0.0_f32;
    let mut i = 0_usize;
    while i < samples.len() {
        energy += samples[i] * samples[i];
        i += 1;
    }
    super::sqrt_approx(energy / (samples.len() as f32))
}

#[test]
fn rejects_invalid_configurations_with_zh_messages() {
    let mut bad_sr = CombFlangerConfig::default();
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_sr).err(),
        Some(CombFlangerError::InvalidSampleRate)
    );
    assert!(
        CombFlangerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_delay = CombFlangerConfig::default();
    bad_delay.center_delay_ms = 1.0;
    bad_delay.depth_ms = 1.2;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_delay).err(),
        Some(CombFlangerError::InvalidDelayRange)
    );
    assert!(
        CombFlangerError::InvalidDelayRange
            .message_zh()
            .contains("中心延迟")
    );

    let mut huge_delay = CombFlangerConfig::default();
    huge_delay.sample_rate_hz = 192_000.0;
    huge_delay.center_delay_ms = 10.0;
    huge_delay.depth_ms = 4.0;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(huge_delay).err(),
        Some(CombFlangerError::DelayExceedsBuffer)
    );

    let mut bad_lfo = CombFlangerConfig::default();
    bad_lfo.stereo_phase_offset_deg = 210.0;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_lfo).err(),
        Some(CombFlangerError::InvalidLfoConfig)
    );

    let mut bad_fb = CombFlangerConfig::default();
    bad_fb.feedback = -0.99;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_fb).err(),
        Some(CombFlangerError::InvalidFeedbackConfig)
    );

    let mut bad_mix = CombFlangerConfig::default();
    bad_mix.dry_wet_mix = 1.5;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_mix).err(),
        Some(CombFlangerError::InvalidMixOrGain)
    );

    let mut bad_guard = CombFlangerConfig::default();
    bad_guard.protection.min_null_floor_linear = 0.95;
    assert_eq!(
        CombFlangerThroughZeroDsp::new(bad_guard).err(),
        Some(CombFlangerError::InvalidProtectionConfig)
    );

    assert_eq!(FlangerLfoWaveform::Sine.label_zh(), "正弦波");
    assert_eq!(WetPolarityMode::Inverted.label_zh(), "反相湿声");
    assert_eq!(
        CancellationProtectionMode::MonoCompatibilityGuard.label_zh(),
        "单声道兼容反相保护"
    );
}

#[test]
fn rejects_invalid_or_mismatched_buffers() {
    let res = CombFlangerThroughZeroDsp::new(CombFlangerConfig::default());
    assert!(res.is_ok(), "默认配置初始化失败");
    let Ok(mut dsp) = res else {
        return;
    };

    let empty: [f32; 0] = [];
    let mut empty_out_l: [f32; 0] = [];
    let mut empty_out_r: [f32; 0] = [];
    assert_eq!(
        dsp.process_stereo_block(&empty, &empty, &mut empty_out_l, &mut empty_out_r)
            .err(),
        Some(CombFlangerError::BufferLengthMismatch)
    );

    let in_l = [0.0_f32; 64];
    let in_r = [0.0_f32; 32];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    assert_eq!(
        dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .err(),
        Some(CombFlangerError::BufferLengthMismatch)
    );
    assert!(
        CombFlangerError::BufferLengthMismatch
            .message_zh()
            .contains("长度不一致")
    );
}

#[test]
fn through_zero_inverted_produces_deep_cancellation_when_guard_off() {
    let sr = 16_000.0_f32;
    let cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.0,
        depth_ms: 1.5,
        lfo_rate_hz: 2.0,
        lfo_waveform: FlangerLfoWaveform::Sine,
        stereo_phase_offset_deg: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        feedback_damping_hz: 6_000.0,
        wet_polarity: WetPolarityMode::Inverted,
        dry_wet_mix: 0.5,
        output_gain: 1.0,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::Off,
            guard_window_ms: 0.35,
            min_null_floor_linear: 0.3,
            min_mono_correlation: -0.2,
        },
    };
    let res = CombFlangerThroughZeroDsp::new(cfg);
    assert!(res.is_ok(), "关闭保护的过零点配置初始化失败");
    let Ok(mut dsp) = res else {
        return;
    };

    let mut input = [0.0_f32; 8_000];
    fill_sine(&mut input, 440.0, sr, 0.6);
    let mut out_l = [0.0_f32; 8_000];
    let mut out_r = [0.0_f32; 8_000];

    let tel_res = dsp.process_stereo_block(&input, &input, &mut out_l, &mut out_r);
    assert!(tel_res.is_ok(), "过零点反相处理失败");
    let Ok(tel) = tel_res else {
        return;
    };

    assert!(tel.zero_crossing_count_l >= 1, "未检测到过零点穿越");
    assert!(!tel.cancellation_guard_active, "关闭保护时不应激活保护");
    let (min_rms, max_rms) = windowed_min_max_rms(&out_l, 256, 64);
    assert!(
        max_rms > 0.15 && min_rms < max_rms * 0.15,
        "过零点反相陷波深度不足: min_rms={min_rms}, max_rms={max_rms}"
    );
}

#[test]
fn null_floor_guard_prevents_through_zero_total_dropout() {
    let sr = 16_000.0_f32;
    let mut off_cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.0,
        depth_ms: 1.5,
        lfo_rate_hz: 2.0,
        lfo_waveform: FlangerLfoWaveform::Triangle,
        stereo_phase_offset_deg: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        feedback_damping_hz: 6_000.0,
        wet_polarity: WetPolarityMode::Inverted,
        dry_wet_mix: 0.5,
        output_gain: 1.0,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::Off,
            guard_window_ms: 0.45,
            min_null_floor_linear: 0.45,
            min_mono_correlation: -0.2,
        },
    };
    let mut guarded_cfg = off_cfg;
    guarded_cfg.protection.mode = CancellationProtectionMode::NullFloorGuard;
    off_cfg.protection.mode = CancellationProtectionMode::Off;

    let off_res = CombFlangerThroughZeroDsp::new(off_cfg);
    let guarded_res = CombFlangerThroughZeroDsp::new(guarded_cfg);
    assert!(
        off_res.is_ok() && guarded_res.is_ok(),
        "初始化对比处理器失败"
    );
    let (Ok(mut off_dsp), Ok(mut guarded_dsp)) = (off_res, guarded_res) else {
        return;
    };

    let mut input = [0.0_f32; 8_000];
    fill_sine(&mut input, 440.0, sr, 0.6);
    let mut off_l = [0.0_f32; 8_000];
    let mut off_r = [0.0_f32; 8_000];
    let mut grd_l = [0.0_f32; 8_000];
    let mut grd_r = [0.0_f32; 8_000];

    let off_tel_res = off_dsp.process_stereo_block(&input, &input, &mut off_l, &mut off_r);
    let grd_tel_res = guarded_dsp.process_stereo_block(&input, &input, &mut grd_l, &mut grd_r);
    assert!(off_tel_res.is_ok() && grd_tel_res.is_ok(), "对比块处理失败");
    let (Ok(_off_tel), Ok(grd_tel)) = (off_tel_res, grd_tel_res) else {
        return;
    };

    assert!(grd_tel.cancellation_guard_active, "过零点保护未激活");
    assert!(
        grd_tel.cancellation_guard_depth > 0.25,
        "过零点保护深度过低: {}",
        grd_tel.cancellation_guard_depth
    );
    assert!(grd_tel.diagnostic_status_zh().contains("反相抵消保护"));

    let (off_min, _) = windowed_min_max_rms(&off_l, 256, 64);
    let (grd_min, _) = windowed_min_max_rms(&grd_l, 256, 64);
    assert!(
        grd_min > off_min * 2.0 && grd_min > 0.05,
        "过零点底限保护未有效托底: off_min={off_min}, grd_min={grd_min}"
    );
}

#[test]
fn mono_compatibility_guard_preserves_mono_sum_under_anti_phase_stereo() {
    let sr = 16_000.0_f32;
    let base_cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.0,
        depth_ms: 1.5,
        lfo_rate_hz: 1.5,
        lfo_waveform: FlangerLfoWaveform::Sine,
        stereo_phase_offset_deg: 180.0,
        feedback: -0.45,
        cross_feedback: 0.0,
        feedback_damping_hz: 6_000.0,
        wet_polarity: WetPolarityMode::Inverted,
        dry_wet_mix: 0.5,
        output_gain: 1.0,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::Off,
            guard_window_ms: 0.5,
            min_null_floor_linear: 0.5,
            min_mono_correlation: 0.1,
        },
    };
    let mut mono_cfg = base_cfg;
    mono_cfg.protection.mode = CancellationProtectionMode::MonoCompatibilityGuard;

    let off_res = CombFlangerThroughZeroDsp::new(base_cfg);
    let mono_res = CombFlangerThroughZeroDsp::new(mono_cfg);
    assert!(
        off_res.is_ok() && mono_res.is_ok(),
        "单声道兼容测试初始化失败"
    );
    let (Ok(mut off_dsp), Ok(mut mono_dsp)) = (off_res, mono_res) else {
        return;
    };

    let mut in_l = [0.0_f32; 6_000];
    let mut in_r = [0.0_f32; 6_000];
    fill_sine(&mut in_l, 330.0, sr, 0.5);
    fill_sine(&mut in_r, 330.0, sr, 0.5);

    let mut off_l = [0.0_f32; 6_000];
    let mut off_r = [0.0_f32; 6_000];
    let mut mono_l = [0.0_f32; 6_000];
    let mut mono_r = [0.0_f32; 6_000];

    let off_tel_res = off_dsp.process_stereo_block(&in_l, &in_r, &mut off_l, &mut off_r);
    let mono_tel_res = mono_dsp.process_stereo_block(&in_l, &in_r, &mut mono_l, &mut mono_r);
    assert!(
        off_tel_res.is_ok() && mono_tel_res.is_ok(),
        "单声道兼容处理失败"
    );
    let Ok(mono_tel) = mono_tel_res else {
        return;
    };

    let mut off_sum = [0.0_f32; 6_000];
    let mut mono_sum = [0.0_f32; 6_000];
    let mut i = 0_usize;
    while i < 6_000 {
        off_sum[i] = 0.5 * (off_l[i] + off_r[i]);
        mono_sum[i] = 0.5 * (mono_l[i] + mono_r[i]);
        i += 1;
    }

    let off_mono_rms = slice_rms(&off_sum[512..]);
    let guarded_mono_rms = slice_rms(&mono_sum[512..]);
    assert!(
        mono_tel.stereo_correlation.is_finite()
            && mono_tel.stereo_correlation >= -1.0
            && mono_tel.stereo_correlation <= 1.0,
        "立体声相关度超出合法范围"
    );
    assert!(mono_tel.cancellation_guard_active, "单声道兼容保护未激活");
    assert!(
        guarded_mono_rms > off_mono_rms,
        "单声道兼容保护未提升单声道合并能量: guarded={guarded_mono_rms}, off={off_mono_rms}"
    );
}

#[test]
fn positive_vs_negative_feedback_creates_distinct_comb_spectra() {
    let sr = 16_000.0_f32;
    let mut pos_cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.0,
        depth_ms: 0.0,
        lfo_rate_hz: 0.0,
        lfo_waveform: FlangerLfoWaveform::Sine,
        stereo_phase_offset_deg: 0.0,
        feedback: 0.78,
        cross_feedback: 0.0,
        feedback_damping_hz: 7_000.0,
        wet_polarity: WetPolarityMode::Normal,
        dry_wet_mix: 1.0,
        output_gain: 1.0,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::Off,
            ..CancellationProtectionConfig::default()
        },
    };
    let mut neg_cfg = pos_cfg;
    neg_cfg.feedback = -0.78;
    pos_cfg.feedback = 0.78;

    let pos_res = CombFlangerThroughZeroDsp::new(pos_cfg);
    let neg_res = CombFlangerThroughZeroDsp::new(neg_cfg);
    assert!(
        pos_res.is_ok() && neg_res.is_ok(),
        "正负反馈处理器初始化失败"
    );
    let (Ok(mut pos_dsp), Ok(mut neg_dsp)) = (pos_res, neg_res) else {
        return;
    };

    let mut input = [0.0_f32; 2_048];
    fill_sine(&mut input, 500.0, sr, 0.35);

    let mut pos_l = [0.0_f32; 2_048];
    let mut pos_r = [0.0_f32; 2_048];
    let mut neg_l = [0.0_f32; 2_048];
    let mut neg_r = [0.0_f32; 2_048];

    assert!(
        pos_dsp
            .process_stereo_block(&input, &input, &mut pos_l, &mut pos_r)
            .is_ok()
    );
    assert!(
        neg_dsp
            .process_stereo_block(&input, &input, &mut neg_l, &mut neg_r)
            .is_ok()
    );

    let pos_rms = slice_rms(&pos_l[512..]);
    let neg_rms = slice_rms(&neg_l[512..]);
    assert!(
        pos_rms > neg_rms * 2.0,
        "2 毫秒延迟下 500 赫兹正反馈应形成共振峰、负反馈应形成陷波: pos={pos_rms}, neg={neg_rms}"
    );
}

#[test]
fn extreme_bipolar_and_cross_feedback_stays_bounded_and_finite() {
    let sr = 16_000.0_f32;
    let configs = [
        (0.95_f32, -0.95_f32),
        (-0.95_f32, 0.95_f32),
        (0.95_f32, 0.95_f32),
        (-0.95_f32, -0.95_f32),
    ];

    let mut idx = 0_usize;
    while idx < configs.len() {
        let (fb, cross) = configs[idx];
        let cfg = CombFlangerConfig {
            sample_rate_hz: sr,
            center_delay_ms: 2.5,
            depth_ms: 1.8,
            lfo_rate_hz: 1.2,
            lfo_waveform: FlangerLfoWaveform::LogSine,
            stereo_phase_offset_deg: 90.0,
            feedback: fb,
            cross_feedback: cross,
            feedback_damping_hz: 6_500.0,
            wet_polarity: WetPolarityMode::Inverted,
            dry_wet_mix: 0.65,
            output_gain: 1.0,
            protection: CancellationProtectionConfig::default(),
        };
        let res = CombFlangerThroughZeroDsp::new(cfg);
        assert!(res.is_ok(), "极限正负交叉反馈配置初始化失败");
        let Ok(mut dsp) = res else {
            return;
        };

        let mut pulse = [0.0_f32; 4_096];
        pulse[0] = 0.95;
        pulse[1] = -0.9;
        let mut out_l = [0.0_f32; 4_096];
        let mut out_r = [0.0_f32; 4_096];
        let tel_res = dsp.process_stereo_block(&pulse, &pulse, &mut out_l, &mut out_r);
        assert!(tel_res.is_ok(), "极限反馈处理失败");

        let mut s = 0_usize;
        while s < 4_096 {
            assert!(
                out_l[s].is_finite() && out_r[s].is_finite(),
                "极限反馈输出出现非有限值"
            );
            assert!(
                out_l[s].abs() <= 4.0 && out_r[s].abs() <= 4.0,
                "极限反馈输出超出安全上限"
            );
            s += 1;
        }
        idx += 1;
    }
}

#[test]
fn stereo_phase_offset_decorrelates_channels_and_zero_offset_is_identical() {
    let sr = 16_000.0_f32;
    let mut input = [0.0_f32; 2_048];
    fill_sine(&mut input, 300.0, sr, 0.5);

    let mut cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.2,
        depth_ms: 1.5,
        lfo_rate_hz: 1.5,
        lfo_waveform: FlangerLfoWaveform::Sine,
        stereo_phase_offset_deg: 0.0,
        feedback: 0.35,
        cross_feedback: 0.0,
        feedback_damping_hz: 6_000.0,
        wet_polarity: WetPolarityMode::Normal,
        dry_wet_mix: 0.5,
        output_gain: 1.0,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::Off,
            ..CancellationProtectionConfig::default()
        },
    };

    let zero_res = CombFlangerThroughZeroDsp::new(cfg);
    assert!(zero_res.is_ok(), "零相位偏移初始化失败");
    let Ok(mut zero_dsp) = zero_res else {
        return;
    };
    let mut z_l = [0.0_f32; 2_048];
    let mut z_r = [0.0_f32; 2_048];
    assert!(
        zero_dsp
            .process_stereo_block(&input, &input, &mut z_l, &mut z_r)
            .is_ok()
    );

    let mut i = 0_usize;
    while i < 2_048 {
        assert_eq!(z_l[i], z_r[i], "零相位偏移时左右声道输出应完全一致");
        i += 1;
    }

    cfg.stereo_phase_offset_deg = 90.0;
    let wide_res = CombFlangerThroughZeroDsp::new(cfg);
    assert!(wide_res.is_ok(), "九十度相位偏移初始化失败");
    let Ok(mut wide_dsp) = wide_res else {
        return;
    };
    let mut w_l = [0.0_f32; 2_048];
    let mut w_r = [0.0_f32; 2_048];
    assert!(
        wide_dsp
            .process_stereo_block(&input, &input, &mut w_l, &mut w_r)
            .is_ok()
    );

    let mut max_diff = 0.0_f32;
    let mut j = 128_usize;
    while j < 2_048 {
        let d = (w_l[j] - w_r[j]).abs();
        if d > max_diff {
            max_diff = d;
        }
        j += 1;
    }
    assert!(
        max_diff > 0.05,
        "九十度相位偏移未产生立体声差异: max_diff={max_diff}"
    );
}

#[test]
fn chunked_realtime_matches_offline_deterministically_and_reset_reproduces() {
    let sr = 16_000.0_f32;
    let cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.5,
        depth_ms: 1.7,
        lfo_rate_hz: 0.9,
        lfo_waveform: FlangerLfoWaveform::LogSine,
        stereo_phase_offset_deg: 60.0,
        feedback: -0.5,
        cross_feedback: 0.25,
        feedback_damping_hz: 5_500.0,
        wet_polarity: WetPolarityMode::Inverted,
        dry_wet_mix: 0.5,
        output_gain: 0.95,
        protection: CancellationProtectionConfig {
            mode: CancellationProtectionMode::MonoCompatibilityGuard,
            guard_window_ms: 0.4,
            min_null_floor_linear: 0.3,
            min_mono_correlation: -0.1,
        },
    };

    let off_res = CombFlangerThroughZeroDsp::new(cfg);
    let rt_res = CombFlangerThroughZeroDsp::new(cfg);
    assert!(
        off_res.is_ok() && rt_res.is_ok(),
        "确定性一致性测试初始化失败"
    );
    let (Ok(mut off_dsp), Ok(mut rt_dsp)) = (off_res, rt_res) else {
        return;
    };

    let mut in_l = [0.0_f32; 2_048];
    let mut in_r = [0.0_f32; 2_048];
    fill_sine(&mut in_l, 261.63, sr, 0.45);
    fill_sine(&mut in_r, 329.63, sr, 0.45);

    let mut off_l = [0.0_f32; 2_048];
    let mut off_r = [0.0_f32; 2_048];
    assert!(
        off_dsp
            .process_stereo_block(&in_l, &in_r, &mut off_l, &mut off_r)
            .is_ok()
    );

    let mut rt_l = [0.0_f32; 2_048];
    let mut rt_r = [0.0_f32; 2_048];
    let mut pos = 0_usize;
    while pos < 2_048 {
        let end = pos + 64;
        assert!(
            rt_dsp
                .process_stereo_block(
                    &in_l[pos..end],
                    &in_r[pos..end],
                    &mut rt_l[pos..end],
                    &mut rt_r[pos..end]
                )
                .is_ok(),
            "实时分块处理失败"
        );
        pos = end;
    }

    let mut i = 0_usize;
    while i < 2_048 {
        assert!((off_l[i] - rt_l[i]).abs() <= 1.0e-6, "左声道分块结果不一致");
        assert!((off_r[i] - rt_r[i]).abs() <= 1.0e-6, "右声道分块结果不一致");
        i += 1;
    }

    off_dsp.reset();
    let mut replay_l = [0.0_f32; 2_048];
    let mut replay_r = [0.0_f32; 2_048];
    assert!(
        off_dsp
            .process_stereo_block(&in_l, &in_r, &mut replay_l, &mut replay_r)
            .is_ok(),
        "复位重放处理失败"
    );
    let mut j = 0_usize;
    while j < 2_048 {
        assert_eq!(off_l[j], replay_l[j], "复位后左声道重放未逐样本一致");
        assert_eq!(off_r[j], replay_r[j], "复位后右声道重放未逐样本一致");
        j += 1;
    }
}

#[test]
fn sanitizes_nan_inf_subnormal_and_flushes_silence_cleanly() {
    let sr = 16_000.0_f32;
    let cfg = CombFlangerConfig {
        sample_rate_hz: sr,
        center_delay_ms: 2.0,
        depth_ms: 1.2,
        lfo_rate_hz: 0.75,
        lfo_waveform: FlangerLfoWaveform::Sine,
        stereo_phase_offset_deg: 90.0,
        feedback: 0.5,
        cross_feedback: -0.2,
        feedback_damping_hz: 5_000.0,
        wet_polarity: WetPolarityMode::Inverted,
        dry_wet_mix: 0.5,
        output_gain: 1.0,
        protection: CancellationProtectionConfig::default(),
    };
    let res = CombFlangerThroughZeroDsp::new(cfg);
    assert!(res.is_ok(), "异常处理测试初始化失败");
    let Ok(mut dsp) = res else {
        return;
    };

    let mut bad_l = [0.0_f32; 256];
    let mut bad_r = [0.0_f32; 256];
    bad_l[0] = f32::NAN;
    bad_l[1] = f32::INFINITY;
    bad_l[2] = f32::NEG_INFINITY;
    bad_l[3] = 1.0e-30_f32;
    bad_r[0] = f32::NEG_INFINITY;
    bad_r[1] = f32::NAN;
    bad_r[2] = -1.0e-30_f32;

    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    let tel_res = dsp.process_stereo_block(&bad_l, &bad_r, &mut out_l, &mut out_r);
    assert!(tel_res.is_ok(), "异常样本净化失败");
    let Ok(tel) = tel_res else {
        return;
    };
    assert!(
        tel.sanitized_samples >= 7,
        "异常样本计数不足: {}",
        tel.sanitized_samples
    );
    assert!(tel.diagnostic_status_zh().contains("已净化"));

    let mut k = 0_usize;
    while k < 256 {
        assert!(
            out_l[k].is_finite() && out_r[k].is_finite(),
            "净化后输出含非有限值"
        );
        assert!(
            out_l[k] == 0.0 || out_l[k].abs() >= 1.0e-20,
            "左声道存在次正规数残留"
        );
        assert!(
            out_r[k] == 0.0 || out_r[k].abs() >= 1.0e-20,
            "右声道存在次正规数残留"
        );
        k += 1;
    }

    let zeros = [0.0_f32; 256];
    let mut block = 0_usize;
    while block < 16 {
        assert!(
            dsp.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)
                .is_ok()
        );
        block += 1;
    }
    let mut m = 0_usize;
    while m < 256 {
        assert_eq!(out_l[m], 0.0, "静音尾音未清零");
        assert_eq!(out_r[m], 0.0, "静音尾音未清零");
        m += 1;
    }
}
