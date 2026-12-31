use super::{
    CabinetModel, RotaryError, RotaryLeslieSpeakerDsp, RotaryParams, RotarySpeed, sin_cos_f64,
};

#[test]
fn rejects_invalid_sample_rate_and_params() {
    let params = RotaryParams::default();
    assert_eq!(
        RotaryLeslieSpeakerDsp::new(4_000.0, params).unwrap_err(),
        RotaryError::InvalidSampleRate
    );
    assert_eq!(
        RotaryLeslieSpeakerDsp::new(f32::NAN, params).unwrap_err(),
        RotaryError::InvalidSampleRate
    );

    let mut bad = params;
    bad.crossover_hz = 50.0;
    assert_eq!(
        RotaryLeslieSpeakerDsp::new(48_000.0, bad).unwrap_err(),
        RotaryError::InvalidParameter
    );

    let mut dsp = RotaryLeslieSpeakerDsp::new(48_000.0, params).unwrap();
    let mut bad_mix = params;
    bad_mix.mix = 1.5;
    assert_eq!(
        dsp.set_params(bad_mix).unwrap_err(),
        RotaryError::InvalidParameter
    );
    assert_eq!(
        dsp.set_sample_rate(0.0).unwrap_err(),
        RotaryError::InvalidSampleRate
    );
}

#[test]
fn error_messages_are_chinese() {
    let cases = [
        RotaryError::InvalidSampleRate,
        RotaryError::InvalidParameter,
        RotaryError::BufferMismatch,
        RotaryError::EmptyBuffer,
    ];
    for err in cases {
        let mut msg = [0u8; 128];
        struct BufWriter<'a> {
            buf: &'a mut [u8],
            len: usize,
        }
        impl core::fmt::Write for BufWriter<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let bytes = s.as_bytes();
                let avail = self.buf.len().saturating_sub(self.len);
                let copy = bytes.len().min(avail);
                self.buf[self.len..self.len + copy].copy_from_slice(&bytes[..copy]);
                self.len += copy;
                Ok(())
            }
        }
        let mut w = BufWriter {
            buf: &mut msg,
            len: 0,
        };
        let _ = core::fmt::write(&mut w, format_args!("{err}"));
        let s = core::str::from_utf8(&w.buf[..w.len]).unwrap();
        assert!(!s.is_empty());
        assert!(s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn produces_stereo_modulation_and_finite_output() {
    let mut params = RotaryParams::default();
    params.speed = RotarySpeed::Fast;
    params.cabinet = CabinetModel::Bright147;
    let mut dsp = RotaryLeslieSpeakerDsp::new(48_000.0, params).unwrap();

    let mut diff_energy = 0.0_f64;
    let mut out_energy = 0.0_f64;
    for n in 0..4_800 {
        let phase = 2.0 * core::f64::consts::PI * 880.0 * (n as f64) / 48_000.0;
        let (s, _) = sin_cos_f64(phase);
        let input = (s * 0.5) as f32;
        let (l, r) = dsp.process_sample(input, input);
        assert!(l.is_finite() && r.is_finite());
        let d = f64::from(l - r);
        diff_energy += d * d;
        out_energy += f64::from(l * l + r * r);
    }
    assert!(out_energy > 10.0);
    assert!(diff_energy > 0.1);
}

#[test]
fn speed_transitions_and_telemetry_inertia() {
    let mut params = RotaryParams::default();
    params.speed = RotarySpeed::Slow;
    let mut dsp = RotaryLeslieSpeakerDsp::new(48_000.0, params).unwrap();
    let initial = dsp.telemetry();
    assert!(initial.horn_rpm > 35.0 && initial.horn_rpm < 45.0);

    dsp.set_speed(RotarySpeed::Fast);
    for _ in 0..24_000 {
        let _ = dsp.process_sample(0.1, 0.1);
    }
    let mid = dsp.telemetry();
    assert!(mid.horn_rpm > initial.horn_rpm + 50.0);
    assert!(mid.drum_rpm > initial.drum_rpm + 10.0);

    dsp.set_speed(RotarySpeed::Brake);
    for _ in 0..24_000 {
        let _ = dsp.process_sample(0.0, 0.0);
    }
    let braking = dsp.telemetry();
    assert!(braking.horn_rpm < mid.horn_rpm);
    assert!(braking.drum_rpm < mid.drum_rpm);
}

#[test]
fn block_and_interleaved_match_sample_processing() {
    let params = RotaryParams::default();
    let mut dsp_a = RotaryLeslieSpeakerDsp::new(44_100.0, params).unwrap();
    let mut dsp_b = RotaryLeslieSpeakerDsp::new(44_100.0, params).unwrap();
    let mut dsp_c = RotaryLeslieSpeakerDsp::new(44_100.0, params).unwrap();

    let mut in_l = [0.0_f32; 64];
    let mut in_r = [0.0_f32; 64];
    let mut interleaved_in = [0.0_f32; 128];
    for i in 0..64 {
        let x = ((i as f32) * 0.13) - 1.0;
        let v = (x * 0.25).clamp(-0.9, 0.9);
        in_l[i] = v;
        in_r[i] = -v * 0.5;
        interleaved_in[i * 2] = in_l[i];
        interleaved_in[i * 2 + 1] = in_r[i];
    }

    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    let mut interleaved_out = [0.0_f32; 128];
    dsp_b
        .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
        .unwrap();
    dsp_c
        .process_interleaved(&interleaved_in, &mut interleaved_out)
        .unwrap();

    for i in 0..64 {
        let (l, r) = dsp_a.process_sample(in_l[i], in_r[i]);
        assert_eq!(l, out_l[i]);
        assert_eq!(r, out_r[i]);
        assert_eq!(l, interleaved_out[i * 2]);
        assert_eq!(r, interleaved_out[i * 2 + 1]);
    }

    assert_eq!(
        dsp_b.process_block(&[], &[], &mut [], &mut []).unwrap_err(),
        RotaryError::EmptyBuffer
    );
    assert_eq!(
        dsp_b
            .process_block(&in_l[..10], &in_r[..9], &mut out_l[..10], &mut out_r[..10])
            .unwrap_err(),
        RotaryError::BufferMismatch
    );
    assert_eq!(
        dsp_c
            .process_interleaved(&[0.0; 3], &mut [0.0; 3])
            .unwrap_err(),
        RotaryError::BufferMismatch
    );
}

#[test]
fn handles_nan_inf_inputs_and_reset() {
    let mut dsp = RotaryLeslieSpeakerDsp::new(48_000.0, RotaryParams::default()).unwrap();
    let (l1, r1) = dsp.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = dsp.process_sample(f32::NEG_INFINITY, 999.0);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());

    dsp.reset();
    let t = dsp.telemetry();
    assert_eq!(t.output_peak_l, 0.0);
    assert_eq!(t.output_peak_r, 0.0);
}
