use assert_no_alloc::assert_no_alloc;

use super::{
    BlindWatermarkDetector, DemoGuardInjector, SpreadEchoWatermarkEmbedder, WatermarkDspConfig,
};

fn default_test_config() -> WatermarkDspConfig {
    WatermarkDspConfig {
        sample_rate_hz: 48_000.0,
        strength_db: -28.0,
        echo_delay_zero_samples: 48,
        echo_delay_one_samples: 96,
        chip_len: 256,
        seed: 0x5741_5445_524D_4152,
    }
}

fn fill_stereo_test_tone(left: &mut [f32], right: &mut [f32], start_sample: usize, sr: f32) {
    let frames = left.len().min(right.len());
    for i in 0..frames {
        let t = (start_sample + i) as f32 / sr;
        let base = (t * core::f32::consts::TAU * 220.0).sin() * 0.35
            + (t * core::f32::consts::TAU * 440.0).sin() * 0.25
            + (t * core::f32::consts::TAU * 660.0).sin() * 0.15;
        let stereo_shift = (t * core::f32::consts::TAU * 330.0).sin() * 0.12;
        left[i] = base + stereo_shift;
        right[i] = base - stereo_shift;
    }
}

#[test]
fn snr_meets_26db_threshold_at_minus_28_dbfs() {
    let config = default_test_config();
    let mut embedder = SpreadEchoWatermarkEmbedder::new(config);
    let bits = [1_u8, 0, 1, 1, 0, 0, 1, 0];

    let mut dry_l = [0.0_f32; 256];
    let mut dry_r = [0.0_f32; 256];
    let mut wet_l = [0.0_f32; 256];
    let mut wet_r = [0.0_f32; 256];

    let mut signal_energy = 0.0_f64;
    let mut noise_energy = 0.0_f64;

    for (block_idx, &bit) in bits.iter().enumerate() {
        fill_stereo_test_tone(
            &mut dry_l,
            &mut dry_r,
            block_idx * 256,
            config.sample_rate_hz,
        );
        wet_l.copy_from_slice(&dry_l);
        wet_r.copy_from_slice(&dry_r);

        embedder.process_block_in_place(&mut wet_l, &mut wet_r, &[bit]);

        for i in 0..256 {
            let dl = dry_l[i] as f64;
            let dr = dry_r[i] as f64;
            let el = (wet_l[i] - dry_l[i]) as f64;
            let er = (wet_r[i] - dry_r[i]) as f64;
            signal_energy += dl * dl + dr * dr;
            noise_energy += el * el + er * er;
        }
    }

    assert!(noise_energy > 0.0);
    let snr_db = 10.0 * (signal_energy / noise_energy).log10();
    assert!(
        snr_db >= 26.0,
        "expected SNR >= 26.0 dB, got {snr_db:.2} dB"
    );
    assert!(
        snr_db <= 42.0,
        "watermark energy unexpectedly faint: {snr_db:.2} dB"
    );
}

#[test]
fn blind_detector_locks_and_decodes_clean_and_gain_scaled_audio() {
    let config = default_test_config();
    let mut embedder = SpreadEchoWatermarkEmbedder::new(config);
    let mut detector_clean = BlindWatermarkDetector::new(config);
    let mut detector_scaled_down = BlindWatermarkDetector::new(config);
    let mut detector_scaled_up = BlindWatermarkDetector::new(config);

    let bits = [1_u8, 0, 1, 1, 0, 0, 1, 0];
    let mut block_l = [0.0_f32; 256];
    let mut block_r = [0.0_f32; 256];
    let mut scaled_l = [0.0_f32; 256];
    let mut scaled_r = [0.0_f32; 256];

    for (block_idx, &expected_bit) in bits.iter().enumerate() {
        fill_stereo_test_tone(
            &mut block_l,
            &mut block_r,
            block_idx * 256,
            config.sample_rate_hz,
        );
        embedder.process_block_in_place(&mut block_l, &mut block_r, &[expected_bit]);

        let clean_metrics = detector_clean.analyze_block(&block_l, &block_r);
        assert_eq!(clean_metrics.decoded_bit, expected_bit);
        assert!(clean_metrics.frame_locked);
        assert!(
            clean_metrics.confidence_ratio >= 0.85,
            "clean confidence_ratio = {}",
            clean_metrics.confidence_ratio
        );
        assert!(clean_metrics.estimated_snr_db >= 20.0);

        for i in 0..256 {
            scaled_l[i] = block_l[i] * 0.75;
            scaled_r[i] = block_r[i] * 0.75;
        }
        let down_metrics = detector_scaled_down.analyze_block(&scaled_l, &scaled_r);
        assert_eq!(down_metrics.decoded_bit, expected_bit);
        assert!(down_metrics.frame_locked);
        assert!(
            down_metrics.confidence_ratio >= 0.85,
            "gain-scaled 0.75x confidence_ratio = {}",
            down_metrics.confidence_ratio
        );

        for i in 0..256 {
            scaled_l[i] = block_l[i] * 1.25;
            scaled_r[i] = block_r[i] * 1.25;
        }
        let up_metrics = detector_scaled_up.analyze_block(&scaled_l, &scaled_r);
        assert_eq!(up_metrics.decoded_bit, expected_bit);
        assert!(up_metrics.frame_locked);
        assert!(
            up_metrics.confidence_ratio >= 0.85,
            "gain-scaled 1.25x confidence_ratio = {}",
            up_metrics.confidence_ratio
        );
    }
}

#[test]
fn blind_detector_rejects_unwatermarked_audio() {
    let config = default_test_config();
    let mut detector = BlindWatermarkDetector::new(config);
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];

    for block_idx in 0..6 {
        fill_stereo_test_tone(
            &mut left,
            &mut right,
            block_idx * 256,
            config.sample_rate_hz,
        );
        let metrics = detector.analyze_block(&left, &right);
        assert!(!metrics.frame_locked);
        assert!(metrics.confidence_ratio < 0.5);
    }
}

#[test]
fn demo_guard_injector_applies_gain_mask_and_beep() {
    let mut guard = DemoGuardInjector::new(48_000.0, 1_000.0, -12.0);
    let mut left = [0.5_f32; 256];
    let mut right = [-0.5_f32; 256];

    guard.apply_guard_block(&mut left, &mut right, 1.0, false);
    assert!((left[255] - 0.5).abs() < 1.0e-4);
    assert!((right[255] + 0.5).abs() < 1.0e-4);

    for _ in 0..4 {
        left.fill(0.5);
        right.fill(-0.5);
        guard.apply_guard_block(&mut left, &mut right, 0.0, false);
    }
    assert!(left[255].abs() < 1.0e-3);
    assert!(right[255].abs() < 1.0e-3);

    let mut beep_energy = 0.0_f32;
    for _ in 0..4 {
        left.fill(0.0);
        right.fill(0.0);
        guard.apply_guard_block(&mut left, &mut right, 0.0, true);
        for &s in &left {
            assert!(s.is_finite());
            beep_energy += s * s;
        }
    }
    assert!(beep_energy > 1.0);
}

#[test]
fn rt_zero_alloc_1000_blocks_256_samples_under_assert_no_alloc() {
    let config = default_test_config();
    let mut embedder = SpreadEchoWatermarkEmbedder::new(config);
    let mut guard = DemoGuardInjector::new(config.sample_rate_hz, 1_000.0, -18.0);
    let mut detector = BlindWatermarkDetector::new(config);
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    let bit_zero = [0_u8];
    let bit_one = [1_u8];

    let locked_blocks = assert_no_alloc(|| {
        let mut locked = 0_usize;
        for block_idx in 0..1_000_usize {
            fill_stereo_test_tone(
                &mut left,
                &mut right,
                block_idx * 256,
                config.sample_rate_hz,
            );
            let bits: &[u8] = if (block_idx & 1) == 0 {
                &bit_one
            } else {
                &bit_zero
            };
            embedder.process_block_in_place(&mut left, &mut right, bits);
            guard.apply_guard_block(&mut left, &mut right, 1.0, false);
            let metrics = detector.analyze_block(&left, &right);
            if metrics.frame_locked {
                locked += 1;
            }
        }
        locked
    });

    assert_eq!(locked_blocks, 1_000);
}

#[test]
fn edge_cases_empty_and_non_finite_inputs_are_safe() {
    let config = WatermarkDspConfig {
        sample_rate_hz: f32::NAN,
        strength_db: f32::INFINITY,
        echo_delay_zero_samples: 0,
        echo_delay_one_samples: 0,
        chip_len: 4,
        seed: 7,
    };
    let mut embedder = SpreadEchoWatermarkEmbedder::new(config);
    let mut guard = DemoGuardInjector::new(0.0, -10.0, f32::NAN);
    let mut detector = BlindWatermarkDetector::new(config);

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    embedder.process_block_in_place(&mut empty_l, &mut empty_r, &[]);
    guard.apply_guard_block(&mut empty_l, &mut empty_r, f32::NAN, true);
    let empty_metrics = detector.analyze_block(&empty_l, &empty_r);
    assert!(!empty_metrics.frame_locked);

    let mut dirty_l = [f32::NAN, f32::INFINITY, 1.0e-30, -0.25];
    let mut dirty_r = [f32::NEG_INFINITY, 0.25, -1.0e-30, f32::NAN];
    embedder.process_block_in_place(&mut dirty_l, &mut dirty_r, &[]);
    guard.apply_guard_block(&mut dirty_l, &mut dirty_r, 0.5, true);
    let metrics = detector.analyze_block(&dirty_l, &dirty_r);
    assert!(metrics.correlation_score.is_finite());
    assert!(metrics.confidence_ratio.is_finite());
    assert!(metrics.estimated_snr_db.is_finite());
    for (&l, &r) in dirty_l.iter().zip(dirty_r.iter()) {
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
}
