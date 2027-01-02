use super::*;

fn make_ul(b4: u8, b5: u8, b6: u8, b13: u8, b14: u8, b15: u8) -> UniversalLabel {
    UniversalLabel([
        0x06, 0x0E, 0x2B, 0x34, b4, b5, b6, 0x01, 0x0D, 0x01, 0x03, 0x01, 0x01, b13, b14, b15,
    ])
}

fn make_op1a_ul() -> UniversalLabel {
    UniversalLabel([
        0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x01, 0x01, 0x09,
        0x00,
    ])
}

fn make_partition_bytes(
    kag_size: u32,
    this_partition: u64,
    previous_partition: u64,
    footer_partition: u64,
    body_sid: u32,
    index_sid: u32,
    op_ul: &UniversalLabel,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(104);
    buf.extend_from_slice(&1u16.to_be_bytes());
    buf.extend_from_slice(&3u16.to_be_bytes());
    buf.extend_from_slice(&kag_size.to_be_bytes());
    buf.extend_from_slice(&this_partition.to_be_bytes());
    buf.extend_from_slice(&previous_partition.to_be_bytes());
    buf.extend_from_slice(&footer_partition.to_be_bytes());
    buf.extend_from_slice(&256u64.to_be_bytes());
    buf.extend_from_slice(&0u64.to_be_bytes());
    buf.extend_from_slice(&index_sid.to_be_bytes());
    buf.extend_from_slice(&0u64.to_be_bytes());
    buf.extend_from_slice(&body_sid.to_be_bytes());
    buf.extend_from_slice(op_ul.bytes());
    buf.extend_from_slice(&1u32.to_be_bytes());
    buf.extend_from_slice(&16u32.to_be_bytes());
    buf.extend_from_slice(make_ul(0x01, 0x02, 0x01, 0x16, 0x01, 0x00).bytes());
    buf
}

#[test]
fn ber_length_roundtrip_and_rejection() -> Result<(), MxfOp1aSpecError> {
    let short = encode_ber_length(42, 0)?;
    assert_eq!(short, vec![42]);
    assert_eq!(decode_ber_length(&short)?, (42, 1));

    let fixed4 = encode_ber_length(0x1234, 4)?;
    assert_eq!(fixed4.len(), 5);
    assert_eq!(fixed4[0], 0x84);
    assert_eq!(decode_ber_length(&fixed4)?, (0x1234, 5));

    assert!(decode_ber_length(&[0x80]).is_err());
    assert!(decode_ber_length(&[0x89, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(decode_ber_length(&[0x82, 0x01]).is_err());
    Ok(())
}

#[test]
fn parse_klv_stream_classifies_categories() -> Result<(), MxfOp1aSpecError> {
    let header_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x02, 0x04);
    let fill_key = make_ul(0x01, 0x01, 0x01, 0x01, 0x00, 0x00);
    let op_ul = make_op1a_ul();
    let header_val = make_partition_bytes(512, 0, 0, 4096, 1, 2, &op_ul);
    let header_len = encode_ber_length(header_val.len() as u64, 4)?;

    let mut stream = Vec::new();
    stream.extend_from_slice(header_key.bytes());
    stream.extend_from_slice(&header_len);
    stream.extend_from_slice(&header_val);
    stream.extend_from_slice(fill_key.bytes());
    stream.extend_from_slice(&encode_ber_length(8, 0)?);
    stream.extend_from_slice(&[0u8; 8]);

    let triplets = parse_klv_stream(&stream, default_max_triplets())?;
    assert_eq!(triplets.len(), 2);
    assert_eq!(triplets[0].category, LabelCategory::PartitionPack);
    assert_eq!(triplets[1].category, LabelCategory::KlvFill);
    assert_eq!(triplets[1].value_length, 8);
    assert_eq!(triplets[0].category.display_name(), "分区包");

    let err = parse_klv_stream(&stream, 1);
    assert!(matches!(
        err,
        Err(MxfOp1aSpecError::TooManyTriplets { limit: 1 })
    ));
    Ok(())
}

#[test]
fn partition_chain_validation_accepts_valid_op1a() -> Result<(), MxfOp1aSpecError> {
    let op_ul = make_op1a_ul();
    let header_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x02, 0x04);
    let body_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x03, 0x04);
    let footer_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x04, 0x04);

    let p0 = parse_partition_pack(
        header_key,
        &make_partition_bytes(512, 0, 0, 4096, 1, 2, &op_ul),
    )?;
    let p1 = parse_partition_pack(
        body_key,
        &make_partition_bytes(512, 2048, 0, 4096, 1, 0, &op_ul),
    )?;
    let p2 = parse_partition_pack(
        footer_key,
        &make_partition_bytes(512, 4096, 2048, 4096, 0, 2, &op_ul),
    )?;

    validate_partition_chain(&[p0, p1, p2])?;
    Ok(())
}

#[test]
fn partition_chain_rejects_broken_links_and_non_op1a() -> Result<(), MxfOp1aSpecError> {
    let op_ul = make_op1a_ul();
    let header_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x02, 0x04);
    let footer_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x04, 0x04);

    let p0 = parse_partition_pack(
        header_key,
        &make_partition_bytes(512, 0, 0, 4096, 1, 2, &op_ul),
    )?;
    let bad_prev = parse_partition_pack(
        footer_key,
        &make_partition_bytes(512, 4096, 512, 4096, 0, 2, &op_ul),
    )?;
    assert!(matches!(
        validate_partition_chain(&[p0.clone(), bad_prev]),
        Err(MxfOp1aSpecError::PartitionChainBroken { .. })
    ));

    let op_atom_ul = UniversalLabel([
        0x06, 0x0E, 0x2B, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0D, 0x01, 0x02, 0x01, 0x10, 0x00, 0x00,
        0x00,
    ]);
    let atom_part = parse_partition_pack(
        header_key,
        &make_partition_bytes(512, 0, 0, 0, 1, 0, &op_atom_ul),
    )?;
    assert!(matches!(
        validate_partition_chain(&[atom_part]),
        Err(MxfOp1aSpecError::UnsupportedOperationalPattern { .. })
    ));

    let bad_kag = parse_partition_pack(
        footer_key,
        &make_partition_bytes(512, 4095, 0, 4095, 0, 2, &op_ul),
    )?;
    assert!(matches!(
        validate_partition_chain(&[p0, bad_kag]),
        Err(MxfOp1aSpecError::InvalidPartitionPack { .. })
    ));
    Ok(())
}

#[test]
fn timecode_drop_frame_and_non_drop_roundtrip() -> Result<(), MxfOp1aSpecError> {
    let ndf_tc = SmpteTimecode {
        hours: 1,
        minutes: 2,
        seconds: 3,
        frames: 24,
        drop_frame: false,
    };
    let ndf_frames = timecode_to_frame_count(ndf_tc, TimecodeRate::Fps25)?;
    assert_eq!(
        frame_count_to_timecode(ndf_frames, TimecodeRate::Fps25)?,
        ndf_tc
    );
    assert_eq!(ndf_tc.format_smpte(), "01:02:03:24");

    let df_before = SmpteTimecode {
        hours: 0,
        minutes: 0,
        seconds: 59,
        frames: 29,
        drop_frame: true,
    };
    let df_after = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        drop_frame: true,
    };
    let f_before = timecode_to_frame_count(df_before, TimecodeRate::Fps29_97DropFrame)?;
    let f_after = timecode_to_frame_count(df_after, TimecodeRate::Fps29_97DropFrame)?;
    assert_eq!(f_after, f_before + 1);
    assert_eq!(
        frame_count_to_timecode(f_after, TimecodeRate::Fps29_97DropFrame)?,
        df_after
    );
    assert_eq!(df_after.format_smpte(), "00:01:00;02");

    let invalid_df = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        drop_frame: true,
    };
    assert!(matches!(
        timecode_to_frame_count(invalid_df, TimecodeRate::Fps29_97DropFrame),
        Err(MxfOp1aSpecError::InvalidTimecode { .. })
    ));

    let tenth_min_df = SmpteTimecode {
        hours: 0,
        minutes: 10,
        seconds: 0,
        frames: 0,
        drop_frame: true,
    };
    let f_tenth = timecode_to_frame_count(tenth_min_df, TimecodeRate::Fps29_97DropFrame)?;
    assert_eq!(
        frame_count_to_timecode(f_tenth, TimecodeRate::Fps29_97DropFrame)?,
        tenth_min_df
    );
    Ok(())
}

#[test]
fn rip_index_and_package_audit_work_end_to_end() -> Result<(), MxfOp1aSpecError> {
    let op_ul = make_op1a_ul();
    let header_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x02, 0x04);
    let footer_key = make_ul(0x02, 0x05, 0x01, 0x02, 0x04, 0x04);

    let mut rip_bytes = Vec::new();
    rip_bytes.extend_from_slice(&1u32.to_be_bytes());
    rip_bytes.extend_from_slice(&0u64.to_be_bytes());
    rip_bytes.extend_from_slice(&0u32.to_be_bytes());
    rip_bytes.extend_from_slice(&4096u64.to_be_bytes());
    rip_bytes.extend_from_slice(&48u32.to_be_bytes());
    let rip = parse_random_index_pack(&rip_bytes)?;
    assert_eq!(rip.entries.len(), 2);

    let mut pkg = MxfOp1aPackage::new();
    pkg.partitions.push(parse_partition_pack(
        header_key,
        &make_partition_bytes(512, 0, 0, 4096, 1, 2, &op_ul),
    )?);
    pkg.partitions.push(parse_partition_pack(
        footer_key,
        &make_partition_bytes(512, 4096, 0, 4096, 0, 2, &op_ul),
    )?);
    pkg.rip = Some(rip);

    let seg = IndexTableSegment {
        index_sid: 2,
        body_sid: 1,
        edit_rate: Rational::new(25, 1)?,
        index_start_position: 0,
        index_duration: 100,
        edit_unit_byte_count: 11520,
        entries: Vec::new(),
    };
    assert_eq!(seg.resolve_edit_unit_offset(10)?, 115200);
    pkg.add_index_segment(seg)?;

    let audio = AudioEssenceTrack {
        track_id: 1,
        track_number: 0x16010101,
        body_sid: 1,
        coding: AudioEssenceCoding::PcmLittleEndian,
        wrapping: WrappingKind::FrameWrapped,
        sample_rate: Rational::new(48000, 1)?,
        channel_count: 2,
        bit_depth: 24,
        block_align: 6,
        samples_per_edit_unit: 1920,
        duration_edit_units: 100,
        locked_to_video: true,
    };
    assert_eq!(audio.edit_unit_to_sample_offset(5)?, 9600);
    assert_eq!(audio.total_bytes()?, 100 * 1920 * 6);
    pkg.add_audio_track(audio)?;

    let tc = TimecodeTrackSpec {
        track_id: 2,
        rate: TimecodeRate::Fps25,
        start_timecode: SmpteTimecode {
            hours: 10,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame: false,
        },
        duration_frames: 100,
        source_package_name: "主广播成片".to_string(),
    };
    assert_eq!(
        tc.resolve_timecode_at_offset(25)?.format_smpte(),
        "10:00:01:00"
    );
    pkg.add_timecode_track(tc)?;

    let report = pkg.audit()?;
    assert!(report.is_broadcast_compliant);
    assert_eq!(report.partition_count, 2);
    assert_eq!(report.total_audio_channels, 2);
    assert!(report.warnings.is_empty());
    assert_ne!(report.fingerprint, 0);
    Ok(())
}

#[test]
fn audio_track_and_error_messages_are_chinese() -> Result<(), MxfOp1aSpecError> {
    let bad_align = AudioEssenceTrack {
        track_id: 7,
        track_number: 0x16010102,
        body_sid: 1,
        coding: AudioEssenceCoding::Aes3FrameWrapped,
        wrapping: WrappingKind::FrameWrapped,
        sample_rate: Rational::new(48000, 1)?,
        channel_count: 2,
        bit_depth: 24,
        block_align: 4,
        samples_per_edit_unit: 1920,
        duration_edit_units: 50,
        locked_to_video: true,
    };
    let err_msg = match bad_align.validate() {
        Err(err) => err.to_string(),
        Ok(()) => {
            return Err(MxfOp1aSpecError::InvalidAudioTrack {
                track_id: 7,
                reason: "预期校验失败".to_string(),
            });
        }
    };
    assert!(err_msg.contains("音频精华轨 7"));
    assert!(err_msg.contains("block_align"));
    Ok(())
}
