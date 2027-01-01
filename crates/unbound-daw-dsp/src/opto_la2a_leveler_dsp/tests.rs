use super::{OptoError, OptoLevelerDsp, OptoMode, OptoParams};

fn make_default_dsp() -> OptoLevelerDsp {
    match OptoLevelerDsp::new(OptoParams::default()) {
        Ok(dsp) => dsp,
        Err(_) => OptoLevelerDsp {
            params: OptoParams::default(),
            left_cell: super::OptoCellState::new(),
            right_cell: super::OptoCellState::new(),
            dc_x1_l: 0.0,
            dc_y1_l: 0.0,
            dc_x1_r: 0.0,
            dc_y1_r: 0.0,
            attack_coeff: 0.002,
            fast_release_coeff: 0.0003,
            memory_charge_coeff: 0.00006,
            memory_decay_coeff: 0.000005,
            emphasis_coeff: 0.2,
            dc_coeff: 0.998,
            makeup_lin: 1.0,
            last_telemetry: super::OptoTelemetry::default(),
            sample_counter: 0,
        },
    }
}

#[test]
fn validates_invalid_parameters_with_chinese_errors() {
    let cases = [
        (
            OptoParams {
                sample_rate_hz: 4_000.0,
                ..OptoParams::default()
            },
            OptoError::InvalidSampleRate,
        ),
        (
            OptoParams {
                sample_rate_hz: f32::NAN,
                ..OptoParams::default()
            },
            OptoError::InvalidSampleRate,
        ),
        (
            OptoParams {
                peak_reduction: 120.0,
                ..OptoParams::default()
            },
            OptoError::InvalidPeakReduction,
        ),
        (
            OptoParams {
                makeup_gain_db: 50.0,
                ..OptoParams::default()
            },
            OptoError::InvalidGainDb,
        ),
        (
            OptoParams {
                mix: -0.1,
                ..OptoParams::default()
            },
            OptoError::InvalidMix,
        ),
        (
            OptoParams {
                hf_emphasis: 101.0,
                ..OptoParams::default()
            },
            OptoError::InvalidEmphasis,
        ),
        (
            OptoParams {
                stereo_link: 1.5,
                ..OptoParams::default()
            },
            OptoError::InvalidStereoLink,
        ),
        (
            OptoParams {
                tube_warmth: -0.2,
                ..OptoParams::default()
            },
            OptoError::InvalidTubeWarmth,
        ),
    ];

    for (params, want) in cases {
        let res = OptoLevelerDsp::new(params);
        assert_eq!(res, Err(want));
        assert!(!want.message_zh().is_empty());
        assert!(!want.message_zh().is_ascii());
    }
}

#[test]
fn zero_peak_reduction_leaves_signal_uncompressed() {
    let params = OptoParams {
        peak_reduction: 0.0,
        tube_warmth: 0.0,
        makeup_gain_db: 0.0,
        ..OptoParams::default()
    };
    let mut dsp = make_default_dsp();
    assert_eq!(dsp.set_params(params), Ok(()));
    assert_eq!(dsp.latency_samples(), 0);

    for _ in 0..480 {
        let _ = dsp.process_sample(0.5);
    }
    let tel = dsp.telemetry();
    assert!(tel.gain_reduction_db < 0.01);
    assert!(!tel.is_engaged);
}

#[test]
fn compress_and_limit_modes_reduce_loud_peaks() {
    let base = OptoParams {
        sample_rate_hz: 48_000.0,
        peak_reduction: 75.0,
        makeup_gain_db: 0.0,
        mix: 1.0,
        hf_emphasis: 40.0,
        stereo_link: 1.0,
        mode: OptoMode::Compress,
        bypass: false,
        tube_warmth: 0.0,
    };
    let mut comp = make_default_dsp();
    assert_eq!(comp.set_params(base), Ok(()));

    let mut lim = make_default_dsp();
    assert_eq!(
        lim.set_params(OptoParams {
            mode: OptoMode::Limit,
            ..base
        }),
        Ok(())
    );

    for _ in 0..4_800 {
        let _ = comp.process_sample(0.8);
        let _ = lim.process_sample(0.8);
    }

    assert!(comp.telemetry().gain_reduction_db > 3.0);
    assert!(lim.telemetry().gain_reduction_db > comp.telemetry().gain_reduction_db);
    assert!(lim.telemetry().is_engaged);
}

#[test]
fn dual_stage_memory_effect_releases_slower_after_sustained_load() {
    let params = OptoParams {
        sample_rate_hz: 48_000.0,
        peak_reduction: 80.0,
        tube_warmth: 0.0,
        ..OptoParams::default()
    };
    let mut short_dsp = make_default_dsp();
    let mut long_dsp = make_default_dsp();
    assert_eq!(short_dsp.set_params(params), Ok(()));
    assert_eq!(long_dsp.set_params(params), Ok(()));

    for _ in 0..960 {
        let _ = short_dsp.process_sample(0.9);
    }
    for _ in 0..48_000 {
        let _ = long_dsp.process_sample(0.9);
    }

    assert!(long_dsp.telemetry().memory_ratio > short_dsp.telemetry().memory_ratio);

    for _ in 0..9_600 {
        let _ = short_dsp.process_sample(0.0);
        let _ = long_dsp.process_sample(0.0);
    }

    assert!(long_dsp.telemetry().gain_reduction_db > short_dsp.telemetry().gain_reduction_db);
}

#[test]
fn stereo_link_matches_channels_when_fully_linked() {
    let mut dsp = make_default_dsp();
    assert_eq!(
        dsp.set_params(OptoParams {
            peak_reduction: 70.0,
            stereo_link: 1.0,
            tube_warmth: 0.0,
            ..OptoParams::default()
        }),
        Ok(())
    );

    let mut last_l = 0.0;
    let mut last_r = 0.0;
    for i in 0..4_800 {
        let sign = if (i / 24) % 2 == 0 { 1.0 } else { -1.0 };
        let (l, r) = dsp.process_stereo_sample(0.9 * sign, 0.225 * sign);
        last_l = l;
        last_r = r;
    }

    assert!(last_l.is_finite());
    assert!(last_r.is_finite());
    assert!(last_r.abs() > 0.0);
    let ratio = last_l / last_r;
    assert!((ratio - 4.0).abs() < 0.05);
}

#[test]
fn stereo_block_rejects_mismatched_lengths() {
    let mut dsp = make_default_dsp();
    let mut left = [0.1_f32; 8];
    let mut right = [0.1_f32; 4];
    let res = dsp.process_stereo_block(&mut left, &mut right);
    assert_eq!(res, Err(OptoError::InvalidBlockLength));
}

#[test]
fn bypass_and_non_finite_sanitization_work() {
    let mut dsp = make_default_dsp();
    assert_eq!(
        dsp.set_params(OptoParams {
            bypass: true,
            peak_reduction: 90.0,
            ..OptoParams::default()
        }),
        Ok(())
    );

    assert_eq!(dsp.process_sample(0.37), 0.37);
    assert_eq!(dsp.process_sample(f32::NAN), 0.0);
    assert_eq!(dsp.process_sample(f32::INFINITY), 0.0);
    assert_eq!(dsp.process_sample(f32::NEG_INFINITY), 0.0);
    assert!(!dsp.telemetry().is_engaged);
    assert_eq!(dsp.validate_state(), Ok(()));
}

#[test]
fn reset_clears_internal_memory_and_counter() {
    let mut dsp = make_default_dsp();
    let mut buf = [0.85_f32; 2_400];
    assert!(dsp.process_mono_block(&mut buf).is_ok());
    assert!(dsp.telemetry().gain_reduction_db > 0.0);
    assert_eq!(dsp.sample_counter(), 2_400);

    dsp.reset();
    assert_eq!(dsp.sample_counter(), 0);
    assert_eq!(dsp.telemetry().gain_reduction_db, 0.0);
    assert_eq!(dsp.telemetry().fast_cell_charge, 0.0);
    assert_eq!(dsp.telemetry().slow_cell_charge, 0.0);
    assert_eq!(dsp.validate_state(), Ok(()));
}

#[test]
fn hf_emphasis_increases_sensitivity_to_high_frequency_content() {
    let mut low_emph = make_default_dsp();
    let mut high_emph = make_default_dsp();
    assert_eq!(
        low_emph.set_params(OptoParams {
            peak_reduction: 65.0,
            hf_emphasis: 0.0,
            tube_warmth: 0.0,
            ..OptoParams::default()
        }),
        Ok(())
    );
    assert_eq!(
        high_emph.set_params(OptoParams {
            peak_reduction: 65.0,
            hf_emphasis: 100.0,
            tube_warmth: 0.0,
            ..OptoParams::default()
        }),
        Ok(())
    );

    for i in 0..4_800 {
        let sign = if i % 2 == 0 { 0.45 } else { -0.45 };
        let _ = low_emph.process_sample(sign);
        let _ = high_emph.process_sample(sign);
    }

    assert!(high_emph.telemetry().gain_reduction_db > low_emph.telemetry().gain_reduction_db);
}
