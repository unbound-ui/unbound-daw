use core::f64::consts::TAU;

use super::{
    EqBandConfig, ParametricEq3Config, ParametricEq3Processor, ParametricEqError,
    StereoParametricEq3Processor, exp_core, ln_core, log10_core, pow10_core, sin_cos_core,
    sqrt_core,
};

fn measure_sine_gain_db(proc: &mut ParametricEq3Processor, freq_hz: f32, sr: f32) -> f32 {
    proc.reset();
    let total = 8_192usize;
    let skip = 4_096usize;
    let mut in_sq = 0.0_f64;
    let mut out_sq = 0.0_f64;
    let mut i = 0usize;
    while i < total {
        let phase = TAU * f64::from(freq_hz) * (i as f64) / f64::from(sr);
        let (s, _) = sin_cos_core(phase);
        let x = (s * 0.25) as f32;
        let y = proc.process_sample(x);
        if i >= skip {
            in_sq += f64::from(x) * f64::from(x);
            out_sq += f64::from(y) * f64::from(y);
        }
        i += 1;
    }
    let count = (total - skip) as f64;
    let rms_in = sqrt_core(in_sq / count).max(1e-12);
    let rms_out = sqrt_core(out_sq / count).max(1e-12);
    (20.0 * log10_core(rms_out / rms_in)) as f32
}

#[test]
fn flat_and_bypass_pass_signal_unchanged() {
    let sr = 48_000.0_f32;
    let cfg = ParametricEq3Config::new_flat(sr);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };

    let mut input = [0.0_f32; 256];
    let mut output = [0.0_f32; 256];
    let mut i = 0usize;
    while i < input.len() {
        let (s, _) = sin_cos_core((i as f64) * 0.13);
        input[i] = (s * 0.5) as f32;
        i += 1;
    }

    let tel = match proc.process_block(&input, &mut output) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "处理失败: {err}");
            return;
        }
    };
    assert_eq!(tel.processed_frames, 256);
    i = 0;
    while i < input.len() {
        assert!((output[i] - input[i]).abs() <= 1e-6);
        i += 1;
    }

    let mut boosted = cfg;
    boosted.bands[1] = EqBandConfig::peaking(1_000.0, 1.5, 12.0);
    boosted.bypass = true;
    if let Err(err) = proc.set_config(boosted) {
        assert!(false, "更新配置失败: {err}");
        return;
    }
    let _ = proc.process_block(&input, &mut output);
    i = 0;
    while i < input.len() {
        assert!((output[i] - input[i]).abs() <= 1e-6);
        i += 1;
    }
}

#[test]
fn peaking_boost_and_cut_match_center_frequency() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.bands[1] = EqBandConfig::peaking(1_000.0, 2.0, 6.0);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };

    let gain_1k = measure_sine_gain_db(&mut proc, 1_000.0, sr);
    let gain_80 = measure_sine_gain_db(&mut proc, 80.0, sr);
    assert!((gain_1k - 6.0).abs() <= 0.15, "1kHz 提升偏差: {gain_1k}");
    assert!(gain_80.abs() <= 0.15, "80Hz 应基本平坦: {gain_80}");

    let err = proc.set_band(1, EqBandConfig::peaking(1_000.0, 2.0, -6.0));
    assert!(err.is_ok());
    let cut_1k = measure_sine_gain_db(&mut proc, 1_000.0, sr);
    assert!((cut_1k + 6.0).abs() <= 0.15, "1kHz 衰减偏差: {cut_1k}");
}

#[test]
fn low_shelf_and_high_shelf_gain_targets() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.bands[0] = EqBandConfig::low_shelf(180.0, 0.707_106_77, 6.0);
    cfg.bands[2] = EqBandConfig::high_shelf(6_000.0, 0.707_106_77, -6.0);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };

    let low = measure_sine_gain_db(&mut proc, 45.0, sr);
    let mid = measure_sine_gain_db(&mut proc, 1_000.0, sr);
    let high = measure_sine_gain_db(&mut proc, 16_000.0, sr);
    assert!((low - 6.0).abs() <= 0.3, "低频搁架偏差: {low}");
    assert!(mid.abs() <= 0.3, "中频应基本平坦: {mid}");
    assert!((high + 6.0).abs() <= 0.4, "高频搁架偏差: {high}");
}

#[test]
fn low_pass_and_high_pass_attenuation() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.bands[0] = EqBandConfig::low_pass(500.0, 0.707_106_77);
    let mut lpf = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "低通初始化失败: {err}");
            return;
        }
    };
    let pass_low = measure_sine_gain_db(&mut lpf, 100.0, sr);
    let stop_high = measure_sine_gain_db(&mut lpf, 5_000.0, sr);
    assert!(pass_low.abs() <= 0.3, "低通通带偏差: {pass_low}");
    assert!(stop_high <= -24.0, "低通阻带衰减不足: {stop_high}");

    let mut hpf_cfg = ParametricEq3Config::new_flat(sr);
    hpf_cfg.bands[2] = EqBandConfig::high_pass(2_000.0, 0.707_106_77);
    let mut hpf = match ParametricEq3Processor::new(hpf_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "高通初始化失败: {err}");
            return;
        }
    };
    let stop_low = measure_sine_gain_db(&mut hpf, 200.0, sr);
    let pass_high = measure_sine_gain_db(&mut hpf, 8_000.0, sr);
    assert!(stop_low <= -24.0, "高通阻带衰减不足: {stop_low}");
    assert!(pass_high.abs() <= 0.3, "高通通带偏差: {pass_high}");
}

#[test]
fn stereo_channel_independence_and_output_gain() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.output_gain_db = 6.020_6;
    cfg.bands[1] = EqBandConfig::peaking(1_000.0, 1.0, 4.0);
    let mut stereo = match StereoParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "立体声初始化失败: {err}");
            return;
        }
    };

    let (l0, r0) = stereo.process_frame(1.0, 0.0);
    let (l1, r1) = stereo.process_frame(0.0, 0.0);
    assert!(l0.abs() > 1.5);
    assert_eq!(r0, 0.0);
    assert!(l1.abs() > 0.0);
    assert_eq!(r1, 0.0);

    let mut left_buf = [0.25_f32; 8];
    let mut right_buf = [0.0_f32; 8];
    let mut cfg_flat = ParametricEq3Config::new_flat(sr);
    cfg_flat.output_gain_db = 6.020_6;
    assert!(stereo.set_config(cfg_flat).is_ok());
    stereo.reset();
    let res = stereo.process_stereo_in_place(&mut left_buf, &mut right_buf);
    assert!(res.is_ok());
    assert!((left_buf[0] - 0.5).abs() <= 1e-3);
    assert_eq!(right_buf[0], 0.0);
}

#[test]
fn sanitizes_nan_inf_and_denormals() {
    let cfg = ParametricEq3Config::new_flat(48_000.0);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };

    let mut buf = [0.0_f32; 8];
    buf[0] = f32::NAN;
    buf[1] = f32::INFINITY;
    buf[2] = f32::NEG_INFINITY;
    buf[3] = 1e-30_f32;
    buf[4] = 0.25_f32;
    let tel = proc.process_in_place(&mut buf);
    assert_eq!(tel.processed_frames, 8);
    assert_eq!(tel.sanitized_samples, 4);
    let mut i = 0usize;
    while i < buf.len() {
        assert!(buf[i].is_finite());
        i += 1;
    }
    assert!((buf[4] - 0.25).abs() <= 1e-6);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cases = [
        (ParametricEqError::InvalidSampleRate, "采样率"),
        (ParametricEqError::InvalidFrequency, "频率"),
        (ParametricEqError::InvalidQ, "品质因数"),
        (ParametricEqError::InvalidGainDb, "频段增益"),
        (ParametricEqError::InvalidOutputGainDb, "输出增益"),
        (ParametricEqError::InvalidBandIndex, "索引"),
        (ParametricEqError::BufferLengthMismatch, "长度"),
    ];
    let mut i = 0usize;
    while i < cases.len() {
        let (err, expected) = cases[i];
        let msg = format!("{err}");
        assert!(
            msg.contains(expected),
            "错误文案缺少关键词 {expected}: {msg}"
        );
        i += 1;
    }

    let bad_sr = ParametricEq3Config::new_flat(4_000.0);
    assert_eq!(
        ParametricEq3Processor::new(bad_sr).err(),
        Some(ParametricEqError::InvalidSampleRate)
    );

    let mut bad_freq = ParametricEq3Config::new_flat(48_000.0);
    bad_freq.bands[1].frequency_hz = 24_000.0;
    assert_eq!(
        ParametricEq3Processor::new(bad_freq).err(),
        Some(ParametricEqError::InvalidFrequency)
    );

    let mut bad_q = ParametricEq3Config::new_flat(48_000.0);
    bad_q.bands[0].q = 0.05;
    assert_eq!(
        ParametricEq3Processor::new(bad_q).err(),
        Some(ParametricEqError::InvalidQ)
    );

    let mut bad_gain = ParametricEq3Config::new_flat(48_000.0);
    bad_gain.bands[2].gain_db = 30.0;
    assert_eq!(
        ParametricEq3Processor::new(bad_gain).err(),
        Some(ParametricEqError::InvalidGainDb)
    );

    let mut ok_proc = match ParametricEq3Processor::new(ParametricEq3Config::new_flat(48_000.0)) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert_eq!(
        ok_proc
            .set_band(3, EqBandConfig::peaking(1_000.0, 1.0, 0.0))
            .err(),
        Some(ParametricEqError::InvalidBandIndex)
    );
    assert_eq!(
        ok_proc.band_coeffs(3).err(),
        Some(ParametricEqError::InvalidBandIndex)
    );
    assert_eq!(
        ok_proc.set_output_gain_db(-40.0).err(),
        Some(ParametricEqError::InvalidOutputGainDb)
    );
    let mut out_short = [0.0_f32; 2];
    assert_eq!(
        ok_proc.process_block(&[0.0_f32; 4], &mut out_short).err(),
        Some(ParametricEqError::BufferLengthMismatch)
    );
}

#[test]
fn magnitude_response_matches_steady_state_sine() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.output_gain_db = -1.5;
    cfg.bands[0] = EqBandConfig::low_shelf(160.0, 0.707_106_77, 4.5);
    cfg.bands[1] = EqBandConfig::peaking(1_200.0, 1.8, -5.0);
    cfg.bands[2] = EqBandConfig::high_shelf(6_500.0, 0.707_106_77, 3.0);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };

    let freqs = [60.0_f32, 400.0, 1_200.0, 4_000.0, 12_000.0];
    let mut i = 0usize;
    while i < freqs.len() {
        let f = freqs[i];
        let predicted = proc.response_db(f);
        let measured = measure_sine_gain_db(&mut proc, f, sr);
        assert!(
            (predicted - measured).abs() <= 0.2,
            "频响曲线与正弦实测偏差过大 @{f}Hz: 理论 {predicted}, 实测 {measured}"
        );
        i += 1;
    }
}

#[test]
fn core_math_accuracy() {
    assert!((sqrt_core(2.0) - core::f64::consts::SQRT_2).abs() < 1e-12);
    let (s, c) = sin_cos_core(0.75);
    assert!((s * s + c * c - 1.0).abs() < 1e-12);
    assert!((exp_core(ln_core(3.5)) - 3.5).abs() < 1e-12);
    assert!((pow10_core(log10_core(123.45)) - 123.45).abs() < 1e-10);
}

#[test]
fn reset_clears_filter_memory() {
    let sr = 48_000.0_f32;
    let mut cfg = ParametricEq3Config::new_flat(sr);
    cfg.bands[1] = EqBandConfig::peaking(1_000.0, 4.0, 12.0);
    let mut proc = match ParametricEq3Processor::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    let _ = proc.process_sample(1.0);
    let ring = proc.process_sample(0.0);
    assert!(ring.abs() > 1e-4);
    proc.reset();
    assert_eq!(proc.process_sample(0.0), 0.0);
}
