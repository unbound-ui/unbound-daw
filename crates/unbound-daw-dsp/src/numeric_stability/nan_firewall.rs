use std::collections::BTreeMap;

use super::denormal_guard::{sanitize_and_clamp_f64, sanitize_and_flush_f64};

pub const MAX_BUS_FIREWALL_SLOTS: usize = 64;
pub const DEFAULT_BUS_CEILING: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FirewallMode {
    SanitizeOnly,
    SanitizeAndClamp { ceiling: f64 },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FirewallStats {
    pub nan_samples: u64,
    pub pos_inf_samples: u64,
    pub neg_inf_samples: u64,
    pub clamped_samples: u64,
    pub triggered_resets: u64,
    pub affected_blocks: u64,
    pub last_anomaly_frame: Option<u64>,
}

impl FirewallStats {
    pub const fn total_non_finite(&self) -> u64 {
        self.nan_samples + self.pos_inf_samples + self.neg_inf_samples
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlockFirewallOutcome {
    pub had_anomaly: bool,
    pub nan_count: usize,
    pub pos_inf_count: usize,
    pub neg_inf_count: usize,
    pub clamped_count: usize,
    pub state_reset_triggered: bool,
}

impl BlockFirewallOutcome {
    pub const fn total_non_finite(&self) -> usize {
        self.nan_count + self.pos_inf_count + self.neg_inf_count
    }
}

pub trait FirewallResettable {
    fn reset_dsp_state(&mut self);
    fn process_stereo_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64);
}

#[derive(Debug, Clone, Copy)]
pub struct NodeFirewall {
    node_id: u64,
    mode: FirewallMode,
    auto_reset_on_anomaly: bool,
    stats: FirewallStats,
}

impl NodeFirewall {
    pub const fn new(node_id: u64, mode: FirewallMode, auto_reset_on_anomaly: bool) -> Self {
        Self {
            node_id,
            mode,
            auto_reset_on_anomaly,
            stats: FirewallStats {
                nan_samples: 0,
                pos_inf_samples: 0,
                neg_inf_samples: 0,
                clamped_samples: 0,
                triggered_resets: 0,
                affected_blocks: 0,
                last_anomaly_frame: None,
            },
        }
    }

    pub const fn node_id(&self) -> u64 {
        self.node_id
    }

    pub const fn mode(&self) -> FirewallMode {
        self.mode
    }

    pub const fn stats(&self) -> FirewallStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = FirewallStats::default();
    }

    #[inline]
    fn sanitize_single_sample(
        &mut self,
        sample: f64,
        frame_index: u64,
        outcome: &mut BlockFirewallOutcome,
    ) -> f64 {
        if sample.is_nan() {
            outcome.nan_count += 1;
            outcome.had_anomaly = true;
            self.stats.nan_samples += 1;
            self.stats.last_anomaly_frame = Some(frame_index);
            return 0.0;
        }
        if sample.is_infinite() {
            if sample.is_sign_positive() {
                outcome.pos_inf_count += 1;
                self.stats.pos_inf_samples += 1;
            } else {
                outcome.neg_inf_count += 1;
                self.stats.neg_inf_samples += 1;
            }
            outcome.had_anomaly = true;
            self.stats.last_anomaly_frame = Some(frame_index);
            return 0.0;
        }

        match self.mode {
            FirewallMode::SanitizeOnly => sanitize_and_flush_f64(sample),
            FirewallMode::SanitizeAndClamp { ceiling } => {
                let safe_ceiling = if ceiling.is_finite() && ceiling > 0.0 {
                    ceiling
                } else {
                    DEFAULT_BUS_CEILING
                };
                if sample.abs() > safe_ceiling {
                    outcome.clamped_count += 1;
                    self.stats.clamped_samples += 1;
                }
                sanitize_and_clamp_f64(sample, safe_ceiling)
            }
        }
    }

    pub fn guard_mono_in_place(&mut self, abs_frame: u64, buf: &mut [f64]) -> BlockFirewallOutcome {
        let mut outcome = BlockFirewallOutcome::default();
        for (i, sample) in buf.iter_mut().enumerate() {
            let frame = abs_frame.saturating_add(i as u64);
            *sample = self.sanitize_single_sample(*sample, frame, &mut outcome);
        }
        if outcome.had_anomaly {
            self.stats.affected_blocks += 1;
        }
        outcome
    }

    pub fn guard_stereo_in_place(
        &mut self,
        abs_frame: u64,
        left: &mut [f64],
        right: &mut [f64],
    ) -> BlockFirewallOutcome {
        let len = left.len().min(right.len());
        let mut outcome = BlockFirewallOutcome::default();
        for i in 0..len {
            let frame = abs_frame.saturating_add(i as u64);
            left[i] = self.sanitize_single_sample(left[i], frame, &mut outcome);
            right[i] = self.sanitize_single_sample(right[i], frame, &mut outcome);
        }
        if outcome.had_anomaly {
            self.stats.affected_blocks += 1;
        }
        outcome
    }

    pub fn process_and_guard_stereo<P: FirewallResettable>(
        &mut self,
        processor: &mut P,
        abs_frame: u64,
        left: &mut [f64],
        right: &mut [f64],
    ) -> BlockFirewallOutcome {
        let len = left.len().min(right.len());
        let mut outcome = BlockFirewallOutcome::default();
        for i in 0..len {
            let frame = abs_frame.saturating_add(i as u64);
            let before_anomalies = outcome.total_non_finite();

            let safe_in_l = self.sanitize_single_sample(left[i], frame, &mut outcome);
            let safe_in_r = self.sanitize_single_sample(right[i], frame, &mut outcome);

            let (raw_out_l, raw_out_r) = processor.process_stereo_sample(safe_in_l, safe_in_r);

            let clean_out_l = self.sanitize_single_sample(raw_out_l, frame, &mut outcome);
            let clean_out_r = self.sanitize_single_sample(raw_out_r, frame, &mut outcome);

            if outcome.total_non_finite() > before_anomalies {
                if self.auto_reset_on_anomaly {
                    processor.reset_dsp_state();
                    outcome.state_reset_triggered = true;
                    self.stats.triggered_resets += 1;
                }
                left[i] = 0.0;
                right[i] = 0.0;
            } else {
                left[i] = clean_out_l;
                right[i] = clean_out_r;
            }
        }
        if outcome.had_anomaly {
            self.stats.affected_blocks += 1;
        }
        outcome
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BusSlotEntry {
    occupied: bool,
    node_id: u64,
    stats: FirewallStats,
}

#[derive(Debug, Clone)]
pub struct BusFirewall {
    master_guard: NodeFirewall,
    slots: [BusSlotEntry; MAX_BUS_FIREWALL_SLOTS],
}

impl BusFirewall {
    pub const fn new(bus_id: u64, ceiling: f64) -> Self {
        Self {
            master_guard: NodeFirewall::new(
                bus_id,
                FirewallMode::SanitizeAndClamp { ceiling },
                false,
            ),
            slots: [BusSlotEntry {
                occupied: false,
                node_id: 0,
                stats: FirewallStats {
                    nan_samples: 0,
                    pos_inf_samples: 0,
                    neg_inf_samples: 0,
                    clamped_samples: 0,
                    triggered_resets: 0,
                    affected_blocks: 0,
                    last_anomaly_frame: None,
                },
            }; MAX_BUS_FIREWALL_SLOTS],
        }
    }

    pub const fn master_stats(&self) -> FirewallStats {
        self.master_guard.stats()
    }

    pub fn guard_bus_output_in_place(
        &mut self,
        abs_frame: u64,
        left: &mut [f64],
        right: &mut [f64],
    ) -> BlockFirewallOutcome {
        self.master_guard
            .guard_stereo_in_place(abs_frame, left, right)
    }

    pub fn record_node_outcome(
        &mut self,
        node_id: u64,
        abs_frame: u64,
        outcome: BlockFirewallOutcome,
    ) {
        if !outcome.had_anomaly && outcome.clamped_count == 0 {
            return;
        }
        let mut target_idx: Option<usize> = None;
        for (idx, slot) in self.slots.iter().enumerate() {
            if slot.occupied && slot.node_id == node_id {
                target_idx = Some(idx);
                break;
            }
            if !slot.occupied && target_idx.is_none() {
                target_idx = Some(idx);
            }
        }
        if let Some(idx) = target_idx {
            let slot = &mut self.slots[idx];
            slot.occupied = true;
            slot.node_id = node_id;
            slot.stats.nan_samples += outcome.nan_count as u64;
            slot.stats.pos_inf_samples += outcome.pos_inf_count as u64;
            slot.stats.neg_inf_samples += outcome.neg_inf_count as u64;
            slot.stats.clamped_samples += outcome.clamped_count as u64;
            if outcome.state_reset_triggered {
                slot.stats.triggered_resets += 1;
            }
            if outcome.had_anomaly {
                slot.stats.affected_blocks += 1;
                slot.stats.last_anomaly_frame = Some(abs_frame);
            }
        }
    }

    pub fn snapshot_node_stats(&self) -> BTreeMap<u64, FirewallStats> {
        let mut map = BTreeMap::new();
        for slot in &self.slots {
            if slot.occupied {
                map.insert(slot.node_id, slot.stats);
            }
        }
        map
    }
}
