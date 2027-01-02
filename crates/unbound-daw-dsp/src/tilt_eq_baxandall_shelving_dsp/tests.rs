use super::*;
use core::fmt::Write;

struct StackTextBuf {
    data: [u8; 256],
    len: usize,
}

impl StackTextBuf {
    fn new() -> Self {
        Self {
            data: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for StackTextBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len().saturating_sub(self.len);
        let copy_len = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        for idx in 0..copy_len {
            self.data[self.len + idx] = bytes[idx];
        }
        self.len += copy_len;
        Ok(())
    }
}

fn format_error_zh(err: &TiltBaxandallError) -> StackTextBuf {
    let mut buf = StackTextBuf::new();
    let _ = write!(&mut buf, "{}", err);
    buf
}

fn contains_cjk(text: &str) -> bool {
    for ch in text.chars() {
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code) {
            return true;
        }
    }
    false
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tolerance,
        "数值超出容差：实际={}，期望={}，误差={}，容差={}",
        actual,
        expected,
        diff,
        tolerance
    );
}

fn must_ok<T>(res: Result<T, TiltBaxandallError>, fallback: T) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外返回错误：{}", e);
            fallback
        }
    }
}

fn must_err<T>(res: Result<T, TiltBaxandallError>) -> TiltBaxandallError {
    match res {
        Err(e) => e,
        Ok(_) => {
            assert!(false, "预期返回校验错误，但返回了成功");
            TiltBaxandallError::InvalidChannelIndex { index: 99 }
        }
    }
}

#[test]
fn test_core_math_primitives_accuracy() {
    assert_near(sqrt_f64(2.0), 1.4142135623730951, 1.0e-12);
    assert_near(sqrt_f64(9.0), 3.0, 1.0e-12);
    assert_near(sqrt_f64(0.25), 0.5, 1.0e-12);
    assert_near(sqrt_f64(-4.0), 0.0, 1.0e-12);

    assert_near(sin_f64(0.0), 0.0, 1.0e-12);
    assert_near(cos_f64(0.0), 1.0, 1.0e-12);
    assert_near(sin_f64(HALF_PI), 1.0, 1.0e-12);
    assert_near(cos_f64(HALF_PI), 0.0, 1.0e-12);
    assert_near(sin_f64(PI), 0.0, 1.0e-12);
    assert_near(cos_f64(PI), -1.0, 1.0e-12);
    assert_near(tan_f64(QUARTER_PI), 1.0, 1.0e-12);
    assert_near(sin_f64(7.0 * TAU + HALF_PI), 1.0, 1.0e-10);

    assert_near(exp_f64(0.0), 1.0, 1.0e-12);
    assert_near(exp_f64(1.0), 2.718281828459045, 1.0e-12);
    assert_near(exp_f64(-1.0), 0.36787944117144233, 1.0e-12);
    assert_near(ln_f64(1.0), 0.0, 1.0e-12);
    assert_near(ln_f64(2.0), LN_2, 1.0e-12);
    assert_near(ln_f64(10.0), LN_10, 1.0e-12);
    assert_near(log10_f64(1000.0), 3.0, 1.0e-11);
    assert_near(pow_f64(10.0, 0.3), 1.9952623149688795, 1.0e-10);

    assert_near(db_to_linear(0.0), 1.0, 1.0e-12);
    assert_near(db_to_linear(6.020599913279624), 2.0, 1.0e-9);
    assert_near(db_to_linear(-6.020599913279624), 0.5, 1.0e-9);
    assert_near(linear_to_db(2.0), 6.020599913279624, 1.0e-9);
    assert_near(atan2_f64(1.0, 1.0), QUARTER_PI, 1.0e-11);
    assert_near(atan2_f64(1.0, -1.0), 3.0 * QUARTER_PI, 1.0e-11);
    assert_near(floor_f64(-1.2), -2.0, 1.0e-12);
    assert_near(floor_f64(2.8), 2.0, 1.0e-12);
    assert_near(flush_denormal_f64(1.0e-30), 0.0, 1.0e-35);
}

#[test]
fn test_complementary_tilt_pivot_and_symmetry() {
    let sr = 48_000.0;
    let mut cfg = TiltBaxandallConfig::default_mastering(sr);
    cfg.primary_channel.tilt.pivot_hz = 1_000.0;
    cfg.primary_channel.tilt.tilt_db = 6.0;
    cfg.primary_channel.tilt.slope_q = 0.55;
    cfg.primary_channel.tilt.topology = TiltTopology::ComplementaryDualShelf;
    cfg.primary_channel.baxandall.low_enabled = false;
    cfg.primary_channel.baxandall.high_enabled = false;

    let proc_pos = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "创建正向倾斜处理器失败：{}", e);
            return;
        }
    };
    assert!(proc_pos.verify_all_sections_stable());

    let pivot_db = must_ok(
        proc_pos.eval_channel_response(0, 1_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let low_db = must_ok(
        proc_pos.eval_channel_response(0, 30.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let high_db = must_ok(
        proc_pos.eval_channel_response(0, 16_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(pivot_db, 0.0, 0.02);
    assert_near(low_db, -3.0, 0.20);
    assert_near(high_db, 3.0, 0.25);

    let mut cfg_neg = cfg;
    cfg_neg.primary_channel.tilt.tilt_db = -6.0;
    let proc_neg = match TiltBaxandallProcessor::new(cfg_neg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let neg_low = must_ok(
        proc_neg.eval_channel_response(0, 30.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let neg_pivot = must_ok(
        proc_neg.eval_channel_response(0, 1_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let neg_high = must_ok(
        proc_neg.eval_channel_response(0, 16_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(neg_pivot, 0.0, 0.02);
    assert_near(neg_low, -low_db, 0.02);
    assert_near(neg_high, -high_db, 0.02);

    let mut probe = proc_pos;
    let td_low = must_ok(probe.measure_sine_gain_db(0, 60.0, 2_400, 4_800), 0.0);
    let td_pivot = must_ok(probe.measure_sine_gain_db(0, 1_000.0, 1_200, 2_400), 0.0);
    let td_high = must_ok(probe.measure_sine_gain_db(0, 12_000.0, 1_200, 2_400), 0.0);
    let an_low = must_ok(
        proc_pos.eval_channel_response(0, 60.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let an_high = must_ok(
        proc_pos.eval_channel_response(0, 12_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(td_low, an_low, 0.12);
    assert_near(td_pivot, 0.0, 0.08);
    assert_near(td_high, an_high, 0.12);
}

#[test]
fn test_all_tilt_topologies_and_pivot_relocation() {
    let sr = 48_000.0;
    let topologies = [
        TiltTopology::ComplementaryDualShelf,
        TiltTopology::SymmetricBilinearPivot,
        TiltTopology::MasteringGentleTilt,
    ];
    let pivots = [320.0, 1_000.0, 3_200.0];
    for topology in topologies {
        for pivot in pivots {
            let mut cfg = TiltBaxandallConfig::default_mastering(sr);
            cfg.primary_channel.tilt.topology = topology;
            cfg.primary_channel.tilt.pivot_hz = pivot;
            cfg.primary_channel.tilt.tilt_db = 8.0;
            cfg.primary_channel.baxandall.low_enabled = false;
            cfg.primary_channel.baxandall.high_enabled = false;
            let proc_inst = match TiltBaxandallProcessor::new(cfg) {
                Ok(p) => p,
                Err(_) => return,
            };
            assert!(proc_inst.verify_all_sections_stable());
            let at_pivot = must_ok(
                proc_inst.eval_channel_response(0, pivot),
                ComplexResponse::unity(),
            )
            .magnitude_db;
            assert_near(at_pivot, 0.0, 0.03);
            let freqs = [40.0, 120.0, 400.0, 1_200.0, 4_000.0, 12_000.0];
            let curve = must_ok(proc_inst.sample_magnitude_curve_db(0, &freqs), [0.0; 6]);
            for idx in 1..curve.len() {
                assert!(
                    curve[idx] > curve[idx - 1],
                    "正向倾斜频响必须严格单调递增：idx={}，前={}，后={}",
                    idx,
                    curve[idx - 1],
                    curve[idx]
                );
            }
        }
    }
}

#[test]
fn test_baxandall_gentle_shelving_and_superposition() {
    let sr = 96_000.0;
    let mut cfg = TiltBaxandallConfig::default_mastering(sr);
    cfg.primary_channel.tilt.enabled = false;
    cfg.primary_channel.baxandall.low_freq_hz = 120.0;
    cfg.primary_channel.baxandall.low_gain_db = 5.0;
    cfg.primary_channel.baxandall.low_q = 0.55;
    cfg.primary_channel.baxandall.high_freq_hz = 8_000.0;
    cfg.primary_channel.baxandall.high_gain_db = -4.0;
    cfg.primary_channel.baxandall.high_q = 0.55;
    cfg.primary_channel.baxandall.curve_profile = BaxandallCurveProfile::ClassicGentle;

    let proc_bax = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(proc_bax.verify_all_sections_stable());

    let low_25 = must_ok(
        proc_bax.eval_channel_response(0, 25.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let mid_1k = must_ok(
        proc_bax.eval_channel_response(0, 1_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let high_28k = must_ok(
        proc_bax.eval_channel_response(0, 28_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(low_25, 5.0, 0.35);
    assert!(low_25 <= 5.05);
    assert!(abs_f64(mid_1k) < 0.75);
    assert_near(high_28k, -4.0, 0.45);
    assert!(high_28k >= -4.05);

    let mut cfg_combined = cfg;
    cfg_combined.primary_channel.tilt.enabled = true;
    cfg_combined.primary_channel.tilt.pivot_hz = 1_000.0;
    cfg_combined.primary_channel.tilt.tilt_db = 4.0;
    let proc_comb = match TiltBaxandallProcessor::new(cfg_combined) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut cfg_tilt = cfg_combined;
    cfg_tilt.primary_channel.baxandall.low_enabled = false;
    cfg_tilt.primary_channel.baxandall.high_enabled = false;
    let proc_tilt = match TiltBaxandallProcessor::new(cfg_tilt) {
        Ok(p) => p,
        Err(_) => return,
    };

    for freq in [40.0, 250.0, 1_000.0, 4_000.0, 16_000.0] {
        let b_db = must_ok(
            proc_bax.eval_channel_response(0, freq),
            ComplexResponse::unity(),
        )
        .magnitude_db;
        let t_db = must_ok(
            proc_tilt.eval_channel_response(0, freq),
            ComplexResponse::unity(),
        )
        .magnitude_db;
        let c_db = must_ok(
            proc_comb.eval_channel_response(0, freq),
            ComplexResponse::unity(),
        )
        .magnitude_db;
        assert_near(c_db, b_db + t_db, 1.0e-6);
    }

    let mut probe_comb = proc_comb;
    let td_200 = must_ok(probe_comb.measure_sine_gain_db(0, 200.0, 2_400, 4_800), 0.0);
    let an_200 = must_ok(
        proc_comb.eval_channel_response(0, 200.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(td_200, an_200, 0.12);
}

#[test]
fn test_stereo_linked_dual_mono_and_mid_side_modes() {
    let sr = 48_000.0;
    let mut cfg = TiltBaxandallConfig::default_mastering(sr);
    cfg.routing_mode = StereoRoutingMode::MidSide;
    cfg.primary_channel.tilt.pivot_hz = 1_000.0;
    cfg.primary_channel.tilt.tilt_db = -6.0;
    cfg.secondary_channel.tilt.pivot_hz = 1_000.0;
    cfg.secondary_channel.tilt.tilt_db = 6.0;

    let mut proc_ms = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mid_high = must_ok(proc_ms.measure_sine_gain_db(0, 10_000.0, 1_200, 2_400), 0.0);
    let side_high = must_ok(proc_ms.measure_sine_gain_db(1, 10_000.0, 1_200, 2_400), 0.0);
    assert!(mid_high < -2.0);
    assert!(side_high > 2.0);
    assert_near(mid_high + side_high, 0.0, 0.15);

    let mut unity_ms = TiltBaxandallConfig::default_mastering(sr);
    unity_ms.routing_mode = StereoRoutingMode::MidSide;
    let mut proc_unity = match TiltBaxandallProcessor::new(unity_ms) {
        Ok(p) => p,
        Err(_) => return,
    };
    let (out_l, out_r) = proc_unity.process_frame_f64(0.625, -0.375);
    assert_near(out_l, 0.625, 1.0e-12);
    assert_near(out_r, -0.375, 1.0e-12);

    let mut cfg_dm = cfg;
    cfg_dm.routing_mode = StereoRoutingMode::DualMono;
    let proc_dm = match TiltBaxandallProcessor::new(cfg_dm) {
        Ok(p) => p,
        Err(_) => return,
    };
    let l_span = must_ok(
        proc_dm.compute_spectral_tilt_span_db(0, 40.0, 14_000.0),
        0.0,
    );
    let r_span = must_ok(
        proc_dm.compute_spectral_tilt_span_db(1, 40.0, 14_000.0),
        0.0,
    );
    assert!(l_span < -4.0);
    assert!(r_span > 4.0);

    let mut cfg_link = cfg;
    cfg_link.routing_mode = StereoRoutingMode::StereoLinked;
    let proc_link = match TiltBaxandallProcessor::new(cfg_link) {
        Ok(p) => p,
        Err(_) => return,
    };
    let link_l = must_ok(
        proc_link.eval_channel_response(0, 8_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    let link_r = must_ok(
        proc_link.eval_channel_response(1, 8_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(link_l, link_r, 1.0e-12);
}

#[test]
fn test_zipper_free_coefficient_smoothing_and_bypass_blend() {
    let sr = 48_000.0;
    let mut cfg = TiltBaxandallConfig::default_mastering(sr);
    cfg.smoothing_time_ms = 20.0;
    cfg.primary_channel.tilt.pivot_hz = 1_000.0;
    cfg.primary_channel.tilt.tilt_db = -9.0;

    let mut proc_smooth = match TiltBaxandallProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let w = TAU * 440.0 / sr;
    let mut prev_out = 0.0;
    for n in 0..1_000 {
        let s = 0.35 * sin_f64(w * (n as f64));
        let (out_l, _) = proc_smooth.process_frame_f64(s, s);
        prev_out = out_l;
    }

    assert!(proc_smooth.set_tilt_db(0, 9.0).is_ok());
    assert!(proc_smooth.is_smoothing());

    let mut max_step_delta = 0.0;
    for step in 0..20_000 {
        let s = 0.35 * sin_f64(w * ((1_000 + step) as f64));
        let (out_l, out_r) = proc_smooth.process_frame_f64(s, s);
        assert!(out_l.is_finite() && out_r.is_finite());
        let delta = abs_f64(out_l - prev_out);
        if delta > max_step_delta {
            max_step_delta = delta;
        }
        prev_out = out_l;
        if step % 256 == 0 {
            assert!(proc_smooth.verify_all_sections_stable());
        }
    }
    assert!(
        max_step_delta < 0.08,
        "系数平滑过渡出现过大瞬态跳变：{}",
        max_step_delta
    );
    assert!(!proc_smooth.is_smoothing());

    let mut cfg_mix = proc_smooth.config();
    cfg_mix.wet_dry_mix = 0.0;
    assert!(proc_smooth.update_config(cfg_mix).is_ok());
    proc_smooth.snap_parameters();
    let (dry_l, dry_r) = proc_smooth.process_frame_f64(0.5, -0.25);
    assert_near(dry_l, 0.5, 1.0e-12);
    assert_near(dry_r, -0.25, 1.0e-12);

    let mut cfg_bypass = proc_smooth.config();
    cfg_bypass.wet_dry_mix = 1.0;
    cfg_bypass.primary_channel.bypass = true;
    assert!(proc_smooth.update_config(cfg_bypass).is_ok());
    proc_smooth.snap_parameters();
    let bypass_db = must_ok(
        proc_smooth.eval_channel_response(0, 10_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert_near(bypass_db, 0.0, 1.0e-9);
}

#[test]
fn test_block_processing_dc_blocker_presets_and_meters() {
    let sr = 48_000.0;
    let preset = TiltBaxandallConfig::mid_side_air_widener(sr);
    assert!(preset.validate().is_ok());
    let proc_p = match TiltBaxandallProcessor::new(preset) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(proc_p.verify_all_sections_stable());
    let mid_span = must_ok(proc_p.compute_spectral_tilt_span_db(0, 40.0, 14_000.0), 0.0);
    let side_span = must_ok(proc_p.compute_spectral_tilt_span_db(1, 40.0, 14_000.0), 0.0);
    assert!(mid_span < 0.0);
    assert!(side_span > 3.0);

    let mut cfg_dc = TiltBaxandallConfig::default_mastering(sr);
    cfg_dc.dc_block_enabled = true;
    let mut proc_dc = match TiltBaxandallProcessor::new(cfg_dc) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut left_buf = [0.0f32; 512];
    let mut right_buf = [0.0f32; 512];
    for _ in 0..30 {
        left_buf.fill(0.5);
        right_buf.fill(0.5);
        assert!(
            proc_dc
                .process_block_f32(&mut left_buf, &mut right_buf)
                .is_ok()
        );
    }
    assert!(abs_f64(left_buf[511] as f64) < 0.02);

    let mut interleaved = [0.25f32, -0.25, 0.5, -0.5, 0.1, -0.1];
    assert!(proc_dc.process_interleaved_f32(&mut interleaved).is_ok());
    let meter = proc_dc.meter_snapshot();
    assert_eq!(meter.processed_frames, 30 * 512 + 3);
    assert!(meter.left_peak_linear > 0.0);
    assert!(meter.right_peak_linear > 0.0);
    proc_dc.reset_meters();
    assert_eq!(proc_dc.meter_snapshot().processed_frames, 0);

    let mut cfg_agc = TiltBaxandallConfig::default_mastering(sr);
    cfg_agc.auto_gain_compensation = true;
    cfg_agc.primary_channel.tilt.enabled = false;
    cfg_agc.primary_channel.baxandall.low_gain_db = 8.0;
    cfg_agc.primary_channel.baxandall.high_gain_db = 5.0;
    let proc_agc = match TiltBaxandallProcessor::new(cfg_agc) {
        Ok(p) => p,
        Err(_) => return,
    };
    let agc_mid = must_ok(
        proc_agc.eval_channel_response(0, 1_000.0),
        ComplexResponse::unity(),
    )
    .magnitude_db;
    assert!(agc_mid < -1.0);
}

#[test]
fn test_validation_and_simplified_chinese_error_messages() {
    let sr = 48_000.0;
    let mut proc_ok = match TiltBaxandallProcessor::new(TiltBaxandallConfig::default_mastering(sr))
    {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut bad_sr = TiltBaxandallConfig::default_mastering(2_000.0);
    let e1 = must_err(TiltBaxandallProcessor::new(bad_sr));
    bad_sr.sample_rate_hz = f64::NAN;
    let e2 = must_err(TiltBaxandallProcessor::new(bad_sr));

    let mut bad_pivot = TiltBaxandallConfig::default_mastering(sr);
    bad_pivot.primary_channel.tilt.pivot_hz = 20.0;
    let e3 = must_err(TiltBaxandallProcessor::new(bad_pivot));

    let e4 = must_err(proc_ok.set_tilt_db(0, 24.0));

    let mut bad_slope = TiltBaxandallConfig::default_mastering(sr);
    bad_slope.primary_channel.tilt.slope_q = 2.5;
    let e5 = must_err(TiltBaxandallProcessor::new(bad_slope));

    let mut bad_low_f = TiltBaxandallConfig::default_mastering(sr);
    bad_low_f.primary_channel.baxandall.low_freq_hz = 5.0;
    let e6 = must_err(TiltBaxandallProcessor::new(bad_low_f));

    let e7 = must_err(proc_ok.set_baxandall_gains(0, 18.0, 0.0));

    let mut bad_q = TiltBaxandallConfig::default_mastering(sr);
    bad_q.primary_channel.baxandall.high_q = 0.05;
    let e8 = must_err(TiltBaxandallProcessor::new(bad_q));

    let mut bad_trim = TiltBaxandallConfig::default_mastering(sr);
    bad_trim.primary_channel.output_trim_db = 40.0;
    let e9 = must_err(TiltBaxandallProcessor::new(bad_trim));

    let mut bad_smooth = TiltBaxandallConfig::default_mastering(sr);
    bad_smooth.smoothing_time_ms = -5.0;
    let e10 = must_err(TiltBaxandallProcessor::new(bad_smooth));

    let mut bad_mix = TiltBaxandallConfig::default_mastering(sr);
    bad_mix.wet_dry_mix = 1.5;
    let e11 = must_err(TiltBaxandallProcessor::new(bad_mix));

    let mut l_buf = [0.0f64; 4];
    let mut r_buf = [0.0f64; 3];
    let e12 = must_err(proc_ok.process_block_f64(&mut l_buf, &mut r_buf));

    let mut odd_buf = [0.0f32; 5];
    let e13 = must_err(proc_ok.process_interleaved_f32(&mut odd_buf));

    let e14 = must_err(proc_ok.set_tilt_db(2, 3.0));
    let e15 = must_err(proc_ok.eval_channel_response(0, 30_000.0));

    for err in [
        e1, e2, e3, e4, e5, e6, e7, e8, e9, e10, e11, e12, e13, e14, e15,
    ] {
        let formatted = format_error_zh(&err);
        let text = formatted.as_str();
        assert!(!text.is_empty());
        assert!(contains_cjk(text), "错误信息必须包含简体中文：{}", text);
    }

    assert!(contains_cjk(StereoRoutingMode::MidSide.label_zh()));
    assert!(contains_cjk(
        TiltTopology::SymmetricBilinearPivot.label_zh()
    ));
    assert!(contains_cjk(
        BaxandallCurveProfile::MasteringBroad.label_zh()
    ));
}
