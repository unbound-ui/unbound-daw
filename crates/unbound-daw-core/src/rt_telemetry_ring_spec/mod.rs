use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const DEFAULT_RING_CAPACITY: usize = 64;
pub const HISTOGRAM_BUCKETS: usize = 16;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const DENORMAL_HOTSPOT_THRESHOLD: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelemetryError {
    InvalidSampleRate,
    InvalidBlockFrames,
    InvalidBudgetMicros,
    InvalidThresholdOrder,
    InvalidPeakAmplitude,
    InvalidWindowSize,
    EmptySnapshot,
    DigestMismatch,
    SequenceRegression,
    CapacityMismatch,
    UnsupportedPreset,
}

impl TelemetryError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须大于 0",
            Self::InvalidBlockFrames => "缓冲帧数必须大于 0",
            Self::InvalidBudgetMicros => "周期预算耗时必须大于 0 微秒",
            Self::InvalidThresholdOrder => "告警阈值必须满足 0 < 预警阈值 < 过载阈值",
            Self::InvalidPeakAmplitude => "峰值振幅必须为有限非负数值",
            Self::InvalidWindowSize => "读取窗口大小超出有效范围",
            Self::EmptySnapshot => "遥测快照为空，无法执行诊断汇总",
            Self::DigestMismatch => "遥测摘要校验值不匹配",
            Self::SequenceRegression => "遥测序号发生回退，违反单调递增约束",
            Self::CapacityMismatch => "环形缓冲容量不能为 0",
            Self::UnsupportedPreset => "未找到匹配的商用实时预算预设",
        }
    }
}

impl fmt::Display for TelemetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TelemetryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtBudgetProfile {
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub deadline_us: u64,
    pub warning_ratio_bps: u32,
    pub overload_ratio_bps: u32,
    pub max_xrun_count: u32,
}

impl RtBudgetProfile {
    pub fn new(
        sample_rate_hz: u32,
        block_frames: u32,
        deadline_us: u64,
        warning_ratio_bps: u32,
        overload_ratio_bps: u32,
        max_xrun_count: u32,
    ) -> Result<Self, TelemetryError> {
        if sample_rate_hz == 0 {
            return Err(TelemetryError::InvalidSampleRate);
        }
        if block_frames == 0 {
            return Err(TelemetryError::InvalidBlockFrames);
        }
        if deadline_us == 0 {
            return Err(TelemetryError::InvalidBudgetMicros);
        }
        if warning_ratio_bps == 0 || warning_ratio_bps >= overload_ratio_bps {
            return Err(TelemetryError::InvalidThresholdOrder);
        }
        Ok(Self {
            sample_rate_hz,
            block_frames,
            deadline_us,
            warning_ratio_bps,
            overload_ratio_bps,
            max_xrun_count,
        })
    }

    pub fn compute_deadline_us(
        sample_rate_hz: u32,
        block_frames: u32,
    ) -> Result<u64, TelemetryError> {
        if sample_rate_hz == 0 {
            return Err(TelemetryError::InvalidSampleRate);
        }
        if block_frames == 0 {
            return Err(TelemetryError::InvalidBlockFrames);
        }
        let numerator = u128::from(block_frames) * 1_000_000_u128;
        let denom = u128::from(sample_rate_hz);
        let rounded = (numerator + (denom / 2)) / denom;
        Ok(rounded.max(1) as u64)
    }

    pub fn from_commercial_preset(
        sample_rate_hz: u32,
        block_frames: u32,
    ) -> Result<Self, TelemetryError> {
        let deadline_us = match (sample_rate_hz, block_frames) {
            (44_100, 128) => 2_902,
            (48_000, 128) => 2_667,
            (48_000, 64) => 1_333,
            (96_000, 256) => 2_667,
            (96_000, 128) => 1_333,
            (96_000, 64) => 667,
            _ => return Err(TelemetryError::UnsupportedPreset),
        };
        Self::new(sample_rate_hz, block_frames, deadline_us, 7_000, 9_000, 0)
    }

    pub fn cycle_ratio_bps(&self, duration_us: u64) -> u32 {
        if self.deadline_us == 0 {
            return u32::MAX;
        }
        let scaled = u128::from(duration_us).saturating_mul(10_000_u128);
        let ratio = scaled / u128::from(self.deadline_us);
        if ratio > u128::from(u32::MAX) {
            u32::MAX
        } else {
            ratio as u32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtCallbackEvent {
    pub sequence: u64,
    pub timestamp_ns: u64,
    pub duration_us: u64,
    pub budget_us: u64,
    pub xrun_count: u32,
    pub denormal_flush_count: u32,
    pub peak_amplitude: f64,
    pub budget_ratio_bps: u32,
}

impl RtCallbackEvent {
    pub const fn empty() -> Self {
        Self {
            sequence: 0,
            timestamp_ns: 0,
            duration_us: 0,
            budget_us: 0,
            xrun_count: 0,
            denormal_flush_count: 0,
            peak_amplitude: 0.0,
            budget_ratio_bps: 0,
        }
    }

    pub fn new(
        sequence: u64,
        timestamp_ns: u64,
        duration_us: u64,
        budget_us: u64,
        xrun_count: u32,
        denormal_flush_count: u32,
        peak_amplitude: f64,
    ) -> Result<Self, TelemetryError> {
        if budget_us == 0 {
            return Err(TelemetryError::InvalidBudgetMicros);
        }
        if !peak_amplitude.is_finite() || peak_amplitude < 0.0 {
            return Err(TelemetryError::InvalidPeakAmplitude);
        }
        let scaled = u128::from(duration_us).saturating_mul(10_000_u128);
        let ratio = scaled / u128::from(budget_us);
        let budget_ratio_bps = if ratio > u128::from(u32::MAX) {
            u32::MAX
        } else {
            ratio as u32
        };
        Ok(Self {
            sequence,
            timestamp_ns,
            duration_us,
            budget_us,
            xrun_count,
            denormal_flush_count,
            peak_amplitude,
            budget_ratio_bps,
        })
    }

    pub fn is_overrun(&self) -> bool {
        self.duration_us > self.budget_us || self.xrun_count > 0
    }

    pub fn write_digest_bytes(&self, out: &mut [u8; 52]) {
        out[0..8].copy_from_slice(&self.sequence.to_le_bytes());
        out[8..16].copy_from_slice(&self.timestamp_ns.to_le_bytes());
        out[16..24].copy_from_slice(&self.duration_us.to_le_bytes());
        out[24..32].copy_from_slice(&self.budget_us.to_le_bytes());
        out[32..36].copy_from_slice(&self.xrun_count.to_le_bytes());
        out[36..40].copy_from_slice(&self.denormal_flush_count.to_le_bytes());
        out[40..48].copy_from_slice(&self.peak_amplitude.to_bits().to_le_bytes());
        out[48..52].copy_from_slice(&self.budget_ratio_bps.to_le_bytes());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtCallbackMetrics {
    pub sample_count: u64,
    pub total_duration_us: u64,
    pub min_duration_us: u64,
    pub max_duration_us: u64,
    pub mean_duration_us: f64,
    pub max_budget_ratio_bps: u32,
    pub total_xrun_count: u64,
    pub total_denormal_flush_count: u64,
    pub max_peak_amplitude: f64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyHistogram {
    pub buckets: [u32; HISTOGRAM_BUCKETS],
    pub bucket_width_us: u64,
    pub total_samples: u64,
    pub overflow_samples: u32,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
}

impl LatencyHistogram {
    pub fn percentile_us(&self, permille: u16) -> u64 {
        if self.total_samples == 0 || self.bucket_width_us == 0 {
            return 0;
        }
        let clamped = u64::from(permille.clamp(1, 1_000));
        let target = self
            .total_samples
            .saturating_mul(clamped)
            .div_ceil(1_000)
            .max(1);
        let mut cumulative = 0_u64;
        for (idx, count) in self.buckets.iter().enumerate() {
            cumulative = cumulative.saturating_add(u64::from(*count));
            if cumulative >= target {
                return (idx as u64 + 1).saturating_mul(self.bucket_width_us);
            }
        }
        (HISTOGRAM_BUCKETS as u64).saturating_mul(self.bucket_width_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BudgetAlertLevel {
    Normal,
    Warning,
    Overload,
}

impl BudgetAlertLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "预警",
            Self::Overload => "过载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadShedAction {
    None,
    RaiseControlInterval,
    ReduceReverbDensity,
    BypassNonCriticalMeters,
    FreezeHeavyTracks,
    EmergencyBufferExpand,
}

impl LoadShedAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "保持当前负载",
            Self::RaiseControlInterval => "增大控制率插值间隔",
            Self::ReduceReverbDensity => "降低混响与延迟尾音密度",
            Self::BypassNonCriticalMeters => "暂停非关键遥测与频谱分析",
            Self::FreezeHeavyTracks => "建议冻结高负载音轨",
            Self::EmergencyBufferExpand => "立即扩大音频缓冲帧数以消除欠载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetDiagnosis {
    pub alert_level: BudgetAlertLevel,
    pub recommended_action: LoadShedAction,
    pub peak_budget_ratio_bps: u32,
    pub p99_budget_ratio_bps: u32,
    pub xrun_detected: bool,
    pub denormal_hotspot: bool,
}

pub fn diagnose_budget(metrics: &RtCallbackMetrics, profile: &RtBudgetProfile) -> BudgetDiagnosis {
    let peak_budget_ratio_bps = profile.cycle_ratio_bps(metrics.max_duration_us);
    let p99_budget_ratio_bps = profile.cycle_ratio_bps(metrics.p99_us);
    let xrun_detected = metrics.total_xrun_count > u64::from(profile.max_xrun_count);
    let denormal_hotspot = metrics.total_denormal_flush_count >= DENORMAL_HOTSPOT_THRESHOLD;

    let (alert_level, recommended_action) = if xrun_detected {
        (
            BudgetAlertLevel::Overload,
            LoadShedAction::EmergencyBufferExpand,
        )
    } else if peak_budget_ratio_bps >= profile.overload_ratio_bps
        || p99_budget_ratio_bps >= profile.overload_ratio_bps
    {
        (
            BudgetAlertLevel::Overload,
            LoadShedAction::FreezeHeavyTracks,
        )
    } else if p99_budget_ratio_bps >= profile.warning_ratio_bps
        || peak_budget_ratio_bps >= profile.warning_ratio_bps
    {
        if denormal_hotspot {
            (
                BudgetAlertLevel::Warning,
                LoadShedAction::ReduceReverbDensity,
            )
        } else if p99_budget_ratio_bps >= profile.warning_ratio_bps {
            (
                BudgetAlertLevel::Warning,
                LoadShedAction::RaiseControlInterval,
            )
        } else {
            (
                BudgetAlertLevel::Warning,
                LoadShedAction::BypassNonCriticalMeters,
            )
        }
    } else {
        (BudgetAlertLevel::Normal, LoadShedAction::None)
    };

    BudgetDiagnosis {
        alert_level,
        recommended_action,
        peak_budget_ratio_bps,
        p99_budget_ratio_bps,
        xrun_detected,
        denormal_hotspot,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTelemetryRing<const N: usize> {
    slots: [RtCallbackEvent; N],
    write_cursor: usize,
    count: usize,
    next_sequence: u64,
    total_written: u64,
    overflow_dropped: u64,
}

impl<const N: usize> RtTelemetryRing<N> {
    pub fn new() -> Result<Self, TelemetryError> {
        if N == 0 {
            return Err(TelemetryError::CapacityMismatch);
        }
        Ok(Self {
            slots: [RtCallbackEvent::empty(); N],
            write_cursor: 0,
            count: 0,
            next_sequence: 0,
            total_written: 0,
            overflow_dropped: 0,
        })
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn is_full(&self) -> bool {
        self.count == N
    }

    pub fn total_written(&self) -> u64 {
        self.total_written
    }

    pub fn overflow_dropped(&self) -> u64 {
        self.overflow_dropped
    }

    pub fn next_sequence(&self) -> u64 {
        self.next_sequence
    }

    pub fn try_push(&mut self, event: RtCallbackEvent) -> Result<bool, TelemetryError> {
        if N == 0 {
            return Err(TelemetryError::CapacityMismatch);
        }
        if event.budget_us == 0 {
            return Err(TelemetryError::InvalidBudgetMicros);
        }
        if !event.peak_amplitude.is_finite() || event.peak_amplitude < 0.0 {
            return Err(TelemetryError::InvalidPeakAmplitude);
        }
        if self.total_written > 0 && event.sequence < self.next_sequence {
            return Err(TelemetryError::SequenceRegression);
        }
        let overwritten = self.count == N;
        self.slots[self.write_cursor] = event;
        let next_cursor = self.write_cursor + 1;
        self.write_cursor = if next_cursor == N { 0 } else { next_cursor };
        if overwritten {
            self.overflow_dropped = self.overflow_dropped.saturating_add(1);
        } else {
            self.count += 1;
        }
        self.next_sequence = event.sequence.saturating_add(1);
        self.total_written = self.total_written.saturating_add(1);
        Ok(overwritten)
    }

    pub fn push_auto_seq(
        &mut self,
        timestamp_ns: u64,
        duration_us: u64,
        budget_us: u64,
        xrun_count: u32,
        denormal_flush_count: u32,
        peak_amplitude: f64,
    ) -> Result<bool, TelemetryError> {
        let event = RtCallbackEvent::new(
            self.next_sequence,
            timestamp_ns,
            duration_us,
            budget_us,
            xrun_count,
            denormal_flush_count,
            peak_amplitude,
        )?;
        self.try_push(event)
    }

    pub fn snapshot(&self) -> RtTelemetrySnapshot<N> {
        let mut entries = [RtCallbackEvent::empty(); N];
        let mut latest_sequence = 0_u64;
        if self.count > 0 && N > 0 {
            let start = if self.count == N {
                self.write_cursor
            } else {
                0
            };
            let mut idx = 0_usize;
            while idx < self.count {
                let raw_pos = start + idx;
                let slot_idx = if raw_pos >= N { raw_pos - N } else { raw_pos };
                entries[idx] = self.slots[slot_idx];
                latest_sequence = entries[idx].sequence;
                idx += 1;
            }
        }
        RtTelemetrySnapshot {
            entries,
            count: self.count,
            latest_sequence,
            total_written: self.total_written,
            overflow_dropped: self.overflow_dropped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTelemetrySnapshot<const N: usize> {
    pub entries: [RtCallbackEvent; N],
    pub count: usize,
    pub latest_sequence: u64,
    pub total_written: u64,
    pub overflow_dropped: u64,
}

impl<const N: usize> RtTelemetrySnapshot<N> {
    pub fn as_slice(&self) -> &[RtCallbackEvent] {
        let end = self.count.min(N);
        &self.entries[..end]
    }

    pub fn read_window(
        &self,
        window_size: usize,
        out: &mut [RtCallbackEvent],
    ) -> Result<usize, TelemetryError> {
        if window_size == 0 || window_size > N || window_size > out.len() {
            return Err(TelemetryError::InvalidWindowSize);
        }
        let available = self.count.min(N);
        let to_copy = available.min(window_size);
        let start = available - to_copy;
        out[..to_copy].copy_from_slice(&self.entries[start..available]);
        Ok(to_copy)
    }

    pub fn histogram(&self, budget_us: u64) -> Result<LatencyHistogram, TelemetryError> {
        if budget_us == 0 {
            return Err(TelemetryError::InvalidBudgetMicros);
        }
        let slice = self.as_slice();
        if slice.is_empty() {
            return Err(TelemetryError::EmptySnapshot);
        }
        let bucket_width_us = budget_us.div_ceil(10).max(1);
        let mut buckets = [0_u32; HISTOGRAM_BUCKETS];
        let mut overflow_samples = 0_u32;
        for event in slice {
            let raw_idx = event.duration_us / bucket_width_us;
            if raw_idx >= HISTOGRAM_BUCKETS as u64 {
                let last = HISTOGRAM_BUCKETS - 1;
                buckets[last] = buckets[last].saturating_add(1);
                overflow_samples = overflow_samples.saturating_add(1);
            } else {
                let idx = raw_idx as usize;
                buckets[idx] = buckets[idx].saturating_add(1);
            }
        }
        let mut histogram = LatencyHistogram {
            buckets,
            bucket_width_us,
            total_samples: slice.len() as u64,
            overflow_samples,
            p50_us: 0,
            p95_us: 0,
            p99_us: 0,
        };
        histogram.p50_us = histogram.percentile_us(500);
        histogram.p95_us = histogram.percentile_us(950);
        histogram.p99_us = histogram.percentile_us(990);
        Ok(histogram)
    }

    pub fn metrics(&self, profile: &RtBudgetProfile) -> Result<RtCallbackMetrics, TelemetryError> {
        let slice = self.as_slice();
        if slice.is_empty() {
            return Err(TelemetryError::EmptySnapshot);
        }
        let histogram = self.histogram(profile.deadline_us)?;
        let mut total_duration_us = 0_u64;
        let mut min_duration_us = u64::MAX;
        let mut max_duration_us = 0_u64;
        let mut max_budget_ratio_bps = 0_u32;
        let mut total_xrun_count = 0_u64;
        let mut total_denormal_flush_count = 0_u64;
        let mut max_peak_amplitude = 0.0_f64;

        for event in slice {
            total_duration_us = total_duration_us.saturating_add(event.duration_us);
            if event.duration_us < min_duration_us {
                min_duration_us = event.duration_us;
            }
            if event.duration_us > max_duration_us {
                max_duration_us = event.duration_us;
            }
            let ratio = profile.cycle_ratio_bps(event.duration_us);
            if ratio > max_budget_ratio_bps {
                max_budget_ratio_bps = ratio;
            }
            total_xrun_count = total_xrun_count.saturating_add(u64::from(event.xrun_count));
            total_denormal_flush_count =
                total_denormal_flush_count.saturating_add(u64::from(event.denormal_flush_count));
            if event.peak_amplitude > max_peak_amplitude {
                max_peak_amplitude = event.peak_amplitude;
            }
        }

        let sample_count = slice.len() as u64;
        let mean_duration_us = total_duration_us as f64 / sample_count as f64;

        Ok(RtCallbackMetrics {
            sample_count,
            total_duration_us,
            min_duration_us,
            max_duration_us,
            mean_duration_us,
            max_budget_ratio_bps,
            total_xrun_count,
            total_denormal_flush_count,
            max_peak_amplitude,
            p50_us: histogram.p50_us,
            p95_us: histogram.p95_us,
            p99_us: histogram.p99_us,
        })
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        hash = fnv1a_update(hash, &(self.count as u64).to_le_bytes());
        hash = fnv1a_update(hash, &self.latest_sequence.to_le_bytes());
        hash = fnv1a_update(hash, &self.total_written.to_le_bytes());
        hash = fnv1a_update(hash, &self.overflow_dropped.to_le_bytes());
        let mut buf = [0_u8; 52];
        for event in self.as_slice() {
            event.write_digest_bytes(&mut buf);
            hash = fnv1a_update(hash, &buf);
        }
        hash
    }

    pub fn verify_digest(&self, expected: u64) -> Result<(), TelemetryError> {
        let actual = self.digest_fnv1a64();
        if actual == expected {
            Ok(())
        } else {
            Err(TelemetryError::DigestMismatch)
        }
    }
}

pub fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV1A_64_OFFSET_BASIS, bytes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetrySummary {
    pub fields: BTreeMap<&'static str, String>,
    pub digest_u64: u64,
    pub digest_hex: String,
}

impl TelemetrySummary {
    pub fn compute_fields_digest(fields: &BTreeMap<&'static str, String>) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        for (key, value) in fields {
            hash = fnv1a_update(hash, key.as_bytes());
            hash = fnv1a_update(hash, b"=");
            hash = fnv1a_update(hash, value.as_bytes());
            hash = fnv1a_update(hash, b"\n");
        }
        hash
    }

    pub fn verify(&self) -> Result<(), TelemetryError> {
        let expected = Self::compute_fields_digest(&self.fields);
        if expected == self.digest_u64 && format!("{expected:016x}") == self.digest_hex {
            Ok(())
        } else {
            Err(TelemetryError::DigestMismatch)
        }
    }
}

pub fn build_summary<const N: usize>(
    snapshot: &RtTelemetrySnapshot<N>,
    profile: &RtBudgetProfile,
) -> Result<TelemetrySummary, TelemetryError> {
    let metrics = snapshot.metrics(profile)?;
    let diagnosis = diagnose_budget(&metrics, profile);
    let snapshot_digest = snapshot.digest_fnv1a64();

    let mut fields = BTreeMap::new();
    fields.insert("alert_level", diagnosis.alert_level.label_zh().to_string());
    fields.insert("block_frames", profile.block_frames.to_string());
    fields.insert("deadline_us", profile.deadline_us.to_string());
    fields.insert(
        "denormal_flush_total",
        metrics.total_denormal_flush_count.to_string(),
    );
    fields.insert("latest_sequence", snapshot.latest_sequence.to_string());
    fields.insert(
        "max_budget_ratio_bps",
        metrics.max_budget_ratio_bps.to_string(),
    );
    fields.insert("max_duration_us", metrics.max_duration_us.to_string());
    fields.insert("min_duration_us", metrics.min_duration_us.to_string());
    fields.insert("overflow_dropped", snapshot.overflow_dropped.to_string());
    fields.insert("p50_us", metrics.p50_us.to_string());
    fields.insert("p95_us", metrics.p95_us.to_string());
    fields.insert("p99_us", metrics.p99_us.to_string());
    fields.insert(
        "recommended_action",
        diagnosis.recommended_action.label_zh().to_string(),
    );
    fields.insert("sample_count", metrics.sample_count.to_string());
    fields.insert("sample_rate_hz", profile.sample_rate_hz.to_string());
    fields.insert("snapshot_digest_hex", format!("{snapshot_digest:016x}"));
    fields.insert("total_written", snapshot.total_written.to_string());
    fields.insert("xrun_total", metrics.total_xrun_count.to_string());

    let digest_u64 = TelemetrySummary::compute_fields_digest(&fields);
    let digest_hex = format!("{digest_u64:016x}");

    Ok(TelemetrySummary {
        fields,
        digest_u64,
        digest_hex,
    })
}

#[cfg(test)]
mod tests;
