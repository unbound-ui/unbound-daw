use super::{
    ModulationMode, RingModCarrierProcessor, RingModConfig, RingModError, cos_turns_f64,
    sin_turns_f64, wrap_phase_01,
};

fn approx_eq_f64(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

fn approx_eq_f32(a: f32, b: f32, tol: f32) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn trig_polynomial_matches_key_points() {
    assert!(approx_eq_f64(sin_turns_f64(0.0), 0.0, 1e-12));
    assert!(approx_eq_f64(sin_turns_f64(0.25), 1.0, 1e-12));
    assert!(approx_eq_f64(sin_turns_f64(0.5), 0.0, 1e-12));
    assert!(approx_eq_f64(sin_turns_f64(0.75), -1.0, 1e-12));
    assert!(approx_eq_f64(sin_turns_f64(1.0), 0.0, 1e-12));

    assert!(approx_eq_f64(cos_turns_f64(0.0), 1.0, 1e-12));
    assert!(approx_eq_f64(cos_turns_f64(0.25), 0.0, 1e-12));
    assert!(approx_eq_f64(cos_turns_f64(0.5), -1.0, 1e-12));
    assert!(approx_eq_f64(cos_turns_f64(0.75), 0.0, 1e-12));

    let samples = [0.0, 0.07, 0.125, 0.33, 0.5, 0.61, 0.875, 0.99];
    for t in samples {
        let s = sin_turns_f64(t);
        let c = cos_turns_f64(t);
        assert!(approx_eq_f64(s * s + c * c, 1.0, 1e-12));
    }
}

#[test]
fn wrap_phase_handles_negative_and_overflow() {
    assert!(approx_eq_f64(wrap_phase_01(0.25), 0.25, 1e-12));
    assert!(approx_eq_f64(wrap_phase_01(-0.25), 0.75, 1e-12));
    assert!(approx_eq_f64(wrap_phase_01(3.125), 0.125, 1e-12));
    assert!(approx_eq_f64(wrap_phase_01(-2.0), 0.0, 1e-12));
    assert!(approx_eq_f64(wrap_phase_01(f64::NAN), 0.0, 1e-12));
}

#[test]
fn config_validation_rejects_invalid_params() {
    let mut cfg = RingModConfig::default();
    cfg.sample_rate_hz = 500.0;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidSampleRate)
    );

    let mut cfg = RingModConfig::default();
    cfg.carrier_freq_hz = 24_000.0;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidCarrierFrequency)
    );

    let mut cfg = RingModConfig::default();
    cfg.depth = 1.5;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidDepth)
    );

    let mut cfg = RingModConfig::default();
    cfg.mix = -0.1;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidMix)
    );

    let mut cfg = RingModConfig::default();
    cfg.bipolar_bias = 1.2;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidBias)
    );

    let mut cfg = RingModConfig::default();
    cfg.phase_offset_turns = f64::INFINITY;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidPhaseOffset)
    );

    let mut cfg = RingModConfig::default();
    cfg.output_gain = 5.0;
    assert_eq!(
        RingModCarrierProcessor::new(cfg).err(),
        Some(RingModError::InvalidOutputGain)
    );
}

#[test]
fn ring_mod_dc_outputs_pure_carrier() {
    let cfg = RingModConfig::preset_ring_mod(48_000.0, 12_000.0);
    let mut proc = match RingModCarrierProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut buf = [1.0_f32; 8];
    let metrics = match proc.process_mono_in_place(&mut buf) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "处理失败: {e}");
            return;
        }
    };

    let expected = [0.0_f32, 1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0];
    for (idx, exp) in expected.iter().enumerate() {
        assert!(approx_eq_f32(buf[idx], *exp, 1e-5));
    }
    assert_eq!(metrics.samples_processed, 8);
    assert!(approx_eq_f32(metrics.peak_input, 1.0, 1e-5));
    assert!(approx_eq_f32(metrics.peak_output, 1.0, 1e-5));
    assert!(approx_eq_f32(metrics.peak_carrier, 1.0, 1e-5));
}

#[test]
fn dry_wet_mix_zero_is_transparent() {
    let mut cfg = RingModConfig::preset_ring_mod(48_000.0, 1000.0);
    cfg.mix = 0.0;
    let mut proc = match RingModCarrierProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let input = [0.25_f32, -0.5, 0.75, -0.125];
    let mut output = [0.0_f32; 4];
    let res = proc.process_mono_slice(&input, &mut output);
    assert!(res.is_ok());

    for idx in 0..input.len() {
        assert!(approx_eq_f32(output[idx], input[idx], 1e-6));
    }
}

#[test]
fn unipolar_tremolo_stays_non_negative_for_dc() {
    let cfg = RingModConfig::preset_tremolo(48_000.0, 12_000.0, 1.0, 0.25);
    let mut proc = match RingModCarrierProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut left = [1.0_f32; 4];
    let mut right = [1.0_f32; 4];
    let res = proc.process_stereo_in_place(&mut left, &mut right);
    assert!(res.is_ok());

    let expected_l = [0.5_f32, 1.0, 0.5, 0.0];
    let expected_r = [1.0_f32, 0.5, 0.0, 0.5];
    for idx in 0..4 {
        assert!(approx_eq_f32(left[idx], expected_l[idx], 1e-5));
        assert!(approx_eq_f32(right[idx], expected_r[idx], 1e-5));
        assert!(left[idx] >= -1e-6);
        assert!(right[idx] >= -1e-6);
    }
}

#[test]
fn bipolar_am_morphs_between_ring_and_tremolo() {
    let cfg_ring = RingModConfig::preset_bipolar_am(48_000.0, 12_000.0, 1.0, 0.0, 1.0);
    let mut proc_ring = match RingModCarrierProcessor::new(cfg_ring) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut buf_ring = [1.0_f32; 4];
    assert!(proc_ring.process_mono_in_place(&mut buf_ring).is_ok());
    assert!(approx_eq_f32(buf_ring[1], 1.0, 1e-5));
    assert!(approx_eq_f32(buf_ring[3], -1.0, 1e-5));

    let cfg_am = RingModConfig::preset_bipolar_am(48_000.0, 12_000.0, 1.0, 1.0, 1.0);
    let mut proc_am = match RingModCarrierProcessor::new(cfg_am) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut buf_am = [1.0_f32; 4];
    assert!(proc_am.process_mono_in_place(&mut buf_am).is_ok());
    assert!(approx_eq_f32(buf_am[0], 0.5, 1e-5));
    assert!(approx_eq_f32(buf_am[1], 1.0, 1e-5));
    assert!(approx_eq_f32(buf_am[3], 0.0, 1e-5));
}

#[test]
fn interleaved_stereo_and_error_paths_work() {
    let cfg = RingModConfig::preset_ring_mod(48_000.0, 12_000.0);
    let mut proc = match RingModCarrierProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut odd = [0.0_f32; 3];
    assert_eq!(
        proc.process_interleaved_stereo_in_place(&mut odd).err(),
        Some(RingModError::OddInterleavedLength)
    );

    let mut nan_buf = [0.0_f32, f32::NAN];
    assert_eq!(
        proc.process_interleaved_stereo_in_place(&mut nan_buf).err(),
        Some(RingModError::InvalidSample)
    );

    let mut stereo = [1.0_f32, 1.0, 1.0, 1.0];
    let metrics = match proc.process_interleaved_stereo_in_place(&mut stereo) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "交错处理失败: {e}");
            return;
        }
    };
    assert_eq!(metrics.samples_processed, 2);
    assert!(approx_eq_f32(stereo[2], 1.0, 1e-5));
    assert!(approx_eq_f32(stereo[3], 1.0, 1e-5));

    proc.set_mode(ModulationMode::UnipolarTremolo);
    assert_eq!(proc.config().mode, ModulationMode::UnipolarTremolo);
    proc.reset();
    assert!(approx_eq_f64(proc.phase_turns(), 0.0, 1e-12));
    assert_eq!(proc.last_metrics().samples_processed, 0);
}

#[test]
fn error_messages_are_chinese() {
    let errs = [
        RingModError::InvalidSampleRate,
        RingModError::InvalidCarrierFrequency,
        RingModError::InvalidDepth,
        RingModError::InvalidMix,
        RingModError::InvalidBias,
        RingModError::InvalidPhaseOffset,
        RingModError::InvalidOutputGain,
        RingModError::InvalidSample,
        RingModError::BufferLengthMismatch,
        RingModError::OddInterleavedLength,
    ];
    for err in errs {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
