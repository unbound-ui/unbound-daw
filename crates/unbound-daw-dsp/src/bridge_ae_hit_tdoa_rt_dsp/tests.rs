use super::{
    AeDspConfig, BridgeAeHitTdoaRtProcessor, MAX_ACTIVE_HITS, MAX_AE_CHANNELS, RtAeHitFrame,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn default_test_config() -> AeDspConfig {
    AeDspConfig {
        sample_rate_hz: 1_000_000.0,
        hit_threshold_v: 0.05,
        pdt_samples: 40,
        hdt_samples: 60,
        hlt_samples: 120,
        wave_speed_mps: 5_000.0,
        sensor_positions_m: [0.0, 100.0, 20.0, 40.0, 60.0, 80.0, 90.0, 100.0],
        active_channels: 2,
    }
}

#[test]
fn rt_hit_detection_and_feature_extraction() {
    let config = default_test_config();
    let dt_us = 1.0e6 / config.sample_rate_hz;
    let mut processor = BridgeAeHitTdoaRtProcessor::new(config);
    let mut out_hits = [RtAeHitFrame::EMPTY; MAX_AE_CHANNELS];
    let mut detected = Vec::new();

    let pulse_starts = [50usize, 450usize, 850usize];
    let rise_len = 12usize;
    let fall_len = 28usize;
    let peak_amp = 0.8_f32;

    for sample_idx in 0..1200usize {
        let mut frame = [0.0_f32; MAX_AE_CHANNELS];
        for &start in &pulse_starts {
            if sample_idx >= start && sample_idx < start + rise_len + fall_len {
                let rel = sample_idx - start;
                let value = if rel <= rise_len {
                    peak_amp * (rel as f32 / rise_len as f32)
                } else {
                    peak_amp * (1.0 - (rel - rise_len) as f32 / fall_len as f32)
                };
                frame[0] = value.max(0.06);
            }
        }
        let emitted = processor.process_sample_no_alloc(&frame, &mut out_hits);
        if emitted > 0 && out_hits[0].valid {
            detected.push(out_hits[0]);
        }
    }

    assert_eq!(detected.len(), pulse_starts.len());
    for (hit, &start) in detected.iter().zip(pulse_starts.iter()) {
        assert_eq!(hit.channel_idx, 0);
        assert_eq!(hit.arrival_sample, start as u64);
        assert!((hit.peak_v - f64::from(peak_amp)).abs() <= 1.0e-3);
        let expected_rise_us = rise_len as f64 * dt_us;
        assert!((hit.rise_time_us - expected_rise_us).abs() <= dt_us);
        assert!(hit.ring_counts >= 10);
        assert!(hit.abs_energy_aj > 0.0);
        assert!(hit.peak_db > 100.0);
    }
}

#[test]
fn tdoa_1d_wire_break_localization() {
    let config = default_test_config();
    let processor = BridgeAeHitTdoaRtProcessor::new(config);
    let speed = config.wave_speed_mps;

    let true_positions = [12.5_f64, 30.0, 50.0, 67.3, 88.9];
    for &true_pos in &true_positions {
        let t_a_s = true_pos / speed;
        let t_b_s = (100.0 - true_pos) / speed;

        let forward = processor.localize_1d_tdoa_pair(0, t_a_s, 1, t_b_s);
        assert!(forward.valid);
        assert_eq!(forward.pair_count, 1);
        assert!((forward.position_m - true_pos).abs() <= 0.15);
        assert!(forward.residual_ms <= 1.0e-6);

        let reversed = processor.localize_1d_tdoa_pair(1, t_b_s, 0, t_a_s);
        assert!(reversed.valid);
        assert!((reversed.position_m - true_pos).abs() <= 0.15);
        assert!(reversed.residual_ms <= 1.0e-6);
    }

    let invalid_same = processor.localize_1d_tdoa_pair(0, 0.0, 0, 0.0);
    assert!(!invalid_same.valid);
    assert_eq!(invalid_same.pair_count, 0);

    let invalid_oob = processor.localize_1d_tdoa_pair(0, 0.0, MAX_AE_CHANNELS, 0.0);
    assert!(!invalid_oob.valid);

    let invalid_nan = processor.localize_1d_tdoa_pair(0, f64::NAN, 1, 0.0);
    assert!(!invalid_nan.valid);
}

#[test]
fn rt_zero_heap_allocation() {
    let config = AeDspConfig {
        active_channels: MAX_AE_CHANNELS,
        ..default_test_config()
    };
    let mut processor = BridgeAeHitTdoaRtProcessor::new(config);
    let mut out_hits = [RtAeHitFrame::EMPTY; MAX_AE_CHANNELS];
    let mut total_hits = 0usize;

    assert_no_alloc(|| {
        for idx in 0..4096usize {
            let phase = (idx % 300) as f32;
            let amp = if phase > 20.0 && phase < 55.0 {
                0.45 * (1.0 - (phase - 20.0) / 35.0)
            } else {
                0.0
            };
            let frame = [amp; MAX_AE_CHANNELS];
            total_hits += processor.process_sample_no_alloc(&frame, &mut out_hits);
        }
    });

    assert!(total_hits > 0);
    assert_eq!(MAX_ACTIVE_HITS, 64);
}

#[test]
fn hit_lockout_and_reset_behavior() {
    let config = AeDspConfig {
        hdt_samples: 10,
        hlt_samples: 80,
        active_channels: 1,
        ..default_test_config()
    };
    let mut processor = BridgeAeHitTdoaRtProcessor::new(config);
    let mut out_hits = [RtAeHitFrame::EMPTY; MAX_AE_CHANNELS];
    let mut emitted_first = 0usize;

    for idx in 0..100usize {
        let val = if (5..=12).contains(&idx) || (40..=48).contains(&idx) {
            0.5_f32
        } else {
            0.0_f32
        };
        let frame = [val, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        emitted_first += processor.process_sample_no_alloc(&frame, &mut out_hits);
    }
    assert_eq!(emitted_first, 1);

    processor.reset();
    let mut emitted_after_reset = 0usize;
    for idx in 0..40usize {
        let val = if (5..=12).contains(&idx) {
            0.5_f32
        } else {
            0.0_f32
        };
        let frame = [val, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        emitted_after_reset += processor.process_sample_no_alloc(&frame, &mut out_hits);
    }
    assert_eq!(emitted_after_reset, 1);
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bridge_ae_hit_tdoa_rt_dsp");
    let forbidden_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let kw_reserved = ["g", "en"].concat();

    let mut checked = 0_usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        for token in &forbidden_tokens {
            assert!(
                !text.contains(token.as_str()),
                "源码卫生检查失败：{path:?} 包含禁用标记 {token}"
            );
        }
        for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
            assert_ne!(
                word,
                kw_reserved.as_str(),
                "源码卫生检查失败：{path:?} 使用保留字 {kw_reserved}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
    Ok(())
}
