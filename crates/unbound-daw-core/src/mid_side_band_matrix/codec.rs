use super::error::MidSideMatrixError;
use super::matrix::{fnv1a_64_bytes, validate_matrix_state};
use super::model::{
    AuditionSlot, MatrixBandConfig, MidSideBandMatrixState, RouteDestination, StemLane,
    StemRouteRule,
};

const CODEC_HEADER: &str = "MS_MATRIX_V1";

fn hex_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(TABLE[(b >> 4) as usize] as char);
        out.push(TABLE[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn hex_decode(input: &str) -> Result<Vec<u8>, MidSideMatrixError> {
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(MidSideMatrixError::MalformedPayload(
            "十六进制字段长度为奇数".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let Some(hi) = hex_nibble(bytes[i]) else {
            return Err(MidSideMatrixError::MalformedPayload(
                "十六进制字段包含非法字符".to_string(),
            ));
        };
        let Some(lo) = hex_nibble(bytes[i + 1]) else {
            return Err(MidSideMatrixError::MalformedPayload(
                "十六进制字段包含非法字符".to_string(),
            ));
        };
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn parse_u64(s: &str, field: &str) -> Result<u64, MidSideMatrixError> {
    s.parse::<u64>()
        .map_err(|_| MidSideMatrixError::MalformedPayload(format!("无法解析字段 {field}")))
}

fn parse_u32(s: &str, field: &str) -> Result<u32, MidSideMatrixError> {
    s.parse::<u32>()
        .map_err(|_| MidSideMatrixError::MalformedPayload(format!("无法解析字段 {field}")))
}

fn parse_u16(s: &str, field: &str) -> Result<u16, MidSideMatrixError> {
    s.parse::<u16>()
        .map_err(|_| MidSideMatrixError::MalformedPayload(format!("无法解析字段 {field}")))
}

fn parse_u8(s: &str, field: &str) -> Result<u8, MidSideMatrixError> {
    s.parse::<u8>()
        .map_err(|_| MidSideMatrixError::MalformedPayload(format!("无法解析字段 {field}")))
}

fn parse_bool(s: &str, field: &str) -> Result<bool, MidSideMatrixError> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(MidSideMatrixError::MalformedPayload(format!(
            "布尔字段 {field} 值非法"
        ))),
    }
}

fn parse_f32_bits(s: &str, field: &str) -> Result<f32, MidSideMatrixError> {
    let bits = u32::from_str_radix(s, 16)
        .map_err(|_| MidSideMatrixError::MalformedPayload(format!("浮点位字段 {field} 非法")))?;
    Ok(f32::from_bits(bits))
}

fn encode_band(out: &mut String, prefix: &str, band: &MatrixBandConfig) {
    out.push_str(prefix);
    out.push('|');
    out.push_str(&band.band_id.to_string());
    out.push('|');
    out.push_str(&hex_encode(band.label.as_bytes()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.low_hz.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.high_hz.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.mid_gain_db.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.side_gain_db.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.stereo_width.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.mid_pan.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.side_pan.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", band.side_phase_deg.to_bits()));
    out.push('|');
    out.push_str(if band.side_phase_invert { "1" } else { "0" });
    out.push('|');
    out.push_str(if band.mid_muted { "1" } else { "0" });
    out.push('|');
    out.push_str(if band.side_muted { "1" } else { "0" });
    out.push('|');
    out.push_str(if band.mid_solo { "1" } else { "0" });
    out.push('|');
    out.push_str(if band.side_solo { "1" } else { "0" });
    out.push('|');
    out.push_str(if band.enabled { "1" } else { "0" });
    out.push('\n');
}

fn decode_band(parts: &[&str]) -> Result<MatrixBandConfig, MidSideMatrixError> {
    if parts.len() != 17 {
        return Err(MidSideMatrixError::MalformedPayload(
            "频段记录字段数量不匹配".to_string(),
        ));
    }
    let label_bytes = hex_decode(parts[2])?;
    let label = String::from_utf8(label_bytes)
        .map_err(|_| MidSideMatrixError::MalformedPayload("频段名称 UTF-8 编码无效".to_string()))?;
    Ok(MatrixBandConfig {
        band_id: parse_u32(parts[1], "band_id")?,
        label,
        low_hz: parse_f32_bits(parts[3], "low_hz")?,
        high_hz: parse_f32_bits(parts[4], "high_hz")?,
        mid_gain_db: parse_f32_bits(parts[5], "mid_gain_db")?,
        side_gain_db: parse_f32_bits(parts[6], "side_gain_db")?,
        stereo_width: parse_f32_bits(parts[7], "stereo_width")?,
        mid_pan: parse_f32_bits(parts[8], "mid_pan")?,
        side_pan: parse_f32_bits(parts[9], "side_pan")?,
        side_phase_deg: parse_f32_bits(parts[10], "side_phase_deg")?,
        side_phase_invert: parse_bool(parts[11], "side_phase_invert")?,
        mid_muted: parse_bool(parts[12], "mid_muted")?,
        side_muted: parse_bool(parts[13], "side_muted")?,
        mid_solo: parse_bool(parts[14], "mid_solo")?,
        side_solo: parse_bool(parts[15], "side_solo")?,
        enabled: parse_bool(parts[16], "enabled")?,
    })
}

fn encode_route(out: &mut String, prefix: &str, rule: &StemRouteRule) {
    out.push_str(prefix);
    out.push('|');
    out.push_str(&rule.route_id.to_string());
    out.push('|');
    out.push_str(&rule.source_lane.code().to_string());
    out.push('|');
    match rule.band_id {
        Some(id) => out.push_str(&id.to_string()),
        None => out.push('-'),
    }
    out.push('|');
    match rule.destination {
        RouteDestination::Master => out.push_str("M:0"),
        RouteDestination::SubBus(idx) => {
            out.push_str("B:");
            out.push_str(&idx.to_string());
        }
        RouteDestination::DirectStemOut(idx) => {
            out.push_str("D:");
            out.push_str(&idx.to_string());
        }
        RouteDestination::SidechainSend(idx) => {
            out.push_str("S:");
            out.push_str(&idx.to_string());
        }
    }
    out.push('|');
    out.push_str(&format!("{:08x}", rule.send_gain_db.to_bits()));
    out.push('|');
    out.push_str(&format!("{:08x}", rule.pan.to_bits()));
    out.push('|');
    out.push_str(if rule.muted { "1" } else { "0" });
    out.push('|');
    out.push_str(if rule.solo { "1" } else { "0" });
    out.push('|');
    out.push_str(if rule.phase_invert { "1" } else { "0" });
    out.push('|');
    out.push_str(if rule.enabled { "1" } else { "0" });
    out.push('\n');
}

fn decode_destination(raw: &str) -> Result<RouteDestination, MidSideMatrixError> {
    let Some((kind, idx_str)) = raw.split_once(':') else {
        return Err(MidSideMatrixError::MalformedPayload(
            "路由目标格式无效".to_string(),
        ));
    };
    let idx = parse_u16(idx_str, "destination_index")?;
    match kind {
        "M" => Ok(RouteDestination::Master),
        "B" => Ok(RouteDestination::SubBus(idx)),
        "D" => Ok(RouteDestination::DirectStemOut(idx)),
        "S" => Ok(RouteDestination::SidechainSend(idx)),
        _ => Err(MidSideMatrixError::MalformedPayload(
            "未知的路由目标类型".to_string(),
        )),
    }
}

fn decode_route(parts: &[&str]) -> Result<StemRouteRule, MidSideMatrixError> {
    if parts.len() != 11 {
        return Err(MidSideMatrixError::MalformedPayload(
            "路由记录字段数量不匹配".to_string(),
        ));
    }
    let lane_code = parse_u8(parts[2], "source_lane")?;
    let Some(source_lane) = StemLane::from_code(lane_code) else {
        return Err(MidSideMatrixError::MalformedPayload(
            "未知的分轨通道编码".to_string(),
        ));
    };
    let band_id = if parts[3] == "-" {
        None
    } else {
        Some(parse_u32(parts[3], "band_id")?)
    };
    Ok(StemRouteRule {
        route_id: parse_u32(parts[1], "route_id")?,
        source_lane,
        band_id,
        destination: decode_destination(parts[4])?,
        send_gain_db: parse_f32_bits(parts[5], "send_gain_db")?,
        pan: parse_f32_bits(parts[6], "pan")?,
        muted: parse_bool(parts[7], "muted")?,
        solo: parse_bool(parts[8], "solo")?,
        phase_invert: parse_bool(parts[9], "phase_invert")?,
        enabled: parse_bool(parts[10], "enabled")?,
    })
}

pub fn encode_matrix_state(state: &MidSideBandMatrixState) -> Result<String, MidSideMatrixError> {
    validate_matrix_state(state)?;
    let mut body = String::new();
    body.push_str(CODEC_HEADER);
    body.push('|');
    body.push_str(&state.schema_version.to_string());
    body.push('|');
    body.push_str(&state.matrix_id.to_string());
    body.push('|');
    body.push_str(&state.active_slot.code().to_string());
    body.push('|');
    body.push_str(&state.next_snapshot_id.to_string());
    body.push('\n');
    for band in &state.slot_a_bands {
        encode_band(&mut body, "BA", band);
    }
    for band in &state.slot_b_bands {
        encode_band(&mut body, "BB", band);
    }
    for rule in &state.slot_a_routes {
        encode_route(&mut body, "RA", rule);
    }
    for rule in &state.slot_b_routes {
        encode_route(&mut body, "RB", rule);
    }
    let checksum = fnv1a_64_bytes(body.as_bytes());
    body.push_str(&format!("CHK|{checksum:016x}\n"));
    Ok(body)
}

pub fn decode_matrix_state(raw: &str) -> Result<MidSideBandMatrixState, MidSideMatrixError> {
    let Some(chk_pos) = raw.rfind("CHK|") else {
        return Err(MidSideMatrixError::MalformedPayload(
            "缺少校验和尾部字段".to_string(),
        ));
    };
    let body = &raw[..chk_pos];
    let chk_line = raw[chk_pos..].trim();
    let Some(expected_hex) = chk_line.strip_prefix("CHK|") else {
        return Err(MidSideMatrixError::MalformedPayload(
            "校验和尾部格式无效".to_string(),
        ));
    };
    let expected = u64::from_str_radix(expected_hex, 16)
        .map_err(|_| MidSideMatrixError::MalformedPayload("校验和不是合法十六进制".to_string()))?;
    let actual = fnv1a_64_bytes(body.as_bytes());
    if expected != actual {
        return Err(MidSideMatrixError::ChecksumMismatch { expected, actual });
    }

    let mut lines = body.lines();
    let Some(header_line) = lines.next() else {
        return Err(MidSideMatrixError::MalformedPayload(
            "缺少文件头".to_string(),
        ));
    };
    let header_parts: Vec<&str> = header_line.split('|').collect();
    if header_parts.len() != 5 || header_parts[0] != CODEC_HEADER {
        return Err(MidSideMatrixError::MalformedPayload(
            "文件头标识或字段数无效".to_string(),
        ));
    }
    let schema_version = parse_u16(header_parts[1], "schema_version")?;
    let matrix_id = parse_u64(header_parts[2], "matrix_id")?;
    let slot_code = parse_u8(header_parts[3], "active_slot")?;
    let Some(active_slot) = AuditionSlot::from_code(slot_code) else {
        return Err(MidSideMatrixError::MalformedPayload(
            "未知的试听槽位编码".to_string(),
        ));
    };
    let next_snapshot_id = parse_u64(header_parts[4], "next_snapshot_id")?;

    let mut slot_a_bands = Vec::new();
    let mut slot_b_bands = Vec::new();
    let mut slot_a_routes = Vec::new();
    let mut slot_b_routes = Vec::new();

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        match parts[0] {
            "BA" => slot_a_bands.push(decode_band(&parts)?),
            "BB" => slot_b_bands.push(decode_band(&parts)?),
            "RA" => slot_a_routes.push(decode_route(&parts)?),
            "RB" => slot_b_routes.push(decode_route(&parts)?),
            _ => {
                return Err(MidSideMatrixError::MalformedPayload(
                    "存在未知的记录类型前缀".to_string(),
                ));
            }
        }
    }

    let state = MidSideBandMatrixState {
        schema_version,
        matrix_id,
        active_slot,
        slot_a_bands,
        slot_b_bands,
        slot_a_routes,
        slot_b_routes,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        next_snapshot_id,
    };
    validate_matrix_state(&state)?;
    Ok(state)
}
