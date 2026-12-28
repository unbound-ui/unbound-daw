use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::timebase::SampleRate;

use crate::RenderSeed;
use crate::audio_clip::{AudioAssetStore, resample_stereo_sinc};
use crate::nodes::db_to_linear;

use super::synth::{WhiteboxDrumKind, render_whitebox_percussion};

pub const SAMPLER_MATRIX_MAX_VOICES: usize = 32;
pub const SAMPLER_MATRIX_MAX_SEND_BUSES: usize = 8;
pub const MIN_SAMPLER_GAIN_DB: f64 = -96.0;
pub const MAX_SAMPLER_GAIN_DB: f64 = 12.0;
pub const MIN_CHOKE_FADE_MS: f64 = 0.5;
pub const MAX_CHOKE_FADE_MS: f64 = 100.0;
pub const MIN_FILTER_CUTOFF_HZ: f64 = 20.0;
pub const MAX_FILTER_CUTOFF_HZ: f64 = 22_000.0;
pub const MIN_FILTER_Q: f64 = 0.1;
pub const MAX_FILTER_Q: f64 = 18.0;
pub const MIN_PITCH_SEMITONES: i8 = -48;
pub const MAX_PITCH_SEMITONES: i8 = 48;
pub const MIN_WHITEBOX_DURATION_MS: f64 = 5.0;
pub const MAX_WHITEBOX_DURATION_MS: f64 = 10_000.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SamplerMatrixError {
    #[error("sampler matrix patch name must not be empty")]
    EmptyPatchName,
    #[error("sampler matrix patch must declare at least one key-velocity zone")]
    EmptyZones,
    #[error(
        "invalid master gain {gain_db} dB; expected finite value in {MIN_SAMPLER_GAIN_DB}..={MAX_SAMPLER_GAIN_DB}"
    )]
    InvalidMasterGainDb { gain_db: f64 },
    #[error(
        "invalid choke fade {choke_fade_ms} ms; expected finite value in {MIN_CHOKE_FADE_MS}..={MAX_CHOKE_FADE_MS}"
    )]
    InvalidChokeFadeMs { choke_fade_ms: f64 },
    #[error("send bus count {count} exceeds maximum {max}")]
    TooManySendBuses { count: usize, max: usize },
    #[error("duplicate round-robin group id {group_id}")]
    DuplicateRoundRobinGroupId { group_id: u32 },
    #[error("duplicate key-velocity zone id {zone_id}")]
    DuplicateZoneId { zone_id: u32 },
    #[error(
        "zone {zone_id} has invalid key range {key_min}..={key_max} (expected 0..=127 and key_min <= key_max)"
    )]
    InvalidKeyRange {
        zone_id: u32,
        key_min: u8,
        key_max: u8,
    },
    #[error("zone {zone_id} has invalid root key {root_key} (expected 0..=127)")]
    InvalidRootKey { zone_id: u32, root_key: u8 },
    #[error(
        "zone {zone_id} has invalid velocity range {vel_min}..={vel_max} (expected 1..=127 and vel_min <= vel_max)"
    )]
    InvalidVelocityRange {
        zone_id: u32,
        vel_min: u8,
        vel_max: u8,
    },
    #[error("zone {zone_id} references unknown round-robin group id {group_id}")]
    UnknownRoundRobinGroup { zone_id: u32, group_id: u32 },
    #[error("invalid choke group id {choke_group_id}; must be non-zero")]
    InvalidChokeGroupId { choke_group_id: u16 },
    #[error("zone {zone_id} must contain at least one slot")]
    EmptyZoneSlots { zone_id: u32 },
    #[error("zone {zone_id} contains duplicate slot id {slot_id}")]
    DuplicateSlotId { zone_id: u32, slot_id: u32 },
    #[error("zone {zone_id} slot {slot_id} references missing audio asset {}", asset_id.get())]
    MissingAudioAsset {
        zone_id: u32,
        slot_id: u32,
        asset_id: AudioAssetId,
    },
    #[error("zone {zone_id} slot {slot_id} references empty audio asset {}", asset_id.get())]
    EmptyAudioAsset {
        zone_id: u32,
        slot_id: u32,
        asset_id: AudioAssetId,
    },
    #[error(
        "zone {zone_id} slot {slot_id} has invalid whitebox percussion duration {duration_ms} ms"
    )]
    InvalidWhiteboxDurationMs {
        zone_id: u32,
        slot_id: u32,
        duration_ms: f64,
    },
    #[error(
        "zone {zone_id} slot {slot_id} has invalid sample frame range {start_frame}..{end_frame} (available {available_frames})"
    )]
    InvalidSampleRange {
        zone_id: u32,
        slot_id: u32,
        start_frame: u64,
        end_frame: u64,
        available_frames: u64,
    },
    #[error(
        "zone {zone_id} slot {slot_id} has invalid loop range {loop_start}..{loop_end} within sample range {sample_start}..{sample_end}"
    )]
    InvalidLoopRange {
        zone_id: u32,
        slot_id: u32,
        loop_start: u64,
        loop_end: u64,
        sample_start: u64,
        sample_end: u64,
    },
    #[error(
        "zone {zone_id} slot {slot_id} has invalid loop crossfade {crossfade_frames} frames (max {max_crossfade_frames})"
    )]
    InvalidLoopCrossfade {
        zone_id: u32,
        slot_id: u32,
        crossfade_frames: u64,
        max_crossfade_frames: u64,
    },
    #[error("zone {zone_id} slot {slot_id} has invalid pitch tune ({semitones} st, {cents} cents)")]
    InvalidPitchTune {
        zone_id: u32,
        slot_id: u32,
        semitones: i8,
        cents: f64,
    },
    #[error("zone {zone_id} slot {slot_id} has invalid gain {gain_db} dB")]
    InvalidSlotGainDb {
        zone_id: u32,
        slot_id: u32,
        gain_db: f64,
    },
    #[error("zone {zone_id} slot {slot_id} has invalid pan {pan}")]
    InvalidSlotPan {
        zone_id: u32,
        slot_id: u32,
        pan: f64,
    },
    #[error("zone {zone_id} slot {slot_id} has invalid ADSR parameter '{field}': {value}")]
    InvalidAdsr {
        zone_id: u32,
        slot_id: u32,
        field: &'static str,
        value: f64,
    },
    #[error("zone {zone_id} slot {slot_id} has invalid filter parameter '{field}': {value}")]
    InvalidFilterConfig {
        zone_id: u32,
        slot_id: u32,
        field: &'static str,
        value: f64,
    },
    #[error(
        "zone {zone_id} slot {slot_id} send bus index {bus_index} out of range (send_bus_count={send_bus_count})"
    )]
    InvalidSendBusIndex {
        zone_id: u32,
        slot_id: u32,
        bus_index: usize,
        send_bus_count: usize,
    },
    #[error("zone {zone_id} slot {slot_id} has duplicate send bus index {bus_index}")]
    DuplicateSendBusIndex {
        zone_id: u32,
        slot_id: u32,
        bus_index: usize,
    },
    #[error("zone {zone_id} slot {slot_id} send bus {bus_index} has invalid gain {gain_db} dB")]
    InvalidSendGainDb {
        zone_id: u32,
        slot_id: u32,
        bus_index: usize,
        gain_db: f64,
    },
    #[error("invalid render length {total_frames}; must be greater than zero")]
    InvalidRenderFrames { total_frames: usize },
    #[error("send buffer count mismatch: provided {provided}, expected {expected}")]
    InvalidSendBufferCount { provided: usize, expected: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ChokeGroupId(u16);

impl ChokeGroupId {
    pub fn new(id: u16) -> Result<Self, SamplerMatrixError> {
        if id == 0 {
            return Err(SamplerMatrixError::InvalidChokeGroupId { choke_group_id: id });
        }
        Ok(Self(id))
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundRobinMode {
    Sequential,
    SeededShuffle { seed: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundRobinGroup {
    pub group_id: u32,
    pub mode: RoundRobinMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SamplerLoopRange {
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub crossfade_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SamplerPitchTune {
    pub semitones: i8,
    pub cents: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SamplerAdsrConfig {
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain_level: f64,
    pub release_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SamplerFilterMode {
    Lowpass,
    Highpass,
    Bandpass,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SamplerFilterConfig {
    pub enabled: bool,
    pub mode: SamplerFilterMode,
    pub cutoff_hz: f64,
    pub resonance_q: f64,
    pub env_depth_hz: f64,
    pub env_adsr: SamplerAdsrConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SamplerSendGain {
    pub bus_index: usize,
    pub gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SamplerSlotSource {
    AudioAsset {
        asset_id: AudioAssetId,
    },
    WhiteboxPercussion {
        kind: WhiteboxDrumKind,
        duration_ms: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerSlot {
    pub slot_id: u32,
    pub source: SamplerSlotSource,
    pub sample_start_frame: u64,
    pub sample_end_frame: u64,
    pub loop_range: Option<SamplerLoopRange>,
    pub pitch_tune: SamplerPitchTune,
    pub gain_db: f64,
    pub pan: f64,
    pub amp_adsr: SamplerAdsrConfig,
    pub filter: SamplerFilterConfig,
    pub output_sends: Vec<SamplerSendGain>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyVelocityZone {
    pub zone_id: u32,
    pub key_min: u8,
    pub key_max: u8,
    pub root_key: u8,
    pub pitch_track: bool,
    pub vel_min: u8,
    pub vel_max: u8,
    pub round_robin_group_id: Option<u32>,
    pub choke_group: Option<ChokeGroupId>,
    pub slots: Vec<SamplerSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerMatrixPatch {
    pub name: String,
    pub master_gain_db: f64,
    pub choke_fade_ms: f64,
    pub dc_block_enabled: bool,
    pub safety_limiter_enabled: bool,
    pub send_bus_count: usize,
    pub round_robin_groups: Vec<RoundRobinGroup>,
    pub zones: Vec<KeyVelocityZone>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledLoopRange {
    pub loop_start_frame: usize,
    pub loop_end_frame: usize,
    pub crossfade_frames: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledRoundRobinGroup {
    pub group_id: u32,
    pub mode: RoundRobinMode,
}

#[derive(Debug, Clone)]
pub struct CompiledSamplerSlot {
    pub slot_id: u32,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
    pub sample_start_frame: usize,
    pub sample_end_frame: usize,
    pub loop_range: Option<CompiledLoopRange>,
    pub tune_semitones: f64,
    pub gain_linear: f64,
    pub pan: f64,
    pub amp_adsr: SamplerAdsrConfig,
    pub filter: SamplerFilterConfig,
    pub send_gains_linear: [f64; SAMPLER_MATRIX_MAX_SEND_BUSES],
}

#[derive(Debug, Clone)]
pub struct CompiledZone {
    pub zone_id: u32,
    pub key_min: u8,
    pub key_max: u8,
    pub root_key: u8,
    pub pitch_track: bool,
    pub vel_min: u8,
    pub vel_max: u8,
    pub round_robin_group_idx: Option<usize>,
    pub choke_group: Option<ChokeGroupId>,
    pub slots: Vec<CompiledSamplerSlot>,
}

#[derive(Debug, Clone)]
pub struct CompiledSamplerMatrix {
    pub name: String,
    pub sample_rate: SampleRate,
    pub master_gain_linear: f64,
    pub choke_fade_frames: usize,
    pub dc_block_enabled: bool,
    pub safety_limiter_enabled: bool,
    pub send_bus_count: usize,
    pub round_robin_groups: Vec<CompiledRoundRobinGroup>,
    pub zones: Vec<CompiledZone>,
}

impl CompiledSamplerMatrix {
    pub fn compile(
        patch: &SamplerMatrixPatch,
        sample_rate: SampleRate,
        assets: &AudioAssetStore,
        seed: RenderSeed,
    ) -> Result<Self, SamplerMatrixError> {
        if patch.name.trim().is_empty() {
            return Err(SamplerMatrixError::EmptyPatchName);
        }
        if patch.zones.is_empty() {
            return Err(SamplerMatrixError::EmptyZones);
        }
        if !patch.master_gain_db.is_finite()
            || !(MIN_SAMPLER_GAIN_DB..=MAX_SAMPLER_GAIN_DB).contains(&patch.master_gain_db)
        {
            return Err(SamplerMatrixError::InvalidMasterGainDb {
                gain_db: patch.master_gain_db,
            });
        }
        if !patch.choke_fade_ms.is_finite()
            || !(MIN_CHOKE_FADE_MS..=MAX_CHOKE_FADE_MS).contains(&patch.choke_fade_ms)
        {
            return Err(SamplerMatrixError::InvalidChokeFadeMs {
                choke_fade_ms: patch.choke_fade_ms,
            });
        }
        if patch.send_bus_count > SAMPLER_MATRIX_MAX_SEND_BUSES {
            return Err(SamplerMatrixError::TooManySendBuses {
                count: patch.send_bus_count,
                max: SAMPLER_MATRIX_MAX_SEND_BUSES,
            });
        }

        let mut rr_index_by_id = BTreeMap::new();
        let mut compiled_rr = Vec::with_capacity(patch.round_robin_groups.len());
        for group in &patch.round_robin_groups {
            if rr_index_by_id
                .insert(group.group_id, compiled_rr.len())
                .is_some()
            {
                return Err(SamplerMatrixError::DuplicateRoundRobinGroupId {
                    group_id: group.group_id,
                });
            }
            compiled_rr.push(CompiledRoundRobinGroup {
                group_id: group.group_id,
                mode: group.mode,
            });
        }

        let mut seen_zones = BTreeSet::new();
        let mut compiled_zones = Vec::with_capacity(patch.zones.len());
        for zone in &patch.zones {
            if !seen_zones.insert(zone.zone_id) {
                return Err(SamplerMatrixError::DuplicateZoneId {
                    zone_id: zone.zone_id,
                });
            }
            if zone.key_min > 127 || zone.key_max > 127 || zone.key_min > zone.key_max {
                return Err(SamplerMatrixError::InvalidKeyRange {
                    zone_id: zone.zone_id,
                    key_min: zone.key_min,
                    key_max: zone.key_max,
                });
            }
            if zone.root_key > 127 {
                return Err(SamplerMatrixError::InvalidRootKey {
                    zone_id: zone.zone_id,
                    root_key: zone.root_key,
                });
            }
            if zone.vel_min == 0
                || zone.vel_min > 127
                || zone.vel_max > 127
                || zone.vel_min > zone.vel_max
            {
                return Err(SamplerMatrixError::InvalidVelocityRange {
                    zone_id: zone.zone_id,
                    vel_min: zone.vel_min,
                    vel_max: zone.vel_max,
                });
            }
            if let Some(choke) = zone.choke_group
                && choke.get() == 0
            {
                return Err(SamplerMatrixError::InvalidChokeGroupId {
                    choke_group_id: choke.get(),
                });
            }

            let round_robin_group_idx = match zone.round_robin_group_id {
                Some(group_id) => {
                    let idx = rr_index_by_id.get(&group_id).copied().ok_or(
                        SamplerMatrixError::UnknownRoundRobinGroup {
                            zone_id: zone.zone_id,
                            group_id,
                        },
                    )?;
                    Some(idx)
                }
                None => None,
            };

            if zone.slots.is_empty() {
                return Err(SamplerMatrixError::EmptyZoneSlots {
                    zone_id: zone.zone_id,
                });
            }

            let mut seen_slots = BTreeSet::new();
            let mut compiled_slots = Vec::with_capacity(zone.slots.len());
            for slot in &zone.slots {
                if !seen_slots.insert(slot.slot_id) {
                    return Err(SamplerMatrixError::DuplicateSlotId {
                        zone_id: zone.zone_id,
                        slot_id: slot.slot_id,
                    });
                }
                let compiled_slot = compile_slot(
                    zone.zone_id,
                    slot,
                    patch.send_bus_count,
                    sample_rate,
                    assets,
                    seed,
                )?;
                compiled_slots.push(compiled_slot);
            }

            compiled_zones.push(CompiledZone {
                zone_id: zone.zone_id,
                key_min: zone.key_min,
                key_max: zone.key_max,
                root_key: zone.root_key,
                pitch_track: zone.pitch_track,
                vel_min: zone.vel_min,
                vel_max: zone.vel_max,
                round_robin_group_idx,
                choke_group: zone.choke_group,
                slots: compiled_slots,
            });
        }

        let choke_fade_frames =
            ((patch.choke_fade_ms * 0.001 * f64::from(sample_rate.get())).round() as usize).max(1);

        Ok(Self {
            name: patch.name.clone(),
            sample_rate,
            master_gain_linear: db_to_linear(patch.master_gain_db),
            choke_fade_frames,
            dc_block_enabled: patch.dc_block_enabled,
            safety_limiter_enabled: patch.safety_limiter_enabled,
            send_bus_count: patch.send_bus_count,
            round_robin_groups: compiled_rr,
            zones: compiled_zones,
        })
    }
}

fn compile_slot(
    zone_id: u32,
    slot: &SamplerSlot,
    send_bus_count: usize,
    sample_rate: SampleRate,
    assets: &AudioAssetStore,
    seed: RenderSeed,
) -> Result<CompiledSamplerSlot, SamplerMatrixError> {
    if !(MIN_PITCH_SEMITONES..=MAX_PITCH_SEMITONES).contains(&slot.pitch_tune.semitones)
        || !slot.pitch_tune.cents.is_finite()
        || !(-100.0..=100.0).contains(&slot.pitch_tune.cents)
    {
        return Err(SamplerMatrixError::InvalidPitchTune {
            zone_id,
            slot_id: slot.slot_id,
            semitones: slot.pitch_tune.semitones,
            cents: slot.pitch_tune.cents,
        });
    }
    if !slot.gain_db.is_finite()
        || !(MIN_SAMPLER_GAIN_DB..=MAX_SAMPLER_GAIN_DB).contains(&slot.gain_db)
    {
        return Err(SamplerMatrixError::InvalidSlotGainDb {
            zone_id,
            slot_id: slot.slot_id,
            gain_db: slot.gain_db,
        });
    }
    if !slot.pan.is_finite() || !(-1.0..=1.0).contains(&slot.pan) {
        return Err(SamplerMatrixError::InvalidSlotPan {
            zone_id,
            slot_id: slot.slot_id,
            pan: slot.pan,
        });
    }

    validate_adsr(zone_id, slot.slot_id, &slot.amp_adsr)?;
    validate_filter(zone_id, slot.slot_id, &slot.filter)?;

    let mut seen_sends = BTreeSet::new();
    let mut send_gains_linear = [0.0_f64; SAMPLER_MATRIX_MAX_SEND_BUSES];
    for send in &slot.output_sends {
        if send.bus_index >= send_bus_count {
            return Err(SamplerMatrixError::InvalidSendBusIndex {
                zone_id,
                slot_id: slot.slot_id,
                bus_index: send.bus_index,
                send_bus_count,
            });
        }
        if !seen_sends.insert(send.bus_index) {
            return Err(SamplerMatrixError::DuplicateSendBusIndex {
                zone_id,
                slot_id: slot.slot_id,
                bus_index: send.bus_index,
            });
        }
        if !send.gain_db.is_finite()
            || !(MIN_SAMPLER_GAIN_DB..=MAX_SAMPLER_GAIN_DB).contains(&send.gain_db)
        {
            return Err(SamplerMatrixError::InvalidSendGainDb {
                zone_id,
                slot_id: slot.slot_id,
                bus_index: send.bus_index,
                gain_db: send.gain_db,
            });
        }
        send_gains_linear[send.bus_index] = db_to_linear(send.gain_db);
    }

    let (left, right, src_rate_hz, available_frames) = match slot.source {
        SamplerSlotSource::AudioAsset { asset_id } => {
            let asset = assets
                .get(asset_id)
                .ok_or(SamplerMatrixError::MissingAudioAsset {
                    zone_id,
                    slot_id: slot.slot_id,
                    asset_id,
                })?;
            let frames = asset.frame_count();
            if frames == 0 {
                return Err(SamplerMatrixError::EmptyAudioAsset {
                    zone_id,
                    slot_id: slot.slot_id,
                    asset_id,
                });
            }
            (
                Arc::clone(&asset.left),
                Arc::clone(&asset.right),
                asset.sample_rate_hz,
                frames,
            )
        }
        SamplerSlotSource::WhiteboxPercussion { kind, duration_ms } => {
            if !duration_ms.is_finite()
                || !(MIN_WHITEBOX_DURATION_MS..=MAX_WHITEBOX_DURATION_MS).contains(&duration_ms)
            {
                return Err(SamplerMatrixError::InvalidWhiteboxDurationMs {
                    zone_id,
                    slot_id: slot.slot_id,
                    duration_ms,
                });
            }
            let slot_salt = (u64::from(zone_id) << 32) | u64::from(slot.slot_id);
            let (l, r) =
                render_whitebox_percussion(kind, duration_ms, sample_rate, seed, slot_salt);
            let frames = l.len().min(r.len()) as u64;
            (l, r, sample_rate.get(), frames)
        }
    };

    if slot.sample_start_frame >= slot.sample_end_frame || slot.sample_end_frame > available_frames
    {
        return Err(SamplerMatrixError::InvalidSampleRange {
            zone_id,
            slot_id: slot.slot_id,
            start_frame: slot.sample_start_frame,
            end_frame: slot.sample_end_frame,
            available_frames,
        });
    }

    if let Some(lr) = slot.loop_range {
        if lr.loop_start_frame >= lr.loop_end_frame
            || lr.loop_start_frame < slot.sample_start_frame
            || lr.loop_end_frame > slot.sample_end_frame
        {
            return Err(SamplerMatrixError::InvalidLoopRange {
                zone_id,
                slot_id: slot.slot_id,
                loop_start: lr.loop_start_frame,
                loop_end: lr.loop_end_frame,
                sample_start: slot.sample_start_frame,
                sample_end: slot.sample_end_frame,
            });
        }
        let max_crossfade = (lr.loop_end_frame - lr.loop_start_frame) / 2;
        if lr.crossfade_frames > max_crossfade {
            return Err(SamplerMatrixError::InvalidLoopCrossfade {
                zone_id,
                slot_id: slot.slot_id,
                crossfade_frames: lr.crossfade_frames,
                max_crossfade_frames: max_crossfade,
            });
        }
    }

    let (final_l, final_r, scale_ratio) = if src_rate_hz != sample_rate.get() {
        let (rl, rr) = resample_stereo_sinc(&left, &right, src_rate_hz, sample_rate.get());
        let ratio = f64::from(sample_rate.get()) / f64::from(src_rate_hz);
        (Arc::from(rl), Arc::from(rr), ratio)
    } else {
        (left, right, 1.0)
    };

    let final_len = final_l.len().min(final_r.len());
    let sample_start_frame =
        scale_frame(slot.sample_start_frame, scale_ratio).min(final_len.saturating_sub(1));
    let sample_end_frame = scale_frame(slot.sample_end_frame, scale_ratio)
        .max(sample_start_frame + 1)
        .min(final_len);

    let loop_range = slot.loop_range.map(|lr| {
        let loop_start = scale_frame(lr.loop_start_frame, scale_ratio)
            .clamp(sample_start_frame, sample_end_frame.saturating_sub(1));
        let loop_end = scale_frame(lr.loop_end_frame, scale_ratio)
            .max(loop_start + 1)
            .min(sample_end_frame);
        let max_xfade = (loop_end - loop_start) / 2;
        let crossfade_frames = scale_frame(lr.crossfade_frames, scale_ratio).min(max_xfade);
        CompiledLoopRange {
            loop_start_frame: loop_start,
            loop_end_frame: loop_end,
            crossfade_frames,
        }
    });

    Ok(CompiledSamplerSlot {
        slot_id: slot.slot_id,
        left: final_l,
        right: final_r,
        sample_start_frame,
        sample_end_frame,
        loop_range,
        tune_semitones: f64::from(slot.pitch_tune.semitones) + slot.pitch_tune.cents / 100.0,
        gain_linear: db_to_linear(slot.gain_db),
        pan: slot.pan,
        amp_adsr: slot.amp_adsr,
        filter: slot.filter,
        send_gains_linear,
    })
}

fn scale_frame(frame: u64, ratio: f64) -> usize {
    if (ratio - 1.0).abs() <= 1e-12 {
        frame as usize
    } else {
        ((frame as f64) * ratio).round().max(0.0) as usize
    }
}

fn validate_adsr(
    zone_id: u32,
    slot_id: u32,
    adsr: &SamplerAdsrConfig,
) -> Result<(), SamplerMatrixError> {
    if !adsr.attack_ms.is_finite() || !(0.0..=30_000.0).contains(&adsr.attack_ms) {
        return Err(SamplerMatrixError::InvalidAdsr {
            zone_id,
            slot_id,
            field: "attack_ms",
            value: adsr.attack_ms,
        });
    }
    if !adsr.decay_ms.is_finite() || !(0.0..=30_000.0).contains(&adsr.decay_ms) {
        return Err(SamplerMatrixError::InvalidAdsr {
            zone_id,
            slot_id,
            field: "decay_ms",
            value: adsr.decay_ms,
        });
    }
    if !adsr.sustain_level.is_finite() || !(0.0..=1.0).contains(&adsr.sustain_level) {
        return Err(SamplerMatrixError::InvalidAdsr {
            zone_id,
            slot_id,
            field: "sustain_level",
            value: adsr.sustain_level,
        });
    }
    if !adsr.release_ms.is_finite() || !(0.1..=30_000.0).contains(&adsr.release_ms) {
        return Err(SamplerMatrixError::InvalidAdsr {
            zone_id,
            slot_id,
            field: "release_ms",
            value: adsr.release_ms,
        });
    }
    Ok(())
}

fn validate_filter(
    zone_id: u32,
    slot_id: u32,
    filter: &SamplerFilterConfig,
) -> Result<(), SamplerMatrixError> {
    if !filter.cutoff_hz.is_finite()
        || !(MIN_FILTER_CUTOFF_HZ..=MAX_FILTER_CUTOFF_HZ).contains(&filter.cutoff_hz)
    {
        return Err(SamplerMatrixError::InvalidFilterConfig {
            zone_id,
            slot_id,
            field: "cutoff_hz",
            value: filter.cutoff_hz,
        });
    }
    if !filter.resonance_q.is_finite()
        || !(MIN_FILTER_Q..=MAX_FILTER_Q).contains(&filter.resonance_q)
    {
        return Err(SamplerMatrixError::InvalidFilterConfig {
            zone_id,
            slot_id,
            field: "resonance_q",
            value: filter.resonance_q,
        });
    }
    if !filter.env_depth_hz.is_finite() || !(-20_000.0..=20_000.0).contains(&filter.env_depth_hz) {
        return Err(SamplerMatrixError::InvalidFilterConfig {
            zone_id,
            slot_id,
            field: "env_depth_hz",
            value: filter.env_depth_hz,
        });
    }
    validate_adsr(zone_id, slot_id, &filter.env_adsr)
}
