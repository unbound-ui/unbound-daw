use super::{
    BbdChorusParams, BbdChorusProcessor, ChorusError, DelayInterpMode, DualPhaseTriLfo,
    bbd_saturate,
};

#[test]
fn default_params_validate_ok() {
    let params = BbdChorusParams::default();
    assert!(params.validate().is_ok());
    let proc_res = BbdChorusProcessor::new(params);
    assert!(proc_res.is_ok());
}

#[test]
fn invalid_params_return_chinese_errors() {
    let mut bad_sr = BbdChorusParams::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(ChorusError::InvalidSampleRate));
    assert!(!ChorusError::InvalidSampleRate.message().is_empty());
    assert!(ChorusError::InvalidSampleRate.message().contains("采样率"));

    let mut bad_rate = BbdChorusParams::default();
    bad_rate.rate_hz = -1.0;
    assert_eq!(bad_rate.validate(), Err(ChorusError::InvalidRateHz));
    assert!(ChorusError::InvalidRateHz.message().contains("调制频率"));

    let mut bad_depth = BbdChorusParams::default();
    bad_depth.depth_ms = 25.0;
    assert_eq!(bad_depth.validate(), Err(ChorusError::InvalidDepthMs));

    let mut bad_delay = BbdChorusParams::default();
    bad_delay.sample_rate_hz = 192_000.0;
    bad_delay.base_delay_ms = 10.0;
    bad_delay.depth_ms = 5.0;
    assert_eq!(bad_delay.validate(), Err(ChorusError::InvalidBaseDelayMs));

    let mut bad_fb = BbdChorusParams::default();
    bad_fb.feedback = 1.0;
    assert_eq!(bad_fb.validate(), Err(ChorusError::InvalidFeedback));

    let mut bad_mix = BbdChorusParams::default();
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(ChorusError::InvalidMix));

    let mut bad_cutoff = BbdChorusParams::default();
    bad_cutoff.cutoff_hz = 30_000.0;
    assert_eq!(bad_cutoff.validate(), Err(ChorusError::InvalidCutoffHz));

    let mut bad_phase = BbdChorusParams::default();
    bad_phase.phase_offset = 1.2;
    assert_eq!(bad_phase.validate(), Err(ChorusError::InvalidPhaseOffset));

    let mut bad_width = BbdChorusParams::default();
    bad_width.stereo_width = 3.0;
    assert_eq!(bad_width.validate(), Err(ChorusError::InvalidStereoWidth));

    let mut bad_drive = BbdChorusParams::default();
    bad_drive.drive = -0.1;
    assert_eq!(bad_drive.validate(), Err(ChorusError::InvalidDrive));
}

#[test]
fn tri_lfo_quadrature_and_bounds() {
    let mut lfo = DualPhaseTriLfo::new();
    let (l0, r0) = lfo.tick_pair(0.25, 0.25);
    assert!((l0 - 0.0).abs() < 1e-6);
    assert!((r0 - 1.0).abs() < 1e-6);

    let (l1, r1) = lfo.tick_pair(0.25, 0.25);
    assert!((l1 - 1.0).abs() < 1e-6);
    assert!((r1 - 0.0).abs() < 1e-6);

    let (l2, r2) = lfo.tick_pair(0.25, 0.25);
    assert!((l2 - 0.0).abs() < 1e-6);
    assert!((r2 - (-1.0)).abs() < 1e-6);

    let (l3, r3) = lfo.tick_pair(0.25, 0.25);
    assert!((l3 - (-1.0)).abs() < 1e-6);
    assert!((r3 - 0.0).abs() < 1e-6);
}

#[test]
fn bypass_passes_input_unchanged() {
    let mut params = BbdChorusParams::default();
    params.bypass = true;
    let Ok(mut proc) = BbdChorusProcessor::new(params) else {
        assert!(false);
        return;
    };
    let (ol, or) = proc.process_sample(0.42, -0.37);
    assert!((ol - 0.42).abs() < 1e-6);
    assert!((or + 0.37).abs() < 1e-6);
}

#[test]
fn stereo_chorus_creates_channel_difference_linear_and_allpass() {
    for mode in [DelayInterpMode::Linear, DelayInterpMode::Allpass] {
        let params = BbdChorusParams {
            sample_rate_hz: 48_000.0,
            rate_hz: 1.5,
            depth_ms: 2.5,
            base_delay_ms: 6.0,
            phase_offset: 0.25,
            feedback: 0.2,
            mix: 1.0,
            cutoff_hz: 6_000.0,
            stereo_width: 1.2,
            drive: 0.3,
            interp_mode: mode,
            bypass: false,
        };
        let Ok(mut proc) = BbdChorusProcessor::new(params) else {
            assert!(false);
            return;
        };
        let mut max_diff = 0.0_f32;
        let mut max_abs = 0.0_f32;
        for i in 0..2048 {
            let phase = (i as f32) * 0.05;
            let sample = (phase * 0.5).sin();
            let (ol, or) = proc.process_sample(sample, sample);
            assert!(ol.is_finite());
            assert!(or.is_finite());
            let d = (ol - or).abs();
            if d > max_diff {
                max_diff = d;
            }
            if ol.abs() > max_abs {
                max_abs = ol.abs();
            }
            if or.abs() > max_abs {
                max_abs = or.abs();
            }
        }
        assert!(max_abs > 0.05);
        assert!(max_diff > 0.01);
    }
}

#[test]
fn non_finite_input_is_sanitized() {
    let params = BbdChorusParams::default();
    let Ok(mut proc) = BbdChorusProcessor::new(params) else {
        assert!(false);
        return;
    };
    let (ol, or) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
}

#[test]
fn buffer_process_validates_lengths_and_resets_cleanly() {
    let params = BbdChorusParams::default();
    let Ok(mut proc) = BbdChorusProcessor::new(params) else {
        assert!(false);
        return;
    };
    let in_l = [0.2_f32; 64];
    let in_r = [0.2_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 32];
    assert_eq!(
        proc.process_buffer(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(ChorusError::BufferLengthMismatch)
    );
    let mut out_r_ok = [0.0_f32; 64];
    assert!(
        proc.process_buffer(&in_l, &in_r, &mut out_l, &mut out_r_ok)
            .is_ok()
    );
    proc.reset();
    assert!((proc.current_lfo_phase() - 0.0).abs() < 1e-6);
}

#[test]
fn saturation_is_odd_symmetric_and_bounded() {
    let pos = bbd_saturate(0.8, 1.5);
    let neg = bbd_saturate(-0.8, 1.5);
    assert!((pos + neg).abs() < 1e-6);
    assert!(bbd_saturate(100.0, 3.0) <= 1.0);
    assert!(bbd_saturate(-100.0, 3.0) >= -1.0);
}
