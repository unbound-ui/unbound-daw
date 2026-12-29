use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_dsp::registry::{
    NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_WIND,
};

use crate::error::McpError;

pub const DEFAULT_MACRO_INTENSITY: f64 = 0.5;
pub const MIN_MACRO_INTENSITY: f64 = 0.0;
pub const MAX_MACRO_INTENSITY: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleMacroId {
    Warmer,
    Cooler,
    Brighter,
    Darker,
    Punchier,
    Softer,
    Wider,
    Narrower,
    Tighter,
    Denser,
    Airier,
    Cleaner,
}

impl StyleMacroId {
    pub const ALL: [Self; 12] = [
        Self::Warmer,
        Self::Cooler,
        Self::Brighter,
        Self::Darker,
        Self::Punchier,
        Self::Softer,
        Self::Wider,
        Self::Narrower,
        Self::Tighter,
        Self::Denser,
        Self::Airier,
        Self::Cleaner,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warmer => "warmer",
            Self::Cooler => "cooler",
            Self::Brighter => "brighter",
            Self::Darker => "darker",
            Self::Punchier => "punchier",
            Self::Softer => "softer",
            Self::Wider => "wider",
            Self::Narrower => "narrower",
            Self::Tighter => "tighter",
            Self::Denser => "denser",
            Self::Airier => "airier",
            Self::Cleaner => "cleaner",
        }
    }

    pub const fn canonical_zh(self) -> &'static str {
        match self {
            Self::Warmer => "更温暖",
            Self::Cooler => "更冷峻",
            Self::Brighter => "更明亮",
            Self::Darker => "更暗沉",
            Self::Punchier => "更有冲击力",
            Self::Softer => "更柔和",
            Self::Wider => "更宽广",
            Self::Narrower => "更集中",
            Self::Tighter => "更紧实",
            Self::Denser => "更厚实",
            Self::Airier => "更空灵",
            Self::Cleaner => "更干净",
        }
    }

    pub const fn canonical_en(self) -> &'static str {
        self.as_str()
    }

    pub const fn target_dimension(self) -> &'static str {
        match self {
            Self::Warmer | Self::Cooler => "warmth",
            Self::Brighter | Self::Darker => "brightness",
            Self::Punchier | Self::Softer => "punch",
            Self::Wider | Self::Narrower => "width",
            Self::Denser | Self::Cleaner => "density",
            Self::Airier | Self::Tighter => "air",
        }
    }

    pub const fn expected_direction(self) -> i8 {
        match self {
            Self::Warmer
            | Self::Brighter
            | Self::Punchier
            | Self::Wider
            | Self::Denser
            | Self::Airier => 1,
            Self::Cooler
            | Self::Darker
            | Self::Softer
            | Self::Narrower
            | Self::Cleaner
            | Self::Tighter => -1,
        }
    }

    pub const fn opposing(self) -> Self {
        match self {
            Self::Warmer => Self::Cooler,
            Self::Cooler => Self::Warmer,
            Self::Brighter => Self::Darker,
            Self::Darker => Self::Brighter,
            Self::Punchier => Self::Softer,
            Self::Softer => Self::Punchier,
            Self::Wider => Self::Narrower,
            Self::Narrower => Self::Wider,
            Self::Tighter => Self::Airier,
            Self::Airier => Self::Tighter,
            Self::Denser => Self::Cleaner,
            Self::Cleaner => Self::Denser,
        }
    }

    pub const fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Warmer => &["更温暖", "更暖", "温暖", "暖一点", "warmer", "warm"],
            Self::Cooler => &[
                "更冷峻",
                "更冷",
                "冷一点",
                "冷峻",
                "cooler",
                "cool",
                "colder",
            ],
            Self::Brighter => &[
                "更明亮",
                "更亮",
                "明亮",
                "亮一点",
                "brighter",
                "bright",
                "crisper",
            ],
            Self::Darker => &[
                "更暗沉",
                "更暗",
                "暗一点",
                "暗沉",
                "darker",
                "dark",
                "duller",
            ],
            Self::Punchier => &[
                "更有冲击力",
                "更冲",
                "更有力",
                "冲击力",
                "punchier",
                "punchy",
                "snappier",
            ],
            Self::Softer => &[
                "更柔和",
                "更柔",
                "柔和",
                "温和",
                "softer",
                "soft",
                "gentler",
                "smoother",
            ],
            Self::Wider => &[
                "更宽广",
                "更宽",
                "宽广",
                "立体声更宽",
                "wider",
                "wide",
                "spacious",
            ],
            Self::Narrower => &["更集中", "更窄", "居中", "narrower", "narrow", "focused"],
            Self::Tighter => &[
                "更紧实",
                "更干脆",
                "更紧凑",
                "紧实",
                "tighter",
                "tight",
                "drier",
                "dry",
            ],
            Self::Denser => &[
                "更厚实",
                "更饱满",
                "更厚重",
                "厚实",
                "denser",
                "dense",
                "thicker",
                "fuller",
            ],
            Self::Airier => &[
                "更空灵",
                "更有空气感",
                "空气感",
                "通透",
                "airier",
                "airy",
                "ethereal",
            ],
            Self::Cleaner => &[
                "更干净",
                "更清澈",
                "干净",
                "cleaner",
                "clean",
                "clearer",
                "transparent",
            ],
        }
    }

    pub const fn mapped_param_families(self) -> &'static [&'static str] {
        match self {
            Self::Warmer | Self::Cooler => &[
                "eq.low_shelf",
                "eq.high_shelf",
                "filter.cutoff",
                "saturation.drive",
                "reverb.damping",
                "synth.sub_mix",
            ],
            Self::Brighter | Self::Darker => &[
                "eq.high_shelf",
                "eq.mid_presence",
                "filter.cutoff",
                "synth.brightness",
                "synth.damping",
                "drum.snare_tone",
            ],
            Self::Punchier | Self::Softer => &[
                "compressor.attack_release_ratio",
                "synth.envelope_attack",
                "synth.filter_env",
                "eq.low_mid_punch",
                "drum.kick_pitch",
            ],
            Self::Wider | Self::Narrower => &[
                "stereo_imager.width",
                "stereo_chorus.stereo_width_mix",
                "reverb.width_mix",
                "synth.stereo_spread",
                "synth.unison_detune",
            ],
            Self::Tighter | Self::Airier => &[
                "reverb.mix_room_damping",
                "delay.mix_feedback_damping",
                "eq.high_air_shelf",
                "compressor.release",
                "synth.decay_sustain",
            ],
            Self::Denser | Self::Cleaner => &[
                "compressor.threshold_ratio_makeup",
                "limiter.drive_threshold",
                "eq.low_mid_body",
                "synth.drive_sustain_unison",
            ],
        }
    }

    pub const fn max_eq_delta_db(self) -> f64 {
        match self {
            Self::Brighter | Self::Darker => 5.5,
            Self::Warmer | Self::Cooler | Self::Airier => 4.5,
            Self::Denser => 3.0,
            Self::Punchier | Self::Softer | Self::Tighter | Self::Cleaner => 2.5,
            Self::Wider | Self::Narrower => 0.0,
        }
    }

    pub const fn max_gain_delta_db(self) -> f64 {
        match self {
            Self::Denser | Self::Cleaner | Self::Softer => 4.5,
            Self::Warmer => 3.0,
            _ => 2.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    #[default]
    LastWins,
    Cancel,
    Reject,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StyleInstructionInput {
    pub style: String,
    #[serde(default = "default_macro_intensity")]
    pub intensity: f64,
}

fn default_macro_intensity() -> f64 {
    DEFAULT_MACRO_INTENSITY
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedStyleInstruction {
    pub macro_id: StyleMacroId,
    pub canonical_zh: String,
    pub canonical_en: String,
    pub intensity: f64,
    pub source_tokens: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleConflictRecord {
    pub earlier_macro: StyleMacroId,
    pub later_macro: StyleMacroId,
    pub earlier_intensity: f64,
    pub later_intensity: f64,
    pub resolution: String,
    pub resulting_macro: Option<StyleMacroId>,
    pub resulting_intensity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedInstructionSet {
    pub effective: Vec<ResolvedStyleInstruction>,
    pub conflicts: Vec<StyleConflictRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleMacroSpec {
    pub id: StyleMacroId,
    pub canonical_zh: String,
    pub canonical_en: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub target_dimension: String,
    pub expected_direction: i8,
    pub opposing_macro: StyleMacroId,
    pub mapped_param_families: Vec<String>,
    pub safe_intensity_range: [f64; 2],
    pub max_eq_delta_db: f64,
    pub max_gain_delta_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictPairSpec {
    pub a: StyleMacroId,
    pub b: StyleMacroId,
    pub dimension: String,
}

pub fn supported_semantic_node_kinds() -> Vec<&'static str> {
    vec![
        NODE_KIND_SYNTH_POLY,
        NODE_KIND_SYNTH_BASS,
        NODE_KIND_DRUM_KIT,
        NODE_KIND_SYNTH_LEAD,
        NODE_KIND_SYNTH_PAD,
        NODE_KIND_SYNTH_PLUCK,
        NODE_KIND_SYNTH_WIND,
        NODE_KIND_FX_PARAMETRIC_EQ,
        NODE_KIND_FX_SVF_FILTER,
        NODE_KIND_FX_COMPRESSOR,
        NODE_KIND_FX_SOFT_LIMITER,
        NODE_KIND_FX_STEREO_DELAY,
        NODE_KIND_FX_STEREO_CHORUS,
        NODE_KIND_FX_STEREO_IMAGER,
        NODE_KIND_FX_REVERB,
    ]
}

pub fn all_style_macro_specs(
    filter_dimension: Option<&str>,
    include_aliases: bool,
) -> Vec<StyleMacroSpec> {
    StyleMacroId::ALL
        .into_iter()
        .filter(|macro_id| {
            filter_dimension
                .map(|dim| macro_id.target_dimension().eq_ignore_ascii_case(dim.trim()))
                .unwrap_or(true)
        })
        .map(|macro_id| StyleMacroSpec {
            id: macro_id,
            canonical_zh: macro_id.canonical_zh().to_string(),
            canonical_en: macro_id.canonical_en().to_string(),
            aliases: if include_aliases {
                macro_id
                    .aliases()
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect()
            } else {
                Vec::new()
            },
            target_dimension: macro_id.target_dimension().to_string(),
            expected_direction: macro_id.expected_direction(),
            opposing_macro: macro_id.opposing(),
            mapped_param_families: macro_id
                .mapped_param_families()
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            safe_intensity_range: [MIN_MACRO_INTENSITY, MAX_MACRO_INTENSITY],
            max_eq_delta_db: macro_id.max_eq_delta_db(),
            max_gain_delta_db: macro_id.max_gain_delta_db(),
        })
        .collect()
}

pub fn all_conflict_pairs() -> Vec<ConflictPairSpec> {
    vec![
        ConflictPairSpec {
            a: StyleMacroId::Warmer,
            b: StyleMacroId::Cooler,
            dimension: "warmth".to_string(),
        },
        ConflictPairSpec {
            a: StyleMacroId::Brighter,
            b: StyleMacroId::Darker,
            dimension: "brightness".to_string(),
        },
        ConflictPairSpec {
            a: StyleMacroId::Punchier,
            b: StyleMacroId::Softer,
            dimension: "punch".to_string(),
        },
        ConflictPairSpec {
            a: StyleMacroId::Wider,
            b: StyleMacroId::Narrower,
            dimension: "width".to_string(),
        },
        ConflictPairSpec {
            a: StyleMacroId::Airier,
            b: StyleMacroId::Tighter,
            dimension: "air".to_string(),
        },
        ConflictPairSpec {
            a: StyleMacroId::Denser,
            b: StyleMacroId::Cleaner,
            dimension: "density".to_string(),
        },
    ]
}

fn normalize_token(raw: &str) -> String {
    raw.trim().to_lowercase().replace(['-', '_', ' '], "")
}

pub fn resolve_style_macro(raw: &str) -> Option<StyleMacroId> {
    let normalized = normalize_token(raw);
    if normalized.is_empty() {
        return None;
    }
    for macro_id in StyleMacroId::ALL {
        if normalize_token(macro_id.as_str()) == normalized {
            return Some(macro_id);
        }
        for alias in macro_id.aliases() {
            if normalize_token(alias) == normalized {
                return Some(macro_id);
            }
        }
    }
    None
}

pub fn parse_and_resolve_instructions(
    raw_instructions: &[StyleInstructionInput],
    conflict_policy: ConflictPolicy,
) -> Result<ResolvedInstructionSet, McpError> {
    if raw_instructions.is_empty() {
        return Err(McpError::invalid_field(
            "instructions",
            "instructions must contain at least one style macro",
        ));
    }

    let mut active: BTreeMap<StyleMacroId, (f64, Vec<String>)> = BTreeMap::new();
    let mut conflicts = Vec::new();

    for (idx, item) in raw_instructions.iter().enumerate() {
        if !item.intensity.is_finite()
            || !(MIN_MACRO_INTENSITY..=MAX_MACRO_INTENSITY).contains(&item.intensity)
        {
            return Err(McpError::invalid_field(
                "instructions",
                format!(
                    "instructions[{idx}].intensity must be finite in {MIN_MACRO_INTENSITY}..={MAX_MACRO_INTENSITY}, got {}",
                    item.intensity
                ),
            ));
        }

        let macro_id = resolve_style_macro(&item.style).ok_or_else(|| {
            McpError::invalid_field(
                "instructions",
                format!(
                    "unknown style macro '{}' at instructions[{idx}]; call daw_timbre_list_style_macros to inspect supported macros",
                    item.style
                ),
            )
        })?;

        let opposing = macro_id.opposing();
        if let Some((earlier_intensity, earlier_tokens)) = active.remove(&opposing) {
            match conflict_policy {
                ConflictPolicy::Reject => {
                    return Err(McpError::invalid_field(
                        "instructions",
                        format!(
                            "conflicting style macros '{}' and '{}' detected with conflict_policy='reject'",
                            opposing.as_str(),
                            macro_id.as_str()
                        ),
                    ));
                }
                ConflictPolicy::LastWins => {
                    conflicts.push(StyleConflictRecord {
                        earlier_macro: opposing,
                        later_macro: macro_id,
                        earlier_intensity,
                        later_intensity: item.intensity,
                        resolution: "last_wins".to_string(),
                        resulting_macro: Some(macro_id),
                        resulting_intensity: item.intensity,
                    });
                    let entry = active.entry(macro_id).or_insert_with(|| (0.0, Vec::new()));
                    entry.0 = (entry.0 + item.intensity).clamp(0.0, 1.0);
                    entry.1.push(item.style.clone());
                }
                ConflictPolicy::Cancel => {
                    let net = item.intensity - earlier_intensity;
                    if net.abs() < 1e-6 {
                        conflicts.push(StyleConflictRecord {
                            earlier_macro: opposing,
                            later_macro: macro_id,
                            earlier_intensity,
                            later_intensity: item.intensity,
                            resolution: "canceled_to_zero".to_string(),
                            resulting_macro: None,
                            resulting_intensity: 0.0,
                        });
                    } else if net > 0.0 {
                        conflicts.push(StyleConflictRecord {
                            earlier_macro: opposing,
                            later_macro: macro_id,
                            earlier_intensity,
                            later_intensity: item.intensity,
                            resolution: "net_cancel_later".to_string(),
                            resulting_macro: Some(macro_id),
                            resulting_intensity: net,
                        });
                        let entry = active.entry(macro_id).or_insert_with(|| (0.0, Vec::new()));
                        entry.0 = (entry.0 + net).clamp(0.0, 1.0);
                        entry.1.push(item.style.clone());
                    } else {
                        let remaining = -net;
                        conflicts.push(StyleConflictRecord {
                            earlier_macro: opposing,
                            later_macro: macro_id,
                            earlier_intensity,
                            later_intensity: item.intensity,
                            resolution: "net_cancel_earlier".to_string(),
                            resulting_macro: Some(opposing),
                            resulting_intensity: remaining,
                        });
                        active.insert(opposing, (remaining, earlier_tokens));
                    }
                }
            }
            continue;
        }

        let entry = active.entry(macro_id).or_insert_with(|| (0.0, Vec::new()));
        entry.0 = (entry.0 + item.intensity).clamp(0.0, 1.0);
        entry.1.push(item.style.clone());
    }

    let effective = active
        .into_iter()
        .filter(|(_, (intensity, _))| *intensity > 0.0)
        .map(
            |(macro_id, (intensity, source_tokens))| ResolvedStyleInstruction {
                macro_id,
                canonical_zh: macro_id.canonical_zh().to_string(),
                canonical_en: macro_id.canonical_en().to_string(),
                intensity,
                source_tokens,
            },
        )
        .collect();

    Ok(ResolvedInstructionSet {
        effective,
        conflicts,
    })
}
