use std::path::Path;

use serde::{Deserialize, Serialize};

use super::error::StreamingStemExportError;
use super::spec::{StreamingBitDepth, StreamingStemExportSpec};

pub const WAV_HEADER_BYTES: u64 = 44;
pub const CHECKPOINT_OVERHEAD_BYTES: u64 = 64 * 1024;
const STEREO_CHANNELS: u64 = 2;

pub trait DiskSpaceProbe {
    fn available_bytes(&self, dir: &Path) -> Result<u64, StreamingStemExportError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedDiskSpaceProbe {
    available_bytes: u64,
}

impl FixedDiskSpaceProbe {
    pub const fn new(available_bytes: u64) -> Self {
        Self { available_bytes }
    }
}

impl DiskSpaceProbe for FixedDiskSpaceProbe {
    fn available_bytes(&self, _dir: &Path) -> Result<u64, StreamingStemExportError> {
        Ok(self.available_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemByteEstimate {
    pub stem_id: String,
    pub is_master: bool,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskSpacePrecheckReport {
    pub per_stem_estimates: Vec<StemByteEstimate>,
    pub raw_estimated_bytes: u64,
    pub safety_margin_percent: u32,
    pub required_bytes: u64,
    pub available_bytes: u64,
}

pub struct DiskSpacePrecheck;

impl DiskSpacePrecheck {
    pub const fn estimate_wav_bytes(frames: u64, bit_depth: StreamingBitDepth) -> u64 {
        let data_bytes = frames
            .saturating_mul(STEREO_CHANNELS)
            .saturating_mul(bit_depth.bytes_per_sample());
        WAV_HEADER_BYTES.saturating_add(data_bytes)
    }

    pub fn estimate_required(spec: &StreamingStemExportSpec) -> (Vec<StemByteEstimate>, u64, u64) {
        let max_frames = spec.max_frames_per_stem();
        let per_stem_bytes = Self::estimate_wav_bytes(max_frames, spec.bit_depth);
        let mut estimates = Vec::with_capacity(spec.stems.len());
        let mut raw_total = 0_u64;
        for stem in &spec.stems {
            raw_total = raw_total.saturating_add(per_stem_bytes);
            estimates.push(StemByteEstimate {
                stem_id: stem.stem_id.clone(),
                is_master: stem.is_master,
                estimated_bytes: per_stem_bytes,
            });
        }
        let margin_bytes = raw_total
            .saturating_mul(u64::from(spec.disk_safety_margin_percent))
            .div_ceil(100);
        let required_bytes = raw_total
            .saturating_add(margin_bytes)
            .saturating_add(CHECKPOINT_OVERHEAD_BYTES);
        (estimates, raw_total, required_bytes)
    }

    pub fn verify(
        spec: &StreamingStemExportSpec,
        probe: &dyn DiskSpaceProbe,
    ) -> Result<DiskSpacePrecheckReport, StreamingStemExportError> {
        let (per_stem_estimates, raw_estimated_bytes, required_bytes) =
            Self::estimate_required(spec);
        let available_bytes = probe.available_bytes(&spec.output_dir)?;
        if available_bytes < required_bytes {
            return Err(StreamingStemExportError::InsufficientDiskSpace {
                required_bytes,
                available_bytes,
            });
        }
        Ok(DiskSpacePrecheckReport {
            per_stem_estimates,
            raw_estimated_bytes,
            safety_margin_percent: spec.disk_safety_margin_percent,
            required_bytes,
            available_bytes,
        })
    }
}
