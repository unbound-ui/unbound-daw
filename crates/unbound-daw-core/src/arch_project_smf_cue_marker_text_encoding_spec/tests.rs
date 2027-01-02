use super::{
    DetectedEncoding, RawTextMetaEvent, SmfTextError, SmfTextMetaKind, TranscodePolicy,
    decode_bytes_with_policy, decode_event, decode_vlq, deduplicate_and_audit, detect_bom,
    detect_encoding, encode_vlq, normalize_marker_text, parse_text_meta_event,
    parse_text_meta_stream,
};

#[test]
fn vlq_roundtrip_and_boundaries() -> Result<(), String> {
    for &sample in &[0u32, 0x7F, 0x80, 0x3FFF, 0x4000, 0x0FFF_FFFF] {
        let encoded = encode_vlq(sample);
        let decoded = decode_vlq(&encoded, 0).map_err(|e| e.to_string())?;
        if decoded.value != sample as usize || decoded.consumed != encoded.len() {
            return Err(format!("VLQ 往返不一致: {}", sample));
        }
    }
    let overflow = [0x81u8, 0x81, 0x81, 0x81, 0x00];
    match decode_vlq(&overflow, 0) {
        Err(SmfTextError::VlqOverflow { offset: 0 }) => {}
        other => return Err(format!("期望 VlqOverflow，实际 {:?}", other)),
    }
    let truncated = [0x81u8];
    match decode_vlq(&truncated, 0) {
        Err(SmfTextError::TruncatedVlq { offset: 0 }) => {}
        other => return Err(format!("期望 TruncatedVlq，实际 {:?}", other)),
    }
    Ok(())
}

#[test]
fn parse_all_supported_meta_kinds_and_stream() -> Result<(), String> {
    let mut stream = Vec::new();
    let entries: &[(u32, u8, &[u8])] = &[
        (0, 0x01, b"Intro Text"),
        (120, 0x03, b"Lead Track"),
        (240, 0x05, b"La la"),
        (480, 0x06, b"Chorus"),
        (960, 0x07, b"Cue A"),
    ];
    for &(delta, meta, payload) in entries {
        stream.extend_from_slice(&encode_vlq(delta));
        stream.push(0xFF);
        stream.push(meta);
        stream.extend_from_slice(&encode_vlq(payload.len() as u32));
        stream.extend_from_slice(payload);
    }

    let parsed = parse_text_meta_stream(&stream, 2).map_err(|e| e.to_string())?;
    if parsed.len() != 5 {
        return Err(format!("期望 5 个事件，实际 {}", parsed.len()));
    }
    if parsed[0].kind != SmfTextMetaKind::Text || parsed[0].tick != 0 {
        return Err("首个事件类型或 tick 不正确".to_owned());
    }
    if parsed[3].kind != SmfTextMetaKind::Marker || parsed[3].tick != 840 {
        return Err("Marker 事件类型或累计 tick 不正确".to_owned());
    }
    if parsed[4].kind != SmfTextMetaKind::CuePoint || parsed[4].tick != 1800 {
        return Err("CuePoint 事件类型或累计 tick 不正确".to_owned());
    }
    if parsed[4].kind.label() != "提示点" || parsed[4].kind.meta_type() != 0x07 {
        return Err("CuePoint 元数据标签或编号不正确".to_owned());
    }
    Ok(())
}

#[test]
fn parse_errors_are_simplified_chinese() -> Result<(), String> {
    let err_hdr = parse_text_meta_event(&[0xFF], 0, 0, 0);
    match err_hdr {
        Err(e) if e.to_string().contains("头部截断") => {}
        other => return Err(format!("头部截断错误不匹配: {:?}", other)),
    }
    let err_status = parse_text_meta_event(&[0xFE, 0x06, 0x00], 0, 0, 0);
    match err_status {
        Err(e) if e.to_string().contains("0xFF") => {}
        other => return Err(format!("状态字节错误不匹配: {:?}", other)),
    }
    let err_meta = parse_text_meta_event(&[0xFF, 0x51, 0x00], 0, 0, 0);
    match err_meta {
        Err(e) if e.to_string().contains("不支持的文本元事件类型") => {}
        other => return Err(format!("元事件类型错误不匹配: {:?}", other)),
    }
    let err_oob = parse_text_meta_event(&[0xFF, 0x06, 0x05, b'a', b'b'], 0, 0, 0);
    match err_oob {
        Err(e) if e.to_string().contains("越界") => {}
        other => return Err(format!("越界错误不匹配: {:?}", other)),
    }
    Ok(())
}

#[test]
fn bom_and_encoding_detection_matrix() -> Result<(), String> {
    let utf8_bom = [0xEFu8, 0xBB, 0xBF, b'O', b'K'];
    if detect_bom(&utf8_bom) != Some((DetectedEncoding::Utf8Bom, 3)) {
        return Err("UTF-8 BOM 识别失败".to_owned());
    }
    let utf16_le = [0xFFu8, 0xFE, b'A', 0x00, b'B', 0x00];
    let out_le = decode_bytes_with_policy(&utf16_le, TranscodePolicy::PreserveAutoDetected, 0)
        .map_err(|e| e.to_string())?;
    if out_le.detected_encoding != DetectedEncoding::Utf16LeBom
        || out_le.text != "AB"
        || !out_le.had_bom
    {
        return Err(format!("UTF-16LE BOM 解码异常: {:?}", out_le));
    }

    let utf16_be = [0xFEu8, 0xFF, 0x00, b'X', 0x00, b'Y'];
    let out_be = decode_bytes_with_policy(&utf16_be, TranscodePolicy::PreserveAutoDetected, 0)
        .map_err(|e| e.to_string())?;
    if out_be.detected_encoding != DetectedEncoding::Utf16BeBom || out_be.text != "XY" {
        return Err(format!("UTF-16BE BOM 解码异常: {:?}", out_be));
    }

    if detect_encoding(b"Verse 1") != DetectedEncoding::Ascii {
        return Err("ASCII 判定失败".to_owned());
    }
    let utf8_cn = "副歌".as_bytes();
    if detect_encoding(utf8_cn) != DetectedEncoding::Utf8 {
        return Err("UTF-8 判定失败".to_owned());
    }

    let sjis_kana = [0x82u8, 0xA0, 0x83, 0x41, 0xB1];
    if detect_encoding(&sjis_kana) != DetectedEncoding::ShiftJis {
        return Err("Shift-JIS 判定失败".to_owned());
    }
    let decoded_sjis =
        decode_bytes_with_policy(&sjis_kana, TranscodePolicy::PreserveAutoDetected, 0)
            .map_err(|e| e.to_string())?;
    if decoded_sjis.text != "あアｱ" || decoded_sjis.used_replacement {
        return Err(format!("Shift-JIS 假名解码不一致: {:?}", decoded_sjis));
    }

    let gbk_fullwidth = [0xA3u8, 0xC1, 0xA1, 0xA3, 0xB0, 0xA1];
    let detected_gbk = detect_encoding(&gbk_fullwidth);
    if detected_gbk != DetectedEncoding::Gbk && detected_gbk != DetectedEncoding::ShiftJis {
        return Err(format!("多字节编码判定异常: {:?}", detected_gbk));
    }

    let latin1_only = [0x80u8, b'a'];
    let out_l1 = decode_bytes_with_policy(&latin1_only, TranscodePolicy::PreserveAutoDetected, 0)
        .map_err(|e| e.to_string())?;
    if out_l1.detected_encoding != DetectedEncoding::Latin1 || out_l1.text.chars().count() != 2 {
        return Err(format!("Latin-1 回退异常: {:?}", out_l1));
    }
    Ok(())
}

#[test]
fn strict_utf8_and_latin1_force_policies() -> Result<(), String> {
    let sjis_event = RawTextMetaEvent {
        tick: 100,
        track_index: 1,
        kind: SmfTextMetaKind::Marker,
        payload: vec![0x82, 0xA0],
        byte_offset: 12,
    };
    match decode_event(&sjis_event, TranscodePolicy::StrictUtf8) {
        Err(SmfTextError::InvalidUtf8Strict { offset: 12 }) => {}
        other => return Err(format!("严格模式期望失败，实际 {:?}", other)),
    }
    let forced = decode_event(&sjis_event, TranscodePolicy::ForceFallbackLatin1)
        .map_err(|e| e.to_string())?;
    if forced.detected_encoding != DetectedEncoding::Latin1 || forced.text.chars().count() != 2 {
        return Err(format!("强制 Latin-1 策略异常: {:?}", forced));
    }
    Ok(())
}

#[test]
fn deduplicate_and_mojibake_audit_report() -> Result<(), String> {
    if normalize_marker_text("  Chorus\t  1\n") != "Chorus 1" {
        return Err("标记文本归一化失败".to_owned());
    }
    let events = vec![
        RawTextMetaEvent {
            tick: 480,
            track_index: 0,
            kind: SmfTextMetaKind::Marker,
            payload: b"  Chorus  A ".to_vec(),
            byte_offset: 0,
        },
        RawTextMetaEvent {
            tick: 480,
            track_index: 2,
            kind: SmfTextMetaKind::Marker,
            payload: b"Chorus A".to_vec(),
            byte_offset: 20,
        },
        RawTextMetaEvent {
            tick: 480,
            track_index: 1,
            kind: SmfTextMetaKind::CuePoint,
            payload: vec![0x80, 0xC9],
            byte_offset: 30,
        },
        RawTextMetaEvent {
            tick: 960,
            track_index: 0,
            kind: SmfTextMetaKind::Lyric,
            payload: vec![0x95, 0x50],
            byte_offset: 50,
        },
    ];
    let report = deduplicate_and_audit(&events, TranscodePolicy::PreserveAutoDetected)
        .map_err(|e| e.to_string())?;
    if report.total_events != 4 || report.retained_events.len() != 3 {
        return Err(format!("去重数量不正确: {:?}", report));
    }
    if report.duplicates_removed.len() != 1
        || report.duplicates_removed[0].kept_track_index != 0
        || report.duplicates_removed[0].dropped_track_index != 2
    {
        return Err(format!(
            "重复审计明细不正确: {:?}",
            report.duplicates_removed
        ));
    }
    if report.mojibake_fallbacks.len() != 2 {
        return Err(format!(
            "期望 2 条乱码回退审计，实际 {:?}",
            report.mojibake_fallbacks
        ));
    }
    if report.used_tracks.len() != 3 {
        return Err("轨道集合统计不正确".to_owned());
    }
    match deduplicate_and_audit(&[], TranscodePolicy::PreserveAutoDetected) {
        Err(SmfTextError::EmptyBatch) => {}
        other => return Err(format!("空批次期望 EmptyBatch，实际 {:?}", other)),
    }
    Ok(())
}
