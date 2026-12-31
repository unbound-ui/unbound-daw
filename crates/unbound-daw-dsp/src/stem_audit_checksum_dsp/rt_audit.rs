use super::crc32c::ChunkCrc32c;
use super::preflight::DEFAULT_DENORMAL_THRESHOLD;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtAuditSnapshot {
    pub processed_blocks: u64,
    pub peak_block_frames: usize,
    pub nan_events: u64,
    pub inf_events: u64,
    pub denormal_events: u64,
    pub alloc_violation_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtFrameChecksumAudit {
    pub snapshot: RtAuditSnapshot,
    pub crc32c: ChunkCrc32c,
}

impl RtFrameChecksumAudit {
    pub const fn new() -> Self {
        Self {
            snapshot: RtAuditSnapshot {
                processed_blocks: 0,
                peak_block_frames: 0,
                nan_events: 0,
                inf_events: 0,
                denormal_events: 0,
                alloc_violation_count: 0,
            },
            crc32c: ChunkCrc32c::new(),
        }
    }

    pub const fn current_checksum(self) -> u32 {
        self.crc32c.finalize()
    }
}

pub fn audit_realtime_block_in_place(
    samples: &[f32],
    denormal_threshold: f32,
    snapshot: &mut RtAuditSnapshot,
) {
    let threshold = if denormal_threshold.is_finite() && denormal_threshold > 0.0 {
        denormal_threshold
    } else {
        DEFAULT_DENORMAL_THRESHOLD
    };

    snapshot.processed_blocks = snapshot.processed_blocks.saturating_add(1);
    if samples.len() > snapshot.peak_block_frames {
        snapshot.peak_block_frames = samples.len();
    }

    for &sample in samples {
        if sample.is_nan() {
            snapshot.nan_events = snapshot.nan_events.saturating_add(1);
        } else if sample.is_infinite() {
            snapshot.inf_events = snapshot.inf_events.saturating_add(1);
        } else {
            let abs = sample.abs();
            if abs > 0.0 && abs < threshold {
                snapshot.denormal_events = snapshot.denormal_events.saturating_add(1);
            }
        }
    }
}

pub fn audit_realtime_block_with_checksum(
    samples: &[f32],
    denormal_threshold: f32,
    audit: &mut RtFrameChecksumAudit,
) {
    audit_realtime_block_in_place(samples, denormal_threshold, &mut audit.snapshot);
    audit.crc32c.update_f32_slice_le(samples);
}
