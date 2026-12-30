use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};

use crate::pedalboard::drive_fuzz::{FuzzParams, FuzzPedal, OverdriveParams, OverdrivePedal};
use crate::pedalboard::modulation::{
    ChorusParams, ChorusPedal, FlangerParams, FlangerPedal, PhaserParams, PhaserPedal,
};
use crate::pedalboard::spring_trem_wah::{
    AutoWahParams, AutoWahPedal, SpringReverbParams, SpringReverbPedal, TremoloParams, TremoloPedal,
};
use crate::pedalboard::{
    MAX_PEDAL_SLOTS, PEDAL_BYPASS_CROSSFADE_FRAMES, PedalKind, PedalZone, PedalboardError,
    sanitize_sample, validate_sample_rate, validate_stereo_buffers,
};
use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PedalConfig {
    Overdrive(OverdriveParams),
    Fuzz(FuzzParams),
    Chorus(ChorusParams),
    Phaser(PhaserParams),
    Flanger(FlangerParams),
    SpringReverb(SpringReverbParams),
    Tremolo(TremoloParams),
    AutoWah(AutoWahParams),
}

impl PedalConfig {
    pub const fn kind(self) -> PedalKind {
        match self {
            Self::Overdrive(_) => PedalKind::Overdrive,
            Self::Fuzz(_) => PedalKind::Fuzz,
            Self::Chorus(_) => PedalKind::Chorus,
            Self::Phaser(_) => PedalKind::Phaser,
            Self::Flanger(_) => PedalKind::Flanger,
            Self::SpringReverb(_) => PedalKind::SpringReverb,
            Self::Tremolo(_) => PedalKind::Tremolo,
            Self::AutoWah(_) => PedalKind::AutoWah,
        }
    }

    pub fn validate(&self) -> Result<(), PedalboardError> {
        match self {
            Self::Overdrive(p) => p.validate(),
            Self::Fuzz(p) => p.validate(),
            Self::Chorus(p) => p.validate(),
            Self::Phaser(p) => p.validate(),
            Self::Flanger(p) => p.validate(),
            Self::SpringReverb(p) => p.validate(),
            Self::Tremolo(p) => p.validate(),
            Self::AutoWah(p) => p.validate(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PedalEngine {
    Overdrive(OverdrivePedal),
    Fuzz(FuzzPedal),
    Chorus(ChorusPedal),
    Phaser(PhaserPedal),
    Flanger(FlangerPedal),
    SpringReverb(SpringReverbPedal),
    Tremolo(TremoloPedal),
    AutoWah(AutoWahPedal),
}

impl PedalEngine {
    pub fn from_config(sample_rate_hz: f64, config: PedalConfig) -> Result<Self, PedalboardError> {
        match config {
            PedalConfig::Overdrive(p) => {
                Ok(Self::Overdrive(OverdrivePedal::new(sample_rate_hz, p)?))
            }
            PedalConfig::Fuzz(p) => Ok(Self::Fuzz(FuzzPedal::new(sample_rate_hz, p)?)),
            PedalConfig::Chorus(p) => Ok(Self::Chorus(ChorusPedal::new(sample_rate_hz, p)?)),
            PedalConfig::Phaser(p) => Ok(Self::Phaser(PhaserPedal::new(sample_rate_hz, p)?)),
            PedalConfig::Flanger(p) => Ok(Self::Flanger(FlangerPedal::new(sample_rate_hz, p)?)),
            PedalConfig::SpringReverb(p) => Ok(Self::SpringReverb(SpringReverbPedal::new(
                sample_rate_hz,
                p,
            )?)),
            PedalConfig::Tremolo(p) => Ok(Self::Tremolo(TremoloPedal::new(sample_rate_hz, p)?)),
            PedalConfig::AutoWah(p) => Ok(Self::AutoWah(AutoWahPedal::new(sample_rate_hz, p)?)),
        }
    }

    pub const fn kind(&self) -> PedalKind {
        match self {
            Self::Overdrive(_) => PedalKind::Overdrive,
            Self::Fuzz(_) => PedalKind::Fuzz,
            Self::Chorus(_) => PedalKind::Chorus,
            Self::Phaser(_) => PedalKind::Phaser,
            Self::Flanger(_) => PedalKind::Flanger,
            Self::SpringReverb(_) => PedalKind::SpringReverb,
            Self::Tremolo(_) => PedalKind::Tremolo,
            Self::AutoWah(_) => PedalKind::AutoWah,
        }
    }

    pub fn config(&self) -> PedalConfig {
        match self {
            Self::Overdrive(p) => PedalConfig::Overdrive(p.params()),
            Self::Fuzz(p) => PedalConfig::Fuzz(p.params()),
            Self::Chorus(p) => PedalConfig::Chorus(p.params()),
            Self::Phaser(p) => PedalConfig::Phaser(p.params()),
            Self::Flanger(p) => PedalConfig::Flanger(p.params()),
            Self::SpringReverb(p) => PedalConfig::SpringReverb(p.params()),
            Self::Tremolo(p) => PedalConfig::Tremolo(p.params()),
            Self::AutoWah(p) => PedalConfig::AutoWah(p.params()),
        }
    }

    pub fn update_config(
        &mut self,
        sample_rate_hz: f64,
        config: PedalConfig,
    ) -> Result<(), PedalboardError> {
        match (self, config) {
            (Self::Overdrive(p), PedalConfig::Overdrive(params)) => p.set_params(params),
            (Self::Fuzz(p), PedalConfig::Fuzz(params)) => p.set_params(params),
            (Self::Chorus(p), PedalConfig::Chorus(params)) => p.set_params(params),
            (Self::Phaser(p), PedalConfig::Phaser(params)) => p.set_params(params),
            (Self::Flanger(p), PedalConfig::Flanger(params)) => p.set_params(params),
            (Self::SpringReverb(p), PedalConfig::SpringReverb(params)) => p.set_params(params),
            (Self::Tremolo(p), PedalConfig::Tremolo(params)) => p.set_params(params),
            (Self::AutoWah(p), PedalConfig::AutoWah(params)) => p.set_params(params),
            (slot_engine, new_config) => {
                *slot_engine = Self::from_config(sample_rate_hz, new_config)?;
                Ok(())
            }
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::Overdrive(p) => p.reset(),
            Self::Fuzz(p) => p.reset(),
            Self::Chorus(p) => p.reset(),
            Self::Phaser(p) => p.reset(),
            Self::Flanger(p) => p.reset(),
            Self::SpringReverb(p) => p.reset(),
            Self::Tremolo(p) => p.reset(),
            Self::AutoWah(p) => p.reset(),
        }
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        match self {
            Self::Overdrive(p) => p.process_frame(in_l, in_r),
            Self::Fuzz(p) => p.process_frame(in_l, in_r),
            Self::Chorus(p) => p.process_frame(in_l, in_r),
            Self::Phaser(p) => p.process_frame(in_l, in_r),
            Self::Flanger(p) => p.process_frame(in_l, in_r),
            Self::SpringReverb(p) => p.process_frame(in_l, in_r),
            Self::Tremolo(p) => p.process_frame(in_l, in_r),
            Self::AutoWah(p) => p.process_frame(in_l, in_r),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PedalSlot {
    zone: PedalZone,
    bypassed: bool,
    bypass_fade_pos: usize,
    engine: PedalEngine,
}

impl PedalSlot {
    pub fn new(
        sample_rate_hz: f64,
        zone: PedalZone,
        config: PedalConfig,
    ) -> Result<Self, PedalboardError> {
        let engine = PedalEngine::from_config(sample_rate_hz, config)?;
        Ok(Self {
            zone,
            bypassed: false,
            bypass_fade_pos: 0,
            engine,
        })
    }

    pub const fn zone(&self) -> PedalZone {
        self.zone
    }

    pub fn set_zone(&mut self, zone: PedalZone) {
        self.zone = zone;
    }

    pub const fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub const fn kind(&self) -> PedalKind {
        self.engine.kind()
    }

    pub fn config(&self) -> PedalConfig {
        self.engine.config()
    }

    pub fn engine(&self) -> &PedalEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut PedalEngine {
        &mut self.engine
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.bypass_fade_pos = if self.bypassed {
            PEDAL_BYPASS_CROSSFADE_FRAMES
        } else {
            0
        };
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);

        if self.bypassed && self.bypass_fade_pos >= PEDAL_BYPASS_CROSSFADE_FRAMES {
            return (dry_l, dry_r);
        }

        let (wet_l, wet_r) = self.engine.process_frame(dry_l, dry_r);

        if !self.bypassed && self.bypass_fade_pos == 0 {
            return (
                flush_denormal(sanitize_sample(wet_l)),
                flush_denormal(sanitize_sample(wet_r)),
            );
        }

        let target_pos = if self.bypassed {
            PEDAL_BYPASS_CROSSFADE_FRAMES
        } else {
            0
        };
        if self.bypass_fade_pos < target_pos {
            self.bypass_fade_pos += 1;
        } else if self.bypass_fade_pos > target_pos {
            self.bypass_fade_pos -= 1;
        }

        let t = (self.bypass_fade_pos as f64) / (PEDAL_BYPASS_CROSSFADE_FRAMES as f64);
        let angle = t * FRAC_PI_2;
        let dry_gain = angle.sin();
        let wet_gain = angle.cos();

        let out_l = flush_denormal(sanitize_sample(dry_l * dry_gain + wet_l * wet_gain));
        let out_r = flush_denormal(sanitize_sample(dry_r * dry_gain + wet_r * wet_gain));
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
pub struct PedalboardChain {
    sample_rate_hz: f64,
    slots: [Option<PedalSlot>; MAX_PEDAL_SLOTS],
}

impl PedalboardChain {
    pub fn new(sample_rate_hz: f64) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            slots: std::array::from_fn(|_| None),
        })
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn active_slot_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn slot(&self, index: usize) -> Result<Option<&PedalSlot>, PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        Ok(self.slots[index].as_ref())
    }

    pub fn slot_mut(&mut self, index: usize) -> Result<Option<&mut PedalSlot>, PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        Ok(self.slots[index].as_mut())
    }

    pub fn insert_pedal(
        &mut self,
        index: usize,
        zone: PedalZone,
        config: PedalConfig,
    ) -> Result<(), PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        let slot = PedalSlot::new(self.sample_rate_hz, zone, config)?;
        self.slots[index] = Some(slot);
        Ok(())
    }

    pub fn push_pedal(
        &mut self,
        zone: PedalZone,
        config: PedalConfig,
    ) -> Result<usize, PedalboardError> {
        let Some(index) = self.slots.iter().position(Option::is_none) else {
            return Err(PedalboardError::BoardFull {
                max_slots: MAX_PEDAL_SLOTS,
            });
        };
        let slot = PedalSlot::new(self.sample_rate_hz, zone, config)?;
        self.slots[index] = Some(slot);
        Ok(index)
    }

    pub fn remove_pedal(&mut self, index: usize) -> Result<Option<PedalSlot>, PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        Ok(self.slots[index].take())
    }

    pub fn reorder_slot(
        &mut self,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), PedalboardError> {
        if from_index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index: from_index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        if to_index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index: to_index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        if self.slots[from_index].is_none() {
            return Err(PedalboardError::EmptySlot { index: from_index });
        }
        if from_index == to_index {
            return Ok(());
        }
        let moved = self.slots[from_index].take();
        if from_index < to_index {
            for idx in from_index..to_index {
                self.slots[idx] = self.slots[idx + 1].take();
            }
        } else {
            for idx in (to_index + 1..=from_index).rev() {
                self.slots[idx] = self.slots[idx - 1].take();
            }
        }
        self.slots[to_index] = moved;
        Ok(())
    }

    pub fn set_slot_zone(&mut self, index: usize, zone: PedalZone) -> Result<(), PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        let Some(slot) = self.slots[index].as_mut() else {
            return Err(PedalboardError::EmptySlot { index });
        };
        slot.set_zone(zone);
        Ok(())
    }

    pub fn set_slot_bypass(&mut self, index: usize, bypassed: bool) -> Result<(), PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        let Some(slot) = self.slots[index].as_mut() else {
            return Err(PedalboardError::EmptySlot { index });
        };
        slot.set_bypassed(bypassed);
        Ok(())
    }

    pub fn update_slot_config(
        &mut self,
        index: usize,
        config: PedalConfig,
    ) -> Result<(), PedalboardError> {
        if index >= MAX_PEDAL_SLOTS {
            return Err(PedalboardError::InvalidSlotIndex {
                index,
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        let Some(slot) = self.slots[index].as_mut() else {
            return Err(PedalboardError::EmptySlot { index });
        };
        slot.engine.update_config(self.sample_rate_hz, config)
    }

    pub fn reset(&mut self) {
        for slot in self.slots.iter_mut().flatten() {
            slot.reset();
        }
    }

    pub fn process_pre_amp_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), PedalboardError> {
        self.process_zone_block(PedalZone::PreAmp, in_l, in_r, out_l, out_r)
    }

    pub fn process_post_amp_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), PedalboardError> {
        self.process_zone_block(PedalZone::PostAmpLoop, in_l, in_r, out_l, out_r)
    }

    pub fn process_zone_block(
        &mut self,
        zone: PedalZone,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), PedalboardError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let mut l = sanitize_sample(in_l[i]);
            let mut r = sanitize_sample(in_r[i]);
            for slot in self.slots.iter_mut().flatten() {
                if slot.zone == zone {
                    (l, r) = slot.process_frame(l, r);
                }
            }
            out_l[i] = flush_denormal(sanitize_sample(l));
            out_r[i] = flush_denormal(sanitize_sample(r));
        }
        Ok(())
    }

    pub fn process_all_offline(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), PedalboardError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let mut l = sanitize_sample(in_l[i]);
            let mut r = sanitize_sample(in_r[i]);
            for slot in self.slots.iter_mut().flatten() {
                if slot.zone == PedalZone::PreAmp {
                    (l, r) = slot.process_frame(l, r);
                }
            }
            for slot in self.slots.iter_mut().flatten() {
                if slot.zone == PedalZone::PostAmpLoop {
                    (l, r) = slot.process_frame(l, r);
                }
            }
            out_l[i] = flush_denormal(sanitize_sample(l));
            out_r[i] = flush_denormal(sanitize_sample(r));
        }
        Ok(())
    }
}
