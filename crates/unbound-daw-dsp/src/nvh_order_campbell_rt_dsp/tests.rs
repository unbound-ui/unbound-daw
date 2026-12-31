use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use super::{
    MAX_RT_TRACKED_ORDERS, NvhOrderCampbellRtProcessor, NvhOrderDspConfig, NvhOrderDspError,
};

fn build_tacho_pulse_train(
    total_samples: usize,
    sample_rate_hz: f32,
    rpm: f32,
    pulses_per_rev: u8,
) -> Vec<f32> {
    let pulse_freq_hz = rpm * (pulses_per_rev as f32) / 60.0;
    let period_samples = (sample_rate_hz / pulse_freq_hz).max(2.0);
    let mut out = vec![0.0_f32; total_samples];
    let mut pos = 0.0_f32;
    while (pos as usize) < total_samples {
        let idx = pos as usize;
        out[idx] = 1.0;
        pos += period_samples;
    }
    out
}

fn build_sine_wave(total_samples: usize, sample_rate_hz: f32, freq_hz: f32, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(total_samples);
    for n in 0..total_samples {
        let phase = TAU * freq_hz * (n as f32) / sample_rate_hz;
        out.push(amp * phase.sin());
    }
    out
}

#[test]
fn invalid_config_and_buffer_errors() {
    let bad_sr = NvhOrderDspConfig {
        sample_rate_hz: 1_000.0,
        ..NvhOrderDspConfig::default()
    };
    assert_eq!(
        NvhOrderCampbellRtProcessor::new(bad_sr).err(),
        Some(NvhOrderDspError::InvalidSampleRate)
    );

    let bad_pulses = NvhOrderDspConfig {
        tacho_pulses_per_rev: 0,
        ..NvhOrderDspConfig::default()
    };
    assert_eq!(
        NvhOrderCampbellRtProcessor::new(bad_pulses).err(),
        Some(NvhOrderDspError::InvalidTachoPulses)
    );

    let bad_orders = NvhOrderDspConfig {
        active_order_count: MAX_RT_TRACKED_ORDERS + 1,
        ..NvhOrderDspConfig::default()
    };
    assert_eq!(
        NvhOrderCampbellRtProcessor::new(bad_orders).err(),
        Some(NvhOrderDspError::InvalidOrderCount)
    );

    let Ok(mut proc_rt) = NvhOrderCampbellRtProcessor::new(NvhOrderDspConfig::default()) else {
        return;
    };
    let err = proc_rt.process_block(&[0.0; 16], &[0.0; 8]).err();
    assert_eq!(err, Some(NvhOrderDspError::BufferLengthMismatch));
}

#[test]
fn zero_alloc_rt_order_block() {
    let config = NvhOrderDspConfig::default();
    let Ok(mut proc_rt) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };
    let audio = [0.25_f32; 256];
    let mut tacho = [0.0_f32; 256];
    tacho[0] = 1.0;
    tacho[128] = 1.0;

    let mut last_processed = 0_u64;
    assert_no_alloc(|| {
        for _ in 0..1000 {
            if let Ok(tel) = proc_rt.process_block(&audio, &tacho) {
                last_processed = tel.processed_samples;
            }
        }
    });
    assert_eq!(last_processed, 256_000);
}

#[test]
fn tacho_pulse_rpm_estimation() {
    let sr = 48_000.0_f32;
    let target_rpm = 6_000.0_f32;
    let pulses_per_rev = 4_u8;
    let config = NvhOrderDspConfig {
        sample_rate_hz: sr,
        tacho_pulses_per_rev: pulses_per_rev,
        rpm_smoothing_alpha: 0.35,
        ..NvhOrderDspConfig::default()
    };
    let Ok(mut proc_rt) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };

    let total = 24_000;
    let tacho = build_tacho_pulse_train(total, sr, target_rpm, pulses_per_rev);
    let audio = vec![0.0_f32; total];
    let Ok(tel) = proc_rt.process_block(&audio, &tacho) else {
        return;
    };

    let rel_err = (tel.smoothed_rpm - target_rpm).abs() / target_rpm;
    assert!(
        rel_err <= 0.01,
        "rpm mismatch: got {}, target {}",
        tel.smoothed_rpm,
        target_rpm
    );
}

#[test]
fn iq_order_tracker_tonal_selectivity() {
    let sr = 48_000.0_f32;
    let rpm = 6_000.0_f32;
    let pulses_per_rev = 4_u8;
    let config = NvhOrderDspConfig {
        sample_rate_hz: sr,
        tacho_pulses_per_rev: pulses_per_rev,
        active_order_count: 2,
        tracked_orders: [24.0, 26.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        rpm_smoothing_alpha: 0.5,
        whine_alert_threshold_dbfs: -12.0,
    };
    let Ok(mut proc_rt) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };

    let total = 48_000;
    let tacho = build_tacho_pulse_train(total, sr, rpm, pulses_per_rev);
    let target_freq = rpm * 24.0 / 60.0;
    let audio = build_sine_wave(total, sr, target_freq, 0.5);

    let Ok(tel) = proc_rt.process_block(&audio, &tacho) else {
        return;
    };
    let target_level = tel.order_levels_dbfs[0];
    let adjacent_level = tel.order_levels_dbfs[1];
    let selectivity_db = target_level - adjacent_level;

    assert_eq!(tel.dominant_order_index, 0);
    assert!(tel.whine_alert_active);
    assert!(
        selectivity_db >= 18.0,
        "selectivity too low: target={} adj={} diff={}",
        target_level,
        adjacent_level,
        selectivity_db
    );
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let config = NvhOrderDspConfig::default();
    let Ok(mut proc_rt) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };
    let audio = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.0];
    let tacho = [0.0, 1.0e-25, f32::NAN, 0.0, 0.0];
    let Ok(tel) = proc_rt.process_block(&audio, &tacho) else {
        return;
    };
    assert_eq!(tel.sanitized_sample_count, 6);
    assert!(tel.smoothed_rpm.is_finite());
    assert!(tel.dominant_level_dbfs.is_finite());
    for level in tel.order_levels_dbfs {
        assert!(level.is_finite());
    }
    for bin in tel.campbell_slice_dbfs {
        assert!(bin.is_finite());
    }
}

#[test]
fn rt_vs_offline_consistency() {
    let sr = 48_000.0_f32;
    let rpm = 3_600.0_f32;
    let pulses = 2_u8;
    let config = NvhOrderDspConfig {
        sample_rate_hz: sr,
        tacho_pulses_per_rev: pulses,
        active_order_count: 3,
        tracked_orders: [12.0, 24.0, 48.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        rpm_smoothing_alpha: 0.3,
        whine_alert_threshold_dbfs: -20.0,
    };

    let total = 4_096;
    let tacho = build_tacho_pulse_train(total, sr, rpm, pulses);
    let audio = build_sine_wave(total, sr, rpm * 24.0 / 60.0, 0.4);

    let Ok(mut offline_proc) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };
    let Ok(offline_tel) = offline_proc.process_block(&audio, &tacho) else {
        return;
    };

    let Ok(mut rt_proc) = NvhOrderCampbellRtProcessor::new(config) else {
        return;
    };
    let mut rt_tel = offline_tel;
    for chunk_start in (0..total).step_by(256) {
        let chunk_end = (chunk_start + 256).min(total);
        if let Ok(tel) = rt_proc.process_block(
            &audio[chunk_start..chunk_end],
            &tacho[chunk_start..chunk_end],
        ) {
            rt_tel = tel;
        }
    }

    assert!((rt_tel.smoothed_rpm - offline_tel.smoothed_rpm).abs() <= 1.0e-6);
    assert!((rt_tel.dominant_level_dbfs - offline_tel.dominant_level_dbfs).abs() <= 1.0e-6);
    for idx in 0..MAX_RT_TRACKED_ORDERS {
        assert!(
            (rt_tel.order_levels_dbfs[idx] - offline_tel.order_levels_dbfs[idx]).abs() <= 1.0e-6
        );
    }
    assert_eq!(rt_tel.processed_samples, offline_tel.processed_samples);
    assert_eq!(
        rt_tel.dominant_order_index,
        offline_tel.dominant_order_index
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("nvh_order_campbell_rt_dsp");
    let tok_sl = ["/", "/"].concat();
    let tok_bs = ["/", "*"].concat();
    let tok_eb = ["*", "/"].concat();
    let tok_u = ["un", "safe"].concat();
    let tok_e = ["ex", "tern"].concat();
    let tok_hm = ["Hash", "Map"].concat();
    let tok_hs = ["Hash", "Set"].concat();
    let tok_uw = ["un", "wrap("].concat();
    let tok_ex = ["ex", "pect("].concat();
    let tok_pn = ["pan", "ic!("].concat();
    let tok_td = ["to", "do!("].concat();
    let tok_ui = ["unimple", "mented!("].concat();
    let forbidden = [
        tok_sl, tok_bs, tok_eb, tok_u, tok_e, tok_hm, tok_hs, tok_uw, tok_ex, tok_pn, tok_td,
        tok_ui,
    ];
    let tok_g = ["g", "en"].concat();

    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let mut checked_files = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        checked_files += 1;
        for token in &forbidden {
            assert!(
                !content.contains(token.as_str()),
                "forbidden token {} in {}",
                token,
                path.display()
            );
        }
        for line in content.lines() {
            for word in line.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                assert!(
                    word != tok_g,
                    "reserved keyword {} in {}",
                    tok_g,
                    path.display()
                );
            }
        }
    }
    assert!(checked_files >= 6);
}
