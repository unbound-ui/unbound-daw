#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LowLatencyMode {
    NormalPdc,
    LiveBypassHighLatency { threshold_samples: u32 },
    EmergencyDirect,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InsertLatencySummary {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_insert_count: u16,
}

#[inline]
pub const fn evaluate_insert_bypass(mode: LowLatencyMode, insert_latency_samples: u32) -> bool {
    match mode {
        LowLatencyMode::NormalPdc => false,
        LowLatencyMode::LiveBypassHighLatency { threshold_samples } => {
            insert_latency_samples > threshold_samples
        }
        LowLatencyMode::EmergencyDirect => true,
    }
}

pub fn evaluate_chain_latency(
    mode: LowLatencyMode,
    insert_latencies: &[u32],
) -> InsertLatencySummary {
    let mut summary = InsertLatencySummary::default();
    for &latency in insert_latencies {
        if evaluate_insert_bypass(mode, latency) {
            summary.bypassed_insert_count = summary.bypassed_insert_count.saturating_add(1);
        } else {
            summary.active_insert_count = summary.active_insert_count.saturating_add(1);
            summary.effective_latency_samples =
                summary.effective_latency_samples.saturating_add(latency);
        }
    }
    summary
}

pub fn evaluate_chain_into_mask(
    mode: LowLatencyMode,
    insert_latencies: &[u32],
    bypass_mask: &mut [bool],
) -> InsertLatencySummary {
    let mut summary = InsertLatencySummary::default();
    for (idx, &latency) in insert_latencies.iter().enumerate() {
        let bypassed = evaluate_insert_bypass(mode, latency);
        if let Some(slot) = bypass_mask.get_mut(idx) {
            *slot = bypassed;
        }
        if bypassed {
            summary.bypassed_insert_count = summary.bypassed_insert_count.saturating_add(1);
        } else {
            summary.active_insert_count = summary.active_insert_count.saturating_add(1);
            summary.effective_latency_samples =
                summary.effective_latency_samples.saturating_add(latency);
        }
    }
    summary
}
