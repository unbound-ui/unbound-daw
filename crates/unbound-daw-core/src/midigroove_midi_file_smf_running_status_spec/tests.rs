use super::*;

fn build_track(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn build_header(format: u16, tracks: u16, division: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(14);
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6_u32.to_be_bytes());
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(&tracks.to_be_bytes());
    out.extend_from_slice(&division.to_be_bytes());
    out
}

#[test]
fn vlq_roundtrip_boundaries() -> Result<(), SmfSpecError> {
    let samples = [
        (0_u32, vec![0x00]),
        (0x7F, vec![0x7F]),
        (0x80, vec![0x81, 0x00]),
        (0x3FFF, vec![0xFF, 0x7F]),
        (0x4000, vec![0x81, 0x80, 0x00]),
        (0x001F_FFFF, vec![0xFF, 0xFF, 0x7F]),
        (0x0020_0000, vec![0x81, 0x80, 0x80, 0x00]),
        (0x0FFF_FFFF, vec![0xFF, 0xFF, 0xFF, 0x7F]),
    ];
    for (value, expected) in samples {
        let encoded = encode_vlq(value)?;
        assert_eq!(encoded, expected);
        let decoded = decode_vlq(&encoded, 0)?;
        assert_eq!(decoded.value, value);
        assert_eq!(decoded.bytes_consumed, expected.len());
    }
    Ok(())
}

#[test]
fn vlq_rejects_too_long_and_overflow() {
    let too_long = [0x81, 0x80, 0x80, 0x80, 0x00];
    assert_eq!(
        decode_vlq(&too_long, 0),
        Err(SmfSpecError::VlqTooLong {
            offset: 0,
            bytes: 4
        })
    );
    assert_eq!(
        encode_vlq(0x1000_0000),
        Err(SmfSpecError::VlqEncodeOverflow { value: 0x1000_0000 })
    );
    assert_eq!(
        decode_vlq(&[0x81], 0),
        Err(SmfSpecError::UnexpectedEof {
            context: "变长数量",
            offset: 1
        })
    );
}

#[test]
fn parse_type0_with_running_status_and_meta() -> Result<(), SmfSpecError> {
    let mut smf = build_header(0, 1, 960);
    let payload = [
        0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, 0x00, 0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08,
        0x00, 0xFF, 0x59, 0x02, 0x00, 0x00, 0x00, 0x90, 60, 100, 0x60, 64, 96, 0x81, 0x00, 60, 0,
        0x60, 64, 0, 0x00, 0xFF, 0x2F, 0x00,
    ];
    smf.extend_from_slice(&build_track(&payload));

    let parsed = parse_smf(&smf)?;
    assert_eq!(parsed.header.format, SmfFormat::Type0);
    assert_eq!(parsed.header.track_count, 1);
    assert_eq!(parsed.header.division, SmfDivision::TicksPerQuarter(960));
    assert_eq!(parsed.tracks.len(), 1);

    let track = &parsed.tracks[0];
    assert_eq!(track.summary.running_status_hits, 3);
    assert_eq!(track.summary.tempo_changes, 1);
    assert_eq!(track.summary.time_signature_changes, 1);
    assert_eq!(track.summary.key_signature_changes, 1);
    assert_eq!(track.summary.active_notes_remaining, 0);
    assert!(track.summary.has_end_of_track);
    assert_eq!(track.summary.total_ticks, 96 + 128 + 96);
    assert!(track.summary.channels_used.contains(&0));
    Ok(())
}

#[test]
fn parse_type1_multitrack_and_smpte_header() -> Result<(), SmfSpecError> {
    let raw_smpte = (((-25_i8) as u8 as u16) << 8) | 40_u16;
    let mut smf = build_header(1, 2, raw_smpte);
    let tempo_track = [
        0x00, 0xFF, 0x03, 0x05, b'T', b'e', b'm', b'p', b'o', 0x00, 0xFF, 0x51, 0x03, 0x09, 0x27,
        0xC0, 0x00, 0xFF, 0x2F, 0x00,
    ];
    let note_track = [
        0x00, 0x91, 67, 110, 0x78, 0x81, 67, 0, 0x00, 0xFF, 0x2F, 0x00,
    ];
    smf.extend_from_slice(&build_track(&tempo_track));
    smf.extend_from_slice(&build_track(&note_track));

    let parsed = parse_smf(&smf)?;
    assert_eq!(parsed.header.format, SmfFormat::Type1);
    assert_eq!(
        parsed.header.division,
        SmfDivision::Smpte {
            frames_per_second: -25,
            ticks_per_frame: 40
        }
    );
    assert_eq!(parsed.tracks.len(), 2);
    assert!(parsed.tracks[1].summary.channels_used.contains(&1));
    assert_eq!(parsed.tracks[1].summary.active_notes_remaining, 0);
    Ok(())
}

#[test]
fn running_status_cleared_by_meta_and_sysex() {
    let payload_after_meta = [
        0x00, 0x90, 60, 100, 0x00, 0xFF, 0x01, 0x01, b'A', 0x10, 64, 90, 0x00, 0xFF, 0x2F, 0x00,
    ];
    let track_bytes = build_track(&payload_after_meta);
    assert_eq!(
        parse_track_chunk(&track_bytes, 0, 0),
        Err(SmfSpecError::MissingRunningStatus {
            offset: 8 + 10,
            data_byte: 64
        })
    );

    let payload_after_sysex = [
        0x00, 0x90, 60, 100, 0x00, 0xF0, 0x02, 0x7E, 0xF7, 0x10, 64, 90, 0x00, 0xFF, 0x2F, 0x00,
    ];
    let sysex_track = build_track(&payload_after_sysex);
    assert_eq!(
        parse_track_chunk(&sysex_track, 0, 0),
        Err(SmfSpecError::MissingRunningStatus {
            offset: 8 + 10,
            data_byte: 64
        })
    );
}

#[test]
fn reject_invalid_header_constraints() {
    assert_eq!(
        parse_header(&build_header(2, 1, 480)),
        Err(SmfSpecError::UnsupportedFormat { format: 2 })
    );
    assert_eq!(
        parse_header(&build_header(0, 2, 480)),
        Err(SmfSpecError::InvalidTrackCountForFormat0 { tracks: 2 })
    );
    assert_eq!(
        parse_header(&build_header(1, 0, 480)),
        Err(SmfSpecError::ZeroTrackCount)
    );
    assert_eq!(
        parse_header(&build_header(1, 1, 0)),
        Err(SmfSpecError::InvalidDivision { raw: 0 })
    );
}

#[test]
fn reject_invalid_meta_and_end_of_track_violations() {
    let missing_eot = build_track(&[0x00, 0x90, 60, 100]);
    assert_eq!(
        parse_track_chunk(&missing_eot, 0, 0),
        Err(SmfSpecError::MissingEndOfTrack { track_index: 0 })
    );

    let trailing_after_eot = build_track(&[0x00, 0xFF, 0x2F, 0x00, 0x00, 0x90, 60, 100]);
    assert_eq!(
        parse_track_chunk(&trailing_after_eot, 0, 0),
        Err(SmfSpecError::EventsAfterEndOfTrack {
            track_index: 0,
            offset: 12
        })
    );

    let zero_tempo = build_track(&[
        0x00, 0xFF, 0x51, 0x03, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x2F, 0x00,
    ]);
    assert_eq!(
        parse_track_chunk(&zero_tempo, 0, 0),
        Err(SmfSpecError::TempoOutOfRange {
            micros_per_quarter: 0
        })
    );

    let bad_timesig = build_track(&[
        0x00, 0xFF, 0x58, 0x04, 0x00, 0x02, 0x18, 0x08, 0x00, 0xFF, 0x2F, 0x00,
    ]);
    assert_eq!(
        parse_track_chunk(&bad_timesig, 0, 0),
        Err(SmfSpecError::InvalidTimeSignature {
            numerator: 0,
            denominator_power: 2
        })
    );

    let bad_keysig = build_track(&[0x00, 0xFF, 0x59, 0x02, 0x08, 0x00, 0x00, 0xFF, 0x2F, 0x00]);
    assert_eq!(
        parse_track_chunk(&bad_keysig, 0, 0),
        Err(SmfSpecError::InvalidKeySignature {
            sharps_flats: 8,
            mode: 0
        })
    );
}
