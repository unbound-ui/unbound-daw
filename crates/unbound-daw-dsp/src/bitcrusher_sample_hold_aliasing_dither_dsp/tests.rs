use core::f64::consts::PI;

use super::{
    BitcrusherConfig, BitcrusherDsp, BitcrusherError, DitherMode, QuantizerTopology,
    SampleHoldMode, abs_f64, sin_cos_f64, sqrt_f64,
};

fn sine_sample(freq_hz: f64, sr_hz: f64, idx: usize, amp: f64) -> f32 {
    let (s, _) = sin_cos_f64(2.0 * PI * freq_hz * (idx as f64) / sr_hz);
    (amp * s) as f32
}

fn rms_slice(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &x in buf {
        let v = f64::from(x);
        sum += v * v;
    }
    sqrt_f64(sum / (buf.len() as f64))
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let base = BitcrusherConfig::default_clean(48_000.0);
    assert!(BitcrusherDsp::new(base).is_ok());
    assert!(BitcrusherDsp::new(BitcrusherConfig::preset_vintage_12bit_sampler(48_000.0)).is_ok());
    assert!(BitcrusherDsp::new(BitcrusherConfig::preset_lofi_8bit_aliasing(48_000.0)).is_ok());
    assert!(BitcrusherDsp::new(BitcrusherConfig::preset_mastering_16bit_tpdf(48_000.0)).is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        BitcrusherDsp::new(bad_sr).err(),
        Some(BitcrusherError::InvalidSampleRate)
    );
    assert!(
        BitcrusherError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_target = base;
    bad_target.target_rate_hz = 96_000.0;
    assert_eq!(
        BitcrusherDsp::new(bad_target).err(),
        Some(BitcrusherError::InvalidTargetRate)
    );

    let mut bad_bits = base;
    bad_bits.bit_depth = 0.5;
    assert_eq!(
        BitcrusherDsp::new(bad_bits).err(),
        Some(BitcrusherError::InvalidBitDepth)
    );

    let mut bad_mix = base;
    bad_mix.mix = 1.25;
    assert_eq!(
        BitcrusherDsp::new(bad_mix).err(),
        Some(BitcrusherError::InvalidMix)
    );

    let mut bad_drive = base;
    bad_drive.drive_db = 30.0;
    assert_eq!(
        BitcrusherDsp::new(bad_drive).err(),
        Some(BitcrusherError::InvalidDrive)
    );

    let mut bad_trim = base;
    bad_trim.output_trim_db = -30.0;
    assert_eq!(
        BitcrusherDsp::new(bad_trim).err(),
        Some(BitcrusherError::InvalidOutputTrim)
    );

    let mut bad_jitter = base;
    bad_jitter.clock_jitter = 0.75;
    assert_eq!(
        BitcrusherDsp::new(bad_jitter).err(),
        Some(BitcrusherError::InvalidJitter)
    );

    let mut bad_dither = base;
    bad_dither.dither_amplitude_lsb = 3.0;
    assert_eq!(
        BitcrusherDsp::new(bad_dither).err(),
        Some(BitcrusherError::InvalidDitherLevel)
    );

    let mut bad_shape = base;
    bad_shape.noise_shaping_feedback = 0.95;
    assert_eq!(
        BitcrusherDsp::new(bad_shape).err(),
        Some(BitcrusherError::InvalidNoiseShaping)
    );

    let mut bad_pre = base;
    bad_pre.pre_cutoff_hz = 24_000.0;
    assert_eq!(
        BitcrusherDsp::new(bad_pre).err(),
        Some(BitcrusherError::InvalidPreFilterCutoff)
    );

    let mut bad_post = base;
    bad_post.post_cutoff_hz = 0.0;
    assert_eq!(
        BitcrusherDsp::new(bad_post).err(),
        Some(BitcrusherError::InvalidPostFilterCutoff)
    );

    assert!(DitherMode::Tpdf.label_zh().contains("三角"));
    assert!(
        QuantizerTopology::MuLawCompanded
            .label_zh()
            .contains("压扩")
    );
    assert!(
        SampleHoldMode::ZeroOrderHold
            .label_zh()
            .contains("采样保持")
    );
}

#[test]
fn sample_and_hold_decimation_creates_exact_staircase() {
    let mut cfg = BitcrusherConfig::default_clean(48_000.0);
    cfg.target_rate_hz = 12_000.0;
    cfg.bit_depth = 24.0;
    cfg.dither_mode = DitherMode::Off;
    cfg.dc_block_enabled = false;
    let Ok(mut dsp) = BitcrusherDsp::new(cfg) else {
        assert!(false, "有效采样保持配置不应失败");
        return;
    };

    let mut buf = [0.0_f32; 16];
    let mut i = 0_usize;
    while i < buf.len() {
        buf[i] = (i as f32) * 0.05;
        i += 1;
    }
    dsp.process_block_mono(&mut buf);

    assert!((buf[0] - buf[1]).abs() < 1.0e-5);
    assert!((buf[1] - buf[2]).abs() < 1.0e-5);
    assert!((buf[2] - buf[3]).abs() < 1.0e-5);
    assert!((buf[4] - buf[0]).abs() > 0.15);
    assert!((buf[4] - buf[5]).abs() < 1.0e-5);
    assert!((buf[8] - buf[4]).abs() > 0.15);

    let snap = dsp.telemetry();
    assert_eq!(snap.processed_frames, 16);
    assert_eq!(snap.hold_updates_l, 4);
    assert!(abs_f64(snap.effective_downsample_ratio - 4.0) < 1.0e-9);
}

#[test]
fn mid_tread_quantizer_preserves_zero_and_discrete_levels() {
    let mut cfg = BitcrusherConfig::default_clean(48_000.0);
    cfg.bit_depth = 4.0;
    cfg.quantizer = QuantizerTopology::MidTread;
    cfg.dither_mode = DitherMode::Off;
    cfg.dc_block_enabled = false;
    let Ok(mut dsp) = BitcrusherDsp::new(cfg) else {
        assert!(false, "中踏板量化配置不应失败");
        return;
    };

    let zero_out = dsp.process_sample_mono(0.0);
    assert_eq!(zero_out, 0.0);

    let step = 1.0 / 8.0;
    let q_val = dsp.process_sample_mono(0.31);
    let target_grid = 0.25_f32;
    assert!((q_val - target_grid).abs() < 1.0e-5);
    assert!(abs_f64(dsp.telemetry().quantization_step_lsb - step) < 1.0e-9);
}

#[test]
fn mid_riser_and_mulaw_quantizers_behave_distinctly() {
    let mut riser_cfg = BitcrusherConfig::default_clean(48_000.0);
    riser_cfg.bit_depth = 4.0;
    riser_cfg.quantizer = QuantizerTopology::MidRiser;
    riser_cfg.dither_mode = DitherMode::Off;
    riser_cfg.dc_block_enabled = false;
    let Ok(mut riser) = BitcrusherDsp::new(riser_cfg) else {
        assert!(false, "中升板量化配置不应失败");
        return;
    };
    let riser_zero = riser.process_sample_mono(0.0);
    assert!((riser_zero - 0.0625).abs() < 1.0e-5);

    let mut linear_cfg = BitcrusherConfig::default_clean(48_000.0);
    linear_cfg.bit_depth = 6.0;
    linear_cfg.quantizer = QuantizerTopology::MidTread;
    linear_cfg.dither_mode = DitherMode::Off;
    linear_cfg.dc_block_enabled = false;

    let mut mulaw_cfg = linear_cfg;
    mulaw_cfg.quantizer = QuantizerTopology::MuLawCompanded;

    let Ok(mut lin_dsp) = BitcrusherDsp::new(linear_cfg) else {
        assert!(false, "线性量化配置不应失败");
        return;
    };
    let Ok(mut mu_dsp) = BitcrusherDsp::new(mulaw_cfg) else {
        assert!(false, "压扩量化配置不应失败");
        return;
    };

    let quiet = 0.012_f32;
    let lin_out = lin_dsp.process_sample_mono(quiet);
    let mu_out = mu_dsp.process_sample_mono(quiet);
    let lin_err = abs_f64(f64::from(lin_out - quiet));
    let mu_err = abs_f64(f64::from(mu_out - quiet));
    assert!(mu_err < lin_err);
}

#[test]
fn tpdf_dither_zero_mean_and_preserves_sub_lsb_signal() {
    let mut cfg = BitcrusherConfig::default_clean(48_000.0);
    cfg.bit_depth = 8.0;
    cfg.quantizer = QuantizerTopology::MidTread;
    cfg.dither_mode = DitherMode::Tpdf;
    cfg.dither_amplitude_lsb = 1.0;
    cfg.dc_block_enabled = false;

    let Ok(mut dithered) = BitcrusherDsp::new(cfg) else {
        assert!(false, "TPDF 抖动配置不应失败");
        return;
    };

    let mut undithered_cfg = cfg;
    undithered_cfg.dither_mode = DitherMode::Off;
    let Ok(mut undithered) = BitcrusherDsp::new(undithered_cfg) else {
        assert!(false, "无抖动配置不应失败");
        return;
    };

    let mut silent_sum = 0.0_f64;
    let mut i = 0_usize;
    while i < 4096 {
        silent_sum += f64::from(dithered.process_sample_mono(0.0));
        i += 1;
    }
    let mean = abs_f64(silent_sum / 4096.0);
    assert!(mean < 0.002);

    dithered.reset();
    let sub_lsb_amp = 0.0025_f64;
    let mut corr_dither = 0.0_f64;
    let mut corr_off = 0.0_f64;
    let mut k = 0_usize;
    while k < 4096 {
        let s = sine_sample(1_000.0, 48_000.0, k, sub_lsb_amp);
        let y_d = f64::from(dithered.process_sample_mono(s));
        let y_o = f64::from(undithered.process_sample_mono(s));
        let ref_s = f64::from(s);
        corr_dither += y_d * ref_s;
        corr_off += y_o * ref_s;
        k += 1;
    }
    assert!(corr_off < 1.0e-9);
    assert!(corr_dither > 0.005);
}

#[test]
fn highpass_tpdf_shifts_dither_energy_to_high_frequencies() {
    let mut flat_cfg = BitcrusherConfig::default_clean(48_000.0);
    flat_cfg.bit_depth = 8.0;
    flat_cfg.dither_mode = DitherMode::Tpdf;
    flat_cfg.dc_block_enabled = false;

    let mut hp_cfg = flat_cfg;
    hp_cfg.dither_mode = DitherMode::HighPassTpdf;

    let Ok(mut flat_dsp) = BitcrusherDsp::new(flat_cfg) else {
        assert!(false, "平直 TPDF 配置不应失败");
        return;
    };
    let Ok(mut hp_dsp) = BitcrusherDsp::new(hp_cfg) else {
        assert!(false, "高通 TPDF 配置不应失败");
        return;
    };

    let half_step = (0.5 / 128.0) as f32;
    let mut flat_diff_sq = 0.0_f64;
    let mut hp_diff_sq = 0.0_f64;
    let mut prev_f = 0.0_f64;
    let mut prev_h = 0.0_f64;
    let mut i = 0_usize;
    while i < 4096 {
        let f = f64::from(flat_dsp.process_sample_mono(half_step));
        let h = f64::from(hp_dsp.process_sample_mono(half_step));
        if i > 0 {
            let df = f - prev_f;
            let dh = h - prev_h;
            flat_diff_sq += df * df;
            hp_diff_sq += dh * dh;
        }
        prev_f = f;
        prev_h = h;
        i += 1;
    }
    assert!(hp_diff_sq > flat_diff_sq * 1.25);
}

#[test]
fn noise_shaping_reduces_low_frequency_quantization_error() {
    let mut plain_cfg = BitcrusherConfig::default_clean(48_000.0);
    plain_cfg.bit_depth = 6.0;
    plain_cfg.dither_mode = DitherMode::Tpdf;
    plain_cfg.noise_shaping_feedback = 0.0;
    plain_cfg.dc_block_enabled = false;

    let mut shaped_cfg = plain_cfg;
    shaped_cfg.noise_shaping_feedback = 0.75;

    let Ok(mut plain_dsp) = BitcrusherDsp::new(plain_cfg) else {
        assert!(false, "未整形配置不应失败");
        return;
    };
    let Ok(mut shaped_dsp) = BitcrusherDsp::new(shaped_cfg) else {
        assert!(false, "噪声整形配置不应失败");
        return;
    };

    let mut plain_lp = 0.0_f64;
    let mut shaped_lp = 0.0_f64;
    let mut plain_lf_err = 0.0_f64;
    let mut shaped_lf_err = 0.0_f64;
    let alpha = 0.05;
    let mut i = 0_usize;
    while i < 4096 {
        let x = sine_sample(220.0, 48_000.0, i, 0.35);
        let e_plain = f64::from(plain_dsp.process_sample_mono(x) - x);
        let e_shaped = f64::from(shaped_dsp.process_sample_mono(x) - x);
        plain_lp += alpha * (e_plain - plain_lp);
        shaped_lp += alpha * (e_shaped - shaped_lp);
        if i >= 512 {
            plain_lf_err += plain_lp * plain_lp;
            shaped_lf_err += shaped_lp * shaped_lp;
        }
        i += 1;
    }
    assert!(shaped_lf_err < plain_lf_err * 0.5);
}

#[test]
fn pre_and_post_filters_attenuate_high_frequency_energy() {
    let mut dry_cfg = BitcrusherConfig::default_clean(48_000.0);
    dry_cfg.bit_depth = 24.0;
    dry_cfg.dither_mode = DitherMode::Off;
    dry_cfg.dc_block_enabled = false;

    let mut filt_cfg = dry_cfg;
    filt_cfg.pre_antialias_enabled = true;
    filt_cfg.pre_cutoff_hz = 2_000.0;
    filt_cfg.post_reconstruct_enabled = true;
    filt_cfg.post_cutoff_hz = 2_000.0;

    let Ok(mut dry_dsp) = BitcrusherDsp::new(dry_cfg) else {
        assert!(false, "直通配置不应失败");
        return;
    };
    let Ok(mut filt_dsp) = BitcrusherDsp::new(filt_cfg) else {
        assert!(false, "双滤波配置不应失败");
        return;
    };

    let mut dry_buf = [0.0_f32; 512];
    let mut filt_buf = [0.0_f32; 512];
    let mut i = 0_usize;
    while i < 512 {
        let s = sine_sample(12_000.0, 48_000.0, i, 0.5);
        dry_buf[i] = s;
        filt_buf[i] = s;
        i += 1;
    }
    dry_dsp.process_block_mono(&mut dry_buf);
    filt_dsp.process_block_mono(&mut filt_buf);

    let dry_rms = rms_slice(&dry_buf[128..]);
    let filt_rms = rms_slice(&filt_buf[128..]);
    assert!(filt_rms < dry_rms * 0.05);
}

#[test]
fn dry_wet_mix_and_output_trim_accuracy() {
    let mut cfg = BitcrusherConfig::preset_lofi_8bit_aliasing(48_000.0);
    cfg.mix = 0.0;
    let Ok(mut dsp) = BitcrusherDsp::new(cfg) else {
        assert!(false, "全干信号配置不应失败");
        return;
    };

    let mut i = 0_usize;
    while i < 128 {
        let s = sine_sample(440.0, 48_000.0, i, 0.4);
        let out = dsp.process_sample_mono(s);
        assert!((out - s).abs() < 1.0e-6);
        i += 1;
    }

    let mut trim_cfg = BitcrusherConfig::default_clean(48_000.0);
    trim_cfg.bit_depth = 24.0;
    trim_cfg.dither_mode = DitherMode::Off;
    trim_cfg.dc_block_enabled = false;
    trim_cfg.output_trim_db = -6.020_599_913_279_624;
    let Ok(mut trim_dsp) = BitcrusherDsp::new(trim_cfg) else {
        assert!(false, "增益微调配置不应失败");
        return;
    };
    let out = trim_dsp.process_sample_mono(0.5);
    assert!((out - 0.25).abs() < 1.0e-4);
}

#[test]
fn stereo_channel_independence_and_length_mismatch_error() {
    let mut cfg = BitcrusherConfig::default_clean(48_000.0);
    cfg.bit_depth = 8.0;
    cfg.dither_mode = DitherMode::Tpdf;
    cfg.dc_block_enabled = false;
    let Ok(mut dsp) = BitcrusherDsp::new(cfg) else {
        assert!(false, "立体声配置不应失败");
        return;
    };

    let mut l_short = [0.0_f32; 4];
    let mut r_long = [0.0_f32; 8];
    assert_eq!(
        dsp.process_block_stereo(&mut l_short, &mut r_long),
        Err(BitcrusherError::ChannelLengthMismatch)
    );

    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    assert!(dsp.process_block_stereo(&mut left, &mut right).is_ok());

    let mut diff_count = 0_usize;
    let mut i = 0_usize;
    while i < 256 {
        if (left[i] - right[i]).abs() > 1.0e-6 {
            diff_count += 1;
        }
        i += 1;
    }
    assert!(diff_count > 64);
}

#[test]
fn nan_inf_and_subnormal_input_immunity() {
    let cfg = BitcrusherConfig::preset_vintage_12bit_sampler(48_000.0);
    let Ok(mut dsp) = BitcrusherDsp::new(cfg) else {
        assert!(false, "复古采样器配置不应失败");
        return;
    };

    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 128];
    left[0] = f32::NAN;
    right[0] = f32::INFINITY;
    left[1] = f32::NEG_INFINITY;
    right[1] = f32::NAN;
    let mut i = 2_usize;
    while i < 32 {
        left[i] = 1.0e-40_f32;
        right[i] = -1.0e-40_f32;
        i += 1;
    }
    while i < 128 {
        left[i] = sine_sample(500.0, 48_000.0, i, 0.3);
        right[i] = sine_sample(750.0, 48_000.0, i, 0.3);
        i += 1;
    }
    assert!(dsp.process_block_stereo(&mut left, &mut right).is_ok());

    for &x in left.iter().chain(right.iter()) {
        assert!(x.is_finite() && !x.is_subnormal());
    }
    assert!(rms_slice(&left[64..]) > 0.05);
}

#[test]
fn deterministic_replay_and_reset_bit_exactness() {
    let cfg = BitcrusherConfig::preset_lofi_8bit_aliasing(48_000.0);
    let Ok(mut dsp_a) = BitcrusherDsp::new(cfg) else {
        assert!(false, "确定性引擎 A 创建不应失败");
        return;
    };
    let Ok(mut dsp_b) = BitcrusherDsp::new(cfg) else {
        assert!(false, "确定性引擎 B 创建不应失败");
        return;
    };

    let mut buf_a = [0.0_f32; 256];
    let mut buf_b = [0.0_f32; 256];
    let mut i = 0_usize;
    while i < 256 {
        let s = sine_sample(660.0, 48_000.0, i, 0.45);
        buf_a[i] = s;
        buf_b[i] = s;
        i += 1;
    }
    dsp_a.process_block_mono(&mut buf_a);
    dsp_b.process_block_mono(&mut buf_b);
    i = 0;
    while i < 256 {
        assert_eq!(buf_a[i].to_bits(), buf_b[i].to_bits());
        i += 1;
    }

    dsp_a.reset();
    let mut buf_c = [0.0_f32; 256];
    i = 0;
    while i < 256 {
        buf_c[i] = sine_sample(660.0, 48_000.0, i, 0.45);
        i += 1;
    }
    dsp_a.process_block_mono(&mut buf_c);
    i = 0;
    while i < 256 {
        assert_eq!(buf_a[i].to_bits(), buf_c[i].to_bits());
        i += 1;
    }
}

#[test]
fn clock_jitter_and_first_order_hold_stability() {
    let mut foh_cfg = BitcrusherConfig::default_clean(48_000.0);
    foh_cfg.target_rate_hz = 6_000.0;
    foh_cfg.bit_depth = 16.0;
    foh_cfg.dither_mode = DitherMode::Off;
    foh_cfg.hold_mode = SampleHoldMode::FirstOrderHold;
    foh_cfg.dc_block_enabled = false;

    let mut jitter_cfg = foh_cfg;
    jitter_cfg.hold_mode = SampleHoldMode::PhaseJitteredHold;
    jitter_cfg.clock_jitter = 0.25;

    let Ok(mut foh_dsp) = BitcrusherDsp::new(foh_cfg) else {
        assert!(false, "一阶保持配置不应失败");
        return;
    };
    let Ok(mut jitter_dsp) = BitcrusherDsp::new(jitter_cfg) else {
        assert!(false, "时钟抖动配置不应失败");
        return;
    };

    let mut foh_buf = [0.0_f32; 256];
    let mut jit_buf = [0.0_f32; 256];
    let mut i = 0_usize;
    while i < 256 {
        let s = sine_sample(330.0, 48_000.0, i, 0.6);
        foh_buf[i] = s;
        jit_buf[i] = s;
        i += 1;
    }
    foh_dsp.process_block_mono(&mut foh_buf);
    jitter_dsp.process_block_mono(&mut jit_buf);

    for &x in foh_buf.iter().chain(jit_buf.iter()) {
        assert!(x.is_finite() && x.abs() <= 1.01);
    }

    let mut max_step_foh = 0.0_f32;
    let mut max_step_jit = 0.0_f32;
    i = 1;
    while i < 256 {
        let df = (foh_buf[i] - foh_buf[i - 1]).abs();
        let dj = (jit_buf[i] - jit_buf[i - 1]).abs();
        if df > max_step_foh {
            max_step_foh = df;
        }
        if dj > max_step_jit {
            max_step_jit = dj;
        }
        i += 1;
    }
    assert!(max_step_foh < max_step_jit);
}

#[test]
fn telemetry_sqnr_scales_with_bit_depth_and_status_zh() {
    let mut low_cfg = BitcrusherConfig::default_clean(48_000.0);
    low_cfg.bit_depth = 6.0;
    low_cfg.dither_mode = DitherMode::Tpdf;
    low_cfg.dc_block_enabled = false;

    let mut high_cfg = low_cfg;
    high_cfg.bit_depth = 16.0;

    let Ok(mut low_dsp) = BitcrusherDsp::new(low_cfg) else {
        assert!(false, "低比特遥测配置不应失败");
        return;
    };
    let Ok(mut high_dsp) = BitcrusherDsp::new(high_cfg) else {
        assert!(false, "高比特遥测配置不应失败");
        return;
    };

    assert_eq!(low_dsp.telemetry().status_summary_zh(), "等待音频帧输入");

    let mut i = 0_usize;
    while i < 1024 {
        let s = sine_sample(440.0, 48_000.0, i, 0.5);
        let _ = low_dsp.process_sample_mono(s);
        let _ = high_dsp.process_sample_mono(s);
        i += 1;
    }

    let low_snap = low_dsp.telemetry();
    let high_snap = high_dsp.telemetry();
    assert!(high_snap.estimated_sqnr_db > low_snap.estimated_sqnr_db + 40.0);
    assert!(low_snap.status_summary_zh().contains("量化"));
    assert!(high_snap.status_summary_zh().contains("高精度"));

    let mut updated = high_dsp.config();
    updated.bit_depth = 10.0;
    assert!(high_dsp.set_config(updated).is_ok());
    assert!(abs_f64(high_dsp.config().bit_depth - 10.0) < 1.0e-9);
}
