use super::{
    AudioPayloadKind, ChannelModeKind, ChannelStatusError, ChannelStatusFormat,
    ChannelStatusWarning, ClockAccuracyLevel, ClockLockConfig, ClockLockState, ClockLockTracker,
    CopyRightsStatus, PreEmphasisKind, ReferenceSignalGrade, compute_aes3_crc8,
    diff_channel_status_blocks, encode_aes_ebu_professional, encode_spdif_consumer,
    parse_channel_status_block, parse_channel_status_slice,
};

#[test]
fn test_aes_ebu_professional_roundtrip_48k_24bit() {
    let encoded = encode_aes_ebu_professional(
        AudioPayloadKind::LinearPcm,
        PreEmphasisKind::None,
        true,
        Some(48_000),
        false,
        24,
        Some(24),
        ChannelModeKind::Stereophonic,
        ReferenceSignalGrade::Grade1,
        Some("DAW1"),
        Some("MONA"),
        12_345,
        987_654,
    );
    let parsed = match parse_channel_status_block(&encoded, true) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析 AES/EBU 专业帧失败：{err}");
            return;
        }
    };
    assert_eq!(parsed.format, ChannelStatusFormat::AesEbuProfessional);
    assert_eq!(parsed.payload_kind, AudioPayloadKind::LinearPcm);
    assert_eq!(parsed.pre_emphasis, PreEmphasisKind::None);
    assert!(parsed.lock_indicated);
    assert_eq!(parsed.sample_rate_hz, Some(48_000));
    assert!(!parsed.pull_down_scaling);
    assert_eq!(parsed.max_word_length_bits, 24);
    assert_eq!(parsed.word_length_bits, Some(24));
    assert_eq!(parsed.channel_mode, ChannelModeKind::Stereophonic);
    assert_eq!(parsed.reference_grade, ReferenceSignalGrade::Grade1);
    assert_eq!(parsed.origin_tag.as_deref(), Some("DAW1"));
    assert_eq!(parsed.destination_tag.as_deref(), Some("MONA"));
    assert_eq!(parsed.local_sample_address, Some(12_345));
    assert_eq!(parsed.time_of_day_address, Some(987_654));
    assert_eq!(parsed.crc_valid, Some(true));
    assert!(parsed.warnings().is_empty());

    let summary = parsed.summary_map();
    assert_eq!(
        summary.get("format").map(String::as_str),
        Some("aes_ebu_professional")
    );
    assert_eq!(
        summary.get("sample_rate_hz").map(String::as_str),
        Some("48000")
    );
    assert_eq!(summary.get("crc_status").map(String::as_str), Some("valid"));
    assert_eq!(summary.get("origin_tag").map(String::as_str), Some("DAW1"));
    assert_eq!(
        summary.get("destination_tag").map(String::as_str),
        Some("MONA")
    );
}

#[test]
fn test_aes_ebu_extended_sample_rate_and_pulldown() {
    let encoded = encode_aes_ebu_professional(
        AudioPayloadKind::LinearPcm,
        PreEmphasisKind::Emphasis50Us15Us,
        false,
        Some(96_000),
        true,
        24,
        Some(20),
        ChannelModeKind::TwoChannel,
        ReferenceSignalGrade::Grade2,
        None,
        None,
        0,
        0,
    );
    let parsed = match parse_channel_status_slice(&encoded, true) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析 96kHz 扩展采样率帧失败：{err}");
            return;
        }
    };
    assert_eq!(parsed.sample_rate_hz, Some(96_000));
    assert!(parsed.pull_down_scaling);
    assert_eq!(parsed.word_length_bits, Some(20));
    assert!(!parsed.lock_indicated);
    let warnings = parsed.warnings();
    assert!(warnings.contains(&ChannelStatusWarning::SourceClockUnlocked));
    assert!(warnings.contains(&ChannelStatusWarning::PreEmphasisActive));
    assert!(warnings.contains(&ChannelStatusWarning::PullDownScalingActive));
}

#[test]
fn test_aes_ebu_crc_mismatch_strict_and_lenient() {
    let mut encoded = encode_aes_ebu_professional(
        AudioPayloadKind::LinearPcm,
        PreEmphasisKind::NotIndicated,
        true,
        Some(44_100),
        false,
        20,
        Some(16),
        ChannelModeKind::SingleChannel,
        ReferenceSignalGrade::NotReference,
        Some("SRC"),
        Some("DST"),
        1,
        2,
    );
    let mut prefix = [0u8; 23];
    prefix.copy_from_slice(&encoded[0..23]);
    let expected_crc = compute_aes3_crc8(&prefix);
    assert_eq!(encoded[23], expected_crc);

    encoded[23] ^= 0x55;
    let strict_err = parse_channel_status_block(&encoded, true);
    assert_eq!(
        strict_err,
        Err(ChannelStatusError::InvalidCrc {
            expected: expected_crc,
            actual: expected_crc ^ 0x55,
        })
    );
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("CRC-8 校验失败"));
    }

    let lenient = match parse_channel_status_block(&encoded, false) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "宽松模式不应拒绝 CRC 错误：{err}");
            return;
        }
    };
    assert_eq!(lenient.crc_valid, Some(false));
    assert!(
        lenient
            .warnings()
            .contains(&ChannelStatusWarning::CrcMismatch)
    );
}

#[test]
fn test_spdif_consumer_roundtrip_and_warnings() {
    let encoded = encode_spdif_consumer(
        AudioPayloadKind::NonPcmData,
        CopyRightsStatus::CopyrightAsserted,
        PreEmphasisKind::Emphasis50Us15Us,
        0x01,
        3,
        1,
        Some(192_000),
        ClockAccuracyLevel::Level3VariablePitch,
        24,
        None,
        0x02,
    );
    let parsed = match parse_channel_status_block(&encoded, true) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析 S/PDIF 消费级帧失败：{err}");
            return;
        }
    };
    assert_eq!(parsed.format, ChannelStatusFormat::SpdifConsumer);
    assert_eq!(parsed.payload_kind, AudioPayloadKind::NonPcmData);
    assert_eq!(parsed.copy_rights, CopyRightsStatus::CopyrightAsserted);
    assert_eq!(parsed.pre_emphasis, PreEmphasisKind::Emphasis50Us15Us);
    assert_eq!(parsed.category_code, Some(0x01));
    assert_eq!(parsed.source_number, Some(3));
    assert_eq!(parsed.channel_number, Some(1));
    assert_eq!(parsed.sample_rate_hz, Some(192_000));
    assert_eq!(
        parsed.clock_accuracy,
        ClockAccuracyLevel::Level3VariablePitch
    );
    assert_eq!(parsed.max_word_length_bits, 24);
    assert_eq!(parsed.word_length_bits, None);
    assert_eq!(parsed.cgms_a_bits, Some(0x02));
    assert_eq!(parsed.crc_valid, None);

    let warnings = parsed.warnings();
    assert!(warnings.contains(&ChannelStatusWarning::NonPcmPayloadDetected));
    assert!(warnings.contains(&ChannelStatusWarning::PreEmphasisActive));
    assert!(warnings.contains(&ChannelStatusWarning::WordLengthNotIndicated));
    assert!(warnings.contains(&ChannelStatusWarning::VariablePitchClock));
    assert_eq!(
        ChannelStatusWarning::NonPcmPayloadDetected.as_str(),
        "non_pcm_payload_detected"
    );

    let summary = parsed.summary_map();
    assert_eq!(
        summary.get("format").map(String::as_str),
        Some("spdif_consumer")
    );
    assert_eq!(
        summary.get("category_code").map(String::as_str),
        Some("0x01")
    );
    assert_eq!(
        summary.get("crc_status").map(String::as_str),
        Some("not_applicable")
    );
}

#[test]
fn test_invalid_length_and_unsupported_consumer_mode() {
    let short = [0u8; 16];
    let len_err = parse_channel_status_slice(&short, true);
    assert_eq!(
        len_err,
        Err(ChannelStatusError::InvalidBlockLength { actual: 16 })
    );
    if let Err(err) = len_err {
        assert!(err.to_string().contains("长度无效"));
    }

    let mut bad_mode = [0u8; 24];
    bad_mode[0] = 0b0100_0000;
    let mode_err = parse_channel_status_block(&bad_mode, false);
    assert_eq!(
        mode_err,
        Err(ChannelStatusError::UnsupportedConsumerMode { mode: 1 })
    );
    if let Err(err) = mode_err {
        assert!(err.to_string().contains("不支持的 S/PDIF"));
    }
}

#[test]
fn test_diff_channel_status_blocks() {
    let first_raw = encode_aes_ebu_professional(
        AudioPayloadKind::LinearPcm,
        PreEmphasisKind::None,
        true,
        Some(48_000),
        false,
        24,
        Some(24),
        ChannelModeKind::Stereophonic,
        ReferenceSignalGrade::Grade1,
        Some("DAW1"),
        Some("DAC1"),
        0,
        0,
    );
    let second_raw = encode_aes_ebu_professional(
        AudioPayloadKind::NonPcmData,
        PreEmphasisKind::CcittJ17,
        false,
        Some(44_100),
        true,
        20,
        Some(16),
        ChannelModeKind::PrimarySecondary,
        ReferenceSignalGrade::NotReference,
        Some("DAW2"),
        Some("DAC1"),
        10,
        20,
    );
    let first = match parse_channel_status_block(&first_raw, true) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析首帧失败：{err}");
            return;
        }
    };
    let second = match parse_channel_status_block(&second_raw, true) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析次帧失败：{err}");
            return;
        }
    };
    let diff = diff_channel_status_blocks(&first, &second);
    assert!(diff.contains("payload_kind"));
    assert!(diff.contains("pre_emphasis"));
    assert!(diff.contains("lock_indicated"));
    assert!(diff.contains("sample_rate_hz"));
    assert!(diff.contains("pull_down_scaling"));
    assert!(diff.contains("word_length_bits"));
    assert!(diff.contains("max_word_length_bits"));
    assert!(diff.contains("channel_mode"));
    assert!(diff.contains("reference_grade"));
    assert!(diff.contains("origin_tag"));
    assert!(!diff.contains("destination_tag"));
}

#[test]
fn test_clock_lock_tracker_state_machine() {
    let config = ClockLockConfig {
        nominal_sample_rate_hz: 48_000.0,
        lock_tolerance_ppm: 50.0,
        max_drift_ppm: 500.0,
        slip_threshold_samples: 2,
        stable_frames_to_lock: 3,
        holdover_grace_frames: 2,
    };
    let mut tracker = match ClockLockTracker::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化时钟锁定跟踪器失败：{err}");
            return;
        }
    };
    assert_eq!(tracker.state(), ClockLockState::Unlocked);

    let s1 = match tracker.observe_frame(48_000.5, true, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测帧 1 失败：{err}");
            return;
        }
    };
    assert_eq!(s1.state, ClockLockState::Acquiring);
    assert_eq!(s1.consecutive_stable_frames, 1);

    let s2 = match tracker.observe_frame(48_001.0, true, true, 1) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测帧 2 失败：{err}");
            return;
        }
    };
    assert_eq!(s2.state, ClockLockState::Acquiring);

    let s3 = match tracker.observe_frame(47_999.5, true, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测帧 3 失败：{err}");
            return;
        }
    };
    assert_eq!(s3.state, ClockLockState::Locked);
    assert_eq!(s3.consecutive_stable_frames, 3);

    let h1 = match tracker.observe_frame(48_000.0, true, true, 5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测抖动帧 1 失败：{err}");
            return;
        }
    };
    assert_eq!(h1.state, ClockLockState::Holdover);
    assert_eq!(h1.holdover_frames_used, 1);
    assert_eq!(h1.total_slip_events, 1);
    assert_eq!(h1.last_slip_samples, 5);

    let recovered = match tracker.observe_frame(48_000.0, true, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测恢复帧失败：{err}");
            return;
        }
    };
    assert_eq!(recovered.state, ClockLockState::Locked);
    assert_eq!(recovered.holdover_frames_used, 0);

    let _ = tracker.observe_frame(48_000.0, false, true, 0);
    let _ = tracker.observe_frame(48_000.0, false, true, 0);
    let fault = match tracker.observe_frame(48_000.0, false, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测超时失锁帧失败：{err}");
            return;
        }
    };
    assert_eq!(fault.state, ClockLockState::Fault);

    let drift_fault = match tracker.observe_frame(48_100.0, true, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "观测大频偏帧失败：{err}");
            return;
        }
    };
    assert_eq!(drift_fault.state, ClockLockState::Fault);
    assert!(drift_fault.drift_ppm > 2000.0);

    tracker.reset();
    assert_eq!(tracker.state(), ClockLockState::Unlocked);
}

#[test]
fn test_clock_lock_validation_errors_in_chinese() {
    let bad_rate = ClockLockConfig {
        nominal_sample_rate_hz: 0.0,
        lock_tolerance_ppm: 50.0,
        max_drift_ppm: 500.0,
        slip_threshold_samples: 1,
        stable_frames_to_lock: 2,
        holdover_grace_frames: 1,
    };
    if let Err(err) = ClockLockTracker::new(bad_rate) {
        assert!(err.to_string().contains("标称采样率无效"));
    } else {
        assert!(false, "零采样率应返回错误");
    }

    let bad_tol = ClockLockConfig {
        nominal_sample_rate_hz: 48_000.0,
        lock_tolerance_ppm: -1.0,
        max_drift_ppm: 500.0,
        slip_threshold_samples: 1,
        stable_frames_to_lock: 2,
        holdover_grace_frames: 1,
    };
    if let Err(err) = ClockLockTracker::new(bad_tol) {
        assert!(err.to_string().contains("锁定容差无效"));
    } else {
        assert!(false, "负锁定容差应返回错误");
    }

    let valid_cfg = ClockLockConfig {
        nominal_sample_rate_hz: 48_000.0,
        lock_tolerance_ppm: 50.0,
        max_drift_ppm: 500.0,
        slip_threshold_samples: 1,
        stable_frames_to_lock: 2,
        holdover_grace_frames: 1,
    };
    let mut tracker = match ClockLockTracker::new(valid_cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "有效配置应成功创建：{err}");
            return;
        }
    };
    if let Err(err) = tracker.observe_frame(f64::NAN, true, true, 0) {
        assert!(err.to_string().contains("实测采样率无效"));
    } else {
        assert!(false, "NaN 实测采样率应返回错误");
    }
}
