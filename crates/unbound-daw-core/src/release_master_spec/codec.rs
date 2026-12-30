use std::collections::{BTreeMap, BTreeSet};

use super::model::{
    MasterDeliveryFormat, MasterManifestError, MasterSignOffState, MasterTrackSpec,
    RELEASE_MASTER_SCHEMA_V1, ReleaseMasterManifest,
};

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '|' => out.push_str("\\p"),
            '=' => out.push_str("\\e"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(value: &str) -> Result<String, MasterManifestError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err(MasterManifestError::DecodeFailed(
                "转义序列不完整".to_string(),
            ));
        };
        match next {
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            'p' => out.push('|'),
            'e' => out.push('='),
            _ => {
                return Err(MasterManifestError::DecodeFailed(format!(
                    "未知转义字符：\\{next}"
                )));
            }
        }
    }
    Ok(out)
}

fn parse_u16(s: &str, field: &str) -> Result<u16, MasterManifestError> {
    s.parse::<u16>()
        .map_err(|_| MasterManifestError::DecodeFailed(format!("字段 {field} 不是有效整数")))
}

fn parse_u8(s: &str, field: &str) -> Result<u8, MasterManifestError> {
    s.parse::<u8>()
        .map_err(|_| MasterManifestError::DecodeFailed(format!("字段 {field} 不是有效整数")))
}

fn parse_u32(s: &str, field: &str) -> Result<u32, MasterManifestError> {
    s.parse::<u32>()
        .map_err(|_| MasterManifestError::DecodeFailed(format!("字段 {field} 不是有效整数")))
}

fn parse_u64(s: &str, field: &str) -> Result<u64, MasterManifestError> {
    s.parse::<u64>()
        .map_err(|_| MasterManifestError::DecodeFailed(format!("字段 {field} 不是有效整数")))
}

fn parse_f32_bits(s: &str, field: &str) -> Result<f32, MasterManifestError> {
    let bits = u32::from_str_radix(s, 16)
        .map_err(|_| MasterManifestError::DecodeFailed(format!("字段 {field} 浮点编码无效")))?;
    let val = f32::from_bits(bits);
    if !val.is_finite() {
        return Err(MasterManifestError::DecodeFailed(format!(
            "字段 {field} 存在非有限浮点值"
        )));
    }
    Ok(val)
}

fn opt_to_field(opt: &Option<String>) -> String {
    match opt {
        Some(v) => format!("1:{}", escape_field(v)),
        None => "0".to_string(),
    }
}

fn field_to_opt(raw: &str) -> Result<Option<String>, MasterManifestError> {
    if raw == "0" {
        return Ok(None);
    }
    let Some(rest) = raw.strip_prefix("1:") else {
        return Err(MasterManifestError::DecodeFailed(
            "可选字段前缀无效".to_string(),
        ));
    };
    Ok(Some(unescape_field(rest)?))
}

pub fn encode_master_manifest(manifest: &ReleaseMasterManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!("schema={}\n", manifest.schema_version));
    out.push_str(&format!(
        "release_id={}\n",
        escape_field(&manifest.release_id)
    ));
    out.push_str(&format!(
        "album_title={}\n",
        escape_field(&manifest.album_title)
    ));
    out.push_str(&format!(
        "artist_name={}\n",
        escape_field(&manifest.artist_name)
    ));
    out.push_str(&format!("upc_ean={}\n", opt_to_field(&manifest.upc_ean)));
    out.push_str(&format!("sign_off={}\n", manifest.sign_off_state.code()));
    let formats: Vec<&str> = manifest.target_formats.iter().map(|f| f.code()).collect();
    out.push_str(&format!("target_formats={}\n", formats.join(",")));
    for track in &manifest.tracks {
        let fields = [
            escape_field(&track.track_id),
            track.track_number.to_string(),
            escape_field(&track.title),
            opt_to_field(&track.isrc),
            track.format.code().to_string(),
            track.sample_rate_hz.to_string(),
            track.bit_depth.to_string(),
            track.channel_count.to_string(),
            track.duration_frames.to_string(),
            track.head_silence_ms.to_string(),
            track.tail_silence_ms.to_string(),
            format!("{:08x}", track.integrated_lufs.to_bits()),
            format!("{:08x}", track.true_peak_dbtp.to_bits()),
            format!("{:08x}", track.lra_lu.to_bits()),
            format!("{:08x}", track.dc_offset_abs.to_bits()),
            track.clipped_samples.to_string(),
            escape_field(&track.sha256_hex),
            escape_field(&track.relative_path),
        ];
        out.push_str("track=");
        out.push_str(&fields.join("|"));
        out.push('\n');
    }
    for (k, v) in &manifest.metadata {
        out.push_str(&format!("meta={}={}\n", escape_field(k), escape_field(v)));
    }
    out
}

pub fn decode_master_manifest(raw: &str) -> Result<ReleaseMasterManifest, MasterManifestError> {
    if raw.trim().is_empty() {
        return Err(MasterManifestError::DecodeFailed(
            "清单文本为空".to_string(),
        ));
    }
    let mut schema_version: Option<u32> = None;
    let mut release_id: Option<String> = None;
    let mut album_title = String::new();
    let mut artist_name = String::new();
    let mut upc_ean: Option<String> = None;
    let mut sign_off_state: Option<MasterSignOffState> = None;
    let mut target_formats = BTreeSet::new();
    let mut tracks = Vec::new();
    let mut metadata = BTreeMap::new();

    for line in raw.lines() {
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(MasterManifestError::DecodeFailed(format!(
                "缺少键值分隔符：{line}"
            )));
        };
        match key {
            "schema" => {
                let version = parse_u32(value, "schema")?;
                if version != RELEASE_MASTER_SCHEMA_V1 {
                    return Err(MasterManifestError::DecodeFailed(format!(
                        "不支持的清单版本：{version}"
                    )));
                }
                schema_version = Some(version);
            }
            "release_id" => release_id = Some(unescape_field(value)?),
            "album_title" => album_title = unescape_field(value)?,
            "artist_name" => artist_name = unescape_field(value)?,
            "upc_ean" => upc_ean = field_to_opt(value)?,
            "sign_off" => {
                let parsed = MasterSignOffState::from_code(value).ok_or_else(|| {
                    MasterManifestError::DecodeFailed(format!("未知签核状态：{value}"))
                })?;
                sign_off_state = Some(parsed);
            }
            "target_formats" => {
                if !value.is_empty() {
                    for code in value.split(',') {
                        let fmt = MasterDeliveryFormat::from_code(code).ok_or_else(|| {
                            MasterManifestError::DecodeFailed(format!("未知交付格式：{code}"))
                        })?;
                        target_formats.insert(fmt);
                    }
                }
            }
            "track" => {
                let parts: Vec<&str> = value.split('|').collect();
                if parts.len() != 18 {
                    return Err(MasterManifestError::DecodeFailed(format!(
                        "曲目记录字段数应为 18，实际为 {}",
                        parts.len()
                    )));
                }
                let format = MasterDeliveryFormat::from_code(parts[4]).ok_or_else(|| {
                    MasterManifestError::DecodeFailed(format!("曲目未知格式：{}", parts[4]))
                })?;
                tracks.push(MasterTrackSpec {
                    track_id: unescape_field(parts[0])?,
                    track_number: parse_u16(parts[1], "track_number")?,
                    title: unescape_field(parts[2])?,
                    isrc: field_to_opt(parts[3])?,
                    format,
                    sample_rate_hz: parse_u32(parts[5], "sample_rate_hz")?,
                    bit_depth: parse_u16(parts[6], "bit_depth")?,
                    channel_count: parse_u8(parts[7], "channel_count")?,
                    duration_frames: parse_u64(parts[8], "duration_frames")?,
                    head_silence_ms: parse_u32(parts[9], "head_silence_ms")?,
                    tail_silence_ms: parse_u32(parts[10], "tail_silence_ms")?,
                    integrated_lufs: parse_f32_bits(parts[11], "integrated_lufs")?,
                    true_peak_dbtp: parse_f32_bits(parts[12], "true_peak_dbtp")?,
                    lra_lu: parse_f32_bits(parts[13], "lra_lu")?,
                    dc_offset_abs: parse_f32_bits(parts[14], "dc_offset_abs")?,
                    clipped_samples: parse_u64(parts[15], "clipped_samples")?,
                    sha256_hex: unescape_field(parts[16])?,
                    relative_path: unescape_field(parts[17])?,
                });
            }
            "meta" => {
                let Some((mk, mv)) = value.split_once('=') else {
                    return Err(MasterManifestError::DecodeFailed(
                        "元数据行格式无效".to_string(),
                    ));
                };
                metadata.insert(unescape_field(mk)?, unescape_field(mv)?);
            }
            _ => {
                return Err(MasterManifestError::DecodeFailed(format!(
                    "未知清单字段：{key}"
                )));
            }
        }
    }

    let schema_version = schema_version
        .ok_or_else(|| MasterManifestError::DecodeFailed("缺少 schema 字段".to_string()))?;
    let release_id = release_id
        .ok_or_else(|| MasterManifestError::DecodeFailed("缺少 release_id 字段".to_string()))?;
    let sign_off_state = sign_off_state
        .ok_or_else(|| MasterManifestError::DecodeFailed("缺少 sign_off 字段".to_string()))?;

    Ok(ReleaseMasterManifest {
        schema_version,
        release_id,
        album_title,
        artist_name,
        upc_ean,
        sign_off_state,
        target_formats,
        tracks,
        metadata,
    })
}
