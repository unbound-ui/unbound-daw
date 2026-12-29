mod bass;
mod drums;
mod helpers;
mod lead;
mod pad;
mod pluck_keys;
mod sfx_physical;
mod wavetable_fm;

use serde::{Deserialize, Serialize};

use crate::preset_library::types::{PresetEnvelopeV1, PresetId, PresetLibraryError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactoryInstrumentFamily {
    Bass,
    Lead,
    Pad,
    Pluck,
    Keys,
    Drums,
    Sfx,
    Physical,
    Wavetable,
    Fm,
}

impl FactoryInstrumentFamily {
    pub const ALL: [Self; 10] = [
        Self::Bass,
        Self::Lead,
        Self::Pad,
        Self::Pluck,
        Self::Keys,
        Self::Drums,
        Self::Sfx,
        Self::Physical,
        Self::Wavetable,
        Self::Fm,
    ];

    pub const fn category_path(self) -> &'static str {
        match self {
            Self::Bass => "instruments/bass",
            Self::Lead => "instruments/lead",
            Self::Pad => "instruments/pad",
            Self::Pluck => "instruments/pluck",
            Self::Keys => "instruments/keys",
            Self::Drums => "drums/kits",
            Self::Sfx => "sfx/transitions",
            Self::Physical => "instruments/physical",
            Self::Wavetable => "instruments/wavetable",
            Self::Fm => "instruments/fm",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Bass => "贝斯",
            Self::Lead => "主奏",
            Self::Pad => "铺底氛围",
            Self::Pluck => "拨弦弹拨",
            Self::Keys => "键盘电钢",
            Self::Drums => "鼓组打击",
            Self::Sfx => "特效转场",
            Self::Physical => "物理建模",
            Self::Wavetable => "波表音色",
            Self::Fm => "调频合成",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewNoteEvent {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactoryInstrumentPresetSpec {
    pub envelope: PresetEnvelopeV1,
    pub preview_notes: Vec<PreviewNoteEvent>,
}

pub fn build_factory_instrument_specs()
-> Result<Vec<FactoryInstrumentPresetSpec>, PresetLibraryError> {
    let mut specs = Vec::with_capacity(120);
    specs.extend(bass::build_bass_presets()?);
    specs.extend(lead::build_lead_presets()?);
    specs.extend(pad::build_pad_presets()?);
    specs.extend(pluck_keys::build_pluck_and_keys_presets()?);
    specs.extend(drums::build_drum_presets()?);
    specs.extend(sfx_physical::build_sfx_and_physical_presets()?);
    specs.extend(wavetable_fm::build_wavetable_and_fm_presets()?);
    Ok(specs)
}

pub fn build_factory_instrument_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    Ok(build_factory_instrument_specs()?
        .into_iter()
        .map(|spec| spec.envelope)
        .collect())
}

pub fn preview_notes_for_preset(
    preset_id: &PresetId,
) -> Result<Vec<PreviewNoteEvent>, PresetLibraryError> {
    let specs = build_factory_instrument_specs()?;
    specs
        .into_iter()
        .find(|spec| &spec.envelope.metadata.id == preset_id)
        .map(|spec| spec.preview_notes)
        .ok_or_else(|| PresetLibraryError::PresetNotFound {
            id: preset_id.clone(),
        })
}
