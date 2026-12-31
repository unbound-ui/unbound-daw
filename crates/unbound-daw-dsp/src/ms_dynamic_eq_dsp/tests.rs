use super::{
    BandParams, BandTarget, DetectionMode, FilterShape, GlobalParams, MsDynamicEq,
    MsDynamicEqError, StereoMode, db_to_lin, lin_to_db, ms_decode, ms_encode, sin_f32,
};

const SR: f32 = 48000.0;
const TAU: f32 = core::f32::consts::TAU;

fn make_eq(sample_rate: f32) -> MsDynamicEq {
    match MsDynamicEq::new(sample_rate) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            loop {}
        }
    }
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in samples {
        sum += s * s;
    }
    let mean = sum / (samples.len() as f32);
    if mean <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((mean.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + mean / y);
    y = 0.5 * (y + mean / y);
    y = 0.5 * (y + mean / y);
    y
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let err = match MsDynamicEq::new(1000.0) {
        Ok(_) => return assert!(false, "预期低采样率报错"),
        Err(e) => e,
    };
    assert_eq!(err, MsDynamicEqError::InvalidSampleRate);
    assert!(err.message().contains("采样率"));

    let mut eq = make_eq(SR);
    assert_eq!(
        eq.set_band_params(8, BandParams::default()),
        Err(MsDynamicEqError::InvalidBandIndex)
    );

    let mut bad_band = BandParams::default();
    bad_band.freq_hz = 5.0;
    assert_eq!(
        eq.set_band_params(0, bad_band),
        Err(MsDynamicEqError::InvalidFrequency)
    );

    bad_band = BandParams::default();
    bad_band.ratio = 0.5;
    assert_eq!(
        eq.set_band_params(0, bad_band),
        Err(MsDynamicEqError::InvalidRatio)
    );

    bad_band = BandParams::default();
    bad_band.sc_link = 1.5;
    assert_eq!(
        eq.set_band_params(0, bad_band),
        Err(MsDynamicEqError::InvalidSidechainLink)
    );

    let mut bad_global = GlobalParams::default();
    bad_global.mix = -0.1;
    assert_eq!(
        eq.set_global_params(bad_global),
        Err(MsDynamicEqError::InvalidMix)
    );

    assert_eq!(
        eq.process_frame_checked(f32::NAN, 0.0),
        Err(MsDynamicEqError::InvalidChannelPair)
    );

    let in_l = [0.0_f32; 8];
    let in_r = [0.0_f32; 4];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    assert_eq!(
        eq.process_planar(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(MsDynamicEqError::BufferLengthMismatch)
    );
}

#[test]
fn ms_matrix_roundtrip_is_unity() {
    let pairs = [
        (0.0, 0.0),
        (1.0, 1.0),
        (1.0, -1.0),
        (0.65, -0.25),
        (-0.8, 0.3),
    ];
    for &(l, r) in &pairs {
        let (m, s) = ms_encode(l, r);
        let (dl, dr) = ms_decode(m, s);
        assert!((dl - l).abs() < 1.0e-6);
        assert!((dr - r).abs() < 1.0e-6);
    }
}

#[test]
fn db_conversions_are_accurate() {
    assert!((db_to_lin(0.0) - 1.0).abs() < 1.0e-4);
    assert!((db_to_lin(6.0206) - 2.0).abs() < 1.0e-3);
    assert!((db_to_lin(-6.0206) - 0.5).abs() < 1.0e-3);
    assert!((lin_to_db(1.0)).abs() < 1.0e-3);
    assert!((lin_to_db(2.0) - 6.0206).abs() < 0.05);
}

#[test]
fn mid_only_dynamic_cut_leaves_side_untouched() {
    let mut eq = make_eq(SR);
    let band = BandParams {
        enabled: true,
        target: BandTarget::Primary,
        shape: FilterShape::Bell,
        detection: DetectionMode::Rms,
        freq_hz: 1000.0,
        q: 1.5,
        static_gain_db: 0.0,
        threshold_db: -24.0,
        ratio: 4.0,
        knee_db: 4.0,
        range_db: -12.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        sc_link: 0.0,
        ..BandParams::default()
    };
    assert!(eq.set_band_params(0, band).is_ok());

    let mut side_err_max = 0.0_f32;
    let mut mid_in = [0.0_f32; 512];
    let mut mid_out = [0.0_f32; 512];
    let n = 4096;
    for i in 0..n {
        let t = i as f32 / SR;
        let m = 0.6 * sin_f32(TAU * 1000.0 * t);
        let s = 0.25 * sin_f32(TAU * 1000.0 * t + 0.7);
        let (l, r) = ms_decode(m, s);
        let (ol, or) = eq.process_frame(l, r);
        let (om, os) = ms_encode(ol, or);
        let err = (os - s).abs();
        if err > side_err_max {
            side_err_max = err;
        }
        if i >= n - 512 {
            mid_in[i - (n - 512)] = m;
            mid_out[i - (n - 512)] = om;
        }
    }

    assert!(
        side_err_max < 1.0e-5,
        "Side 通道不应被修改: {}",
        side_err_max
    );
    assert!(
        rms(&mid_out) < rms(&mid_in) * 0.65,
        "Mid 通道应发生明显动态衰减"
    );
    assert!(eq.meter().bands[0].primary_dyn_gain_db < -3.0);
}

#[test]
fn side_only_dynamic_boost_lifts_quiet_stereo_content() {
    let mut eq = make_eq(SR);
    let band = BandParams {
        enabled: true,
        target: BandTarget::Secondary,
        shape: FilterShape::Bell,
        detection: DetectionMode::Peak,
        freq_hz: 2000.0,
        q: 1.0,
        static_gain_db: 0.0,
        threshold_db: -30.0,
        ratio: 4.0,
        knee_db: 4.0,
        range_db: 9.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        sc_link: 0.0,
        ..BandParams::default()
    };
    assert!(eq.set_band_params(1, band).is_ok());

    let mut side_in = [0.0_f32; 512];
    let mut side_out = [0.0_f32; 512];
    let n = 4096;
    for i in 0..n {
        let t = i as f32 / SR;
        let s = 0.5 * sin_f32(TAU * 2000.0 * t);
        let (l, r) = ms_decode(0.0, s);
        let (ol, or) = eq.process_frame(l, r);
        let (_, os) = ms_encode(ol, or);
        if i >= n - 512 {
            side_in[i - (n - 512)] = s;
            side_out[i - (n - 512)] = os;
        }
    }

    assert!(rms(&side_out) > rms(&side_in) * 1.4);
    assert!(eq.meter().bands[1].secondary_dyn_gain_db > 3.0);
}

#[test]
fn delta_listen_and_bypass_and_width_behave_as_expected() {
    let mut eq = make_eq(SR);
    let band = BandParams {
        enabled: true,
        target: BandTarget::Linked,
        shape: FilterShape::HighShelf,
        freq_hz: 3000.0,
        static_gain_db: 6.0,
        range_db: 0.0,
        ..BandParams::default()
    };
    assert!(eq.set_band_params(2, band).is_ok());

    let mut g = GlobalParams::default();
    g.bypass = true;
    assert!(eq.set_global_params(g).is_ok());
    let (bl, br) = eq.process_frame(0.4, -0.2);
    assert!((bl - 0.4).abs() < 1.0e-6);
    assert!((br + 0.2).abs() < 1.0e-6);

    g.bypass = false;
    g.width = 0.0;
    assert!(eq.set_global_params(g).is_ok());
    let (ml, mr) = eq.process_frame(0.8, -0.4);
    assert!((ml - mr).abs() < 1.0e-6);

    g.width = 1.0;
    g.delta_listen = true;
    assert!(eq.set_global_params(g).is_ok());
    let (dl, dr) = eq.process_frame(0.0, 0.0);
    assert!(dl.is_finite() && dr.is_finite());

    let mut eq_static = make_eq(SR);
    assert!(eq_static.set_band_params(2, band).is_ok());
    let resp_high = eq_static.magnitude_response_db(BandTarget::Primary, 12000.0);
    let resp_low = eq_static.magnitude_response_db(BandTarget::Primary, 100.0);
    assert!(resp_high > 4.5);
    assert!(resp_low.abs() < 0.5);
}

#[test]
fn external_sidechain_and_stereo_mode_and_tilt_work() {
    let mut eq = make_eq(SR);
    let mut g = GlobalParams::default();
    g.mode = StereoMode::Stereo;
    assert!(eq.set_global_params(g).is_ok());

    let band = BandParams {
        enabled: true,
        target: BandTarget::Primary,
        shape: FilterShape::Tilt,
        detection: DetectionMode::Peak,
        freq_hz: 1000.0,
        q: 0.707,
        static_gain_db: 0.0,
        threshold_db: -20.0,
        ratio: 6.0,
        knee_db: 2.0,
        range_db: -10.0,
        attack_ms: 1.0,
        release_ms: 50.0,
        external_sidechain: true,
        ..BandParams::default()
    };
    assert!(eq.set_band_params(3, band).is_ok());

    for i in 0..2048 {
        let t = i as f32 / SR;
        let sc = 0.8 * sin_f32(TAU * 1000.0 * t);
        let (ol, or) = eq.process_frame_with_sc(0.1, 0.1, sc, 0.0);
        assert!(ol.is_finite() && or.is_finite());
    }
    assert!(eq.meter().bands[3].primary_dyn_gain_db < -3.0);

    eq.reset();
    assert_eq!(eq.meter().bands[3].primary_dyn_gain_db, 0.0);
}

#[test]
fn non_finite_inputs_are_sanitized_in_realtime_path() {
    let mut eq = make_eq(SR);
    let mut band = BandParams::default();
    band.enabled = true;
    assert!(eq.set_band_params(0, band).is_ok());
    let (l, r) = eq.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite() && r.is_finite());
}

#[test]
fn planar_block_processing_matches_frame_processing() {
    let mut eq_a = make_eq(SR);
    let mut eq_b = make_eq(SR);
    let band = BandParams {
        enabled: true,
        target: BandTarget::Linked,
        shape: FilterShape::LowShelf,
        freq_hz: 180.0,
        q: 0.8,
        static_gain_db: -3.0,
        threshold_db: -18.0,
        ratio: 3.0,
        range_db: -6.0,
        ..BandParams::default()
    };
    assert!(eq_a.set_band_params(0, band).is_ok());
    assert!(eq_b.set_band_params(0, band).is_ok());

    let mut in_l = [0.0_f32; 64];
    let mut in_r = [0.0_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    for i in 0..64 {
        let t = i as f32 / SR;
        in_l[i] = 0.5 * sin_f32(TAU * 120.0 * t);
        in_r[i] = 0.4 * sin_f32(TAU * 120.0 * t + 0.5);
    }

    assert!(
        eq_a.process_planar(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    for i in 0..64 {
        let (fl, fr) = eq_b.process_frame(in_l[i], in_r[i]);
        assert!((out_l[i] - fl).abs() < 1.0e-6);
        assert!((out_r[i] - fr).abs() < 1.0e-6);
    }
}
