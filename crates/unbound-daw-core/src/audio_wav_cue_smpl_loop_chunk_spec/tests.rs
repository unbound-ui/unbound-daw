use super::{
    CueChunk, CuePoint, LoopDirection, RiffChunkFrame, SampleLoop, SmplChunk, SmpteFormat,
    SmpteOffset, WavCueSmplBundle, WavCueSmplError, cents_to_midi_pitch_fraction,
    midi_pitch_fraction_to_cents, period_ns_to_sample_rate_hz, sample_rate_to_period_ns,
};

#[test]
fn cue_chunk_crud_and_offset_validation_work() {
    let mut cue = CueChunk::new();
    assert!(cue.is_empty());
    assert_eq!(cue.len(), 0);

    let p1 = CuePoint::new_pcm(10, 4800);
    let p2 = CuePoint::new_pcm(2, 1200);
    assert!(cue.insert(p1.clone()).is_ok());
    assert!(cue.insert(p2.clone()).is_ok());
    assert_eq!(cue.len(), 2);
    assert!(!cue.is_empty());
    assert_eq!(cue.get(10), Some(&p1));

    let dup = cue.insert(CuePoint::new_pcm(10, 9600));
    assert_eq!(dup, Err(WavCueSmplError::DuplicateCueId { id: 10 }));

    let ordered = cue.ordered_by_sample_offset();
    assert_eq!(ordered.len(), 2);
    assert_eq!(ordered[0].id, 2);
    assert_eq!(ordered[1].id, 10);

    assert!(cue.update_offset(10, 2400, true).is_ok());
    assert_eq!(
        cue.get(10).map(|p| (p.position, p.sample_offset)),
        Some((2400, 2400))
    );

    assert!(cue.update_offset(10, 3000, false).is_ok());
    assert_eq!(
        cue.validate_all(4096, true),
        Err(WavCueSmplError::CuePositionMismatch {
            id: 10,
            position: 2400,
            sample_offset: 3000,
        })
    );
    assert!(cue.validate_all(4096, false).is_ok());

    assert_eq!(
        cue.validate_all(3000, false),
        Err(WavCueSmplError::CueSampleOffsetOutOfBounds {
            id: 10,
            offset: 3000,
            total_frames: 3000,
        })
    );

    let replaced = cue.upsert(CuePoint::new_pcm(10, 2000));
    assert!(replaced.is_some());
    assert!(cue.validate_all(4096, true).is_ok());

    let removed = cue.remove(2);
    assert_eq!(removed, Ok(p2));
    assert_eq!(
        cue.remove(99),
        Err(WavCueSmplError::CuePointNotFound { id: 99 })
    );
    assert_eq!(
        cue.update_offset(99, 100, true),
        Err(WavCueSmplError::CuePointNotFound { id: 99 })
    );
}

#[test]
fn cue_chunk_invalid_fourcc_and_roundtrip_work() {
    let bad_point = CuePoint {
        id: 1,
        position: 10,
        fcc_chunk: [0x01, 0x02, 0x03, 0x04],
        chunk_start: 0,
        block_start: 0,
        sample_offset: 10,
    };
    assert_eq!(
        bad_point.validate_against_frames(100, true),
        Err(WavCueSmplError::CueChunkIdInvalid {
            id: 1,
            fcc_chunk: [0x01, 0x02, 0x03, 0x04],
        })
    );

    let mut cue = CueChunk::new();
    assert!(cue.insert(CuePoint::new_pcm(1, 512)).is_ok());
    assert!(cue.insert(CuePoint::new_pcm(2, 2048)).is_ok());

    let encoded = match cue.encode_riff_chunk() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(encoded.len(), 8 + 4 + 2 * 24);
    assert_eq!(&encoded[0..4], b"cue ");

    let decoded = CueChunk::decode_riff_chunk(&encoded);
    assert_eq!(decoded, Ok(cue));

    let mut bad_id = encoded.clone();
    bad_id[0..4].copy_from_slice(b"junk");
    assert_eq!(
        CueChunk::decode_riff_chunk(&bad_id),
        Err(WavCueSmplError::InvalidChunkId {
            expected: *b"cue ",
            actual: *b"junk",
        })
    );

    let mut trailing = encoded.clone();
    trailing.push(0);
    assert_eq!(
        CueChunk::decode_riff_chunk(&trailing),
        Err(WavCueSmplError::TrailingBytesRemaining { remaining: 1 })
    );

    assert_eq!(
        CueChunk::decode_payload(&[1, 0]),
        Err(WavCueSmplError::TruncatedBuffer {
            expected_min: 4,
            actual: 2,
        })
    );
    assert_eq!(
        CueChunk::decode_payload(&[1, 0, 0, 0, 0, 0]),
        Err(WavCueSmplError::DeclaredSizeMismatch {
            declared: 28,
            actual: 6,
        })
    );
}

#[test]
fn smpl_pitch_smpte_and_rate_conversion_work() {
    let period_48k = sample_rate_to_period_ns(48_000);
    assert_eq!(period_48k, Ok(20_833));
    assert_eq!(
        sample_rate_to_period_ns(0),
        Err(WavCueSmplError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    let rate_back = match period_ns_to_sample_rate_hz(20_833) {
        Ok(rate) => rate,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!((rate_back - 48_000.0).abs() < 2.0);
    assert_eq!(
        period_ns_to_sample_rate_hz(0),
        Err(WavCueSmplError::InvalidSamplePeriod {
            sample_period_ns: 0,
        })
    );

    let half_semitone = match cents_to_midi_pitch_fraction(50.0) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(half_semitone, 0x8000_0000);
    assert!((midi_pitch_fraction_to_cents(half_semitone) - 50.0).abs() < 1e-6);
    assert_eq!(cents_to_midi_pitch_fraction(0.0), Ok(0));
    assert!(matches!(
        cents_to_midi_pitch_fraction(-1.0),
        Err(WavCueSmplError::InvalidPitchFractionCents { .. })
    ));
    assert!(matches!(
        cents_to_midi_pitch_fraction(100.0),
        Err(WavCueSmplError::InvalidPitchFractionCents { .. })
    ));
    assert!(matches!(
        cents_to_midi_pitch_fraction(f64::NAN),
        Err(WavCueSmplError::InvalidPitchFractionCents { .. })
    ));

    let mut smpl = match SmplChunk::new(44_100, 60) {
        Ok(chunk) => chunk,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        SmplChunk::new(44_100, 128),
        Err(WavCueSmplError::InvalidMidiUnityNote { note: 128 })
    );
    assert!(smpl.set_midi_unity_note(69).is_ok());
    assert_eq!(
        smpl.set_midi_unity_note(200),
        Err(WavCueSmplError::InvalidMidiUnityNote { note: 200 })
    );
    assert!(smpl.set_pitch_detune_cents(25.0).is_ok());
    assert!((smpl.pitch_detune_cents() - 25.0).abs() < 1e-5);

    let smpte_24 = match SmpteOffset::new(-2, 15, 30, 23, SmpteFormat::Fps24) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(smpl.set_smpte(SmpteFormat::Fps24, smpte_24).is_ok());
    assert_eq!(
        SmpteOffset::new(0, 0, 0, 24, SmpteFormat::Fps24),
        Err(WavCueSmplError::InvalidSmpteOffset {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 24,
            max_frames: 23,
        })
    );
    assert_eq!(
        SmpteOffset::new(1, 0, 0, 0, SmpteFormat::None),
        Err(WavCueSmplError::InvalidSmpteOffset {
            hours: 1,
            minutes: 0,
            seconds: 0,
            frames: 0,
            max_frames: 0,
        })
    );
    assert_eq!(SmpteFormat::from_raw(25), Ok(SmpteFormat::Fps25));
    assert_eq!(SmpteFormat::from_raw(29), Ok(SmpteFormat::Fps30Drop));
    assert_eq!(SmpteFormat::from_raw(30), Ok(SmpteFormat::Fps30));
    assert_eq!(
        SmpteFormat::from_raw(60),
        Err(WavCueSmplError::InvalidSmpteFormat { raw: 60 })
    );
}

#[test]
fn smpl_loop_crud_directions_and_bounds_work() {
    let mut smpl = match SmplChunk::new(48_000, 60) {
        Ok(chunk) => chunk,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let l_fwd = match SampleLoop::new(1, LoopDirection::Forward, 100, 500, 0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let l_pp = match SampleLoop::new(2, LoopDirection::PingPong, 600, 1200, 4) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let l_bwd = match SampleLoop::new(3, LoopDirection::Backward, 1500, 2047, 2) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(l_fwd.frame_length(), 401);
    assert!(l_fwd.is_infinite());
    assert!(!l_pp.is_infinite());

    assert_eq!(
        SampleLoop::new(9, LoopDirection::Forward, 500, 500, 0),
        Err(WavCueSmplError::InvalidLoopRange {
            id: 9,
            start_frame: 500,
            end_frame: 500,
        })
    );

    assert!(smpl.add_loop(l_fwd.clone(), Some(2048)).is_ok());
    assert!(smpl.add_loop(l_pp.clone(), Some(2048)).is_ok());
    assert!(smpl.add_loop(l_bwd.clone(), Some(2048)).is_ok());
    assert_eq!(smpl.loop_count(), 3);
    assert_eq!(smpl.get_loop(2), Some(&l_pp));
    assert_eq!(smpl.loops_by_direction(LoopDirection::Forward).len(), 1);
    assert_eq!(smpl.loops_by_direction(LoopDirection::PingPong).len(), 1);
    assert_eq!(smpl.loops_by_direction(LoopDirection::Backward).len(), 1);

    assert_eq!(
        smpl.add_loop(l_fwd.clone(), Some(2048)),
        Err(WavCueSmplError::DuplicateLoopId { id: 1 })
    );

    let oob_loop = match SampleLoop::new(4, LoopDirection::Forward, 100, 2048, 0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        smpl.add_loop(oob_loop, Some(2048)),
        Err(WavCueSmplError::LoopOutOfBounds {
            id: 4,
            start_frame: 100,
            end_frame: 2048,
            total_frames: 2048,
        })
    );

    let updated_pp = match SampleLoop::new(2, LoopDirection::PingPong, 700, 1400, 0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(smpl.update_loop(updated_pp.clone(), Some(2048)), Ok(l_pp));
    assert_eq!(smpl.get_loop(2), Some(&updated_pp));

    let missing_update = match SampleLoop::new(99, LoopDirection::Backward, 10, 20, 1) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        smpl.update_loop(missing_update, None),
        Err(WavCueSmplError::LoopNotFound { id: 99 })
    );

    assert_eq!(smpl.remove_loop(3), Ok(l_bwd));
    assert_eq!(
        smpl.remove_loop(3),
        Err(WavCueSmplError::LoopNotFound { id: 3 })
    );
    assert_eq!(smpl.loop_count(), 2);

    assert_eq!(
        LoopDirection::from_raw(99),
        Err(WavCueSmplError::UnsupportedLoopType { raw: 99 })
    );
}

#[test]
fn smpl_odd_sampler_data_even_alignment_roundtrip_works() {
    let mut smpl = match SmplChunk::new(48_000, 64) {
        Ok(chunk) => chunk,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    smpl.manufacturer = 0x43;
    smpl.product = 0x102;
    assert!(smpl.set_pitch_detune_cents(12.5).is_ok());
    let smpte = match SmpteOffset::new(1, 2, 3, 29, SmpteFormat::Fps30Drop) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(smpl.set_smpte(SmpteFormat::Fps30Drop, smpte).is_ok());
    let loop_item = match SampleLoop::new(7, LoopDirection::PingPong, 128, 1024, 3) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(smpl.add_loop(loop_item, Some(4096)).is_ok());
    smpl.sampler_data = vec![0xAA, 0xBB, 0xCC];

    let encoded = match smpl.encode_riff_chunk() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let expected_payload_len = 36 + 24 + 3;
    assert_eq!(expected_payload_len % 2, 1);
    assert_eq!(encoded.len(), 8 + expected_payload_len + 1);
    assert_eq!(encoded.len() % 2, 0);
    assert_eq!(encoded[encoded.len() - 1], 0);

    let decoded = SmplChunk::decode_riff_chunk(&encoded);
    assert_eq!(decoded, Ok(smpl));

    let mut bad_pad = encoded.clone();
    let last_idx = bad_pad.len() - 1;
    bad_pad[last_idx] = 0xFF;
    assert_eq!(
        SmplChunk::decode_riff_chunk(&bad_pad),
        Err(WavCueSmplError::InvalidPaddingByte { byte: 0xFF })
    );

    let mut bad_id = encoded.clone();
    bad_id[0..4].copy_from_slice(b"xxxx");
    assert_eq!(
        SmplChunk::decode_riff_chunk(&bad_id),
        Err(WavCueSmplError::InvalidChunkId {
            expected: *b"smpl",
            actual: *b"xxxx",
        })
    );
}

#[test]
fn bundle_and_riff_sequence_even_alignment_and_cross_checks_work() {
    let mut cue = CueChunk::new();
    assert!(cue.insert(CuePoint::new_pcm(1, 256)).is_ok());
    assert!(cue.insert(CuePoint::new_pcm(2, 1024)).is_ok());

    let mut smpl = match SmplChunk::new(96_000, 72) {
        Ok(chunk) => chunk,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let loop_one = match SampleLoop::new(1, LoopDirection::Forward, 256, 2048, 0) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(smpl.add_loop(loop_one, Some(4096)).is_ok());
    smpl.sampler_data = vec![0x42];

    let bundle = WavCueSmplBundle::new(Some(cue), Some(smpl));
    assert!(bundle.validate(4096, true, true).is_ok());

    let encoded = match bundle.encode_riff_chunks() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(encoded.len() % 2, 0);

    let odd_custom = RiffChunkFrame::new(*b"JUNK", vec![1, 2, 3]);
    assert!(odd_custom.needs_padding());
    let custom_bytes = match odd_custom.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut stream = custom_bytes;
    stream.extend_from_slice(&encoded);

    let decoded_bundle = WavCueSmplBundle::decode_riff_chunks(&stream);
    assert_eq!(decoded_bundle, Ok(bundle.clone()));

    let mut orphan_smpl = match SmplChunk::new(48_000, 60) {
        Ok(chunk) => chunk,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let orphan_loop = match SampleLoop::new(88, LoopDirection::Backward, 10, 50, 1) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(orphan_smpl.add_loop(orphan_loop, Some(100)).is_ok());
    let orphan_bundle = WavCueSmplBundle::new(bundle.cue, Some(orphan_smpl));
    assert_eq!(
        orphan_bundle.validate(4096, true, true),
        Err(WavCueSmplError::LoopCueReferenceMissing { loop_id: 88 })
    );
}

#[test]
fn all_error_messages_are_chinese_and_non_empty() {
    let errors = vec![
        WavCueSmplError::InvalidChunkId {
            expected: *b"cue ",
            actual: *b"smpl",
        },
        WavCueSmplError::TruncatedBuffer {
            expected_min: 8,
            actual: 2,
        },
        WavCueSmplError::DeclaredSizeMismatch {
            declared: 24,
            actual: 12,
        },
        WavCueSmplError::InvalidPaddingByte { byte: 1 },
        WavCueSmplError::TrailingBytesRemaining { remaining: 2 },
        WavCueSmplError::DuplicateCueId { id: 1 },
        WavCueSmplError::CuePointNotFound { id: 2 },
        WavCueSmplError::CueSampleOffsetOutOfBounds {
            id: 3,
            offset: 100,
            total_frames: 50,
        },
        WavCueSmplError::CuePositionMismatch {
            id: 4,
            position: 10,
            sample_offset: 20,
        },
        WavCueSmplError::CueChunkIdInvalid {
            id: 5,
            fcc_chunk: [0, 0, 0, 0],
        },
        WavCueSmplError::InvalidSampleRate { sample_rate_hz: 0 },
        WavCueSmplError::InvalidSamplePeriod {
            sample_period_ns: 0,
        },
        WavCueSmplError::InvalidMidiUnityNote { note: 128 },
        WavCueSmplError::InvalidPitchFractionCents { cents: 120.0 },
        WavCueSmplError::InvalidSmpteFormat { raw: 99 },
        WavCueSmplError::InvalidSmpteOffset {
            hours: 25,
            minutes: 0,
            seconds: 0,
            frames: 0,
            max_frames: 23,
        },
        WavCueSmplError::UnsupportedLoopType { raw: 7 },
        WavCueSmplError::DuplicateLoopId { id: 1 },
        WavCueSmplError::LoopNotFound { id: 2 },
        WavCueSmplError::InvalidLoopRange {
            id: 3,
            start_frame: 20,
            end_frame: 10,
        },
        WavCueSmplError::LoopOutOfBounds {
            id: 4,
            start_frame: 10,
            end_frame: 50,
            total_frames: 40,
        },
        WavCueSmplError::LoopCueReferenceMissing { loop_id: 5 },
        WavCueSmplError::LengthOverflow { actual: usize::MAX },
    ];

    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
