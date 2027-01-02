use std::collections::BTreeMap;

use super::{
    AdatClockSupervisor, AdatLightpipeFrame, AdatSampleRate, AdatSmuxMapper, AdatSpecError,
    BaseClockFamily, ClockLockState, ClockSource, ClockSupervisorConfig, OpticalSignalTelemetry,
    SmpteTimecode, SmuxMode, SmuxPackingOrder, TimecodeFrameRate, UserBitsNibble,
    WordClockTelemetry, decode_midi_and_timecode_serial_user_bits,
    encode_midi_and_timecode_serial_user_bits,
};

#[test]
fn test_sample_rate_smux_modes_and_bit_clock() -> Result<(), String> {
    let r44 = AdatSampleRate::from_hz(44_100).map_err(|e| e.to_string())?;
    assert_eq!(r44.clock_family(), BaseClockFamily::Rate44100);
    assert_eq!(r44.smux_mode(), SmuxMode::SingleSpeed);
    assert_eq!(r44.logical_channels(), 8);
    assert_eq!(r44.samples_per_channel_per_frame(), 1);
    assert_eq!(r44.bit_clock_hz(), 11_289_600);

    let r96 = AdatSampleRate::from_hz(96_000).map_err(|e| e.to_string())?;
    assert_eq!(r96.clock_family(), BaseClockFamily::Rate48000);
    assert_eq!(r96.smux_mode(), SmuxMode::Smux2);
    assert_eq!(r96.logical_channels(), 4);
    assert_eq!(r96.samples_per_channel_per_frame(), 2);
    assert_eq!(r96.bit_clock_hz(), 12_288_000);

    let r192 = AdatSampleRate::from_hz(192_000).map_err(|e| e.to_string())?;
    assert_eq!(r192.clock_family(), BaseClockFamily::Rate48000);
    assert_eq!(r192.smux_mode(), SmuxMode::Smux4);
    assert_eq!(r192.logical_channels(), 2);
    assert_eq!(r192.samples_per_channel_per_frame(), 4);
    assert_eq!(r192.base_frame_rate_hz(), 48_000);

    let err = AdatSampleRate::from_hz(32_000);
    assert_eq!(err, Err(AdatSpecError::UnsupportedSampleRate(32_000)));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的 ADAT 采样率"));
    }
    Ok(())
}

#[test]
fn test_256bit_frame_encode_decode_and_nrzi_roundtrip() -> Result<(), String> {
    let user_bits = UserBitsNibble::with_even_parity(true, false, true);
    assert!(user_bits.has_valid_even_parity());
    let slots = [
        -8_388_608, -1, 0, 1, 0x12_3456, -0x23_4567, 0x55_AA33, 8_388_607,
    ];
    let frame = AdatLightpipeFrame::new(user_bits, slots).map_err(|e| e.to_string())?;
    let wire_256 = frame.encode_256bit().map_err(|e| e.to_string())?;
    assert_eq!(wire_256[0], 0x00);
    assert_eq!(wire_256[1] & 0xE0, 0x20);

    let (nrzi, end_level) = AdatLightpipeFrame::encode_nrzi(&wire_256, false);
    let (decoded_raw, decoded_end) = AdatLightpipeFrame::decode_nrzi(&nrzi, false);
    assert_eq!(decoded_raw, wire_256);
    assert_eq!(decoded_end, end_level);

    let decoded = AdatLightpipeFrame::decode_256bit(&decoded_raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded, frame);

    let mut bad_sync = wire_256;
    bad_sync[0] = 0x80;
    let sync_err = AdatLightpipeFrame::decode_256bit(&bad_sync);
    assert!(matches!(
        sync_err,
        Err(AdatSpecError::InvalidSyncPattern { .. })
    ));

    let mut bad_guard = wire_256;
    bad_guard[1] &= !0x01;
    let guard_err = AdatLightpipeFrame::decode_256bit(&bad_guard);
    assert_eq!(
        guard_err,
        Err(AdatSpecError::InvalidGuardBit { bit_index: 15 })
    );
    Ok(())
}

#[test]
fn test_smux1_smux2_smux4_packing_and_muting() -> Result<(), String> {
    let mut mapper_smux2 =
        AdatSmuxMapper::new(AdatSampleRate::Hz96000, SmuxPackingOrder::AdjacentSlotPair);
    let mut input2 = BTreeMap::new();
    input2.insert(0, vec![100, 101]);
    input2.insert(1, vec![-200, -201]);
    input2.insert(2, vec![300, 301]);
    input2.insert(3, vec![-400, -401]);

    let frame2 = mapper_smux2
        .pack_frame(&input2, UserBitsNibble::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(frame2.slots, [100, 101, -200, -201, 300, 301, -400, -401]);
    assert_eq!(mapper_smux2.unpack_frame(&frame2), input2);

    mapper_smux2
        .set_channel_muted(1, true)
        .map_err(|e| e.to_string())?;
    let muted_frame = mapper_smux2
        .pack_frame(&input2, UserBitsNibble::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(muted_frame.slots[2], 0);
    assert_eq!(muted_frame.slots[3], 0);

    let mapper_smux4 =
        AdatSmuxMapper::new(AdatSampleRate::Hz192000, SmuxPackingOrder::BankInterleaved);
    let mut input4 = BTreeMap::new();
    input4.insert(0, vec![10, 20, 30, 40]);
    input4.insert(1, vec![-10, -20, -30, -40]);
    let frame4 = mapper_smux4
        .pack_frame(&input4, UserBitsNibble::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(frame4.slots, [10, -10, 20, -20, 30, -30, 40, -40]);
    assert_eq!(mapper_smux4.unpack_frame(&frame4), input4);

    let bad_ch_err = mapper_smux4.pack_frame(&input2, UserBitsNibble::default());
    assert_eq!(
        bad_ch_err,
        Err(AdatSpecError::InvalidChannelCount {
            actual: 4,
            required: 2
        })
    );
    Ok(())
}

#[test]
fn test_user_bits_timecode_and_midi_serial_transport() -> Result<(), String> {
    let tc = SmpteTimecode::new(12, 34, 56, 23, TimecodeFrameRate::Fps2997Drop)
        .map_err(|e| e.to_string())?;
    let nibbles = tc
        .encode_quarter_frame_user_bits()
        .map_err(|e| e.to_string())?;
    let decoded_tc =
        SmpteTimecode::decode_quarter_frame_user_bits(&nibbles).map_err(|e| e.to_string())?;
    assert_eq!(decoded_tc, tc);

    let df_err = SmpteTimecode::new(1, 3, 0, 1, TimecodeFrameRate::Fps2997Drop);
    assert!(matches!(
        df_err,
        Err(AdatSpecError::DropFrameIllegalTimecode { .. })
    ));

    let df_tenth_ok = SmpteTimecode::new(1, 10, 0, 0, TimecodeFrameRate::Fps2997Drop);
    assert!(df_tenth_ok.is_ok());

    let midi_msg = [0x90u8, 0x3Cu8, 0x64u8];
    let tc_bits = vec![true, false, true, true, false, false, true, false];
    let stream = encode_midi_and_timecode_serial_user_bits(&midi_msg, &tc_bits, SmuxMode::Smux2)
        .map_err(|e| e.to_string())?;
    assert_eq!(stream.len(), 30);

    let decoded_stream =
        decode_midi_and_timecode_serial_user_bits(&stream, true).map_err(|e| e.to_string())?;
    assert_eq!(decoded_stream.midi_bytes, midi_msg);
    assert_eq!(decoded_stream.smux_flagged_frames, 30);
    assert_eq!(&decoded_stream.timecode_bits[..8], tc_bits.as_slice());

    let mut corrupted = stream;
    corrupted[5].aux_or_parity_bit = !corrupted[5].aux_or_parity_bit;
    let parity_err = decode_midi_and_timecode_serial_user_bits(&corrupted, true);
    assert_eq!(
        parity_err,
        Err(AdatSpecError::InvalidUserBitsParity { frame_index: 5 })
    );
    Ok(())
}

#[test]
fn test_toslink_unlock_word_clock_fallback_and_auto_relock() -> Result<(), String> {
    let config = ClockSupervisorConfig {
        nominal_sample_rate: AdatSampleRate::Hz96000,
        ppm_tolerance: 100.0,
        max_jitter_ns: 5.0,
        unlock_bad_frame_threshold: 2,
        relock_good_frame_threshold: 2,
        fallback_order: vec![
            ClockSource::ToslinkOpticalIn,
            ClockSource::ExternalWordClockBnc,
            ClockSource::InternalCrystal,
        ],
        mute_frames_on_switch: 64,
        auto_relock_primary: true,
    };
    let mut supervisor = AdatClockSupervisor::new(config).map_err(|e| e.to_string())?;

    let good_optical = OpticalSignalTelemetry {
        signal_present: true,
        sync_valid: true,
        guard_bit_errors: 0,
        measured_frame_rate_hz: 48_000.5,
        jitter_ns: 1.2,
    };
    let good_wc = WordClockTelemetry {
        bnc_present: true,
        termination_75_ohm_ok: true,
        measured_rate_hz: 96_000.0,
        jitter_ns: 0.8,
    };

    let s1 = supervisor
        .evaluate_frame(&good_optical, &good_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s1.active_source, ClockSource::ToslinkOpticalIn);
    assert_eq!(s1.lock_state, ClockLockState::LockedPrimary);
    assert!(s1.transition.is_none());

    let lost_optical = OpticalSignalTelemetry {
        signal_present: false,
        sync_valid: false,
        guard_bit_errors: 3,
        measured_frame_rate_hz: 0.0,
        jitter_ns: 0.0,
    };
    let s2 = supervisor
        .evaluate_frame(&lost_optical, &good_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s2.active_source, ClockSource::ToslinkOpticalIn);
    assert_eq!(s2.lock_state, ClockLockState::Holdover);
    assert!(s2.transition.is_none());

    let s3 = supervisor
        .evaluate_frame(&lost_optical, &good_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s3.active_source, ClockSource::ExternalWordClockBnc);
    assert_eq!(s3.lock_state, ClockLockState::FallbackWordClock);
    assert_eq!(s3.recommended_mute_frames, 64);
    assert!(s3.transition.is_some());

    let bad_wc = WordClockTelemetry {
        bnc_present: true,
        termination_75_ohm_ok: false,
        measured_rate_hz: 96_000.0,
        jitter_ns: 0.8,
    };
    let s4 = supervisor
        .evaluate_frame(&lost_optical, &bad_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s4.active_source, ClockSource::InternalCrystal);
    assert_eq!(s4.lock_state, ClockLockState::FallbackInternal);
    assert!(s4.transition.is_some());

    let s5 = supervisor
        .evaluate_frame(&good_optical, &good_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s5.active_source, ClockSource::InternalCrystal);
    assert!(s5.transition.is_none());

    let s6 = supervisor
        .evaluate_frame(&good_optical, &good_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(s6.active_source, ClockSource::ToslinkOpticalIn);
    assert_eq!(s6.lock_state, ClockLockState::LockedPrimary);
    assert_eq!(s6.recommended_mute_frames, 64);
    assert_eq!(supervisor.history().len(), 3);
    assert!(
        supervisor
            .observed_fault_codes()
            .contains("TOSLINK_无光信号")
    );
    assert!(
        supervisor
            .observed_fault_codes()
            .contains("WORDCLOCK_75欧终端异常")
    );
    Ok(())
}

#[test]
fn test_clock_supervisor_config_validation_chinese_errors() {
    let dup_cfg = ClockSupervisorConfig {
        nominal_sample_rate: AdatSampleRate::Hz48000,
        ppm_tolerance: 50.0,
        max_jitter_ns: 2.0,
        unlock_bad_frame_threshold: 2,
        relock_good_frame_threshold: 2,
        fallback_order: vec![ClockSource::ToslinkOpticalIn, ClockSource::ToslinkOpticalIn],
        mute_frames_on_switch: 32,
        auto_relock_primary: false,
    };
    let err = AdatClockSupervisor::new(dup_cfg);
    assert_eq!(
        err,
        Err(AdatSpecError::DuplicateFallbackSource(
            ClockSource::ToslinkOpticalIn
        ))
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("重复时钟源"));
    }
}

#[test]
fn test_single_speed_8ch_and_24bit_bounds() -> Result<(), String> {
    let mapper = AdatSmuxMapper::new(AdatSampleRate::Hz48000, SmuxPackingOrder::AdjacentSlotPair);
    let mut input = BTreeMap::new();
    for ch in 0..8u8 {
        let val = i32::from(ch) * 100_000 - 350_000;
        input.insert(ch, vec![val]);
    }
    let frame = mapper
        .pack_frame(&input, UserBitsNibble::with_even_parity(false, true, false))
        .map_err(|e| e.to_string())?;
    let wire = frame.encode_256bit().map_err(|e| e.to_string())?;
    let decoded = AdatLightpipeFrame::decode_256bit(&wire).map_err(|e| e.to_string())?;
    assert_eq!(mapper.unpack_frame(&decoded), input);

    input.insert(0, vec![8_388_608]);
    let overflow_err = mapper.pack_frame(&input, UserBitsNibble::default());
    assert_eq!(
        overflow_err,
        Err(AdatSpecError::SampleOutOf24BitRange {
            channel: 0,
            sample_index: 0,
            value: 8_388_608
        })
    );
    Ok(())
}

#[test]
fn test_smux4_176400_adjacent_and_word_clock_ppm_rejection() -> Result<(), String> {
    let mapper = AdatSmuxMapper::new(AdatSampleRate::Hz176400, SmuxPackingOrder::AdjacentSlotPair);
    let mut input = BTreeMap::new();
    input.insert(0, vec![1, 2, 3, 4]);
    input.insert(1, vec![-1, -2, -3, -4]);
    let frame = mapper
        .pack_frame(&input, UserBitsNibble::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(frame.slots, [1, 2, 3, 4, -1, -2, -3, -4]);
    assert_eq!(mapper.unpack_frame(&frame), input);

    let config = ClockSupervisorConfig {
        nominal_sample_rate: AdatSampleRate::Hz176400,
        ppm_tolerance: 50.0,
        max_jitter_ns: 4.0,
        unlock_bad_frame_threshold: 1,
        relock_good_frame_threshold: 2,
        fallback_order: vec![
            ClockSource::ToslinkOpticalIn,
            ClockSource::ExternalWordClockBnc,
            ClockSource::InternalCrystal,
        ],
        mute_frames_on_switch: 32,
        auto_relock_primary: false,
    };
    let mut supervisor = AdatClockSupervisor::new(config).map_err(|e| e.to_string())?;
    let drifted_optical = OpticalSignalTelemetry {
        signal_present: true,
        sync_valid: true,
        guard_bit_errors: 0,
        measured_frame_rate_hz: 44_120.0,
        jitter_ns: 1.0,
    };
    let drifted_wc = WordClockTelemetry {
        bnc_present: true,
        termination_75_ohm_ok: true,
        measured_rate_hz: 44_130.0,
        jitter_ns: 1.0,
    };
    let snap = supervisor
        .evaluate_frame(&drifted_optical, &drifted_wc)
        .map_err(|e| e.to_string())?;
    assert_eq!(snap.active_source, ClockSource::InternalCrystal);
    assert_eq!(snap.lock_state, ClockLockState::FallbackInternal);
    assert!(
        supervisor
            .observed_fault_codes()
            .contains("TOSLINK_频偏超限")
    );
    Ok(())
}
