use super::{
    LoopType, PitchSpec, SampleLoop, SmplChunk, SmplError, SmpteFormat, SmpteOffset,
    audit_smpl_chunk,
};

fn build_riff_with_chunks(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    for (id, payload) in chunks {
        body.extend_from_slice(*id);
        body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        body.extend_from_slice(payload);
        if payload.len() & 1 == 1 {
            body.push(0);
        }
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn sample_smpl_chunk() -> SmplChunk {
    SmplChunk {
        manufacturer: 0x00_00_00_42,
        product: 0x00_00_01_00,
        sample_period: 20_833,
        pitch: PitchSpec {
            unity_note: 60,
            pitch_fraction: 0x4000_0000,
        },
        smpte_format: SmpteFormat::Fps25,
        smpte_offset: SmpteOffset {
            hours: -1,
            minutes: 12,
            seconds: 34,
            frames: 20,
        },
        loops: vec![
            SampleLoop {
                cue_point_id: 1,
                loop_type: LoopType::Forward,
                start: 1000,
                end: 5000,
                fraction: 0x8000_0000,
                play_count: 0,
            },
            SampleLoop {
                cue_point_id: 2,
                loop_type: LoopType::Alternating,
                start: 6000,
                end: 9000,
                fraction: 0,
                play_count: 3,
            },
        ],
        sampler_data: vec![0xAA, 0xBB, 0xCC],
    }
}

#[test]
fn roundtrip_payload_and_chunk_with_odd_padding() {
    let original = sample_smpl_chunk();
    let payload = original.encode_payload().ok();
    assert!(payload.is_some());
    let payload = match payload {
        Some(p) => p,
        None => return,
    };
    let decoded = SmplChunk::parse_payload(&payload, Some(10_000)).ok();
    assert_eq!(decoded, Some(original.clone()));

    let chunk = original.encode_chunk().ok();
    assert!(chunk.is_some());
    let chunk = match chunk {
        Some(c) => c,
        None => return,
    };
    assert_eq!(chunk.len() % 2, 0);
    let parsed_chunk = SmplChunk::parse_chunk(&chunk, Some(10_000)).ok();
    assert_eq!(parsed_chunk, Some(original));
}

#[test]
fn find_smpl_in_riff_skips_odd_length_chunks() {
    let original = sample_smpl_chunk();
    let smpl_payload = match original.encode_payload() {
        Ok(p) => p,
        Err(_) => return,
    };
    let wav = build_riff_with_chunks(&[
        (
            b"fmt ",
            &[1, 0, 1, 0, 0x80, 0xBB, 0, 0, 0, 0x77, 1, 0, 2, 0, 16, 0],
        ),
        (b"JUNK", &[1, 2, 3]),
        (b"smpl", &smpl_payload),
    ]);
    let found = SmplChunk::find_and_parse_in_riff(&wav, Some(12_000)).ok();
    assert_eq!(found, Some(Some(original)));
}

#[test]
fn find_smpl_returns_none_when_absent() {
    let wav = build_riff_with_chunks(&[(b"fmt ", &[0; 16]), (b"data", &[0; 4])]);
    let found = SmplChunk::find_and_parse_in_riff(&wav, None).ok();
    assert_eq!(found, Some(None));
}

#[test]
fn pitch_spec_cents_and_frequency_calculations() {
    let c4 = match PitchSpec::new(60, 0) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!((c4.cents_offset() - 0.0).abs() < 1e-6);
    assert!((c4.frequency_hz(440.0) - 261.625565).abs() < 1e-4);
    assert!((c4.ratio_to_target_note(72.0) - 2.0).abs() < 1e-6);

    let shifted = match PitchSpec::from_note_and_cents(60, 125.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(shifted.unity_note, 61);
    assert!((shifted.cents_offset() - 25.0).abs() < 1e-3);

    let neg = match PitchSpec::from_note_and_cents(60, -25.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(neg.unity_note, 59);
    let (nearest_note, signed_cents) = neg.signed_cents_from_nearest();
    assert_eq!(nearest_note, 60);
    assert!((signed_cents - (-25.0)).abs() < 1e-3);
}

#[test]
fn validation_rejects_bad_unity_note_and_loop_bounds() {
    let mut bad_note_payload = vec![0u8; 36];
    bad_note_payload[12..16].copy_from_slice(&128u32.to_le_bytes());
    assert_eq!(
        SmplChunk::parse_payload(&bad_note_payload, None),
        Err(SmplError::InvalidMidiUnityNote { note: 128 })
    );

    let mut bad_loop = sample_smpl_chunk();
    bad_loop.loops[0].start = 8000;
    bad_loop.loops[0].end = 4000;
    let payload = match SmplChunk::parse_payload(
        &{
            let mut raw = vec![0u8; 60];
            raw[28..32].copy_from_slice(&1u32.to_le_bytes());
            raw[36 + 8..36 + 12].copy_from_slice(&8000u32.to_le_bytes());
            raw[36 + 12..36 + 16].copy_from_slice(&4000u32.to_le_bytes());
            raw
        },
        None,
    ) {
        Ok(_) => None,
        Err(e) => Some(e),
    };
    assert_eq!(
        payload,
        Some(SmplError::InvalidLoopRange {
            index: 0,
            start: 8000,
            end: 4000
        })
    );
    assert!(bad_loop.validate(Some(10_000)).is_err());

    let out_of_bounds = sample_smpl_chunk();
    assert_eq!(
        out_of_bounds.validate(Some(5000)),
        Err(SmplError::LoopOutOfBounds {
            index: 0,
            end: 5000,
            total_frames: 5000
        })
    );
}

#[test]
fn smpte_and_loop_type_rules() {
    assert_eq!(SmpteFormat::from_raw(29), Ok(SmpteFormat::Fps29Drop));
    assert_eq!(
        SmpteFormat::from_raw(60),
        Err(SmplError::InvalidSmpteFormat { raw: 60 })
    );
    assert_eq!(
        SmpteOffset::decode(1, SmpteFormat::None),
        Err(SmplError::InvalidSmpteOffset {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 1,
        })
    );

    assert_eq!(LoopType::from_raw(1), Ok(LoopType::Alternating));
    assert!(LoopType::Alternating.is_bidirectional());
    assert_eq!(
        LoopType::from_raw(3),
        Err(SmplError::InvalidLoopType { raw: 3 })
    );
    assert_eq!(
        LoopType::from_raw(32),
        Ok(LoopType::ManufacturerSpecific(32))
    );
}

#[test]
fn audit_detects_duplicates_overlaps_and_sample_rate_drift() {
    let mut chunk = sample_smpl_chunk();
    chunk.loops[1].cue_point_id = 1;
    chunk.loops[1].start = 4000;
    chunk.loops[1].end = 7000;
    let report = audit_smpl_chunk(&chunk, Some(44_100.0), Some(10_000));
    assert!(report.is_valid);
    assert_eq!(report.duplicate_cue_ids, vec![1]);
    assert_eq!(report.overlapping_loop_pairs, vec![(0, 1)]);
    assert!(report.sample_period_drift_ppm.is_some());
    assert!(report.warnings.len() >= 3);

    let grouped = chunk.loops_by_type();
    assert_eq!(grouped.get(&0).map(Vec::len), Some(1));
    assert_eq!(grouped.get(&1).map(Vec::len), Some(1));
    assert_eq!(chunk.unique_cue_ids().len(), 1);
    assert_eq!(chunk.primary_loop().map(|l| l.is_infinite()), Some(true));
    assert_eq!(chunk.primary_loop().map(|l| l.length_frames()), Some(4001));
    assert!(
        chunk
            .primary_loop()
            .and_then(|l| l.duration_seconds(48_000.0))
            .is_some()
    );
}
