use super::{
    ANALYZER_HISTORY_SCHEMA_VERSION, AnalyzerHistoryConfig, AnalyzerHistoryError,
    AnalyzerHistoryFrame, AnalyzerHistoryRing, LoudnessSnapshot, SpectrumBandCount,
    TimestampAlignmentMode, aggregate_linear_spectrum_to_log_bands, build_log_frequency_bands,
    fnv1a_64, fnv1a_64_hex, ms_to_sample, sample_to_ms, sha256_hex,
};

fn sample_config(capacity: usize, band_count: SpectrumBandCount) -> AnalyzerHistoryConfig {
    AnalyzerHistoryConfig {
        capacity,
        sample_rate_hz: 48_000,
        band_count,
        min_hz: 20.0,
        max_hz: 20_000.0,
    }
}

fn sample_frame(
    sequence: u64,
    timestamp_samples: u64,
    band_count: SpectrumBandCount,
    base_db: f32,
    short_term_lufs: f64,
    integrated_lufs: f64,
    true_peak_dbtp: f64,
) -> AnalyzerHistoryFrame {
    let band_db = (0..band_count.count())
        .map(|idx| base_db + (idx as f32) * 0.25)
        .collect();
    AnalyzerHistoryFrame {
        sequence,
        timestamp_samples,
        sample_rate_hz: 48_000,
        band_count,
        band_db,
        loudness: LoudnessSnapshot {
            momentary_lufs: short_term_lufs + 1.0,
            short_term_lufs,
            integrated_lufs,
            true_peak_dbtp,
            loudness_range_lu: 6.5,
        },
    }
}

#[test]
fn band_count_supports_32_64_128_and_rejects_others() {
    for &band_count in &SpectrumBandCount::ALL {
        let parsed = SpectrumBandCount::from_count(band_count.count());
        assert_eq!(parsed, Ok(band_count));
    }
    assert_eq!(
        SpectrumBandCount::from_count(16),
        Err(AnalyzerHistoryError::UnsupportedBandCount { count: 16 })
    );
    assert_eq!(
        SpectrumBandCount::from_count(256),
        Err(AnalyzerHistoryError::UnsupportedBandCount { count: 256 })
    );
}

#[test]
fn log_frequency_bands_are_monotonic_and_cover_range() {
    for &band_count in &SpectrumBandCount::ALL {
        let bands = build_log_frequency_bands(20.0, 20_000.0, 48_000, band_count);
        assert!(bands.is_ok());
        let bands = match bands {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_eq!(bands.len(), band_count.count());
        assert!((bands[0].low_hz - 20.0).abs() < 1e-9);
        assert!((bands[bands.len() - 1].high_hz - 20_000.0).abs() < 1e-9);

        let first_ratio = bands[0].high_hz / bands[0].low_hz;
        for (idx, band) in bands.iter().enumerate() {
            assert_eq!(band.index, idx);
            assert!(band.low_hz < band.center_hz && band.center_hz < band.high_hz);
            let ratio = band.high_hz / band.low_hz;
            assert!((ratio - first_ratio).abs() < 1e-6);
            if idx > 0 {
                assert!((band.low_hz - bands[idx - 1].high_hz).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn log_frequency_band_aggregation_maps_peak_energy() {
    let fft_size = 1024;
    let sample_rate = 48_000;
    let mut spectrum = vec![0.0_f32; fft_size / 2 + 1];
    let target_bin = 21;
    spectrum[target_bin] = 1.0;

    let bands = aggregate_linear_spectrum_to_log_bands(
        &spectrum,
        fft_size,
        sample_rate,
        20.0,
        20_000.0,
        SpectrumBandCount::Bands32,
        -120.0,
    );
    assert!(bands.is_ok());
    let bands = match bands {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(bands.len(), 32);

    let mut peak_idx = 0usize;
    let mut peak_db = f32::NEG_INFINITY;
    for (idx, &db) in bands.iter().enumerate() {
        assert!(db.is_finite());
        if db > peak_db {
            peak_db = db;
            peak_idx = idx;
        }
    }
    assert!(peak_db > -20.0);
    assert!(peak_idx > 10 && peak_idx < 25);
}

#[test]
fn ring_evicts_oldest_and_tracks_counters() {
    let config = sample_config(3, SpectrumBandCount::Bands32);
    let mut ring = match AnalyzerHistoryRing::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(ring.is_empty());
    assert!(!ring.is_full());

    for idx in 1..=5_u64 {
        let frame = sample_frame(
            idx,
            idx * 480,
            SpectrumBandCount::Bands32,
            -60.0 + idx as f32,
            -20.0 + idx as f64,
            -16.0,
            -1.5 + idx as f64 * 0.1,
        );
        let evicted = ring.push_frame(frame);
        assert!(evicted.is_ok());
        if let Ok(popped) = evicted {
            if idx <= 3 {
                assert!(popped.is_none());
            } else {
                assert_eq!(popped.map(|f| f.sequence), Some(idx - 3));
            }
        }
    }

    assert_eq!(ring.len(), 3);
    assert!(ring.is_full());
    assert_eq!(ring.total_pushed(), 5);
    assert_eq!(ring.dropped_frames(), 2);
    assert_eq!(ring.oldest().map(|f| f.sequence), Some(3));
    assert_eq!(ring.latest().map(|f| f.sequence), Some(5));

    let sequences: Vec<u64> = ring.iter_chronological().map(|f| f.sequence).collect();
    assert_eq!(sequences, vec![3, 4, 5]);
}

#[test]
fn ring_rejects_out_of_order_and_invalid_frames() {
    let config = sample_config(4, SpectrumBandCount::Bands64);
    let mut ring = match AnalyzerHistoryRing::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let first = sample_frame(
        10,
        1_000,
        SpectrumBandCount::Bands64,
        -50.0,
        -14.0,
        -14.2,
        -1.0,
    );
    assert!(ring.push_frame(first).is_ok());

    let older_ts = sample_frame(
        11,
        900,
        SpectrumBandCount::Bands64,
        -50.0,
        -14.0,
        -14.2,
        -1.0,
    );
    assert_eq!(
        ring.push_frame(older_ts),
        Err(AnalyzerHistoryError::NonMonotonicTimestamp {
            previous: 1_000,
            current: 900,
        })
    );

    let same_seq = sample_frame(
        10,
        1_200,
        SpectrumBandCount::Bands64,
        -50.0,
        -14.0,
        -14.2,
        -1.0,
    );
    assert_eq!(
        ring.push_frame(same_seq),
        Err(AnalyzerHistoryError::NonIncreasingSequence {
            previous: 10,
            current: 10,
        })
    );

    let wrong_band = sample_frame(
        11,
        1_200,
        SpectrumBandCount::Bands32,
        -50.0,
        -14.0,
        -14.2,
        -1.0,
    );
    assert_eq!(
        ring.push_frame(wrong_band),
        Err(AnalyzerHistoryError::BandCountMismatch {
            expected: 64,
            actual: 32,
        })
    );

    let mut nan_frame = sample_frame(
        11,
        1_200,
        SpectrumBandCount::Bands64,
        -50.0,
        -14.0,
        -14.2,
        -1.0,
    );
    nan_frame.loudness.short_term_lufs = f64::NAN;
    assert_eq!(
        ring.push_frame(nan_frame),
        Err(AnalyzerHistoryError::NonFiniteValue {
            field: "short_term_lufs",
        })
    );
}

#[test]
fn timestamp_alignment_supports_nearest_floor_and_interpolation() {
    let config = sample_config(8, SpectrumBandCount::Bands32);
    let mut ring = match AnalyzerHistoryRing::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let f1 = sample_frame(1, 0, SpectrumBandCount::Bands32, -60.0, -20.0, -18.0, -4.0);
    let f2 = sample_frame(
        2,
        1_000,
        SpectrumBandCount::Bands32,
        -40.0,
        -12.0,
        -15.0,
        -2.0,
    );
    assert!(ring.push_frame(f1).is_ok());
    assert!(ring.push_frame(f2).is_ok());

    let floor_aligned = ring.align_frame_at_sample(750, 1_000, TimestampAlignmentMode::Floor);
    assert!(floor_aligned.is_ok());
    if let Ok(aligned) = floor_aligned {
        assert_eq!(aligned.actual_sample, 0);
        assert_eq!(aligned.skew_samples, 750);
        assert!(!aligned.interpolated);
        assert_eq!(aligned.lower_sequence, 1);
    }

    let nearest_aligned = ring.align_frame_at_sample(750, 1_000, TimestampAlignmentMode::Nearest);
    assert!(nearest_aligned.is_ok());
    if let Ok(aligned) = nearest_aligned {
        assert_eq!(aligned.actual_sample, 1_000);
        assert_eq!(aligned.skew_samples, 250);
        assert!(!aligned.interpolated);
        assert_eq!(aligned.upper_sequence, 2);
    }

    let interp_aligned =
        ring.align_frame_at_sample(500, 1_000, TimestampAlignmentMode::LinearInterpolate);
    assert!(interp_aligned.is_ok());
    if let Ok(aligned) = interp_aligned {
        assert_eq!(aligned.actual_sample, 500);
        assert_eq!(aligned.skew_samples, 0);
        assert!(aligned.interpolated);
        assert_eq!(aligned.lower_sequence, 1);
        assert_eq!(aligned.upper_sequence, 2);
        assert!((aligned.frame.loudness.short_term_lufs - (-16.0)).abs() < 1e-9);
        assert!((aligned.frame.loudness.true_peak_dbtp - (-3.0)).abs() < 1e-9);
        assert!((aligned.frame.band_db[0] - (-50.0)).abs() < 1e-5);
    }

    let exceeded = ring.align_frame_at_sample(5_000, 200, TimestampAlignmentMode::Nearest);
    assert_eq!(
        exceeded,
        Err(AnalyzerHistoryError::AlignmentSkewExceeded {
            target_sample: 5_000,
            max_skew_samples: 200,
            actual_skew_samples: 4_000,
        })
    );

    let ms_target = sample_to_ms(500, 48_000);
    let converted = ms_to_sample(ms_target, 48_000, "target_ms");
    assert_eq!(converted, Ok(500));
    let by_ms = ring.align_frame_at_ms(ms_target, 25.0, TimestampAlignmentMode::LinearInterpolate);
    assert!(by_ms.is_ok());
}

#[test]
fn fnv1a_and_sha256_match_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64_hex(b"foobar"), "85944171f73967e8");
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn summary_and_range_slice_compute_expected_metrics() {
    let config = sample_config(8, SpectrumBandCount::Bands128);
    let mut ring = match AnalyzerHistoryRing::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(
        ring.push_frame(sample_frame(
            1,
            0,
            SpectrumBandCount::Bands128,
            -50.0,
            -18.0,
            -16.0,
            -3.0
        ))
        .is_ok()
    );
    assert!(
        ring.push_frame(sample_frame(
            2,
            24_000,
            SpectrumBandCount::Bands128,
            -45.0,
            -14.0,
            -14.5,
            -1.2
        ))
        .is_ok()
    );
    assert!(
        ring.push_frame(sample_frame(
            3,
            48_000,
            SpectrumBandCount::Bands128,
            -48.0,
            -16.0,
            -15.0,
            -2.0
        ))
        .is_ok()
    );

    let summary = ring.summary();
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.frame_count, 3);
        assert_eq!(s.first_sample, 0);
        assert_eq!(s.last_sample, 48_000);
        assert!((s.duration_ms - 1_000.0).abs() < 1e-6);
        assert!((s.min_short_term_lufs - (-18.0)).abs() < 1e-9);
        assert!((s.max_short_term_lufs - (-14.0)).abs() < 1e-9);
        assert!((s.mean_short_term_lufs - (-16.0)).abs() < 1e-9);
        assert!((s.max_true_peak_dbtp - (-1.2)).abs() < 1e-9);
        assert_eq!(s.peak_hold_band_db.len(), 128);
        assert_eq!(s.average_band_db.len(), 128);
        assert!((s.peak_hold_band_db[0] - (-45.0)).abs() < 1e-5);
    }

    let sliced = ring.slice_by_sample_range(20_000, 48_000);
    assert!(sliced.is_ok());
    if let Ok(items) = sliced {
        let seqs: Vec<u64> = items.into_iter().map(|f| f.sequence).collect();
        assert_eq!(seqs, vec![2, 3]);
    }
    assert_eq!(
        ring.slice_by_sample_range(100, 50),
        Err(AnalyzerHistoryError::InvalidSampleRange {
            start_sample: 100,
            end_sample: 50,
        })
    );
}

#[test]
fn json_roundtrip_preserves_state_and_verifies_digests() {
    let config = sample_config(4, SpectrumBandCount::Bands64);
    let mut ring = match AnalyzerHistoryRing::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut frame_zero = sample_frame(1, 0, SpectrumBandCount::Bands64, -55.0, -17.0, -15.5, -2.5);
    frame_zero.band_db[0] = -0.0;
    frame_zero.loudness.short_term_lufs = -0.0;
    assert!(ring.push_frame(frame_zero).is_ok());
    assert!(
        ring.push_frame(sample_frame(
            2,
            480,
            SpectrumBandCount::Bands64,
            -40.0,
            -13.0,
            -14.0,
            -0.8
        ))
        .is_ok()
    );

    let json = ring.to_json_string();
    assert!(json.is_ok());
    let json = match json {
        Ok(v) => v,
        Err(_) => return,
    };

    let restored = AnalyzerHistoryRing::from_json_str(&json);
    assert!(restored.is_ok());
    let restored = match restored {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(restored, ring);
    assert_eq!(restored.fnv1a_64(), ring.fnv1a_64());
    assert_eq!(restored.sha256_hex(), ring.sha256_hex());

    let mut tampered = ring.to_snapshot();
    tampered.frames[0].loudness.true_peak_dbtp = -9.9;
    let err = AnalyzerHistoryRing::from_snapshot(tampered);
    assert!(matches!(
        err,
        Err(AnalyzerHistoryError::FnvDigestMismatch { .. })
    ));

    let mut bad_sha = ring.to_snapshot();
    bad_sha.sha256 = "0".repeat(64);
    let err = AnalyzerHistoryRing::from_snapshot(bad_sha);
    assert!(matches!(
        err,
        Err(AnalyzerHistoryError::Sha256DigestMismatch { .. })
    ));

    let mut bad_ver = ring.to_snapshot();
    bad_ver.schema_version = ANALYZER_HISTORY_SCHEMA_VERSION + 1;
    assert_eq!(
        AnalyzerHistoryRing::from_snapshot(bad_ver),
        Err(AnalyzerHistoryError::UnsupportedSchemaVersion {
            expected: ANALYZER_HISTORY_SCHEMA_VERSION,
            actual: ANALYZER_HISTORY_SCHEMA_VERSION + 1,
        })
    );
}
