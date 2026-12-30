use std::collections::BTreeMap;

use crate::ddp_package_manifest::checksum::is_valid_md5_hex;
use crate::ddp_package_manifest::model::{
    CdTextEntry, DdpPackageDescriptor, DdpSpecError, DdpTrackPqEntry, validate_descriptor,
};

const EXT_HEADER: &str = "UNBOUND_DDP_MANIFEST_V1";

fn escape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '=' => out.push_str("\\="),
            '|' => out.push_str("\\|"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_value(raw: &str) -> Result<String, DdpSpecError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars
                .next()
                .ok_or_else(|| DdpSpecError::DecodeFailed("字符串转义序列不完整".to_string()))?;
            match next {
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                '=' => out.push('='),
                '|' => out.push('|'),
                _ => return Err(DdpSpecError::DecodeFailed("存在未知转义字符".to_string())),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn split_escaped_pipes(raw: &str) -> Result<Vec<String>, DdpSpecError> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in raw.chars() {
        if escaped {
            current.push('\\');
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            parts.push(unescape_value(&current)?);
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if escaped {
        return Err(DdpSpecError::DecodeFailed(
            "记录末尾存在悬空转义符".to_string(),
        ));
    }
    parts.push(unescape_value(&current)?);
    Ok(parts)
}

fn encode_cd_text_fields(prefix: &str, entry: &CdTextEntry, out: &mut String) {
    out.push_str(&format!("{prefix}_title={}\n", escape_value(&entry.title)));
    out.push_str(&format!(
        "{prefix}_performer={}\n",
        escape_value(&entry.performer)
    ));
    out.push_str(&format!(
        "{prefix}_songwriter={}\n",
        escape_value(&entry.songwriter)
    ));
    out.push_str(&format!(
        "{prefix}_composer={}\n",
        escape_value(&entry.composer)
    ));
    out.push_str(&format!(
        "{prefix}_message={}\n",
        escape_value(&entry.message)
    ));
}

pub fn encode_ddp_spec_ext(desc: &DdpPackageDescriptor) -> String {
    let mut out = String::new();
    out.push_str(EXT_HEADER);
    out.push('\n');
    out.push_str(&format!("version={}\n", escape_value(&desc.ddp_version)));
    let upc = desc.catalog_upc_ean.as_deref().unwrap_or("");
    out.push_str(&format!("upc={}\n", escape_value(upc)));
    out.push_str(&format!("total_frames={}\n", desc.total_disc_frames));
    out.push_str(&format!(
        "image_filename={}\n",
        escape_value(&desc.image_filename)
    ));
    encode_cd_text_fields("album", &desc.album_cd_text, &mut out);
    out.push_str(&format!("track_count={}\n", desc.tracks.len()));
    for track in &desc.tracks {
        let isrc = track.isrc.as_deref().unwrap_or("");
        let copy = if track.copy_permitted { "1" } else { "0" };
        let emph = if track.pre_emphasis { "1" } else { "0" };
        out.push_str(&format!(
            "track={}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            track.track_number,
            escape_value(isrc),
            track.pre_gap_frames,
            track.index0_frame,
            track.index1_frame,
            track.end_frame,
            copy,
            emph,
            escape_value(&track.cd_text.title),
            escape_value(&track.cd_text.performer),
            escape_value(&track.cd_text.songwriter),
            escape_value(&track.cd_text.composer),
            escape_value(&track.cd_text.message),
        ));
    }
    for (filename, crc) in &desc.file_crc32 {
        out.push_str(&format!("crc32={}|{:08X}\n", escape_value(filename), crc));
    }
    for (filename, md5) in &desc.file_md5_hex {
        out.push_str(&format!(
            "md5={}|{}\n",
            escape_value(filename),
            escape_value(md5)
        ));
    }
    out
}

fn parse_bool_flag(raw: &str) -> Result<bool, DdpSpecError> {
    match raw {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(DdpSpecError::DecodeFailed("布尔标志取值无效".to_string())),
    }
}

pub fn decode_ddp_spec_ext(raw: &str) -> Result<DdpPackageDescriptor, DdpSpecError> {
    let mut lines = raw.lines();
    let Some(header) = lines.next() else {
        return Err(DdpSpecError::DecodeFailed("扩展清单内容为空".to_string()));
    };
    if header != EXT_HEADER {
        return Err(DdpSpecError::DecodeFailed(
            "扩展清单头标识不匹配".to_string(),
        ));
    }

    let mut ddp_version: Option<String> = None;
    let mut catalog_upc_ean: Option<String> = None;
    let mut total_disc_frames: Option<u64> = None;
    let mut image_filename: Option<String> = None;
    let mut album_cd_text = CdTextEntry::default();
    let mut declared_track_count: Option<usize> = None;
    let mut tracks = Vec::new();
    let mut file_crc32 = BTreeMap::new();
    let mut file_md5_hex = BTreeMap::new();

    for line in lines {
        if line.is_empty() {
            return Err(DdpSpecError::DecodeFailed(
                "扩展清单包含非法空行".to_string(),
            ));
        }
        let Some((key, val)) = line.split_once('=') else {
            return Err(DdpSpecError::DecodeFailed(
                "扩展清单缺少键值分隔符".to_string(),
            ));
        };
        match key {
            "version" => ddp_version = Some(unescape_value(val)?),
            "upc" => {
                let decoded = unescape_value(val)?;
                catalog_upc_ean = if decoded.is_empty() {
                    None
                } else {
                    Some(decoded)
                };
            }
            "total_frames" => {
                total_disc_frames = Some(
                    val.parse::<u64>()
                        .map_err(|_| DdpSpecError::DecodeFailed("总帧数解析失败".to_string()))?,
                );
            }
            "image_filename" => image_filename = Some(unescape_value(val)?),
            "album_title" => album_cd_text.title = unescape_value(val)?,
            "album_performer" => album_cd_text.performer = unescape_value(val)?,
            "album_songwriter" => album_cd_text.songwriter = unescape_value(val)?,
            "album_composer" => album_cd_text.composer = unescape_value(val)?,
            "album_message" => album_cd_text.message = unescape_value(val)?,
            "track_count" => {
                declared_track_count = Some(
                    val.parse::<usize>()
                        .map_err(|_| DdpSpecError::DecodeFailed("曲目数量解析失败".to_string()))?,
                );
            }
            "track" => {
                let fields = split_escaped_pipes(val)?;
                if fields.len() != 13 {
                    return Err(DdpSpecError::DecodeFailed(
                        "曲目记录字段数量无效".to_string(),
                    ));
                }
                let track_number = fields[0]
                    .parse::<u8>()
                    .map_err(|_| DdpSpecError::DecodeFailed("曲目序号解析失败".to_string()))?;
                let isrc = if fields[1].is_empty() {
                    None
                } else {
                    Some(fields[1].clone())
                };
                let pre_gap_frames = fields[2]
                    .parse::<u32>()
                    .map_err(|_| DdpSpecError::DecodeFailed("前静音帧数解析失败".to_string()))?;
                let index0_frame = fields[3]
                    .parse::<u64>()
                    .map_err(|_| DdpSpecError::DecodeFailed("索引零帧位置解析失败".to_string()))?;
                let index1_frame = fields[4]
                    .parse::<u64>()
                    .map_err(|_| DdpSpecError::DecodeFailed("索引一帧位置解析失败".to_string()))?;
                let end_frame = fields[5]
                    .parse::<u64>()
                    .map_err(|_| DdpSpecError::DecodeFailed("结束帧位置解析失败".to_string()))?;
                let copy_permitted = parse_bool_flag(&fields[6])?;
                let pre_emphasis = parse_bool_flag(&fields[7])?;
                tracks.push(DdpTrackPqEntry {
                    track_number,
                    isrc,
                    pre_gap_frames,
                    index0_frame,
                    index1_frame,
                    end_frame,
                    copy_permitted,
                    pre_emphasis,
                    cd_text: CdTextEntry {
                        title: fields[8].clone(),
                        performer: fields[9].clone(),
                        songwriter: fields[10].clone(),
                        composer: fields[11].clone(),
                        message: fields[12].clone(),
                    },
                });
            }
            "crc32" => {
                let fields = split_escaped_pipes(val)?;
                if fields.len() != 2 {
                    return Err(DdpSpecError::DecodeFailed(
                        "CRC32 记录字段数量无效".to_string(),
                    ));
                }
                let crc = u32::from_str_radix(&fields[1], 16)
                    .map_err(|_| DdpSpecError::DecodeFailed("CRC32 数值解析失败".to_string()))?;
                if file_crc32.insert(fields[0].clone(), crc).is_some() {
                    return Err(DdpSpecError::DecodeFailed(
                        "CRC32 存在重复文件名".to_string(),
                    ));
                }
            }
            "md5" => {
                let fields = split_escaped_pipes(val)?;
                if fields.len() != 2 {
                    return Err(DdpSpecError::DecodeFailed(
                        "MD5 记录字段数量无效".to_string(),
                    ));
                }
                if !is_valid_md5_hex(&fields[1]) {
                    return Err(DdpSpecError::DecodeFailed("MD5 摘要格式无效".to_string()));
                }
                if file_md5_hex
                    .insert(fields[0].clone(), fields[1].to_ascii_lowercase())
                    .is_some()
                {
                    return Err(DdpSpecError::DecodeFailed("MD5 存在重复文件名".to_string()));
                }
            }
            _ => {
                return Err(DdpSpecError::DecodeFailed(format!(
                    "扩展清单存在未知字段：{key}"
                )));
            }
        }
    }

    let expected_tracks = declared_track_count
        .ok_or_else(|| DdpSpecError::DecodeFailed("扩展清单缺少曲目数量字段".to_string()))?;
    if tracks.len() != expected_tracks {
        return Err(DdpSpecError::DecodeFailed(
            "实际曲目数与声明不一致".to_string(),
        ));
    }

    let desc = DdpPackageDescriptor {
        ddp_version: ddp_version
            .ok_or_else(|| DdpSpecError::DecodeFailed("扩展清单缺少版本字段".to_string()))?,
        catalog_upc_ean,
        album_cd_text,
        total_disc_frames: total_disc_frames
            .ok_or_else(|| DdpSpecError::DecodeFailed("扩展清单缺少总帧数字段".to_string()))?,
        image_filename: image_filename
            .ok_or_else(|| DdpSpecError::DecodeFailed("扩展清单缺少镜像文件名字段".to_string()))?,
        tracks,
        file_crc32,
        file_md5_hex,
    };
    validate_descriptor(&desc)?;
    Ok(desc)
}
