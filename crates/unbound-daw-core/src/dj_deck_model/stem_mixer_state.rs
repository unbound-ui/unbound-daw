use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    CrossfaderCurve, DEFAULT_DJ_BPM_MILLI, DJ_STEM_SCHEMA_VERSION, DeckSlot, DjDeckModelError,
    DjDeckState, MAX_DJ_DECKS, StemKind, validate_bpm_milli, validate_finite_f32_range,
};

pub const MIN_STEM_GAIN: f32 = 0.0;
pub const MAX_STEM_GAIN: f32 = 2.0;
pub const MIN_ISOLATOR_EQ_DB: f32 = -60.0;
pub const MAX_ISOLATOR_EQ_DB: f32 = 12.0;
pub const MIN_TRIM_DB: f32 = -24.0;
pub const MAX_TRIM_DB: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StemChannelState {
    pub kind: StemKind,
    pub gain: f32,
    pub muted: bool,
    pub kill: bool,
    pub fx_send_enabled: bool,
}

impl StemChannelState {
    pub const fn default_for_kind(kind: StemKind) -> Self {
        Self {
            kind,
            gain: 1.0,
            muted: false,
            kill: false,
            fx_send_enabled: false,
        }
    }

    pub fn effective_gain(&self) -> f32 {
        if self.muted || self.kill {
            0.0
        } else {
            self.gain
        }
    }

    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        validate_finite_f32_range("stem.gain", self.gain, MIN_STEM_GAIN, MAX_STEM_GAIN)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IsolatorEqBand {
    pub gain_db: f32,
    pub full_kill: bool,
}

impl Default for IsolatorEqBand {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            full_kill: false,
        }
    }
}

impl IsolatorEqBand {
    pub fn validate(&self, field: &str) -> Result<(), DjDeckModelError> {
        validate_finite_f32_range(field, self.gain_db, MIN_ISOLATOR_EQ_DB, MAX_ISOLATOR_EQ_DB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct IsolatorEqState {
    pub low: IsolatorEqBand,
    pub mid: IsolatorEqBand,
    pub high: IsolatorEqBand,
}

impl IsolatorEqState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        self.low.validate("isolator_eq.low.gain_db")?;
        self.mid.validate("isolator_eq.mid.gain_db")?;
        self.high.validate("isolator_eq.high.gain_db")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorFilterState {
    pub bipolar_amount: f32,
    pub resonance: f32,
    pub enabled: bool,
}

impl Default for ColorFilterState {
    fn default() -> Self {
        Self {
            bipolar_amount: 0.0,
            resonance: 0.25,
            enabled: true,
        }
    }
}

impl ColorFilterState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        validate_finite_f32_range(
            "color_filter.bipolar_amount",
            self.bipolar_amount,
            -1.0,
            1.0,
        )?;
        validate_finite_f32_range("color_filter.resonance", self.resonance, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BeatFxType {
    Bypass,
    BeatEcho,
    BeatRoll,
    StutterGate,
    SyncFlanger,
    WashReverb,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BeatFxSlotState {
    pub effect: BeatFxType,
    pub enabled: bool,
    pub beat_division_numerator: u8,
    pub beat_division_denominator: u8,
    pub wet_mix: f32,
    pub depth: f32,
}

impl Default for BeatFxSlotState {
    fn default() -> Self {
        Self {
            effect: BeatFxType::Bypass,
            enabled: false,
            beat_division_numerator: 1,
            beat_division_denominator: 2,
            wet_mix: 0.5,
            depth: 0.5,
        }
    }
}

impl BeatFxSlotState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if !(1..=32).contains(&self.beat_division_numerator)
            || !(1..=32).contains(&self.beat_division_denominator)
        {
            return Err(DjDeckModelError::InvalidBeatFxDivision {
                numerator: self.beat_division_numerator,
                denominator: self.beat_division_denominator,
            });
        }
        validate_finite_f32_range("beat_fx.wet_mix", self.wet_mix, 0.0, 1.0)?;
        validate_finite_f32_range("beat_fx.depth", self.depth, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckChannelMixerState {
    pub trim_db: f32,
    pub channel_fader: f32,
    pub pfl_cue_enabled: bool,
    pub isolator_eq: IsolatorEqState,
    pub color_filter: ColorFilterState,
    pub beat_fx: BeatFxSlotState,
    pub stems: BTreeMap<StemKind, StemChannelState>,
}

impl Default for DeckChannelMixerState {
    fn default() -> Self {
        let mut stems = BTreeMap::new();
        for kind in StemKind::ALL {
            stems.insert(kind, StemChannelState::default_for_kind(kind));
        }
        Self {
            trim_db: 0.0,
            channel_fader: 1.0,
            pfl_cue_enabled: false,
            isolator_eq: IsolatorEqState::default(),
            color_filter: ColorFilterState::default(),
            beat_fx: BeatFxSlotState::default(),
            stems,
        }
    }
}

impl DeckChannelMixerState {
    pub fn validate(&self, deck: DeckSlot) -> Result<(), DjDeckModelError> {
        validate_finite_f32_range("mixer.trim_db", self.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_finite_f32_range("mixer.channel_fader", self.channel_fader, 0.0, 1.0)?;
        self.isolator_eq.validate()?;
        self.color_filter.validate()?;
        self.beat_fx.validate()?;
        if self.stems.len() != StemKind::ALL.len() {
            return Err(DjDeckModelError::InvalidStemSet { deck });
        }
        for kind in StemKind::ALL {
            let Some(stem) = self.stems.get(&kind) else {
                return Err(DjDeckModelError::InvalidStemSet { deck });
            };
            if stem.kind != kind {
                return Err(DjDeckModelError::InvalidStemSet { deck });
            }
            stem.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DjStemStudioState {
    pub schema_version: u32,
    pub master_deck: Option<DeckSlot>,
    pub master_bpm_milli: u32,
    pub crossfader_position: f32,
    pub crossfader_curve: CrossfaderCurve,
    pub cue_master_mix: f32,
    pub decks: BTreeMap<DeckSlot, DjDeckState>,
}

impl Default for DjStemStudioState {
    fn default() -> Self {
        let mut decks = BTreeMap::new();
        for slot in DeckSlot::ALL {
            decks.insert(slot, DjDeckState::default_for_slot(slot));
        }
        Self {
            schema_version: DJ_STEM_SCHEMA_VERSION,
            master_deck: Some(DeckSlot::A),
            master_bpm_milli: DEFAULT_DJ_BPM_MILLI,
            crossfader_position: 0.5,
            crossfader_curve: CrossfaderCurve::ConstantPower,
            cue_master_mix: 0.5,
            decks,
        }
    }
}

impl DjStemStudioState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if self.schema_version != DJ_STEM_SCHEMA_VERSION {
            return Err(DjDeckModelError::SchemaVersionMismatch {
                expected: DJ_STEM_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        validate_bpm_milli(self.master_bpm_milli)?;
        validate_finite_f32_range("crossfader_position", self.crossfader_position, 0.0, 1.0)?;
        validate_finite_f32_range("cue_master_mix", self.cue_master_mix, 0.0, 1.0)?;
        if self.decks.len() != MAX_DJ_DECKS {
            return Err(DjDeckModelError::InvalidDeckCount {
                count: self.decks.len(),
                expected: MAX_DJ_DECKS,
            });
        }
        for slot in DeckSlot::ALL {
            let Some(deck) = self.decks.get(&slot) else {
                return Err(DjDeckModelError::MissingDeckSlot { slot });
            };
            if deck.slot != slot {
                return Err(DjDeckModelError::DeckSlotMismatch {
                    key: slot,
                    inner: deck.slot,
                });
            }
            deck.validate()?;
        }
        if let Some(master) = self.master_deck
            && !self.decks.contains_key(&master)
        {
            return Err(DjDeckModelError::InvalidMasterDeck { slot: master });
        }
        Ok(())
    }

    pub fn deck(&self, slot: DeckSlot) -> Option<&DjDeckState> {
        self.decks.get(&slot)
    }

    pub fn deck_mut(&mut self, slot: DeckSlot) -> Option<&mut DjDeckState> {
        self.decks.get_mut(&slot)
    }
}
