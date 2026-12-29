use serde::{Deserialize, Serialize};
use unbound_daw_core::patch::{ParamSpec, ParamValue};
use unbound_daw_dsp::registry::{
    DspNodeDescriptor, DspNodeRegistry, NodeCategory, ParamCurve, ParamUnit,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineFamily {
    Subtractive,
    Wavetable,
    Fm,
    PhysicalModeling,
}

impl EngineFamily {
    pub const ALL: [Self; 4] = [
        Self::Subtractive,
        Self::Wavetable,
        Self::Fm,
        Self::PhysicalModeling,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimbrePrior {
    pub brightness_range_hz: [f64; 2],
    pub attack_range_ms: [f64; 2],
    pub decay_range_ms: [f64; 2],
    pub harmonicity_preference: f64,
    pub transient_sharpness: f64,
    pub sustain_capability: f64,
    pub temporal_evolution: f64,
    pub pitch_range_hz: [f64; 2],
    pub family_tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TunableParamDescriptor {
    pub key: String,
    pub display_name: String,
    pub group: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
    pub default_value: ParamValue,
    pub curve: ParamCurve,
    pub unit: ParamUnit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineDescriptor {
    pub kind: String,
    pub display_name: String,
    pub family: EngineFamily,
    pub params: Vec<TunableParamDescriptor>,
    pub timbre_prior: TimbrePrior,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FamilyInventory {
    pub family: EngineFamily,
    pub engine_count: usize,
    pub engines: Vec<EngineDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineCatalog {
    pub total_engines: usize,
    pub families: Vec<FamilyInventory>,
    pub engines: Vec<EngineDescriptor>,
}

pub fn classify_engine_family(kind: &str) -> EngineFamily {
    let lower = kind.to_ascii_lowercase();
    if lower.contains("wavetable") || lower.contains(".wt") || lower.contains("_wt") {
        EngineFamily::Wavetable
    } else if lower.contains(".fm") || lower.contains("_fm") || lower.contains("4op") {
        EngineFamily::Fm
    } else if lower.contains("pluck")
        || lower.contains("wind")
        || lower.contains("physical")
        || lower.contains("string")
        || lower.contains("modal")
        || lower.contains("bowed")
    {
        EngineFamily::PhysicalModeling
    } else {
        EngineFamily::Subtractive
    }
}

pub fn is_pitched_instrument(desc: &DspNodeDescriptor) -> bool {
    desc.category == NodeCategory::Instrument && !desc.kind.as_str().starts_with("drum.")
}

pub fn build_timbre_prior(kind: &str, family: EngineFamily) -> TimbrePrior {
    match kind {
        "synth.bass" => TimbrePrior {
            brightness_range_hz: [90.0, 1_800.0],
            attack_range_ms: [1.0, 40.0],
            decay_range_ms: [40.0, 800.0],
            harmonicity_preference: 0.85,
            transient_sharpness: 0.65,
            sustain_capability: 0.65,
            temporal_evolution: 0.35,
            pitch_range_hz: [32.0, 220.0],
            family_tags: vec!["bass".to_string(), "subtractive".to_string()],
        },
        "synth.lead" => TimbrePrior {
            brightness_range_hz: [700.0, 6_500.0],
            attack_range_ms: [1.0, 80.0],
            decay_range_ms: [80.0, 1_500.0],
            harmonicity_preference: 0.88,
            transient_sharpness: 0.55,
            sustain_capability: 0.85,
            temporal_evolution: 0.55,
            pitch_range_hz: [180.0, 2_400.0],
            family_tags: vec!["lead".to_string(), "subtractive".to_string()],
        },
        "synth.pad" => TimbrePrior {
            brightness_range_hz: [250.0, 2_800.0],
            attack_range_ms: [60.0, 2_500.0],
            decay_range_ms: [200.0, 4_000.0],
            harmonicity_preference: 0.82,
            transient_sharpness: 0.15,
            sustain_capability: 0.95,
            temporal_evolution: 0.65,
            pitch_range_hz: [90.0, 1_400.0],
            family_tags: vec!["pad".to_string(), "subtractive".to_string()],
        },
        "synth.poly" => TimbrePrior {
            brightness_range_hz: [300.0, 4_200.0],
            attack_range_ms: [2.0, 350.0],
            decay_range_ms: [80.0, 2_000.0],
            harmonicity_preference: 0.90,
            transient_sharpness: 0.45,
            sustain_capability: 0.80,
            temporal_evolution: 0.25,
            pitch_range_hz: [65.0, 2_200.0],
            family_tags: vec!["poly".to_string(), "subtractive".to_string()],
        },
        "synth.pluck" => TimbrePrior {
            brightness_range_hz: [450.0, 5_500.0],
            attack_range_ms: [0.5, 22.0],
            decay_range_ms: [35.0, 900.0],
            harmonicity_preference: 0.78,
            transient_sharpness: 0.92,
            sustain_capability: 0.12,
            temporal_evolution: 0.72,
            pitch_range_hz: [80.0, 2_000.0],
            family_tags: vec!["pluck".to_string(), "physical_modeling".to_string()],
        },
        "synth.wind" => TimbrePrior {
            brightness_range_hz: [350.0, 3_600.0],
            attack_range_ms: [18.0, 320.0],
            decay_range_ms: [120.0, 1_800.0],
            harmonicity_preference: 0.68,
            transient_sharpness: 0.30,
            sustain_capability: 0.88,
            temporal_evolution: 0.50,
            pitch_range_hz: [130.0, 2_200.0],
            family_tags: vec!["wind".to_string(), "physical_modeling".to_string()],
        },
        _ => match family {
            EngineFamily::Wavetable => TimbrePrior {
                brightness_range_hz: [400.0, 7_000.0],
                attack_range_ms: [1.0, 1_200.0],
                decay_range_ms: [60.0, 2_500.0],
                harmonicity_preference: 0.80,
                transient_sharpness: 0.50,
                sustain_capability: 0.85,
                temporal_evolution: 0.85,
                pitch_range_hz: [55.0, 2_600.0],
                family_tags: vec!["wavetable".to_string()],
            },
            EngineFamily::Fm => TimbrePrior {
                brightness_range_hz: [600.0, 8_000.0],
                attack_range_ms: [0.5, 180.0],
                decay_range_ms: [40.0, 1_800.0],
                harmonicity_preference: 0.55,
                transient_sharpness: 0.82,
                sustain_capability: 0.60,
                temporal_evolution: 0.75,
                pitch_range_hz: [65.0, 3_000.0],
                family_tags: vec!["fm".to_string()],
            },
            EngineFamily::PhysicalModeling => TimbrePrior {
                brightness_range_hz: [350.0, 5_000.0],
                attack_range_ms: [0.5, 250.0],
                decay_range_ms: [40.0, 1_500.0],
                harmonicity_preference: 0.74,
                transient_sharpness: 0.70,
                sustain_capability: 0.50,
                temporal_evolution: 0.65,
                pitch_range_hz: [75.0, 2_200.0],
                family_tags: vec!["physical_modeling".to_string()],
            },
            EngineFamily::Subtractive => TimbrePrior {
                brightness_range_hz: [200.0, 5_000.0],
                attack_range_ms: [1.0, 1_000.0],
                decay_range_ms: [50.0, 2_000.0],
                harmonicity_preference: 0.86,
                transient_sharpness: 0.45,
                sustain_capability: 0.80,
                temporal_evolution: 0.40,
                pitch_range_hz: [45.0, 2_200.0],
                family_tags: vec!["subtractive".to_string()],
            },
        },
    }
}

fn describe_engine(desc: &DspNodeDescriptor) -> EngineDescriptor {
    let kind = desc.kind.as_str().to_string();
    let family = classify_engine_family(&kind);
    let params = desc
        .params
        .iter()
        .map(|meta| {
            let (param_kind, min, max, variants) = match &meta.value_spec {
                ParamSpec::Float { min, max, .. } => (
                    "float".to_string(),
                    Some(min.get()),
                    Some(max.get()),
                    Vec::new(),
                ),
                ParamSpec::Int { min, max, .. } => (
                    "int".to_string(),
                    Some(*min as f64),
                    Some(*max as f64),
                    Vec::new(),
                ),
                ParamSpec::Bool { .. } => ("bool".to_string(), None, None, Vec::new()),
                ParamSpec::Enum { variants, .. } => (
                    "enum".to_string(),
                    None,
                    None,
                    variants.iter().map(|v| v.as_str().to_string()).collect(),
                ),
            };
            TunableParamDescriptor {
                key: meta.key.as_str().to_string(),
                display_name: meta.display_name.clone(),
                group: meta.group.clone(),
                kind: param_kind,
                min,
                max,
                variants,
                default_value: meta.default_value.clone(),
                curve: meta.curve,
                unit: meta.unit,
            }
        })
        .collect();
    EngineDescriptor {
        timbre_prior: build_timbre_prior(&kind, family),
        kind,
        display_name: desc.display_name.clone(),
        family,
        params,
        available: true,
    }
}

pub fn inventory_engines(
    registry: &DspNodeRegistry,
    family_filter: Option<EngineFamily>,
) -> EngineCatalog {
    let mut engines: Vec<EngineDescriptor> = registry
        .all_descriptors()
        .filter(|desc| is_pitched_instrument(desc))
        .map(describe_engine)
        .filter(|engine| family_filter.is_none_or(|target| engine.family == target))
        .collect();
    engines.sort_by(|a, b| a.kind.cmp(&b.kind));

    let target_families: Vec<EngineFamily> = match family_filter {
        Some(f) => vec![f],
        None => EngineFamily::ALL.to_vec(),
    };
    let families = target_families
        .into_iter()
        .map(|family| {
            let group: Vec<EngineDescriptor> = engines
                .iter()
                .filter(|engine| engine.family == family)
                .cloned()
                .collect();
            FamilyInventory {
                family,
                engine_count: group.len(),
                engines: group,
            }
        })
        .collect();

    EngineCatalog {
        total_engines: engines.len(),
        families,
        engines,
    }
}
