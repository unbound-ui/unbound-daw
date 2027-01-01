use super::*;

fn sample_aes3_status() -> Aes3ProfessionalStatus {
    Aes3ProfessionalStatus {
        payload_kind: AudioPayloadKind::LinearPcm,
        emphasis: EmphasisMode::None,
        sample_rate_locked: true,
        sample_rate: NominalSampleRate::Hz96000,
        pull_down_1001: false,
        channel_mode: ProfessionalChannelMode::Stereophonic,
        user_bits: UserBitsManagement::Aes18Packet,
        aux_usage: AuxBitsUsage::Max24BitAudio,
        word_length: SampleWordLength::Bits24,
        alignment_level: AlignmentLevel::Minus20Dbfs,
        multichannel_mode: 0,
        reference_grade: DigitalAudioReferenceGrade::Grade1,
        origin_id: *b"DAW1",
        destination_id: *b"DAC1",
        local_sample_address: 0x0012_3456,
        time_of_day_sample_address: 0x0400_1200,
        reliability: ChannelStatusReliability::default(),
    }
}

fn sample_spdif_status() -> SpdifConsumerStatus {
    SpdifConsumerStatus {
        payload_kind: AudioPayloadKind::LinearPcm,
        copyright_not_asserted: false,
        emphasis: EmphasisMode::None,
        category: SpdifCategoryCode::CompactDisc,
        generation_original: true,
        source_number: 1,
        channel_number: 2,
        sample_rate: NominalSampleRate::Hz48000,
        clock_accuracy: ConsumerClockAccuracy::LevelI,
        word_length: SampleWordLength::Bits24,
        original_sample_rate: NominalSampleRate::Hz48000,
    }
}

#[test]
fn aes3_professional_roundtrip_and_crc_tamper_detection() -> Result<(), String> {
    let status = sample_aes3_status();
    let encoded = status.encode().map_err(|e| e.to_string())?;
    assert_eq!(encoded.len(), 24);
    assert_eq!(encoded[0] & 0x01, 1);

    let decoded = ChannelStatusBlock::decode(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded.mode(), ChannelStatusMode::Professional);
    assert_eq!(decoded, ChannelStatusBlock::Professional(status.clone()));

    let mut tampered = encoded;
    tampered[14] ^= 0x01;
    let err = match Aes3ProfessionalStatus::decode(&tampered) {
        Ok(_) => return Err(String::from("篡改后的块不应通过校验")),
        Err(err) => err,
    };
    assert!(matches!(err, AudioClockSpecError::CrcMismatch { .. }));
    assert!(err.to_string().contains("校验失败"));

    let mut crc_flipped = encoded;
    crc_flipped[23] ^= 0x80;
    let crc_err = match verify_aes3_crc8(&crc_flipped) {
        Ok(_) => return Err(String::from("校验字节篡改应失败")),
        Err(err) => err,
    };
    assert!(matches!(crc_err, AudioClockSpecError::CrcMismatch { .. }));
    Ok(())
}

#[test]
fn aes3_all_nominal_sample_rates_and_word_lengths() -> Result<(), String> {
    let rates = [
        NominalSampleRate::Hz32000,
        NominalSampleRate::Hz44100,
        NominalSampleRate::Hz48000,
        NominalSampleRate::Hz88200,
        NominalSampleRate::Hz96000,
        NominalSampleRate::Hz176400,
        NominalSampleRate::Hz192000,
    ];
    for rate in rates {
        let hz = match rate.as_hz() {
            Some(v) => v,
            None => return Err(String::from("采样率必须具备赫兹数值")),
        };
        assert_eq!(
            NominalSampleRate::from_hz(hz).map_err(|e| e.to_string())?,
            rate
        );

        let mut status = sample_aes3_status();
        status.sample_rate = rate;
        let raw = status.encode().map_err(|e| e.to_string())?;
        let decoded = Aes3ProfessionalStatus::decode(&raw).map_err(|e| e.to_string())?;
        assert_eq!(decoded.sample_rate, rate);
    }

    let combos = [
        (AuxBitsUsage::Max20BitAudio, SampleWordLength::Bits16),
        (AuxBitsUsage::Max20BitAudio, SampleWordLength::Bits20),
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits20),
        (AuxBitsUsage::Max24BitAudio, SampleWordLength::Bits24),
        (AuxBitsUsage::AuxCoordinated, SampleWordLength::Bits18),
    ];
    for (aux_usage, word_length) in combos {
        let mut status = sample_aes3_status();
        status.aux_usage = aux_usage;
        status.word_length = word_length;
        let raw = status.encode().map_err(|e| e.to_string())?;
        let decoded = Aes3ProfessionalStatus::decode(&raw).map_err(|e| e.to_string())?;
        assert_eq!(decoded.aux_usage, aux_usage);
        assert_eq!(decoded.word_length, word_length);
    }

    let mut invalid = sample_aes3_status();
    invalid.aux_usage = AuxBitsUsage::Max20BitAudio;
    invalid.word_length = SampleWordLength::Bits24;
    let err = match invalid.encode() {
        Ok(_) => return Err(String::from("20 位模式不应允许编码 24 位字长")),
        Err(err) => err,
    };
    assert!(matches!(
        err,
        AudioClockSpecError::InvalidWordLengthEncoding { .. }
    ));
    assert!(err.to_string().contains("字长编码非法"));

    assert_eq!(
        SampleWordLength::from_bits(16).map_err(|e| e.to_string())?,
        SampleWordLength::Bits16
    );
    let bit_err = match SampleWordLength::from_bits(32) {
        Ok(_) => return Err(String::from("32 位字长应越界")),
        Err(err) => err,
    };
    assert!(matches!(
        bit_err,
        AudioClockSpecError::InvalidWordLengthBits { bits: 32 }
    ));
    Ok(())
}

#[test]
fn aes3_reliability_flags_and_ascii_validation() -> Result<(), String> {
    let mut status = sample_aes3_status();
    status.reliability = ChannelStatusReliability {
        bytes_0_to_5_unreliable: false,
        bytes_6_to_13_unreliable: true,
        bytes_14_to_17_unreliable: false,
        bytes_18_to_21_unreliable: true,
    };
    assert!(!status.reliability.is_all_reliable());
    let raw = status.encode().map_err(|e| e.to_string())?;
    let decoded = Aes3ProfessionalStatus::decode(&raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded.reliability, status.reliability);

    let mut bad_ascii = sample_aes3_status();
    bad_ascii.origin_id = [0x44, 0xFF, 0x57, 0x31];
    let err = match bad_ascii.encode() {
        Ok(_) => return Err(String::from("非法字符编码应报错")),
        Err(err) => err,
    };
    assert!(matches!(err, AudioClockSpecError::InvalidAsciiTag { .. }));
    assert!(err.to_string().contains("非法字符"));
    Ok(())
}

#[test]
fn spdif_consumer_scms_category_and_clock_accuracy() -> Result<(), String> {
    let original_cd = sample_spdif_status();
    assert_eq!(original_cd.scms_policy(), ScmsCopyPolicy::CopyOnceOriginal);
    assert_eq!(original_cd.clock_accuracy.max_tolerance_ppm(), Some(50.0));

    let raw = original_cd.encode().map_err(|e| e.to_string())?;
    let decoded = ChannelStatusBlock::decode(&raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded.mode(), ChannelStatusMode::Consumer);
    assert_eq!(decoded, ChannelStatusBlock::Consumer(original_cd.clone()));

    let first_copy = match original_cd.next_copy_generation() {
        Some(next) => next,
        None => return Err(String::from("允许单次复制的原始流应生成副本状态")),
    };
    assert_eq!(first_copy.scms_policy(), ScmsCopyPolicy::NoFurtherCopying);
    assert!(first_copy.next_copy_generation().is_none());

    let mut unlimited = original_cd.clone();
    unlimited.copyright_not_asserted = true;
    unlimited.category = SpdifCategoryCode::DigitalMixer;
    unlimited.clock_accuracy = ConsumerClockAccuracy::LevelII;
    assert_eq!(
        unlimited.scms_policy(),
        ScmsCopyPolicy::CopyPermittedUnlimited
    );
    assert_eq!(unlimited.clock_accuracy.max_tolerance_ppm(), Some(1000.0));
    assert!(unlimited.next_copy_generation().is_some());

    let mut varispeed = unlimited.clone();
    varispeed.category = SpdifCategoryCode::AnalogToDigitalConverter;
    varispeed.clock_accuracy = ConsumerClockAccuracy::LevelIII;
    assert_eq!(varispeed.clock_accuracy.max_tolerance_ppm(), None);
    let raw_vs = varispeed.encode().map_err(|e| e.to_string())?;
    let dec_vs = SpdifConsumerStatus::decode(&raw_vs).map_err(|e| e.to_string())?;
    assert_eq!(dec_vs.category, SpdifCategoryCode::AnalogToDigitalConverter);
    assert_eq!(dec_vs.clock_accuracy, ConsumerClockAccuracy::LevelIII);

    let len_err = match ChannelStatusBlock::decode(&[0u8; 16]) {
        Ok(_) => return Err(String::from("错误长度应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        len_err,
        AudioClockSpecError::InvalidBlockLength { actual: 16 }
    ));
    Ok(())
}

#[test]
fn subframe_pack_unpack_even_parity_and_block_extraction() -> Result<(), String> {
    let samples = [0i32, 1, -1, 8_388_607, -8_388_608, 123_456, -654_321];
    for &sample in &samples {
        let word = Subframe::pack(SubframePreamble::LeftChannelM, sample, false, true, true)
            .map_err(|e| e.to_string())?;
        assert!(verify_subframe_even_parity(word));
        let parsed = Subframe::unpack(word).map_err(|e| e.to_string())?;
        assert_eq!(parsed.preamble, SubframePreamble::LeftChannelM);
        assert_eq!(parsed.pcm_sample_24bit, sample);
        assert!(!parsed.validity);
        assert!(parsed.user_bit);
        assert!(parsed.channel_status_bit);

        let corrupted = word ^ (1 << 10);
        assert!(!verify_subframe_even_parity(corrupted));
        let err = match Subframe::unpack(corrupted) {
            Ok(_) => return Err(String::from("单比特翻转应触发偶校验失败")),
            Err(err) => err,
        };
        assert!(matches!(
            err,
            AudioClockSpecError::SubframeParityError { .. }
        ));
        assert!(err.to_string().contains("偶校验失败"));
    }

    let overflow_err = match Subframe::pack(
        SubframePreamble::RightChannelW,
        8_388_608,
        false,
        false,
        false,
    ) {
        Ok(_) => return Err(String::from("超出 24 位范围应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        overflow_err,
        AudioClockSpecError::SubframeSampleOutOfRange { .. }
    ));

    let pro = sample_aes3_status();
    let want_block = pro.encode().map_err(|e| e.to_string())?;
    let mut subframes = [0u32; 192];
    for (idx, slot) in subframes.iter_mut().enumerate() {
        let c_bit = ((want_block[idx / 8] >> (idx % 8)) & 0x01) != 0;
        let preamble = if idx == 0 {
            SubframePreamble::BlockStartB
        } else if idx % 2 == 0 {
            SubframePreamble::LeftChannelM
        } else {
            SubframePreamble::RightChannelW
        };
        *slot = Subframe::pack(preamble, idx as i32 - 96, false, false, c_bit)
            .map_err(|e| e.to_string())?;
    }
    let extracted = extract_channel_status_from_subframes(&subframes).map_err(|e| e.to_string())?;
    assert_eq!(extracted, want_block);
    Ok(())
}

#[test]
fn clock_topology_multipliers_and_cycle_detection() -> Result<(), String> {
    let mut topology = ClockTopology::new();
    topology
        .add_node(ClockNode {
            id: String::from("master-wc"),
            source_kind: ClockSourceKind::InternalOscillator,
            sample_rate_hz: 48_000,
            role: ClockRole::Master,
        })
        .map_err(|e| e.to_string())?;
    topology
        .add_node(ClockNode {
            id: String::from("interface-96k"),
            source_kind: ClockSourceKind::WordClockBnc75Ohm,
            sample_rate_hz: 96_000,
            role: ClockRole::Slave {
                upstream_id: String::from("master-wc"),
            },
        })
        .map_err(|e| e.to_string())?;
    topology
        .add_node(ClockNode {
            id: String::from("converter-192k"),
            source_kind: ClockSourceKind::WordClockBnc75Ohm,
            sample_rate_hz: 192_000,
            role: ClockRole::Slave {
                upstream_id: String::from("master-wc"),
            },
        })
        .map_err(|e| e.to_string())?;
    topology
        .add_node(ClockNode {
            id: String::from("aes-monitor"),
            source_kind: ClockSourceKind::Aes3Input,
            sample_rate_hz: 96_000,
            role: ClockRole::Slave {
                upstream_id: String::from("interface-96k"),
            },
        })
        .map_err(|e| e.to_string())?;

    assert_eq!(topology.node_count(), 4);
    let audit = topology.validate().map_err(|e| e.to_string())?;
    assert_eq!(audit.master_id, "master-wc");
    assert_eq!(audit.max_depth, 2);
    assert_eq!(
        audit.node_multipliers.get("interface-96k"),
        Some(&ClockMultiplier::X2)
    );
    assert_eq!(
        audit.node_multipliers.get("converter-192k"),
        Some(&ClockMultiplier::X4)
    );
    assert_eq!(
        audit.node_multipliers.get("aes-monitor"),
        Some(&ClockMultiplier::X1)
    );
    assert_eq!(ClockMultiplier::X4.factor(), 4);

    let mut cyclic = ClockTopology::new();
    cyclic
        .add_node(ClockNode {
            id: String::from("node-a"),
            source_kind: ClockSourceKind::WordClockBnc75Ohm,
            sample_rate_hz: 48_000,
            role: ClockRole::Slave {
                upstream_id: String::from("node-b"),
            },
        })
        .map_err(|e| e.to_string())?;
    cyclic
        .add_node(ClockNode {
            id: String::from("node-b"),
            source_kind: ClockSourceKind::WordClockBnc75Ohm,
            sample_rate_hz: 48_000,
            role: ClockRole::Slave {
                upstream_id: String::from("node-a"),
            },
        })
        .map_err(|e| e.to_string())?;
    let loop_err = match cyclic.validate() {
        Ok(_) => return Err(String::from("时钟环路必须被拒绝")),
        Err(err) => err,
    };
    assert!(matches!(
        loop_err,
        AudioClockSpecError::ClockLoopDetected { .. }
    ));
    assert!(loop_err.to_string().contains("时钟同步环路"));

    let bad_mult =
        match validate_clock_multiplier(48_000, 44_100, ClockSourceKind::WordClockBnc75Ohm) {
            Ok(_) => return Err(String::from("跨时钟族不应兼容")),
            Err(err) => err,
        };
    assert!(matches!(
        bad_mult,
        AudioClockSpecError::IncompatibleClockMultiplier { .. }
    ));

    let bad_aes_mult = match validate_clock_multiplier(48_000, 96_000, ClockSourceKind::Aes3Input) {
        Ok(_) => return Err(String::from("单线专业接口不支持 2 倍速锁定")),
        Err(err) => err,
    };
    assert!(matches!(
        bad_aes_mult,
        AudioClockSpecError::IncompatibleClockMultiplier { .. }
    ));
    Ok(())
}

#[test]
fn pll_lock_holdover_unlock_and_slip_health_audit() -> Result<(), String> {
    let config = PllConfig {
        nominal_rate_hz: 48_000,
        lock_ppm_threshold: 50.0,
        unlock_ppm_threshold: 100.0,
        max_jitter_ns: 2.5,
        acquire_frames_required: 2,
        holdover_max_frames: 2,
        slip_phase_threshold_samples: 0.5,
    };

    let mut monitor = ClockPllMonitor::new(config).map_err(|e| e.to_string())?;
    assert_eq!(monitor.state(), PllState::Unlocked);

    let t1 = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.48,
            jitter_ns: 0.8,
            phase_error_samples: 0.05,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(t1.current_state, PllState::Acquiring);
    assert!((t1.ppm_offset - 10.0).abs() < 1e-6);
    assert!(!t1.slip_detected);

    let t2 = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.24,
            jitter_ns: 0.9,
            phase_error_samples: 0.04,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(t2.current_state, PllState::Locked);
    assert_eq!(monitor.audit_health().grade, ClockHealthGrade::Healthy);

    let t3 = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_009.6,
            jitter_ns: 1.1,
            phase_error_samples: 0.75,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(t3.current_state, PllState::Holdover);
    assert!(t3.slip_detected);
    assert_eq!(monitor.slip_count(), 1);
    assert_eq!(monitor.audit_health().grade, ClockHealthGrade::Degraded);

    let t4 = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.0,
            jitter_ns: 0.5,
            phase_error_samples: 0.02,
            signal_present: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(t4.current_state, PllState::Holdover);

    let t5 = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.0,
            jitter_ns: 0.5,
            phase_error_samples: 0.02,
            signal_present: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(t5.current_state, PllState::Unlocked);

    let audit = monitor.audit_health();
    assert_eq!(audit.state, PllState::Unlocked);
    assert_eq!(audit.grade, ClockHealthGrade::Critical);
    assert_eq!(audit.slip_count, 1);
    assert_eq!(audit.lock_transitions, 1);
    assert_eq!(audit.unlock_transitions, 1);
    assert_eq!(audit.observations, 5);
    assert!(audit.summary_zh.contains("失锁"));
    assert!(audit.summary_zh.contains("严重异常"));
    Ok(())
}

#[test]
fn aes3_emphasis_non_audio_channel_modes_and_pulldown() -> Result<(), String> {
    let modes = [
        ProfessionalChannelMode::NotIndicated,
        ProfessionalChannelMode::TwoChannel,
        ProfessionalChannelMode::SingleChannelMono,
        ProfessionalChannelMode::PrimarySecondary,
        ProfessionalChannelMode::Stereophonic,
        ProfessionalChannelMode::SingleChannelDoubleFreq,
    ];
    for channel_mode in modes {
        let mut status = sample_aes3_status();
        status.payload_kind = AudioPayloadKind::NonAudio;
        status.emphasis = EmphasisMode::CcittJ17;
        status.sample_rate_locked = false;
        status.pull_down_1001 = true;
        status.channel_mode = channel_mode;
        status.alignment_level = AlignmentLevel::Minus18Dbfs;
        status.reference_grade = DigitalAudioReferenceGrade::Grade2;
        let block = ChannelStatusBlock::Professional(status.clone());
        let raw = block.encode().map_err(|e| e.to_string())?;
        let decoded = ChannelStatusBlock::decode(&raw).map_err(|e| e.to_string())?;
        assert_eq!(decoded, block);
    }

    let mut spdif = sample_spdif_status();
    spdif.emphasis = EmphasisMode::MicroSeconds50_15;
    spdif.category = SpdifCategoryCode::DigitalAudioTape;
    let raw_spdif = ChannelStatusBlock::Consumer(spdif.clone())
        .encode()
        .map_err(|e| e.to_string())?;
    let dec_spdif = ChannelStatusBlock::decode(&raw_spdif).map_err(|e| e.to_string())?;
    assert_eq!(dec_spdif, ChannelStatusBlock::Consumer(spdif));
    Ok(())
}

#[test]
fn clock_topology_error_cases_and_multi_interface_kinds() -> Result<(), String> {
    let mut topo = ClockTopology::new();
    topo.add_node(ClockNode {
        id: String::from("ptp-grandmaster"),
        source_kind: ClockSourceKind::PtpV2,
        sample_rate_hz: 48_000,
        role: ClockRole::Master,
    })
    .map_err(|e| e.to_string())?;
    topo.add_node(ClockNode {
        id: String::from("adat-stagebox"),
        source_kind: ClockSourceKind::AdatOptical,
        sample_rate_hz: 96_000,
        role: ClockRole::Slave {
            upstream_id: String::from("ptp-grandmaster"),
        },
    })
    .map_err(|e| e.to_string())?;
    topo.add_node(ClockNode {
        id: String::from("spdif-recorder"),
        source_kind: ClockSourceKind::SpdifInput,
        sample_rate_hz: 48_000,
        role: ClockRole::Slave {
            upstream_id: String::from("ptp-grandmaster"),
        },
    })
    .map_err(|e| e.to_string())?;

    let audit = topo.validate().map_err(|e| e.to_string())?;
    assert_eq!(audit.master_id, "ptp-grandmaster");
    assert_eq!(
        audit.node_multipliers.get("adat-stagebox"),
        Some(&ClockMultiplier::X2)
    );
    assert_eq!(
        audit.node_multipliers.get("spdif-recorder"),
        Some(&ClockMultiplier::X1)
    );

    let dup_err = match topo.add_node(ClockNode {
        id: String::from("ptp-grandmaster"),
        source_kind: ClockSourceKind::InternalOscillator,
        sample_rate_hz: 48_000,
        role: ClockRole::Master,
    }) {
        Ok(_) => return Err(String::from("重复节点标识应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        dup_err,
        AudioClockSpecError::DuplicateClockNode { .. }
    ));

    let mut multi_master = ClockTopology::new();
    multi_master
        .add_node(ClockNode {
            id: String::from("m1"),
            source_kind: ClockSourceKind::InternalOscillator,
            sample_rate_hz: 48_000,
            role: ClockRole::Master,
        })
        .map_err(|e| e.to_string())?;
    multi_master
        .add_node(ClockNode {
            id: String::from("m2"),
            source_kind: ClockSourceKind::PtpV2,
            sample_rate_hz: 48_000,
            role: ClockRole::Master,
        })
        .map_err(|e| e.to_string())?;
    let mm_err = match multi_master.validate() {
        Ok(_) => return Err(String::from("多主时钟应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        mm_err,
        AudioClockSpecError::MultipleClockMasters { .. }
    ));

    let empty = ClockTopology::new();
    let miss_err = match empty.validate() {
        Ok(_) => return Err(String::from("空拓扑缺少主时钟应报错")),
        Err(err) => err,
    };
    assert!(matches!(miss_err, AudioClockSpecError::MissingClockMaster));

    let mut bad_subframes = [0u32; 192];
    for slot in &mut bad_subframes {
        *slot = Subframe::pack(SubframePreamble::LeftChannelM, 0, false, false, false)
            .map_err(|e| e.to_string())?;
    }
    let preamble_err = match extract_channel_status_from_subframes(&bad_subframes) {
        Ok(_) => return Err(String::from("首帧非块起始前导码应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        preamble_err,
        AudioClockSpecError::InvalidBlockStartPreamble { .. }
    ));
    Ok(())
}

#[test]
fn pll_holdover_recovery_and_invalid_config_errors() -> Result<(), String> {
    let bad_cfg = PllConfig {
        nominal_rate_hz: 48_000,
        lock_ppm_threshold: 80.0,
        unlock_ppm_threshold: 40.0,
        max_jitter_ns: 2.0,
        acquire_frames_required: 1,
        holdover_max_frames: 2,
        slip_phase_threshold_samples: 0.5,
    };
    let cfg_err = match ClockPllMonitor::new(bad_cfg) {
        Ok(_) => return Err(String::from("失锁门限小于锁定门限应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        cfg_err,
        AudioClockSpecError::InvalidPllThreshold { .. }
    ));
    assert!(cfg_err.to_string().contains("锁相环参数配置非法"));

    let good_cfg = PllConfig {
        nominal_rate_hz: 48_000,
        lock_ppm_threshold: 50.0,
        unlock_ppm_threshold: 100.0,
        max_jitter_ns: 2.0,
        acquire_frames_required: 1,
        holdover_max_frames: 3,
        slip_phase_threshold_samples: 0.5,
    };
    let mut monitor = ClockPllMonitor::new(good_cfg).map_err(|e| e.to_string())?;
    let locked = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.0,
            jitter_ns: 0.4,
            phase_error_samples: 0.01,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(locked.current_state, PllState::Locked);

    let hold = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.0,
            jitter_ns: 4.5,
            phase_error_samples: 0.02,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(hold.current_state, PllState::Holdover);

    let recovered = monitor
        .observe(PllMeasurement {
            measured_rate_hz: 48_000.1,
            jitter_ns: 0.6,
            phase_error_samples: 0.01,
            signal_present: true,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(recovered.previous_state, PllState::Holdover);
    assert_eq!(recovered.current_state, PllState::Locked);

    let nan_err = match monitor.observe(PllMeasurement {
        measured_rate_hz: f64::NAN,
        jitter_ns: 0.5,
        phase_error_samples: 0.0,
        signal_present: true,
    }) {
        Ok(_) => return Err(String::from("非有限采样率应报错")),
        Err(err) => err,
    };
    assert!(matches!(
        nan_err,
        AudioClockSpecError::NonFiniteMeasurement { .. }
    ));
    Ok(())
}
