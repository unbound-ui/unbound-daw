use super::{
    AppliedPerNoteEvent, NoteKey, PerNoteControllerState, PerNoteManagementFlags,
    PerNoteUmpMessage, Pitch725, RegisteredPerNoteController, bipolar_f64_to_u32,
    normalized_f64_to_u32, per_note_pitch_bend_semitones, scale_7bit_to_32bit,
    scale_14bit_to_32bit, scale_32bit_to_7bit, scale_32bit_to_14bit, u32_to_bipolar_f64,
    u32_to_normalized_f64,
};

#[test]
fn ump_registered_controller_roundtrip() -> Result<(), String> {
    let key = NoteKey::new(2, 5, 60).map_err(|e| e.to_string())?;
    let msg = PerNoteUmpMessage::RegisteredController {
        key,
        controller: RegisteredPerNoteController::Expression,
        value: 0xDEAD_BEEF,
    };
    let [w0, w1] = msg.encode().map_err(|e| e.to_string())?;
    let decoded = PerNoteUmpMessage::decode(w0, w1).map_err(|e| e.to_string())?;
    assert_eq!(decoded, msg);
    assert_eq!((w0 >> 28) & 0x0F, 0x4);
    assert_eq!((w0 >> 20) & 0x0F, 0x0);
    Ok(())
}

#[test]
fn ump_assignable_and_pitch_bend_roundtrip() -> Result<(), String> {
    let key = NoteKey::new(0, 15, 127).map_err(|e| e.to_string())?;
    let assignable = PerNoteUmpMessage::AssignableController {
        key,
        index: 42,
        value: 0x1234_5678,
    };
    let [aw0, aw1] = assignable.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        PerNoteUmpMessage::decode(aw0, aw1).map_err(|e| e.to_string())?,
        assignable
    );

    let bend = PerNoteUmpMessage::PitchBend {
        key,
        value: 0xC000_0000,
    };
    let [bw0, bw1] = bend.encode().map_err(|e| e.to_string())?;
    assert_eq!(
        PerNoteUmpMessage::decode(bw0, bw1).map_err(|e| e.to_string())?,
        bend
    );
    Ok(())
}

#[test]
fn ump_decode_rejects_invalid_header() {
    let wrong_mt = PerNoteUmpMessage::decode(0x2000_3C01, 0);
    assert!(wrong_mt.is_err());

    let bad_opcode = PerNoteUmpMessage::decode(0x4090_3C01, 0);
    assert!(bad_opcode.is_err());

    let bad_bend_reserved = PerNoteUmpMessage::decode(0x4060_3C05, 0x8000_0000);
    assert!(bad_bend_reserved.is_err());

    let bad_mgmt_flags = PerNoteUmpMessage::decode(0x40F0_3C04, 0);
    assert!(bad_mgmt_flags.is_err());

    let bad_note = PerNoteUmpMessage::decode(0x4000_8001, 0);
    assert!(bad_note.is_err());
}

#[test]
fn pitch_725_fixed_point_and_frequency() -> Result<(), String> {
    let p = Pitch725::from_parts(69, 0).map_err(|e| e.to_string())?;
    assert_eq!(p.semitone(), 69);
    assert_eq!(p.fraction(), 0);
    let freq = p.to_frequency_hz(440.0).map_err(|e| e.to_string())?;
    assert!((freq - 440.0).abs() < 1e-9);

    let p_quarter = Pitch725::from_semitones_f64(60.25).map_err(|e| e.to_string())?;
    assert_eq!(p_quarter.semitone(), 60);
    assert!((p_quarter.cents_offset(60) - 25.0).abs() < 1e-5);

    let roundtrip = Pitch725::from_frequency_hz(freq * 2.0_f64.powf(0.5 / 12.0), 440.0)
        .map_err(|e| e.to_string())?;
    assert!((roundtrip.to_semitones_f64() - 69.5).abs() < 1e-6);

    assert!(Pitch725::from_parts(128, 0).is_err());
    assert!(Pitch725::from_parts(60, 1 << 25).is_err());
    assert!(Pitch725::from_semitones_f64(-0.1).is_err());
    assert!(Pitch725::from_semitones_f64(f64::NAN).is_err());
    Ok(())
}

#[test]
fn scaling_and_bipolar_conversions() -> Result<(), String> {
    assert_eq!(scale_7bit_to_32bit(0).map_err(|e| e.to_string())?, 0);
    assert_eq!(
        scale_7bit_to_32bit(64).map_err(|e| e.to_string())?,
        0x8000_0000
    );
    assert_eq!(
        scale_7bit_to_32bit(127).map_err(|e| e.to_string())?,
        u32::MAX
    );
    assert!(scale_7bit_to_32bit(128).is_err());
    assert_eq!(scale_32bit_to_7bit(u32::MAX), 127);

    assert_eq!(scale_14bit_to_32bit(0).map_err(|e| e.to_string())?, 0);
    assert_eq!(
        scale_14bit_to_32bit(8_192).map_err(|e| e.to_string())?,
        0x8000_0000
    );
    assert_eq!(
        scale_14bit_to_32bit(16_383).map_err(|e| e.to_string())?,
        u32::MAX
    );
    assert!(scale_14bit_to_32bit(16_384).is_err());
    assert_eq!(scale_32bit_to_14bit(0x8000_0000), 8_192);

    let norm = normalized_f64_to_u32(0.5).map_err(|e| e.to_string())?;
    assert!((u32_to_normalized_f64(norm) - 0.5).abs() < 1e-9);
    assert!(normalized_f64_to_u32(1.2).is_err());

    let center = bipolar_f64_to_u32(0.0).map_err(|e| e.to_string())?;
    assert_eq!(center, 0x8000_0000);
    assert_eq!(u32_to_bipolar_f64(center), 0.0);
    let max_pos = bipolar_f64_to_u32(1.0).map_err(|e| e.to_string())?;
    assert_eq!(max_pos, u32::MAX);
    assert!((u32_to_bipolar_f64(max_pos) - 1.0).abs() < 1e-9);
    let min_neg = bipolar_f64_to_u32(-1.0).map_err(|e| e.to_string())?;
    assert_eq!(min_neg, 0);
    assert!((u32_to_bipolar_f64(min_neg) + 1.0).abs() < 1e-9);

    let bend_semi = per_note_pitch_bend_semitones(u32::MAX, 2.0).map_err(|e| e.to_string())?;
    assert!((bend_semi - 2.0).abs() < 1e-9);
    assert!(per_note_pitch_bend_semitones(0, 0.0).is_err());
    Ok(())
}

#[test]
fn state_machine_pitch_management_and_clear() -> Result<(), String> {
    let mut state = PerNoteControllerState::new();
    state
        .register_assignable_label(7, "共振峰偏移")
        .map_err(|e| e.to_string())?;
    assert_eq!(state.assignable_label(7), Some("共振峰偏移"));
    assert!(state.register_assignable_label(7, "   ").is_err());

    let key = NoteKey::new(1, 3, 60).map_err(|e| e.to_string())?;
    let p725 = Pitch725::from_semitones_f64(62.5).map_err(|e| e.to_string())?;
    let [pw0, pw1] = PerNoteUmpMessage::RegisteredController {
        key,
        controller: RegisteredPerNoteController::Pitch725,
        value: p725.raw(),
    }
    .encode()
    .map_err(|e| e.to_string())?;
    let ev = state
        .apply_ump_packet(pw0, pw1)
        .map_err(|e| e.to_string())?;
    assert!(matches!(ev, AppliedPerNoteEvent::RegisteredUpdated { .. }));

    let [bw0, bw1] = PerNoteUmpMessage::PitchBend {
        key,
        value: bipolar_f64_to_u32(0.5).map_err(|e| e.to_string())?,
    }
    .encode()
    .map_err(|e| e.to_string())?;
    state
        .apply_ump_packet(bw0, bw1)
        .map_err(|e| e.to_string())?;

    let eff = state
        .effective_pitch_semitones(key, 2.0)
        .map_err(|e| e.to_string())?;
    assert!((eff - 63.5).abs() < 1e-6);

    let [mw0, mw1] = PerNoteUmpMessage::Management {
        key,
        flags: PerNoteManagementFlags {
            reset: true,
            detach: true,
        },
    }
    .encode()
    .map_err(|e| e.to_string())?;
    state
        .apply_ump_packet(mw0, mw1)
        .map_err(|e| e.to_string())?;
    let snap = state.snapshot(key).ok_or("缺少音符快照")?;
    assert!(snap.detached);
    assert!(snap.registered.is_empty());
    assert!(snap.pitch_725.is_none());
    assert_eq!(snap.pitch_bend, 0x8000_0000);

    let removed = state.clear_channel(1, 3).map_err(|e| e.to_string())?;
    assert_eq!(removed, 1);
    assert_eq!(state.active_note_count(), 0);
    Ok(())
}

#[test]
fn registered_controller_metadata_checks() -> Result<(), String> {
    let pan = RegisteredPerNoteController::from_index(10).map_err(|e| e.to_string())?;
    assert_eq!(pan, RegisteredPerNoteController::Pan);
    assert!(pan.is_bipolar_default());
    assert_eq!(pan.default_value(), 0x8000_0000);

    let expr = RegisteredPerNoteController::from_index(11).map_err(|e| e.to_string())?;
    assert!(!expr.is_bipolar_default());
    assert_eq!(expr.default_value(), u32::MAX);

    let custom = RegisteredPerNoteController::from_index(100).map_err(|e| e.to_string())?;
    assert_eq!(custom, RegisteredPerNoteController::Custom(100));
    assert_eq!(custom.index(), 100);
    assert!(RegisteredPerNoteController::from_index(128).is_err());
    Ok(())
}
