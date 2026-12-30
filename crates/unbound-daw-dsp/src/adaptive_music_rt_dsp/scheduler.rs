use crate::adaptive_music_rt_dsp::config::{ADAPTIVE_MAX_PENDING_COMMANDS, ADAPTIVE_NO_SEGMENT_ID};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtAdaptiveCommandKind {
    ScheduleTransition,
    SetRtpcValue,
    TriggerStinger,
    SetLayerMute,
    SetLayerSolo,
    StopAll,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtAdaptiveCommand {
    pub kind: RtAdaptiveCommandKind,
    pub target_id: u32,
    pub secondary_id: u32,
    pub execute_at_sample: u64,
    pub fade_samples: u32,
    pub value_f32: f32,
    pub flag_bool: bool,
}

impl RtAdaptiveCommand {
    pub const fn schedule_transition(
        dest_segment_id: u32,
        execute_at_sample: u64,
        fade_samples: u32,
    ) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::ScheduleTransition,
            target_id: dest_segment_id,
            secondary_id: ADAPTIVE_NO_SEGMENT_ID,
            execute_at_sample,
            fade_samples,
            value_f32: 0.0,
            flag_bool: false,
        }
    }

    pub const fn schedule_bridge_transition(
        bridge_segment_id: u32,
        dest_segment_id: u32,
        execute_at_sample: u64,
        fade_samples: u32,
    ) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::ScheduleTransition,
            target_id: dest_segment_id,
            secondary_id: bridge_segment_id,
            execute_at_sample,
            fade_samples,
            value_f32: 0.0,
            flag_bool: true,
        }
    }

    pub const fn set_rtpc(rtpc_slot: u32, value_norm: f32, execute_at_sample: u64) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::SetRtpcValue,
            target_id: rtpc_slot,
            secondary_id: 0,
            execute_at_sample,
            fade_samples: 0,
            value_f32: value_norm,
            flag_bool: false,
        }
    }

    pub const fn trigger_stinger(stinger_slot: u32, gain: f32, execute_at_sample: u64) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::TriggerStinger,
            target_id: stinger_slot,
            secondary_id: 0,
            execute_at_sample,
            fade_samples: 0,
            value_f32: gain,
            flag_bool: false,
        }
    }

    pub const fn set_layer_mute(layer_index: u32, muted: bool, execute_at_sample: u64) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::SetLayerMute,
            target_id: layer_index,
            secondary_id: 0,
            execute_at_sample,
            fade_samples: 0,
            value_f32: 0.0,
            flag_bool: muted,
        }
    }

    pub const fn set_layer_solo(layer_index: u32, soloed: bool, execute_at_sample: u64) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::SetLayerSolo,
            target_id: layer_index,
            secondary_id: 0,
            execute_at_sample,
            fade_samples: 0,
            value_f32: 0.0,
            flag_bool: soloed,
        }
    }

    pub const fn stop_all(execute_at_sample: u64) -> Self {
        Self {
            kind: RtAdaptiveCommandKind::StopAll,
            target_id: 0,
            secondary_id: 0,
            execute_at_sample,
            fade_samples: 0,
            value_f32: 0.0,
            flag_bool: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingCommandEntry {
    occupied: bool,
    seq: u64,
    cmd: RtAdaptiveCommand,
}

impl PendingCommandEntry {
    const EMPTY: Self = Self {
        occupied: false,
        seq: 0,
        cmd: RtAdaptiveCommand::stop_all(u64::MAX),
    };
}

#[derive(Debug, Clone)]
pub struct RtCommandScheduler {
    entries: [PendingCommandEntry; ADAPTIVE_MAX_PENDING_COMMANDS],
    len: usize,
    next_seq: u64,
    earliest_sample: u64,
}

impl RtCommandScheduler {
    pub const fn new() -> Self {
        Self {
            entries: [PendingCommandEntry::EMPTY; ADAPTIVE_MAX_PENDING_COMMANDS],
            len: 0,
            next_seq: 1,
            earliest_sample: u64::MAX,
        }
    }

    pub fn clear(&mut self) {
        self.entries = [PendingCommandEntry::EMPTY; ADAPTIVE_MAX_PENDING_COMMANDS];
        self.len = 0;
        self.next_seq = 1;
        self.earliest_sample = u64::MAX;
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn push(&mut self, cmd: RtAdaptiveCommand) -> bool {
        if self.len >= ADAPTIVE_MAX_PENDING_COMMANDS {
            return false;
        }
        for entry in &mut self.entries {
            if !entry.occupied {
                let seq = self.next_seq;
                self.next_seq = self.next_seq.saturating_add(1);
                entry.occupied = true;
                entry.seq = seq;
                entry.cmd = cmd;
                self.len += 1;
                if cmd.execute_at_sample < self.earliest_sample {
                    self.earliest_sample = cmd.execute_at_sample;
                }
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn pop_due(&mut self, current_sample: u64) -> Option<RtAdaptiveCommand> {
        if self.len == 0 || current_sample < self.earliest_sample {
            return None;
        }
        let mut best_idx: Option<usize> = None;
        let mut best_sample = u64::MAX;
        let mut best_seq = u64::MAX;
        let mut next_earliest = u64::MAX;

        for (idx, entry) in self.entries.iter().enumerate() {
            if !entry.occupied {
                continue;
            }
            let sample = entry.cmd.execute_at_sample;
            if sample <= current_sample
                && (sample < best_sample || (sample == best_sample && entry.seq < best_seq))
            {
                best_sample = sample;
                best_seq = entry.seq;
                best_idx = Some(idx);
            }
        }

        let idx = best_idx?;
        let cmd = self.entries[idx].cmd;
        self.entries[idx].occupied = false;
        self.len -= 1;

        if self.len == 0 {
            self.earliest_sample = u64::MAX;
        } else {
            for entry in &self.entries {
                if entry.occupied && entry.cmd.execute_at_sample < next_earliest {
                    next_earliest = entry.cmd.execute_at_sample;
                }
            }
            self.earliest_sample = next_earliest;
        }

        Some(cmd)
    }
}

impl Default for RtCommandScheduler {
    fn default() -> Self {
        Self::new()
    }
}
