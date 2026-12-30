use std::collections::BTreeMap;

use super::error::InstrumentBuilderError;
use super::types::{
    InstrumentBuilderDocument, KeyswitchGroupId, RoundRobinPolicy, ZoneId, ZoneOverlap,
    ZoneTriggerKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FillBucketKey {
    low_vel: u8,
    high_vel: u8,
    round_robin_group: u8,
    round_robin_index: u8,
    trigger_kind: ZoneTriggerKind,
}

impl InstrumentBuilderDocument {
    pub fn set_zone_bounds(
        &mut self,
        zone_id: ZoneId,
        low_key: u8,
        high_key: u8,
        low_vel: u8,
        high_vel: u8,
    ) -> Result<(), InstrumentBuilderError> {
        if low_key > 127 || high_key > 127 || low_key > high_key {
            return Err(InstrumentBuilderError::InvalidKeyRange {
                low: low_key,
                high: high_key,
            });
        }
        if low_vel > 127 || high_vel > 127 || low_vel > high_vel {
            return Err(InstrumentBuilderError::InvalidVelocityRange {
                low: low_vel,
                high: high_vel,
            });
        }
        let zone = self
            .zones
            .get_mut(&zone_id)
            .ok_or(InstrumentBuilderError::ZoneNotFound(zone_id.0))?;
        zone.low_key = low_key;
        zone.high_key = high_key;
        zone.low_vel = low_vel;
        zone.high_vel = high_vel;
        Ok(())
    }

    pub fn auto_fill_key_ranges(&mut self, keyswitch_group: Option<KeyswitchGroupId>) -> usize {
        let mut buckets: BTreeMap<FillBucketKey, Vec<(u8, ZoneId)>> = BTreeMap::new();
        for (&zone_id, zone) in &self.zones {
            if zone.keyswitch_group != keyswitch_group {
                continue;
            }
            let key = FillBucketKey {
                low_vel: zone.low_vel,
                high_vel: zone.high_vel,
                round_robin_group: zone.round_robin_group,
                round_robin_index: zone.round_robin_index,
                trigger_kind: zone.trigger_kind,
            };
            buckets
                .entry(key)
                .or_default()
                .push((zone.root_key, zone_id));
        }

        let mut updated = 0usize;
        for entries in buckets.values_mut() {
            entries.sort();
            let count = entries.len();
            if count == 0 {
                continue;
            }
            let mut next_low: u8 = 0;
            for idx in 0..count {
                let (root, zone_id) = entries[idx];
                let high = if idx + 1 == count {
                    127
                } else {
                    let (next_root, _) = entries[idx + 1];
                    if next_root == root {
                        next_low.max(root)
                    } else {
                        let midpoint = (u16::from(root) + u16::from(next_root)) / 2;
                        midpoint.min(127) as u8
                    }
                };
                let clamped_low = next_low.min(high);
                if let Some(zone) = self.zones.get_mut(&zone_id)
                    && (zone.low_key != clamped_low || zone.high_key != high)
                {
                    zone.low_key = clamped_low;
                    zone.high_key = high;
                    updated += 1;
                }
                next_low = high.saturating_add(1).min(127);
            }
        }
        updated
    }

    pub fn batch_adjust_tuning(&mut self, zone_ids: &[ZoneId], delta_cents: i16) -> usize {
        let mut adjusted = 0usize;
        for zone_id in zone_ids {
            if let Some(zone) = self.zones.get_mut(zone_id) {
                zone.tune_cents = zone
                    .tune_cents
                    .saturating_add(delta_cents)
                    .clamp(-1200, 1200);
                adjusted += 1;
            }
        }
        adjusted
    }

    pub fn sorted_zone_ids(&self) -> Vec<ZoneId> {
        let mut ids: Vec<ZoneId> = self.zones.keys().copied().collect();
        ids.sort_by_key(|id| {
            let zone = &self.zones[id];
            (
                zone.keyswitch_group.map(|g| g.0).unwrap_or(0),
                zone.trigger_kind,
                zone.low_key,
                zone.high_key,
                zone.low_vel,
                zone.high_vel,
                zone.round_robin_group,
                zone.round_robin_index,
                id.0,
            )
        });
        ids
    }

    pub fn detect_overlaps(&self) -> Vec<ZoneOverlap> {
        let ordered = self.sorted_zone_ids();
        let mut overlaps = Vec::new();
        for i in 0..ordered.len() {
            let Some(a) = self.zones.get(&ordered[i]) else {
                continue;
            };
            for other_id in ordered.iter().skip(i + 1) {
                let Some(b) = self.zones.get(other_id) else {
                    continue;
                };
                if a.keyswitch_group != b.keyswitch_group {
                    continue;
                }
                if a.trigger_kind != b.trigger_kind {
                    continue;
                }
                if a.round_robin_group == b.round_robin_group
                    && a.round_robin_index != b.round_robin_index
                {
                    continue;
                }
                let low_key = a.low_key.max(b.low_key);
                let high_key = a.high_key.min(b.high_key);
                let low_vel = a.low_vel.max(b.low_vel);
                let high_vel = a.high_vel.min(b.high_vel);
                if low_key <= high_key && low_vel <= high_vel {
                    overlaps.push(ZoneOverlap {
                        first_zone: a.id,
                        second_zone: b.id,
                        low_key,
                        high_key,
                        low_vel,
                        high_vel,
                    });
                }
            }
        }
        overlaps
    }

    pub fn match_zones(
        &self,
        midi_key: u8,
        velocity: u8,
        trigger: ZoneTriggerKind,
        active_ks: Option<KeyswitchGroupId>,
        rr_counter: u64,
    ) -> Vec<ZoneId> {
        let mut candidates = Vec::new();
        for (&zone_id, zone) in &self.zones {
            if zone.trigger_kind != trigger {
                continue;
            }
            if zone.keyswitch_group.is_some() && zone.keyswitch_group != active_ks {
                continue;
            }
            if midi_key < zone.low_key || midi_key > zone.high_key {
                continue;
            }
            if velocity < zone.low_vel || velocity > zone.high_vel {
                continue;
            }
            if self.round_robin_policy != RoundRobinPolicy::Off && zone.round_robin_total > 1 {
                let target_rr = select_rr_slot(
                    self.round_robin_policy,
                    zone.round_robin_total,
                    rr_counter,
                    zone.round_robin_group,
                );
                if zone.round_robin_index != target_rr {
                    continue;
                }
            }
            candidates.push(zone_id);
        }
        candidates
    }
}

fn select_rr_slot(policy: RoundRobinPolicy, total: u8, counter: u64, group: u8) -> u8 {
    let total_u64 = u64::from(total);
    if total_u64 <= 1 {
        return 1;
    }
    match policy {
        RoundRobinPolicy::Off => 1,
        RoundRobinPolicy::Cycle => ((counter % total_u64) + 1) as u8,
        RoundRobinPolicy::PingPong => {
            let period = (total_u64 - 1) * 2;
            let pos = counter % period;
            let zero_based = if pos < total_u64 { pos } else { period - pos };
            (zero_based + 1) as u8
        }
        RoundRobinPolicy::DeterministicRandom => {
            let mut state = counter
                .wrapping_add(u64::from(group).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                .wrapping_mul(0xBF58_476D_1CE4_E5B9);
            state ^= state >> 30;
            state = state.wrapping_mul(0x94D0_49BB_1331_11EB);
            state ^= state >> 31;
            ((state % total_u64) + 1) as u8
        }
    }
}
