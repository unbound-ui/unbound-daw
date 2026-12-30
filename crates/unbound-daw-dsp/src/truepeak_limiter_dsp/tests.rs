use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

use super::{
    LoudnessNormAudition, PolyphaseTruePeakDetector4x, TruePeakLimiterDsp, TruePeakLimiterParams,
    db_to_linear, measure_stereo_true_peak_4x_dbtp, process_stereo_offline,
};

#[test]
fn polyphase_4x_detector_detects_intersample_peak() {
    let mut det = PolyphaseTruePeakDetector4x::new();
    let pattern = [0.9_f64, 0.9, -0.9, -0.9];
    let mut peak = 0.0_f64;
    for cycle in 0..32 {
        let sample = pattern[cycle % 4];
        peak = peak.max(det.process_sample(sample));
    }
    let sample_peak_db = 20.0 * 0.9_f64.log10();
    let true_peak_db = 20.0 * peak.log10();
    assert!(
        true_peak_db > sample_peak_db + 2.5,
        "expected ISP overshoot > 2.5 dB, got tp={true_peak_db:.3} vs sp={sample_peak_db:.3}"
    );
}

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let sr = 48_000.0;
    let params = TruePeakLimiterParams {
        ceiling_dbtp: -1.0,
        drive_db: 6.0,
        lookahead_ms: 5.0,
        hold_ms: 2.0,
        release_fast_ms: 35.0,
        release_slow_ms: 300.0,
        stereo_linked: true,
    };
    let mut limiter = TruePeakLimiterDsp::new(sr, params);
    let mut audition = LoudnessNormAudition::new(sr);
    audition.set_target_and_measured_lufs(-14.0, -8.0);

    let mut left = [0.0_f64; BLOCK_FRAMES];
    let mut right = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block_idx in 0..64 {
            if block_idx == 16 {
                audition.set_enabled(true);
            } else if block_idx == 32 {
                let mut updated = params;
                updated.ceiling_dbtp = -2.0;
                limiter.set_params(updated);
            } else if block_idx == 48 {
                audition.set_enabled(false);
            }

            for i in 0..BLOCK_FRAMES {
                let t = (block_idx * BLOCK_FRAMES + i) as f64 / sr;
                left[i] = 1.4 * (2.0 * PI * 440.0 * t).sin();
                right[i] = 1.2 * (2.0 * PI * 660.0 * t).cos();
            }

            let telemetry =
                limiter.process_block_with_audition(&mut left, &mut right, &mut audition);
            let _ = telemetry.gain_reduction_db;
            let _ = limiter.latency_samples();
            let _ = limiter.telemetry();
        }
        limiter.reset_peak_hold();
        limiter.reset();
        audition.reset();
    });
}

#[test]
fn rt_chunked_128_matches_offline_reference_within_1e_6() {
    let sr = 48_000.0;
    let total_frames = BLOCK_FRAMES * 32;
    let params = TruePeakLimiterParams {
        ceiling_dbtp: -1.0,
        drive_db: 4.5,
        lookahead_ms: 5.0,
        hold_ms: 3.0,
        release_fast_ms: 40.0,
        release_slow_ms: 280.0,
        stereo_linked: true,
    };

    let mut src_l = vec![0.0_f64; total_frames];
    let mut src_r = vec![0.0_f64; total_frames];
    for i in 0..total_frames {
        let t = i as f64 / sr;
        let burst = if i % 512 == 100 { 2.5 } else { 0.0 };
        src_l[i] =
            0.85 * (2.0 * PI * 330.0 * t).sin() + 0.4 * (2.0 * PI * 1970.0 * t).cos() + burst;
        src_r[i] = 0.75 * (2.0 * PI * 520.0 * t).cos() - 0.35 * (2.0 * PI * 2700.0 * t).sin();
    }

    let (off_l, off_r, _off_tel) = process_stereo_offline(sr, params, &src_l, &src_r);

    let mut rt_l = src_l.clone();
    let mut rt_r = src_r.clone();
    let mut limiter = TruePeakLimiterDsp::new(sr, params);
    for chunk_start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let chunk_end = (chunk_start + BLOCK_FRAMES).min(total_frames);
        let _ = limiter.process_block(
            &mut rt_l[chunk_start..chunk_end],
            &mut rt_r[chunk_start..chunk_end],
        );
    }

    let mut max_diff = 0.0_f64;
    for i in 0..total_frames {
        max_diff = max_diff.max((off_l[i] - rt_l[i]).abs());
        max_diff = max_diff.max((off_r[i] - rt_r[i]).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline max_abs_diff={max_diff:.3e} exceeded 1e-6"
    );
}

#[test]
fn brickwall_ceiling_zero_overshoot_on_impulse_square_and_isp() {
    let sr = 48_000.0;
    let total_frames = BLOCK_FRAMES * 40;

    let mut impulse_l = vec![0.0_f64; total_frames];
    let mut impulse_r = vec![0.0_f64; total_frames];
    impulse_l[600] = 4.0;
    impulse_r[600] = -3.8;
    impulse_l[1800] = -5.5;
    impulse_r[2400] = 6.0;

    let mut square_l = vec![0.0_f64; total_frames];
    let mut square_r = vec![0.0_f64; total_frames];
    for i in 0..total_frames {
        let sign = if (i / 24) % 2 == 0 { 1.0 } else { -1.0 };
        square_l[i] = 2.4 * sign;
        square_r[i] = -2.1 * sign;
    }

    let mut isp_l = vec![0.0_f64; total_frames];
    let mut isp_r = vec![0.0_f64; total_frames];
    let isp_pattern = [1.5_f64, 1.5, -1.5, -1.5];
    for i in 0..total_frames {
        let t = i as f64 / sr;
        isp_l[i] = isp_pattern[i % 4] + 0.5 * (2.0 * PI * 3100.0 * t).sin();
        isp_r[i] = isp_pattern[(i + 1) % 4] + 0.4 * (2.0 * PI * 5700.0 * t).cos();
    }

    let signals = [
        ("impulse", &impulse_l, &impulse_r),
        ("square", &square_l, &square_r),
        ("isp_multitone", &isp_l, &isp_r),
    ];

    for ceiling in [-0.1_f64, -1.0, -2.0, -6.0] {
        for lookahead_ms in [0.0_f64, 5.0] {
            let params = TruePeakLimiterParams {
                ceiling_dbtp: ceiling,
                drive_db: 6.0,
                lookahead_ms,
                hold_ms: 2.0,
                release_fast_ms: 20.0,
                release_slow_ms: 200.0,
                stereo_linked: true,
            };
            for (label, sig_l, sig_r) in signals {
                let (out_l, out_r, tel) = process_stereo_offline(sr, params, sig_l, sig_r);
                let measured_tp_dbtp = measure_stereo_true_peak_4x_dbtp(&out_l, &out_r);
                assert!(
                    tel.output_true_peak_dbtp <= ceiling,
                    "in-stream overshoot on {label} (ceiling={ceiling}, la={lookahead_ms}): tel_out={:.6} dBTP",
                    tel.output_true_peak_dbtp
                );
                assert!(
                    measured_tp_dbtp <= ceiling,
                    "overshoot on {label} (ceiling={ceiling}, la={lookahead_ms}): measured={measured_tp_dbtp:.6} dBTP, tel_out={:.6} dBTP",
                    tel.output_true_peak_dbtp
                );
                assert!(tel.limiter_active);
                assert!(tel.peak_gain_reduction_db > 0.0);
            }
        }
    }
}

#[test]
fn stereo_linked_preserves_balance_and_unlinked_separates_channels() {
    let sr = 48_000.0;
    let total_frames = BLOCK_FRAMES * 16;
    let mut in_l = vec![0.0_f64; total_frames];
    let mut in_r = vec![0.0_f64; total_frames];
    for i in 0..total_frames {
        let t = i as f64 / sr;
        in_l[i] = 2.0 * (2.0 * PI * 250.0 * t).sin();
        in_r[i] = 0.2 * (2.0 * PI * 250.0 * t).sin();
    }

    let linked_params = TruePeakLimiterParams {
        ceiling_dbtp: -1.0,
        drive_db: 0.0,
        lookahead_ms: 5.0,
        stereo_linked: true,
        ..TruePeakLimiterParams::default()
    };
    let (ll, lr, _) = process_stereo_offline(sr, linked_params, &in_l, &in_r);

    let mut unlinked_params = linked_params;
    unlinked_params.stereo_linked = false;
    let (_ul, ur, _) = process_stereo_offline(sr, unlinked_params, &in_l, &in_r);

    let linked_r_peak = lr[total_frames / 2..]
        .iter()
        .fold(0.0_f64, |acc, &x| acc.max(x.abs()));
    let unlinked_r_peak = ur[total_frames / 2..]
        .iter()
        .fold(0.0_f64, |acc, &x| acc.max(x.abs()));
    let linked_l_peak = ll[total_frames / 2..]
        .iter()
        .fold(0.0_f64, |acc, &x| acc.max(x.abs()));

    assert!(
        linked_r_peak < 0.12,
        "linked right channel should be attenuated, got {linked_r_peak}"
    );
    assert!(
        (unlinked_r_peak - 0.2).abs() < 0.01,
        "unlinked right channel should stay ~0.2, got {unlinked_r_peak}"
    );
    assert!(
        (linked_l_peak / linked_r_peak - 10.0).abs() < 0.25,
        "linked L/R ratio should remain ~10.0, got {}",
        linked_l_peak / linked_r_peak
    );
}

#[test]
fn latency_samples_matches_measured_impulse_delay() {
    let sr = 48_000.0;
    let params = TruePeakLimiterParams {
        ceiling_dbtp: -1.0,
        drive_db: 0.0,
        lookahead_ms: 5.0,
        ..TruePeakLimiterParams::default()
    };
    let limiter = TruePeakLimiterDsp::new(sr, params);
    let expected_latency = limiter.latency_samples();
    assert!(expected_latency > 0);

    let total_frames = expected_latency + 512;
    let mut in_l = vec![0.0_f64; total_frames];
    let mut in_r = vec![0.0_f64; total_frames];
    let impulse_pos = 64;
    in_l[impulse_pos] = 0.25;
    in_r[impulse_pos] = 0.25;

    let (out_l, _out_r, tel) = process_stereo_offline(sr, params, &in_l, &in_r);
    assert_eq!(tel.latency_samples, expected_latency);

    let mut max_idx = 0usize;
    let mut max_val = 0.0_f64;
    for (idx, &val) in out_l.iter().enumerate() {
        if val.abs() > max_val {
            max_val = val.abs();
            max_idx = idx;
        }
    }
    assert_eq!(max_idx, impulse_pos + expected_latency);
    assert!((max_val - 0.25).abs() < 1e-9);
}

#[test]
fn hold_and_dual_stage_release_envelope_behavior() {
    let sr = 48_000.0;
    let total_frames = BLOCK_FRAMES * 60;
    let mut in_l = vec![0.25_f64; total_frames];
    let mut in_r = vec![0.25_f64; total_frames];
    for i in 100..110 {
        in_l[i] = 3.0;
        in_r[i] = 3.0;
    }

    let short_hold = TruePeakLimiterParams {
        ceiling_dbtp: -1.0,
        lookahead_ms: 2.0,
        hold_ms: 1.0,
        release_fast_ms: 15.0,
        release_slow_ms: 300.0,
        ..TruePeakLimiterParams::default()
    };
    let long_hold = TruePeakLimiterParams {
        hold_ms: 40.0,
        ..short_hold
    };

    let (short_l, _, _) = process_stereo_offline(sr, short_hold, &in_l, &in_r);
    let (long_l, _, _) = process_stereo_offline(sr, long_hold, &in_l, &in_r);

    let probe_idx = 110 + (0.025 * sr) as usize;
    assert!(
        long_l[probe_idx].abs() < short_l[probe_idx].abs(),
        "longer hold should keep gain lower at 25ms post-spike: long={} vs short={}",
        long_l[probe_idx],
        short_l[probe_idx]
    );
}

#[test]
fn loudness_norm_audition_clickless_ab_switching() {
    let sr = 48_000.0;
    let mut audition = LoudnessNormAudition::new(sr);
    audition.set_compensation_db(-12.0);

    let total_frames = BLOCK_FRAMES * 120;
    let mut left = vec![1.0_f64; total_frames];
    let mut right = vec![1.0_f64; total_frames];

    for chunk_idx in 0..120 {
        if chunk_idx == 10 {
            audition.set_enabled(true);
        } else if chunk_idx == 60 {
            audition.set_enabled(false);
        }
        let start = chunk_idx * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        audition.process_block(&mut left[start..end], &mut right[start..end]);
    }

    let mut max_step = 0.0_f64;
    for i in 1..total_frames {
        let step = (left[i] - left[i - 1]).abs();
        if step > max_step {
            max_step = step;
        }
    }
    assert!(
        max_step < 0.005,
        "A/B switch produced click step={max_step:.6}"
    );

    let settled_on_idx = 59 * BLOCK_FRAMES;
    let expected_on = db_to_linear(-12.0);
    assert!(
        (left[settled_on_idx] - expected_on).abs() < 1e-3,
        "expected settled audition gain {expected_on:.6}, got {:.6}",
        left[settled_on_idx]
    );
    assert!(
        (left[total_frames - 1] - 1.0).abs() < 1e-3,
        "expected settled bypass gain 1.0, got {:.6}",
        left[total_frames - 1]
    );
}

#[test]
fn denormal_flush_and_nan_inf_immunity() {
    let sr = 48_000.0;
    let params = TruePeakLimiterParams::default();
    let mut limiter = TruePeakLimiterDsp::new(sr, params);
    let mut audition = LoudnessNormAudition::new(sr);
    audition.set_compensation_db(-6.0);
    audition.set_enabled(true);

    let mut block_l = [0.0_f64; BLOCK_FRAMES];
    let mut block_r = [0.0_f64; BLOCK_FRAMES];
    block_l[0] = f64::NAN;
    block_r[0] = f64::INFINITY;
    block_l[1] = f64::NEG_INFINITY;
    block_r[1] = 1e-310;
    block_l[2] = 2.0;
    block_r[2] = -2.0;

    let tel = limiter.process_block_with_audition(&mut block_l, &mut block_r, &mut audition);
    assert!(tel.gain_reduction_db.is_finite());
    assert!(tel.peak_gain_reduction_db.is_finite());
    assert!(tel.input_true_peak_dbtp.is_finite());
    assert!(tel.output_true_peak_dbtp.is_finite());
    for i in 0..BLOCK_FRAMES {
        assert!(block_l[i].is_finite());
        assert!(block_r[i].is_finite());
    }

    for _ in 0..200 {
        block_l.fill(0.0);
        block_r.fill(0.0);
        let _ = limiter.process_block_with_audition(&mut block_l, &mut block_r, &mut audition);
    }

    for i in 0..BLOCK_FRAMES {
        assert!(
            block_l[i] == 0.0 || block_l[i].abs() >= DENORMAL_FLUSH_THRESHOLD,
            "subnormal leaked on left: {}",
            block_l[i]
        );
        assert!(
            block_r[i] == 0.0 || block_r[i].abs() >= DENORMAL_FLUSH_THRESHOLD,
            "subnormal leaked on right: {}",
            block_r[i]
        );
    }
    assert_eq!(block_l[BLOCK_FRAMES - 1], 0.0);
    assert_eq!(block_r[BLOCK_FRAMES - 1], 0.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/truepeak_limiter_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let universal_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unim", "plemented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        for forbidden in universal_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 6);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("params.rs"));
    assert!(checked_files.contains("oversampler.rs"));
    assert!(checked_files.contains("audition.rs"));
    assert!(checked_files.contains("limiter.rs"));
    assert!(checked_files.contains("tests.rs"));
}
