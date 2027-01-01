use super::{
    OptoMode, OptoT4bCompressor, OptoT4bError, OptoT4bParams, PI_F32, abs_f32, db_to_linear,
    linear_to_db,
};

fn sin_approx(phase: f32) -> f32 {
    let mut x = phase;
    while x > PI_F32 {
        x -= 2.0 * PI_F32;
    }
    while x < -PI_F32 {
        x += 2.0 * PI_F32;
    }
    let y = 1.273_239_5 * x - 0.405_284_73 * x * abs_f32(x);
    0.225 * (y * abs_f32(y) - y) + y
}

#[test]
fn validation_rejects_invalid_params_with_zh_messages() {
    let base = OptoT4bParams::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(OptoT4bError::InvalidSampleRate));
    assert!(!OptoT4bError::InvalidSampleRate.message_zh().is_empty());

    let mut bad_pr = base;
    bad_pr.peak_reduction = 1.2;
    assert_eq!(bad_pr.validate(), Err(OptoT4bError::InvalidPeakReduction));

    let mut bad_gain = base;
    bad_gain.makeup_gain_db = 45.0;
    assert_eq!(bad_gain.validate(), Err(OptoT4bError::InvalidGainDb));

    let mut bad_knee = base;
    bad_knee.knee_width_db = -1.0;
    assert_eq!(bad_knee.validate(), Err(OptoT4bError::InvalidKneeWidthDb));

    let mut bad_emph = base;
    bad_emph.r37_emphasis = f32::NAN;
    assert_eq!(bad_emph.validate(), Err(OptoT4bError::InvalidEmphasis));

    let mut bad_mix = base;
    bad_mix.mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(OptoT4bError::InvalidMix));

    let mut bad_link = base;
    bad_link.stereo_link = 2.0;
    assert_eq!(bad_link.validate(), Err(OptoT4bError::InvalidStereoLink));

    let mut bad_ratio = base;
    bad_ratio.mode = OptoMode::Custom(0.5);
    assert_eq!(bad_ratio.validate(), Err(OptoT4bError::InvalidCustomRatio));
}

#[test]
fn math_helpers_db_roundtrip_is_accurate() {
    let values = [-36.0_f32, -12.0, -6.0, 0.0, 6.0, 18.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_f32(back - db) < 0.05);
    }
}

#[test]
fn compress_and_limit_modes_differ_in_gain_reduction() {
    let comp_params = OptoT4bParams {
        peak_reduction: 0.7,
        mode: OptoMode::Compress,
        knee_width_db: 0.0,
        r37_emphasis: 0.0,
        ..OptoT4bParams::default()
    };
    let limit_params = OptoT4bParams {
        mode: OptoMode::Limit,
        ..comp_params
    };

    let mut comp = OptoT4bCompressor::new(comp_params).ok();
    let mut lim = OptoT4bCompressor::new(limit_params).ok();
    assert!(comp.is_some());
    assert!(lim.is_some());

    if let (Some(c), Some(l)) = (comp.as_mut(), lim.as_mut()) {
        for _ in 0..8_000 {
            let _ = c.process_sample_mono(0.8);
            let _ = l.process_sample_mono(0.8);
        }
        assert!(l.meter().gain_reduction_db < c.meter().gain_reduction_db - 2.0);
    }
}

#[test]
fn dual_stage_release_exhibits_phosphor_memory() {
    let params = OptoT4bParams {
        sample_rate_hz: 48_000.0,
        peak_reduction: 0.85,
        mode: OptoMode::Limit,
        r37_emphasis: 0.0,
        ..OptoT4bParams::default()
    };
    let mut short_burst = OptoT4bCompressor::new(params).ok();
    let mut long_burst = OptoT4bCompressor::new(params).ok();
    assert!(short_burst.is_some());
    assert!(long_burst.is_some());

    if let (Some(s), Some(l)) = (short_burst.as_mut(), long_burst.as_mut()) {
        for _ in 0..600 {
            let _ = s.process_sample_mono(0.9);
        }
        for _ in 0..24_000 {
            let _ = l.process_sample_mono(0.9);
        }
        let short_charge = s.meter().phosphor_charge;
        let long_charge = l.meter().phosphor_charge;
        assert!(long_charge > short_charge + 0.15);

        for _ in 0..12_000 {
            let _ = s.process_sample_mono(0.0);
            let _ = l.process_sample_mono(0.0);
        }
        assert!(abs_f32(l.meter().gain_reduction_db) > abs_f32(s.meter().gain_reduction_db));
    }
}

#[test]
fn r37_emphasis_increases_high_frequency_sensitivity() {
    let flat_params = OptoT4bParams {
        peak_reduction: 0.65,
        r37_emphasis: 0.0,
        ..OptoT4bParams::default()
    };
    let emph_params = OptoT4bParams {
        r37_emphasis: 1.0,
        ..flat_params
    };
    let mut flat = OptoT4bCompressor::new(flat_params).ok();
    let mut emph = OptoT4bCompressor::new(emph_params).ok();
    assert!(flat.is_some());
    assert!(emph.is_some());

    if let (Some(f), Some(e)) = (flat.as_mut(), emph.as_mut()) {
        let freq = 6_000.0_f32;
        let sr = 48_000.0_f32;
        for i in 0..8_000 {
            let sample = 0.5 * sin_approx(2.0 * PI_F32 * freq * (i as f32) / sr);
            let _ = f.process_sample_mono(sample);
            let _ = e.process_sample_mono(sample);
        }
        assert!(e.meter().gain_reduction_db < f.meter().gain_reduction_db - 1.5);
    }
}

#[test]
fn makeup_gain_and_parallel_mix_work_as_expected() {
    let dry_params = OptoT4bParams {
        peak_reduction: 0.8,
        makeup_gain_db: 12.0,
        mix: 0.0,
        ..OptoT4bParams::default()
    };
    let wet_params = OptoT4bParams {
        peak_reduction: 0.0,
        makeup_gain_db: 6.0,
        mix: 1.0,
        ..OptoT4bParams::default()
    };
    let mut dry = OptoT4bCompressor::new(dry_params).ok();
    let mut wet = OptoT4bCompressor::new(wet_params).ok();
    assert!(dry.is_some());
    assert!(wet.is_some());

    if let (Some(d), Some(w)) = (dry.as_mut(), wet.as_mut()) {
        let out_dry = d.process_sample_mono(0.25);
        assert!(abs_f32(out_dry - 0.25) < 1.0e-5);

        let out_wet = w.process_sample_mono(0.25);
        let expected = 0.25 * db_to_linear(6.0);
        assert!(abs_f32(out_wet - expected) < 0.01);
    }
}

#[test]
fn nan_inf_denormal_and_reset_are_safe() {
    let mut comp_opt = OptoT4bCompressor::new(OptoT4bParams::default()).ok();
    assert!(comp_opt.is_some());
    if let Some(comp) = comp_opt.as_mut() {
        let bad_inputs = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e-38,
            -1.0e-38,
        ];
        for sample in bad_inputs {
            let out = comp.process_sample_mono(sample);
            assert!(out.is_finite());
            assert_eq!(out, 0.0);
        }

        for _ in 0..2_000 {
            let _ = comp.process_sample_mono(0.8);
        }
        assert!(comp.meter().gain_reduction_db < -1.0);
        comp.reset();
        assert_eq!(comp.meter().gain_reduction_db, 0.0);
        assert_eq!(comp.meter().phosphor_charge, 0.0);
        assert_eq!(comp.meter().fast_envelope_db, 0.0);
        assert_eq!(comp.meter().slow_envelope_db, 0.0);
    }
}

#[test]
fn stereo_link_and_mismatched_buffer_handling() {
    let params = OptoT4bParams {
        peak_reduction: 0.75,
        stereo_link: 1.0,
        r37_emphasis: 0.0,
        ..OptoT4bParams::default()
    };
    let mut comp_opt = OptoT4bCompressor::new(params).ok();
    assert!(comp_opt.is_some());
    if let Some(comp) = comp_opt.as_mut() {
        let mut left = [0.8_f32; 256];
        let mut right = [0.1_f32; 256];
        let ok_res = comp.process_block_stereo(&mut left, &mut right);
        assert!(ok_res.is_ok());
        assert!(abs_f32(right[255]) < 0.1);

        let mut short_right = [0.1_f32; 128];
        let err_res = comp.process_block_stereo(&mut left, &mut short_right);
        assert_eq!(err_res, Err(OptoT4bError::InvalidBufferLength));
    }
}
