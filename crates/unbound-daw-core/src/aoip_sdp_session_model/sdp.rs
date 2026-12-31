use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::types::{
    AoipProtocolProfile, AoipSdpError, DualLegTransport, MAX_CHANNELS_PER_STREAM,
    MulticastEndpoint, PcmEncoding, PtpClockRef, SdpAudioStream, StreamId,
};

fn is_supported_sample_rate(rate_hz: u32) -> bool {
    matches!(rate_hz, 44_100 | 48_000 | 88_200 | 96_000 | 192_000)
}

fn is_valid_ptime_micros(ptime_micros: u32) -> bool {
    matches!(ptime_micros, 125 | 250 | 500 | 1000 | 2000 | 4000)
}

fn is_multicast_ipv4(ip: [u8; 4]) -> bool {
    (224..=239).contains(&ip[0])
}

fn format_ipv4(ip: [u8; 4]) -> String {
    format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3])
}

fn parse_ipv4(text: &str, line: usize) -> Result<[u8; 4], AoipSdpError> {
    let mut parts = text.split('.');
    let mut out = [0u8; 4];
    for slot in &mut out {
        let part = parts.next().ok_or_else(|| AoipSdpError::ParseFailed {
            line,
            reason: format!("IPv4 地址段不足: {text}"),
        })?;
        *slot = part.parse::<u8>().map_err(|_| AoipSdpError::ParseFailed {
            line,
            reason: format!("IPv4 地址段非法: {part}"),
        })?;
    }
    if parts.next().is_some() {
        return Err(AoipSdpError::ParseFailed {
            line,
            reason: format!("IPv4 地址段过多: {text}"),
        });
    }
    Ok(out)
}

fn format_ptime_ms(ptime_micros: u32) -> String {
    if ptime_micros.is_multiple_of(1000) {
        (ptime_micros / 1000).to_string()
    } else {
        let whole = ptime_micros / 1000;
        let frac = ptime_micros % 1000;
        let raw = format!("{whole}.{frac:03}");
        raw.trim_end_matches('0').to_string()
    }
}

fn parse_ptime_micros(text: &str, line: usize) -> Result<u32, AoipSdpError> {
    if let Some((whole_str, frac_str)) = text.split_once('.') {
        let whole = whole_str
            .parse::<u32>()
            .map_err(|_| AoipSdpError::ParseFailed {
                line,
                reason: format!("ptime 整数部分非法: {text}"),
            })?;
        if frac_str.is_empty() || frac_str.len() > 3 {
            return Err(AoipSdpError::ParseFailed {
                line,
                reason: format!("ptime 小数精度不受支持: {text}"),
            });
        }
        let mut frac = frac_str
            .parse::<u32>()
            .map_err(|_| AoipSdpError::ParseFailed {
                line,
                reason: format!("ptime 小数部分非法: {text}"),
            })?;
        for _ in frac_str.len()..3 {
            frac = frac
                .checked_mul(10)
                .ok_or_else(|| AoipSdpError::ParseFailed {
                    line,
                    reason: format!("ptime 数值溢出: {text}"),
                })?;
        }
        whole
            .checked_mul(1000)
            .and_then(|v| v.checked_add(frac))
            .ok_or_else(|| AoipSdpError::ParseFailed {
                line,
                reason: format!("ptime 数值溢出: {text}"),
            })
    } else {
        let whole = text.parse::<u32>().map_err(|_| AoipSdpError::ParseFailed {
            line,
            reason: format!("ptime 非法: {text}"),
        })?;
        whole
            .checked_mul(1000)
            .ok_or_else(|| AoipSdpError::ParseFailed {
                line,
                reason: format!("ptime 数值溢出: {text}"),
            })
    }
}

fn profile_to_token(profile: AoipProtocolProfile) -> &'static str {
    match profile {
        AoipProtocolProfile::Aes67 => "aes67",
        AoipProtocolProfile::SmpteSt2110_30 => "st2110-30",
        AoipProtocolProfile::DanteAes67Compat => "dante-aes67",
        AoipProtocolProfile::Ravenna => "ravenna",
    }
}

fn profile_from_token(token: &str, line: usize) -> Result<AoipProtocolProfile, AoipSdpError> {
    match token {
        "aes67" => Ok(AoipProtocolProfile::Aes67),
        "st2110-30" => Ok(AoipProtocolProfile::SmpteSt2110_30),
        "dante-aes67" => Ok(AoipProtocolProfile::DanteAes67Compat),
        "ravenna" => Ok(AoipProtocolProfile::Ravenna),
        _ => Err(AoipSdpError::ParseFailed {
            line,
            reason: format!("未知 AoIP 协议配置: {token}"),
        }),
    }
}

fn encoding_to_token(encoding: PcmEncoding) -> &'static str {
    match encoding {
        PcmEncoding::L16 => "L16",
        PcmEncoding::L24 => "L24",
    }
}

fn encoding_from_token(token: &str, line: usize) -> Result<PcmEncoding, AoipSdpError> {
    match token {
        "L16" => Ok(PcmEncoding::L16),
        "L24" => Ok(PcmEncoding::L24),
        _ => Err(AoipSdpError::ParseFailed {
            line,
            reason: format!("不支持的 PCM 编码格式: {token}"),
        }),
    }
}

fn parse_error(line: usize, reason: impl Into<String>) -> AoipSdpError {
    AoipSdpError::ParseFailed {
        line,
        reason: reason.into(),
    }
}

fn write_media_leg(
    out: &mut String,
    stream: &SdpAudioStream,
    ep: MulticastEndpoint,
    ptime_ms: &str,
    mid: Option<&str>,
) {
    let _ = write!(
        out,
        "m=audio {} RTP/AVP {}\r\n",
        ep.udp_port, stream.payload_type
    );
    let _ = write!(out, "c=IN IP4 {}/32\r\n", format_ipv4(ep.ipv4));
    let _ = write!(
        out,
        "a=rtpmap:{} {}/{}/{}\r\n",
        stream.payload_type,
        encoding_to_token(stream.encoding),
        stream.sample_rate_hz,
        stream.channels
    );
    let _ = write!(out, "a=ptime:{ptime_ms}\r\n");
    let _ = write!(out, "a=maxptime:{ptime_ms}\r\n");
    let _ = write!(
        out,
        "a=mediaclk:direct={}\r\n",
        stream.clock_ref.ts_refclk_media_offset
    );
    let _ = write!(
        out,
        "a=ts-refclk:ptp=IEEE1588-2008:{}:{}\r\n",
        stream.clock_ref.grandmaster_id_hex, stream.clock_ref.domain
    );
    if let Some(mid_name) = mid {
        let _ = write!(out, "a=mid:{mid_name}\r\n");
    }
}

impl SdpAudioStream {
    pub fn validate(&self) -> Result<(), AoipSdpError> {
        if !is_supported_sample_rate(self.sample_rate_hz) {
            return Err(AoipSdpError::UnsupportedSampleRate(self.sample_rate_hz));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS_PER_STREAM {
            return Err(AoipSdpError::InvalidChannelCount(self.channels));
        }
        if !(96..=127).contains(&self.payload_type) {
            return Err(AoipSdpError::InvalidPayloadType(self.payload_type));
        }
        if !is_valid_ptime_micros(self.ptime_micros) {
            return Err(AoipSdpError::InvalidPtimeMicros(self.ptime_micros));
        }
        if !is_multicast_ipv4(self.transport.primary.ipv4) {
            return Err(AoipSdpError::InvalidMulticastAddress(
                self.transport.primary.ipv4,
            ));
        }
        if let Some(secondary) = self.transport.secondary
            && !is_multicast_ipv4(secondary.ipv4)
        {
            return Err(AoipSdpError::InvalidMulticastAddress(secondary.ipv4));
        }
        if self.clock_ref.domain > 127 {
            return Err(AoipSdpError::InvalidPtpDomain(self.clock_ref.domain));
        }
        Ok(())
    }

    pub fn render_sdp_text(&self) -> Result<String, AoipSdpError> {
        self.validate()?;
        let ptime_ms = format_ptime_ms(self.ptime_micros);
        let mut out = String::new();
        out.push_str("v=0\r\n");
        let _ = write!(
            out,
            "o={} {} {} IN IP4 {}\r\n",
            self.origin_user,
            self.origin_session_id,
            self.origin_session_version,
            format_ipv4(self.origin_unicast_ipv4)
        );
        let _ = write!(out, "s={}\r\n", self.session_name);
        out.push_str("t=0 0\r\n");
        let has_secondary = self.transport.secondary.is_some();
        let has_dup = self.transport.redundancy_st2022_7 && has_secondary;
        if has_dup {
            out.push_str("a=group:DUP primary secondary\r\n");
        }
        write_media_leg(
            &mut out,
            self,
            self.transport.primary,
            &ptime_ms,
            if has_dup { Some("primary") } else { None },
        );
        let _ = write!(
            out,
            "a=x-unbound-profile:{}\r\n",
            profile_to_token(self.profile)
        );
        for (idx, label) in self.channel_labels.iter().enumerate() {
            let _ = write!(out, "a=x-unbound-chlabel:{idx}:{label}\r\n");
        }
        out.push_str("a=sendonly\r\n");
        if let Some(secondary) = self.transport.secondary {
            write_media_leg(
                &mut out,
                self,
                secondary,
                &ptime_ms,
                if has_dup { Some("secondary") } else { None },
            );
            out.push_str("a=sendonly\r\n");
        }
        Ok(out)
    }

    pub fn parse_sdp_text(id: StreamId, sdp: &str) -> Result<Self, AoipSdpError> {
        let mut saw_version = false;
        let mut origin_user = String::new();
        let mut origin_session_id: Option<u64> = None;
        let mut origin_session_version: Option<u64> = None;
        let mut origin_unicast_ipv4: Option<[u8; 4]> = None;
        let mut session_name: Option<String> = None;
        let mut profile = AoipProtocolProfile::Aes67;
        let mut encoding: Option<PcmEncoding> = None;
        let mut sample_rate_hz: Option<u32> = None;
        let mut channels: Option<u8> = None;
        let mut payload_type: Option<u8> = None;
        let mut ptime_micros: Option<u32> = None;
        let mut primary_port: Option<u16> = None;
        let mut primary_ip: Option<[u8; 4]> = None;
        let mut secondary_port: Option<u16> = None;
        let mut secondary_ip: Option<[u8; 4]> = None;
        let mut redundancy_st2022_7 = false;
        let mut media_index: usize = 0;
        let mut domain: u8 = 0;
        let mut grandmaster_id_hex = String::from("00-00-00-FF-FE-00-00-00");
        let mut ts_refclk_media_offset: u64 = 0;
        let mut channel_label_map: BTreeMap<usize, String> = BTreeMap::new();
        let mut last_line: usize = 1;

        for (idx, raw_line) in sdp.lines().enumerate() {
            let line_no = idx + 1;
            last_line = line_no;
            let line = raw_line.trim_end_matches('\r').trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(parse_error(line_no, "缺少 '=' 分隔符"));
            };
            match key {
                "v" => {
                    if value != "0" {
                        return Err(parse_error(line_no, format!("不支持的 SDP 版本: {value}")));
                    }
                    saw_version = true;
                }
                "o" => {
                    let fields: Vec<&str> = value.split_whitespace().collect();
                    if fields.len() != 6 || fields[3] != "IN" || fields[4] != "IP4" {
                        return Err(parse_error(line_no, "origin 行格式非法"));
                    }
                    origin_user = fields[0].to_string();
                    origin_session_id = Some(
                        fields[1]
                            .parse::<u64>()
                            .map_err(|_| parse_error(line_no, "origin session_id 非法"))?,
                    );
                    origin_session_version = Some(
                        fields[2]
                            .parse::<u64>()
                            .map_err(|_| parse_error(line_no, "origin session_version 非法"))?,
                    );
                    origin_unicast_ipv4 = Some(parse_ipv4(fields[5], line_no)?);
                }
                "s" => {
                    session_name = Some(value.to_string());
                }
                "m" => {
                    let fields: Vec<&str> = value.split_whitespace().collect();
                    if fields.len() < 4 || fields[0] != "audio" || fields[2] != "RTP/AVP" {
                        return Err(parse_error(line_no, "m=audio 行格式非法"));
                    }
                    let port = fields[1]
                        .parse::<u16>()
                        .map_err(|_| parse_error(line_no, "UDP 端口非法"))?;
                    let pt = fields[3]
                        .parse::<u8>()
                        .map_err(|_| parse_error(line_no, "RTP payload type 非法"))?;
                    media_index += 1;
                    if media_index == 1 {
                        primary_port = Some(port);
                        payload_type = Some(pt);
                    } else if media_index == 2 {
                        secondary_port = Some(port);
                    } else {
                        return Err(parse_error(line_no, "不支持超过两条 m=audio 冗余流"));
                    }
                }
                "c" => {
                    let fields: Vec<&str> = value.split_whitespace().collect();
                    if fields.len() != 3 || fields[0] != "IN" || fields[1] != "IP4" {
                        return Err(parse_error(line_no, "c= 行格式非法"));
                    }
                    let ip_token = match fields[2].split_once('/') {
                        Some((ip_part, _ttl)) => ip_part,
                        None => fields[2],
                    };
                    let ip = parse_ipv4(ip_token, line_no)?;
                    if media_index == 2 {
                        secondary_ip = Some(ip);
                    } else {
                        primary_ip = Some(ip);
                    }
                }
                "a" => {
                    if value.starts_with("group:DUP") {
                        redundancy_st2022_7 = true;
                    } else if let Some(rest) = value.strip_prefix("rtpmap:") {
                        let Some((pt_str, fmt_str)) = rest.split_once(' ') else {
                            return Err(parse_error(line_no, "a=rtpmap 格式非法"));
                        };
                        let pt = pt_str
                            .parse::<u8>()
                            .map_err(|_| parse_error(line_no, "rtpmap payload type 非法"))?;
                        let mut parts = fmt_str.split('/');
                        let enc_tok = parts
                            .next()
                            .ok_or_else(|| parse_error(line_no, "rtpmap 缺少编码格式"))?;
                        let rate_tok = parts
                            .next()
                            .ok_or_else(|| parse_error(line_no, "rtpmap 缺少采样率"))?;
                        let ch_tok = parts
                            .next()
                            .ok_or_else(|| parse_error(line_no, "rtpmap 缺少通道数"))?;
                        if media_index <= 1 {
                            payload_type = Some(pt);
                            encoding = Some(encoding_from_token(enc_tok, line_no)?);
                            sample_rate_hz = Some(
                                rate_tok
                                    .parse::<u32>()
                                    .map_err(|_| parse_error(line_no, "rtpmap 采样率非法"))?,
                            );
                            channels = Some(
                                ch_tok
                                    .parse::<u8>()
                                    .map_err(|_| parse_error(line_no, "rtpmap 通道数非法"))?,
                            );
                        }
                    } else if let Some(rest) = value.strip_prefix("ptime:") {
                        if media_index <= 1 {
                            ptime_micros = Some(parse_ptime_micros(rest.trim(), line_no)?);
                        }
                    } else if let Some(rest) = value.strip_prefix("mediaclk:direct=") {
                        ts_refclk_media_offset = rest
                            .trim()
                            .parse::<u64>()
                            .map_err(|_| parse_error(line_no, "mediaclk direct 偏移非法"))?;
                    } else if let Some(rest) = value.strip_prefix("ts-refclk:ptp=IEEE1588-2008:") {
                        let trimmed = rest.trim();
                        if let Some((gm, dom_str)) = trimmed.rsplit_once(':') {
                            grandmaster_id_hex = gm.to_string();
                            domain = dom_str
                                .parse::<u8>()
                                .map_err(|_| parse_error(line_no, "PTP 时钟域非法"))?;
                        } else {
                            grandmaster_id_hex = trimmed.to_string();
                            domain = 0;
                        }
                    } else if let Some(rest) = value.strip_prefix("x-unbound-profile:") {
                        profile = profile_from_token(rest.trim(), line_no)?;
                    } else if let Some(rest) = value.strip_prefix("x-unbound-chlabel:") {
                        let Some((idx_str, label)) = rest.split_once(':') else {
                            return Err(parse_error(line_no, "通道标签格式非法"));
                        };
                        let label_idx = idx_str
                            .parse::<usize>()
                            .map_err(|_| parse_error(line_no, "通道标签索引非法"))?;
                        channel_label_map.insert(label_idx, label.to_string());
                    }
                }
                _ => {}
            }
        }

        if !saw_version {
            return Err(parse_error(last_line, "缺少必需的 v=0 行"));
        }
        let primary = MulticastEndpoint {
            ipv4: primary_ip.ok_or_else(|| parse_error(last_line, "缺少主链路 c=IN IP4 地址"))?,
            udp_port: primary_port.ok_or_else(|| parse_error(last_line, "缺少 m=audio 行"))?,
        };
        let secondary = match (secondary_ip, secondary_port) {
            (Some(ipv4), Some(udp_port)) => Some(MulticastEndpoint { ipv4, udp_port }),
            (None, None) => None,
            _ => {
                return Err(parse_error(last_line, "备链路 m=audio 与 c= 行不完整"));
            }
        };
        let channel_labels: Vec<String> = channel_label_map.into_values().collect();
        let stream = Self {
            id,
            session_name: session_name.ok_or_else(|| parse_error(last_line, "缺少 s= 会话名"))?,
            origin_user,
            origin_session_id: origin_session_id
                .ok_or_else(|| parse_error(last_line, "缺少 o= origin 行"))?,
            origin_session_version: origin_session_version
                .ok_or_else(|| parse_error(last_line, "缺少 o= session_version"))?,
            origin_unicast_ipv4: origin_unicast_ipv4
                .ok_or_else(|| parse_error(last_line, "缺少 o= 单播地址"))?,
            profile,
            encoding: encoding.ok_or_else(|| parse_error(last_line, "缺少 a=rtpmap 编码"))?,
            sample_rate_hz: sample_rate_hz
                .ok_or_else(|| parse_error(last_line, "缺少 a=rtpmap 采样率"))?,
            channels: channels.ok_or_else(|| parse_error(last_line, "缺少 a=rtpmap 通道数"))?,
            payload_type: payload_type
                .ok_or_else(|| parse_error(last_line, "缺少 RTP payload type"))?,
            ptime_micros: ptime_micros.ok_or_else(|| parse_error(last_line, "缺少 a=ptime 行"))?,
            transport: DualLegTransport {
                primary,
                secondary,
                redundancy_st2022_7,
            },
            clock_ref: PtpClockRef {
                domain,
                grandmaster_id_hex,
                ts_refclk_media_offset,
            },
            channel_labels,
        };
        stream.validate()?;
        Ok(stream)
    }

    pub fn packets_per_second(&self) -> Result<u32, AoipSdpError> {
        self.validate()?;
        Ok(1_000_000 / self.ptime_micros)
    }

    pub fn bytes_per_rtp_payload(&self) -> Result<usize, AoipSdpError> {
        self.validate()?;
        let bytes_per_sample = match self.encoding {
            PcmEncoding::L16 => 2usize,
            PcmEncoding::L24 => 3usize,
        };
        let samples_per_packet =
            (u64::from(self.sample_rate_hz) * u64::from(self.ptime_micros)) / 1_000_000;
        Ok(samples_per_packet as usize * usize::from(self.channels) * bytes_per_sample)
    }
}
