use core::f64::consts::PI;

use super::biquad::eval_magnitude;
use super::{RiaaFilterMode, VinylDspConfig, VinylDspError, VinylRiaaEllipticalProcessor};

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|s| {
            let v = f64::from(*s);
            v * v
        })
        .sum();
    (sum_sq / samples.len() as f64).sqrt()
}

fn fill_sine(buf: &mut [f32], freq_hz: f64, sample_rate_hz: f64, amp: f64) {
    for (i, out) in buf.iter_mut().enumerate() {
        let phase = 2.0 * PI * freq_hz * i as f64 / sample_rate_hz;
        *out = (amp * phase.sin()) as f32;
    }
}

#[test]
fn validation_rejects_invalid_params() {
    let bad_sr = VinylDspConfig {
        sample_rate_hz: 1_000.0,
        ..VinylDspConfig::default()
    };
    assert_eq!(
        VinylRiaaEllipticalProcessor::new(bad_sr).err(),
        Some(VinylDspError::InvalidSampleRate)
    );

    let bad_xo = VinylDspConfig {
        sample_rate_hz: 48_000.0,
        elliptical_hpf_hz: 30_000.0,
        ..VinylDspConfig::default()
    };
    assert_eq!(
        VinylRiaaEllipticalProcessor::new(bad_xo).err(),
        Some(VinylDspError::InvalidCrossoverFrequency)
    );

    let ok_cfg = VinylDspConfig::default();
    let proc_res = VinylRiaaEllipticalProcessor::new(ok_cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut l = [0.0_f32; 16];
        let mut r = [0.0_f32; 15];
        assert_eq!(
            proc.process_stereo_block(&mut l, &mut r).err(),
            Some(VinylDspError::BufferLengthMismatch)
        );
    }
}

#[test]
fn riaa_round_trip_1khz_within_0_1_db() {
    let sr = 48_000.0;
    let pre_res = VinylRiaaEllipticalProcessor::design_riaa_coeffs(sr, RiaaFilterMode::PreEmphasis);
    let de_res = VinylRiaaEllipticalProcessor::design_riaa_coeffs(sr, RiaaFilterMode::DeEmphasis);
    assert!(pre_res.is_ok());
    assert!(de_res.is_ok());
    if let (Ok(pre_c), Ok(de_c)) = (pre_res, de_res) {
        for freq in [50.0, 100.0, 500.0, 1_000.0, 5_000.0, 10_000.0] {
            let m_pre = eval_magnitude(&pre_c[0], freq, sr) * eval_magnitude(&pre_c[1], freq, sr);
            let m_de = eval_magnitude(&de_c[0], freq, sr) * eval_magnitude(&de_c[1], freq, sr);
            let err_db = (20.0 * (m_pre * m_de).log10()).abs();
            assert!(err_db <= 0.01);
        }
    }

    let pre_cfg = VinylDspConfig {
        sample_rate_hz: sr,
        riaa_mode: RiaaFilterMode::PreEmphasis,
        elliptical_enabled: false,
        velocity_ceiling_norm: 0.0,
        accel_ceiling_norm: 0.0,
        sibilance_deess_db: 0.0,
        ..VinylDspConfig::default()
    };
    let de_cfg = VinylDspConfig {
        riaa_mode: RiaaFilterMode::DeEmphasis,
        ..pre_cfg
    };

    let pre_proc_res = VinylRiaaEllipticalProcessor::new(pre_cfg);
    let de_proc_res = VinylRiaaEllipticalProcessor::new(de_cfg);
    assert!(pre_proc_res.is_ok());
    assert!(de_proc_res.is_ok());
    if let (Ok(mut pre_proc), Ok(mut de_proc)) = (pre_proc_res, de_proc_res) {
        let total = 48_000;
        let mut left = vec![0.0_f32; total];
        let mut right = vec![0.0_f32; total];
        fill_sine(&mut left, 1_000.0, sr, 0.25);
        right.copy_from_slice(&left);
        let in_rms = measure_rms(&left[total / 2..]);

        assert!(pre_proc.process_stereo_block(&mut left, &mut right).is_ok());
        assert!(de_proc.process_stereo_block(&mut left, &mut right).is_ok());
        let out_rms = measure_rms(&left[total / 2..]);
        let diff_db = (20.0 * (out_rms / in_rms).log10()).abs();
        assert!(diff_db <= 0.1);
    }
}

#[test]
fn elliptical_hpf_attenuates_out_of_phase_60hz_by_12db() {
    let sr = 48_000.0;
    let cfg = VinylDspConfig {
        sample_rate_hz: sr,
        riaa_mode: RiaaFilterMode::Bypass,
        elliptical_hpf_hz: 120.0,
        elliptical_enabled: true,
        velocity_ceiling_norm: 0.0,
        accel_ceiling_norm: 0.0,
        sibilance_deess_db: 0.0,
    };
    let proc_res = VinylRiaaEllipticalProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let total = 48_000;
        let mut left = vec![0.0_f32; total];
        let mut right = vec![0.0_f32; total];
        fill_sine(&mut left, 60.0, sr, 0.5);
        for (r, l) in right.iter_mut().zip(left.iter()) {
            *r = -*l;
        }
        let in_side_rms = measure_rms(&left[total / 2..]);
        let tel_res = proc.process_stereo_block(&mut left, &mut right);
        assert!(tel_res.is_ok());
        let out_side_rms = measure_rms(&left[total / 2..]);
        let atten_db = 20.0 * (in_side_rms / out_side_rms.max(1.0e-12)).log10();
        assert!(atten_db >= 12.0);
        if let Ok(tel) = tel_res {
            assert!(tel.sub_bass_correlation < -0.5);
        }
    }
}

#[test]
fn limiter_and_deesser_activate_when_exceeded() {
    let sr = 48_000.0;
    let cfg = VinylDspConfig {
        sample_rate_hz: sr,
        riaa_mode: RiaaFilterMode::Bypass,
        elliptical_enabled: false,
        velocity_ceiling_norm: 0.4,
        accel_ceiling_norm: 0.25,
        sibilance_deess_db: 6.0,
        ..VinylDspConfig::default()
    };
    let proc_res = VinylRiaaEllipticalProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut left = vec![0.0_f32; 2_048];
        let mut right = vec![0.0_f32; 2_048];
        fill_sine(&mut left, 6_500.0, sr, 0.9);
        right.copy_from_slice(&left);
        let tel_res = proc.process_stereo_block(&mut left, &mut right);
        assert!(tel_res.is_ok());
        if let Ok(tel) = tel_res {
            assert!(tel.limiter_active);
            assert!(tel.peak_velocity_norm <= 0.400_1);
            assert!(tel.peak_acceleration_norm <= 0.250_1);
            assert!(tel.deess_gain_reduction_db > 0.0);
        }
    }
}

#[test]
fn long_run_48khz_60s_is_finite_and_stable() {
    let sr = 48_000.0;
    let cfg = VinylDspConfig {
        sample_rate_hz: sr,
        riaa_mode: RiaaFilterMode::PreEmphasis,
        elliptical_hpf_hz: 120.0,
        elliptical_enabled: true,
        velocity_ceiling_norm: 0.95,
        accel_ceiling_norm: 0.85,
        sibilance_deess_db: 3.0,
    };
    let proc_res = VinylRiaaEllipticalProcessor::new(cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let block_len = 512;
        let num_blocks = (48_000 * 60) / block_len;
        let mut left = [0.0_f32; 512];
        let mut right = [0.0_f32; 512];
        for b in 0..num_blocks {
            for i in 0..block_len {
                let t = (b * block_len + i) as f64 / sr;
                let s = 0.2 * (2.0 * PI * 80.0 * t).sin() + 0.1 * (2.0 * PI * 6_500.0 * t).sin();
                left[i] = s as f32;
                right[i] = (0.9 * s) as f32;
            }
            let tel_res = proc.process_stereo_block(&mut left, &mut right);
            assert!(tel_res.is_ok());
            if let Ok(tel) = tel_res {
                assert!(tel.peak_velocity_norm.is_finite());
                assert!(tel.peak_acceleration_norm.is_finite());
                assert!(tel.sub_bass_correlation.is_finite());
                assert!(tel.deess_gain_reduction_db.is_finite());
            }
        }
        assert!(proc.last_telemetry().peak_velocity_norm.is_finite());
    }
}
