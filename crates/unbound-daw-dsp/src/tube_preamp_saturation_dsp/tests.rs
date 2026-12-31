use super::{
    OversamplingFactor, TubePreampChannel, TubePreampConfig, TubePreampError, TubePreampStereo,
    TubeTopology, abs_f64, cos_f64, sin_f64, sqrt_f64,
};

fn harmonic_magnitude(buf: &[f32], sample_rate_hz: f64, freq_hz: f64) -> f64 {
    let n = buf.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0;
    let mut im = 0.0;
    let w = core::f64::consts::TAU * freq_hz / sample_rate_hz;
    let mut i = 0;
    while i < n {
        let s = buf[i] as f64;
        let angle = w * (i as f64);
        re += s * cos_f64(angle);
        im -= s * sin_f64(angle);
        i += 1;
    }
    let inv = 2.0 / (n as f64);
    sqrt_f64(re * re + im * im) * inv
}

fn rms_f32(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in buf {
        let d = s as f64;
        sum += d * d;
    }
    sqrt_f64(sum / (buf.len() as f64))
}

#[test]
fn config_validation_rejects_out_of_range_with_zh_messages() {
    let base = TubePreampConfig::default();
    assert!(base.validate().is_ok());

    let cases = [
        (
            TubePreampConfig {
                sample_rate_hz: 4_000.0,
                ..base
            },
            TubePreampError::InvalidSampleRate,
        ),
        (
            TubePreampConfig {
                sample_rate_hz: f32::NAN,
                ..base
            },
            TubePreampError::InvalidSampleRate,
        ),
        (
            TubePreampConfig {
                input_gain_db: 30.0,
                ..base
            },
            TubePreampError::InvalidInputGainDb,
        ),
        (
            TubePreampConfig {
                drive_db: 40.0,
                ..base
            },
            TubePreampError::InvalidDriveDb,
        ),
        (
            TubePreampConfig {
                bias: -0.95,
                ..base
            },
            TubePreampError::InvalidBias,
        ),
        (
            TubePreampConfig {
                warmth: 1.5,
                ..base
            },
            TubePreampError::InvalidWarmth,
        ),
        (
            TubePreampConfig {
                sag_amount: -0.1,
                ..base
            },
            TubePreampError::InvalidSagAmount,
        ),
        (
            TubePreampConfig {
                sag_release_ms: 900.0,
                ..base
            },
            TubePreampError::InvalidSagReleaseMs,
        ),
        (
            TubePreampConfig {
                coupling_hp_hz: 1.0,
                ..base
            },
            TubePreampError::InvalidCouplingHpHz,
        ),
        (
            TubePreampConfig {
                transformer_lp_hz: 24_000.0,
                ..base
            },
            TubePreampError::InvalidTransformerLpHz,
        ),
        (
            TubePreampConfig { mix: 1.2, ..base },
            TubePreampError::InvalidMix,
        ),
        (
            TubePreampConfig {
                output_trim_db: -30.0,
                ..base
            },
            TubePreampError::InvalidOutputTrimDb,
        ),
    ];

    for (cfg, expected) in cases {
        let err = cfg.validate().err();
        assert_eq!(err, Some(expected));
        assert!(!expected.message_zh().is_empty());
        assert!(
            expected
                .message_zh()
                .chars()
                .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
        );
    }
}

#[test]
fn silence_in_produces_zero_drift_silence_out() {
    let cfg = TubePreampConfig::default();
    let res = TubePreampChannel::new(cfg);
    assert!(res.is_ok());
    let mut ch = match res {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut block = [0.0_f32; 512];
    assert!(ch.process_block(&mut block).is_ok());
    for &s in &block {
        assert!(s.is_finite());
        assert!(abs_f64(s as f64) < 1.0e-6);
    }
    assert_eq!(ch.telemetry().processed_samples, 512);
    assert_eq!(ch.telemetry().clipped_guard_count, 0);
}

#[test]
fn triode_produces_stronger_even_harmonics_than_symmetric_transformer() {
    let sr = 48_000.0;
    let freq = 1_000.0;
    let total = 2400;
    let measure_start = 480;

    let run = |topology: TubeTopology, bias: f32| -> (f64, f64, f64) {
        let cfg = TubePreampConfig {
            sample_rate_hz: sr as f32,
            topology,
            oversampling: OversamplingFactor::X4,
            drive_db: 18.0,
            bias,
            warmth: 0.0,
            sag_amount: 0.0,
            mix: 1.0,
            auto_gain_compensation: false,
            dc_block_enabled: true,
            ..TubePreampConfig::default()
        };
        let mut ch = match TubePreampChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => return (0.0, 0.0, 0.0),
        };
        let mut out = [0.0_f32; 2400];
        let mut i = 0;
        while i < total {
            let x = (0.35 * sin_f64(core::f64::consts::TAU * freq * (i as f64) / sr)) as f32;
            out[i] = match ch.process_sample(x) {
                Ok(v) => v,
                Err(_) => return (0.0, 0.0, 0.0),
            };
            i += 1;
        }
        let slice = &out[measure_start..];
        (
            harmonic_magnitude(slice, sr, freq),
            harmonic_magnitude(slice, sr, freq * 2.0),
            harmonic_magnitude(slice, sr, freq * 3.0),
        )
    };

    let (h1_tri, h2_tri, _) = run(TubeTopology::Triode12Ax7, 0.35);
    let (h1_xfm, h2_xfm, h3_xfm) = run(TubeTopology::ClassATransformer, 0.0);

    assert!(h1_tri > 0.1 && h1_xfm > 0.1);
    let tri_even_ratio = h2_tri / h1_tri;
    let xfm_even_ratio = h2_xfm / h1_xfm;
    let xfm_odd_ratio = h3_xfm / h1_xfm;
    assert!(tri_even_ratio > xfm_even_ratio * 3.0);
    assert!(xfm_odd_ratio > 0.01);
}

#[test]
fn pentode_generates_strong_third_harmonic_under_overdrive() {
    let sr = 48_000.0;
    let freq = 750.0;
    let cfg = TubePreampConfig {
        sample_rate_hz: sr as f32,
        topology: TubeTopology::PentodeEf86,
        oversampling: OversamplingFactor::X4,
        drive_db: 24.0,
        bias: 0.0,
        warmth: 0.0,
        sag_amount: 0.0,
        mix: 1.0,
        auto_gain_compensation: false,
        ..TubePreampConfig::default()
    };
    let mut ch = match TubePreampChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut out = [0.0_f32; 1920];
    let mut i = 0;
    while i < out.len() {
        let x = (0.4 * sin_f64(core::f64::consts::TAU * freq * (i as f64) / sr)) as f32;
        out[i] = match ch.process_sample(x) {
            Ok(v) => v,
            Err(_) => return,
        };
        i += 1;
    }
    let slice = &out[384..];
    let h1 = harmonic_magnitude(slice, sr, freq);
    let h3 = harmonic_magnitude(slice, sr, freq * 3.0);
    assert!(h1 > 0.1);
    assert!(h3 / h1 > 0.1);
}

#[test]
fn dc_blocker_attenuates_asymmetric_dc_offset() {
    let sr = 48_000.0;
    let make_mean = |dc_block_enabled: bool| -> f64 {
        let cfg = TubePreampConfig {
            sample_rate_hz: sr as f32,
            topology: TubeTopology::Triode12Ax7,
            oversampling: OversamplingFactor::X2,
            drive_db: 18.0,
            bias: 0.55,
            sag_amount: 0.0,
            dc_block_enabled,
            auto_gain_compensation: false,
            ..TubePreampConfig::default()
        };
        let mut ch = match TubePreampChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => return 0.0,
        };
        let mut sum = 0.0;
        let mut count = 0_usize;
        let mut i = 0;
        while i < 16_000 {
            let x = (0.3 * sin_f64(core::f64::consts::TAU * 500.0 * (i as f64) / sr)) as f32;
            let y = match ch.process_sample(x) {
                Ok(v) => v,
                Err(_) => return 0.0,
            };
            if i >= 12_000 {
                sum += y as f64;
                count += 1;
            }
            i += 1;
        }
        abs_f64(sum / (count as f64))
    };

    let dc_raw = make_mean(false);
    let dc_blocked = make_mean(true);
    assert!(dc_raw > 0.01);
    assert!(dc_blocked < dc_raw * 0.25);
}

#[test]
fn power_supply_sag_reduces_gain_on_loud_burst() {
    let cfg = TubePreampConfig {
        sample_rate_hz: 48_000.0,
        topology: TubeTopology::Triode12Au7,
        oversampling: OversamplingFactor::X1,
        drive_db: 12.0,
        sag_amount: 0.9,
        sag_release_ms: 60.0,
        auto_gain_compensation: false,
        ..TubePreampConfig::default()
    };
    let mut ch = match TubePreampChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut i = 0;
    while i < 2000 {
        let x = (0.8 * sin_f64(core::f64::consts::TAU * 440.0 * (i as f64) / 48_000.0)) as f32;
        assert!(ch.process_sample(x).is_ok());
        i += 1;
    }
    let sag_during_burst = ch.telemetry().sag_reduction_db;
    assert!(sag_during_burst > 0.5);

    let mut j = 0;
    while j < 12_000 {
        assert!(ch.process_sample(0.0).is_ok());
        j += 1;
    }
    let sag_after_recovery = ch.telemetry().sag_reduction_db;
    assert!(sag_after_recovery < sag_during_burst * 0.25);
}

#[test]
fn oversampling_modes_and_reset_are_deterministic() {
    let modes = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for os in modes {
        let cfg = TubePreampConfig {
            oversampling: os,
            drive_db: 14.0,
            ..TubePreampConfig::default()
        };
        let mut ch = match TubePreampChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut in_buf = [0.0_f32; 256];
        let mut i = 0;
        while i < in_buf.len() {
            in_buf[i] =
                (0.5 * sin_f64(core::f64::consts::TAU * 330.0 * (i as f64) / 48_000.0)) as f32;
            i += 1;
        }
        let mut out_a = [0.0_f32; 256];
        let mut out_b = [0.0_f32; 256];
        assert!(ch.process_buffer(&in_buf, &mut out_a).is_ok());
        ch.reset();
        assert!(ch.process_buffer(&in_buf, &mut out_b).is_ok());
        for (&a, &b) in out_a.iter().zip(out_b.iter()) {
            assert!(a.is_finite());
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
}

#[test]
fn stereo_linked_sag_couples_channels_and_rejects_mismatch() {
    let cfg = TubePreampConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 12.0,
        sag_amount: 0.85,
        sag_release_ms: 80.0,
        ..TubePreampConfig::default()
    };
    let mut st = match TubePreampStereo::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut l_short = [0.1_f32; 4];
    let mut r_long = [0.1_f32; 6];
    assert_eq!(
        st.process_stereo_blocks(&mut l_short, &mut r_long),
        Err(TubePreampError::StereoLengthMismatch)
    );
    let mut odd = [0.0_f32; 3];
    assert_eq!(
        st.process_interleaved_stereo(&mut odd),
        Err(TubePreampError::StereoLengthMismatch)
    );

    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    let mut i = 0;
    while i < 1024 {
        left[i] = (0.85 * sin_f64(core::f64::consts::TAU * 220.0 * (i as f64) / 48_000.0)) as f32;
        right[i] = (0.05 * sin_f64(core::f64::consts::TAU * 220.0 * (i as f64) / 48_000.0)) as f32;
        i += 1;
    }
    assert!(st.process_stereo_blocks(&mut left, &mut right).is_ok());
    assert!(st.linked_sag_reduction_db() > 0.5);
    assert!(
        abs_f64(
            (st.telemetry_left().sag_reduction_db - st.telemetry_right().sag_reduction_db) as f64
        ) < 1.0e-5
    );

    let mut interleaved = [0.2_f32; 64];
    assert!(st.process_interleaved_stereo(&mut interleaved).is_ok());
    assert_eq!(st.config().oversampling, OversamplingFactor::X2);
    let updated = TubePreampConfig {
        sample_rate_hz: 96_000.0,
        ..cfg
    };
    assert!(st.set_config(updated).is_ok());
    st.reset();
    assert_eq!(st.telemetry_left().processed_samples, 0);
}

#[test]
fn channel_config_update_and_telemetry_reset() {
    let cfg = TubePreampConfig::default();
    let mut ch = match TubePreampChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(ch.process_sample(0.25).is_ok());
    assert_eq!(ch.telemetry().processed_samples, 1);
    ch.reset_telemetry();
    assert_eq!(ch.telemetry().processed_samples, 0);
    let next = TubePreampConfig {
        drive_db: 12.0,
        topology: TubeTopology::Triode12Au7,
        ..cfg
    };
    assert!(ch.set_config(next).is_ok());
    assert_eq!(ch.config().topology, TubeTopology::Triode12Au7);
}

#[test]
fn non_finite_input_and_mix_zero_dry_pass() {
    let cfg_dry = TubePreampConfig {
        mix: 0.0,
        drive_db: 24.0,
        output_trim_db: 0.0,
        ..TubePreampConfig::default()
    };
    let mut ch = match TubePreampChannel::new(cfg_dry) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert_eq!(
        ch.process_sample(f32::NAN),
        Err(TubePreampError::NonFiniteSample)
    );
    assert_eq!(
        ch.process_sample(f32::INFINITY),
        Err(TubePreampError::NonFiniteSample)
    );
    let mut y = 0.0_f32;
    let mut i = 0;
    while i < 200 {
        y = match ch.process_sample(0.42) {
            Ok(v) => v,
            Err(_) => return,
        };
        i += 1;
    }
    assert!(abs_f64((y - 0.42) as f64) < 1.0e-4);
}

#[test]
fn auto_gain_compensation_limits_loudness_jump() {
    let make_rms = |auto_comp: bool| -> f64 {
        let cfg = TubePreampConfig {
            drive_db: 20.0,
            auto_gain_compensation: auto_comp,
            sag_amount: 0.0,
            warmth: 0.0,
            ..TubePreampConfig::default()
        };
        let mut ch = match TubePreampChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => return 0.0,
        };
        let mut buf = [0.0_f32; 1024];
        let mut i = 0;
        while i < buf.len() {
            buf[i] =
                (0.25 * sin_f64(core::f64::consts::TAU * 440.0 * (i as f64) / 48_000.0)) as f32;
            i += 1;
        }
        assert!(ch.process_block(&mut buf).is_ok());
        rms_f32(&buf[256..])
    };
    let rms_comp = make_rms(true);
    let rms_raw = make_rms(false);
    assert!(rms_raw > rms_comp * 2.0);
}

#[test]
fn labels_are_simplified_chinese() {
    let topos = [
        TubeTopology::Triode12Ax7,
        TubeTopology::Triode12Au7,
        TubeTopology::PentodeEf86,
        TubeTopology::ClassATransformer,
    ];
    for t in topos {
        assert!(
            t.label_zh()
                .chars()
                .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
        );
    }
    let os_list = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for o in os_list {
        assert!(
            o.label_zh()
                .chars()
                .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
        );
    }
}
