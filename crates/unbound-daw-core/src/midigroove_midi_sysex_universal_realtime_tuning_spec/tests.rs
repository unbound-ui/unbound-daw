use super::*;

#[test]
fn frequency_word_roundtrip_and_sentinel() -> Result<(), TuningSpecError> {
    let sentinel = MtsFrequencyWord::from_bytes([0x7F, 0x7F, 0x7F])?;
    assert!(sentinel.is_no_change());
    assert_eq!(sentinel.to_bytes(), [0x7F, 0x7F, 0x7F]);
    assert_eq!(sentinel.to_semitones(), None);
    assert_eq!(sentinel.to_hz(440.0)?, None);

    let a4 = MtsFrequencyWord::from_hz(440.0, 440.0)?;
    assert_eq!(a4.to_bytes(), [69, 0, 0]);
    let hz = a4
        .to_hz(440.0)?
        .ok_or(TuningSpecError::NoChangeWordNotAllowed)?;
    assert!((hz - 440.0).abs() < 1e-6);

    let quarter_tone = MtsFrequencyWord::from_key_cents(60, 50.0)?;
    assert_eq!(quarter_tone.to_bytes(), [60, 0x40, 0x00]);
    let cents = quarter_tone
        .cents_offset_from_key(60)?
        .ok_or(TuningSpecError::NoChangeWordNotAllowed)?;
    assert!((cents - 50.0).abs() < 1e-4);

    assert!(MtsFrequencyWord::from_semitones(128.0).is_err());
    assert!(MtsFrequencyWord::from_hz(0.0, 440.0).is_err());
    assert!(MtsFrequencyWord::from_bytes([0x80, 0x00, 0x00]).is_err());
    Ok(())
}

#[test]
fn realtime_program_only_encode_decode_roundtrip() -> Result<(), TuningSpecError> {
    let device = DeviceId::new(0x01)?;
    let addr = TuningAddress::program_only(0x03)?;
    let entries = vec![
        SingleNoteTuningEntry::new(60, MtsFrequencyWord::from_key_cents(60, -14.0)?)?,
        SingleNoteTuningEntry::new(69, MtsFrequencyWord::NoChange)?,
    ];
    let msg = UniversalRealtimeTuningMessage::new(
        device,
        addr,
        entries,
        DuplicateKeyPolicy::RejectDuplicate,
    )?;
    let bytes = msg.encode()?;
    assert_eq!(bytes[0], 0xF0);
    assert_eq!(bytes[1], 0x7F);
    assert_eq!(bytes[2], 0x01);
    assert_eq!(bytes[3], 0x08);
    assert_eq!(bytes[4], 0x02);
    assert_eq!(bytes[5], 0x03);
    assert_eq!(bytes[6], 0x02);
    assert_eq!(bytes[bytes.len() - 1], 0xF7);
    assert_eq!(bytes.len(), 16);

    let decoded =
        UniversalRealtimeTuningMessage::decode(&bytes, DuplicateKeyPolicy::RejectDuplicate)?;
    assert_eq!(decoded, msg);
    assert_eq!(decoded.active_entry_count(), 1);
    assert!(decoded.has_no_change_entries());
    Ok(())
}

#[test]
fn realtime_bank_and_program_encode_decode_and_audit() -> Result<(), TuningSpecError> {
    let device = DeviceId::all_call();
    let addr = TuningAddress::bank_and_program(0x02, 0x05)?;
    let entries = vec![
        SingleNoteTuningEntry::new(60, MtsFrequencyWord::from_hz(261.625565, 440.0)?)?,
        SingleNoteTuningEntry::new(64, MtsFrequencyWord::from_key_cents(64, -13.686)?)?,
        SingleNoteTuningEntry::new(67, MtsFrequencyWord::from_key_cents(67, 1.955)?)?,
    ];
    let msg = UniversalRealtimeTuningMessage::new(
        device,
        addr,
        entries,
        DuplicateKeyPolicy::RejectDuplicate,
    )?;
    let bytes = msg.encode()?;
    assert_eq!(bytes[4], 0x07);
    assert_eq!(bytes[5], 0x02);
    assert_eq!(bytes[6], 0x05);
    assert_eq!(bytes[7], 0x03);
    assert_eq!(bytes.len(), 21);

    let decoded =
        UniversalRealtimeTuningMessage::decode(&bytes, DuplicateKeyPolicy::RejectDuplicate)?;
    assert_eq!(decoded, msg);

    let audit = decoded.audit(440.0)?;
    assert_eq!(audit.sub_id2, 0x07);
    assert!(audit.is_all_call);
    assert_eq!(audit.bank, Some(2));
    assert_eq!(audit.program, 5);
    assert_eq!(audit.entry_count, 3);
    assert_eq!(audit.unique_key_count, 3);
    assert_eq!(audit.no_change_count, 0);
    assert!(audit.min_hz.is_some());
    assert!(audit.max_hz.is_some());
    Ok(())
}

#[test]
fn duplicate_key_policies_and_malformed_packets() -> Result<(), TuningSpecError> {
    let device = DeviceId::new(0x00)?;
    let addr = TuningAddress::program_only(0x00)?;
    let dup_entries = vec![
        SingleNoteTuningEntry::new(60, MtsFrequencyWord::from_key_cents(60, 10.0)?)?,
        SingleNoteTuningEntry::new(60, MtsFrequencyWord::from_key_cents(60, 25.0)?)?,
    ];
    assert!(matches!(
        UniversalRealtimeTuningMessage::new(
            device,
            addr,
            dup_entries.clone(),
            DuplicateKeyPolicy::RejectDuplicate
        ),
        Err(TuningSpecError::DuplicateMidiKey { key: 60 })
    ));

    let dedup = UniversalRealtimeTuningMessage::new(
        device,
        addr,
        dup_entries,
        DuplicateKeyPolicy::LastWriteWins,
    )?;
    assert_eq!(dedup.entries().len(), 1);
    let cents = dedup.entries()[0]
        .word
        .cents_offset_from_key(60)?
        .ok_or(TuningSpecError::NoChangeWordNotAllowed)?;
    assert!((cents - 25.0).abs() < 0.01);

    assert!(
        UniversalRealtimeTuningMessage::decode(
            &[0xF0, 0x7F, 0xF7],
            DuplicateKeyPolicy::RejectDuplicate
        )
        .is_err()
    );
    assert!(
        UniversalRealtimeTuningMessage::decode(
            &[0xF0, 0x7E, 0x00, 0x08, 0x02, 0x00, 0x01, 60, 60, 0, 0, 0xF7],
            DuplicateKeyPolicy::RejectDuplicate
        )
        .is_err()
    );
    assert!(
        UniversalRealtimeTuningMessage::decode(
            &[0xF0, 0x7F, 0x00, 0x08, 0x09, 0x00, 0x01, 60, 60, 0, 0, 0xF7],
            DuplicateKeyPolicy::RejectDuplicate
        )
        .is_err()
    );
    assert!(
        UniversalRealtimeTuningMessage::decode(
            &[0xF0, 0x7F, 0x00, 0x08, 0x02, 0x00, 0x02, 60, 60, 0, 0, 0xF7],
            DuplicateKeyPolicy::RejectDuplicate
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn snapshot_apply_diff_and_device_filtering() -> Result<(), TuningSpecError> {
    let mut base = TuningTableSnapshot::standard_440();
    let mut target = TuningTableSnapshot::equal_temperament(440.0)?;
    target.set_key_word(64, MtsFrequencyWord::from_key_cents(64, -14.0)?)?;
    target.set_key_word(70, MtsFrequencyWord::from_key_cents(70, -31.0)?)?;

    let diff = base.diff_to_message(
        &target,
        DeviceId::new(0x04)?,
        TuningAddress::bank_and_program(0, 1)?,
    )?;
    assert_eq!(diff.entries().len(), 2);

    assert!(matches!(
        base.apply_message(&diff, DeviceId::new(0x02)?),
        Err(TuningSpecError::DeviceIdMismatch {
            message_device: 0x04,
            local_device: 0x02
        })
    ));

    let report = base.apply_message(&diff, DeviceId::new(0x04)?)?;
    assert_eq!(report.updated_keys.len(), 2);
    assert!(report.skipped_no_change_keys.is_empty());
    assert!((base.cents_deviation(64)? - (-14.0)).abs() < 0.01);
    assert!((base.cents_deviation(70)? - (-31.0)).abs() < 0.01);
    assert!(matches!(
        base.diff_to_message(
            &target,
            DeviceId::all_call(),
            TuningAddress::program_only(0)?
        ),
        Err(TuningSpecError::EmptyDiff)
    ));
    Ok(())
}

#[test]
fn bank_registry_tracks_slots_and_chinese_errors() -> Result<(), TuningSpecError> {
    let mut registry = TuningBankRegistry::new(DeviceId::new(0x07)?, 442.0)?;
    let msg = UniversalRealtimeTuningMessage::new(
        DeviceId::all_call(),
        TuningAddress::bank_and_program(3, 9)?,
        vec![
            SingleNoteTuningEntry::new(69, MtsFrequencyWord::from_key_cents(69, 0.0)?)?,
            SingleNoteTuningEntry::new(60, MtsFrequencyWord::NoChange)?,
        ],
        DuplicateKeyPolicy::RejectDuplicate,
    )?;
    let bytes = msg.encode()?;
    let report = registry.apply_realtime_bytes(&bytes)?;
    assert_eq!(report.updated_keys.len(), 1);
    assert_eq!(report.skipped_no_change_keys.len(), 1);
    assert_eq!(registry.slot_count(), 1);
    assert!(registry.active_banks().contains(&3));

    let snap = registry.snapshot(3, 9)?;
    assert!((snap.frequency_hz(69)? - 442.0).abs() < 1e-6);

    let err_text = TuningSpecError::SlotNotFound {
        bank: 1,
        program: 2,
    }
    .to_string();
    assert!(err_text.contains("未找到"));
    assert!(err_text.contains("库 1"));
    Ok(())
}
