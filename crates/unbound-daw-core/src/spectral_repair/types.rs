use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;

pub const SPECTRAL_REPAIR_EXTENSION_KEY: &str = "spectral_repair_v1";
pub const SPECTRAL_REPAIR_SCHEMA_VERSION: u32 = 1;
pub const MAX_REPAIR_OPERATIONS: usize = 512;
pub const MAX_HISTORY_SNAPSHOTS: usize = 64;
pub const MAX_LASSO_VERTICES: usize = 256;
pub const MAX_HARMONIC_PARTIALS: u8 = 16;
pub const MIN_FREQ_HZ: f64 = 20.0;
pub const MAX_FREQ_HZ: f64 = 24_000.0;

#[must_use]
pub fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RepairOpId(pub u64);

impl fmt::Display for RepairOpId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TimeFreqPoint {
    pub time_ms: f64,
    pub freq_hz: f64,
}

impl TimeFreqPoint {
    #[must_use]
    pub fn normalized(self) -> Self {
        Self {
            time_ms: normalize_signed_zero(self.time_ms),
            freq_hz: normalize_signed_zero(self.freq_hz),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum SpectralSelectionShape {
    Rectangle {
        start_ms: f64,
        end_ms: f64,
        low_hz: f64,
        high_hz: f64,
    },
    FreeLasso {
        vertices: Vec<TimeFreqPoint>,
    },
    HarmonicComb {
        start_ms: f64,
        end_ms: f64,
        fundamental_hz: f64,
        partial_count: u8,
        bandwidth_cents: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterpolationDirection {
    Time,
    Frequency,
    Auto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpectralRepairOpKind {
    Attenuate {
        gain_db: f64,
        feather_ms: f64,
    },
    ReplaceInterpolate {
        direction: InterpolationDirection,
        feather_ms: f64,
    },
    NeighborhoodFill {
        radius_bins: u16,
        radius_frames: u16,
        blend: f64,
    },
    PatternCloneStamp {
        source_time_ms: f64,
        source_freq_hz: f64,
        blend: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralRepairOperation {
    pub id: RepairOpId,
    pub label: String,
    pub enabled: bool,
    pub selection: SpectralSelectionShape,
    pub kind: SpectralRepairOpKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RestorationQualityMetrics {
    pub snr_before_db: f64,
    pub snr_after_db: f64,
    pub snr_improvement_db: f64,
    pub transient_preservation_ratio: f64,
    pub modified_tf_area_ratio: f64,
    pub active_operation_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralRepairDocument {
    pub schema_version: u32,
    pub asset_id: AudioAssetId,
    pub duration_ms: f64,
    pub sample_rate_hz: u32,
    pub fft_size: u32,
    pub hop_size: u32,
    pub operations: Vec<SpectralRepairOperation>,
    pub next_op_id: u64,
}

impl SpectralRepairDocument {
    #[must_use]
    pub fn new(
        asset_id: AudioAssetId,
        duration_ms: f64,
        sample_rate_hz: u32,
        fft_size: u32,
        hop_size: u32,
    ) -> Self {
        Self {
            schema_version: SPECTRAL_REPAIR_SCHEMA_VERSION,
            asset_id,
            duration_ms: normalize_signed_zero(duration_ms),
            sample_rate_hz,
            fft_size,
            hop_size,
            operations: Vec::new(),
            next_op_id: 1,
        }
    }

    pub fn allocate_op_id(&mut self) -> RepairOpId {
        let id = RepairOpId(self.next_op_id);
        self.next_op_id = self.next_op_id.saturating_add(1);
        id
    }
}
