use super::{
    Aes3Error, Aes3Session, AudioWordLength, BmcDecoder, BmcDiagnosticKind, BmcEncoder,
    ChannelStatusBlock, ChannelStatusWordLength, EmphasisMode, Preamble, SampleRateCode, Subframe,
};

fn build_sample_cs_bytes(fs_bits: u8, emphasis_bits: u8, word_len_bits: u8) -> [u8; 24] {
    let mut bytes = [0u8; 24];
    bytes[0] = 0x01 | ((emphasis_bits & 0x07) << 2) | ((fs_bits & 0x03) << 6);
    bytes[2] = word_len_bits & 0x3F;
    bytes[6..10].copy_from_slice(b"DAW1");
    bytes[10..14].copy_from_slice(b"OUT1");
    bytes[14..18].copy_from_slice(&0x0001_2345u32.to_le_bytes());
    bytes[18..22].copy_from_slice(&0x000A_BCDEu32.to_le_bytes());
    ChannelStatusBlock::with_updated_crcc(bytes)
}

#[test]
fn subframe_roundtrip_24bit_and_20bit() {
    let sf24 = Subframe::new(
        Preamble::Z,
        0,
        -123_456,
        AudioWordLength::Bits24,
        false,
        true,
        true,
    );
    assert!(sf24.is_ok());
    if let Ok(sf) = sf24 {
        let encoded = sf.encode_u32();
        assert!(encoded.is_ok());
        if let Ok(word) = encoded {
            let decoded = Subframe::decode_u32(word, AudioWordLength::Bits24);
            assert_eq!(decoded, Ok(sf));
        }
    }

    let sf20 = Subframe::new(
        Preamble::X,
        0x0A,
        250_000,
        AudioWordLength::Bits20,
        true,
        false,
        true,
    );
    assert!(sf20.is_ok());
    if let Ok(sf) = sf20 {
        let encoded = sf.encode_u32();
        assert!(encoded.is_ok());
        if let Ok(word) = encoded {
            let decoded = Subframe::decode_u32(word, AudioWordLength::Bits20);
            assert_eq!(decoded, Ok(sf));
        }
    }
}

#[test]
fn subframe_validation_and_parity_detection() {
    let bad_aux = Subframe::new(
        Preamble::Y,
        0x10,
        0,
        AudioWordLength::Bits20,
        false,
        false,
        false,
    );
    assert!(matches!(
        bad_aux,
        Err(Aes3Error::AuxDataOutOfRange { aux: 0x10 })
    ));

    let bad_sample = Subframe::new(
        Preamble::X,
        0,
        1 << 20,
        AudioWordLength::Bits20,
        false,
        false,
        false,
    );
    assert!(matches!(
        bad_sample,
        Err(Aes3Error::AudioSampleOutOfRange { bits: 20, .. })
    ));

    let ok_sf = Subframe::new(
        Preamble::Z,
        0,
        42,
        AudioWordLength::Bits24,
        false,
        false,
        false,
    );
    if let Ok(sf) = ok_sf
        && let Ok(word) = sf.encode_u32()
    {
        let flipped = word ^ (1 << 31);
        let err = Subframe::decode_u32(flipped, AudioWordLength::Bits24);
        assert!(matches!(err, Err(Aes3Error::ParityMismatch { .. })));
    }
}

#[test]
fn preamble_polarity_and_bmc_balance() {
    for preamble in [Preamble::X, Preamble::Y, Preamble::Z] {
        let p0 = preamble.to_bmc_pattern(false);
        let p1 = preamble.to_bmc_pattern(true);
        assert_eq!(p0.count_ones(), 4);
        assert_eq!(p1.count_ones(), 4);
        assert_eq!(p0 ^ p1, 0xFF);
        assert_eq!(Preamble::from_bmc_pattern(p0, false), Ok(preamble));
        assert_eq!(Preamble::from_bmc_pattern(p1, true), Ok(preamble));
    }
    let invalid = Preamble::from_bmc_pattern(0xAA, false);
    assert!(matches!(
        invalid,
        Err(Aes3Error::InvalidPreamblePattern { pattern: 0xAA })
    ));
}

#[test]
fn channel_status_block_parse_and_crcc_check() {
    let raw = build_sample_cs_bytes(0b01, 0b110, 0b01_0111);
    let parsed = ChannelStatusBlock::from_bytes(&raw);
    assert!(parsed.is_ok());
    if let Ok(block) = parsed {
        assert!(block.professional);
        assert!(!block.non_audio);
        assert_eq!(block.sample_rate, SampleRateCode::Khz48);
        assert_eq!(block.emphasis, EmphasisMode::Microseconds50_15);
        assert_eq!(block.word_length, ChannelStatusWordLength::Bits24);
        assert_eq!(block.origin_label, "DAW1");
        assert_eq!(block.destination_label, "OUT1");
        assert_eq!(block.local_sample_address, 0x0001_2345);
        assert_eq!(block.time_of_day_address, 0x000A_BCDE);
        assert!(block.crcc_valid);
        assert_eq!(block.verify_crcc(), Ok(()));

        let bits = block.to_subframe_bits();
        let rebuilt = ChannelStatusBlock::from_subframe_bits(&bits);
        assert_eq!(rebuilt, Ok(block));
    }

    let mut corrupted = raw;
    corrupted[23] ^= 0x55;
    let bad = ChannelStatusBlock::from_bytes(&corrupted);
    assert!(bad.is_ok());
    if let Ok(block) = bad {
        assert!(!block.crcc_valid);
        assert!(matches!(
            block.verify_crcc(),
            Err(Aes3Error::CrccMismatch { .. })
        ));
    }
}

#[test]
fn bmc_stream_encode_decode_and_violation_detection() {
    let mut subframes = Vec::new();
    let specs = [
        (Preamble::Z, 100i32, true),
        (Preamble::Y, -200i32, false),
        (Preamble::X, 300i32, false),
        (Preamble::Y, -400i32, true),
    ];
    for (p, s, c) in specs {
        if let Ok(sf) = Subframe::new(p, 0, s, AudioWordLength::Bits24, false, false, c) {
            subframes.push(sf);
        }
    }
    assert_eq!(subframes.len(), 4);

    let mut encoder = BmcEncoder::new();
    let encoded = encoder.encode_stream(&subframes);
    assert!(encoded.is_ok());
    if let Ok(cells) = encoded {
        assert_eq!(cells.len(), 4 * 64);
        let violations = BmcDecoder::detect_preamble_violations(&cells);
        assert!(violations.is_empty());

        let mut decoder = BmcDecoder::new();
        let decoded = decoder.decode_stream(&cells, AudioWordLength::Bits24);
        assert_eq!(decoded, Ok(subframes));
        assert!(decoder.in_sync);
        assert_eq!(decoder.preamble_violations, 0);
        assert_eq!(decoder.parity_errors, 0);

        let mut damaged = cells;
        damaged[20] = damaged[19];
        damaged[21] = damaged[19];
        let found = BmcDecoder::detect_preamble_violations(&damaged);
        assert!(!found.is_empty());
        assert_eq!(found[0].kind, BmcDiagnosticKind::PreambleViolation);

        let mut bad_decoder = BmcDecoder::new();
        let err = bad_decoder.decode_stream(&damaged, AudioWordLength::Bits24);
        assert!(err.is_err());
        assert!(!bad_decoder.in_sync);
        assert!(bad_decoder.preamble_violations >= 1);
    }
}

#[test]
fn session_snapshot_determinism_with_full_192_frame_block() {
    let raw = build_sample_cs_bytes(0b10, 0b000, 0b00_1111);
    let block = ChannelStatusBlock::from_bytes(&raw);
    assert!(block.is_ok());
    if let Ok(cs) = block {
        let bits = cs.to_subframe_bits();
        let mut s1 = Aes3Session::new();
        let mut s2 = Aes3Session::new();
        for (frame_idx, &c_bit) in bits.iter().enumerate() {
            let p_a = if frame_idx == 0 {
                Preamble::Z
            } else {
                Preamble::X
            };
            if let (Ok(a), Ok(b)) = (
                Subframe::new(
                    p_a,
                    0,
                    frame_idx as i32,
                    AudioWordLength::Bits20,
                    false,
                    false,
                    c_bit,
                ),
                Subframe::new(
                    Preamble::Y,
                    0,
                    -(frame_idx as i32),
                    AudioWordLength::Bits20,
                    false,
                    false,
                    c_bit,
                ),
            ) {
                s1.ingest_subframe(&a);
                s1.ingest_subframe(&b);
                s2.ingest_subframe(&a);
                s2.ingest_subframe(&b);
            }
        }
        let snap1 = s1.snapshot();
        let snap2 = s2.snapshot();
        assert_eq!(snap1, snap2);
        assert_eq!(snap1.total_subframes, 384);
        assert_eq!(snap1.crcc_valid, Some(true));
        assert_eq!(snap1.sample_rate_label, "44.1 kHz");
        assert_eq!(snap1.preamble_counts.get("Z"), Some(&1));
        assert_eq!(snap1.preamble_counts.get("X"), Some(&191));
        assert_eq!(snap1.preamble_counts.get("Y"), Some(&192));
        assert_eq!(snap1.canonical_digest.len(), 16);
    }
}
