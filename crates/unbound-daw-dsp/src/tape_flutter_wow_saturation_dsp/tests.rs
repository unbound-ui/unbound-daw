use core::fmt::Write;

use super::{
    DualSpeedTransportLfo, Lagrange4DelayLine, OnePoleSmoother, SaturationTopology, TapeDspError,
    TapeFlutterWowChannel, TapeFlutterWowConfig, TapeFlutterWowStereoProcessor, TapeHeadFilter,
    TapeSoftSaturator, TapeSpeedIps, abs_f32, analyze_tape_calibration, clamp_f32, cos_turns,
    db_to_linear, exp_approx, floor_f32, lagrange4_eval, linear_to_db, ln_approx, sanitize_sample,
    sin_turns, sqrt_approx, tanh_approx, wrap_phase_unit,
};

struct FixedStringBuf {
    bytes: [u8; 256],
    len: usize,
}

impl FixedStringBuf {
    fn new() -> Self {
        Self {
            bytes: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedStringBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < avail { src.len() } else { avail };
        let mut i = 0usize;
        while i < copy_len {
            self.bytes[self.len + i] = src[i];
            i += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn fill_sine_wave(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = amp * sin_turns((i as f32) * freq_hz / sample_rate_hz);
        i += 1;
    }
}

fn compute_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    let mut i = 0usize;
    while i < buf.len() {
        sum += buf[i] * buf[i];
        i += 1;
    }
    sqrt_approx(sum / (buf.len() as f32))
}

fn compute_dc_mean(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    let mut i = 0usize;
    while i < buf.len() {
        sum += buf[i];
        i += 1;
    }
    sum / (buf.len() as f32)
}

#[test]
fn math_primitives_accuracy_and_bounds() {
    assert!(abs_f32(sin_turns(0.0)) < 1.0e-5);
    assert!(abs_f32(sin_turns(0.25) - 1.0) < 1.0e-5);
    assert!(abs_f32(sin_turns(0.5)) < 1.0e-5);
    assert!(abs_f32(sin_turns(0.75) + 1.0) < 1.0e-5);
    assert!(abs_f32(cos_turns(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(cos_turns(0.5) + 1.0) < 1.0e-5);

    assert!(abs_f32(exp_approx(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(exp_approx(1.0) - core::f32::consts::E) < 1.0e-4);
    assert!(abs_f32(ln_approx(1.0)) < 1.0e-5);
    assert!(abs_f32(ln_approx(core::f32::consts::E) - 1.0) < 1.0e-4);

    assert!(abs_f32(sqrt_approx(9.0) - 3.0) < 1.0e-5);
    assert!(abs_f32(sqrt_approx(0.25) - 0.5) < 1.0e-5);
    assert_eq!(sqrt_approx(-2.0), 0.0);

    assert!(abs_f32(tanh_approx(0.0)) < 1.0e-6);
    assert!(tanh_approx(3.0) > 0.99 && tanh_approx(3.0) <= 1.0);
    assert!(tanh_approx(-3.0) < -0.99 && tanh_approx(-3.0) >= -1.0);

    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_linear(6.0206) - 2.0) < 2.0e-3);
    assert!(abs_f32(linear_to_db(2.0) - 6.0206) < 2.0e-2);
    assert_eq!(floor_f32(-1.2), -2.0);
    assert_eq!(floor_f32(2.9), 2.0);
    assert_eq!(clamp_f32(f32::NAN, -1.0, 1.0), -1.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
    assert!(abs_f32(wrap_phase_unit(-0.25) - 0.75) < 1.0e-6);
}

#[test]
fn config_validation_and_chinese_error_display() {
    let valid_15 = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    assert!(valid_15.validate().is_ok());
    let valid_30 = TapeFlutterWowConfig::preset_30ips_mastering(96000.0);
    assert!(valid_30.validate().is_ok());

    let mut bad_sr = valid_15;
    bad_sr.sample_rate_hz = 4000.0;
    assert_eq!(bad_sr.validate(), Err(TapeDspError::InvalidSampleRate));

    let mut bad_wow = valid_15;
    bad_wow.wow_rate_hz = 0.1;
    assert_eq!(bad_wow.validate(), Err(TapeDspError::InvalidWowRate));

    let mut bad_flutter = valid_15;
    bad_flutter.flutter_rate_hz = 15.0;
    assert_eq!(
        bad_flutter.validate(),
        Err(TapeDspError::InvalidFlutterRate)
    );

    let mut bad_wow_depth = valid_15;
    bad_wow_depth.wow_depth_ms = 9.0;
    assert_eq!(bad_wow_depth.validate(), Err(TapeDspError::InvalidWowDepth));

    let mut bad_flutter_depth = valid_15;
    bad_flutter_depth.flutter_depth_ms = -0.1;
    assert_eq!(
        bad_flutter_depth.validate(),
        Err(TapeDspError::InvalidFlutterDepth)
    );

    let mut bad_drive = valid_15;
    bad_drive.drive_db = 30.0;
    assert_eq!(bad_drive.validate(), Err(TapeDspError::InvalidDriveDb));

    let mut bad_cutoff = valid_15;
    bad_cutoff.head_hf_cutoff_hz = 1000.0;
    assert_eq!(bad_cutoff.validate(), Err(TapeDspError::InvalidCutoffHz));

    let mut bad_mix = valid_15;
    bad_mix.dry_wet_mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(TapeDspError::InvalidMix));

    let mut bad_trim = valid_15;
    bad_trim.output_trim_db = 18.0;
    assert_eq!(bad_trim.validate(), Err(TapeDspError::InvalidOutputTrimDb));

    let mut bad_spread = valid_15;
    bad_spread.stereo_phase_offset = 0.8;
    assert_eq!(
        bad_spread.validate(),
        Err(TapeDspError::InvalidStereoSpread)
    );

    let mut bad_bump = valid_15;
    bad_bump.head_bump_db = 9.0;
    assert_eq!(bad_bump.validate(), Err(TapeDspError::InvalidHeadBumpDb));

    let mut bad_drift = valid_15;
    bad_drift.drift_amount = -0.2;
    assert_eq!(bad_drift.validate(), Err(TapeDspError::InvalidDriftAmount));

    let mut bad_bias = valid_15;
    bad_bias.bias_asymmetry = 0.9;
    assert_eq!(bad_bias.validate(), Err(TapeDspError::InvalidBiasAsymmetry));

    let mut nan_cfg = valid_15;
    nan_cfg.drive_db = f32::NAN;
    assert_eq!(nan_cfg.validate(), Err(TapeDspError::NonFiniteParameter));

    let mut formatted = FixedStringBuf::new();
    let fmt_ok = write!(&mut formatted, "{}", TapeDspError::InvalidSampleRate).is_ok();
    assert!(fmt_ok);
    assert!(formatted.as_str().contains("采样率"));
    assert!(
        TapeDspError::NonFiniteParameter
            .message_zh()
            .contains("非有限")
    );
}

#[test]
fn lagrange4_cubic_exactness_and_delay_line() {
    let f = |x: f32| 0.25 * x * x * x - 0.5 * x * x + 1.25 * x - 0.4;
    let ym1 = f(-1.0);
    let y0 = f(0.0);
    let y1 = f(1.0);
    let y2 = f(2.0);

    let mut step = 0usize;
    while step <= 10 {
        let u = (step as f32) * 0.1;
        let expected = f(u);
        let actual = lagrange4_eval(ym1, y0, y1, y2, u);
        assert!(abs_f32(actual - expected) < 1.0e-5);
        step += 1;
    }

    let mut line = Lagrange4DelayLine::new();
    assert_eq!(line.capacity(), 4096);
    let mut t = 0usize;
    while t < 128 {
        line.push(t as f32);
        t += 1;
    }
    let delayed_exact = line.read_fractional(10.0);
    assert!(abs_f32(delayed_exact - 117.0) < 1.0e-4);
    let delayed_half = line.read_fractional(10.35);
    assert!(abs_f32(delayed_half - 116.65) < 1.0e-4);

    line.reset();
    assert_eq!(line.read_fractional(5.5), 0.0);
}

#[test]
fn dual_speed_lfo_bounds_and_stereo_phase_offset() {
    let mut cfg = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    cfg.wow_rate_hz = 0.8;
    cfg.wow_depth_ms = 2.0;
    cfg.flutter_rate_hz = 7.5;
    cfg.flutter_depth_ms = 0.5;
    cfg.drift_amount = 0.3;

    let mut lfo_l = DualSpeedTransportLfo::new(&cfg, 0.0, 0x1111_2222);
    let mut lfo_r = DualSpeedTransportLfo::new(&cfg, 0.25, 0x1111_2222);

    let mut min_delay = 1.0e9f32;
    let mut max_delay = 0.0f32;
    let mut max_abs_cents = 0.0f32;
    let mut diff_accum = 0.0f32;

    let mut n = 0usize;
    while n < 4800 {
        let fl = lfo_l.step();
        let fr = lfo_r.step();
        assert!(fl.delay_samples.is_finite());
        assert!(fl.pitch_deviation_cents.is_finite());
        if fl.total_delay_ms < min_delay {
            min_delay = fl.total_delay_ms;
        }
        if fl.total_delay_ms > max_delay {
            max_delay = fl.total_delay_ms;
        }
        let abs_c = abs_f32(fl.pitch_deviation_cents);
        if abs_c > max_abs_cents {
            max_abs_cents = abs_c;
        }
        diff_accum += abs_f32(fl.wow_ms - fr.wow_ms);
        n += 1;
    }

    assert!(max_delay > min_delay + 0.5);
    assert!(max_abs_cents > 0.1 && max_abs_cents < 200.0);
    assert!(diff_accum > 10.0);
    let (p_w, p_f) = lfo_l.phases();
    assert!((0.0..1.0).contains(&p_w));
    assert!((0.0..1.0).contains(&p_f));
}

#[test]
fn tape_head_filter_15ips_vs_30ips_hf_rolloff_and_head_bump() {
    let mut cfg_15 = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    cfg_15.head_hf_cutoff_hz = 14000.0;
    cfg_15.head_bump_db = 3.0;

    let mut cfg_30 = TapeFlutterWowConfig::preset_30ips_mastering(48000.0);
    cfg_30.head_hf_cutoff_hz = 18500.0;
    cfg_30.head_bump_db = 1.0;

    let filter_15 = TapeHeadFilter::new(&cfg_15);
    let filter_30 = TapeHeadFilter::new(&cfg_30);

    let hf_15_16k = filter_15.magnitude_response_db(16000.0);
    let hf_30_16k = filter_30.magnitude_response_db(16000.0);
    assert!(hf_15_16k < hf_30_16k - 1.5);
    assert!(hf_15_16k < -3.0);

    let bump_15_62hz = filter_15.magnitude_response_db(62.0);
    assert!(bump_15_62hz > 1.5);

    let mut f15_rt = TapeHeadFilter::new(&cfg_15);
    let mut low_sig = [0.0f32; 2048];
    let mut high_sig = [0.0f32; 2048];
    fill_sine_wave(&mut low_sig, 500.0, 48000.0, 0.5);
    fill_sine_wave(&mut high_sig, 16000.0, 48000.0, 0.5);

    let mut low_out = [0.0f32; 2048];
    let mut high_out = [0.0f32; 2048];
    let mut i = 0usize;
    while i < 2048 {
        low_out[i] = f15_rt.process_pre_head(low_sig[i]);
        i += 1;
    }
    f15_rt.reset();
    let mut j = 0usize;
    while j < 2048 {
        high_out[j] = f15_rt.process_pre_head(high_sig[j]);
        j += 1;
    }
    let rms_low = compute_rms(&low_out[512..]);
    let rms_high = compute_rms(&high_out[512..]);
    assert!(rms_high < rms_low * 0.5);
}

#[test]
fn soft_saturation_gain_compensation_and_topologies() {
    let topologies = [
        SaturationTopology::SymmetricSoftClip,
        SaturationTopology::AsymmetricTapeHysteresis,
        SaturationTopology::WarmTriodeTape,
    ];
    let mut t_idx = 0usize;
    while t_idx < topologies.len() {
        let topo = topologies[t_idx];
        let mut cfg_low = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
        cfg_low.saturation_topology = topo;
        cfg_low.drive_db = 0.0;
        cfg_low.auto_gain_comp = true;

        let mut cfg_high = cfg_low;
        cfg_high.drive_db = 16.0;

        let mut sat_low = TapeSoftSaturator::new(&cfg_low);
        let mut sat_high = TapeSoftSaturator::new(&cfg_high);
        assert!(sat_high.gain_comp_db() < sat_low.gain_comp_db() - 4.0);

        let mut buf_in = [0.0f32; 1024];
        let mut out_low = [0.0f32; 1024];
        let mut out_high = [0.0f32; 1024];
        fill_sine_wave(&mut buf_in, 440.0, 48000.0, 0.25);

        let mut limited_hits = 0u32;
        let mut i = 0usize;
        while i < 1024 {
            let (yl, _) = sat_low.process_sample(buf_in[i]);
            let (yh, lim) = sat_high.process_sample(buf_in[i]);
            out_low[i] = yl;
            out_high[i] = yh;
            if lim {
                limited_hits += 1;
            }
            i += 1;
        }
        assert!(limited_hits > 100);
        let rms_low = compute_rms(&out_low[256..]);
        let rms_high = compute_rms(&out_high[256..]);
        let ratio = rms_high / rms_low;
        assert!(ratio > 0.65 && ratio < 1.45);
        t_idx += 1;
    }
}

#[test]
fn dc_blocker_removes_asymmetric_saturation_offset() {
    let mut cfg = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    cfg.saturation_topology = SaturationTopology::AsymmetricTapeHysteresis;
    cfg.drive_db = 18.0;
    cfg.bias_asymmetry = 0.45;
    cfg.wow_depth_ms = 0.0;
    cfg.flutter_depth_ms = 0.0;

    let Ok(mut ch) = TapeFlutterWowChannel::new(cfg, 0.0, 0x4242_4242) else {
        assert!(false);
        return;
    };

    let mut input = [0.0f32; 4096];
    let mut output = [0.0f32; 4096];
    fill_sine_wave(&mut input, 330.0, 48000.0, 0.6);
    assert!(ch.process_block(&input, &mut output).is_ok());

    let dc_tail = abs_f32(compute_dc_mean(&output[2048..]));
    assert!(dc_tail < 0.02);
}

#[test]
fn stereo_processor_block_interleaved_and_reset_determinism() {
    let mut cfg = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    cfg.saturation_topology = SaturationTopology::WarmTriodeTape;
    cfg.drive_db = 10.5;
    cfg.dry_wet_mix = 0.85;

    let Ok(mut proc_a) = TapeFlutterWowStereoProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut proc_b) = TapeFlutterWowStereoProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_in = [0.0f32; 512];
    let mut right_in = [0.0f32; 512];
    fill_sine_wave(&mut left_in, 440.0, 48000.0, 0.4);
    fill_sine_wave(&mut right_in, 660.0, 48000.0, 0.35);

    let mut left_out_a = [0.0f32; 512];
    let mut right_out_a = [0.0f32; 512];
    assert!(
        proc_a
            .process_stereo_block(&left_in, &right_in, &mut left_out_a, &mut right_out_a)
            .is_ok()
    );

    let mut interleaved = [0.0f32; 1024];
    let mut i = 0usize;
    while i < 512 {
        interleaved[i * 2] = left_in[i];
        interleaved[i * 2 + 1] = right_in[i];
        i += 1;
    }
    assert!(
        proc_b
            .process_interleaved_in_place(&mut interleaved)
            .is_ok()
    );

    let mut k = 0usize;
    while k < 512 {
        assert!(abs_f32(left_out_a[k] - interleaved[k * 2]) < 1.0e-6);
        assert!(abs_f32(right_out_a[k] - interleaved[k * 2 + 1]) < 1.0e-6);
        k += 1;
    }

    proc_a.reset();
    let mut left_out_replay = [0.0f32; 512];
    let mut right_out_replay = [0.0f32; 512];
    assert!(
        proc_a
            .process_stereo_block(
                &left_in,
                &right_in,
                &mut left_out_replay,
                &mut right_out_replay,
            )
            .is_ok()
    );

    let mut m = 0usize;
    while m < 512 {
        assert_eq!(left_out_a[m], left_out_replay[m]);
        assert_eq!(right_out_a[m], right_out_replay[m]);
        m += 1;
    }

    let mut odd_buf = [0.0f32; 3];
    assert_eq!(
        proc_a.process_interleaved_in_place(&mut odd_buf),
        Err(TapeDspError::InvalidInterleavedLength)
    );
    let short_out = &mut left_out_replay[..100];
    assert_eq!(
        proc_a.process_stereo_block(&left_in, &right_in, short_out, &mut right_out_replay),
        Err(TapeDspError::BufferLengthMismatch)
    );
}

#[test]
fn nan_inf_resilience_dry_bypass_and_telemetry() {
    let mut cfg = TapeFlutterWowConfig::preset_30ips_mastering(48000.0);
    cfg.dry_wet_mix = 0.0;
    cfg.output_trim_db = 0.0;

    let Ok(mut proc) = TapeFlutterWowStereoProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let (l0, r0) = proc.process_frame(0.5, -0.25);
    assert!(abs_f32(l0 - 0.5) < 1.0e-5);
    assert!(abs_f32(r0 + 0.25) < 1.0e-5);

    let (lnan, rinf) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert!(lnan.is_finite());
    assert!(rinf.is_finite());
    assert_eq!(lnan, 0.0);
    assert_eq!(rinf, 0.0);

    let wet_cfg = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    assert!(proc.set_config(wet_cfg).is_ok());
    proc.reset_meters();
    let mut n = 0usize;
    while n < 256 {
        let s = 0.4 * sin_turns((n as f32) * 1000.0 / 48000.0);
        let (ol, or) = proc.process_frame(s, s);
        assert!(ol.is_finite() && or.is_finite());
        n += 1;
    }

    let snap = proc.telemetry_combined();
    assert!(snap.input_peak > 0.35);
    assert!(snap.output_peak > 0.0);
    assert!(snap.input_rms > 0.2);
    assert!(snap.output_rms > 0.0);
    assert!(snap.total_delay_ms > 0.0);
    assert!(snap.hf_effective_cutoff_hz > 2000.0);
    assert_eq!(snap.processed_frames, 258);
}

#[test]
fn calibration_report_and_smoother_convergence() {
    let cfg_15 = TapeFlutterWowConfig::preset_15ips_vintage(48000.0);
    let cfg_30 = TapeFlutterWowConfig::preset_30ips_mastering(48000.0);

    let Ok(rep_15) = analyze_tape_calibration(&cfg_15) else {
        assert!(false);
        return;
    };
    let Ok(rep_30) = analyze_tape_calibration(&cfg_30) else {
        assert!(false);
        return;
    };

    assert!(rep_15.hf_response_16khz_db < rep_30.hf_response_16khz_db);
    assert!(rep_15.peak_pitch_deviation_cents > rep_30.peak_pitch_deviation_cents);
    assert!(rep_15.nominal_latency_ms > rep_30.nominal_latency_ms);
    assert!(rep_15.head_bump_peak_db > 0.5);
    assert_eq!(TapeSpeedIps::Ips15.ips_value(), 15.0);
    assert_eq!(TapeSpeedIps::Ips30.ips_value(), 30.0);

    let mut smoother = OnePoleSmoother::new(0.0, 5.0, 48000.0);
    let mut step = 0usize;
    while step < 2000 {
        smoother.step(1.0);
        step += 1;
    }
    assert!(abs_f32(smoother.value() - 1.0) < 1.0e-3);
}
