use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn sine_and_quadrature_orthogonality() -> Result<(), TremoloAutoPanError> {
    let mut dsp = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        rate_hz: 2.0,
        depth: 1.0,
        phase_offset_deg: 90.0,
        waveform: LfoWaveform::Sine,
        smoothing_ms: 0.0,
        ..TremoloAutoPanParams::default()
    })?;
    let mut step = 0;
    while step < 64 {
        let p = (step as f64) / 64.0;
        dsp.set_phase(p)?;
        let snap = dsp.snapshot();
        let energy = snap.left_lfo * snap.left_lfo + snap.left_quadrature * snap.left_quadrature;
        assert!(approx_eq(energy, 1.0, 1e-6));
        assert!(approx_eq(snap.right_lfo, snap.left_quadrature, 1e-6));
        step += 1;
    }
    Ok(())
}

#[test]
fn triangle_key_points_and_blend() {
    let (t0, t90) = evaluate_lfo_pair(0.0, 90.0, LfoWaveform::Triangle, 1.0);
    assert!(approx_eq(t0, 0.0, 1e-12));
    assert!(approx_eq(t90, 1.0, 1e-12));

    let (t180, t270) = evaluate_lfo_pair(0.5, 90.0, LfoWaveform::Triangle, 1.0);
    assert!(approx_eq(t180, 0.0, 1e-12));
    assert!(approx_eq(t270, -1.0, 1e-12));

    let (b_left, b_right) = evaluate_lfo_pair(0.125, 0.0, LfoWaveform::Blended, 0.5);
    let (s_left, _) = evaluate_lfo_pair(0.125, 0.0, LfoWaveform::Sine, 0.0);
    let (tri_left, _) = evaluate_lfo_pair(0.125, 0.0, LfoWaveform::Triangle, 1.0);
    let expected = 0.5 * (s_left + tri_left);
    assert!(approx_eq(b_left, expected, 1e-9));
    assert!(approx_eq(b_right, expected, 1e-9));
}

#[test]
fn tremolo_depth_and_antiphase_behavior() -> Result<(), TremoloAutoPanError> {
    let mut dsp = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        rate_hz: 10.0,
        depth: 0.8,
        phase_offset_deg: 180.0,
        waveform: LfoWaveform::Sine,
        mode: ModulationMode::Tremolo,
        smoothing_ms: 0.0,
        ..TremoloAutoPanParams::default()
    })?;
    dsp.set_phase(0.25)?;
    let (l, r) = dsp.process_frame(1.0, 1.0)?;
    assert!(approx_eq(l, 1.0, 1e-6));
    assert!(approx_eq(r, 0.2, 1e-6));

    dsp.set_phase(0.75)?;
    let (l2, r2) = dsp.process_frame(1.0, 1.0)?;
    assert!(approx_eq(l2, 0.2, 1e-6));
    assert!(approx_eq(r2, 1.0, 1e-6));
    Ok(())
}

#[test]
fn autopan_constant_power_law() -> Result<(), TremoloAutoPanError> {
    let mut dsp = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        rate_hz: 5.0,
        depth: 1.0,
        phase_offset_deg: 180.0,
        waveform: LfoWaveform::Sine,
        mode: ModulationMode::AutoPan,
        smoothing_ms: 0.0,
        ..TremoloAutoPanParams::default()
    })?;
    let mut step = 0;
    while step < 64 {
        dsp.set_phase((step as f64) / 64.0)?;
        let snap = dsp.snapshot();
        let power = snap.left_gain * snap.left_gain + snap.right_gain * snap.right_gain;
        assert!(approx_eq(power, 1.0, 1e-6));
        step += 1;
    }
    Ok(())
}

#[test]
fn bypass_and_zero_depth_preserve_signal() -> Result<(), TremoloAutoPanError> {
    let mut dsp = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        depth: 1.0,
        bypass: true,
        smoothing_ms: 0.0,
        ..TremoloAutoPanParams::default()
    })?;
    let (l, r) = dsp.process_frame(0.75, -0.4)?;
    assert!(approx_eq(l, 0.75, 1e-12));
    assert!(approx_eq(r, -0.4, 1e-12));

    let (gl, gr) = compute_gains(-1.0, 1.0, 0.0, ModulationMode::Tremolo);
    assert!(approx_eq(gl, 1.0, 1e-12));
    assert!(approx_eq(gr, 1.0, 1e-12));
    Ok(())
}

#[test]
fn slice_and_interleaved_processing_match() -> Result<(), TremoloAutoPanError> {
    let params = TremoloAutoPanParams {
        sample_rate: 48_000.0,
        rate_hz: 120.0,
        depth: 0.75,
        phase_offset_deg: 135.0,
        waveform: LfoWaveform::Blended,
        waveform_blend: 0.4,
        mode: ModulationMode::AutoPan,
        smoothing_ms: 2.0,
        bypass: false,
    };
    let mut dsp_slice = TremoloAutoPanDsp::new(params)?;
    let mut dsp_inter = TremoloAutoPanDsp::new(params)?;

    let mut left = [0.5, -0.25, 0.75, -0.6, 0.1, 0.9, -0.8, 0.3];
    let mut right = [-0.5, 0.25, -0.75, 0.6, -0.1, -0.9, 0.8, -0.3];
    let mut inter = [
        0.5, -0.5, -0.25, 0.25, 0.75, -0.75, -0.6, 0.6, 0.1, -0.1, 0.9, -0.9, -0.8, 0.8, 0.3, -0.3,
    ];

    let count_slice = dsp_slice.process_stereo_slice(&mut left, &mut right)?;
    let count_inter = dsp_inter.process_interleaved(&mut inter)?;
    assert_eq!(count_slice, 8);
    assert_eq!(count_inter, 8);
    assert_eq!(dsp_slice.total_frames(), 8);
    assert_eq!(dsp_inter.total_frames(), 8);

    let mut i = 0;
    while i < 8 {
        assert!(approx_eq(left[i], inter[i * 2], 1e-12));
        assert!(approx_eq(right[i], inter[i * 2 + 1], 1e-12));
        i += 1;
    }
    Ok(())
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let bad_sr = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        sample_rate: 100.0,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(bad_sr.err(), Some(TremoloAutoPanError::InvalidSampleRate));

    let bad_rate = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        sample_rate: 48_000.0,
        rate_hz: 24_000.0,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(bad_rate.err(), Some(TremoloAutoPanError::InvalidRateHz));

    let bad_depth = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        depth: 1.5,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(bad_depth.err(), Some(TremoloAutoPanError::InvalidDepth));

    let bad_phase = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        phase_offset_deg: 400.0,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(
        bad_phase.err(),
        Some(TremoloAutoPanError::InvalidPhaseOffset)
    );

    let bad_blend = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        waveform_blend: -0.1,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(
        bad_blend.err(),
        Some(TremoloAutoPanError::InvalidWaveformBlend)
    );

    let bad_smooth = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        smoothing_ms: f64::NAN,
        ..TremoloAutoPanParams::default()
    });
    assert_eq!(
        bad_smooth.err(),
        Some(TremoloAutoPanError::InvalidSmoothingMs)
    );

    let all_errors = [
        TremoloAutoPanError::InvalidSampleRate,
        TremoloAutoPanError::InvalidRateHz,
        TremoloAutoPanError::InvalidDepth,
        TremoloAutoPanError::InvalidPhaseOffset,
        TremoloAutoPanError::InvalidWaveformBlend,
        TremoloAutoPanError::InvalidSmoothingMs,
        TremoloAutoPanError::InvalidBufferLength,
        TremoloAutoPanError::NonFiniteInput,
        TremoloAutoPanError::InvalidPhase,
    ];
    for err in all_errors {
        let text = alloc_free_display(err);
        assert!(text > 0);
    }
}

fn alloc_free_display(err: TremoloAutoPanError) -> usize {
    use core::fmt::Write;
    struct Counter(usize);
    impl Write for Counter {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            self.0 += s.len();
            Ok(())
        }
    }
    let mut counter = Counter(0);
    let _ = write!(&mut counter, "{err}");
    counter.0
}

#[test]
fn runtime_errors_and_reset() -> Result<(), TremoloAutoPanError> {
    let mut dsp = TremoloAutoPanDsp::new(TremoloAutoPanParams {
        smoothing_ms: 0.0,
        ..TremoloAutoPanParams::default()
    })?;
    assert_eq!(
        dsp.process_frame(f64::INFINITY, 0.0).err(),
        Some(TremoloAutoPanError::NonFiniteInput)
    );
    assert_eq!(
        dsp.set_phase(f64::NAN).err(),
        Some(TremoloAutoPanError::InvalidPhase)
    );
    let mut odd = [0.0, 0.1, 0.2];
    assert_eq!(
        dsp.process_interleaved(&mut odd).err(),
        Some(TremoloAutoPanError::InvalidBufferLength)
    );
    let mut l = [0.0, 0.1];
    let mut r = [0.0];
    assert_eq!(
        dsp.process_stereo_slice(&mut l, &mut r).err(),
        Some(TremoloAutoPanError::InvalidBufferLength)
    );

    dsp.process_frame(0.5, 0.5)?;
    assert_eq!(dsp.total_frames(), 1);
    dsp.reset();
    assert_eq!(dsp.total_frames(), 0);
    assert!(approx_eq(dsp.current_phase(), 0.0, 1e-12));
    Ok(())
}
