use super::*;
use std::collections::BTreeSet;

fn cue(raw: &str) -> Result<MscCueNumber, String> {
    MscCueNumber::parse(raw).map_err(|e| e.to_string())
}

fn tc(h: u8, m: u8, s: u8, f: u8, sf: u8, fps: MscFrameRate) -> Result<MscTimeCode, String> {
    MscTimeCode::new(h, m, s, f, sf, fps).map_err(|e| e.to_string())
}

#[test]
fn device_id_round_trip_and_matching() -> Result<(), String> {
    for id in 0u8..=0x6F {
        let dev = MscDeviceId::from_byte(id).map_err(|e| e.to_string())?;
        assert!(dev.is_individual());
        assert!(!dev.is_group());
        assert!(!dev.is_all_call());
        assert_eq!(dev.to_byte(), id);
        assert_eq!(dev.group_number(), None);
        dev.validate().map_err(|e| e.to_string())?;
    }
    for group in 1u8..=15 {
        let byte = 0x70 + (group - 1);
        let dev = MscDeviceId::from_byte(byte).map_err(|e| e.to_string())?;
        assert!(dev.is_group());
        assert_eq!(dev.group_number(), Some(group));
        assert_eq!(dev.to_byte(), byte);
        dev.validate().map_err(|e| e.to_string())?;
    }
    let all = MscDeviceId::from_byte(0x7F).map_err(|e| e.to_string())?;
    assert!(all.is_all_call());
    assert_eq!(all.to_byte(), 0x7F);
    assert!(MscDeviceId::from_byte(0x80).is_err());
    assert!(MscDeviceId::Group(0).validate().is_err());
    assert!(MscDeviceId::Group(16).validate().is_err());

    let mut groups = BTreeSet::new();
    groups.insert(2);
    groups.insert(7);
    assert!(MscDeviceId::AllCall.matches_target(10, &groups));
    assert!(MscDeviceId::Individual(10).matches_target(10, &groups));
    assert!(!MscDeviceId::Individual(11).matches_target(10, &groups));
    assert!(MscDeviceId::Group(2).matches_target(10, &groups));
    assert!(!MscDeviceId::Group(3).matches_target(10, &groups));
    Ok(())
}

#[test]
fn command_format_round_trip_and_hierarchy() -> Result<(), String> {
    let valid_formats = [
        0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18,
        0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
        0x36, 0x37, 0x38, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55,
        0x56, 0x57, 0x58, 0x60, 0x61, 0x62, 0x63, 0x64, 0x7F,
    ];
    for byte in valid_formats {
        let fmt = MscCommandFormat::from_byte(byte).map_err(|e| e.to_string())?;
        assert_eq!(fmt.to_byte(), byte);
    }
    assert!(MscCommandFormat::from_byte(0x00).is_err());
    assert!(MscCommandFormat::from_byte(0x07).is_err());
    assert!(MscCommandFormat::from_byte(0x7E).is_err());
    assert!(MscCommandFormat::LightingGeneral.matches_target(MscCommandFormat::MovingLights));
    assert!(!MscCommandFormat::MovingLights.matches_target(MscCommandFormat::Strobes));
    assert!(MscCommandFormat::AllTypes.matches_target(MscCommandFormat::PyroGeneral));
    assert_eq!(
        MscCommandFormat::SoundGeneral.category(),
        MscFormatCategory::Sound
    );
    assert_eq!(
        MscCommandFormat::CrackedHaze.category(),
        MscFormatCategory::ProcessControl
    );
    Ok(())
}

#[test]
fn command_byte_round_trip_and_categories() -> Result<(), String> {
    let valid_cmds = [
        0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x10, 0x11, 0x12, 0x13,
        0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
    ];
    for byte in valid_cmds {
        let cmd = MscCommand::from_byte(byte).map_err(|e| e.to_string())?;
        assert_eq!(cmd.to_byte(), byte);
        assert!(!cmd.label_zh().is_empty());
    }
    assert!(MscCommand::from_byte(0x00).is_err());
    assert!(MscCommand::from_byte(0x0C).is_err());
    assert!(MscCommand::from_byte(0x7F).is_err());
    assert!(MscCommand::Go.is_transport_command());
    assert!(MscCommand::StartClock.is_clock_command());
    assert!(MscCommand::StandbyPlus.is_standby_command());
    assert!(MscCommand::OpenCueList.is_cue_list_management());
    assert!(MscCommand::Reset.requires_no_payload());
    Ok(())
}

#[test]
fn timecode_validation_and_conversion() -> Result<(), String> {
    let sample = tc(1, 23, 45, 12, 50, MscFrameRate::Fps25)?;
    let bytes = sample.to_bytes().map_err(|e| e.to_string())?;
    let decoded = MscTimeCode::from_bytes(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(sample, decoded);
    assert_eq!(sample.to_string(), "01:23:45:12.50");

    let drop_invalid = MscTimeCode::new(0, 1, 0, 0, 0, MscFrameRate::Fps30Drop);
    assert!(drop_invalid.is_err());
    let drop_valid_ten = tc(0, 10, 0, 0, 0, MscFrameRate::Fps30Drop)?;
    assert_eq!(drop_valid_ten.to_string(), "00:10:00;00.00");

    let drop_bytes = drop_valid_ten.to_bytes().map_err(|e| e.to_string())?;
    assert_eq!(
        MscTimeCode::from_bytes(&drop_bytes).map_err(|e| e.to_string())?,
        drop_valid_ten
    );
    assert!(MscTimeCode::from_bytes(&[0, 0, 0, 0]).is_err());
    assert!(MscTimeCode::from_bytes(&[0x80, 0, 0, 0, 0]).is_err());
    assert!(MscTimeCode::new(24, 0, 0, 0, 0, MscFrameRate::Fps24).is_err());
    assert!(MscTimeCode::new(0, 60, 0, 0, 0, MscFrameRate::Fps24).is_err());
    assert!(MscTimeCode::new(0, 0, 60, 0, 0, MscFrameRate::Fps24).is_err());
    assert!(MscTimeCode::new(0, 0, 0, 24, 0, MscFrameRate::Fps24).is_err());
    assert!(MscTimeCode::new(0, 0, 0, 0, 100, MscFrameRate::Fps24).is_err());

    let ms = tc(0, 0, 5, 15, 0, MscFrameRate::Fps30NonDrop)?.to_millis();
    assert_eq!(ms, 5500);
    let back = MscTimeCode::from_millis(5500, MscFrameRate::Fps30NonDrop);
    assert_eq!(back.seconds, 5);
    assert_eq!(back.frames, 15);
    Ok(())
}

#[test]
fn cue_number_ordering_and_address_hierarchy() -> Result<(), String> {
    let c1 = cue("1")?;
    let c1_2 = cue("1.2")?;
    let c1_10 = cue("1.10")?;
    let c2 = cue("2")?;
    assert!(c1 < c1_2);
    assert!(c1_2 < c1_10);
    assert!(c1_10 < c2);
    assert_eq!(c1_10.depth(), 2);
    assert!(c1_10.is_sub_cue());
    assert_eq!(c1_10.major(), 1);
    assert_eq!(c1_10.parent(), Some(c1.clone()));
    assert_eq!(c1.parent(), None);

    assert!(MscCueNumber::parse("").is_err());
    assert!(MscCueNumber::parse(".1").is_err());
    assert!(MscCueNumber::parse("1.").is_err());
    assert!(MscCueNumber::parse("1..2").is_err());
    assert!(MscCueNumber::parse("1A").is_err());
    assert!(MscCueNumber::parse("1.2.3.4.5.6.7").is_err());
    assert!(MscCueNumber::parse("123456789012345678901234567890123").is_err());

    let addr = MscCueAddress::full(cue("10.5")?, cue("2")?, cue("1")?);
    let mut encoded = Vec::new();
    addr.encode_bytes(&mut encoded).map_err(|e| e.to_string())?;
    let decoded = MscCueAddress::decode_bytes(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, addr);
    assert_eq!(decoded.to_string(), "Q:10.5/L:2/P:1");

    let invalid_sep = [b'1', 0x00, b'2', 0x00, b'3', 0x00, b'4'];
    assert!(MscCueAddress::decode_bytes(&invalid_sep).is_err());
    let empty_list = [b'1', 0x00];
    assert!(MscCueAddress::decode_bytes(&empty_list).is_err());
    let invalid_hierarchy = MscCueAddress {
        cue_number: None,
        cue_list: Some(cue("1")?),
        cue_path: None,
    };
    assert!(invalid_hierarchy.validate().is_err());
    Ok(())
}

#[test]
fn sysex_encode_decode_all_payload_types() -> Result<(), String> {
    let go_addr = MscCueAddress::full(cue("12.3")?, cue("1")?, cue("4")?);
    let go_msg = MscMessage::new(
        MscDeviceId::Individual(3),
        MscCommandFormat::LightingGeneral,
        MscCommand::Go,
        MscCommandPayload::CueAddress(go_addr.clone()),
    )
    .map_err(|e| e.to_string())?;
    let bytes = go_msg.encode().map_err(|e| e.to_string())?;
    assert_eq!(bytes[0], 0xF0);
    assert_eq!(bytes[1], 0x7F);
    assert_eq!(bytes[2], 0x03);
    assert_eq!(bytes[3], 0x02);
    assert_eq!(bytes[4], 0x01);
    assert_eq!(bytes[5], 0x01);
    assert_eq!(*bytes.last().ok_or("空字节")?, 0xF7);
    assert_eq!(
        MscMessage::decode(&bytes).map_err(|e| e.to_string())?,
        go_msg
    );

    let timed = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::SoundGeneral,
        MscCommand::TimedGo,
        MscCommandPayload::TimedGo {
            time_code: tc(0, 0, 10, 0, 0, MscFrameRate::Fps30NonDrop)?,
            address: MscCueAddress::with_cue(cue("5")?),
        },
    )
    .map_err(|e| e.to_string())?;
    let timed_bytes = timed.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        MscMessage::decode(&timed_bytes).map_err(|e| e.to_string())?,
        timed
    );

    let set_msg = MscMessage::new(
        MscDeviceId::Group(2),
        MscCommandFormat::VideoGeneral,
        MscCommand::Set,
        MscCommandPayload::Set {
            control_number: 513,
            control_value: 16383,
            time_code: Some(tc(0, 0, 2, 12, 0, MscFrameRate::Fps24)?),
        },
    )
    .map_err(|e| e.to_string())?;
    let set_bytes = set_msg.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        MscMessage::decode(&set_bytes).map_err(|e| e.to_string())?,
        set_msg
    );

    let fire_msg = MscMessage::new(
        MscDeviceId::Individual(0),
        MscCommandFormat::AllTypes,
        MscCommand::Fire,
        MscCommandPayload::Fire { macro_number: 42 },
    )
    .map_err(|e| e.to_string())?;
    let fire_bytes = fire_msg.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        MscMessage::decode(&fire_bytes).map_err(|e| e.to_string())?,
        fire_msg
    );

    let reset_msg = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Reset,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    let reset_bytes = reset_msg.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        MscMessage::decode(&reset_bytes).map_err(|e| e.to_string())?,
        reset_msg
    );
    Ok(())
}

#[test]
fn decode_rejects_illegal_frames() {
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01]).is_err());
    assert!(MscMessage::decode(&[0xF1, 0x7F, 0x01, 0x02, 0x01, 0x01, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x01, 0x00]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7E, 0x01, 0x02, 0x01, 0x01, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x01, 0x01, 0x01, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x80, 0x02, 0x01, 0x01, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x09, 0x01, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x7E, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x0A, 0x31, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x07, 0x01, 0x02, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x06, 0x01, 0x02, 0xF7]).is_err());
    assert!(MscMessage::decode(&[0xF0, 0x7F, 0x01, 0x02, 0x01, 0x04, 0x00, 0x00, 0xF7]).is_err());
}

#[test]
fn stream_decoder_handles_realtime_and_interruptions() -> Result<(), String> {
    let mut decoder = MscStreamDecoder::new(32);
    let msg = MscMessage::new(
        MscDeviceId::Individual(1),
        MscCommandFormat::LightingGeneral,
        MscCommand::Go,
        MscCommandPayload::CueAddress(MscCueAddress::with_cue(cue("7")?)),
    )
    .map_err(|e| e.to_string())?;
    let raw = msg.encode().map_err(|e| e.to_string())?;
    let mut stream = Vec::new();
    stream.push(raw[0]);
    stream.push(0xF8);
    stream.push(raw[1]);
    stream.push(0xFE);
    stream.extend_from_slice(&raw[2..]);
    let results = decoder.feed_slice(&stream);
    assert_eq!(results.len(), 1);
    assert_eq!(decoder.decoded_count(), 1);
    assert_eq!(decoder.realtime_ignored(), 2);
    assert_eq!(results[0].as_ref().map_err(|e| e.to_string())?, &msg);

    let interrupted = [
        0xF0, 0x7F, 0x01, 0x90, 0xF0, 0x7F, 0x01, 0x02, 0x01, 0x0A, 0xF7,
    ];
    let res2 = decoder.feed_slice(&interrupted);
    assert_eq!(res2.len(), 2);
    assert!(res2[0].is_err());
    assert!(res2[1].is_ok());

    let mut small = MscStreamDecoder::new(8);
    let overflow = [
        0xF0, 0x7F, 0x01, 0x02, 0x01, 0x01, 0x31, 0x32, 0x33, 0x34, 0xF7,
    ];
    let res3 = small.feed_slice(&overflow);
    assert_eq!(res3.len(), 1);
    assert!(res3[0].is_err());
    assert_eq!(small.error_count(), 1);
    Ok(())
}

#[test]
fn show_controller_state_machine_full_flow() -> Result<(), String> {
    let mut ctrl =
        MscShowController::new(5, MscFrameRate::Fps30NonDrop).map_err(|e| e.to_string())?;
    ctrl.subscribe_group(3).map_err(|e| e.to_string())?;
    ctrl.add_format_filter(MscCommandFormat::LightingGeneral);

    let primary = MscListKey::primary();
    let q1 = MscCueEntry::new(cue("1")?, "序幕渐亮", 1000, 500, 500).with_follow_cue(cue("1.5")?);
    let q1_5 = MscCueEntry::new(cue("1.5")?, "追光切入", 800, 200, 0);
    let q2 = MscCueEntry::new(cue("2")?, "合唱定格", 1200, 0, 0);
    ctrl.add_cue(primary.clone(), q1)
        .map_err(|e| e.to_string())?;
    ctrl.add_cue(primary.clone(), q1_5)
        .map_err(|e| e.to_string())?;
    ctrl.add_cue(primary.clone(), q2)
        .map_err(|e| e.to_string())?;
    assert!(
        ctrl.add_cue(
            primary.clone(),
            MscCueEntry::new(cue("1")?, "重复", 100, 0, 0)
        )
        .is_err()
    );

    let reports = ctrl.validate_all_lists();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].is_clean());

    let ignored_msg = MscMessage::new(
        MscDeviceId::Individual(9),
        MscCommandFormat::LightingGeneral,
        MscCommand::Go,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(
        !ctrl
            .apply_message(&ignored_msg)
            .map_err(|e| e.to_string())?
    );

    let load_msg = MscMessage::new(
        MscDeviceId::Group(3),
        MscCommandFormat::LightingGeneral,
        MscCommand::Load,
        MscCommandPayload::CueAddress(MscCueAddress::with_cue(cue("1")?)),
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&load_msg).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(
                &cue("1").unwrap_or_else(
                    |_| MscCueNumber::parse("1").unwrap_or_else(|_| zero_cue_safe())
                )
            ))
            .map(|e| e.state),
        Some(MscCueState::Loaded)
    );

    let go_msg = MscMessage::new(
        MscDeviceId::Individual(5),
        MscCommandFormat::AllTypes,
        MscCommand::Go,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&go_msg).map_err(|e| e.to_string())?);
    let q1_key = cue("1")?;
    let q1_5_key = cue("1.5")?;

    let stop_msg = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Stop,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&stop_msg).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_key))
            .map(|e| e.state),
        Some(MscCueState::Paused)
    );

    let resume_msg = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Resume,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&resume_msg).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_key))
            .map(|e| e.state),
        Some(MscCueState::Running)
    );

    let done = ctrl.advance_time(2000);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].1, q1_key);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_5_key))
            .map(|e| e.state),
        Some(MscCueState::Running)
    );

    let standby_plus = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::StandbyPlus,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(
        ctrl.apply_message(&standby_plus)
            .map_err(|e| e.to_string())?
    );

    let all_off = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::AllOff,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&all_off).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_5_key))
            .map(|e| e.state),
        Some(MscCueState::Aborted)
    );

    let restore = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Restore,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&restore).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_5_key))
            .map(|e| e.state),
        Some(MscCueState::Stopped)
    );

    let reset = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Reset,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&reset).map_err(|e| e.to_string())?);
    assert_eq!(
        ctrl.get_list(&primary)
            .and_then(|l| l.get(&q1_key))
            .map(|e| e.state),
        Some(MscCueState::Idle)
    );
    assert!(ctrl.stats().messages_applied >= 7);
    assert!(ctrl.stats().messages_ignored == 1);
    Ok(())
}

fn zero_cue_safe() -> MscCueNumber {
    match MscCueNumber::parse("0") {
        Ok(c) => c,
        Err(_) => zero_cue_fallback(),
    }
}

fn zero_cue_fallback() -> MscCueNumber {
    MscCueNumber {
        raw: "0".to_string(),
        segments: vec![0],
    }
}

#[test]
fn clock_macro_set_and_snapshot() -> Result<(), String> {
    let mut ctrl = MscShowController::new(1, MscFrameRate::Fps25).map_err(|e| e.to_string())?;
    let start_clock = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::StartClock,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(
        ctrl.apply_message(&start_clock)
            .map_err(|e| e.to_string())?
    );
    assert!(ctrl.clock_running());
    assert!(ctrl.apply_message(&start_clock).is_err());

    let _ = ctrl.advance_time(1250);
    assert_eq!(ctrl.clock_ms(), 1250);

    let fire = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Fire,
        MscCommandPayload::Fire { macro_number: 17 },
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&fire).map_err(|e| e.to_string())?);
    assert_eq!(ctrl.fired_macros(), &[17]);

    let set_cmd = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::Set,
        MscCommandPayload::Set {
            control_number: 100,
            control_value: 2048,
            time_code: None,
        },
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&set_cmd).map_err(|e| e.to_string())?);
    assert_eq!(ctrl.control_value(100), Some(2048));

    let chase_on = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::MtcChaseOn,
        MscCommandPayload::Empty,
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&chase_on).map_err(|e| e.to_string())?);
    assert!(ctrl.mtc_chase());

    let snap = ctrl.snapshot();
    assert_eq!(snap.device_id, 1);
    assert!(snap.clock_running);
    assert_eq!(snap.clock_ms, 1250);
    assert!(snap.digest != 0);

    let list_key = MscListKey::with_list_and_path(cue("2")?, cue("9")?);
    let open_msg = MscMessage::new(
        MscDeviceId::AllCall,
        MscCommandFormat::AllTypes,
        MscCommand::OpenCueList,
        MscCommandPayload::CueAddress(MscCueAddress::full(cue("1")?, cue("2")?, cue("9")?)),
    )
    .map_err(|e| e.to_string())?;
    assert!(ctrl.apply_message(&open_msg).map_err(|e| e.to_string())?);
    assert_eq!(ctrl.get_list(&list_key).map(|l| l.is_open()), Some(true));
    assert!(!ctrl.audit_log().is_empty());
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        MscError::FrameTooShort {
            actual: 3,
            minimum: 7,
        },
        MscError::InvalidUniversalId { byte: 0x7E },
        MscError::InvalidSubId { byte: 0x01 },
        MscError::UnknownCommand { byte: 0x70 },
        MscError::ClockAlreadyRunning,
        MscError::ClockNotRunning,
        MscError::EmptyCueList,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
