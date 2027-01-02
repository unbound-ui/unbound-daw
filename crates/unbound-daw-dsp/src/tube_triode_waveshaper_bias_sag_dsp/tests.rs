use core::fmt::Write;

use super::{
    AdaaMode, StereoTubeTriodeDsp, TAU_F64, TriodeConfig, TriodeDspError, TriodeModel,
    TubeTriodeWaveshaperDsp, db_to_linear_f64, exp_approx_f64, linear_to_db_f64, ln_approx_f64,
    ln_cosh_approx_f64, sqrt_approx_f64, tanh_approx_f64,
};

const PI_F64: f64 = 3.14159265358979323846;

struct FixedTextBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedTextBuffer {
    fn new() -> Self {
        Self {
            bytes: [0_u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(text) => text,
            Err(_) => "",
        }
    }
}

impl Write for FixedTextBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let take = if src.len() < avail { src.len() } else { avail };
        let mut idx = 0_usize;
        while idx < take {
            self.bytes[self.len + idx] = src[idx];
            idx += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn abs_val(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sine_probe(phase_rad: f64) -> f64 {
    let mut x = phase_rad % TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    } else if x < -PI_F64 {
        x += TAU_F64;
    }
    let sign = if x < 0.0 {
        x = -x;
        -1.0
    } else {
        1.0
    };
    if x > 0.5 * PI_F64 {
        x = PI_F64 - x;
    }
    let x2 = x * x;
    let poly = x
        * (1.0
            - x2 * (1.6666666666666666e-1
                - x2 * (8.333333333333333e-3
                    - x2 * (1.984126984126984e-4
                        - x2 * (2.755731922398589e-6
                            - x2 * (2.505210838544172e-8
                                - x2 * (1.6059043836821613e-10 - x2 * 7.647163731819816e-13)))))));
    sign * poly
}

fn cosine_probe(phase_rad: f64) -> f64 {
    sine_probe(phase_rad + 0.5 * PI_F64)
}

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    for &s in samples {
        sum_sq += s * s;
    }
    sqrt_approx_f64(sum_sq / (samples.len() as f64))
}

fn compute_mean(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in samples {
        sum += s;
    }
    sum / (samples.len() as f64)
}

fn goertzel_magnitude(samples: &[f64], sample_rate_hz: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0;
    let mut im = 0.0;
    let step = TAU_F64 * target_hz / sample_rate_hz;
    let mut idx = 0_usize;
    while idx < n {
        let angle = step * (idx as f64);
        let win = 0.5 * (1.0 - cosine_probe(TAU_F64 * (idx as f64) / (n as f64)));
        let windowed = samples[idx] * win;
        re += windowed * cosine_probe(angle);
        im -= windowed * sine_probe(angle);
        idx += 1;
    }
    sqrt_approx_f64(re * re + im * im) * (4.0 / (n as f64))
}

fn feed_sine(
    dsp: &mut TubeTriodeWaveshaperDsp,
    sr: f64,
    freq: f64,
    amp: f64,
    start: usize,
    count: usize,
) {
    let mut idx = 0_usize;
    while idx < count {
        let x = amp * sine_probe(TAU_F64 * freq * ((start + idx) as f64) / sr);
        let _ = dsp.process_sample_f64(x);
        idx += 1;
    }
}

fn capture_sine(
    dsp: &mut TubeTriodeWaveshaperDsp,
    sr: f64,
    freq: f64,
    amp: f64,
    start: usize,
    out: &mut [f64],
) {
    let mut idx = 0_usize;
    while idx < out.len() {
        let x = amp * sine_probe(TAU_F64 * freq * ((start + idx) as f64) / sr);
        out[idx] = dsp.process_sample_f64(x);
        idx += 1;
    }
}

fn make_processor(config: TriodeConfig) -> TubeTriodeWaveshaperDsp {
    match TubeTriodeWaveshaperDsp::new(config) {
        Ok(proc_unit) => proc_unit,
        Err(err) => {
            assert!(false, "{}", err);
            loop {}
        }
    }
}

fn make_stereo(config: TriodeConfig) -> StereoTubeTriodeDsp {
    match StereoTubeTriodeDsp::new(config) {
        Ok(proc_unit) => proc_unit,
        Err(err) => {
            assert!(false, "{}", err);
            loop {}
        }
    }
}

fn assert_invalid(cfg: TriodeConfig, expected: TriodeDspError, keyword: &str) {
    let res = TubeTriodeWaveshaperDsp::new(cfg);
    assert!(res.is_err());
    if let Err(actual) = res {
        assert_eq!(actual, expected);
        let mut text = FixedTextBuffer::new();
        let _ = write!(&mut text, "{}", actual);
        assert!(text.as_str().contains(keyword));
    }
}

#[test]
fn elementary_math_approximations_accuracy() {
    assert!(abs_val(sqrt_approx_f64(2.0) - 1.4142135623730951) < 1.0e-12);
    assert!(abs_val(sqrt_approx_f64(144.0) - 12.0) < 1.0e-12);
    assert_eq!(sqrt_approx_f64(-3.0), 0.0);

    assert!(abs_val(exp_approx_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_val(exp_approx_f64(1.0) - 2.718281828459045) < 1.0e-10);
    assert!(abs_val(exp_approx_f64(-2.5) - 0.0820849986238988) < 1.0e-10);

    assert!(abs_val(ln_approx_f64(1.0)) < 1.0e-12);
    assert!(abs_val(ln_approx_f64(2.718281828459045) - 1.0) < 1.0e-10);
    assert!(abs_val(ln_approx_f64(10.0) - 2.302585092994046) < 1.0e-10);

    assert!(abs_val(tanh_approx_f64(0.0)) < 1.0e-12);
    assert!(abs_val(tanh_approx_f64(1.0) - 0.7615941559557649) < 1.0e-10);
    assert!(abs_val(tanh_approx_f64(-1.0) + 0.7615941559557649) < 1.0e-10);
    assert_eq!(tanh_approx_f64(30.0), 1.0);
    assert_eq!(tanh_approx_f64(-30.0), -1.0);

    assert!(abs_val(ln_cosh_approx_f64(0.0)) < 1.0e-12);
    assert!(abs_val(ln_cosh_approx_f64(1.0) - 0.4337808304830271) < 1.0e-9);
    assert!(abs_val(ln_cosh_approx_f64(-1.0) - ln_cosh_approx_f64(1.0)) < 1.0e-12);

    assert!(abs_val(db_to_linear_f64(6.020599913279624) - 2.0) < 1.0e-8);
    assert!(abs_val(linear_to_db_f64(0.5) + 6.020599913279624) < 1.0e-8);
    assert!(abs_val(sine_probe(0.25 * TAU_F64) - 1.0) < 1.0e-11);
    assert!(abs_val(cosine_probe(0.0) - 1.0) < 1.0e-11);
}

#[test]
fn config_validation_and_chinese_error_messages() {
    use TriodeDspError as E;
    let b = TriodeConfig::default();
    let chk = |mut c: TriodeConfig, f: fn(&mut TriodeConfig), e: E, k: &str| {
        f(&mut c);
        assert_invalid(c, e, k);
    };
    chk(
        b,
        |c| c.sample_rate_hz = 1_000.0,
        E::InvalidSampleRate,
        "采样率",
    );
    chk(b, |c| c.drive_db = 72.0, E::InvalidDriveDb, "驱动增益");
    chk(
        b,
        |c| c.static_bias = 0.99,
        E::InvalidStaticBias,
        "静态阴极偏置",
    );
    chk(b, |c| c.asymmetry = -0.1, E::InvalidAsymmetry, "栅流非对称");
    chk(
        b,
        |c| c.bias_drift_depth = 1.5,
        E::InvalidBiasDriftDepth,
        "动态偏置漂移",
    );
    chk(
        b,
        |c| c.bias_attack_ms = 0.01,
        E::InvalidBiasTimeConstant,
        "阴极偏置时间常数",
    );
    chk(b, |c| c.sag_depth = 1.2, E::InvalidSagDepth, "电源电压下陷");
    chk(
        b,
        |c| c.sag_release_ms = 9_000.0,
        E::InvalidSagTimeConstant,
        "电源下陷时间常数",
    );
    chk(
        b,
        |c| c.min_rail_ratio = 0.1,
        E::InvalidSagRailFloor,
        "高压轨",
    );
    chk(
        b,
        |c| c.dc_blocker_hz = 240.0,
        E::InvalidDcBlockerFrequency,
        "隔直高通",
    );
    chk(
        b,
        |c| c.auto_gain_strength = 2.0,
        E::InvalidAutoGainStrength,
        "自动电平补偿强度",
    );
    chk(
        b,
        |c| c.auto_gain_smoothing_ms = 0.0,
        E::InvalidAutoGainSmoothing,
        "自动电平补偿平滑",
    );
    chk(
        b,
        |c| c.output_trim_db = 36.0,
        E::InvalidOutputTrimDb,
        "输出微调",
    );
    chk(b, |c| c.wet_mix = -0.2, E::InvalidWetMix, "干湿混合");
}

#[test]
fn asymmetric_triode_produces_strong_even_and_odd_harmonics() {
    let sr = 48_000.0;
    let freq = 400.0;
    let mut cfg = TriodeConfig::preset_12ax7(sr);
    cfg.drive_db = 16.0;
    cfg.asymmetry = 0.85;
    cfg.static_bias = 0.22;
    cfg.bias_drift_depth = 0.0;
    cfg.sag_depth = 0.0;
    cfg.auto_gain_enabled = false;

    let mut dsp = make_processor(cfg);
    feed_sine(&mut dsp, sr, freq, 0.55, 0, 2048);
    let mut captured = [0.0_f64; 2048];
    capture_sine(&mut dsp, sr, freq, 0.55, 2048, &mut captured);

    let h1 = goertzel_magnitude(&captured, sr, freq);
    let h2 = goertzel_magnitude(&captured, sr, freq * 2.0);
    let h3 = goertzel_magnitude(&captured, sr, freq * 3.0);
    assert!(h1 > 0.2 && h2 / h1 > 0.03 && h3 / h1 > 0.02);

    let pos_out = dsp.static_transfer_sample(0.6);
    let neg_out = dsp.static_transfer_sample(-0.6);
    assert!(abs_val(abs_val(pos_out) - abs_val(neg_out)) > 0.05);
}

#[test]
fn first_order_adaa_suppresses_high_frequency_aliasing() {
    let sr = 48_000.0;
    let freq = 11_137.0;
    let mut cfg_off = TriodeConfig::preset_12ax7(sr);
    cfg_off.adaa_mode = AdaaMode::Disabled;
    cfg_off.drive_db = 24.0;
    cfg_off.asymmetry = 0.7;
    cfg_off.bias_drift_depth = 0.0;
    cfg_off.sag_depth = 0.0;
    cfg_off.auto_gain_enabled = false;

    let mut cfg_on = cfg_off;
    cfg_on.adaa_mode = AdaaMode::FirstOrder;

    let mut dsp_off = make_processor(cfg_off);
    let mut dsp_on = make_processor(cfg_on);
    feed_sine(&mut dsp_off, sr, freq, 0.75, 0, 1024);
    feed_sine(&mut dsp_on, sr, freq, 0.75, 0, 1024);

    let mut buf_off = [0.0_f64; 2048];
    let mut buf_on = [0.0_f64; 2048];
    capture_sine(&mut dsp_off, sr, freq, 0.75, 1024, &mut buf_off);
    capture_sine(&mut dsp_on, sr, freq, 0.75, 1024, &mut buf_on);

    let alias_3rd = sr - 3.0 * freq;
    let alias_2nd = 2.0 * freq;
    let alias_off =
        goertzel_magnitude(&buf_off, sr, alias_3rd) + goertzel_magnitude(&buf_off, sr, alias_2nd);
    let alias_on =
        goertzel_magnitude(&buf_on, sr, alias_3rd) + goertzel_magnitude(&buf_on, sr, alias_2nd);
    assert!(alias_off > 0.01 && alias_on < alias_off * 0.75);
}

#[test]
fn adaa_epsilon_fallback_handles_constant_signal_cleanly() {
    let mut cfg = TriodeConfig::preset_6sn7(48_000.0);
    cfg.adaa_mode = AdaaMode::FirstOrder;
    cfg.bias_drift_depth = 0.0;
    cfg.sag_depth = 0.0;
    cfg.auto_gain_enabled = false;
    let mut dsp = make_processor(cfg);

    let mut idx = 0_usize;
    while idx < 128 {
        assert!(dsp.process_sample_f64(0.35).is_finite());
        idx += 1;
    }
    let telem = dsp.telemetry();
    assert_eq!(telem.adaa_fallback_count, 127);
    assert_eq!(telem.processed_samples, 128);
}

#[test]
fn cathode_bias_drifts_on_loud_burst_and_recovers_on_silence() {
    let mut cfg = TriodeConfig::preset_12ax7(48_000.0);
    cfg.drive_db = 18.0;
    cfg.bias_drift_depth = 0.85;
    cfg.bias_attack_ms = 2.0;
    cfg.bias_release_ms = 20.0;
    cfg.sag_depth = 0.0;

    let mut dsp = make_processor(cfg);
    feed_sine(&mut dsp, 48_000.0, 250.0, 0.85, 0, 2400);
    let peak_drift = dsp.telemetry().cathode_bias_shift;
    assert!(peak_drift < -0.15);

    let mut silent = 0_usize;
    while silent < 9600 {
        let _ = dsp.process_sample_f64(0.0);
        silent += 1;
    }
    assert!(abs_val(dsp.telemetry().cathode_bias_shift) < abs_val(peak_drift) * 0.05);
}

#[test]
fn power_supply_sag_droops_under_load_and_recovers() {
    let mut cfg = TriodeConfig::preset_300b(48_000.0);
    cfg.drive_db = 16.0;
    cfg.sag_depth = 0.65;
    cfg.sag_attack_ms = 5.0;
    cfg.sag_release_ms = 35.0;
    cfg.min_rail_ratio = 0.35;

    let mut dsp = make_processor(cfg);
    assert!(abs_val(dsp.telemetry().rail_voltage_ratio - 1.0) < 1.0e-12);

    feed_sine(&mut dsp, 48_000.0, 120.0, 0.9, 0, 4800);
    let loaded = dsp.telemetry();
    assert!(loaded.rail_voltage_ratio < 0.65 && loaded.rail_voltage_ratio >= cfg.min_rail_ratio);
    assert!(loaded.sag_db < -3.5);

    let mut idx = 0_usize;
    while idx < 14_400 {
        let _ = dsp.process_sample_f64(0.0);
        idx += 1;
    }
    let recovered = dsp.telemetry();
    assert!(recovered.rail_voltage_ratio > 0.97 && recovered.sag_db > -0.3);
}

#[test]
fn dc_blocker_eliminates_asymmetric_dc_offset() {
    let mut cfg = TriodeConfig::preset_12ax7(48_000.0);
    cfg.drive_db = 20.0;
    cfg.static_bias = 0.35;
    cfg.asymmetry = 1.0;
    cfg.dc_blocker_hz = 20.0;
    cfg.auto_gain_enabled = false;

    let mut dsp = make_processor(cfg);
    feed_sine(&mut dsp, 48_000.0, 300.0, 0.6, 0, 16_000);
    let mut block = [0.0_f64; 1600];
    capture_sine(&mut dsp, 48_000.0, 300.0, 0.6, 16_000, &mut block);
    assert!(abs_val(compute_mean(&block)) < 0.005);
}

#[test]
fn auto_gain_keeps_output_level_matched_across_drive_settings() {
    let sr = 48_000.0;
    let mut cfg_low = TriodeConfig::preset_6sn7(sr);
    cfg_low.drive_db = 0.0;
    cfg_low.auto_gain_enabled = true;
    cfg_low.auto_gain_strength = 1.0;
    cfg_low.auto_gain_smoothing_ms = 40.0;

    let mut cfg_high = cfg_low;
    cfg_high.drive_db = 22.0;

    let mut dsp_low = make_processor(cfg_low);
    let mut dsp_high = make_processor(cfg_high);
    feed_sine(&mut dsp_low, sr, 220.0, 0.25, 0, 19_200);
    feed_sine(&mut dsp_high, sr, 220.0, 0.25, 0, 19_200);

    let mut out_low = [0.0_f64; 2048];
    let mut out_high = [0.0_f64; 2048];
    let mut in_ref = [0.0_f64; 2048];
    let mut idx = 0_usize;
    while idx < 2048 {
        let x = 0.25 * sine_probe(TAU_F64 * 220.0 * ((19_200 + idx) as f64) / sr);
        in_ref[idx] = x;
        out_low[idx] = dsp_low.process_sample_f64(x);
        out_high[idx] = dsp_high.process_sample_f64(x);
        idx += 1;
    }

    let rms_in = compute_rms(&in_ref);
    assert!(abs_val(linear_to_db_f64(compute_rms(&out_low) / rms_in)) < 1.2);
    assert!(abs_val(linear_to_db_f64(compute_rms(&out_high) / rms_in)) < 1.2);
    assert!(dsp_high.telemetry().auto_gain_db < dsp_low.telemetry().auto_gain_db);
}

#[test]
fn stereo_shared_power_supply_couples_sag_between_channels() {
    let mut cfg = TriodeConfig::preset_300b(48_000.0);
    cfg.drive_db = 16.0;
    cfg.sag_depth = 0.7;
    cfg.sag_attack_ms = 4.0;
    cfg.sag_release_ms = 50.0;
    cfg.auto_gain_enabled = false;

    let mut stereo = make_stereo(cfg);
    let mut left_buf = [0.0_f64; 1024];
    let mut right_buf = [0.0_f64; 1024];
    let mut idx = 0_usize;
    while idx < 1024 {
        let t = (idx as f64) / 48_000.0;
        left_buf[idx] = 0.9 * sine_probe(TAU_F64 * 150.0 * t);
        right_buf[idx] = 0.1 * sine_probe(TAU_F64 * 500.0 * t);
        idx += 1;
    }

    assert!(
        stereo
            .process_stereo_block_f64(&mut left_buf, &mut right_buf)
            .is_ok()
    );

    let telem = stereo.telemetry();
    assert!(telem.shared_rail_voltage_ratio < 0.72);
    assert!(abs_val(telem.left.rail_voltage_ratio - telem.shared_rail_voltage_ratio) < 1.0e-12);
    assert!(abs_val(telem.right.rail_voltage_ratio - telem.shared_rail_voltage_ratio) < 1.0e-12);

    let mut short_right = [0.0_f64; 512];
    assert_eq!(
        stereo.process_stereo_block_f64(&mut left_buf, &mut short_right),
        Err(TriodeDspError::StereoLengthMismatch)
    );
}

#[test]
fn nan_inf_denormal_resilience_and_reset_determinism() {
    let cfg = TriodeConfig::preset_12ax7(48_000.0);
    let mut dsp_a = make_processor(cfg);
    let mut dsp_b = make_processor(cfg);

    for &x in &[
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-32,
        -1.0e-35,
    ] {
        assert!(dsp_a.process_sample_f64(x).is_finite());
    }

    dsp_a.reset();
    let mut buf_a = [0.0_f32; 256];
    let mut buf_b = [0.0_f32; 256];
    let mut idx = 0_usize;
    while idx < 256 {
        let x = (0.4 * sine_probe(TAU_F64 * 440.0 * (idx as f64) / 48_000.0)) as f32;
        buf_a[idx] = x;
        buf_b[idx] = x;
        idx += 1;
    }

    dsp_a.process_block_f32(&mut buf_a);
    dsp_b.process_block_f32(&mut buf_b);

    let mut check = 0_usize;
    while check < 256 {
        assert_eq!(buf_a[check].to_bits(), buf_b[check].to_bits());
        check += 1;
    }
}

#[test]
fn wet_mix_zero_bypasses_signal_and_presets_differ() {
    let mut cfg_bypass = TriodeConfig::preset_12ax7(48_000.0);
    cfg_bypass.wet_mix = 0.0;
    cfg_bypass.output_trim_db = 0.0;
    let mut dsp_bypass = make_processor(cfg_bypass);

    let mut idx = 0_usize;
    while idx < 128 {
        let x = 0.33 * sine_probe(TAU_F64 * 330.0 * (idx as f64) / 48_000.0);
        assert!(abs_val(dsp_bypass.process_sample_f64(x) - x) < 1.0e-12);
        idx += 1;
    }

    let p12 = make_processor(TriodeConfig::preset_12ax7(48_000.0));
    let p6s = make_processor(TriodeConfig::preset_6sn7(48_000.0));
    let p300 = make_processor(TriodeConfig::preset_300b(48_000.0));

    assert_eq!(p12.config().model, TriodeModel::Triode12Ax7);
    assert_eq!(p6s.config().model, TriodeModel::Triode6Sn7);
    assert_eq!(p300.config().model, TriodeModel::Triode300B);

    let y12 = p12.static_transfer_sample(0.5);
    let y6s = p6s.static_transfer_sample(0.5);
    let y300 = p300.static_transfer_sample(0.5);
    assert!(abs_val(y12 - y6s) > 0.01 && abs_val(y12 - y300) > 0.005);
}

#[test]
fn set_config_updates_parameters_and_f32_stereo_block_works() {
    let cfg = TriodeConfig::preset_6sn7(44_100.0);
    let mut mono = make_processor(cfg);
    let mut next_cfg = TriodeConfig::preset_300b(44_100.0);
    next_cfg.drive_db = 14.0;
    assert!(mono.set_config(next_cfg).is_ok());
    assert_eq!(mono.config().model, TriodeModel::Triode300B);

    let mut bad_cfg = next_cfg;
    bad_cfg.sample_rate_hz = f64::NAN;
    assert_eq!(
        mono.set_config(bad_cfg),
        Err(TriodeDspError::InvalidSampleRate)
    );
    assert_eq!(mono.config().sample_rate_hz, 44_100.0);

    let mut stereo = make_stereo(next_cfg);
    let mut l = [0.2_f32; 64];
    let mut r = [-0.2_f32; 64];
    assert!(stereo.process_stereo_block_f32(&mut l, &mut r).is_ok());
    assert!(stereo.set_config(cfg).is_ok());
    assert_eq!(stereo.config().model, TriodeModel::Triode6Sn7);
    stereo.reset();
    assert_eq!(stereo.telemetry().left.processed_samples, 0);
}
