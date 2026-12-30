use std::collections::BTreeMap;
use std::fmt::Write;

use crate::autosave::fnv1a_64;

use super::{
    ArticulationGroupBlueprint, ArticulationMode, ArticulationSlotBlueprint, CcCurveShape,
    CompileError, CompiledMapBlueprint, DynamicCrossfadeSpec, EXPRESSION_MAP_SCHEMA_VERSION,
    LookaheadClampPolicy, LookaheadSpec, LookaheadUnit, TriggerAction, validate_blueprint,
};

const MAX_XML_BYTES: usize = 4 * 1024 * 1024;
const MAX_XML_DEPTH: usize = 32;

#[derive(Debug, Clone)]
struct XmlNode {
    tag: String,
    attrs: BTreeMap<String, String>,
    children: Vec<XmlNode>,
}

pub fn encode_blueprint_json(blueprint: &CompiledMapBlueprint) -> Result<String, CompileError> {
    validate_blueprint(blueprint)?;
    serde_json::to_string_pretty(blueprint)
        .map_err(|err| CompileError::JsonCodecError(err.to_string()))
}

pub fn decode_blueprint_json(json: &str) -> Result<CompiledMapBlueprint, CompileError> {
    let blueprint: CompiledMapBlueprint =
        serde_json::from_str(json).map_err(|err| CompileError::JsonCodecError(err.to_string()))?;
    validate_blueprint(&blueprint)?;
    Ok(blueprint)
}

pub fn blueprint_fingerprint(blueprint: &CompiledMapBlueprint) -> Result<u64, CompileError> {
    let canonical = encode_blueprint_json(blueprint)?;
    Ok(fnv1a_64(canonical.as_bytes()))
}

pub fn encode_expressionmap_xml(blueprint: &CompiledMapBlueprint) -> Result<String, CompileError> {
    validate_blueprint(blueprint)?;
    let mut out = String::with_capacity(2048);
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    let _ = writeln!(
        out,
        "<InstrumentMap schemaVersion=\"{}\">",
        blueprint.schema_version
    );
    let _ = writeln!(
        out,
        "  <string name=\"name\" value=\"{}\"/>",
        escape_xml_attr(&blueprint.name)
    );
    if let Some(legato_id) = blueprint.default_legato_slot_id {
        let _ = writeln!(
            out,
            "  <int name=\"defaultLegatoSlot\" value=\"{legato_id}\"/>"
        );
    }

    out.push_str("  <list name=\"groups\" type=\"obj\">\n");
    for group in blueprint.groups.values() {
        let _ = writeln!(
            out,
            "    <obj class=\"PArticulationGroup\" ID=\"{}\">",
            group.id
        );
        let _ = writeln!(
            out,
            "      <string name=\"name\" value=\"{}\"/>",
            escape_xml_attr(&group.name)
        );
        if let Some(default_slot) = group.default_slot_id {
            let _ = writeln!(
                out,
                "      <int name=\"defaultSlot\" value=\"{default_slot}\"/>"
            );
        }
        out.push_str("    </obj>\n");
    }
    out.push_str("  </list>\n");

    out.push_str("  <list name=\"slots\" type=\"obj\">\n");
    for slot in blueprint.slots.values() {
        let _ = writeln!(out, "    <obj class=\"PSoundSlot\" ID=\"{}\">", slot.id);
        let _ = writeln!(
            out,
            "      <string name=\"name\" value=\"{}\"/>",
            escape_xml_attr(&slot.name)
        );
        let _ = writeln!(
            out,
            "      <string name=\"shortLabel\" value=\"{}\"/>",
            escape_xml_attr(&slot.short_label)
        );
        let _ = writeln!(
            out,
            "      <int name=\"group\" value=\"{}\"/>",
            slot.group_id
        );
        let mode_str = match slot.mode {
            ArticulationMode::Attribute => "attribute",
            ArticulationMode::Direction => "direction",
        };
        let _ = writeln!(out, "      <string name=\"mode\" value=\"{mode_str}\"/>");
        let _ = writeln!(
            out,
            "      <int name=\"priority\" value=\"{}\"/>",
            slot.priority
        );
        let _ = writeln!(
            out,
            "      <int name=\"retrigger\" value=\"{}\"/>",
            u8::from(slot.retrigger_on_same_slot)
        );
        let _ = writeln!(
            out,
            "      <int name=\"legatoEligible\" value=\"{}\"/>",
            u8::from(slot.legato_eligible)
        );

        write_lookahead_xml(&mut out, &slot.lookahead);
        write_dynamic_rule_xml(&mut out, &slot.dynamic_rule);
        write_trigger_list_xml(&mut out, "POutputDevices", &slot.triggers);
        write_trigger_list_xml(&mut out, "PReleaseDevices", &slot.release_triggers);

        out.push_str("    </obj>\n");
    }
    out.push_str("  </list>\n");
    out.push_str("</InstrumentMap>\n");
    Ok(out)
}

fn write_lookahead_xml(out: &mut String, lookahead: &LookaheadSpec) {
    out.push_str("      <obj class=\"PLookahead\">\n");
    write_lookahead_unit_xml(out, "preDelay", lookahead.note_pre_delay);
    write_lookahead_unit_xml(out, "ksLead", lookahead.keyswitch_lead);
    let policy_str = match lookahead.clamp_policy {
        LookaheadClampPolicy::ClampToFloor => "clamp_to_floor",
        LookaheadClampPolicy::ClampAndWarn => "clamp_and_warn",
    };
    let _ = writeln!(
        out,
        "        <string name=\"clampPolicy\" value=\"{policy_str}\"/>"
    );
    out.push_str("      </obj>\n");
}

fn write_lookahead_unit_xml(out: &mut String, prefix: &str, unit: LookaheadUnit) {
    match unit {
        LookaheadUnit::Milliseconds(ms) => {
            let _ = writeln!(out, "        <string name=\"{prefix}Unit\" value=\"ms\"/>");
            let _ = writeln!(
                out,
                "        <float name=\"{prefix}Value\" value=\"{ms}\"/>"
            );
        }
        LookaheadUnit::Samples(samples) => {
            let _ = writeln!(
                out,
                "        <string name=\"{prefix}Unit\" value=\"samples\"/>"
            );
            let _ = writeln!(
                out,
                "        <int name=\"{prefix}Value\" value=\"{samples}\"/>"
            );
        }
        LookaheadUnit::Ticks(ticks) => {
            let _ = writeln!(
                out,
                "        <string name=\"{prefix}Unit\" value=\"ticks\"/>"
            );
            let _ = writeln!(
                out,
                "        <int name=\"{prefix}Value\" value=\"{ticks}\"/>"
            );
        }
    }
}

fn write_dynamic_rule_xml(out: &mut String, rule: &DynamicCrossfadeSpec) {
    out.push_str("      <obj class=\"PDynamicRule\">\n");
    let _ = writeln!(
        out,
        "        <int name=\"velToCc1\" value=\"{}\"/>",
        u8::from(rule.enable_velocity_to_cc1)
    );
    let _ = writeln!(
        out,
        "        <int name=\"velToCc11\" value=\"{}\"/>",
        u8::from(rule.enable_velocity_to_cc11)
    );
    let _ = writeln!(
        out,
        "        <float name=\"cc1Gamma\" value=\"{}\"/>",
        rule.cc1_gamma
    );
    let _ = writeln!(
        out,
        "        <int name=\"cc1Min\" value=\"{}\"/>",
        rule.cc1_min
    );
    let _ = writeln!(
        out,
        "        <int name=\"cc1Max\" value=\"{}\"/>",
        rule.cc1_max
    );
    let _ = writeln!(
        out,
        "        <int name=\"cc11Floor\" value=\"{}\"/>",
        rule.cc11_floor
    );
    let _ = writeln!(
        out,
        "        <int name=\"cc11Ceil\" value=\"{}\"/>",
        rule.cc11_ceil
    );
    let shape_str = match rule.curve_shape {
        CcCurveShape::Linear => "linear",
        CcCurveShape::Power => "power",
        CcCurveShape::SCurve => "s_curve",
    };
    let _ = writeln!(
        out,
        "        <string name=\"curveShape\" value=\"{shape_str}\"/>"
    );
    let _ = writeln!(
        out,
        "        <int name=\"minDelta\" value=\"{}\"/>",
        rule.min_delta_threshold
    );
    if let Some(v21) = rule.cc21_vibrato_default {
        let _ = writeln!(out, "        <int name=\"cc21Default\" value=\"{v21}\"/>");
    }
    out.push_str("      </obj>\n");
}

fn write_trigger_list_xml(out: &mut String, list_name: &str, triggers: &[TriggerAction]) {
    let _ = writeln!(out, "      <list name=\"{list_name}\" type=\"obj\">");
    for &trigger in triggers {
        out.push_str("        <obj class=\"POutputEvent\">\n");
        match trigger {
            TriggerAction::KeyswitchNote {
                pitch,
                velocity,
                latch,
            } => {
                out.push_str("          <string name=\"kind\" value=\"keyswitch\"/>\n");
                let _ = writeln!(out, "          <int name=\"pitch\" value=\"{pitch}\"/>");
                let _ = writeln!(
                    out,
                    "          <int name=\"velocity\" value=\"{velocity}\"/>"
                );
                let _ = writeln!(
                    out,
                    "          <int name=\"latch\" value=\"{}\"/>",
                    u8::from(latch)
                );
            }
            TriggerAction::ControlChange { controller, value } => {
                out.push_str("          <string name=\"kind\" value=\"cc\"/>\n");
                let _ = writeln!(
                    out,
                    "          <int name=\"controller\" value=\"{controller}\"/>"
                );
                let _ = writeln!(out, "          <int name=\"value\" value=\"{value}\"/>");
            }
            TriggerAction::ProgramChange {
                bank_msb,
                bank_lsb,
                program,
            } => {
                out.push_str("          <string name=\"kind\" value=\"program_change\"/>\n");
                if let Some(msb) = bank_msb {
                    let _ = writeln!(out, "          <int name=\"bankMsb\" value=\"{msb}\"/>");
                }
                if let Some(lsb) = bank_lsb {
                    let _ = writeln!(out, "          <int name=\"bankLsb\" value=\"{lsb}\"/>");
                }
                let _ = writeln!(out, "          <int name=\"program\" value=\"{program}\"/>");
            }
            TriggerAction::MidiChannelRoute { channel } => {
                out.push_str("          <string name=\"kind\" value=\"channel_route\"/>\n");
                let _ = writeln!(out, "          <int name=\"channel\" value=\"{channel}\"/>");
            }
        }
        out.push_str("        </obj>\n");
    }
    out.push_str("      </list>\n");
}

pub fn decode_expressionmap_xml(xml: &str) -> Result<CompiledMapBlueprint, CompileError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(CompileError::XmlParseError {
            offset: 0,
            message: "XML input exceeds maximum allowed byte size".to_string(),
        });
    }

    let root = parse_xml_document(xml)?;
    if root.tag != "InstrumentMap" {
        return Err(CompileError::XmlParseError {
            offset: 0,
            message: format!("expected root element InstrumentMap, found {}", root.tag),
        });
    }

    let schema_version = match root.attrs.get("schemaVersion") {
        Some(raw) => raw
            .parse::<u32>()
            .map_err(|_| CompileError::XmlParseError {
                offset: 0,
                message: format!("invalid schemaVersion: {raw}"),
            })?,
        None => EXPRESSION_MAP_SCHEMA_VERSION,
    };

    let mut name = String::new();
    let mut default_legato_slot_id = None;
    let mut groups = BTreeMap::new();
    let mut slots = BTreeMap::new();

    for child in &root.children {
        match child.tag.as_str() {
            "string" => {
                if child.attrs.get("name").map(String::as_str) == Some("name") {
                    name = child.attrs.get("value").cloned().unwrap_or_default();
                }
            }
            "int" => {
                if child.attrs.get("name").map(String::as_str) == Some("defaultLegatoSlot") {
                    let raw = require_attr(child, "value")?;
                    default_legato_slot_id = Some(parse_u32(raw, "defaultLegatoSlot")?);
                }
            }
            "list" => match child.attrs.get("name").map(String::as_str) {
                Some("groups") => {
                    for group_node in &child.children {
                        let group = decode_group_node(group_node)?;
                        groups.insert(group.id, group);
                    }
                }
                Some("slots") => {
                    for slot_node in &child.children {
                        let slot = decode_slot_node(slot_node)?;
                        if slots.contains_key(&slot.id) {
                            return Err(CompileError::DuplicateSlotId(slot.id));
                        }
                        slots.insert(slot.id, slot);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    let blueprint = CompiledMapBlueprint {
        schema_version,
        name,
        groups,
        slots,
        default_legato_slot_id,
    };

    validate_blueprint(&blueprint)?;
    Ok(blueprint)
}

fn decode_group_node(node: &XmlNode) -> Result<ArticulationGroupBlueprint, CompileError> {
    if node.tag != "obj"
        || node.attrs.get("class").map(String::as_str) != Some("PArticulationGroup")
    {
        return Err(CompileError::XmlParseError {
            offset: 0,
            message: "expected PArticulationGroup obj node".to_string(),
        });
    }
    let id_raw = require_attr(node, "ID")?;
    let id = parse_u8(id_raw, "PArticulationGroup.ID")?;
    let mut name = String::new();
    let mut default_slot_id = None;

    for child in &node.children {
        match (
            child.tag.as_str(),
            child.attrs.get("name").map(String::as_str),
        ) {
            ("string", Some("name")) => {
                name = child.attrs.get("value").cloned().unwrap_or_default();
            }
            ("int", Some("defaultSlot")) => {
                let raw = require_attr(child, "value")?;
                default_slot_id = Some(parse_u32(raw, "defaultSlot")?);
            }
            _ => {}
        }
    }

    Ok(ArticulationGroupBlueprint {
        id,
        name,
        default_slot_id,
    })
}

fn decode_slot_node(node: &XmlNode) -> Result<ArticulationSlotBlueprint, CompileError> {
    if node.tag != "obj" || node.attrs.get("class").map(String::as_str) != Some("PSoundSlot") {
        return Err(CompileError::XmlParseError {
            offset: 0,
            message: "expected PSoundSlot obj node".to_string(),
        });
    }
    let id_raw = require_attr(node, "ID")?;
    let id = parse_u32(id_raw, "PSoundSlot.ID")?;

    let mut name = String::new();
    let mut short_label = String::new();
    let mut group_id = 0u8;
    let mut mode = ArticulationMode::Direction;
    let mut priority = 0u16;
    let mut retrigger_on_same_slot = false;
    let mut legato_eligible = false;
    let mut lookahead = LookaheadSpec::default();
    let mut dynamic_rule = DynamicCrossfadeSpec::default();
    let mut triggers = Vec::new();
    let mut release_triggers = Vec::new();

    for child in &node.children {
        match child.tag.as_str() {
            "string" => match child.attrs.get("name").map(String::as_str) {
                Some("name") => name = child.attrs.get("value").cloned().unwrap_or_default(),
                Some("shortLabel") => {
                    short_label = child.attrs.get("value").cloned().unwrap_or_default()
                }
                Some("mode") => {
                    let raw = require_attr(child, "value")?;
                    mode = match raw {
                        "attribute" => ArticulationMode::Attribute,
                        "direction" => ArticulationMode::Direction,
                        _ => {
                            return Err(CompileError::XmlParseError {
                                offset: 0,
                                message: format!("unknown articulation mode: {raw}"),
                            });
                        }
                    };
                }
                _ => {}
            },
            "int" => match child.attrs.get("name").map(String::as_str) {
                Some("group") => group_id = parse_u8(require_attr(child, "value")?, "group")?,
                Some("priority") => {
                    priority = parse_u16(require_attr(child, "value")?, "priority")?
                }
                Some("retrigger") => {
                    retrigger_on_same_slot = parse_bool_int(require_attr(child, "value")?)?
                }
                Some("legatoEligible") => {
                    legato_eligible = parse_bool_int(require_attr(child, "value")?)?
                }
                _ => {}
            },
            "obj" => match child.attrs.get("class").map(String::as_str) {
                Some("PLookahead") => lookahead = decode_lookahead_node(child)?,
                Some("PDynamicRule") => dynamic_rule = decode_dynamic_rule_node(child)?,
                _ => {}
            },
            "list" => match child.attrs.get("name").map(String::as_str) {
                Some("POutputDevices") => {
                    for event_node in &child.children {
                        triggers.push(decode_trigger_node(event_node)?);
                    }
                }
                Some("PReleaseDevices") => {
                    for event_node in &child.children {
                        release_triggers.push(decode_trigger_node(event_node)?);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    Ok(ArticulationSlotBlueprint {
        id,
        name,
        short_label,
        group_id,
        mode,
        triggers,
        release_triggers,
        lookahead,
        dynamic_rule,
        retrigger_on_same_slot,
        legato_eligible,
        priority,
    })
}

fn decode_lookahead_node(node: &XmlNode) -> Result<LookaheadSpec, CompileError> {
    let mut pre_unit = "ms".to_string();
    let mut pre_val = "0.0".to_string();
    let mut ks_unit = "ms".to_string();
    let mut ks_val = "2.0".to_string();
    let mut clamp_policy = LookaheadClampPolicy::ClampAndWarn;

    for child in &node.children {
        let Some(field_name) = child.attrs.get("name").map(String::as_str) else {
            continue;
        };
        let raw = require_attr(child, "value")?;
        match field_name {
            "preDelayUnit" => pre_unit = raw.to_string(),
            "preDelayValue" => pre_val = raw.to_string(),
            "ksLeadUnit" => ks_unit = raw.to_string(),
            "ksLeadValue" => ks_val = raw.to_string(),
            "clampPolicy" => {
                clamp_policy = match raw {
                    "clamp_to_floor" => LookaheadClampPolicy::ClampToFloor,
                    "clamp_and_warn" => LookaheadClampPolicy::ClampAndWarn,
                    _ => {
                        return Err(CompileError::XmlParseError {
                            offset: 0,
                            message: format!("unknown clampPolicy: {raw}"),
                        });
                    }
                };
            }
            _ => {}
        }
    }

    Ok(LookaheadSpec {
        note_pre_delay: parse_lookahead_unit(&pre_unit, &pre_val)?,
        keyswitch_lead: parse_lookahead_unit(&ks_unit, &ks_val)?,
        clamp_policy,
    })
}

fn parse_lookahead_unit(unit: &str, value: &str) -> Result<LookaheadUnit, CompileError> {
    match unit {
        "ms" => {
            let ms = value
                .parse::<f64>()
                .map_err(|_| CompileError::XmlParseError {
                    offset: 0,
                    message: format!("invalid ms value: {value}"),
                })?;
            Ok(LookaheadUnit::Milliseconds(ms))
        }
        "samples" => Ok(LookaheadUnit::Samples(parse_u32(value, "samples")?)),
        "ticks" => Ok(LookaheadUnit::Ticks(parse_u32(value, "ticks")?)),
        _ => Err(CompileError::XmlParseError {
            offset: 0,
            message: format!("unknown lookahead unit: {unit}"),
        }),
    }
}

fn decode_dynamic_rule_node(node: &XmlNode) -> Result<DynamicCrossfadeSpec, CompileError> {
    let mut rule = DynamicCrossfadeSpec::default();
    for child in &node.children {
        let Some(field_name) = child.attrs.get("name").map(String::as_str) else {
            continue;
        };
        let raw = require_attr(child, "value")?;
        match field_name {
            "velToCc1" => rule.enable_velocity_to_cc1 = parse_bool_int(raw)?,
            "velToCc11" => rule.enable_velocity_to_cc11 = parse_bool_int(raw)?,
            "cc1Gamma" => {
                rule.cc1_gamma = raw
                    .parse::<f64>()
                    .map_err(|_| CompileError::XmlParseError {
                        offset: 0,
                        message: format!("invalid cc1Gamma: {raw}"),
                    })?;
            }
            "cc1Min" => rule.cc1_min = parse_u8(raw, "cc1Min")?,
            "cc1Max" => rule.cc1_max = parse_u8(raw, "cc1Max")?,
            "cc11Floor" => rule.cc11_floor = parse_u8(raw, "cc11Floor")?,
            "cc11Ceil" => rule.cc11_ceil = parse_u8(raw, "cc11Ceil")?,
            "curveShape" => {
                rule.curve_shape = match raw {
                    "linear" => CcCurveShape::Linear,
                    "power" => CcCurveShape::Power,
                    "s_curve" => CcCurveShape::SCurve,
                    _ => {
                        return Err(CompileError::XmlParseError {
                            offset: 0,
                            message: format!("unknown curveShape: {raw}"),
                        });
                    }
                };
            }
            "minDelta" => rule.min_delta_threshold = parse_u8(raw, "minDelta")?,
            "cc21Default" => rule.cc21_vibrato_default = Some(parse_u8(raw, "cc21Default")?),
            _ => {}
        }
    }
    Ok(rule)
}

fn decode_trigger_node(node: &XmlNode) -> Result<TriggerAction, CompileError> {
    if node.tag != "obj" || node.attrs.get("class").map(String::as_str) != Some("POutputEvent") {
        return Err(CompileError::XmlParseError {
            offset: 0,
            message: "expected POutputEvent obj node".to_string(),
        });
    }

    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    for child in &node.children {
        if let (Some(k), Some(v)) = (
            child.attrs.get("name").map(String::as_str),
            child.attrs.get("value").map(String::as_str),
        ) {
            fields.insert(k, v);
        }
    }

    let kind = fields
        .get("kind")
        .copied()
        .ok_or_else(|| CompileError::XmlParseError {
            offset: 0,
            message: "POutputEvent missing kind field".to_string(),
        })?;

    match kind {
        "keyswitch" => {
            let pitch = parse_u8(require_field(&fields, "pitch")?, "pitch")?;
            let velocity = parse_u8(require_field(&fields, "velocity")?, "velocity")?;
            let latch = fields
                .get("latch")
                .map(|v| parse_bool_int(v))
                .transpose()?
                .unwrap_or(false);
            Ok(TriggerAction::KeyswitchNote {
                pitch,
                velocity,
                latch,
            })
        }
        "cc" => {
            let controller = parse_u8(require_field(&fields, "controller")?, "controller")?;
            let value = parse_u8(require_field(&fields, "value")?, "value")?;
            Ok(TriggerAction::ControlChange { controller, value })
        }
        "program_change" => {
            let bank_msb = fields
                .get("bankMsb")
                .map(|v| parse_u8(v, "bankMsb"))
                .transpose()?;
            let bank_lsb = fields
                .get("bankLsb")
                .map(|v| parse_u8(v, "bankLsb"))
                .transpose()?;
            let program = parse_u8(require_field(&fields, "program")?, "program")?;
            Ok(TriggerAction::ProgramChange {
                bank_msb,
                bank_lsb,
                program,
            })
        }
        "channel_route" => {
            let channel = parse_u8(require_field(&fields, "channel")?, "channel")?;
            Ok(TriggerAction::MidiChannelRoute { channel })
        }
        _ => Err(CompileError::XmlParseError {
            offset: 0,
            message: format!("unknown POutputEvent kind: {kind}"),
        }),
    }
}

fn require_attr<'a>(node: &'a XmlNode, key: &str) -> Result<&'a str, CompileError> {
    node.attrs
        .get(key)
        .map(String::as_str)
        .ok_or_else(|| CompileError::XmlParseError {
            offset: 0,
            message: format!("element <{}> missing attribute '{key}'", node.tag),
        })
}

fn require_field<'a>(fields: &BTreeMap<&str, &'a str>, key: &str) -> Result<&'a str, CompileError> {
    fields
        .get(key)
        .copied()
        .ok_or_else(|| CompileError::XmlParseError {
            offset: 0,
            message: format!("missing required field '{key}'"),
        })
}

fn parse_u8(raw: &str, field: &str) -> Result<u8, CompileError> {
    raw.parse::<u8>().map_err(|_| CompileError::XmlParseError {
        offset: 0,
        message: format!("invalid u8 for {field}: {raw}"),
    })
}

fn parse_u16(raw: &str, field: &str) -> Result<u16, CompileError> {
    raw.parse::<u16>().map_err(|_| CompileError::XmlParseError {
        offset: 0,
        message: format!("invalid u16 for {field}: {raw}"),
    })
}

fn parse_u32(raw: &str, field: &str) -> Result<u32, CompileError> {
    raw.parse::<u32>().map_err(|_| CompileError::XmlParseError {
        offset: 0,
        message: format!("invalid u32 for {field}: {raw}"),
    })
}

fn parse_bool_int(raw: &str) -> Result<bool, CompileError> {
    match raw {
        "0" | "false" => Ok(false),
        "1" | "true" => Ok(true),
        _ => Err(CompileError::XmlParseError {
            offset: 0,
            message: format!("invalid boolean int: {raw}"),
        }),
    }
}

fn escape_xml_attr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_xml_attr(input: &str, offset: usize) -> Result<String, CompileError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        let mut entity = String::new();
        let mut closed = false;
        for next_ch in chars.by_ref() {
            if next_ch == ';' {
                closed = true;
                break;
            }
            if entity.len() > 16 {
                return Err(CompileError::XmlParseError {
                    offset,
                    message: "XML entity too long".to_string(),
                });
            }
            entity.push(next_ch);
        }
        if !closed {
            return Err(CompileError::XmlParseError {
                offset,
                message: "unterminated XML entity".to_string(),
            });
        }
        match entity.as_str() {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16).map_err(|_| {
                    CompileError::XmlParseError {
                        offset,
                        message: format!("invalid hex XML entity: &{entity};"),
                    }
                })?;
                let decoded = char::from_u32(code).ok_or_else(|| CompileError::XmlParseError {
                    offset,
                    message: format!("invalid unicode scalar in XML entity: &{entity};"),
                })?;
                out.push(decoded);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..]
                    .parse::<u32>()
                    .map_err(|_| CompileError::XmlParseError {
                        offset,
                        message: format!("invalid numeric XML entity: &{entity};"),
                    })?;
                let decoded = char::from_u32(code).ok_or_else(|| CompileError::XmlParseError {
                    offset,
                    message: format!("invalid unicode scalar in XML entity: &{entity};"),
                })?;
                out.push(decoded);
            }
            _ => {
                return Err(CompileError::XmlParseError {
                    offset,
                    message: format!("unknown XML entity: &{entity};"),
                });
            }
        }
    }
    Ok(out)
}

struct XmlCursor<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> XmlCursor<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.src[self.pos..].starts_with(pat)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_name(&mut self) -> Result<String, CompileError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':' || b == b'.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(CompileError::XmlParseError {
                offset: self.pos,
                message: "expected XML identifier".to_string(),
            });
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_attr_value(&mut self) -> Result<String, CompileError> {
        let quote = self.peek().ok_or(CompileError::XmlParseError {
            offset: self.pos,
            message: "unexpected EOF before attribute quote".to_string(),
        })?;
        if quote != b'"' && quote != b'\'' {
            return Err(CompileError::XmlParseError {
                offset: self.pos,
                message: "expected quote around attribute value".to_string(),
            });
        }
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == quote {
                let raw = &self.src[start..self.pos];
                self.pos += 1;
                return unescape_xml_attr(raw, start);
            }
            if b == b'<' {
                return Err(CompileError::XmlParseError {
                    offset: self.pos,
                    message: "unescaped '<' inside attribute value".to_string(),
                });
            }
            self.pos += 1;
        }
        Err(CompileError::XmlParseError {
            offset: start,
            message: "unterminated attribute value".to_string(),
        })
    }
}

fn parse_xml_document(src: &str) -> Result<XmlNode, CompileError> {
    let mut cursor = XmlCursor::new(src);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        cursor.skip_ws();
        if cursor.pos >= cursor.bytes.len() {
            break;
        }

        if cursor.starts_with("<?") {
            let start = cursor.pos;
            cursor.pos += 2;
            let Some(rel_end) = cursor.src[cursor.pos..].find("?>") else {
                return Err(CompileError::XmlParseError {
                    offset: start,
                    message: "unterminated XML processing instruction".to_string(),
                });
            };
            cursor.pos += rel_end + 2;
            continue;
        }

        if cursor.starts_with("<!--") {
            let start = cursor.pos;
            cursor.pos += 4;
            let Some(rel_end) = cursor.src[cursor.pos..].find("-->") else {
                return Err(CompileError::XmlParseError {
                    offset: start,
                    message: "unterminated XML comment".to_string(),
                });
            };
            cursor.pos += rel_end + 3;
            continue;
        }

        if cursor.starts_with("</") {
            let close_offset = cursor.pos;
            cursor.pos += 2;
            cursor.skip_ws();
            let close_tag = cursor.parse_name()?;
            cursor.skip_ws();
            if cursor.peek() != Some(b'>') {
                return Err(CompileError::XmlParseError {
                    offset: cursor.pos,
                    message: "expected '>' in closing tag".to_string(),
                });
            }
            cursor.pos += 1;

            let Some(completed) = stack.pop() else {
                return Err(CompileError::XmlParseError {
                    offset: close_offset,
                    message: format!("unexpected closing tag </{close_tag}>"),
                });
            };
            if completed.tag != close_tag {
                return Err(CompileError::XmlParseError {
                    offset: close_offset,
                    message: format!(
                        "mismatched closing tag </{close_tag}> for <{}>",
                        completed.tag
                    ),
                });
            }
            if let Some(parent) = stack.last_mut() {
                parent.children.push(completed);
            } else if root.is_none() {
                root = Some(completed);
            } else {
                return Err(CompileError::XmlParseError {
                    offset: close_offset,
                    message: "multiple root XML elements".to_string(),
                });
            }
            continue;
        }

        if cursor.peek() == Some(b'<') {
            let open_offset = cursor.pos;
            cursor.pos += 1;
            let tag = cursor.parse_name()?;
            let mut attrs = BTreeMap::new();
            let mut self_closing = false;

            loop {
                cursor.skip_ws();
                if cursor.starts_with("/>") {
                    cursor.pos += 2;
                    self_closing = true;
                    break;
                }
                if cursor.peek() == Some(b'>') {
                    cursor.pos += 1;
                    break;
                }
                if cursor.pos >= cursor.bytes.len() {
                    return Err(CompileError::XmlParseError {
                        offset: open_offset,
                        message: format!("unterminated opening tag <{tag}>"),
                    });
                }
                let attr_name = cursor.parse_name()?;
                cursor.skip_ws();
                if cursor.peek() != Some(b'=') {
                    return Err(CompileError::XmlParseError {
                        offset: cursor.pos,
                        message: format!("expected '=' after attribute {attr_name}"),
                    });
                }
                cursor.pos += 1;
                cursor.skip_ws();
                let attr_val = cursor.parse_attr_value()?;
                if attrs.insert(attr_name.clone(), attr_val).is_some() {
                    return Err(CompileError::XmlParseError {
                        offset: cursor.pos,
                        message: format!("duplicate attribute {attr_name} on <{tag}>"),
                    });
                }
            }

            let node = XmlNode {
                tag,
                attrs,
                children: Vec::new(),
            };

            if self_closing {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else if root.is_none() {
                    root = Some(node);
                } else {
                    return Err(CompileError::XmlParseError {
                        offset: open_offset,
                        message: "multiple root XML elements".to_string(),
                    });
                }
            } else {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(CompileError::XmlParseError {
                        offset: open_offset,
                        message: "XML nesting depth exceeds maximum".to_string(),
                    });
                }
                stack.push(node);
            }
            continue;
        }

        while let Some(b) = cursor.peek() {
            if b == b'<' {
                break;
            }
            if stack.is_empty() && !b.is_ascii_whitespace() {
                return Err(CompileError::XmlParseError {
                    offset: cursor.pos,
                    message: "unexpected text outside root XML element".to_string(),
                });
            }
            cursor.pos += 1;
        }
    }

    if let Some(unclosed) = stack.last() {
        return Err(CompileError::XmlParseError {
            offset: cursor.pos,
            message: format!("unclosed XML element <{}>", unclosed.tag),
        });
    }

    root.ok_or(CompileError::XmlParseError {
        offset: 0,
        message: "empty XML document".to_string(),
    })
}
