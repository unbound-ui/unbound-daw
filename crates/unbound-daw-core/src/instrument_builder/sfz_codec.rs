use std::collections::BTreeMap;

use crate::id::AudioAssetId;

use super::error::InstrumentBuilderError;
use super::types::{
    InstrumentBuilderDocument, KeyswitchGroupId, KeyswitchGroupSpec, KeyzoneEntry,
    RoundRobinPolicy, ZoneId, ZoneLoopMode, ZoneLoopSpec, ZoneTriggerKind,
};

fn encode_hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        out.push(nibble_to_hex(byte >> 4));
        out.push(nibble_to_hex(byte & 0x0f));
    }
    out
}

fn nibble_to_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn hex_to_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(encoded: &str) -> Option<String> {
    let bytes = encoded.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_to_nibble(bytes[i])?;
        let lo = hex_to_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    String::from_utf8(out).ok()
}

fn trigger_to_str(kind: ZoneTriggerKind) -> &'static str {
    match kind {
        ZoneTriggerKind::Attack => "attack",
        ZoneTriggerKind::Release => "release",
        ZoneTriggerKind::First => "first",
        ZoneTriggerKind::Legato => "legato",
    }
}

fn parse_trigger(raw: &str) -> Option<ZoneTriggerKind> {
    match raw {
        "attack" => Some(ZoneTriggerKind::Attack),
        "release" => Some(ZoneTriggerKind::Release),
        "first" => Some(ZoneTriggerKind::First),
        "legato" => Some(ZoneTriggerKind::Legato),
        _ => None,
    }
}

fn loop_mode_to_str(mode: ZoneLoopMode) -> &'static str {
    match mode {
        ZoneLoopMode::NoLoop => "no_loop",
        ZoneLoopMode::OneShot => "one_shot",
        ZoneLoopMode::LoopContinuous => "loop_continuous",
        ZoneLoopMode::LoopSustain => "loop_sustain",
    }
}

fn parse_loop_mode(raw: &str) -> Option<ZoneLoopMode> {
    match raw {
        "no_loop" => Some(ZoneLoopMode::NoLoop),
        "one_shot" => Some(ZoneLoopMode::OneShot),
        "loop_continuous" => Some(ZoneLoopMode::LoopContinuous),
        "loop_sustain" => Some(ZoneLoopMode::LoopSustain),
        _ => None,
    }
}

fn rr_policy_to_str(policy: RoundRobinPolicy) -> &'static str {
    match policy {
        RoundRobinPolicy::Off => "off",
        RoundRobinPolicy::Cycle => "cycle",
        RoundRobinPolicy::PingPong => "ping_pong",
        RoundRobinPolicy::DeterministicRandom => "deterministic_random",
    }
}

fn parse_rr_policy(raw: &str) -> Option<RoundRobinPolicy> {
    match raw {
        "off" => Some(RoundRobinPolicy::Off),
        "cycle" => Some(RoundRobinPolicy::Cycle),
        "ping_pong" => Some(RoundRobinPolicy::PingPong),
        "deterministic_random" => Some(RoundRobinPolicy::DeterministicRandom),
        _ => None,
    }
}

pub fn export_sfz_v2(doc: &InstrumentBuilderDocument) -> Result<String, InstrumentBuilderError> {
    doc.validate()?;

    let mut out = String::new();
    out.push_str("<control>\n");
    out.push_str(&format!(
        "ub_instrument_name_hex={}\n",
        encode_hex(&doc.instrument_name_zh)
    ));
    out.push_str(&format!(
        "ub_rr_policy={}\n",
        rr_policy_to_str(doc.round_robin_policy)
    ));
    if let Some(default_ks) = doc.default_keyswitch_group {
        out.push_str(&format!("ub_default_ks={}\n", default_ks.0));
    }

    for (key, value) in &doc.macro_params {
        out.push_str(&format!("ub_macro={}:{:.6}\n", encode_hex(key), value));
    }

    for spec in doc.keyswitch_groups.values() {
        out.push_str(&format!(
            "ub_ks_group={}:{}:{}:{}\n",
            spec.id.0,
            spec.trigger_midi_key,
            spec.color_slot,
            encode_hex(&spec.name_zh)
        ));
    }

    out.push_str("\n<global>\n");
    if doc.keyswitch_high_key > doc.keyswitch_low_key || !doc.keyswitch_groups.is_empty() {
        out.push_str(&format!(
            "sw_lokey={} sw_hikey={}\n",
            doc.keyswitch_low_key, doc.keyswitch_high_key
        ));
    }
    if let Some(default_ks) = doc.default_keyswitch_group
        && let Some(spec) = doc.keyswitch_groups.get(&default_ks)
    {
        out.push_str(&format!("sw_default={}\n", spec.trigger_midi_key));
    }

    let mut grouped: BTreeMap<(Option<u8>, ZoneTriggerKind, u8), Vec<&KeyzoneEntry>> =
        BTreeMap::new();
    for zone in doc.zones.values() {
        let key = (
            zone.keyswitch_group.map(|g| g.0),
            zone.trigger_kind,
            zone.round_robin_group,
        );
        grouped.entry(key).or_default().push(zone);
    }

    for ((ks_opt, trigger, rr_group), mut zones) in grouped {
        zones.sort_by_key(|z| {
            (
                z.low_key,
                z.high_key,
                z.low_vel,
                z.high_vel,
                z.round_robin_index,
                z.id.0,
            )
        });
        out.push_str("\n<group>\n");
        out.push_str(&format!(
            "trigger={} ub_rr_group={}\n",
            trigger_to_str(trigger),
            rr_group
        ));
        if let Some(ks_id) = ks_opt {
            if let Some(spec) = doc.keyswitch_groups.get(&KeyswitchGroupId(ks_id)) {
                out.push_str(&format!(
                    "sw_last={} ub_ks_id={}\n",
                    spec.trigger_midi_key, ks_id
                ));
            } else {
                out.push_str(&format!("ub_ks_id={ks_id}\n"));
            }
        }

        for zone in zones {
            out.push_str("\n<region>\n");
            out.push_str(&format!(
                "ub_zone_id={} ub_asset_id={} ub_label_hex={}\n",
                zone.id.0,
                zone.asset_id.get(),
                encode_hex(&zone.label_zh)
            ));
            out.push_str(&format!(
                "lokey={} hikey={} pitch_keycenter={}\n",
                zone.low_key, zone.high_key, zone.root_key
            ));
            out.push_str(&format!("lovel={} hivel={}\n", zone.low_vel, zone.high_vel));
            if zone.round_robin_total > 0 {
                out.push_str(&format!(
                    "seq_length={} seq_position={}\n",
                    zone.round_robin_total, zone.round_robin_index
                ));
            }
            if zone.tune_cents != 0 {
                out.push_str(&format!("tune={}\n", zone.tune_cents));
            }
            if zone.volume_db.abs() > f32::EPSILON {
                out.push_str(&format!("volume={:.4}\n", zone.volume_db));
            }
            if zone.pan.abs() > f32::EPSILON {
                out.push_str(&format!("pan={:.4}\n", zone.pan * 100.0));
            }
            out.push_str(&format!(
                "loop_mode={}\n",
                loop_mode_to_str(zone.loop_spec.mode)
            ));
            if zone.loop_spec.sample_start_frame > 0 {
                out.push_str(&format!("offset={}\n", zone.loop_spec.sample_start_frame));
            }
            if zone.loop_spec.sample_end_frame > 0 {
                out.push_str(&format!("end={}\n", zone.loop_spec.sample_end_frame));
            }
            if matches!(
                zone.loop_spec.mode,
                ZoneLoopMode::LoopContinuous | ZoneLoopMode::LoopSustain
            ) {
                out.push_str(&format!(
                    "loop_start={} loop_end={}\n",
                    zone.loop_spec.loop_start_frame, zone.loop_spec.loop_end_frame
                ));
            }
            if zone.loop_spec.crossfade_frames > 0 {
                let xfade_sec = f64::from(zone.loop_spec.crossfade_frames) / 48_000.0;
                out.push_str(&format!(
                    "loop_crossfade={xfade_sec:.6} ub_loop_xfade_frames={}\n",
                    zone.loop_spec.crossfade_frames
                ));
            }
            if zone.loop_spec.seam_correlation.abs() > f32::EPSILON {
                out.push_str(&format!(
                    "ub_seam_corr={:.6}\n",
                    zone.loop_spec.seam_correlation
                ));
            }
            if !zone.sample_rel_path.is_empty() {
                out.push_str(&format!("sample={}\n", zone.sample_rel_path));
            }
        }
    }

    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SectionKind {
    None,
    Control,
    Global,
    Group,
    Region,
}

#[derive(Debug, Clone, Default)]
struct InheritedDefaults {
    low_key: Option<u8>,
    high_key: Option<u8>,
    root_key: Option<u8>,
    low_vel: Option<u8>,
    high_vel: Option<u8>,
    rr_group: Option<u8>,
    rr_index: Option<u8>,
    rr_total: Option<u8>,
    trigger: Option<ZoneTriggerKind>,
    ks_id: Option<u8>,
    sw_last: Option<u8>,
    tune_cents: Option<i16>,
    volume_db: Option<f32>,
    pan: Option<f32>,
    loop_mode: Option<ZoneLoopMode>,
    offset: Option<u64>,
    end: Option<u64>,
    loop_start: Option<u64>,
    loop_end: Option<u64>,
    loop_xfade_frames: Option<u32>,
    seam_corr: Option<f32>,
}

#[derive(Debug, Clone, Default)]
struct RegionBuilder {
    zone_id: Option<u64>,
    asset_id: Option<u64>,
    label_zh: Option<String>,
    sample_rel_path: String,
    low_key: Option<u8>,
    high_key: Option<u8>,
    root_key: Option<u8>,
    low_vel: Option<u8>,
    high_vel: Option<u8>,
    rr_group: Option<u8>,
    rr_index: Option<u8>,
    rr_total: Option<u8>,
    trigger: Option<ZoneTriggerKind>,
    ks_id: Option<u8>,
    sw_last: Option<u8>,
    tune_cents: Option<i16>,
    volume_db: Option<f32>,
    pan: Option<f32>,
    loop_mode: Option<ZoneLoopMode>,
    offset: Option<u64>,
    end: Option<u64>,
    loop_start: Option<u64>,
    loop_end: Option<u64>,
    loop_xfade_frames: Option<u32>,
    seam_corr: Option<f32>,
}

impl RegionBuilder {
    fn from_defaults(group: &InheritedDefaults, global: &InheritedDefaults) -> Self {
        Self {
            zone_id: None,
            asset_id: None,
            label_zh: None,
            sample_rel_path: String::new(),
            low_key: group.low_key.or(global.low_key),
            high_key: group.high_key.or(global.high_key),
            root_key: group.root_key.or(global.root_key),
            low_vel: group.low_vel.or(global.low_vel),
            high_vel: group.high_vel.or(global.high_vel),
            rr_group: group.rr_group.or(global.rr_group),
            rr_index: group.rr_index.or(global.rr_index),
            rr_total: group.rr_total.or(global.rr_total),
            trigger: group.trigger.or(global.trigger),
            ks_id: group.ks_id.or(global.ks_id),
            sw_last: group.sw_last.or(global.sw_last),
            tune_cents: group.tune_cents.or(global.tune_cents),
            volume_db: group.volume_db.or(global.volume_db),
            pan: group.pan.or(global.pan),
            loop_mode: group.loop_mode.or(global.loop_mode),
            offset: group.offset.or(global.offset),
            end: group.end.or(global.end),
            loop_start: group.loop_start.or(global.loop_start),
            loop_end: group.loop_end.or(global.loop_end),
            loop_xfade_frames: group.loop_xfade_frames.or(global.loop_xfade_frames),
            seam_corr: group.seam_corr.or(global.seam_corr),
        }
    }

    fn finish(
        self,
        next_auto_id: &mut u64,
        ks_by_trigger: &BTreeMap<u8, KeyswitchGroupId>,
    ) -> KeyzoneEntry {
        let id = match self.zone_id {
            Some(explicit) => {
                if explicit >= *next_auto_id {
                    *next_auto_id = explicit.saturating_add(1);
                }
                ZoneId(explicit)
            }
            None => {
                let id = ZoneId(*next_auto_id);
                *next_auto_id = next_auto_id.saturating_add(1);
                id
            }
        };
        let low_key = self.low_key.unwrap_or(0).min(127);
        let high_key = self.high_key.unwrap_or(127).min(127).max(low_key);
        let root_key = self.root_key.unwrap_or(low_key).min(127);
        let low_vel = self.low_vel.unwrap_or(0).min(127);
        let high_vel = self.high_vel.unwrap_or(127).min(127).max(low_vel);
        let ks_group = self.ks_id.map(KeyswitchGroupId).or_else(|| {
            self.sw_last
                .and_then(|key| ks_by_trigger.get(&key).copied())
        });
        let rr_total = self.rr_total.unwrap_or(0);
        let rr_index = if rr_total > 0 {
            self.rr_index.unwrap_or(1).clamp(1, rr_total)
        } else {
            self.rr_index.unwrap_or(0)
        };
        let asset_raw = self.asset_id.unwrap_or(id.0.max(1));

        KeyzoneEntry {
            id,
            label_zh: self.label_zh.unwrap_or_default(),
            asset_id: AudioAssetId::new(asset_raw),
            sample_rel_path: self.sample_rel_path,
            root_key,
            low_key,
            high_key,
            low_vel,
            high_vel,
            round_robin_group: self.rr_group.unwrap_or(0),
            round_robin_index: rr_index,
            round_robin_total: rr_total,
            trigger_kind: self.trigger.unwrap_or(ZoneTriggerKind::Attack),
            keyswitch_group: ks_group,
            tune_cents: self.tune_cents.unwrap_or(0).clamp(-1200, 1200),
            volume_db: self.volume_db.filter(|v| v.is_finite()).unwrap_or(0.0),
            pan: self
                .pan
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
                .clamp(-1.0, 1.0),
            loop_spec: ZoneLoopSpec {
                mode: self.loop_mode.unwrap_or(ZoneLoopMode::NoLoop),
                sample_start_frame: self.offset.unwrap_or(0),
                sample_end_frame: self.end.unwrap_or(0),
                loop_start_frame: self.loop_start.unwrap_or(0),
                loop_end_frame: self.loop_end.unwrap_or(0),
                crossfade_frames: self.loop_xfade_frames.unwrap_or(0),
                seam_correlation: self.seam_corr.filter(|v| v.is_finite()).unwrap_or(0.0),
            },
        }
    }
}

fn apply_opcode_to_defaults(
    target: &mut InheritedDefaults,
    key: &str,
    val: &str,
    line_no: usize,
) -> Result<(), InstrumentBuilderError> {
    match key {
        "lokey" => target.low_key = Some(parse_u8(val, line_no, key)?),
        "hikey" => target.high_key = Some(parse_u8(val, line_no, key)?),
        "pitch_keycenter" => target.root_key = Some(parse_u8(val, line_no, key)?),
        "lovel" => target.low_vel = Some(parse_u8(val, line_no, key)?),
        "hivel" => target.high_vel = Some(parse_u8(val, line_no, key)?),
        "ub_rr_group" => target.rr_group = Some(parse_u8(val, line_no, key)?),
        "seq_position" => target.rr_index = Some(parse_u8(val, line_no, key)?),
        "seq_length" => target.rr_total = Some(parse_u8(val, line_no, key)?),
        "trigger" => {
            target.trigger =
                Some(
                    parse_trigger(val).ok_or_else(|| InstrumentBuilderError::SfzParseError {
                        line: line_no,
                        reason: format!("unknown trigger value: {val}"),
                    })?,
                );
        }
        "ub_ks_id" => target.ks_id = Some(parse_u8(val, line_no, key)?),
        "sw_last" => target.sw_last = Some(parse_u8(val, line_no, key)?),
        "tune" => target.tune_cents = Some(parse_i16(val, line_no, key)?),
        "volume" => target.volume_db = Some(parse_f32(val, line_no, key)?),
        "pan" => target.pan = Some((parse_f32(val, line_no, key)?) / 100.0),
        "loop_mode" => {
            target.loop_mode = Some(parse_loop_mode(val).ok_or_else(|| {
                InstrumentBuilderError::SfzParseError {
                    line: line_no,
                    reason: format!("unknown loop_mode value: {val}"),
                }
            })?);
        }
        "offset" => target.offset = Some(parse_u64(val, line_no, key)?),
        "end" => target.end = Some(parse_u64(val, line_no, key)?),
        "loop_start" => target.loop_start = Some(parse_u64(val, line_no, key)?),
        "loop_end" => target.loop_end = Some(parse_u64(val, line_no, key)?),
        "ub_loop_xfade_frames" => target.loop_xfade_frames = Some(parse_u32(val, line_no, key)?),
        "loop_crossfade" => {
            if target.loop_xfade_frames.is_none() {
                let seconds = parse_f32(val, line_no, key)?;
                if seconds >= 0.0 && seconds.is_finite() {
                    target.loop_xfade_frames = Some((seconds * 48_000.0).round() as u32);
                }
            }
        }
        "ub_seam_corr" => target.seam_corr = Some(parse_f32(val, line_no, key)?),
        _ => {}
    }
    Ok(())
}

fn parse_u8(val: &str, line: usize, key: &str) -> Result<u8, InstrumentBuilderError> {
    val.parse::<u8>()
        .map_err(|_| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid integer for {key}: {val}"),
        })
}

fn parse_i16(val: &str, line: usize, key: &str) -> Result<i16, InstrumentBuilderError> {
    val.parse::<i16>()
        .map_err(|_| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid signed integer for {key}: {val}"),
        })
}

fn parse_u32(val: &str, line: usize, key: &str) -> Result<u32, InstrumentBuilderError> {
    val.parse::<u32>()
        .map_err(|_| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid u32 for {key}: {val}"),
        })
}

fn parse_u64(val: &str, line: usize, key: &str) -> Result<u64, InstrumentBuilderError> {
    val.parse::<u64>()
        .map_err(|_| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid u64 for {key}: {val}"),
        })
}

fn parse_f32(val: &str, line: usize, key: &str) -> Result<f32, InstrumentBuilderError> {
    val.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid finite float for {key}: {val}"),
        })
}

fn parse_f64(val: &str, line: usize, key: &str) -> Result<f64, InstrumentBuilderError> {
    val.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| InstrumentBuilderError::SfzParseError {
            line,
            reason: format!("invalid finite float for {key}: {val}"),
        })
}

fn flush_region(
    current: &mut Option<RegionBuilder>,
    doc: &mut InstrumentBuilderDocument,
    next_auto_id: &mut u64,
    ks_by_trigger: &BTreeMap<u8, KeyswitchGroupId>,
) {
    if let Some(builder) = current.take() {
        let entry = builder.finish(next_auto_id, ks_by_trigger);
        doc.zones.insert(entry.id, entry);
    }
}

pub fn parse_sfz_v2(sfz_text: &str) -> Result<InstrumentBuilderDocument, InstrumentBuilderError> {
    let mut doc = InstrumentBuilderDocument::default();
    let mut section = SectionKind::None;
    let mut global_defaults = InheritedDefaults::default();
    let mut group_defaults = InheritedDefaults::default();
    let mut current_region: Option<RegionBuilder> = None;
    let mut next_auto_id: u64 = 1;
    let mut ks_by_trigger: BTreeMap<u8, KeyswitchGroupId> = BTreeMap::new();

    for (idx, raw_line) in sfz_text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('<') && line.ends_with('>') {
            flush_region(
                &mut current_region,
                &mut doc,
                &mut next_auto_id,
                &ks_by_trigger,
            );
            match line {
                "<control>" => section = SectionKind::Control,
                "<global>" => section = SectionKind::Global,
                "<group>" => {
                    section = SectionKind::Group;
                    group_defaults = InheritedDefaults::default();
                }
                "<region>" => {
                    section = SectionKind::Region;
                    current_region = Some(RegionBuilder::from_defaults(
                        &group_defaults,
                        &global_defaults,
                    ));
                }
                _ => {
                    return Err(InstrumentBuilderError::SfzParseError {
                        line: line_no,
                        reason: format!("unsupported header: {line}"),
                    });
                }
            }
            continue;
        }

        if let Some(sample_path) = line.strip_prefix("sample=") {
            if section == SectionKind::Region
                && let Some(region) = current_region.as_mut()
            {
                region.sample_rel_path = sample_path.trim().to_string();
            }
            continue;
        }

        for token in line.split_whitespace() {
            let Some((key, val)) = token.split_once('=') else {
                continue;
            };
            match section {
                SectionKind::Control => match key {
                    "ub_instrument_name_hex" => {
                        doc.instrument_name_zh = decode_hex(val).ok_or_else(|| {
                            InstrumentBuilderError::SfzParseError {
                                line: line_no,
                                reason: String::from("invalid hex instrument name"),
                            }
                        })?;
                    }
                    "ub_rr_policy" => {
                        doc.round_robin_policy = parse_rr_policy(val).ok_or_else(|| {
                            InstrumentBuilderError::SfzParseError {
                                line: line_no,
                                reason: format!("unknown rr policy: {val}"),
                            }
                        })?;
                    }
                    "ub_default_ks" => {
                        doc.default_keyswitch_group =
                            Some(KeyswitchGroupId(parse_u8(val, line_no, key)?));
                    }
                    "ub_macro" => {
                        if let Some((hex_k, num_s)) = val.split_once(':') {
                            let name = decode_hex(hex_k).ok_or_else(|| {
                                InstrumentBuilderError::SfzParseError {
                                    line: line_no,
                                    reason: String::from("invalid hex macro key"),
                                }
                            })?;
                            let value = parse_f64(num_s, line_no, key)?;
                            doc.macro_params.insert(name, value);
                        }
                    }
                    "ub_ks_group" => {
                        let parts: Vec<&str> = val.splitn(4, ':').collect();
                        if parts.len() == 4 {
                            let id = KeyswitchGroupId(parse_u8(parts[0], line_no, key)?);
                            let trigger_midi_key = parse_u8(parts[1], line_no, key)?;
                            let color_slot = parse_u8(parts[2], line_no, key)?;
                            let name_zh = decode_hex(parts[3]).ok_or_else(|| {
                                InstrumentBuilderError::SfzParseError {
                                    line: line_no,
                                    reason: String::from("invalid hex keyswitch name"),
                                }
                            })?;
                            ks_by_trigger.insert(trigger_midi_key, id);
                            doc.keyswitch_groups.insert(
                                id,
                                KeyswitchGroupSpec {
                                    id,
                                    name_zh,
                                    trigger_midi_key,
                                    color_slot,
                                },
                            );
                        }
                    }
                    _ => {}
                },
                SectionKind::Global => match key {
                    "sw_lokey" => doc.keyswitch_low_key = parse_u8(val, line_no, key)?,
                    "sw_hikey" => doc.keyswitch_high_key = parse_u8(val, line_no, key)?,
                    "sw_default" => {
                        let trigger = parse_u8(val, line_no, key)?;
                        if doc.default_keyswitch_group.is_none()
                            && let Some(&id) = ks_by_trigger.get(&trigger)
                        {
                            doc.default_keyswitch_group = Some(id);
                        }
                    }
                    _ => apply_opcode_to_defaults(&mut global_defaults, key, val, line_no)?,
                },
                SectionKind::Group => {
                    apply_opcode_to_defaults(&mut group_defaults, key, val, line_no)?;
                }
                SectionKind::Region => {
                    if let Some(region) = current_region.as_mut() {
                        match key {
                            "ub_zone_id" => region.zone_id = Some(parse_u64(val, line_no, key)?),
                            "ub_asset_id" => region.asset_id = Some(parse_u64(val, line_no, key)?),
                            "ub_label_hex" => {
                                region.label_zh = Some(decode_hex(val).ok_or_else(|| {
                                    InstrumentBuilderError::SfzParseError {
                                        line: line_no,
                                        reason: String::from("invalid hex zone label"),
                                    }
                                })?);
                            }
                            "lokey" => region.low_key = Some(parse_u8(val, line_no, key)?),
                            "hikey" => region.high_key = Some(parse_u8(val, line_no, key)?),
                            "pitch_keycenter" => {
                                region.root_key = Some(parse_u8(val, line_no, key)?)
                            }
                            "lovel" => region.low_vel = Some(parse_u8(val, line_no, key)?),
                            "hivel" => region.high_vel = Some(parse_u8(val, line_no, key)?),
                            "ub_rr_group" => region.rr_group = Some(parse_u8(val, line_no, key)?),
                            "seq_position" => region.rr_index = Some(parse_u8(val, line_no, key)?),
                            "seq_length" => region.rr_total = Some(parse_u8(val, line_no, key)?),
                            "trigger" => {
                                region.trigger = Some(parse_trigger(val).ok_or_else(|| {
                                    InstrumentBuilderError::SfzParseError {
                                        line: line_no,
                                        reason: format!("unknown trigger value: {val}"),
                                    }
                                })?);
                            }
                            "ub_ks_id" => region.ks_id = Some(parse_u8(val, line_no, key)?),
                            "sw_last" => region.sw_last = Some(parse_u8(val, line_no, key)?),
                            "tune" => region.tune_cents = Some(parse_i16(val, line_no, key)?),
                            "volume" => region.volume_db = Some(parse_f32(val, line_no, key)?),
                            "pan" => region.pan = Some(parse_f32(val, line_no, key)? / 100.0),
                            "loop_mode" => {
                                region.loop_mode = Some(parse_loop_mode(val).ok_or_else(|| {
                                    InstrumentBuilderError::SfzParseError {
                                        line: line_no,
                                        reason: format!("unknown loop_mode value: {val}"),
                                    }
                                })?);
                            }
                            "offset" => region.offset = Some(parse_u64(val, line_no, key)?),
                            "end" => region.end = Some(parse_u64(val, line_no, key)?),
                            "loop_start" => region.loop_start = Some(parse_u64(val, line_no, key)?),
                            "loop_end" => region.loop_end = Some(parse_u64(val, line_no, key)?),
                            "ub_loop_xfade_frames" => {
                                region.loop_xfade_frames = Some(parse_u32(val, line_no, key)?)
                            }
                            "loop_crossfade" => {
                                if region.loop_xfade_frames.is_none() {
                                    let seconds = parse_f32(val, line_no, key)?;
                                    if seconds >= 0.0 && seconds.is_finite() {
                                        region.loop_xfade_frames =
                                            Some((seconds * 48_000.0).round() as u32);
                                    }
                                }
                            }
                            "ub_seam_corr" => {
                                region.seam_corr = Some(parse_f32(val, line_no, key)?)
                            }
                            _ => {}
                        }
                    }
                }
                SectionKind::None => {}
            }
        }
    }

    flush_region(
        &mut current_region,
        &mut doc,
        &mut next_auto_id,
        &ks_by_trigger,
    );
    doc.validate()?;
    Ok(doc)
}
