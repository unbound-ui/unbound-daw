use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const ARTNET_SACN_SCHEMA_VERSION: u32 = 1;
const DMX_MAX_CHANNEL: u32 = 512;
const SACN_MAX_PRIORITY: u8 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LightingTransportProtocol {
    ArtNet4,
    SacnE131,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergePolicy {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniverseRoute {
    pub universe_id: u16,
    pub protocol: LightingTransportProtocol,
    pub net: u8,
    pub subnet: u8,
    pub priority: u8,
    pub merge_policy: MergePolicy,
    pub multicast: bool,
    pub target_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixturePatchEntry {
    pub fixture_id: u32,
    pub name: String,
    pub model_key: String,
    pub universe_id: u16,
    pub start_channel: u16,
    pub channel_count: u16,
    pub invert_pan: bool,
    pub invert_tilt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchConflict {
    pub universe_id: u16,
    pub channel_start: u16,
    pub channel_end: u16,
    pub fixture_a: u32,
    pub fixture_b: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingPatchTable {
    pub schema_version: u32,
    pub universes: BTreeMap<u16, UniverseRoute>,
    pub fixtures: Vec<FixturePatchEntry>,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum LightingPatchError {
    #[error("重复的灯具编号: {0}")]
    DuplicateFixtureId(u32),
    #[error("未找到目标 Universe: {0}")]
    UniverseNotFound(u16),
    #[error("灯具 {fixture_id} 通道区间越界，结束通道: {end_channel}（合法范围 1..=512）")]
    ChannelRangeOverflow { fixture_id: u32, end_channel: u32 },
    #[error("Universe {universe_id} 的 sACN 优先级非法: {priority}（合法范围 0..=200）")]
    InvalidPriority { universe_id: u16, priority: u8 },
    #[error("灯光配接表 JSON 无效: {0}")]
    InvalidJson(String),
    #[error("不支持的灯光配接表模式版本: {0}")]
    UnsupportedSchemaVersion(u32),
}

impl LightingPatchTable {
    pub fn validate(&self) -> Result<(), LightingPatchError> {
        if self.schema_version != ARTNET_SACN_SCHEMA_VERSION {
            return Err(LightingPatchError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        for route in self.universes.values() {
            if route.protocol == LightingTransportProtocol::SacnE131
                && route.priority > SACN_MAX_PRIORITY
            {
                return Err(LightingPatchError::InvalidPriority {
                    universe_id: route.universe_id,
                    priority: route.priority,
                });
            }
        }
        let mut seen_ids = BTreeSet::new();
        for fixture in &self.fixtures {
            if !seen_ids.insert(fixture.fixture_id) {
                return Err(LightingPatchError::DuplicateFixtureId(fixture.fixture_id));
            }
            if !self.universes.contains_key(&fixture.universe_id) {
                return Err(LightingPatchError::UniverseNotFound(fixture.universe_id));
            }
            if fixture.start_channel == 0 {
                return Err(LightingPatchError::ChannelRangeOverflow {
                    fixture_id: fixture.fixture_id,
                    end_channel: 0,
                });
            }
            if fixture.channel_count == 0 {
                return Err(LightingPatchError::ChannelRangeOverflow {
                    fixture_id: fixture.fixture_id,
                    end_channel: u32::from(fixture.start_channel),
                });
            }
            let end_channel = u32::from(fixture.start_channel) + u32::from(fixture.channel_count) - 1;
            if u32::from(fixture.start_channel) > DMX_MAX_CHANNEL || end_channel > DMX_MAX_CHANNEL {
                return Err(LightingPatchError::ChannelRangeOverflow {
                    fixture_id: fixture.fixture_id,
                    end_channel,
                });
            }
        }
        Ok(())
    }

    pub fn detect_conflicts(&self) -> Vec<PatchConflict> {
        let mut by_universe: BTreeMap<u16, Vec<&FixturePatchEntry>> = BTreeMap::new();
        for fixture in &self.fixtures {
            by_universe
                .entry(fixture.universe_id)
                .or_default()
                .push(fixture);
        }
        let mut conflicts = Vec::new();
        for (universe_id, mut entries) in by_universe {
            entries.sort_by_key(|entry| (entry.start_channel, entry.fixture_id));
            for i in 0..entries.len() {
                let first = entries[i];
                if first.start_channel == 0 || first.channel_count == 0 {
                    continue;
                }
                let first_start = u32::from(first.start_channel);
                let first_end = first_start + u32::from(first.channel_count) - 1;
                for second in &entries[(i + 1)..] {
                    if second.start_channel == 0 || second.channel_count == 0 {
                        continue;
                    }
                    let second_start = u32::from(second.start_channel);
                    if second_start > first_end {
                        break;
                    }
                    let second_end = second_start + u32::from(second.channel_count) - 1;
                    let overlap_start = first_start.max(second_start);
                    let overlap_end = first_end.min(second_end);
                    if overlap_start <= overlap_end {
                        let start_u16 = overlap_start.min(u32::from(u16::MAX)) as u16;
                        let end_u16 = overlap_end.min(u32::from(u16::MAX)) as u16;
                        conflicts.push(PatchConflict {
                            universe_id,
                            channel_start: start_u16,
                            channel_end: end_u16,
                            fixture_a: first.fixture_id,
                            fixture_b: second.fixture_id,
                        });
                    }
                }
            }
        }
        conflicts
    }

    pub fn merge_slot(&self, policy: MergePolicy, existing: u8, incoming: u8) -> u8 {
        match policy {
            MergePolicy::Htp => existing.max(incoming),
            MergePolicy::Ltp => incoming,
        }
    }
}
