use super::{
    AutoWahBank, AutoWahConfig, AutoWahError, AutoWahFilterMode, AutoWahSvfDsp, DetectorMode,
    StereoAutoWahSvfDsp, SweepCurve, SweepDirection, map_sweep_cutoff_hz,
};

#[test]
fn rejects_invalid_config_with_chinese_messages() {
    let mut cfg = AutoWahConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = AutoWahSvfDsp::new(cfg).err();
    assert!(matches!(err, Some(AutoWahError::InvalidSampleRate { .. })));
    if let Some(e) = err {
        assert!(format!("{}", e).contains("采样率"));
    }

    let mut cfg2 = AutoWahConfig::default();
    cfg2.base_cutoff_hz = 2_000.0;
    cfg2.max_cutoff_hz = 1_000.0;
    let err2 = AutoWahSvfDsp::new(cfg2).err();
    assert!(matches!(
        err2,
        Some(AutoWahError::CutoffOrderViolation { .. })
    ));
    if let Some(e) = err2 {
        assert!(format!("{}", e).contains("频率范围顺序错误"));
    }
}

#[test]
fn sweep_mapping_respects_direction_and_curves() {
    let (norm_lin, fc_lin) = map_sweep_cutoff_hz(
        0.5,
        1.0,
        200.0,
        3_200.0,
        SweepDirection::Up,
        SweepCurve::Linear,
    );
    let (norm_exp, fc_exp) = map_sweep_cutoff_hz(
        0.5,
        1.0,
        200.0,
        3_200.0,
        SweepDirection::Up,
        SweepCurve::Exponential,
    );
    let (norm_sc, _) = map_sweep_cutoff_hz(
        0.5,
        1.0,
        200.0,
        3_200.0,
        SweepDirection::Up,
        SweepCurve::SCurve,
    );
    let (norm_down, fc_down) = map_sweep_cutoff_hz(
        1.0,
        1.0,
        200.0,
        3_200.0,
        SweepDirection::Down,
        SweepCurve::Linear,
    );
    assert!((norm_lin - 0.5).abs() < 1.0e-9);
    assert!((norm_exp - 0.25).abs() < 1.0e-9);
    assert!((norm_sc - 0.5).abs() < 1.0e-9);
    assert!(fc_lin > fc_exp);
    assert!((norm_down - 0.0).abs() < 1.0e-9);
    assert!((fc_down - 200.0).abs() < 1.0e-6);
}

#[test]
fn envelope_follower_sweeps_cutoff_up_and_down() {
    let cfg = AutoWahConfig {
        detector: DetectorMode::Peak,
        attack_ms: 2.0,
        release_ms: 50.0,
        sensitivity: 1.5,
        ..AutoWahConfig::default()
    };
    let mut dsp = AutoWahSvfDsp::new(cfg).ok();
    assert!(dsp.is_some());
    if let Some(ref mut d) = dsp {
        let low_fc = d.last_telemetry().cutoff_hz;
        let mut i = 0;
        while i < 600 {
            let _ = d.process_sample(0.8);
            i += 1;
        }
        let peak_fc = d.last_telemetry().cutoff_hz;
        assert!(peak_fc > low_fc * 4.0);
        let mut j = 0;
        while j < 8_000 {
            let _ = d.process_sample(0.0);
            j += 1;
        }
        let decayed_fc = d.last_telemetry().cutoff_hz;
        assert!(decayed_fc < peak_fc * 0.35);
    }
}

#[test]
fn sensitivity_smoother_ramps_without_step_jump() {
    let cfg = AutoWahConfig {
        sensitivity: 0.2,
        sensitivity_smooth_ms: 40.0,
        ..AutoWahConfig::default()
    };
    let mut dsp = AutoWahSvfDsp::new(cfg).ok();
    assert!(dsp.is_some());
    if let Some(ref mut d) = dsp {
        assert!(d.set_sensitivity(3.0).is_ok());
        let _ = d.process_sample(0.5);
        let first = d.last_telemetry().smoothed_sensitivity;
        assert!(first > 0.2 && first < 0.3);
        let mut i = 0;
        while i < 12_000 {
            let _ = d.process_sample(0.5);
            i += 1;
        }
        let settled = d.last_telemetry().smoothed_sensitivity;
        assert!((settled - 3.0).abs() < 0.05);
    }
}

#[test]
fn sanitizes_non_finite_inputs() {
    let mut dsp = AutoWahSvfDsp::new(AutoWahConfig::default()).ok();
    assert!(dsp.is_some());
    if let Some(ref mut d) = dsp {
        let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.25, -0.25];
        for s in bad {
            let y = d.process_sample(s);
            assert!(y.is_finite());
        }
    }
}

#[test]
fn all_filter_modes_produce_finite_distinct_outputs() {
    let modes = [
        AutoWahFilterMode::LowPass,
        AutoWahFilterMode::BandPass,
        AutoWahFilterMode::HighPass,
        AutoWahFilterMode::Notch,
        AutoWahFilterMode::Peak,
    ];
    let mut finals = [0.0; 5];
    let mut idx = 0;
    while idx < modes.len() {
        let cfg = AutoWahConfig {
            mode: modes[idx],
            resonance_q: 4.0,
            ..AutoWahConfig::default()
        };
        let mut dsp = AutoWahSvfDsp::new(cfg).ok();
        assert!(dsp.is_some());
        if let Some(ref mut d) = dsp {
            let mut k = 0;
            let mut out = 0.0;
            while k < 128 {
                let s = if k % 2 == 0 { 0.4 } else { -0.4 };
                out = d.process_sample(s);
                assert!(out.is_finite());
                k += 1;
            }
            finals[idx] = out;
        }
        idx += 1;
    }
    assert!((finals[0] - finals[2]).abs() > 1.0e-4);
    assert!((finals[1] - finals[3]).abs() > 1.0e-4);
}

#[test]
fn stereo_linked_and_bank_and_sidechain_operate() {
    let cfg = AutoWahConfig {
        detector: DetectorMode::Rms,
        ..AutoWahConfig::default()
    };
    let mut stereo = StereoAutoWahSvfDsp::new(cfg).ok();
    assert!(stereo.is_some());
    if let Some(ref mut s) = stereo {
        let mut i = 0;
        while i < 200 {
            let (l, r) = s.process_frame(0.7, 0.0);
            assert!(l.is_finite() && r.is_finite());
            i += 1;
        }
        assert!(s.last_telemetry().envelope_level > 0.2);
    }

    let mut mono = AutoWahSvfDsp::new(cfg).ok();
    assert!(mono.is_some());
    if let Some(ref mut m) = mono {
        let y = m.process_with_sidechain(0.0, 0.9);
        assert!(y.is_finite());
        assert!(m.last_telemetry().envelope_level > 0.0);
    }

    let mut bank: Option<AutoWahBank<4>> = AutoWahBank::new(cfg).ok();
    assert!(bank.is_some());
    if let Some(ref mut b) = bank {
        let out = b.process_frame([0.1, 0.2, -0.1, -0.2]);
        for v in out {
            assert!(v.is_finite());
        }
        b.reset_all();
    }
}
