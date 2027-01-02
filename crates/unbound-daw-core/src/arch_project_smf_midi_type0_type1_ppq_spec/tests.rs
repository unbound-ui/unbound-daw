use super::{
    ChannelMessageKind, MetaEventKind, SmfDivision, SmfEventBody, SmfFormat, SmfHeader, SmfLimits,
    SmfSpecError, SmpteFps, audit_smf_document, bpm_to_micros_per_quarter, build_minimal_smf,
    decode_division, encode_division, micros_per_quarter_to_bpm, parse_smf, read_vlq,
    tick_duration_micros, ticks_to_seconds_with_tempo_map, write_vlq,
};

fn push_meta_eot(track: &mut Vec<u8>, delta: u32) {
    let _ = write_vlq(delta, track);
    track.extend_from_slice(&[0xFF, 0x2F, 0x00]);
}

fn push_meta_tempo(track: &mut Vec<u8>, delta: u32, micros: u32) {
    let _ = write_vlq(delta, track);
    track.extend_from_slice(&[
        0xFF,
        0x51,
        0x03,
        ((micros >> 16) & 0xFF) as u8,
        ((micros >> 8) & 0xFF) as u8,
        (micros & 0xFF) as u8,
    ]);
}

fn push_track_name(track: &mut Vec<u8>, delta: u32, name: &str) {
    let _ = write_vlq(delta, track);
    track.extend_from_slice(&[0xFF, 0x03]);
    let _ = write_vlq(name.len() as u32, track);
    track.extend_from_slice(name.as_bytes());
}

#[test]
fn division_roundtrip_ppq_and_smpte() {
    let ppq = SmfDivision::MetricalPpq(480);
    let raw_ppq = encode_division(ppq).ok().unwrap_or(0);
    assert_eq!(decode_division(raw_ppq), Ok(ppq));

    let smpte = SmfDivision::Smpte {
        fps: SmpteFps::Fps29DropFrame,
        ticks_per_frame: 40,
    };
    let raw_smpte = encode_division(smpte).ok().unwrap_or(0);
    assert_eq!(decode_division(raw_smpte), Ok(smpte));

    assert_eq!(decode_division(0), Err(SmfSpecError::ZeroPpqDivision));
    assert_eq!(
        decode_division(0xE028),
        Err(SmfSpecError::InvalidSmpteFps(-32))
    );
    assert_eq!(
        decode_division(0xE200),
        Err(SmfSpecError::ZeroSmpteTicksPerFrame)
    );
}

#[test]
fn vlq_codec_roundtrip_and_overflow() {
    let samples = [0u32, 0x7F, 0x80, 0x3FFF, 0x4000, 0x0FFF_FFFF];
    for value in samples {
        let mut buf = Vec::new();
        assert!(write_vlq(value, &mut buf).is_ok());
        let mut cursor = 0usize;
        assert_eq!(read_vlq(&buf, &mut cursor), Ok(value));
        assert_eq!(cursor, buf.len());
    }
    let mut bad = Vec::new();
    assert!(matches!(
        write_vlq(0x1000_0000, &mut bad),
        Err(SmfSpecError::VlqValueOverflow(_))
    ));
    let mut cursor = 0usize;
    assert!(matches!(
        read_vlq(&[0x81, 0x80, 0x80, 0x80, 0x00], &mut cursor),
        Err(SmfSpecError::InvalidVlq { .. })
    ));
}

#[test]
fn type0_running_status_and_tempo_conversion() {
    let mut track = Vec::new();
    push_meta_tempo(&mut track, 0, 500_000);
    track.extend_from_slice(&[0x00, 0x90, 60, 100]);
    track.extend_from_slice(&[0x78, 64, 96]);
    track.extend_from_slice(&[0x78, 60, 0]);
    push_meta_eot(&mut track, 0);

    let header = SmfHeader {
        format: SmfFormat::Type0SingleTrack,
        track_count: 1,
        division: SmfDivision::MetricalPpq(480),
    };
    let bytes = build_minimal_smf(&header, &[track])
        .ok()
        .unwrap_or_default();
    let doc = parse_smf(&bytes, &SmfLimits::default()).ok();
    assert!(doc.is_some());
    let Some(doc) = doc else {
        return;
    };
    assert_eq!(doc.tracks.len(), 1);
    assert_eq!(doc.tracks[0].summary.running_status_count, 2);
    assert_eq!(doc.channel_histogram.get(&0), Some(&3));
    assert!(matches!(
        doc.tracks[0].events[2].body,
        SmfEventBody::Channel {
            kind: ChannelMessageKind::NoteOn,
            channel: 0,
            data1: 64,
            data2: Some(96),
            used_running_status: true,
        }
    ));

    let report = audit_smf_document(&doc);
    assert_eq!(report.total_running_status_events, 2);
    assert!(report.all_tracks_terminated);
    assert!(report.tempo_map_sorted);

    let sec = ticks_to_seconds_with_tempo_map(&doc, 480)
        .ok()
        .unwrap_or(0.0);
    assert!((sec - 0.5).abs() < 1e-6);
    let bpm = micros_per_quarter_to_bpm(500_000).ok().unwrap_or(0.0);
    assert!((bpm - 120.0).abs() < 1e-6);
    assert_eq!(bpm_to_micros_per_quarter(120.0), Ok(500_000));
}

#[test]
fn type1_multitrack_tempo_map_and_time_signature() {
    let mut conductor = Vec::new();
    push_track_name(&mut conductor, 0, "Conductor");
    push_meta_tempo(&mut conductor, 0, 500_000);
    conductor.extend_from_slice(&[0x00, 0xFF, 0x58, 0x04, 4, 2, 24, 8]);
    push_meta_tempo(&mut conductor, 480, 250_000);
    push_meta_eot(&mut conductor, 0);

    let mut lead = Vec::new();
    push_track_name(&mut lead, 0, "Lead");
    lead.extend_from_slice(&[0x00, 0xC1, 12]);
    lead.extend_from_slice(&[0x00, 0x91, 67, 110]);
    lead.extend_from_slice(&[0x00, 0xF0, 0x02, 0x7E, 0x7F]);
    lead.extend_from_slice(&[0x00, 0x91, 67, 0]);
    push_meta_eot(&mut lead, 0);

    let header = SmfHeader {
        format: SmfFormat::Type1MultiSync,
        track_count: 2,
        division: SmfDivision::MetricalPpq(480),
    };
    let bytes = build_minimal_smf(&header, &[conductor, lead])
        .ok()
        .unwrap_or_default();
    let doc = parse_smf(&bytes, &SmfLimits::default()).ok();
    assert!(doc.is_some());
    let Some(doc) = doc else {
        return;
    };
    assert_eq!(doc.tempo_map.get(&0), Some(&500_000));
    assert_eq!(doc.tempo_map.get(&480), Some(&250_000));
    let elapsed = ticks_to_seconds_with_tempo_map(&doc, 960)
        .ok()
        .unwrap_or(0.0);
    assert!((elapsed - 0.75).abs() < 1e-6);

    assert!(matches!(
        doc.tracks[0].events[2].body,
        SmfEventBody::Meta(MetaEventKind::TimeSignature {
            numerator: 4,
            denominator: 4,
            clocks_per_click: 24,
            thirty_seconds_per_quarter: 8,
        })
    ));
}

#[test]
fn sysex_clears_running_status_and_rejects_uninitialized() {
    let mut bad_track = Vec::new();
    bad_track.extend_from_slice(&[0x00, 0x90, 60, 100]);
    bad_track.extend_from_slice(&[0x00, 0xF0, 0x01, 0xF7]);
    bad_track.extend_from_slice(&[0x00, 64, 80]);
    push_meta_eot(&mut bad_track, 0);

    let header = SmfHeader {
        format: SmfFormat::Type0SingleTrack,
        track_count: 1,
        division: SmfDivision::MetricalPpq(480),
    };
    let bytes = build_minimal_smf(&header, &[bad_track])
        .ok()
        .unwrap_or_default();
    assert!(matches!(
        parse_smf(&bytes, &SmfLimits::default()),
        Err(SmfSpecError::InvalidRunningStatus { track_index: 0, .. })
    ));
}

#[test]
fn rejects_tempo_outside_conductor_and_invalid_meta() {
    let mut conductor = Vec::new();
    push_meta_eot(&mut conductor, 0);
    let mut second = Vec::new();
    push_meta_tempo(&mut second, 0, 500_000);
    push_meta_eot(&mut second, 0);
    let header = SmfHeader {
        format: SmfFormat::Type1MultiSync,
        track_count: 2,
        division: SmfDivision::MetricalPpq(480),
    };
    let bytes = build_minimal_smf(&header, &[conductor, second])
        .ok()
        .unwrap_or_default();
    assert_eq!(
        parse_smf(&bytes, &SmfLimits::default()),
        Err(SmfSpecError::TempoEventNotInConductorTrack { track_index: 1 })
    );

    let mut zero_tempo = Vec::new();
    push_meta_tempo(&mut zero_tempo, 0, 0);
    push_meta_eot(&mut zero_tempo, 0);
    let header0 = SmfHeader {
        format: SmfFormat::Type0SingleTrack,
        track_count: 1,
        division: SmfDivision::MetricalPpq(480),
    };
    let bytes0 = build_minimal_smf(&header0, &[zero_tempo])
        .ok()
        .unwrap_or_default();
    assert_eq!(
        parse_smf(&bytes0, &SmfLimits::default()),
        Err(SmfSpecError::ZeroTempoMicros { track_index: 0 })
    );
}

#[test]
fn smpte_tick_duration_and_missing_eot() {
    let div = SmfDivision::Smpte {
        fps: SmpteFps::Fps25,
        ticks_per_frame: 40,
    };
    let us = tick_duration_micros(div, 500_000).ok().unwrap_or(0.0);
    assert!((us - 1_000.0).abs() < 1e-6);

    let mut no_eot = Vec::new();
    no_eot.extend_from_slice(&[0x00, 0x90, 60, 100]);
    let header = SmfHeader {
        format: SmfFormat::Type0SingleTrack,
        track_count: 1,
        division: div,
    };
    let bytes = build_minimal_smf(&header, &[no_eot])
        .ok()
        .unwrap_or_default();
    assert_eq!(
        parse_smf(&bytes, &SmfLimits::default()),
        Err(SmfSpecError::MissingEndOfTrack { track_index: 0 })
    );
}
