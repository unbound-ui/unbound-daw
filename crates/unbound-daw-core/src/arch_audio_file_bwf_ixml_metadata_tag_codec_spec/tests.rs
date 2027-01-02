use std::collections::BTreeMap;

use super::{
    BextChunk, BextLoudness, BextVersion, BwfIxmlBundle, BwfIxmlError, ConsistencyIssueCode,
    IxmlDocument, IxmlSpeed, IxmlTrack, TimeReference, Timecode, TimecodeRate, Umid,
    validate_origination_date, validate_origination_time,
};

fn sample_umid_64() -> Umid {
    let hex = "060A2B340101010501010F1013000000\
               112233445566778899AABBCCDDEEFF00\
               00112233445566778899AABBCCDDEEFF\
               FEDCBA98765432100123456789ABCDEF";
    match Umid::from_hex(hex) {
        Ok(u) => u,
        Err(e) => {
            assert!(false, "UMID 解析失败：{e}");
            Umid::zero()
        }
    }
}

fn sample_bext_v2() -> BextChunk {
    BextChunk {
        description: "场次01 镜次03 对白主轨"
            .replace("场次", "Scene")
            .replace("镜次", "Take")
            .replace("对白主轨", "Dialogue"),
        originator: "Unbound-DAW".to_string(),
        originator_reference: "UBD20270102000001".to_string(),
        origination_date: "2027-01-02".to_string(),
        origination_time: "12:34:56".to_string(),
        time_reference: TimeReference::from_parts(0x1234_5678, 0x0000_0002),
        version: BextVersion::V2,
        umid: sample_umid_64(),
        loudness: BextLoudness {
            loudness_value: Some(-2300),
            loudness_range: Some(640),
            max_true_peak_level: Some(-120),
            max_momentary_loudness: Some(-1650),
            max_short_term_loudness: Some(-1920),
        },
        coding_history: "A=PCM,F=48000,W=24,M=poly,T=UnboundDAW\r\n".to_string(),
    }
}

fn sample_ixml_doc(time_ref: TimeReference) -> IxmlDocument {
    let mut user_fields = BTreeMap::new();
    user_fields.insert("COLOR_TAG".to_string(), "Blue".to_string());
    user_fields.insert("LOCATION".to_string(), "Stage A & B".to_string());
    IxmlDocument {
        ixml_version: "1.50".to_string(),
        project: "Unbound Film".to_string(),
        scene: "12A".to_string(),
        take: "04".to_string(),
        tape: "DAY03".to_string(),
        circled: true,
        note: "Boom <clean> & \"quiet\"".to_string(),
        speed: IxmlSpeed {
            master_speed: "24/1".to_string(),
            current_speed: "24/1".to_string(),
            timecode_rate: TimecodeRate {
                numerator: 24,
                denominator: 1,
                drop_frame: false,
            },
            file_sample_rate_hz: 48_000,
            audio_bit_depth: 24,
            timestamp_samples_since_midnight: time_ref,
        },
        tracks: vec![
            IxmlTrack {
                channel_index: 1,
                interleave_index: 1,
                name: "Boom 1".to_string(),
                function: "BOOM".to_string(),
            },
            IxmlTrack {
                channel_index: 2,
                interleave_index: 2,
                name: "Lav Lin".to_string(),
                function: "LAV".to_string(),
            },
        ],
        user_fields,
    }
}

#[test]
fn bext_v0_roundtrip_strips_umid_and_loudness() {
    let mut chunk = sample_bext_v2();
    chunk.version = BextVersion::V0;
    let payload = match chunk.encode_payload() {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "v0 编码失败：{e}");
            return;
        }
    };
    let decoded = match BextChunk::decode_payload(&payload) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "v0 解码失败：{e}");
            return;
        }
    };
    assert_eq!(decoded.version, BextVersion::V0);
    assert!(decoded.umid.is_zero());
    assert!(decoded.loudness.is_all_undefined());
    assert_eq!(decoded.time_reference, chunk.time_reference);
    assert_eq!(decoded.coding_history, chunk.coding_history);
}

#[test]
fn bext_v1_roundtrip_preserves_umid_and_ignores_loudness() {
    let mut chunk = sample_bext_v2();
    chunk.version = BextVersion::V1;
    let frame = match chunk.encode_riff_chunk() {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "v1 RIFF 编码失败：{e}");
            return;
        }
    };
    let decoded = match BextChunk::decode_riff_chunk(&frame) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "v1 RIFF 解码失败：{e}");
            return;
        }
    };
    assert_eq!(decoded.version, BextVersion::V1);
    assert_eq!(decoded.umid, chunk.umid);
    assert!(decoded.loudness.is_all_undefined());
    assert_eq!(decoded.originator, "Unbound-DAW");
}

#[test]
fn bext_v2_roundtrip_and_odd_padding_check() {
    let mut chunk = sample_bext_v2();
    chunk.coding_history = "A=PCM,F=48000,W=24,M=mono,T=X".to_string();
    assert_eq!(chunk.coding_history.len() % 2, 1);
    let mut frame = match chunk.encode_riff_chunk() {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "v2 RIFF 编码失败：{e}");
            return;
        }
    };
    let decoded = match BextChunk::decode_riff_chunk(&frame) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "v2 RIFF 解码失败：{e}");
            return;
        }
    };
    assert_eq!(decoded, chunk);
    assert_eq!(decoded.loudness.loudness_value_lufs(), Some(-23.0));
    assert_eq!(decoded.loudness.max_true_peak_dbtp(), Some(-1.2));

    if let Some(last) = frame.last_mut() {
        *last = 0xAA;
    }
    let err = BextChunk::decode_riff_chunk(&frame);
    assert!(matches!(
        err,
        Err(BwfIxmlError::InvalidPadByte { actual: 0xAA })
    ));
}

#[test]
fn bext_validation_rejects_bad_date_time_and_version() {
    assert!(validate_origination_date("2024-02-29").is_ok());
    assert!(validate_origination_date("2027-02-29").is_err());
    assert!(validate_origination_date("2027-13-01").is_err());
    assert!(validate_origination_time("23:59:59").is_ok());
    assert!(validate_origination_time("24:00:00").is_err());
    assert!(matches!(
        BextVersion::from_u16(9),
        Err(BwfIxmlError::UnsupportedBextVersion { version: 9 })
    ));
}

#[test]
fn time_reference_64bit_and_timecode_conversions() {
    let tr = TimeReference::from_parts(0xFFFF_FFFE, 0x0000_0003);
    assert_eq!(tr.low(), 0xFFFF_FFFE);
    assert_eq!(tr.high(), 0x0000_0003);

    let rate_24 = TimecodeRate {
        numerator: 24,
        denominator: 1,
        drop_frame: false,
    };
    let tc = Timecode {
        hours: 1,
        minutes: 2,
        seconds: 3,
        frames: 4,
        rate: rate_24,
    };
    let back_tr = match TimeReference::from_timecode(tc, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "时间码转采样失败：{e}");
            return;
        }
    };
    let back_tc = match back_tr.to_timecode(48_000, rate_24) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "采样转时间码失败：{e}");
            return;
        }
    };
    assert_eq!(back_tc, tc);
    assert_eq!(back_tc.format_smpte(), "01:02:03:04");

    let rate_df = TimecodeRate {
        numerator: 30000,
        denominator: 1001,
        drop_frame: true,
    };
    let tc_df = Timecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        rate: rate_df,
    };
    let total_df = match tc_df.to_total_frames() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "丢帧计算失败：{e}");
            return;
        }
    };
    assert_eq!(total_df, 1800);
    let round_df = match Timecode::from_total_frames(total_df, rate_df) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "丢帧反算失败：{e}");
            return;
        }
    };
    assert_eq!(round_df, tc_df);
    assert_eq!(round_df.format_smpte(), "00:01:00;02");

    let bad_df = Timecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        rate: rate_df,
    };
    assert!(bad_df.validate().is_err());
}

#[test]
fn ixml_xml_and_riff_chunk_roundtrip_with_escaping() {
    let time_ref = TimeReference::from_samples(48_000 * 3600);
    let doc = sample_ixml_doc(time_ref);
    let xml = match doc.encode_xml() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "iXML 编码失败：{e}");
            return;
        }
    };
    assert!(xml.contains("&lt;clean&gt;"));
    assert!(xml.contains("Stage A &amp; B"));

    let decoded = match IxmlDocument::decode_xml(&xml) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "iXML 解码失败：{e}");
            return;
        }
    };
    assert_eq!(decoded, doc);

    let frame = match doc.encode_riff_chunk() {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "iXML RIFF 编码失败：{e}");
            return;
        }
    };
    let decoded_frame = match IxmlDocument::decode_riff_chunk(&frame) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "iXML RIFF 解码失败：{e}");
            return;
        }
    };
    assert_eq!(decoded_frame, doc);
}

#[test]
fn ixml_rejects_duplicate_track_indices_and_count_mismatch() {
    let mut doc = sample_ixml_doc(TimeReference::from_samples(0));
    doc.tracks[1].channel_index = 1;
    assert!(matches!(
        doc.validate(),
        Err(BwfIxmlError::DuplicateTrackChannelIndex { channel_index: 1 })
    ));

    let bad_xml = "<BWFXML><IXML_VERSION>1.50</IXML_VERSION><SPEED><TIMECODE_RATE>24</TIMECODE_RATE><TIMECODE_FLAG>NDF</TIMECODE_FLAG><FILE_SAMPLE_RATE>48000</FILE_SAMPLE_RATE><AUDIO_BIT_DEPTH>24</AUDIO_BIT_DEPTH><TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO>0</TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO><TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI>0</TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI></SPEED><TRACK_LIST><TRACK_COUNT>2</TRACK_COUNT><TRACK><CHANNEL_INDEX>1</CHANNEL_INDEX><INTERLEAVE_INDEX>1</INTERLEAVE_INDEX><NAME>A</NAME><FUNCTION>BOOM</FUNCTION></TRACK></TRACK_LIST></BWFXML>";
    assert!(matches!(
        IxmlDocument::decode_xml(bad_xml),
        Err(BwfIxmlError::TrackCountMismatch {
            declared: 2,
            actual: 1
        })
    ));
}

#[test]
fn bundle_consistency_and_fingerprint_check() {
    let bext = sample_bext_v2();
    let ixml = sample_ixml_doc(bext.time_reference.clone());
    let bundle = BwfIxmlBundle {
        bext: bext.clone(),
        ixml: ixml.clone(),
    };
    let issues = match bundle.validate_consistency() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "一致性校验失败：{e}");
            return;
        }
    };
    assert!(issues.is_empty());

    let fp1 = match bundle.fingerprint_fnv1a64() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "指纹计算失败：{e}");
            return;
        }
    };

    let mut mismatched = BwfIxmlBundle { bext, ixml };
    mismatched.ixml.speed.timestamp_samples_since_midnight = TimeReference::from_samples(99);
    let m_issues = match mismatched.validate_consistency() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "不一致校验报错：{e}");
            return;
        }
    };
    assert!(
        m_issues
            .iter()
            .any(|i| i.code == ConsistencyIssueCode::TimeReferenceMismatch)
    );
    let fp2 = match mismatched.fingerprint_fnv1a64() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "指纹计算失败：{e}");
            return;
        }
    };
    assert_ne!(fp1, fp2);
}
