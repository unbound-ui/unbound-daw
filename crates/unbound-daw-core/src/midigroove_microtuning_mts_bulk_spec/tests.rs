use super::*;

#[test]
fn frequency_word_round_trip_cents_and_hz() {
    let a4 = MtsFrequencyWord::from_frequency_hz(440.0, default_reference_a4_hz())
        .ok()
        .map(|w| w.to_bytes());
    assert_eq!(a4, Some([69, 0, 0]));

    let quarter_tone = MtsFrequencyWord::from_cents(6050.0).ok();
    assert!(quarter_tone.is_some());
    if let Some(word) = quarter_tone {
        assert_eq!(word.to_bytes(), [60, 0x40, 0x00]);
        assert_eq!(word.fraction_14bit(), Some(8192));
        let cents = word.to_cents();
        assert!(cents.is_some());
        if let Some(c) = cents {
            assert!((c - 6050.0).abs() < 0.001);
        }
    }

    let custom_hz = 432.0;
    let word = MtsFrequencyWord::from_frequency_hz(custom_hz, 440.0).ok();
    assert!(word.is_some());
    if let Some(w) = word {
        let decoded = w.to_frequency_hz(440.0).ok().flatten();
        assert!(decoded.is_some());
        if let Some(hz) = decoded {
            assert!((hz - custom_hz).abs() < 0.005);
        }
    }
}

#[test]
fn frequency_word_no_change_and_validation() {
    let nc = MtsFrequencyWord::from_bytes([0x7F, 0x7F, 0x7F]);
    assert_eq!(nc, Ok(MtsFrequencyWord::NoChange));
    if let Ok(word) = nc {
        assert!(word.is_no_change());
        assert_eq!(word.to_cents(), None);
        assert_eq!(word.fraction_14bit(), None);
        assert_eq!(word.to_frequency_hz(440.0), Ok(None));
    }

    assert!(MtsFrequencyWord::from_bytes([0x7F, 0x00, 0x00]).is_err());
    assert!(MtsFrequencyWord::from_bytes([60, 0x80, 0x00]).is_err());
    assert!(MtsFrequencyWord::from_cents(-1.0).is_err());
    assert!(MtsFrequencyWord::from_cents(12700.0).is_err());
    assert!(MtsFrequencyWord::from_frequency_hz(0.0, 440.0).is_err());
    assert!(MtsFrequencyWord::from_frequency_hz(440.0, -1.0).is_err());
}

#[test]
fn bulk_dump_sysex_encode_decode_and_checksum() {
    let mut table = MtsTuningTable::equal_temperament();
    let shifted = MtsFrequencyWord::from_cents(6025.0);
    assert!(shifted.is_ok());
    if let Ok(w) = shifted {
        assert!(table.set(60, w).is_ok());
    }

    let dump = MtsBulkDump::build(0x7F, 3, "QuarterTone", table.clone());
    assert!(dump.is_ok());
    if let Ok(d) = dump {
        let sysex = d.encode_sysex();
        assert!(sysex.is_ok());
        if let Ok(bytes) = sysex {
            assert_eq!(bytes.len(), 408);
            assert_eq!(bytes[0], 0xF0);
            assert_eq!(bytes[1], 0x7E);
            assert_eq!(bytes[2], 0x7F);
            assert_eq!(bytes[3], 0x08);
            assert_eq!(bytes[4], 0x01);
            assert_eq!(bytes[5], 3);
            assert_eq!(bytes[407], 0xF7);

            let decoded = MtsBulkDump::decode_sysex(&bytes);
            assert_eq!(decoded, Ok(d.clone()));

            let mut corrupted = bytes.clone();
            corrupted[406] ^= 0x01;
            let err = MtsBulkDump::decode_sysex(&corrupted);
            assert!(matches!(err, Err(MtsError::ChecksumMismatch { .. })));

            let mut msb_bad = bytes;
            msb_bad[10] |= 0x80;
            let err_msb = MtsBulkDump::decode_sysex(&msb_bad);
            assert!(matches!(err_msb, Err(MtsError::InvalidDataByte { .. })));
        }
    }
}

#[test]
fn bulk_dump_rejects_bad_length_and_name() {
    let short = vec![0xF0, 0x7E, 0x00, 0x08, 0x01, 0xF7];
    assert!(matches!(
        MtsBulkDump::decode_sysex(&short),
        Err(MtsError::InvalidBulkDumpLength { .. })
    ));

    let too_long = "12345678901234567";
    assert!(matches!(
        encode_tuning_name(too_long),
        Err(MtsError::InvalidNameLength { .. })
    ));
    assert!(matches!(
        encode_tuning_name("Bad\x01Name"),
        Err(MtsError::InvalidNameByte { .. })
    ));
}

#[test]
fn single_note_tuning_change_with_and_without_bank() {
    let w1 = MtsFrequencyWord::from_cents(6050.0);
    let w2 = MtsFrequencyWord::from_cents(6415.0);
    assert!(w1.is_ok() && w2.is_ok());
    if let (Ok(word1), Ok(word2)) = (w1, w2) {
        let c1 = MtsNoteChange::new(60, word1);
        let c2 = MtsNoteChange::new(64, word2);
        assert!(c1.is_ok() && c2.is_ok());
        if let (Ok(ch1), Ok(ch2)) = (c1, c2) {
            let msg = MtsSingleNoteChangeMessage::build(
                0x7F,
                None,
                5,
                vec![ch1, ch2],
                MtsDuplicatePolicy::Reject,
            );
            assert!(msg.is_ok());
            if let Ok(m) = msg {
                let bytes = m.encode_sysex();
                assert!(bytes.is_ok());
                if let Ok(frame) = bytes {
                    assert_eq!(frame.len(), 16);
                    assert_eq!(frame[1], 0x7F);
                    assert_eq!(frame[4], 0x02);
                    assert_eq!(
                        MtsSingleNoteChangeMessage::decode_sysex(
                            &frame,
                            MtsDuplicatePolicy::Reject
                        ),
                        Ok(m)
                    );
                }
            }

            let banked = MtsSingleNoteChangeMessage::build(
                2,
                Some(1),
                4,
                vec![ch1],
                MtsDuplicatePolicy::Reject,
            );
            assert!(banked.is_ok());
            if let Ok(bm) = banked {
                let bytes = bm.encode_sysex();
                assert!(bytes.is_ok());
                if let Ok(frame) = bytes {
                    assert_eq!(frame.len(), 13);
                    assert_eq!(frame[4], 0x07);
                    assert_eq!(frame[5], 1);
                    assert_eq!(frame[6], 4);
                    assert_eq!(
                        MtsSingleNoteChangeMessage::decode_sysex(
                            &frame,
                            MtsDuplicatePolicy::Reject
                        ),
                        Ok(bm)
                    );
                }
            }
        }
    }
}

#[test]
fn duplicate_policy_and_program_bank_transition() {
    let w1 = MtsFrequencyWord::from_cents(6010.0);
    let w2 = MtsFrequencyWord::from_cents(6020.0);
    assert!(w1.is_ok() && w2.is_ok());
    if let (Ok(word1), Ok(word2)) = (w1, w2) {
        let c1 = MtsNoteChange::new(60, word1);
        let c2 = MtsNoteChange::new(60, word2);
        let nc = MtsNoteChange::new(62, MtsFrequencyWord::NoChange);
        assert!(c1.is_ok() && c2.is_ok() && nc.is_ok());
        if let (Ok(ch1), Ok(ch2), Ok(ch_nc)) = (c1, c2, nc) {
            let rej = MtsSingleNoteChangeMessage::build(
                0,
                Some(1),
                2,
                vec![ch1, ch2],
                MtsDuplicatePolicy::Reject,
            );
            assert!(matches!(
                rej,
                Err(MtsError::DuplicateKeyInBatch { key: 60 })
            ));

            let lww = MtsSingleNoteChangeMessage::build(
                0,
                Some(1),
                2,
                vec![ch1, ch2, ch_nc],
                MtsDuplicatePolicy::LastWriteWins,
            );
            assert!(lww.is_ok());
            if let Ok(msg) = lww {
                let mut bank = MtsProgramBank::new();
                assert!(
                    bank.insert(1, 2, MtsTuningTable::equal_temperament())
                        .is_ok()
                );
                assert_eq!(bank.program_count(), 1);
                let changed =
                    bank.apply_single_note_message(&msg, MtsDuplicatePolicy::LastWriteWins);
                assert!(changed.is_ok());
                if let Ok(set) = changed {
                    assert!(set.contains(&60));
                    assert!(!set.contains(&62));
                }
                let updated = bank.get(1, 2);
                assert!(updated.is_ok());
                if let Ok(tbl) = updated {
                    assert_eq!(tbl.get(60), Ok(word2));
                    assert!(tbl.max_deviation_cents_from_12tet() > 19.9);
                    let base = MtsTuningTable::equal_temperament();
                    let diff = base.diff(tbl);
                    assert_eq!(diff.len(), 1);
                    assert_eq!(diff[0], ch2);
                }
            }
        }
    }
}

#[test]
fn error_display_uses_chinese() {
    let err = MtsError::ChecksumMismatch {
        expected: 0x1A,
        actual: 0x2B,
    };
    let text = format!("{}", err);
    assert!(text.contains("校验和"));
    assert!(text.contains("0x1A"));
    assert!(text.contains("0x2B"));
}
