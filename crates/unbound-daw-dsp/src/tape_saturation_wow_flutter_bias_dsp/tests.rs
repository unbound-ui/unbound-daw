use super::*;
use core::fmt::Write;

struct FixedMessageBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedMessageBuffer {
    fn new() -> Self {
        Self {
            bytes: [0; 256],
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

impl Write for FixedMessageBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = src.len().min(avail);
        self.bytes[self.len..self.len + copy_len].copy_from_slice(&src[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

fn format_error_message(err: TapeDspError) -> FixedMessageBuffer {
    let mut buf = FixedMessageBuffer::new();
    let _ = write!(&mut buf, "{err}");
    buf
}

fn measure_sine_rms(
    proc: &mut TapeSaturationProcessor,
    freq_hz: f32,
    sample_rate_hz: f32,
    amp: f32,
) -> f32 {
    let warmup = 1024usize;
    let measure = 2048usize;
    let total = warmup + measure;
    let mut sum_sq = 0.0_f32;
    for i in 0..total {
        let phase = (i as f32) * freq_hz / sample_rate_hz;
        let x = amp * sin_turns(phase);
        let y = proc.process_sample_mono(x);
        if i >= warmup {
            sum_sq += y * y;
        }
    }
    let mean_sq = sum_sq / (measure as f32);
    if mean_sq <= 0.0 {
        return 0.0;
    }
    let mut g = mean_sq * 0.5 + 0.5;
    for _ in 0..10 {
        g = 0.5 * (g + mean_sq / g);
    }
    g
}

#[test]
fn presets_validate_and_initialize_cleanly() {
    let presets = [
        TapeSpeedPreset::Ips7_5,
        TapeSpeedPreset::Ips15,
        TapeSpeedPreset::Ips30,
    ];
    for preset in presets {
        let cfg = TapeSaturationConfig::from_speed_preset(preset, 48_000.0);
        assert!(cfg.validate().is_ok());
        let proc = TapeSaturationProcessor::new(cfg);
        assert!(proc.is_ok());
    }
}

#[test]
fn config_validation_rejects_invalid_and_non_finite_values_with_chinese_errors() {
    let base = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips15, 48_000.0);

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(TapeDspError::InvalidSampleRate));

    let mut bad_drive = base;
    bad_drive.drive_db = f32::NAN;
    assert_eq!(bad_drive.validate(), Err(TapeDspError::InvalidDriveDb));

    let mut bad_bias = base;
    bad_bias.bias = 1.5;
    assert_eq!(bad_bias.validate(), Err(TapeDspError::InvalidBias));

    let mut bad_hyst = base;
    bad_hyst.hysteresis_amount = -0.1;
    assert_eq!(bad_hyst.validate(), Err(TapeDspError::InvalidHysteresis));

    let mut bad_trim = base;
    bad_trim.output_trim_db = f32::INFINITY;
    assert_eq!(bad_trim.validate(), Err(TapeDspError::InvalidOutputTrimDb));

    let mut bad_wow_rate = base;
    bad_wow_rate.wow_rate_hz = 0.01;
    assert_eq!(bad_wow_rate.validate(), Err(TapeDspError::InvalidWowRate));

    let mut bad_wow_depth = base;
    bad_wow_depth.wow_depth_ms = 6.0;
    assert_eq!(bad_wow_depth.validate(), Err(TapeDspError::InvalidWowDepth));

    let mut bad_flutter_rate = base;
    bad_flutter_rate.flutter_rate_hz = 1.0;
    assert_eq!(
        bad_flutter_rate.validate(),
        Err(TapeDspError::InvalidFlutterRate)
    );

    let mut bad_flutter_depth = base;
    bad_flutter_depth.flutter_depth_ms = 3.0;
    assert_eq!(
        bad_flutter_depth.validate(),
        Err(TapeDspError::InvalidFlutterDepth)
    );

    let mut bad_phase = base;
    bad_phase.stereo_phase_offset_cycles = 0.75;
    assert_eq!(
        bad_phase.validate(),
        Err(TapeDspError::InvalidStereoPhaseOffset)
    );

    let mut bad_bump_f = base;
    bad_bump_f.head_bump_freq_hz = 10.0;
    assert_eq!(
        bad_bump_f.validate(),
        Err(TapeDspError::InvalidHeadBumpFreq)
    );

    let mut bad_bump_g = base;
    bad_bump_g.head_bump_gain_db = 20.0;
    assert_eq!(
        bad_bump_g.validate(),
        Err(TapeDspError::InvalidHeadBumpGain)
    );

    let mut bad_bump_q = base;
    bad_bump_q.head_bump_q = 0.1;
    assert_eq!(bad_bump_q.validate(), Err(TapeDspError::InvalidHeadBumpQ));

    let mut bad_hf = base;
    bad_hf.hf_rolloff_hz = 500.0;
    assert_eq!(bad_hf.validate(), Err(TapeDspError::InvalidHfRolloffFreq));

    let mut bad_mix = base;
    bad_mix.wet_mix = 1.2;
    assert_eq!(bad_mix.validate(), Err(TapeDspError::InvalidWetMix));

    let mut bad_clip = base;
    bad_clip.soft_clip_threshold = 0.2;
    assert_eq!(
        bad_clip.validate(),
        Err(TapeDspError::InvalidSoftClipThreshold)
    );

    let mut bad_cap = base;
    bad_cap.sample_rate_hz = 384_000.0;
    bad_cap.wow_depth_ms = 5.0;
    bad_cap.flutter_depth_ms = 2.0;
    assert_eq!(bad_cap.validate(), Err(TapeDspError::DelayCapacityExceeded));

    let errors = [
        TapeDspError::InvalidSampleRate,
        TapeDspError::InvalidDriveDb,
        TapeDspError::InvalidBias,
        TapeDspError::InvalidHysteresis,
        TapeDspError::InvalidOutputTrimDb,
        TapeDspError::InvalidWowRate,
        TapeDspError::InvalidWowDepth,
        TapeDspError::InvalidFlutterRate,
        TapeDspError::InvalidFlutterDepth,
        TapeDspError::InvalidStereoPhaseOffset,
        TapeDspError::InvalidHeadBumpFreq,
        TapeDspError::InvalidHeadBumpGain,
        TapeDspError::InvalidHeadBumpQ,
        TapeDspError::InvalidHfRolloffFreq,
        TapeDspError::InvalidWetMix,
        TapeDspError::InvalidSoftClipThreshold,
        TapeDspError::DelayCapacityExceeded,
        TapeDspError::StereoBufferLengthMismatch,
        TapeDspError::InterleavedBufferLengthOdd,
    ];
    for err in errors {
        let msg = format_error_message(err);
        let text = msg.as_str();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
    }
}

#[test]
fn fixed_delay_line_linear_and_cubic_interpolation_accuracy() {
    let mut line = FixedDelayLine::new();
    let sample_rate = 48_000.0_f32;
    let freq = 1_000.0_f32;
    for n in 0..128usize {
        let v = sin_turns((n as f32) * freq / sample_rate);
        line.write(v);
    }

    let exact_idx = 127.0 - 12.0;
    let target_int = sin_turns(exact_idx * freq / sample_rate);
    let read_lin_int = line.read_fractional(12.0, FractionalInterpolation::Linear);
    let read_cub_int = line.read_fractional(12.0, FractionalInterpolation::CubicHermite);
    assert!(abs_f32(read_lin_int - target_int) < 1.0e-5);
    assert!(abs_f32(read_cub_int - target_int) < 1.0e-5);

    let frac_delay = 12.35_f32;
    let target_frac = sin_turns((127.0 - frac_delay) * freq / sample_rate);
    let read_lin = line.read_fractional(frac_delay, FractionalInterpolation::Linear);
    let read_cub = line.read_fractional(frac_delay, FractionalInterpolation::CubicHermite);
    let err_lin = abs_f32(read_lin - target_frac);
    let err_cub = abs_f32(read_cub - target_frac);
    assert!(err_lin < 5.0e-3);
    assert!(err_cub < err_lin);
    assert!(err_cub < 5.0e-4);
}

#[test]
fn dual_lfo_wow_flutter_is_deterministic_and_supports_stereo_phase_offset() {
    let cfg = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips7_5, 48_000.0);
    let res_a = TapeSaturationProcessor::new(cfg);
    let res_b = TapeSaturationProcessor::new(cfg);
    assert!(res_a.is_ok());
    assert!(res_b.is_ok());
    let (Ok(mut proc_a), Ok(mut proc_b)) = (res_a, res_b) else {
        return;
    };

    let mut diff_lr_sum = 0.0_f32;
    for i in 0..512usize {
        let s = 0.4 * sin_turns((i as f32) * 440.0 / 48_000.0);
        let (la, ra) = proc_a.process_frame_stereo(s, s);
        let (lb, rb) = proc_b.process_frame_stereo(s, s);
        assert_eq!(la.to_bits(), lb.to_bits());
        assert_eq!(ra.to_bits(), rb.to_bits());
        diff_lr_sum += abs_f32(la - ra);
    }
    assert!(diff_lr_sum > 0.5);
    assert_ne!(
        proc_a.audit_state().last_delay_samples_left.to_bits(),
        proc_a.audit_state().last_delay_samples_right.to_bits()
    );

    let mut mono_phase_cfg = cfg;
    mono_phase_cfg.stereo_phase_offset_cycles = 0.0;
    let res_c = TapeSaturationProcessor::new(mono_phase_cfg);
    assert!(res_c.is_ok());
    let Ok(mut proc_c) = res_c else {
        return;
    };
    for i in 0..256usize {
        let s = 0.4 * sin_turns((i as f32) * 440.0 / 48_000.0);
        let (lc, rc) = proc_c.process_frame_stereo(s, s);
        assert_eq!(lc.to_bits(), rc.to_bits());
    }
}

#[test]
fn bias_hysteresis_and_non_finite_input_guard_behave_safely() {
    let mut cfg = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips15, 48_000.0);
    cfg.wow_depth_ms = 0.0;
    cfg.flutter_depth_ms = 0.0;
    cfg.drive_db = 12.0;
    cfg.bias = 0.6;
    cfg.hysteresis_amount = 0.7;
    cfg.output_trim_db = -3.0;

    let res_hyst = TapeSaturationProcessor::new(cfg);
    assert!(res_hyst.is_ok());
    let Ok(mut proc_hyst) = res_hyst else {
        return;
    };

    let mut cfg_no_hyst = cfg;
    cfg_no_hyst.hysteresis_amount = 0.0;
    let res_no_hyst = TapeSaturationProcessor::new(cfg_no_hyst);
    assert!(res_no_hyst.is_ok());
    let Ok(mut proc_no_hyst) = res_no_hyst else {
        return;
    };

    let warmup = 4_800usize;
    let measure = 2_400usize;
    let mut sum_dc = 0.0_f32;
    let mut diff_hyst = 0.0_f32;
    for i in 0..(warmup + measure) {
        let x = 0.5 * sin_turns((i as f32) * 200.0 / 48_000.0);
        let y_h = proc_hyst.process_sample_mono(x);
        let y_0 = proc_no_hyst.process_sample_mono(x);
        assert!(y_h.is_finite());
        assert!(y_0.is_finite());
        if i >= warmup {
            sum_dc += y_h;
            diff_hyst += abs_f32(y_h - y_0);
        }
    }
    let avg_dc = abs_f32(sum_dc / (measure as f32));
    assert!(avg_dc < 0.01);
    assert!(diff_hyst > 1.0);

    let out_nan = proc_hyst.process_sample_mono(f32::NAN);
    let out_inf = proc_hyst.process_sample_mono(f32::INFINITY);
    let out_ninf = proc_hyst.process_sample_mono(f32::NEG_INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_ninf.is_finite());
    assert_eq!(proc_hyst.audit_state().non_finite_inputs_sanitized, 3);

    for _ in 0..64 {
        let y = proc_hyst.process_sample_mono(0.25);
        assert!(y.is_finite());
    }
}

#[test]
fn head_bump_and_speed_preset_hf_rolloff_shape_spectrum() {
    let fs = 48_000.0_f32;
    let mut cfg_7_5 = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips7_5, fs);
    cfg_7_5.drive_db = 0.0;
    cfg_7_5.bias = 0.0;
    cfg_7_5.hysteresis_amount = 0.0;
    cfg_7_5.wow_depth_ms = 0.0;
    cfg_7_5.flutter_depth_ms = 0.0;

    let mut cfg_30 = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips30, fs);
    cfg_30.drive_db = 0.0;
    cfg_30.bias = 0.0;
    cfg_30.hysteresis_amount = 0.0;
    cfg_30.wow_depth_ms = 0.0;
    cfg_30.flutter_depth_ms = 0.0;

    let res_7_5 = TapeSaturationProcessor::new(cfg_7_5);
    let res_30 = TapeSaturationProcessor::new(cfg_30);
    assert!(res_7_5.is_ok());
    assert!(res_30.is_ok());
    let (Ok(mut proc_7_5), Ok(mut proc_30)) = (res_7_5, res_30) else {
        return;
    };

    let bump_rms = measure_sine_rms(&mut proc_7_5, 65.0, fs, 0.1);
    proc_7_5.reset();
    let mid_rms = measure_sine_rms(&mut proc_7_5, 1_000.0, fs, 0.1);
    assert!(bump_rms > mid_rms * 1.2);

    proc_7_5.reset();
    let hf_7_5 = measure_sine_rms(&mut proc_7_5, 15_000.0, fs, 0.1);
    let hf_30 = measure_sine_rms(&mut proc_30, 15_000.0, fs, 0.1);
    assert!(hf_30 > hf_7_5 * 1.5);

    let mut cfg_first = cfg_7_5;
    cfg_first.hf_filter_order = HighFreqFilterOrder::FirstOrder;
    let res_first = TapeSaturationProcessor::new(cfg_first);
    assert!(res_first.is_ok());
    let Ok(mut proc_first) = res_first else {
        return;
    };
    let hf_first = measure_sine_rms(&mut proc_first, 18_000.0, fs, 0.1);
    proc_7_5.reset();
    let hf_second = measure_sine_rms(&mut proc_7_5, 18_000.0, fs, 0.1);
    assert!(hf_first > hf_second);
}

#[test]
fn dry_wet_mix_block_apis_and_audit_counters_work() {
    let mut cfg = TapeSaturationConfig::from_speed_preset(TapeSpeedPreset::Ips15, 48_000.0);
    cfg.wet_mix = 0.0;
    let res = TapeSaturationProcessor::new(cfg);
    assert!(res.is_ok());
    let Ok(mut proc) = res else {
        return;
    };

    let mut mono_buf = [0.2_f32, -0.35, 0.5, -0.1];
    let dry_ref = mono_buf;
    proc.process_block_mono(&mut mono_buf);
    for (a, b) in mono_buf.iter().zip(dry_ref.iter()) {
        assert!(abs_f32(*a - *b) < 1.0e-6);
    }
    assert_eq!(proc.audit_state().processed_frames, 4);
    assert!(abs_f32(proc.audit_state().peak_input_abs - 0.5) < 1.0e-6);

    cfg.wet_mix = 1.0;
    cfg.drive_db = 24.0;
    cfg.output_trim_db = 12.0;
    cfg.soft_clip_threshold = 0.7;
    assert!(proc.update_config(cfg).is_ok());
    proc.reset_audit();

    let mut left = [0.8_f32; 64];
    let mut right = [0.8_f32; 64];
    assert!(proc.process_block_stereo(&mut left, &mut right).is_ok());
    let audit = proc.audit_state();
    assert_eq!(audit.processed_frames, 64);
    assert!(audit.soft_clip_triggers > 0);
    assert!(audit.peak_output_abs <= 1.0001);

    let mut mismatch_r = [0.0_f32; 16];
    assert_eq!(
        proc.process_block_stereo(&mut left, &mut mismatch_r),
        Err(TapeDspError::StereoBufferLengthMismatch)
    );

    let mut odd_interleaved = [0.0_f32; 5];
    assert_eq!(
        proc.process_block_interleaved_stereo(&mut odd_interleaved),
        Err(TapeDspError::InterleavedBufferLengthOdd)
    );

    let mut even_interleaved = [0.25_f32, -0.25, 0.4, -0.4, 0.1, -0.1];
    assert!(
        proc.process_block_interleaved_stereo(&mut even_interleaved)
            .is_ok()
    );
    for s in even_interleaved {
        assert!(s.is_finite());
    }

    proc.reset();
    assert_eq!(proc.audit_state().processed_frames, 0);
    assert_eq!(proc.audit_state().soft_clip_triggers, 0);
}
