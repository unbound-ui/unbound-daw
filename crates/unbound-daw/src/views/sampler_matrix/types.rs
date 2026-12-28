use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MIDI_KEY_MIN: u8 = 0;
pub const MIDI_KEY_MAX: u8 = 127;
pub const VELOCITY_MIN: u8 = 1;
pub const VELOCITY_MAX: u8 = 127;
pub const DRUM_PAD_COUNT: usize = 16;
pub const MAX_ROUND_ROBIN_GROUP: u8 = 8;
pub const MAX_CHOKE_GROUP: u8 = 8;
pub const PITCH_SEMITONE_MIN: i8 = -24;
pub const PITCH_SEMITONE_MAX: i8 = 24;
pub const PITCH_CENT_MIN: i8 = -50;
pub const PITCH_CENT_MAX: i8 = 50;
pub const FILTER_MS_MIN: f32 = 1.0;
pub const FILTER_MS_MAX: f32 = 5_000.0;
pub const FILTER_CUTOFF_MIN_HZ: f32 = 40.0;
pub const FILTER_CUTOFF_MAX_HZ: f32 = 20_000.0;
pub const SAMPLER_COMPACT_WIDTH_PX: f32 = 960.0;

const fn sampler_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SAMPLER_ROOT: u64 = sampler_key("daw_sampler_matrix_root");
pub const KEY_SAMPLER_TOOLBAR: u64 = sampler_key("daw_sampler_matrix_toolbar");
pub const KEY_SAMPLER_NOTICE_ROW: u64 = sampler_key("daw_sampler_matrix_notice_row");
pub const KEY_SAMPLER_MODE_MULTI_BTN: u64 = sampler_key("daw_sampler_matrix_mode_multi_btn");
pub const KEY_SAMPLER_MODE_DRUM_BTN: u64 = sampler_key("daw_sampler_matrix_mode_drum_btn");
pub const KEY_SAMPLER_MATRIX_CANVAS: u64 = sampler_key("daw_sampler_matrix_canvas");
pub const KEY_SAMPLER_ZONE_LIST: u64 = sampler_key("daw_sampler_matrix_zone_list");
pub const KEY_SAMPLER_PAD_GRID: u64 = sampler_key("daw_sampler_matrix_pad_grid");
pub const KEY_SAMPLER_INSPECTOR: u64 = sampler_key("daw_sampler_matrix_inspector");
pub const KEY_SAMPLER_KEY_MIN_DEC_BTN: u64 = sampler_key("daw_sampler_matrix_key_min_dec_btn");
pub const KEY_SAMPLER_KEY_MIN_INC_BTN: u64 = sampler_key("daw_sampler_matrix_key_min_inc_btn");
pub const KEY_SAMPLER_KEY_MAX_DEC_BTN: u64 = sampler_key("daw_sampler_matrix_key_max_dec_btn");
pub const KEY_SAMPLER_KEY_MAX_INC_BTN: u64 = sampler_key("daw_sampler_matrix_key_max_inc_btn");
pub const KEY_SAMPLER_VEL_MIN_DEC_BTN: u64 = sampler_key("daw_sampler_matrix_vel_min_dec_btn");
pub const KEY_SAMPLER_VEL_MIN_INC_BTN: u64 = sampler_key("daw_sampler_matrix_vel_min_inc_btn");
pub const KEY_SAMPLER_VEL_MAX_DEC_BTN: u64 = sampler_key("daw_sampler_matrix_vel_max_dec_btn");
pub const KEY_SAMPLER_VEL_MAX_INC_BTN: u64 = sampler_key("daw_sampler_matrix_vel_max_inc_btn");
pub const KEY_SAMPLER_FRAME_START_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_frame_start_inc_btn");
pub const KEY_SAMPLER_FRAME_END_DEC_BTN: u64 = sampler_key("daw_sampler_matrix_frame_end_dec_btn");
pub const KEY_SAMPLER_LOOP_TOGGLE_BTN: u64 = sampler_key("daw_sampler_matrix_loop_toggle_btn");
pub const KEY_SAMPLER_PITCH_SEMI_DEC_BTN: u64 =
    sampler_key("daw_sampler_matrix_pitch_semi_dec_btn");
pub const KEY_SAMPLER_PITCH_SEMI_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_pitch_semi_inc_btn");
pub const KEY_SAMPLER_PITCH_CENT_DEC_BTN: u64 =
    sampler_key("daw_sampler_matrix_pitch_cent_dec_btn");
pub const KEY_SAMPLER_PITCH_CENT_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_pitch_cent_inc_btn");
pub const KEY_SAMPLER_ADSR_ATTACK_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_adsr_attack_inc_btn");
pub const KEY_SAMPLER_ADSR_DECAY_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_adsr_decay_inc_btn");
pub const KEY_SAMPLER_ADSR_SUSTAIN_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_adsr_sustain_inc_btn");
pub const KEY_SAMPLER_ADSR_RELEASE_INC_BTN: u64 =
    sampler_key("daw_sampler_matrix_adsr_release_inc_btn");
pub const KEY_SAMPLER_RR_CYCLE_BTN: u64 = sampler_key("daw_sampler_matrix_rr_cycle_btn");
pub const KEY_SAMPLER_CHOKE_CYCLE_BTN: u64 = sampler_key("daw_sampler_matrix_choke_cycle_btn");
pub const KEY_SAMPLER_RESET_ZONE_BTN: u64 = sampler_key("daw_sampler_matrix_reset_zone_btn");
pub const KEY_SAMPLER_UNDO_BTN: u64 = sampler_key("daw_sampler_matrix_undo_btn");
pub const KEY_SAMPLER_REDO_BTN: u64 = sampler_key("daw_sampler_matrix_redo_btn");

pub const fn sampler_pad_key(pad_index: u8) -> u64 {
    sampler_key("daw_sampler_matrix_pad_btn").wrapping_add(pad_index as u64 + 1)
}

pub const fn sampler_zone_row_key(zone_id: u32) -> u64 {
    sampler_key("daw_sampler_matrix_zone_row_btn").wrapping_add(zone_id as u64 + 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SamplerMatrixMode {
    MultiSampler,
    DrumPad16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopRange {
    pub enabled: bool,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitchTuneParams {
    pub semitones: i8,
    pub cents: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilterAdsrParams {
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain_level: f32,
    pub release_ms: f32,
    pub cutoff_hz: f32,
    pub resonance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundRobinConfig {
    pub group_id: u8,
    pub slot_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChokeGroupId(pub u8);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerZoneEntry {
    pub zone_id: u32,
    pub pad_index: Option<u8>,
    pub slice_name: String,
    pub audio_asset_ref: String,
    pub key_min: u8,
    pub key_max: u8,
    pub root_key: u8,
    pub vel_min: u8,
    pub vel_max: u8,
    pub start_frame: u64,
    pub end_frame: u64,
    pub total_frames: u64,
    pub loop_range: LoopRange,
    pub pitch_tune: PitchTuneParams,
    pub filter_adsr: FilterAdsrParams,
    pub round_robin: Option<RoundRobinConfig>,
    pub choke_group: Option<ChokeGroupId>,
    pub gain_db: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SamplerZoneValidationError {
    #[error("音高键区超出合法范围（0 至 127）")]
    KeyOutOfBounds,
    #[error("起始音高不能高于结束音高")]
    KeyRangeInverted,
    #[error("力度分层超出合法范围（1 至 127）")]
    VelocityOutOfBounds,
    #[error("最小力度不能大于最大力度")]
    VelocityRangeInverted,
    #[error("采样起止帧区间无效")]
    FrameRangeInvalid,
    #[error("循环区间必须位于采样起止帧内且起点小于终点")]
    LoopRangeInvalid,
    #[error("音高微调超出合法范围")]
    PitchOutOfBounds,
    #[error("滤波包络参数必须为有限正数且持续电平在 0% 至 100% 之间")]
    FilterAdsrInvalid,
    #[error("轮循组编号必须在 1 至 8 之间")]
    RoundRobinGroupOutOfBounds,
    #[error("互斥静音组编号必须在 1 至 8 之间")]
    ChokeGroupOutOfBounds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneOverlapInfo {
    pub zone_a_id: u32,
    pub zone_b_id: u32,
    pub zone_a_name: String,
    pub zone_b_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SamplerMatrixAction {
    SwitchMode(SamplerMatrixMode),
    SelectZone(u32),
    SelectPad(u8),
    TriggerPad(u8),
    StepKeyMin(i8),
    StepKeyMax(i8),
    StepVelMin(i8),
    StepVelMax(i8),
    SetKeyRange {
        zone_id: u32,
        key_min: u8,
        key_max: u8,
    },
    SetVelocityRange {
        zone_id: u32,
        vel_min: u8,
        vel_max: u8,
    },
    StepStartFrame(i64),
    StepEndFrame(i64),
    ToggleLoop,
    StepLoopStart(i64),
    StepLoopEnd(i64),
    StepPitchSemitones(i8),
    StepPitchCents(i8),
    StepFilterAttackMs(f32),
    StepFilterDecayMs(f32),
    StepFilterSustain(f32),
    StepFilterReleaseMs(f32),
    SetRoundRobinGroup {
        zone_id: u32,
        group_id: Option<u8>,
    },
    SetChokeGroup {
        zone_id: u32,
        choke_group: Option<ChokeGroupId>,
    },
    CycleRoundRobinGroup,
    CycleChokeGroup,
    ResetSelectedZone,
    Undo,
    Redo,
}

impl SamplerZoneEntry {
    pub fn validate(&self) -> Result<(), SamplerZoneValidationError> {
        if self.key_min > MIDI_KEY_MAX
            || self.key_max > MIDI_KEY_MAX
            || self.root_key > MIDI_KEY_MAX
        {
            return Err(SamplerZoneValidationError::KeyOutOfBounds);
        }
        if self.key_min > self.key_max {
            return Err(SamplerZoneValidationError::KeyRangeInverted);
        }
        if self.vel_min < VELOCITY_MIN
            || self.vel_max < VELOCITY_MIN
            || self.vel_min > VELOCITY_MAX
            || self.vel_max > VELOCITY_MAX
        {
            return Err(SamplerZoneValidationError::VelocityOutOfBounds);
        }
        if self.vel_min > self.vel_max {
            return Err(SamplerZoneValidationError::VelocityRangeInverted);
        }
        if self.total_frames == 0
            || self.end_frame <= self.start_frame
            || self.end_frame > self.total_frames
        {
            return Err(SamplerZoneValidationError::FrameRangeInvalid);
        }
        if self.loop_range.enabled
            && (self.loop_range.end_frame <= self.loop_range.start_frame
                || self.loop_range.start_frame < self.start_frame
                || self.loop_range.end_frame > self.end_frame)
        {
            return Err(SamplerZoneValidationError::LoopRangeInvalid);
        }
        if !(PITCH_SEMITONE_MIN..=PITCH_SEMITONE_MAX).contains(&self.pitch_tune.semitones)
            || !(PITCH_CENT_MIN..=PITCH_CENT_MAX).contains(&self.pitch_tune.cents)
        {
            return Err(SamplerZoneValidationError::PitchOutOfBounds);
        }
        let adsr = self.filter_adsr;
        let finite_ok = adsr.attack_ms.is_finite()
            && adsr.decay_ms.is_finite()
            && adsr.sustain_level.is_finite()
            && adsr.release_ms.is_finite()
            && adsr.cutoff_hz.is_finite()
            && adsr.resonance.is_finite()
            && self.gain_db.is_finite();
        let range_ok = (FILTER_MS_MIN..=FILTER_MS_MAX).contains(&adsr.attack_ms)
            && (FILTER_MS_MIN..=FILTER_MS_MAX).contains(&adsr.decay_ms)
            && (0.0..=1.0).contains(&adsr.sustain_level)
            && (FILTER_MS_MIN..=FILTER_MS_MAX).contains(&adsr.release_ms)
            && (FILTER_CUTOFF_MIN_HZ..=FILTER_CUTOFF_MAX_HZ).contains(&adsr.cutoff_hz)
            && (0.0..=1.0).contains(&adsr.resonance);
        if !finite_ok || !range_ok {
            return Err(SamplerZoneValidationError::FilterAdsrInvalid);
        }
        if let Some(rr) = self.round_robin
            && (rr.group_id == 0 || rr.group_id > MAX_ROUND_ROBIN_GROUP)
        {
            return Err(SamplerZoneValidationError::RoundRobinGroupOutOfBounds);
        }
        if let Some(choke) = self.choke_group
            && (choke.0 == 0 || choke.0 > MAX_CHOKE_GROUP)
        {
            return Err(SamplerZoneValidationError::ChokeGroupOutOfBounds);
        }
        Ok(())
    }

    pub fn overlaps_with(&self, other: &Self) -> bool {
        if self.zone_id == other.zone_id {
            return false;
        }
        let same_rr_group = matches!(
            (self.round_robin, other.round_robin),
            (Some(a), Some(b)) if a.group_id == b.group_id
        );
        if same_rr_group {
            return false;
        }
        let key_overlap = self.key_min <= other.key_max && other.key_min <= self.key_max;
        let vel_overlap = self.vel_min <= other.vel_max && other.vel_min <= self.vel_max;
        key_overlap && vel_overlap
    }
}
