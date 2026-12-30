#[path = "../src/analyzer_history_model/mod.rs"]
mod analyzer_history_model;

use analyzer_history_model::{
    ANALYZER_HISTORY_SCHEMA_VERSION, AnalyzerHistoryConfig, AnalyzerHistoryError,
    AnalyzerHistoryFrame, AnalyzerHistoryRing, LoudnessSnapshot, MAX_BAND_DB,
    MAX_LOUDNESS_RANGE_LU, MAX_LUFS, MAX_RING_CAPACITY, MAX_SAMPLE_RATE_HZ, MAX_TRUE_PEAK_DBTP,
    MIN_BAND_DB, MIN_LUFS, MIN_SAMPLE_RATE_HZ, MIN_SUPPORTED_FREQ_HZ, MIN_TRUE_PEAK_DBTP,
    SpectrumBandCount, TimestampAlignmentMode, aggregate_linear_spectrum_to_log_bands,
    build_log_frequency_bands, fnv1a_64, fnv1a_64_hex, ms_to_sample, sample_to_ms, sha256,
    sha256_hex,
};

fn build_config(
    capacity: usize,
    sample_rate_hz: u32,
    band_count: SpectrumBandCount,
) -> AnalyzerHistoryConfig {
    AnalyzerHistoryConfig {
        capacity,
        sample_rate_hz,
        band_count,
        min_hz: 20.0,
        max_hz: 20_000.0,
    }
}

fn build_frame(
    sequence: u64,
    timestamp_samples: u64,
    sample_rate_hz: u32,
    band_count: SpectrumBandCount,
    base_db: f32,
    short_term_lufs: f64,
    integrated_lufs: f64,
    true_peak_dbtp: f64,
) -> AnalyzerHistoryFrame {
    let band_db = (0..band_count.count())
        .map(|idx| base_db + (idx as f32) * 0.125)
        .collect();
    AnalyzerHistoryFrame {
        sequence,
        timestamp_samples,
        sample_rate_hz,
        band_count,
        band_db,
        loudness: LoudnessSnapshot {
            momentary_lufs: short_term_lufs + 0.5,
            short_term_lufs,
            integrated_lufs,
            true_peak_dbtp,
            loudness_range_lu: 5.5,
        },
    }
}

fn build_ring(config: AnalyzerHistoryConfig) -> AnalyzerHistoryRing {
    match AnalyzerHistoryRing::new(config) {
        Ok(ring) => ring,
        Err(err) => {
            assert!(false, "初始化环形缓冲区失败：{err}");
            loop {}
        }
    }
}

fn has_simplified_cjk_char(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn assert_simplified_chinese_error(err: &AnalyzerHistoryError) {
    let msg = err.to_string();
    assert!(!msg.trim().is_empty(), "错误文案不能为空");
    assert!(has_simplified_cjk_char(&msg), "错误文案缺少中文字符：{msg}");
    for ch in [
        '錯', '誤', '無', '範', '圍', '數', '頻', '緩', '歷', '驗', '參', '節',
    ] {
        assert!(!msg.contains(ch), "错误文案包含繁体字符 {ch}：{msg}");
    }
}

#[test]
fn deterministic_fingerprint_vectors_and_signed_zero_invariance() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64_hex(b"a"), "af63dc4c8601ec8c");
    assert_eq!(fnv1a_64_hex(b"foobar"), "85944171f73967e8");
    assert_eq!(fnv1a_64_hex(b"foobar").len(), 16);

    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let long_input = [b'a'; 128];
    assert_eq!(sha256(&long_input).len(), 32);
    assert_eq!(sha256_hex(&long_input).len(), 64);

    let pos_cfg = AnalyzerHistoryConfig {
        capacity: 4,
        sample_rate_hz: 48_000,
        band_count: SpectrumBandCount::Bands32,
        min_hz: 20.0,
        max_hz: 20_000.0,
    };
    let mut ring_pos = build_ring(pos_cfg);
    let mut ring_neg = build_ring(pos_cfg);

    let mut frame_pos = build_frame(
        1,
        0,
        48_000,
        SpectrumBandCount::Bands32,
        -30.0,
        -14.0,
        -14.5,
        -1.0,
    );
    let mut frame_neg = frame_pos.clone();
    frame_pos.band_db[0] = 0.0;
    frame_neg.band_db[0] = -0.0;
    frame_pos.loudness.momentary_lufs = 0.0;
    frame_neg.loudness.momentary_lufs = -0.0;
    frame_pos.loudness.short_term_lufs = 0.0;
    frame_neg.loudness.short_term_lufs = -0.0;
    frame_pos.loudness.integrated_lufs = 0.0;
    frame_neg.loudness.integrated_lufs = -0.0;
    frame_pos.loudness.true_peak_dbtp = 0.0;
    frame_neg.loudness.true_peak_dbtp = -0.0;
    frame_pos.loudness.loudness_range_lu = 0.0;
    frame_neg.loudness.loudness_range_lu = -0.0;

    assert_eq!(frame_pos.canonical_bytes(), frame_neg.canonical_bytes());
    assert_eq!(frame_pos.fnv1a_64(), frame_neg.fnv1a_64());
    assert_eq!(frame_pos.fnv1a_64_hex(), frame_neg.fnv1a_64_hex());
    assert_eq!(frame_pos.sha256(), frame_neg.sha256());
    assert_eq!(frame_pos.sha256_hex(), frame_neg.sha256_hex());
    assert_eq!(frame_pos.timestamp_secs(), 0.0);
    assert_eq!(frame_pos.timestamp_ms(), 0.0);

    assert!(ring_pos.push_frame(frame_pos).is_ok());
    assert!(ring_neg.push_frame(frame_neg).is_ok());
    assert_eq!(ring_pos.canonical_bytes(), ring_neg.canonical_bytes());
    assert_eq!(ring_pos.fnv1a_64_hex(), ring_neg.fnv1a_64_hex());
    assert_eq!(ring_pos.sha256_hex(), ring_neg.sha256_hex());

    let baseline_fnv = ring_pos.fnv1a_64();
    let baseline_sha = ring_pos.sha256_hex();
    assert_eq!(ring_pos.fnv1a_64(), baseline_fnv);
    assert_eq!(ring_pos.sha256_hex(), baseline_sha);

    let mut ring_diff_cap = build_ring(build_config(5, 48_000, SpectrumBandCount::Bands32));
    assert!(
        ring_diff_cap
            .push_frame(build_frame(
                1,
                0,
                48_000,
                SpectrumBandCount::Bands32,
                -30.0,
                -14.0,
                -14.5,
                -1.0,
            ))
            .is_ok()
    );
    assert_ne!(ring_diff_cap.fnv1a_64(), baseline_fnv);
    assert_ne!(ring_diff_cap.sha256_hex(), baseline_sha);

    let mut ring_diff_val = build_ring(pos_cfg);
    let mut frame_changed = build_frame(
        1,
        0,
        48_000,
        SpectrumBandCount::Bands32,
        -30.0,
        -14.0,
        -14.5,
        -1.0,
    );
    frame_changed.band_db[1] += 0.5;
    assert!(ring_diff_val.push_frame(frame_changed).is_ok());
    assert_ne!(ring_diff_val.fnv1a_64(), ring_pos.fnv1a_64());
    assert_ne!(ring_diff_val.sha256_hex(), ring_pos.sha256_hex());
}

#[test]
fn serialization_roundtrip_and_tamper_detection() {
    for &band_count in &SpectrumBandCount::ALL {
        let cfg = build_config(3, 48_000, band_count);
        let empty = build_ring(cfg);
        let empty_json = match empty.to_json_string() {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "空缓冲区序列化失败：{err}");
                return;
            }
        };
        let restored_empty = AnalyzerHistoryRing::from_json_str(&empty_json);
        assert_eq!(restored_empty, Ok(empty.clone()));

        let mut ring = build_ring(cfg);
        for seq in 1..=5_u64 {
            assert!(
                ring.push_frame(build_frame(
                    seq,
                    seq * 256,
                    48_000,
                    band_count,
                    -60.0 + seq as f32,
                    -20.0 + seq as f64,
                    -16.0,
                    -2.5 + seq as f64 * 0.25,
                ))
                .is_ok()
            );
        }

        let compact = match ring.to_json_string() {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "紧凑 JSON 序列化失败：{err}");
                return;
            }
        };
        let pretty = match ring.to_json_pretty() {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "格式化 JSON 序列化失败：{err}");
                return;
            }
        };
        assert_eq!(
            AnalyzerHistoryRing::from_json_str(&compact),
            Ok(ring.clone())
        );
        assert_eq!(
            AnalyzerHistoryRing::from_json_str(&pretty),
            Ok(ring.clone())
        );

        let mut upper_snapshot = ring.to_snapshot();
        upper_snapshot.fnv1a_64 = upper_snapshot.fnv1a_64.to_ascii_uppercase();
        upper_snapshot.sha256 = upper_snapshot.sha256.to_ascii_uppercase();
        assert_eq!(
            AnalyzerHistoryRing::from_snapshot(upper_snapshot),
            Ok(ring.clone())
        );

        let mut bad_version = ring.to_snapshot();
        bad_version.schema_version = ANALYZER_HISTORY_SCHEMA_VERSION + 2;
        assert_eq!(
            AnalyzerHistoryRing::from_snapshot(bad_version),
            Err(AnalyzerHistoryError::UnsupportedSchemaVersion {
                expected: ANALYZER_HISTORY_SCHEMA_VERSION,
                actual: ANALYZER_HISTORY_SCHEMA_VERSION + 2,
            })
        );

        let mut bad_counters = ring.to_snapshot();
        bad_counters.total_pushed += 1;
        assert!(matches!(
            AnalyzerHistoryRing::from_snapshot(bad_counters),
            Err(AnalyzerHistoryError::InconsistentSnapshotCounters { .. })
        ));

        let mut bad_fnv = ring.to_snapshot();
        bad_fnv.fnv1a_64 = "0000000000000000".to_owned();
        assert!(matches!(
            AnalyzerHistoryRing::from_snapshot(bad_fnv),
            Err(AnalyzerHistoryError::FnvDigestMismatch { .. })
        ));

        let mut bad_sha = ring.to_snapshot();
        bad_sha.sha256 = "f".repeat(64);
        assert!(matches!(
            AnalyzerHistoryRing::from_snapshot(bad_sha),
            Err(AnalyzerHistoryError::Sha256DigestMismatch { .. })
        ));

        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.total_pushed(), 0);
        assert_eq!(ring.dropped_frames(), 0);
        assert_eq!(ring.fnv1a_64(), empty.fnv1a_64());
        assert_eq!(ring.sha256_hex(), empty.sha256_hex());
    }

    assert!(matches!(
        AnalyzerHistoryRing::from_json_str("{not-valid-json"),
        Err(AnalyzerHistoryError::JsonDeserializeFailed { .. })
    ));
}

#[test]
fn boundary_values_and_nan_sanitization() {
    assert!(matches!(
        AnalyzerHistoryRing::new(build_config(0, 48_000, SpectrumBandCount::Bands32)),
        Err(AnalyzerHistoryError::InvalidCapacity {
            capacity: 0,
            max: MAX_RING_CAPACITY,
        })
    ));
    assert!(matches!(
        AnalyzerHistoryRing::new(build_config(
            MAX_RING_CAPACITY + 1,
            48_000,
            SpectrumBandCount::Bands32,
        )),
        Err(AnalyzerHistoryError::InvalidCapacity {
            capacity,
            max: MAX_RING_CAPACITY,
        }) if capacity == MAX_RING_CAPACITY + 1
    ));

    assert!(matches!(
        AnalyzerHistoryRing::new(build_config(
            4,
            MIN_SAMPLE_RATE_HZ - 1,
            SpectrumBandCount::Bands32,
        )),
        Err(AnalyzerHistoryError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        AnalyzerHistoryRing::new(build_config(
            4,
            MAX_SAMPLE_RATE_HZ + 1,
            SpectrumBandCount::Bands32,
        )),
        Err(AnalyzerHistoryError::InvalidSampleRate { .. })
    ));
    assert!(
        build_log_frequency_bands(
            MIN_SUPPORTED_FREQ_HZ,
            f64::from(MIN_SAMPLE_RATE_HZ) * 0.5,
            MIN_SAMPLE_RATE_HZ,
            SpectrumBandCount::Bands32,
        )
        .is_ok()
    );
    assert!(
        build_log_frequency_bands(
            MIN_SUPPORTED_FREQ_HZ,
            f64::from(MAX_SAMPLE_RATE_HZ) * 0.5,
            MAX_SAMPLE_RATE_HZ,
            SpectrumBandCount::Bands128,
        )
        .is_ok()
    );

    for &(min_hz, max_hz) in &[
        (0.5, 1_000.0),
        (1_000.0, 1_000.0),
        (2_000.0, 1_000.0),
        (20.0, 24_001.0),
        (f64::NAN, 1_000.0),
        (20.0, f64::INFINITY),
        (f64::NEG_INFINITY, 1_000.0),
    ] {
        assert!(matches!(
            build_log_frequency_bands(min_hz, max_hz, 48_000, SpectrumBandCount::Bands32),
            Err(AnalyzerHistoryError::InvalidFrequencyRange { .. })
        ));
    }

    let valid_loudness = LoudnessSnapshot {
        momentary_lufs: MIN_LUFS,
        short_term_lufs: MAX_LUFS,
        integrated_lufs: -14.0,
        true_peak_dbtp: MAX_TRUE_PEAK_DBTP,
        loudness_range_lu: MAX_LOUDNESS_RANGE_LU,
    };
    assert!(valid_loudness.validate().is_ok());

    let mut bad_loudness = valid_loudness;
    bad_loudness.momentary_lufs = f64::NAN;
    assert_eq!(
        bad_loudness.validate(),
        Err(AnalyzerHistoryError::NonFiniteValue {
            field: "momentary_lufs",
        })
    );

    bad_loudness = valid_loudness;
    bad_loudness.short_term_lufs = f64::INFINITY;
    assert_eq!(
        bad_loudness.validate(),
        Err(AnalyzerHistoryError::NonFiniteValue {
            field: "short_term_lufs",
        })
    );

    bad_loudness = valid_loudness;
    bad_loudness.integrated_lufs = MIN_LUFS - 1.0;
    assert!(matches!(
        bad_loudness.validate(),
        Err(AnalyzerHistoryError::ValueOutOfRange {
            field: "integrated_lufs",
            ..
        })
    ));

    bad_loudness = valid_loudness;
    bad_loudness.true_peak_dbtp = MIN_TRUE_PEAK_DBTP - 1.0;
    assert!(matches!(
        bad_loudness.validate(),
        Err(AnalyzerHistoryError::ValueOutOfRange {
            field: "true_peak_dbtp",
            ..
        })
    ));

    bad_loudness = valid_loudness;
    bad_loudness.loudness_range_lu = -0.1;
    assert!(matches!(
        bad_loudness.validate(),
        Err(AnalyzerHistoryError::ValueOutOfRange {
            field: "loudness_range_lu",
            ..
        })
    ));

    let mut frame = build_frame(
        1,
        0,
        48_000,
        SpectrumBandCount::Bands32,
        MIN_BAND_DB,
        -20.0,
        -18.0,
        -3.0,
    );
    frame.band_db[31] = MAX_BAND_DB;
    assert!(frame.validate().is_ok());
    assert_eq!(frame.peak_band(), Some((31, MAX_BAND_DB)));
    assert!(frame.mean_band_power_db().is_some());

    frame.band_db[0] = f32::NAN;
    assert_eq!(
        frame.validate(),
        Err(AnalyzerHistoryError::NonFiniteValue { field: "band_db" })
    );
    frame.band_db[0] = MIN_BAND_DB - 1.0;
    assert!(matches!(
        frame.validate(),
        Err(AnalyzerHistoryError::ValueOutOfRange {
            field: "band_db",
            ..
        })
    ));
    frame.band_db.pop();
    assert_eq!(
        frame.validate(),
        Err(AnalyzerHistoryError::BandLengthMismatch {
            expected: 32,
            actual: 31,
        })
    );

    let zeros = vec![0.0_f32; 257];
    let floored = aggregate_linear_spectrum_to_log_bands(
        &zeros,
        512,
        48_000,
        20.0,
        20_000.0,
        SpectrumBandCount::Bands32,
        -120.0,
    );
    assert_eq!(floored, Ok(vec![-120.0_f32; 32]));

    let huge = vec![1.0e10_f32; 257];
    let clamped = aggregate_linear_spectrum_to_log_bands(
        &huge,
        512,
        48_000,
        20.0,
        20_000.0,
        SpectrumBandCount::Bands32,
        -120.0,
    );
    assert_eq!(clamped, Ok(vec![MAX_BAND_DB; 32]));

    let mut with_nan = zeros.clone();
    with_nan[10] = f32::NAN;
    assert_eq!(
        aggregate_linear_spectrum_to_log_bands(
            &with_nan,
            512,
            48_000,
            20.0,
            20_000.0,
            SpectrumBandCount::Bands32,
            -120.0,
        ),
        Err(AnalyzerHistoryError::NonFiniteValue {
            field: "magnitudes",
        })
    );

    let mut with_neg = zeros.clone();
    with_neg[5] = -0.1;
    assert!(matches!(
        aggregate_linear_spectrum_to_log_bands(
            &with_neg,
            512,
            48_000,
            20.0,
            20_000.0,
            SpectrumBandCount::Bands32,
            -120.0,
        ),
        Err(AnalyzerHistoryError::ValueOutOfRange {
            field: "magnitudes",
            ..
        })
    ));

    assert_eq!(
        aggregate_linear_spectrum_to_log_bands(
            &zeros,
            500,
            48_000,
            20.0,
            20_000.0,
            SpectrumBandCount::Bands32,
            -120.0,
        ),
        Err(AnalyzerHistoryError::InvalidFftSize { fft_size: 500 })
    );
    assert_eq!(
        aggregate_linear_spectrum_to_log_bands(
            &zeros[..10],
            512,
            48_000,
            20.0,
            20_000.0,
            SpectrumBandCount::Bands32,
            -120.0,
        ),
        Err(AnalyzerHistoryError::SpectrumLengthMismatch {
            expected: 257,
            actual: 10,
        })
    );

    assert_eq!(sample_to_ms(48_000, 0), 0.0);
    assert_eq!(sample_to_ms(48_000, 48_000), 1_000.0);
    assert_eq!(
        ms_to_sample(-1.0, 48_000, "target_ms"),
        Err(AnalyzerHistoryError::InvalidTimeValue { field: "target_ms" })
    );
    assert_eq!(
        ms_to_sample(f64::NAN, 48_000, "target_ms"),
        Err(AnalyzerHistoryError::InvalidTimeValue { field: "target_ms" })
    );
    assert_eq!(
        ms_to_sample(f64::INFINITY, 48_000, "max_skew_ms"),
        Err(AnalyzerHistoryError::InvalidTimeValue {
            field: "max_skew_ms",
        })
    );
}

#[test]
fn capacity_truncation_order_and_alignment_edge_cases() {
    let mut single = build_ring(build_config(1, 48_000, SpectrumBandCount::Bands32));
    assert_eq!(
        single.align_frame_at_sample(0, 100, TimestampAlignmentMode::Nearest),
        Err(AnalyzerHistoryError::EmptyHistory)
    );
    assert_eq!(single.summary(), Err(AnalyzerHistoryError::EmptyHistory));

    let first_evicted = single.push_frame(build_frame(
        1,
        100,
        48_000,
        SpectrumBandCount::Bands32,
        -50.0,
        -20.0,
        -18.0,
        -3.0,
    ));
    assert_eq!(first_evicted, Ok(None));

    let second_evicted = single.push_frame(build_frame(
        2,
        200,
        48_000,
        SpectrumBandCount::Bands32,
        -40.0,
        -14.0,
        -16.0,
        -1.0,
    ));
    assert!(matches!(second_evicted, Ok(Some(f)) if f.sequence == 1));
    assert_eq!(single.len(), 1);
    assert!(single.is_full());
    assert_eq!(single.total_pushed(), 2);
    assert_eq!(single.dropped_frames(), 1);
    assert_eq!(single.oldest().map(|f| f.sequence), Some(2));
    assert_eq!(single.latest().map(|f| f.sequence), Some(2));
    assert!(single.get_chronological(1).is_none());

    let mut ring = build_ring(build_config(5, 48_000, SpectrumBandCount::Bands64));
    for seq in 1..=25_u64 {
        let res = ring.push_frame(build_frame(
            seq,
            seq * 480,
            48_000,
            SpectrumBandCount::Bands64,
            -70.0 + seq as f32,
            -30.0 + seq as f64,
            -18.0,
            -10.0 + seq as f64 * 0.25,
        ));
        if seq <= 5 {
            assert_eq!(res, Ok(None));
        } else {
            assert!(matches!(res, Ok(Some(evicted)) if evicted.sequence == seq - 5));
        }
    }

    assert_eq!(
        ring.config(),
        build_config(5, 48_000, SpectrumBandCount::Bands64)
    );
    assert_eq!(ring.capacity(), 5);
    assert_eq!(ring.log_frequency_bands().map(|b| b.len()), Ok(64));
    assert_eq!(ring.len(), 5);
    assert_eq!(ring.total_pushed(), 25);
    assert_eq!(ring.dropped_frames(), 20);
    let seqs: Vec<u64> = ring.iter_chronological().map(|f| f.sequence).collect();
    assert_eq!(seqs, vec![21, 22, 23, 24, 25]);

    let summary = match ring.summary() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "窗口统计失败：{err}");
            return;
        }
    };
    assert_eq!(summary.frame_count, 5);
    assert_eq!(summary.first_sample, 21 * 480);
    assert_eq!(summary.last_sample, 25 * 480);
    assert!((summary.duration_ms - 40.0).abs() < 1e-6);

    let tie = ring.align_frame_at_sample(21 * 480 + 240, 240, TimestampAlignmentMode::Nearest);
    assert!(
        matches!(tie, Ok(aligned) if aligned.lower_sequence == 21 && aligned.skew_samples == 240)
    );

    let before = ring.align_frame_at_sample(21 * 480 - 100, 120, TimestampAlignmentMode::Floor);
    assert!(
        matches!(before, Ok(aligned) if aligned.actual_sample == 21 * 480 && aligned.skew_samples == 100)
    );

    let after = ring.align_frame_at_sample(25 * 480 + 100, 120, TimestampAlignmentMode::Floor);
    assert!(
        matches!(after, Ok(aligned) if aligned.actual_sample == 25 * 480 && aligned.skew_samples == 100)
    );

    let wrong_rate = build_frame(
        26,
        26 * 480,
        44_100,
        SpectrumBandCount::Bands64,
        -40.0,
        -14.0,
        -14.0,
        -1.0,
    );
    assert_eq!(
        ring.push_frame(wrong_rate),
        Err(AnalyzerHistoryError::SampleRateMismatch {
            expected: 48_000,
            actual: 44_100,
        })
    );
    assert_eq!(
        ring.slice_by_sample_range(22 * 480, 24 * 480)
            .map(|v| v.len()),
        Ok(3)
    );
    assert_eq!(ring.slice_by_sample_range(100, 200).map(|v| v.len()), Ok(0));
}

#[test]
fn all_error_variants_use_simplified_chinese_messages() {
    let errors = vec![
        AnalyzerHistoryError::UnsupportedBandCount { count: 16 },
        AnalyzerHistoryError::InvalidCapacity {
            capacity: 0,
            max: MAX_RING_CAPACITY,
        },
        AnalyzerHistoryError::InvalidSampleRate {
            sample_rate_hz: 1_000,
            min: MIN_SAMPLE_RATE_HZ,
            max: MAX_SAMPLE_RATE_HZ,
        },
        AnalyzerHistoryError::InvalidFrequencyRange {
            min_hz: "20".to_owned(),
            max_hz: "30000".to_owned(),
            nyquist_hz: "24000".to_owned(),
        },
        AnalyzerHistoryError::InvalidFftSize { fft_size: 300 },
        AnalyzerHistoryError::SpectrumLengthMismatch {
            expected: 257,
            actual: 128,
        },
        AnalyzerHistoryError::BandLengthMismatch {
            expected: 64,
            actual: 32,
        },
        AnalyzerHistoryError::NonFiniteValue { field: "band_db" },
        AnalyzerHistoryError::ValueOutOfRange {
            field: "band_db",
            value: "99".to_owned(),
            min: "-160".to_owned(),
            max: "36".to_owned(),
        },
        AnalyzerHistoryError::SampleRateMismatch {
            expected: 48_000,
            actual: 44_100,
        },
        AnalyzerHistoryError::BandCountMismatch {
            expected: 64,
            actual: 32,
        },
        AnalyzerHistoryError::NonMonotonicTimestamp {
            previous: 1_000,
            current: 500,
        },
        AnalyzerHistoryError::NonIncreasingSequence {
            previous: 10,
            current: 10,
        },
        AnalyzerHistoryError::EmptyHistory,
        AnalyzerHistoryError::AlignmentSkewExceeded {
            target_sample: 5_000,
            max_skew_samples: 100,
            actual_skew_samples: 2_000,
        },
        AnalyzerHistoryError::InvalidSampleRange {
            start_sample: 500,
            end_sample: 100,
        },
        AnalyzerHistoryError::InvalidTimeValue { field: "target_ms" },
        AnalyzerHistoryError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 2,
        },
        AnalyzerHistoryError::InconsistentSnapshotCounters {
            frame_count: 3,
            capacity: 2,
            total_pushed: 5,
            dropped_frames: 1,
        },
        AnalyzerHistoryError::FnvDigestMismatch {
            expected: "aaa".to_owned(),
            actual: "bbb".to_owned(),
        },
        AnalyzerHistoryError::Sha256DigestMismatch {
            expected: "ccc".to_owned(),
            actual: "ddd".to_owned(),
        },
        AnalyzerHistoryError::JsonSerializeFailed {
            detail: "序列化异常".to_owned(),
        },
        AnalyzerHistoryError::JsonDeserializeFailed {
            detail: "反序列化异常".to_owned(),
        },
    ];

    assert_eq!(errors.len(), 23);
    for err in &errors {
        assert_simplified_chinese_error(err);
    }
}
