use core::f64::consts::TAU;

use super::{
    CarrierWaveform, DiodeNonlinearityMode, ModulationMode, RingModSsbConfig, RingModSsbError,
    RingModulatorHilbertSsbDsp, abs_f32, abs_f64, hilbert_nominal_phase_error_rad, sin_cos_f64,
};

fn build_sine_buffer<const N: usize>(freq_hz: f64, sample_rate_hz: f64, amp: f64) -> [f32; N] {
    let mut buf = [0.0_f32; N];
    let mut idx = 0_usize;
    while idx < N {
        let phase = TAU * freq_hz * (idx as f64) / sample_rate_hz;
        let (s, _) = sin_cos_f64(phase);
        buf[idx] = (amp * s) as f32;
        idx += 1;
    }
    buf
}

fn dft_magnitude_at_freq(samples: &[f32], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let denom = if n > 1 { (n - 1) as f64 } else { 1.0 };
    for (idx, &sample) in samples.iter().enumerate() {
        let (_, w_cos) = sin_cos_f64(TAU * (idx as f64) / denom);
        let window = 0.5 * (1.0 - w_cos);
        let angle = TAU * freq_hz * (idx as f64) / sample_rate_hz;
        let (s, c) = sin_cos_f64(angle);
        let v = f64::from(sample) * window;
        re += v * c;
        im -= v * s;
    }
    let power = re * re + im * im;
    sqrt_f64(power) / (n as f64)
}

fn rms_f64(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &x in samples {
        let v = f64::from(x);
        sum += v * v;
    }
    sqrt_f64(sum / (samples.len() as f64))
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut iter = 0_usize;
    while iter < 32 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    guess
}

fn create_dsp(cfg: RingModSsbConfig) -> RingModulatorHilbertSsbDsp {
    match RingModulatorHilbertSsbDsp::new(cfg) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化有效配置失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_diagnostics() {
    let mut bad_sr = RingModSsbConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_sr).err(),
        Some(RingModSsbError::InvalidSampleRate)
    );
    assert!(
        RingModSsbError::InvalidSampleRate
            .description_zh()
            .contains("采样率"),
        "采样率错误提示必须为简体中文"
    );

    let mut bad_carrier = RingModSsbConfig::default();
    bad_carrier.carrier_freq_hz = 30_000.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_carrier).err(),
        Some(RingModSsbError::InvalidCarrierFrequency)
    );

    let mut bad_spread = RingModSsbConfig::default();
    bad_spread.carrier_freq_hz = 20_000.0;
    bad_spread.stereo_shift_spread_hz = 5_000.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_spread).err(),
        Some(RingModSsbError::InvalidStereoSpread)
    );

    let mut bad_depth = RingModSsbConfig::default();
    bad_depth.modulation_depth = 1.5;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_depth).err(),
        Some(RingModSsbError::InvalidModulationDepth)
    );

    let mut bad_balance = RingModSsbConfig::default();
    bad_balance.sideband_balance = -1.2;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_balance).err(),
        Some(RingModSsbError::InvalidSidebandBalance)
    );

    let mut bad_fb = RingModSsbConfig::default();
    bad_fb.feedback = 0.99;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_fb).err(),
        Some(RingModSsbError::InvalidFeedback)
    );

    let mut bad_drive = RingModSsbConfig::default();
    bad_drive.diode_drive = 0.01;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_drive).err(),
        Some(RingModSsbError::InvalidDrive)
    );

    let mut bad_mix = RingModSsbConfig::default();
    bad_mix.wet_mix = -0.1;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_mix).err(),
        Some(RingModSsbError::InvalidWetMix)
    );

    let mut bad_phase = RingModSsbConfig::default();
    bad_phase.stereo_phase_offset_deg = 270.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_phase).err(),
        Some(RingModSsbError::InvalidStereoPhaseOffset)
    );

    let mut bad_gain = RingModSsbConfig::default();
    bad_gain.output_gain_db = 48.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_gain).err(),
        Some(RingModSsbError::InvalidOutputGainDb)
    );

    let mut bad_smooth = RingModSsbConfig::default();
    bad_smooth.smoothing_ms = -2.0;
    assert_eq!(
        RingModulatorHilbertSsbDsp::new(bad_smooth).err(),
        Some(RingModSsbError::InvalidSmoothingMs)
    );
}

#[test]
fn hilbert_allpass_network_maintains_quadrature_across_audio_band() {
    let sr = 48_000.0;
    let freqs = [120.0, 440.0, 1_000.0, 3_500.0, 8_000.0, 14_000.0];
    for freq in freqs {
        let err_rad = hilbert_nominal_phase_error_rad(freq, sr);
        assert!(
            err_rad < 0.02,
            "希尔伯特正交网络在 {} Hz 处相位误差过大：{} rad",
            freq,
            err_rad
        );
    }
}

#[test]
fn ssb_upper_sideband_shifts_frequency_up_and_suppresses_lower_sideband() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbUpperSideband;
    cfg.waveform = CarrierWaveform::Sine;
    cfg.carrier_freq_hz = 300.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;

    let mut dsp = create_dsp(cfg);
    let mut buf = build_sine_buffer::<4096>(1_000.0, sr, 0.7);
    let telemetry = dsp.process_mono_in_place(&mut buf);
    assert_eq!(telemetry.processed_frames, 4096, "处理帧数统计不匹配");

    let analysis = &buf[1024..];
    let usb_mag = dft_magnitude_at_freq(analysis, 1_300.0, sr);
    let lsb_mag = dft_magnitude_at_freq(analysis, 700.0, sr);
    let orig_mag = dft_magnitude_at_freq(analysis, 1_000.0, sr);

    assert!(
        usb_mag > 0.15,
        "上边带 1300 Hz 能量过低，实际幅值 {}",
        usb_mag
    );
    assert!(
        usb_mag / (lsb_mag + 1.0e-12) > 100.0,
        "下边带抑制不足：USB={}，LSB={}",
        usb_mag,
        lsb_mag
    );
    assert!(
        usb_mag / (orig_mag + 1.0e-12) > 100.0,
        "原频 1000 Hz 抑制不足：USB={}，ORIG={}",
        usb_mag,
        orig_mag
    );
}

#[test]
fn ssb_lower_sideband_shifts_frequency_down_and_suppresses_upper_sideband() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbLowerSideband;
    cfg.waveform = CarrierWaveform::Sine;
    cfg.carrier_freq_hz = 300.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;

    let mut dsp = create_dsp(cfg);
    let mut buf = build_sine_buffer::<4096>(1_000.0, sr, 0.7);
    let _ = dsp.process_mono_in_place(&mut buf);

    let analysis = &buf[1024..];
    let lsb_mag = dft_magnitude_at_freq(analysis, 700.0, sr);
    let usb_mag = dft_magnitude_at_freq(analysis, 1_300.0, sr);

    assert!(
        lsb_mag > 0.15,
        "下边带 700 Hz 能量过低，实际幅值 {}",
        lsb_mag
    );
    assert!(
        lsb_mag / (usb_mag + 1.0e-12) > 100.0,
        "上边带抑制不足：LSB={}，USB={}",
        lsb_mag,
        usb_mag
    );
}

#[test]
fn ring_modulation_produces_balanced_sum_and_difference_sidebands() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::RingModulation;
    cfg.waveform = CarrierWaveform::Sine;
    cfg.carrier_freq_hz = 300.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;

    let mut dsp = create_dsp(cfg);
    let mut buf = build_sine_buffer::<4096>(1_000.0, sr, 0.8);
    let _ = dsp.process_mono_in_place(&mut buf);

    let analysis = &buf[1024..];
    let usb_mag = dft_magnitude_at_freq(analysis, 1_300.0, sr);
    let lsb_mag = dft_magnitude_at_freq(analysis, 700.0, sr);
    let orig_mag = dft_magnitude_at_freq(analysis, 1_000.0, sr);

    let ratio = usb_mag / (lsb_mag + 1.0e-12);
    assert!(
        abs_f64(ratio - 1.0) < 0.05,
        "环形调制上下边带不对称：USB={}，LSB={}，比值={}",
        usb_mag,
        lsb_mag,
        ratio
    );
    assert!(
        usb_mag / (orig_mag + 1.0e-12) > 100.0,
        "环形调制原频分量抑制不足：USB={}，ORIG={}",
        usb_mag,
        orig_mag
    );
}

#[test]
fn ssb_dual_sideband_blend_interpolates_lsb_ring_and_usb() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbDualSidebandBlend;
    cfg.carrier_freq_hz = 300.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;

    cfg.sideband_balance = -1.0;
    let mut dsp_lsb = create_dsp(cfg);
    let mut buf_lsb = build_sine_buffer::<4096>(1_000.0, sr, 0.7);
    let _ = dsp_lsb.process_mono_in_place(&mut buf_lsb);
    let lsb_700 = dft_magnitude_at_freq(&buf_lsb[1024..], 700.0, sr);
    let lsb_1300 = dft_magnitude_at_freq(&buf_lsb[1024..], 1_300.0, sr);
    assert!(lsb_700 > lsb_1300 * 50.0, "平衡度 -1.0 未收敛至下边带");

    cfg.sideband_balance = 0.0;
    let mut dsp_mid = create_dsp(cfg);
    let mut buf_mid = build_sine_buffer::<4096>(1_000.0, sr, 0.7);
    let _ = dsp_mid.process_mono_in_place(&mut buf_mid);
    let mid_700 = dft_magnitude_at_freq(&buf_mid[1024..], 700.0, sr);
    let mid_1300 = dft_magnitude_at_freq(&buf_mid[1024..], 1_300.0, sr);
    assert!(
        abs_f64(mid_700 - mid_1300) / (mid_700 + 1.0e-12) < 0.05,
        "平衡度 0.0 未呈现双边带均衡"
    );

    cfg.sideband_balance = 1.0;
    let mut dsp_usb = create_dsp(cfg);
    let mut buf_usb = build_sine_buffer::<4096>(1_000.0, sr, 0.7);
    let _ = dsp_usb.process_mono_in_place(&mut buf_usb);
    let usb_700 = dft_magnitude_at_freq(&buf_usb[1024..], 700.0, sr);
    let usb_1300 = dft_magnitude_at_freq(&buf_usb[1024..], 1_300.0, sr);
    assert!(usb_1300 > usb_700 * 50.0, "平衡度 +1.0 未收敛至上边带");
}

#[test]
fn amplitude_modulation_preserves_carrier_and_scales_with_depth() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::AmplitudeModulation;
    cfg.carrier_freq_hz = 250.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;
    cfg.modulation_depth = 0.0;

    let mut dsp_dry = create_dsp(cfg);
    let dry_ref = build_sine_buffer::<2048>(1_000.0, sr, 0.6);
    let mut buf_dry = dry_ref;
    let _ = dsp_dry.process_mono_in_place(&mut buf_dry);
    let mut max_err = 0.0_f32;
    for idx in 0..2048 {
        max_err = max_err.max(abs_f32(buf_dry[idx] - dry_ref[idx]));
    }
    assert!(max_err < 1.0e-5, "调幅深度为 0 时未保持原信号直通");

    cfg.modulation_depth = 1.0;
    let mut dsp_am = create_dsp(cfg);
    let mut buf_am = dry_ref;
    let _ = dsp_am.process_mono_in_place(&mut buf_am);
    let analysis = &buf_am[512..];
    let center = dft_magnitude_at_freq(analysis, 1_000.0, sr);
    let upper = dft_magnitude_at_freq(analysis, 1_250.0, sr);
    let lower = dft_magnitude_at_freq(analysis, 750.0, sr);
    assert!(center > upper * 1.5, "调幅中心频率分量缺失");
    assert!(
        upper > 0.03 && lower > 0.03,
        "调幅上下边带分量不足：上={}，下={}",
        upper,
        lower
    );
}

#[test]
fn diode_bridge_nonlinearity_introduces_bounded_harmonics() {
    let sr = 48_000.0;
    let mut lin_cfg = RingModSsbConfig::default();
    lin_cfg.sample_rate_hz = sr;
    lin_cfg.mode = ModulationMode::RingModulation;
    lin_cfg.nonlinearity = DiodeNonlinearityMode::Linear;
    lin_cfg.carrier_freq_hz = 200.0;
    lin_cfg.smoothing_ms = 0.0;

    let mut diode_cfg = lin_cfg;
    diode_cfg.nonlinearity = DiodeNonlinearityMode::DiodeBridge;
    diode_cfg.diode_drive = 4.0;

    let mut lin_dsp = create_dsp(lin_cfg);
    let mut diode_dsp = create_dsp(diode_cfg);
    let mut lin_buf = build_sine_buffer::<2048>(600.0, sr, 0.75);
    let mut diode_buf = lin_buf;

    let _ = lin_dsp.process_mono_in_place(&mut lin_buf);
    let tel = diode_dsp.process_mono_in_place(&mut diode_buf);

    assert!(
        tel.output_peak_l.is_finite() && tel.output_peak_l <= 1.2,
        "二极管桥输出峰值越界：{}",
        tel.output_peak_l
    );

    let mut diff_energy = 0.0_f64;
    for idx in 512..2048 {
        let d = f64::from(diode_buf[idx] - lin_buf[idx]);
        diff_energy += d * d;
    }
    assert!(diff_energy > 1.0, "二极管桥非线性未产生预期的谐波差异");
}

#[test]
fn stereo_phase_offset_and_spread_decorrelate_channels() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbUpperSideband;
    cfg.waveform = CarrierWaveform::Triangle;
    cfg.carrier_freq_hz = 180.0;
    cfg.stereo_shift_spread_hz = 15.0;
    cfg.stereo_phase_offset_deg = 90.0;
    cfg.smoothing_ms = 0.0;

    let mut dsp = create_dsp(cfg);
    let mut left = build_sine_buffer::<2048>(500.0, sr, 0.5);
    let mut right = left;
    let result = dsp.process_stereo_in_place(&mut left, &mut right);
    assert!(result.is_ok(), "立体声就地处理返回异常");

    let mut lr_diff = [0.0_f32; 1024];
    for idx in 0..1024 {
        lr_diff[idx] = left[idx + 1024] - right[idx + 1024];
    }
    let diff_rms = rms_f64(&lr_diff);
    assert!(
        diff_rms > 0.1,
        "立体声相位偏移与频移展宽未形成声道解相关：RMS={}",
        diff_rms
    );
}

#[test]
fn feedback_loop_remains_stable_and_decays_cleanly() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbUpperSideband;
    cfg.waveform = CarrierWaveform::Sawtooth;
    cfg.carrier_freq_hz = 85.0;
    cfg.feedback = 0.88;
    cfg.smoothing_ms = 0.0;

    let mut dsp = create_dsp(cfg);
    let mut burst = build_sine_buffer::<2048>(440.0, sr, 0.6);
    let tel_burst = dsp.process_mono_in_place(&mut burst);
    assert!(
        tel_burst.output_peak_l.is_finite() && tel_burst.output_peak_l < 2.0,
        "高反馈激励阶段输出失稳：{}",
        tel_burst.output_peak_l
    );

    let mut tail_a = [0.0_f32; 2048];
    let mut tail_b = [0.0_f32; 2048];
    let _ = dsp.process_mono_in_place(&mut tail_a);
    let _ = dsp.process_mono_in_place(&mut tail_b);

    let rms_a = rms_f64(&tail_a);
    let rms_b = rms_f64(&tail_b);
    assert!(rms_a > 1.0e-4, "反馈尾音过早消失");
    assert!(
        rms_b < rms_a,
        "高反馈回路在静音输入下未稳定衰减：前段={}，后段={}",
        rms_a,
        rms_b
    );
}

#[test]
fn external_carrier_ring_modulation_and_length_mismatch_error() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::RingModulation;
    cfg.waveform = CarrierWaveform::Square;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;

    let mut dsp = create_dsp(cfg);
    let mut l_short = [0.0_f32; 16];
    let mut r_long = [0.0_f32; 32];
    let ext_c = [0.5_f32; 16];
    assert_eq!(
        dsp.process_stereo_with_external_carrier(&mut l_short, &mut r_long, &ext_c, &ext_c)
            .err(),
        Some(RingModSsbError::BufferLengthMismatch)
    );

    let mut left = build_sine_buffer::<2048>(800.0, sr, 0.8);
    let mut right = build_sine_buffer::<2048>(800.0, sr, 0.8);
    let carrier_l = build_sine_buffer::<2048>(200.0, sr, 1.0);
    let carrier_r = build_sine_buffer::<2048>(200.0, sr, 1.0);
    let res =
        dsp.process_stereo_with_external_carrier(&mut left, &mut right, &carrier_l, &carrier_r);
    assert!(res.is_ok(), "外部载波立体声环形调制失败");

    let sum_mag = dft_magnitude_at_freq(&left[512..], 1_000.0, sr);
    let diff_mag = dft_magnitude_at_freq(&left[512..], 600.0, sr);
    assert!(
        sum_mag > 0.08 && diff_mag > 0.08,
        "外部载波未能生成和频/差频边带：和={}，差={}",
        sum_mag,
        diff_mag
    );
}

#[test]
fn nan_inf_subnormal_sanitization_and_recovery() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbUpperSideband;
    cfg.carrier_freq_hz = 150.0;
    cfg.feedback = 0.4;
    cfg.smoothing_ms = 0.0;

    let mut dsp = create_dsp(cfg);
    let mut dirty = [0.0_f32; 256];
    dirty[0] = f32::NAN;
    dirty[1] = f32::INFINITY;
    dirty[2] = f32::NEG_INFINITY;
    dirty[3] = 1.0e-40_f32;
    dirty[4] = -1.0e-40_f32;

    let tel = dsp.process_mono_in_place(&mut dirty);
    assert_eq!(
        tel.non_finite_sanitized_count, 3,
        "非有限样本清理计数不正确"
    );
    for &sample in &dirty {
        assert!(
            sample.is_finite() && !sample.is_subnormal(),
            "输出缓冲区仍包含非有限或次正规数值"
        );
    }

    let mut recovery = build_sine_buffer::<1024>(600.0, sr, 0.5);
    let _ = dsp.process_mono_in_place(&mut recovery);
    assert!(
        rms_f64(&recovery[512..]) > 0.1,
        "异常样本注入后处理器未能恢复正常音频输出"
    );
}

#[test]
fn chunk_invariance_and_reset_determinism() {
    let sr = 48_000.0;
    let mut cfg = RingModSsbConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.mode = ModulationMode::SsbDualSidebandBlend;
    cfg.waveform = CarrierWaveform::Sine;
    cfg.carrier_freq_hz = 210.0;
    cfg.sideband_balance = 0.65;
    cfg.feedback = 0.25;
    cfg.smoothing_ms = 4.0;

    let mut dsp_chunked = create_dsp(cfg);
    let mut dsp_single = create_dsp(cfg);

    let input_l = build_sine_buffer::<1024>(720.0, sr, 0.55);
    let input_r = build_sine_buffer::<1024>(480.0, sr, 0.45);
    let mut chunk_l = input_l;
    let mut chunk_r = input_r;
    let mut single_l = input_l;
    let mut single_r = input_r;

    let schedule = [7_usize, 19, 64, 13, 128, 31];
    let mut pos = 0_usize;
    let mut step = 0_usize;
    while pos < 1024 {
        let take = schedule[step % schedule.len()].min(1024 - pos);
        let res = dsp_chunked
            .process_stereo_in_place(&mut chunk_l[pos..pos + take], &mut chunk_r[pos..pos + take]);
        assert!(res.is_ok(), "分块处理失败");
        pos += take;
        step += 1;
    }

    for idx in 0..1024 {
        let res = dsp_single
            .process_stereo_in_place(&mut single_l[idx..idx + 1], &mut single_r[idx..idx + 1]);
        assert!(res.is_ok(), "逐样本处理失败");
    }

    let mut max_diff = 0.0_f32;
    for idx in 0..1024 {
        max_diff = max_diff.max(abs_f32(chunk_l[idx] - single_l[idx]));
        max_diff = max_diff.max(abs_f32(chunk_r[idx] - single_r[idx]));
    }
    assert!(
        max_diff <= 1.0e-6,
        "分块处理与逐样本处理结果存在偏差：{}",
        max_diff
    );

    dsp_chunked.reset();
    let mut replay_l = input_l;
    let mut replay_r = input_r;
    let res = dsp_chunked.process_stereo_in_place(&mut replay_l, &mut replay_r);
    assert!(res.is_ok(), "重置后重放处理失败");
    for idx in 0..1024 {
        assert_eq!(
            replay_l[idx].to_bits(),
            chunk_l[idx].to_bits(),
            "重置后左声道重放未能逐比特复现"
        );
        assert_eq!(
            replay_r[idx].to_bits(),
            chunk_r[idx].to_bits(),
            "重置后右声道重放未能逐比特复现"
        );
    }
}
