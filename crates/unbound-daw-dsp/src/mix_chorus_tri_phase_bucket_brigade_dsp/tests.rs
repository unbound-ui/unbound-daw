use super::*;

#[test]
fn presets_pass_validation() {
    assert!(
        TriPhaseBbdParams::classic_tri_stereo(48_000.0)
            .validate()
            .is_ok()
    );
    assert!(
        TriPhaseBbdParams::subtle_ensemble(44_100.0)
            .validate()
            .is_ok()
    );
    assert!(
        TriPhaseBbdParams::wide_analog_pad(96_000.0)
            .validate()
            .is_ok()
    );
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let mut p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    p.sample_rate_hz = 1000.0;
    let err = p.validate().err();
    assert_eq!(err, Some(TriPhaseBbdError::InvalidSampleRate));
    assert!(
        TriPhaseBbdError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    p.lfo_rate_hz = f32::NAN;
    assert_eq!(
        p.validate().err(),
        Some(TriPhaseBbdError::NonFiniteParameter)
    );
    assert!(
        TriPhaseBbdError::NonFiniteParameter
            .as_str()
            .contains("NaN")
    );

    p = TriPhaseBbdParams::classic_tri_stereo(192_000.0);
    p.base_delay_ms = 40.0;
    p.depth_ms = 10.0;
    assert_eq!(
        p.validate().err(),
        Some(TriPhaseBbdError::DelayExceedsCapacity)
    );
    assert!(
        TriPhaseBbdError::DelayExceedsCapacity
            .as_str()
            .contains("缓冲容量")
    );
}

#[test]
fn tri_phase_lfo_outputs_balanced_120_degree_offsets() {
    let mut lfo = TriPhaseLfo::new(1.0, 48_000.0, LfoWaveform::Sine);
    for _ in 0..480 {
        let p = lfo.next_tri_phase();
        let sum = p[0] + p[1] + p[2];
        assert!(sum.abs() < 1.0e-3);
        for v in p {
            assert!(v >= -1.0001 && v <= 1.0001);
        }
    }
}

#[test]
fn sine_turns_matches_cardinal_points() {
    assert!((sin_turns(0.0)).abs() < 1.0e-6);
    assert!((sin_turns(0.25) - 1.0).abs() < 1.0e-6);
    assert!((sin_turns(0.5)).abs() < 1.0e-6);
    assert!((sin_turns(0.75) + 1.0).abs() < 1.0e-6);
    assert!((sin_turns(1.0)).abs() < 1.0e-6);
}

#[test]
fn lock_free_param_bank_updates_epoch_and_applies() {
    let initial = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    let bank = LockFreeParamBank::new(initial).ok();
    assert!(bank.is_some());
    let Some(bank) = bank else {
        return;
    };

    let chorus_res = TriPhaseBbdChorus::new(initial);
    assert!(chorus_res.is_ok());
    let Ok(mut chorus) = chorus_res else {
        return;
    };
    assert!(!chorus.apply_atomic_updates(&bank));

    let updated = TriPhaseBbdParams::subtle_ensemble(48_000.0);
    let stored = bank.store_params(updated);
    assert_eq!(stored, Ok(2));
    assert!(chorus.apply_atomic_updates(&bank));
    assert_eq!(chorus.telemetry().active_epoch, 2);
    assert_eq!(chorus.params(), updated);
    assert!(!chorus.apply_atomic_updates(&bank));
}

#[test]
fn interpolation_modes_produce_finite_stereo_output() {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::AllpassThiran,
    ];
    for mode in modes {
        let mut p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
        p.interpolation = mode;
        let Ok(mut chorus) = TriPhaseBbdChorus::new(p) else {
            return;
        };
        let mut energy = 0.0f32;
        for i in 0..1024 {
            let phase = (i as f64) * 440.0 / 48_000.0;
            let x = (sin_turns(phase) * 0.4) as f32;
            let (ol, or) = chorus.process_sample(x, -x * 0.8);
            assert!(ol.is_finite());
            assert!(or.is_finite());
            energy += ol * ol + or * or;
        }
        assert!(energy > 1.0);
        assert_eq!(chorus.telemetry().frames_processed, 1024);
        assert_eq!(chorus.telemetry().non_finite_clamps, 0);
    }
}

#[test]
fn block_processing_and_mismatch_handling() {
    let p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    let Ok(mut chorus) = TriPhaseBbdChorus::new(p) else {
        return;
    };
    let in_l = [0.25f32; 64];
    let in_r = [0.25f32; 64];
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];
    let processed = chorus.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert_eq!(processed, Ok(64));

    let mut short_out = [0.0f32; 32];
    let bad = chorus.process_block(&in_l, &in_r, &mut short_out, &mut out_r);
    assert_eq!(bad, Err(TriPhaseBbdError::BufferLengthMismatch));

    let mut ip_l = [0.1f32; 32];
    let mut ip_r = [-0.1f32; 32];
    let ip_res = chorus.process_block_in_place(&mut ip_l, &mut ip_r);
    assert_eq!(ip_res, Ok(32));
}

#[test]
fn non_finite_inputs_are_clamped_and_counted() {
    let p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    let Ok(mut chorus) = TriPhaseBbdChorus::new(p) else {
        return;
    };
    let (ol, or) = chorus.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(chorus.telemetry().non_finite_clamps, 2);
}

#[test]
fn reset_clears_delay_state_and_telemetry() {
    let p = TriPhaseBbdParams::classic_tri_stereo(48_000.0);
    let Ok(mut chorus) = TriPhaseBbdChorus::new(p) else {
        return;
    };
    for _ in 0..512 {
        let _ = chorus.process_sample(0.6, 0.6);
    }
    assert!(chorus.telemetry().frames_processed == 512);
    chorus.reset();
    assert_eq!(chorus.telemetry().frames_processed, 0);
    assert_eq!(chorus.telemetry().peak_output_abs, 0.0);
    let (ol, or) = chorus.process_sample(0.0, 0.0);
    assert_eq!(ol, 0.0);
    assert_eq!(or, 0.0);
}

#[test]
fn soft_clip_bbd_is_bounded_and_odd_symmetric() {
    let a = soft_clip_bbd(0.75, 1.2);
    let b = soft_clip_bbd(-0.75, 1.2);
    assert!((a + b).abs() < 1.0e-6);
    assert!(soft_clip_bbd(10.0, 2.0).abs() <= MAX_OUTPUT_ABS);
}
