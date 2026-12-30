use std::collections::BTreeSet;

use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::types::{EpisodeChapterMarker, PodcastStudioDocument};

const ID3_HEADER_SIZE: usize = 10;
const ID3_FRAME_HEADER_SIZE: usize = 10;
const ID3_VERSION_MAJOR: u8 = 4;
const ID3_VERSION_REVISION: u8 = 0;
const ID3_TEXT_ENCODING_UTF8: u8 = 0x03;
const ID3_CTOC_FLAGS_TOP_LEVEL_ORDERED: u8 = 0x03;
const ID3_CHAP_UNUSED_OFFSET: u32 = 0xFFFF_FFFF;
const ID3_MAX_SYNCHSAFE_SIZE: usize = 0x0FFF_FFFF;
const ID3_COVER_INDEX_DESC: &str = "podcast_cover_index";
const ID3_CHAPTER_URL_DESC: &str = "chapter_url";

fn encode_synchsafe_u32(value: usize) -> Result<[u8; 4], PodcastStudioError> {
    if value > ID3_MAX_SYNCHSAFE_SIZE {
        return Err(PodcastStudioError::InvalidValue {
            field: "id3_size",
            reason: format!("ID3v2.4 帧或标签大小超出 synchsafe 28 位上限：{value}"),
        });
    }
    let v = value as u32;
    Ok([
        ((v >> 21) & 0x7F) as u8,
        ((v >> 14) & 0x7F) as u8,
        ((v >> 7) & 0x7F) as u8,
        (v & 0x7F) as u8,
    ])
}

fn decode_synchsafe_u32(bytes: [u8; 4]) -> Result<usize, PodcastStudioError> {
    if bytes.iter().any(|&b| (b & 0x80) != 0) {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "synchsafe 整数字节包含非法高位 1".to_string(),
        });
    }
    let value = (u32::from(bytes[0]) << 21)
        | (u32::from(bytes[1]) << 14)
        | (u32::from(bytes[2]) << 7)
        | u32::from(bytes[3]);
    Ok(value as usize)
}

fn push_id3_frame(
    out: &mut Vec<u8>,
    frame_id: &[u8; 4],
    payload: &[u8],
) -> Result<(), PodcastStudioError> {
    let size_bytes = encode_synchsafe_u32(payload.len())?;
    out.extend_from_slice(frame_id);
    out.extend_from_slice(&size_bytes);
    out.extend_from_slice(&[0x00, 0x00]);
    out.extend_from_slice(payload);
    Ok(())
}

fn push_text_subframe(
    out: &mut Vec<u8>,
    frame_id: &[u8; 4],
    text: &str,
) -> Result<(), PodcastStudioError> {
    let mut payload = Vec::with_capacity(1 + text.len());
    payload.push(ID3_TEXT_ENCODING_UTF8);
    payload.extend_from_slice(text.as_bytes());
    push_id3_frame(out, frame_id, &payload)
}

fn push_desc_value_subframe(
    out: &mut Vec<u8>,
    frame_id: &[u8; 4],
    description: &str,
    value: &str,
) -> Result<(), PodcastStudioError> {
    let mut payload = Vec::with_capacity(2 + description.len() + value.len());
    payload.push(ID3_TEXT_ENCODING_UTF8);
    payload.extend_from_slice(description.as_bytes());
    payload.push(0x00);
    payload.extend_from_slice(value.as_bytes());
    push_id3_frame(out, frame_id, &payload)
}

fn read_cstr<'a>(data: &'a [u8], cursor: &mut usize) -> Result<&'a str, PodcastStudioError> {
    let Some(rest) = data.get(*cursor..) else {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "读取空终止字符串时发生越界".to_string(),
        });
    };
    let Some(rel_nul) = rest.iter().position(|&b| b == 0x00) else {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "缺少空终止符 0x00".to_string(),
        });
    };
    let text = std::str::from_utf8(&rest[..rel_nul]).map_err(|err| {
        PodcastStudioError::Id3DecodeError {
            reason: format!("UTF-8 解码失败：{err}"),
        }
    })?;
    *cursor += rel_nul + 1;
    Ok(text)
}

fn read_be_u32(data: &[u8], cursor: &mut usize) -> Result<u32, PodcastStudioError> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| PodcastStudioError::Id3DecodeError {
            reason: "偏移量溢出".to_string(),
        })?;
    let slice = data
        .get(*cursor..end)
        .ok_or_else(|| PodcastStudioError::Id3DecodeError {
            reason: "读取 32 位大端整数时数据截断".to_string(),
        })?;
    *cursor = end;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_text_payload(payload: &[u8]) -> Result<String, PodcastStudioError> {
    let Some((&encoding, body)) = payload.split_first() else {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "文本子帧负载为空".to_string(),
        });
    };
    if encoding != ID3_TEXT_ENCODING_UTF8 && encoding != 0x00 {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: format!("不支持的文本编码标识：0x{encoding:02X}"),
        });
    }
    let trimmed = body.strip_suffix(&[0x00]).unwrap_or(body);
    let text = std::str::from_utf8(trimmed).map_err(|err| PodcastStudioError::Id3DecodeError {
        reason: format!("文本子帧 UTF-8 无效：{err}"),
    })?;
    Ok(text.to_string())
}

fn parse_desc_value_payload(payload: &[u8]) -> Result<(String, String), PodcastStudioError> {
    let Some((&encoding, body)) = payload.split_first() else {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "键值子帧负载为空".to_string(),
        });
    };
    if encoding != ID3_TEXT_ENCODING_UTF8 && encoding != 0x00 {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: format!("不支持的键值子帧编码标识：0x{encoding:02X}"),
        });
    }
    let Some(nul_pos) = body.iter().position(|&b| b == 0x00) else {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "键值子帧缺少描述分隔符 0x00".to_string(),
        });
    };
    let desc = std::str::from_utf8(&body[..nul_pos]).map_err(|err| {
        PodcastStudioError::Id3DecodeError {
            reason: format!("键值子帧描述 UTF-8 无效：{err}"),
        }
    })?;
    let val_bytes = &body[nul_pos + 1..];
    let val_trimmed = val_bytes.strip_suffix(&[0x00]).unwrap_or(val_bytes);
    let value =
        std::str::from_utf8(val_trimmed).map_err(|err| PodcastStudioError::Id3DecodeError {
            reason: format!("键值子帧内容 UTF-8 无效：{err}"),
        })?;
    Ok((desc.to_string(), value.to_string()))
}

pub fn encode_id3v2_chap_ctoc_frames(
    doc: &PodcastStudioDocument,
) -> Result<Vec<u8>, PodcastStudioError> {
    doc.validate()?;
    let chapters = doc.effective_chapters();

    let toc_chapters: Vec<&EpisodeChapterMarker> =
        chapters.iter().filter(|ch| ch.show_in_toc).collect();
    if toc_chapters.len() > usize::from(u8::MAX) {
        return Err(PodcastStudioError::InvalidValue {
            field: "chapters",
            reason: "ID3v2.4 CTOC 目录条目数不能超过 255".to_string(),
        });
    }

    let mut body = Vec::new();

    if !chapters.is_empty() {
        let mut ctoc_payload = Vec::new();
        ctoc_payload.extend_from_slice(b"toc\0");
        ctoc_payload.push(ID3_CTOC_FLAGS_TOP_LEVEL_ORDERED);
        ctoc_payload.push(toc_chapters.len() as u8);
        for ch in &toc_chapters {
            if ch.id.as_bytes().contains(&0x00) {
                return Err(PodcastStudioError::InvalidValue {
                    field: "chapter.id",
                    reason: "章节标识不能包含空字节 0x00".to_string(),
                });
            }
            ctoc_payload.extend_from_slice(ch.id.as_bytes());
            ctoc_payload.push(0x00);
        }
        push_text_subframe(&mut ctoc_payload, b"TIT2", &doc.episode_title)?;
        push_id3_frame(&mut body, b"CTOC", &ctoc_payload)?;
    }

    for ch in &chapters {
        if ch.id.as_bytes().contains(&0x00) {
            return Err(PodcastStudioError::InvalidValue {
                field: "chapter.id",
                reason: "章节标识不能包含空字节 0x00".to_string(),
            });
        }
        let start_u32 =
            u32::try_from(ch.start_ms).map_err(|_| PodcastStudioError::InvalidValue {
                field: "chapter.start_ms",
                reason: "ID3v2.4 CHAP 起始毫秒超出 u32 上限".to_string(),
            })?;
        let end_u32 = u32::try_from(ch.end_ms).map_err(|_| PodcastStudioError::InvalidValue {
            field: "chapter.end_ms",
            reason: "ID3v2.4 CHAP 结束毫秒超出 u32 上限".to_string(),
        })?;

        let mut chap_payload = Vec::new();
        chap_payload.extend_from_slice(ch.id.as_bytes());
        chap_payload.push(0x00);
        chap_payload.extend_from_slice(&start_u32.to_be_bytes());
        chap_payload.extend_from_slice(&end_u32.to_be_bytes());
        chap_payload.extend_from_slice(&ID3_CHAP_UNUSED_OFFSET.to_be_bytes());
        chap_payload.extend_from_slice(&ID3_CHAP_UNUSED_OFFSET.to_be_bytes());

        push_text_subframe(&mut chap_payload, b"TIT2", &ch.title)?;
        if !ch.summary.is_empty() {
            push_text_subframe(&mut chap_payload, b"TIT3", &ch.summary)?;
        }
        if let Some(url) = ch.link_url.as_deref() {
            push_desc_value_subframe(&mut chap_payload, b"WXXX", ID3_CHAPTER_URL_DESC, url)?;
        }
        if let Some(cover_idx) = ch.cover_index {
            let idx_str = cover_idx.to_string();
            push_desc_value_subframe(&mut chap_payload, b"TXXX", ID3_COVER_INDEX_DESC, &idx_str)?;
        }

        push_id3_frame(&mut body, b"CHAP", &chap_payload)?;
    }

    let tag_size = encode_synchsafe_u32(body.len())?;
    let mut tag = Vec::with_capacity(ID3_HEADER_SIZE + body.len());
    tag.extend_from_slice(b"ID3");
    tag.push(ID3_VERSION_MAJOR);
    tag.push(ID3_VERSION_REVISION);
    tag.push(0x00);
    tag.extend_from_slice(&tag_size);
    tag.extend_from_slice(&body);
    Ok(tag)
}

pub fn decode_id3v2_chap_ctoc_frames(
    bytes: &[u8],
) -> Result<Vec<EpisodeChapterMarker>, PodcastStudioError> {
    if bytes.len() < ID3_HEADER_SIZE {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "ID3v2.4 标签长度不足 10 字节头部".to_string(),
        });
    }
    if &bytes[0..3] != b"ID3" {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: "缺少 ID3 魔数头部".to_string(),
        });
    }
    if bytes[3] != ID3_VERSION_MAJOR {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: format!("仅支持 ID3v2.4，检测到主版本 2.{}", bytes[3]),
        });
    }

    let body_size = decode_synchsafe_u32([bytes[6], bytes[7], bytes[8], bytes[9]])?;
    let tag_end = ID3_HEADER_SIZE.checked_add(body_size).ok_or_else(|| {
        PodcastStudioError::Id3DecodeError {
            reason: "ID3v2.4 标签大小溢出".to_string(),
        }
    })?;
    if bytes.len() < tag_end {
        return Err(PodcastStudioError::Id3DecodeError {
            reason: format!(
                "ID3v2.4 标签声明长度 {tag_end} 字节，但实际仅有 {} 字节",
                bytes.len()
            ),
        });
    }

    let body = &bytes[ID3_HEADER_SIZE..tag_end];
    let mut cursor = 0_usize;
    let mut toc_ids = BTreeSet::new();
    let mut chapters = Vec::new();

    while cursor < body.len() {
        if body[cursor] == 0x00 {
            break;
        }
        let frame_header_end = cursor.checked_add(ID3_FRAME_HEADER_SIZE).ok_or_else(|| {
            PodcastStudioError::Id3DecodeError {
                reason: "帧头偏移量溢出".to_string(),
            }
        })?;
        let header = body.get(cursor..frame_header_end).ok_or_else(|| {
            PodcastStudioError::Id3DecodeError {
                reason: "顶层帧头数据截断".to_string(),
            }
        })?;
        let frame_id = [header[0], header[1], header[2], header[3]];
        let frame_size = decode_synchsafe_u32([header[4], header[5], header[6], header[7]])?;
        let payload_end = frame_header_end.checked_add(frame_size).ok_or_else(|| {
            PodcastStudioError::Id3DecodeError {
                reason: "顶层帧大小溢出".to_string(),
            }
        })?;
        let payload = body.get(frame_header_end..payload_end).ok_or_else(|| {
            PodcastStudioError::Id3DecodeError {
                reason: "顶层帧负载数据截断".to_string(),
            }
        })?;
        cursor = payload_end;

        match &frame_id {
            b"CTOC" => {
                let mut c = 0_usize;
                let _element_id = read_cstr(payload, &mut c)?;
                let _flags = *payload
                    .get(c)
                    .ok_or_else(|| PodcastStudioError::Id3DecodeError {
                        reason: "CTOC 缺少标志字节".to_string(),
                    })?;
                c += 1;
                let entry_count =
                    *payload
                        .get(c)
                        .ok_or_else(|| PodcastStudioError::Id3DecodeError {
                            reason: "CTOC 缺少条目计数字节".to_string(),
                        })?;
                c += 1;
                for _ in 0..entry_count {
                    let child_id = read_cstr(payload, &mut c)?;
                    toc_ids.insert(child_id.to_string());
                }
            }
            b"CHAP" => {
                let mut c = 0_usize;
                let id = read_cstr(payload, &mut c)?.to_string();
                let start_ms = u64::from(read_be_u32(payload, &mut c)?);
                let end_ms = u64::from(read_be_u32(payload, &mut c)?);
                let _start_offset = read_be_u32(payload, &mut c)?;
                let _end_offset = read_be_u32(payload, &mut c)?;

                let mut title = String::new();
                let mut summary = String::new();
                let mut link_url = None;
                let mut cover_index = None;

                while c < payload.len() {
                    let sub_header_end = c.checked_add(ID3_FRAME_HEADER_SIZE).ok_or_else(|| {
                        PodcastStudioError::Id3DecodeError {
                            reason: "CHAP 子帧头偏移量溢出".to_string(),
                        }
                    })?;
                    let sub_header = payload.get(c..sub_header_end).ok_or_else(|| {
                        PodcastStudioError::Id3DecodeError {
                            reason: "CHAP 子帧头数据截断".to_string(),
                        }
                    })?;
                    let sub_id = [sub_header[0], sub_header[1], sub_header[2], sub_header[3]];
                    let sub_size = decode_synchsafe_u32([
                        sub_header[4],
                        sub_header[5],
                        sub_header[6],
                        sub_header[7],
                    ])?;
                    let sub_end = sub_header_end.checked_add(sub_size).ok_or_else(|| {
                        PodcastStudioError::Id3DecodeError {
                            reason: "CHAP 子帧大小溢出".to_string(),
                        }
                    })?;
                    let sub_payload = payload.get(sub_header_end..sub_end).ok_or_else(|| {
                        PodcastStudioError::Id3DecodeError {
                            reason: "CHAP 子帧负载截断".to_string(),
                        }
                    })?;
                    c = sub_end;

                    match &sub_id {
                        b"TIT2" => title = parse_text_payload(sub_payload)?,
                        b"TIT3" => summary = parse_text_payload(sub_payload)?,
                        b"WXXX" => {
                            let (_desc, url) = parse_desc_value_payload(sub_payload)?;
                            if !url.is_empty() {
                                link_url = Some(url);
                            }
                        }
                        b"TXXX" => {
                            let (desc, val) = parse_desc_value_payload(sub_payload)?;
                            if desc == ID3_COVER_INDEX_DESC {
                                let parsed = val.parse::<u16>().map_err(|err| {
                                    PodcastStudioError::Id3DecodeError {
                                        reason: format!("封面索引解析失败：{err}"),
                                    }
                                })?;
                                cover_index = Some(parsed);
                            }
                        }
                        _ => {}
                    }
                }

                chapters.push(EpisodeChapterMarker {
                    id,
                    title,
                    summary,
                    cover_index,
                    start_ms,
                    end_ms,
                    link_url,
                    show_in_toc: false,
                });
            }
            _ => {}
        }
    }

    for ch in &mut chapters {
        ch.show_in_toc = toc_ids.contains(ch.id.as_str());
    }

    Ok(chapters)
}
