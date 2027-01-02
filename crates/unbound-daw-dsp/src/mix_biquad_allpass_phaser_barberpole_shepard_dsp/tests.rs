use super::*;

#[test]
fn hann_window_polyphase_sum_is_unity() {
    let counts = [2_usize, 3, 4, 5, 6];
    let mut ci = 0;
    while ci < counts.len() {
        let mut params = BarberpolePhaserParams::default();
        params.voice_count = counts[ci];
        let Ok(dsp) = BarberpolePhaserDsp::new(params) else {
            assert!(false);
            return;
        };
        let weights_l = dsp.instantaneous_voice_weights(0);
        let weights_r = dsp.instantaneous_voice_weights(1);
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut i = 0;
        while i < counts[ci] {
            assert!(weights_l[i] >= 0.0);
            assert!(weights_r[i] >= 0.0);
            sum_l += weights_l[i];
            sum_r += weights_r[i];
            i += 1;
        }
        assert!((sum_l - 1.0).abs() < 1.0e-11);
        assert!((sum_r - 1.0).abs() < 1.0e-11);
        ci += 1;
    }
}

#[test]
fn allpass_stage_count_validation_and_messages() {
    assert_eq!(
        AllpassStageCount::from_usize(6),
        Ok(AllpassStageCount::Stages6)
    );
    assert_eq!(
        AllpassStageCount::from_usize(8),
        Ok(AllpassStageCount::Stages8)
    );
    assert_eq!(
        AllpassStageCount::from_usize(4),
        Err(BarberpolePhaserError::InvalidStageCount)
    );

    let mut params = BarberpolePhaserParams::default();
    params.sample_rate = 1_000.0;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidSampleRate)
    );

    params = BarberpolePhaserParams::default();
    params.min_freq_hz = 5_000.0;
    params.max_freq_hz = 4_000.0;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidFrequencyRange)
    );

    params = BarberpolePhaserParams::default();
    params.feedback = 1.05;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidFeedback)
    );

    params = BarberpolePhaserParams::default();
    params.voice_count = 1;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidVoiceCount)
    );

    params = BarberpolePhaserParams::default();
    params.mix = 1.2;
    assert_eq!(params.validate(), Err(BarberpolePhaserError::InvalidMix));

    params = BarberpolePhaserParams::default();
    params.depth = -0.1;
    assert_eq!(params.validate(), Err(BarberpolePhaserError::InvalidDepth));

    params = BarberpolePhaserParams::default();
    params.stereo_phase_offset = 1.5;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidStereoOffset)
    );

    params = BarberpolePhaserParams::default();
    params.feedback_drive = 10.0;
    assert_eq!(params.validate(), Err(BarberpolePhaserError::InvalidDrive));

    params = BarberpolePhaserParams::default();
    params.output_trim = 5.0;
    assert_eq!(
        params.validate(),
        Err(BarberpolePhaserError::InvalidOutputTrim)
    );

    let mut buf = [0_u8; 256];
    let err_len = format_error_len(BarberpolePhaserError::InvalidFeedback, &mut buf);
    assert!(err_len > 0);
    let text = core::str::from_utf8(&buf[..err_len]);
    assert!(text.is_ok());
    if let Ok(s) = text {
        assert!(s.contains("反馈系数"));
    }
}

fn format_error_len(err: BarberpolePhaserError, out: &mut [u8]) -> usize {
    struct SliceWriter<'a> {
        buf: &'a mut [u8],
        pos: usize,
    }
    impl fmt::Write for SliceWriter<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let bytes = s.as_bytes();
            let remain = self.buf.len().saturating_sub(self.pos);
            let copy_len = if bytes.len() < remain {
                bytes.len()
            } else {
                remain
            };
            self.buf[self.pos..self.pos + copy_len].copy_from_slice(&bytes[..copy_len]);
            self.pos += copy_len;
            Ok(())
        }
    }
    let mut writer = SliceWriter { buf: out, pos: 0 };
    let _ = fmt::write(&mut writer, format_args!("{}", err));
    writer.pos
}

#[test]
fn shepard_direction_sweeps_opposite_ways() {
    let mut asc = BarberpolePhaserParams::default();
    asc.direction = BarberpoleDirection::Ascending;
    asc.rate_hz = 1.0;
    asc.sample_rate = 48_000.0;
    asc.voice_count = 4;

    let mut desc = asc;
    desc.direction = BarberpoleDirection::Descending;

    let Ok(mut dsp_asc) = BarberpolePhaserDsp::new(asc) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_desc) = BarberpolePhaserDsp::new(desc) else {
        assert!(false);
        return;
    };

    let f_asc_0 = dsp_asc.instantaneous_voice_freqs_hz(0)[0];
    let f_desc_0 = dsp_desc.instantaneous_voice_freqs_hz(0)[0];

    let mut n = 0;
    while n < 4_800 {
        let _ = dsp_asc.process_frame(0.0, 0.0);
        let _ = dsp_desc.process_frame(0.0, 0.0);
        n += 1;
    }

    let f_asc_1 = dsp_asc.instantaneous_voice_freqs_hz(0)[0];
    let f_desc_1 = dsp_desc.instantaneous_voice_freqs_hz(0)[0];

    assert!(f_asc_1 > f_asc_0);
    assert!(f_desc_1 < f_desc_0);
}

#[test]
fn stereo_quadrature_offset_decorrelates_channels() {
    let mut params = BarberpolePhaserParams::default();
    params.stereo_phase_offset = 0.25;
    params.voice_count = 3;
    params.stage_count = AllpassStageCount::Stages6;
    params.mix = 1.0;
    params.feedback = 0.65;

    let Ok(mut dsp) = BarberpolePhaserDsp::new(params) else {
        assert!(false);
        return;
    };

    let mut max_diff = 0.0_f32;
    let mut n = 0;
    while n < 512 {
        let impulse = if n == 0 { 0.8 } else { 0.0 };
        let (l, r) = dsp.process_frame(impulse, impulse);
        assert!(l.is_finite());
        assert!(r.is_finite());
        let diff = (l - r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
        n += 1;
    }
    assert!(max_diff > 0.01);
}

#[test]
fn feedback_saturation_prevents_runaway() {
    let modes = [
        SaturationMode::Tanh,
        SaturationMode::SoftCubic,
        SaturationMode::Algebraic,
    ];
    let polarities = [FeedbackPolarity::Positive, FeedbackPolarity::Negative];
    let mut mi = 0;
    while mi < modes.len() {
        let mut pi = 0;
        while pi < polarities.len() {
            let mut params = BarberpolePhaserParams::default();
            params.feedback = 0.98;
            params.feedback_drive = 8.0;
            params.feedback_polarity = polarities[pi];
            params.saturation_mode = modes[mi];
            params.mix = 1.0;
            params.stage_count = AllpassStageCount::Stages8;

            let Ok(mut dsp) = BarberpolePhaserDsp::new(params) else {
                assert!(false);
                return;
            };

            let mut buf = [0.0_f32; 2048];
            let mut i = 0;
            while i < buf.len() {
                buf[i] = if i % 64 < 32 { 0.9 } else { -0.9 };
                i += 1;
            }
            let report = dsp.process_mono_in_place(&mut buf);
            assert_eq!(report.processed_frames, 2048);
            assert_eq!(report.non_finite_inputs, 0);
            assert_eq!(report.non_finite_outputs, 0);
            assert!(report.limiter_engaged_samples > 0);
            assert!(report.peak_output_abs.is_finite());
            assert!(report.peak_output_abs < 8.0);
            pi += 1;
        }
        mi += 1;
    }
}

#[test]
fn non_finite_inputs_are_sanitized_and_recover() {
    let params = BarberpolePhaserParams::default();
    let Ok(mut dsp) = BarberpolePhaserDsp::new(params) else {
        assert!(false);
        return;
    };

    let input = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25, 0.0, -0.25];
    let mut output = [0.0_f32; 6];
    let Ok(report) = dsp.process_mono_block(&input, &mut output) else {
        assert!(false);
        return;
    };
    assert_eq!(report.non_finite_inputs, 3);
    assert_eq!(report.non_finite_outputs, 0);
    let mut i = 0;
    while i < output.len() {
        assert!(output[i].is_finite());
        i += 1;
    }
}

#[test]
fn stereo_block_and_in_place_match_and_check_lengths() {
    let params = BarberpolePhaserParams::default();
    let Ok(mut dsp_block) = BarberpolePhaserDsp::new(params) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_inplace) = BarberpolePhaserDsp::new(params) else {
        assert!(false);
        return;
    };

    let in_l = [0.5_f32, -0.2, 0.1, 0.3, -0.4, 0.0, 0.2, -0.1];
    let in_r = [0.3_f32, 0.4, -0.3, 0.2, 0.1, -0.5, 0.0, 0.25];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    let mut ip_l = in_l;
    let mut ip_r = in_r;

    let Ok(rep_b) = dsp_block.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r) else {
        assert!(false);
        return;
    };
    let Ok(rep_i) = dsp_inplace.process_stereo_in_place(&mut ip_l, &mut ip_r) else {
        assert!(false);
        return;
    };
    assert_eq!(rep_b.processed_frames, 8);
    assert_eq!(rep_i.processed_frames, 8);
    let mut i = 0;
    while i < 8 {
        assert_eq!(out_l[i].to_bits(), ip_l[i].to_bits());
        assert_eq!(out_r[i].to_bits(), ip_r[i].to_bits());
        i += 1;
    }

    let mut short = [0.0_f32; 4];
    assert_eq!(
        dsp_block.process_mono_block(&in_l, &mut short),
        Err(BarberpolePhaserError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp_block.process_stereo_in_place(&mut out_l, &mut short),
        Err(BarberpolePhaserError::StereoChannelMismatch)
    );
}

#[test]
fn bypass_passes_clean_signal_and_reset_restores_state() {
    let mut params = BarberpolePhaserParams::default();
    params.bypass = true;
    let Ok(mut dsp) = BarberpolePhaserDsp::new(params) else {
        assert!(false);
        return;
    };
    let (l, r) = dsp.process_frame(0.42, -0.37);
    assert!((l - 0.42).abs() < 1.0e-6);
    assert!((r + 0.37).abs() < 1.0e-6);
    assert!(dsp.phase() > 0.0);

    dsp.reset();
    assert_eq!(dsp.phase(), 0.0);
}

#[test]
fn allpass_coeff_stays_strictly_inside_unit_circle() {
    let freqs = [20.0, 120.0, 1_000.0, 8_000.0, 20_000.0];
    let mut i = 0;
    while i < freqs.len() {
        let a = allpass_coeff(freqs[i], 48_000.0);
        assert!(a.is_finite());
        assert!(a > -1.0 && a < 1.0);
        i += 1;
    }
}
