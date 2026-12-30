use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const DMX_CUE_SCHEMA_VERSION: u32 = 1;
pub const DMX_UNIVERSE_CHANNELS: usize = 512;

const MS_PER_BEAT_AT_120_BPM: u128 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FadeCurveKind {
    Linear,
    SCurve,
    Exponential,
    Logarithmic,
    Snap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueTriggerSource {
    Manual,
    TimelineBeat,
    ExternalTimecode,
    AudioTransient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxSlotTarget {
    pub universe_id: u16,
    pub channel: u16,
    pub value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxSceneSnapshot {
    pub scene_id: u32,
    pub label: String,
    pub slots: Vec<DmxSlotTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxCueEntry {
    pub cue_id: u32,
    pub number_milli: u32,
    pub name: String,
    pub start_tick: u64,
    pub fade_in_ms: u32,
    pub hold_ms: u32,
    pub fade_out_ms: u32,
    pub fade_curve: FadeCurveKind,
    pub trigger: CueTriggerSource,
    pub scene_id: u32,
    pub pre_wait_ms: u32,
    pub follow_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxCueTimeline {
    pub schema_version: u32,
    pub title: String,
    pub ppqn: u32,
    pub scenes: BTreeMap<u32, DmxSceneSnapshot>,
    pub cues: Vec<DmxCueEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DmxCueTimelineError {
    #[error("重复的 Cue ID: {0}")]
    DuplicateCueId(u32),
    #[error("引用的场景不存在: {0}")]
    MissingScene(u32),
    #[error("DMX 通道越界: universe={universe_id}, channel={channel}（有效范围 1..=512）")]
    InvalidChannel { universe_id: u16, channel: u16 },
    #[error("无效的 JSON 数据: {0}")]
    InvalidJson(String),
    #[error("不支持的 Schema 版本: {0}")]
    UnsupportedSchemaVersion(u32),
}

impl DmxCueTimeline {
    pub fn validate(&self) -> Result<(), DmxCueTimelineError> {
        if self.schema_version != DMX_CUE_SCHEMA_VERSION {
            return Err(DmxCueTimelineError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }

        for scene in self.scenes.values() {
            for slot in &scene.slots {
                if slot.channel == 0 || usize::from(slot.channel) > DMX_UNIVERSE_CHANNELS {
                    return Err(DmxCueTimelineError::InvalidChannel {
                        universe_id: slot.universe_id,
                        channel: slot.channel,
                    });
                }
            }
        }

        let mut seen_cue_ids = BTreeSet::new();
        for cue in &self.cues {
            if !seen_cue_ids.insert(cue.cue_id) {
                return Err(DmxCueTimelineError::DuplicateCueId(cue.cue_id));
            }
            if !self.scenes.contains_key(&cue.scene_id) {
                return Err(DmxCueTimelineError::MissingScene(cue.scene_id));
            }
        }

        Ok(())
    }

    pub fn active_cues_at_tick(&self, tick: u64) -> Vec<&DmxCueEntry> {
        let mut active: Vec<&DmxCueEntry> = self
            .cues
            .iter()
            .filter(|cue| is_cue_active_at_tick(cue, self.ppqn, tick))
            .collect();
        active.sort_by_key(|cue| (cue.start_tick, cue.number_milli, cue.cue_id));
        active
    }
}

fn is_cue_active_at_tick(cue: &DmxCueEntry, ppqn: u32, tick: u64) -> bool {
    let total_ms = u64::from(cue.pre_wait_ms)
        .saturating_add(u64::from(cue.fade_in_ms))
        .saturating_add(u64::from(cue.hold_ms))
        .saturating_add(u64::from(cue.fade_out_ms));

    let duration_ticks = if ppqn == 0 || total_ms == 0 {
        0
    } else {
        let raw = (u128::from(total_ms) * u128::from(ppqn)) / MS_PER_BEAT_AT_120_BPM;
        raw.min(u128::from(u64::MAX)) as u64
    };

    if duration_ticks == 0 {
        tick == cue.start_tick
    } else {
        let end_tick = cue.start_tick.saturating_add(duration_ticks);
        tick >= cue.start_tick && tick < end_tick
    }
}
