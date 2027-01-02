use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_RAM_AUTO_MAX_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_RAM_AUTO_MAX_DURATION_MS: u64 = 30_000;
const DEFAULT_GLOBAL_RAM_BUDGET_BYTES: u64 = 256 * 1024 * 1024;
const DEFAULT_PER_TRACK_RAM_BUDGET_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_RING_BUFFER_WINDOW_MS: u64 = 2_000;
const DEFAULT_RING_BUFFER_MIN_BYTES: u64 = 128 * 1024;
const DEFAULT_RING_BUFFER_MAX_BYTES: u64 = 8 * 1024 * 1024;
const DEFAULT_PREFILL_WATERMARK_PERMILLE: u16 = 500;
const DEFAULT_UNDERRUN_WATERMARK_PERMILLE: u16 = 150;
const DEFAULT_DISK_BANDWIDTH_BUDGET_BPS: u64 = 80 * 1024 * 1024;
const DEFAULT_RESERVE_RAM_HEADROOM_PERMILLE: u16 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipLoadMode {
    RamFullPreload,
    DiskStreamRingBuffer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipArbitrationPolicy {
    AutoThreshold,
    ForceRam,
    ForceDiskStream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipEvictionTier {
    StandbyScene,
    ArmedNextScene,
    ActivePlaying,
    PinnedStage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingBufferHealth {
    Healthy,
    LowPrefill,
    UnderrunRisk,
    Underrun,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipRamDiskError {
    InvalidClipId,
    InvalidAudioFormat {
        clip_id: String,
        reason: &'static str,
    },
    InvalidBudget {
        reason: &'static str,
    },
    InvalidRingBufferConfig {
        reason: &'static str,
    },
    DuplicateClip {
        clip_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    TrackBudgetExceeded {
        track_id: String,
        requested_bytes: u64,
        available_bytes: u64,
    },
    GlobalBudgetExceeded {
        requested_bytes: u64,
        available_bytes: u64,
    },
    StorageThroughputInsufficient {
        clip_id: String,
        required_bps: u64,
        available_bps: u64,
    },
    OverflowDetected {
        context: &'static str,
    },
}

impl fmt::Display for ClipRamDiskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipId => write!(f, "片段或轨道标识为空，无法执行仲裁"),
            Self::InvalidAudioFormat { clip_id, reason } => {
                write!(f, "片段 {clip_id} 的音频格式无效：{reason}")
            }
            Self::InvalidBudget { reason } => write!(f, "内存预算配置无效：{reason}"),
            Self::InvalidRingBufferConfig { reason } => {
                write!(f, "磁盘流式环形缓冲配置无效：{reason}")
            }
            Self::DuplicateClip { clip_id } => {
                write!(f, "片段 {clip_id} 已存在于仲裁表中")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到片段 {clip_id} 的仲裁记录")
            }
            Self::TrackBudgetExceeded {
                track_id,
                requested_bytes,
                available_bytes,
            } => write!(
                f,
                "轨道 {track_id} 的内存预算不足：需要 {requested_bytes} 字节，可用 {available_bytes} 字节"
            ),
            Self::GlobalBudgetExceeded {
                requested_bytes,
                available_bytes,
            } => write!(
                f,
                "全局预加载内存预算不足：需要 {requested_bytes} 字节，可用 {available_bytes} 字节"
            ),
            Self::StorageThroughputInsufficient {
                clip_id,
                required_bps,
                available_bps,
            } => write!(
                f,
                "片段 {clip_id} 所需磁盘吞吐量超出余量：需要 {required_bps} 字节每秒，可用 {available_bps} 字节每秒"
            ),
            Self::OverflowDetected { context } => {
                write!(f, "计算发生数值溢出：{context}")
            }
        }
    }
}

impl Error for ClipRamDiskError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPreloadSpec {
    pub clip_id: String,
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bytes_per_sample: u16,
    pub frame_count: u64,
    pub policy: ClipArbitrationPolicy,
    pub tier: ClipEvictionTier,
    pub loop_enabled: bool,
}

impl ClipPreloadSpec {
    pub fn validate(&self) -> Result<(), ClipRamDiskError> {
        if self.clip_id.trim().is_empty() || self.track_id.trim().is_empty() {
            return Err(ClipRamDiskError::InvalidClipId);
        }
        if self.sample_rate_hz == 0 {
            return Err(ClipRamDiskError::InvalidAudioFormat {
                clip_id: self.clip_id.clone(),
                reason: "采样率必须大于零",
            });
        }
        if self.channel_count == 0 {
            return Err(ClipRamDiskError::InvalidAudioFormat {
                clip_id: self.clip_id.clone(),
                reason: "声道数必须大于零",
            });
        }
        if self.bytes_per_sample == 0 {
            return Err(ClipRamDiskError::InvalidAudioFormat {
                clip_id: self.clip_id.clone(),
                reason: "采样位宽字节数必须大于零",
            });
        }
        if self.frame_count == 0 {
            return Err(ClipRamDiskError::InvalidAudioFormat {
                clip_id: self.clip_id.clone(),
                reason: "采样帧数必须大于零",
            });
        }
        Ok(())
    }

    pub fn bytes_per_frame(&self) -> Result<u64, ClipRamDiskError> {
        u64::from(self.channel_count)
            .checked_mul(u64::from(self.bytes_per_sample))
            .ok_or(ClipRamDiskError::OverflowDetected {
                context: "每帧字节数",
            })
    }

    pub fn pcm_bytes(&self) -> Result<u64, ClipRamDiskError> {
        let frame_bytes = self.bytes_per_frame()?;
        self.frame_count
            .checked_mul(frame_bytes)
            .ok_or(ClipRamDiskError::OverflowDetected {
                context: "片段总字节数",
            })
    }

    pub fn bytes_per_second(&self) -> Result<u64, ClipRamDiskError> {
        let frame_bytes = self.bytes_per_frame()?;
        frame_bytes
            .checked_mul(u64::from(self.sample_rate_hz))
            .ok_or(ClipRamDiskError::OverflowDetected {
                context: "每秒吞吐字节数",
            })
    }

    pub fn duration_ms(&self) -> Result<u64, ClipRamDiskError> {
        self.validate()?;
        let numerator =
            self.frame_count
                .checked_mul(1_000)
                .ok_or(ClipRamDiskError::OverflowDetected {
                    context: "片段时长毫秒数",
                })?;
        Ok(numerator / u64::from(self.sample_rate_hz))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArbitrationThresholds {
    pub ram_auto_max_bytes: u64,
    pub ram_auto_max_duration_ms: u64,
    pub global_ram_budget_bytes: u64,
    pub per_track_ram_budget_bytes: u64,
    pub ring_buffer_window_ms: u64,
    pub ring_buffer_min_bytes: u64,
    pub ring_buffer_max_bytes: u64,
    pub prefill_watermark_permille: u16,
    pub underrun_watermark_permille: u16,
    pub disk_bandwidth_budget_bps: u64,
    pub reserve_ram_headroom_permille: u16,
}

impl ArbitrationThresholds {
    pub fn default_live_stage() -> Self {
        Self {
            ram_auto_max_bytes: DEFAULT_RAM_AUTO_MAX_BYTES,
            ram_auto_max_duration_ms: DEFAULT_RAM_AUTO_MAX_DURATION_MS,
            global_ram_budget_bytes: DEFAULT_GLOBAL_RAM_BUDGET_BYTES,
            per_track_ram_budget_bytes: DEFAULT_PER_TRACK_RAM_BUDGET_BYTES,
            ring_buffer_window_ms: DEFAULT_RING_BUFFER_WINDOW_MS,
            ring_buffer_min_bytes: DEFAULT_RING_BUFFER_MIN_BYTES,
            ring_buffer_max_bytes: DEFAULT_RING_BUFFER_MAX_BYTES,
            prefill_watermark_permille: DEFAULT_PREFILL_WATERMARK_PERMILLE,
            underrun_watermark_permille: DEFAULT_UNDERRUN_WATERMARK_PERMILLE,
            disk_bandwidth_budget_bps: DEFAULT_DISK_BANDWIDTH_BUDGET_BPS,
            reserve_ram_headroom_permille: DEFAULT_RESERVE_RAM_HEADROOM_PERMILLE,
        }
    }

    pub fn validate(&self) -> Result<(), ClipRamDiskError> {
        if self.global_ram_budget_bytes == 0 || self.per_track_ram_budget_bytes == 0 {
            return Err(ClipRamDiskError::InvalidBudget {
                reason: "全局与单轨内存预算必须大于零",
            });
        }
        if self.per_track_ram_budget_bytes > self.global_ram_budget_bytes {
            return Err(ClipRamDiskError::InvalidBudget {
                reason: "单轨内存预算不得大于全局内存预算",
            });
        }
        if self.reserve_ram_headroom_permille >= 1_000 {
            return Err(ClipRamDiskError::InvalidBudget {
                reason: "预留内存安全余量千分比必须小于一千",
            });
        }
        if self.ring_buffer_window_ms == 0 {
            return Err(ClipRamDiskError::InvalidRingBufferConfig {
                reason: "环形缓冲时间窗口必须大于零",
            });
        }
        if self.ring_buffer_min_bytes == 0
            || self.ring_buffer_max_bytes < self.ring_buffer_min_bytes
        {
            return Err(ClipRamDiskError::InvalidRingBufferConfig {
                reason: "环形缓冲容量上下限配置无效",
            });
        }
        if self.prefill_watermark_permille == 0 || self.prefill_watermark_permille > 1_000 {
            return Err(ClipRamDiskError::InvalidRingBufferConfig {
                reason: "预填充水位线千分比必须在 1 到 1000 之间",
            });
        }
        if self.underrun_watermark_permille >= self.prefill_watermark_permille {
            return Err(ClipRamDiskError::InvalidRingBufferConfig {
                reason: "欠载告警水位线必须低于预填充水位线",
            });
        }
        if self.disk_bandwidth_budget_bps == 0 {
            return Err(ClipRamDiskError::InvalidBudget {
                reason: "磁盘吞吐量预算必须大于零",
            });
        }
        Ok(())
    }

    pub fn effective_global_budget_bytes(&self) -> u64 {
        let usable_permille = u64::from(1_000 - self.reserve_ram_headroom_permille);
        self.global_ram_budget_bytes.saturating_mul(usable_permille) / 1_000
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingBufferPlan {
    pub capacity_bytes: u64,
    pub prefill_target_bytes: u64,
    pub underrun_threshold_bytes: u64,
    pub window_ms: u64,
    pub required_stream_bps: u64,
}

impl RingBufferPlan {
    pub fn evaluate_health(&self, buffered_bytes: u64) -> RingBufferHealth {
        if buffered_bytes == 0 {
            RingBufferHealth::Underrun
        } else if buffered_bytes < self.underrun_threshold_bytes {
            RingBufferHealth::UnderrunRisk
        } else if buffered_bytes < self.prefill_target_bytes {
            RingBufferHealth::LowPrefill
        } else {
            RingBufferHealth::Healthy
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipAllocationDecision {
    pub clip_id: String,
    pub track_id: String,
    pub mode: ClipLoadMode,
    pub pcm_bytes: u64,
    pub duration_ms: u64,
    pub ram_reserved_bytes: u64,
    pub ring_buffer: Option<RingBufferPlan>,
    pub reason_zh: String,
    pub demoted_from_ram: bool,
    pub evicted_clips: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArbitrationSummary {
    pub total_clips: usize,
    pub ram_clip_count: usize,
    pub disk_stream_clip_count: usize,
    pub total_ram_reserved_bytes: u64,
    pub total_ring_buffer_bytes: u64,
    pub total_stream_bandwidth_bps: u64,
    pub effective_global_budget_bytes: u64,
    pub ram_utilization_permille: u16,
    pub track_ram_usage: BTreeMap<String, u64>,
    pub demoted_clip_ids: BTreeSet<String>,
    pub pinned_clip_ids: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub struct ClipRamDiskArbiter {
    thresholds: ArbitrationThresholds,
    clips: BTreeMap<String, ClipPreloadSpec>,
    decisions: BTreeMap<String, ClipAllocationDecision>,
    track_ram_bytes: BTreeMap<String, u64>,
    global_ram_bytes: u64,
    total_stream_bps: u64,
    pinned_ids: BTreeSet<String>,
}

impl ClipRamDiskArbiter {
    pub fn new(thresholds: ArbitrationThresholds) -> Result<Self, ClipRamDiskError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            clips: BTreeMap::new(),
            decisions: BTreeMap::new(),
            track_ram_bytes: BTreeMap::new(),
            global_ram_bytes: 0,
            total_stream_bps: 0,
            pinned_ids: BTreeSet::new(),
        })
    }

    pub fn compute_ring_buffer_plan(
        &self,
        spec: &ClipPreloadSpec,
    ) -> Result<RingBufferPlan, ClipRamDiskError> {
        spec.validate()?;
        let bps = spec.bytes_per_second()?;
        let raw_capacity = bps
            .checked_mul(self.thresholds.ring_buffer_window_ms)
            .ok_or(ClipRamDiskError::OverflowDetected {
                context: "环形缓冲容量",
            })?
            / 1_000;
        let pcm_bytes = spec.pcm_bytes()?;
        let clamped_capacity = raw_capacity
            .max(self.thresholds.ring_buffer_min_bytes)
            .min(self.thresholds.ring_buffer_max_bytes)
            .min(pcm_bytes)
            .max(1);
        let prefill_target_bytes = clamped_capacity
            .saturating_mul(u64::from(self.thresholds.prefill_watermark_permille))
            / 1_000;
        let underrun_threshold_bytes = clamped_capacity
            .saturating_mul(u64::from(self.thresholds.underrun_watermark_permille))
            / 1_000;
        Ok(RingBufferPlan {
            capacity_bytes: clamped_capacity,
            prefill_target_bytes: prefill_target_bytes.max(1),
            underrun_threshold_bytes,
            window_ms: self.thresholds.ring_buffer_window_ms,
            required_stream_bps: bps,
        })
    }

    pub fn register_and_arbitrate(
        &mut self,
        spec: ClipPreloadSpec,
    ) -> Result<ClipAllocationDecision, ClipRamDiskError> {
        spec.validate()?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(ClipRamDiskError::DuplicateClip {
                clip_id: spec.clip_id,
            });
        }

        let pcm_bytes = spec.pcm_bytes()?;
        let duration_ms = spec.duration_ms()?;
        let ring_plan = self.compute_ring_buffer_plan(&spec)?;
        let effective_global = self.thresholds.effective_global_budget_bytes();
        let current_track_ram = match self.track_ram_bytes.get(&spec.track_id) {
            Some(bytes) => *bytes,
            None => 0,
        };

        let wants_ram = match spec.policy {
            ClipArbitrationPolicy::ForceRam => true,
            ClipArbitrationPolicy::ForceDiskStream => false,
            ClipArbitrationPolicy::AutoThreshold => {
                pcm_bytes <= self.thresholds.ram_auto_max_bytes
                    && duration_ms <= self.thresholds.ram_auto_max_duration_ms
            }
        };

        let mut evicted_clips = Vec::new();
        let mut demoted_from_ram = false;
        let decision = if wants_ram {
            let track_limit = self.thresholds.per_track_ram_budget_bytes;
            let fits_track = current_track_ram.saturating_add(pcm_bytes) <= track_limit;
            let fits_global = self.global_ram_bytes.saturating_add(pcm_bytes) <= effective_global;

            if (!fits_track || !fits_global) && spec.tier >= ClipEvictionTier::ArmedNextScene {
                let needed_global = self
                    .global_ram_bytes
                    .saturating_add(pcm_bytes)
                    .saturating_sub(effective_global);
                let needed_track = current_track_ram
                    .saturating_add(pcm_bytes)
                    .saturating_sub(track_limit);
                evicted_clips = self.evict_lower_tier_ram_clips(
                    &spec.track_id,
                    spec.tier,
                    needed_global,
                    needed_track,
                )?;
            }

            let refreshed_track_ram = match self.track_ram_bytes.get(&spec.track_id) {
                Some(bytes) => *bytes,
                None => 0,
            };
            let now_fits_track = refreshed_track_ram.saturating_add(pcm_bytes) <= track_limit;
            let now_fits_global =
                self.global_ram_bytes.saturating_add(pcm_bytes) <= effective_global;

            if now_fits_track && now_fits_global {
                let reason_zh = match spec.policy {
                    ClipArbitrationPolicy::ForceRam => String::from("策略强制全量预加载到内存"),
                    ClipArbitrationPolicy::AutoThreshold => {
                        String::from("体积与时长均在阈值内，启用内存全量预加载")
                    }
                    ClipArbitrationPolicy::ForceDiskStream => String::new(),
                };
                ClipAllocationDecision {
                    clip_id: spec.clip_id.clone(),
                    track_id: spec.track_id.clone(),
                    mode: ClipLoadMode::RamFullPreload,
                    pcm_bytes,
                    duration_ms,
                    ram_reserved_bytes: pcm_bytes,
                    ring_buffer: None,
                    reason_zh,
                    demoted_from_ram: false,
                    evicted_clips,
                }
            } else {
                match spec.policy {
                    ClipArbitrationPolicy::ForceRam => {
                        if !now_fits_track {
                            return Err(ClipRamDiskError::TrackBudgetExceeded {
                                track_id: spec.track_id,
                                requested_bytes: pcm_bytes,
                                available_bytes: track_limit.saturating_sub(refreshed_track_ram),
                            });
                        }
                        return Err(ClipRamDiskError::GlobalBudgetExceeded {
                            requested_bytes: pcm_bytes,
                            available_bytes: effective_global.saturating_sub(self.global_ram_bytes),
                        });
                    }
                    ClipArbitrationPolicy::AutoThreshold => {
                        demoted_from_ram = true;
                        self.build_disk_decision(
                            &spec,
                            pcm_bytes,
                            duration_ms,
                            ring_plan,
                            true,
                            evicted_clips,
                        )?
                    }
                    ClipArbitrationPolicy::ForceDiskStream => self.build_disk_decision(
                        &spec,
                        pcm_bytes,
                        duration_ms,
                        ring_plan,
                        false,
                        evicted_clips,
                    )?,
                }
            }
        } else {
            self.build_disk_decision(
                &spec,
                pcm_bytes,
                duration_ms,
                ring_plan,
                false,
                evicted_clips,
            )?
        };

        let mut finalized = decision;
        finalized.demoted_from_ram = demoted_from_ram;

        if finalized.mode == ClipLoadMode::RamFullPreload {
            let entry = self
                .track_ram_bytes
                .entry(spec.track_id.clone())
                .or_insert(0);
            *entry = entry.saturating_add(finalized.ram_reserved_bytes);
            self.global_ram_bytes = self
                .global_ram_bytes
                .saturating_add(finalized.ram_reserved_bytes);
            if spec.tier == ClipEvictionTier::PinnedStage {
                self.pinned_ids.insert(spec.clip_id.clone());
            }
        } else if let Some(ref rb) = finalized.ring_buffer {
            self.total_stream_bps = self.total_stream_bps.saturating_add(rb.required_stream_bps);
            self.global_ram_bytes = self
                .global_ram_bytes
                .saturating_add(finalized.ram_reserved_bytes);
            let entry = self
                .track_ram_bytes
                .entry(spec.track_id.clone())
                .or_insert(0);
            *entry = entry.saturating_add(finalized.ram_reserved_bytes);
        }

        self.clips.insert(spec.clip_id.clone(), spec);
        self.decisions
            .insert(finalized.clip_id.clone(), finalized.clone());
        Ok(finalized)
    }

    fn build_disk_decision(
        &self,
        spec: &ClipPreloadSpec,
        pcm_bytes: u64,
        duration_ms: u64,
        ring_plan: RingBufferPlan,
        demoted_from_ram: bool,
        evicted_clips: Vec<String>,
    ) -> Result<ClipAllocationDecision, ClipRamDiskError> {
        let projected_bps = self
            .total_stream_bps
            .saturating_add(ring_plan.required_stream_bps);
        if projected_bps > self.thresholds.disk_bandwidth_budget_bps {
            return Err(ClipRamDiskError::StorageThroughputInsufficient {
                clip_id: spec.clip_id.clone(),
                required_bps: ring_plan.required_stream_bps,
                available_bps: self
                    .thresholds
                    .disk_bandwidth_budget_bps
                    .saturating_sub(self.total_stream_bps),
            });
        }
        let reason_zh = if demoted_from_ram {
            String::from("内存预算不足，自动降级为磁盘流式环形缓冲")
        } else if spec.policy == ClipArbitrationPolicy::ForceDiskStream {
            String::from("策略强制使用磁盘流式环形缓冲")
        } else {
            String::from("片段体积或时长超过阈值，启用磁盘流式环形缓冲")
        };
        Ok(ClipAllocationDecision {
            clip_id: spec.clip_id.clone(),
            track_id: spec.track_id.clone(),
            mode: ClipLoadMode::DiskStreamRingBuffer,
            pcm_bytes,
            duration_ms,
            ram_reserved_bytes: ring_plan.capacity_bytes,
            ring_buffer: Some(ring_plan),
            reason_zh,
            demoted_from_ram,
            evicted_clips,
        })
    }

    fn evict_lower_tier_ram_clips(
        &mut self,
        target_track: &str,
        request_tier: ClipEvictionTier,
        mut needed_global: u64,
        mut needed_track: u64,
    ) -> Result<Vec<String>, ClipRamDiskError> {
        let mut candidates: Vec<(ClipEvictionTier, bool, String)> = Vec::new();
        for (clip_id, decision) in &self.decisions {
            if decision.mode != ClipLoadMode::RamFullPreload {
                continue;
            }
            if let Some(existing_spec) = self.clips.get(clip_id) {
                if existing_spec.tier < request_tier
                    && existing_spec.tier != ClipEvictionTier::PinnedStage
                {
                    let same_track_priority = existing_spec.track_id != target_track;
                    candidates.push((existing_spec.tier, same_track_priority, clip_id.clone()));
                }
            }
        }
        candidates.sort();

        let mut evicted = Vec::new();
        for (_, _, clip_id) in candidates {
            if needed_global == 0 && needed_track == 0 {
                break;
            }
            let (track_id, pcm_bytes, duration_ms, ring_plan) =
                match (self.clips.get(&clip_id), self.decisions.get(&clip_id)) {
                    (Some(s), Some(d)) => (
                        s.track_id.clone(),
                        d.pcm_bytes,
                        d.duration_ms,
                        self.compute_ring_buffer_plan(s)?,
                    ),
                    _ => continue,
                };

            let same_track = track_id == target_track;
            if needed_global == 0 && !same_track {
                continue;
            }

            let projected_bps = self
                .total_stream_bps
                .saturating_add(ring_plan.required_stream_bps);
            if projected_bps > self.thresholds.disk_bandwidth_budget_bps {
                continue;
            }

            let freed_delta = pcm_bytes.saturating_sub(ring_plan.capacity_bytes);
            if freed_delta == 0 {
                continue;
            }

            if let Some(track_total) = self.track_ram_bytes.get_mut(&track_id) {
                *track_total = track_total.saturating_sub(freed_delta);
            }
            self.global_ram_bytes = self.global_ram_bytes.saturating_sub(freed_delta);
            self.total_stream_bps = projected_bps;

            let updated = ClipAllocationDecision {
                clip_id: clip_id.clone(),
                track_id,
                mode: ClipLoadMode::DiskStreamRingBuffer,
                pcm_bytes,
                duration_ms,
                ram_reserved_bytes: ring_plan.capacity_bytes,
                ring_buffer: Some(ring_plan),
                reason_zh: String::from("为高优先级片段腾出内存，已降级为磁盘流式环形缓冲"),
                demoted_from_ram: true,
                evicted_clips: Vec::new(),
            };
            self.decisions.insert(clip_id.clone(), updated);

            needed_global = needed_global.saturating_sub(freed_delta);
            if same_track {
                needed_track = needed_track.saturating_sub(freed_delta);
            }
            evicted.push(clip_id);
        }
        Ok(evicted)
    }

    pub fn remove_clip(
        &mut self,
        clip_id: &str,
    ) -> Result<ClipAllocationDecision, ClipRamDiskError> {
        let decision =
            self.decisions
                .remove(clip_id)
                .ok_or_else(|| ClipRamDiskError::ClipNotFound {
                    clip_id: clip_id.to_owned(),
                })?;
        self.clips.remove(clip_id);
        self.pinned_ids.remove(clip_id);
        self.global_ram_bytes = self
            .global_ram_bytes
            .saturating_sub(decision.ram_reserved_bytes);
        if let Some(track_total) = self.track_ram_bytes.get_mut(&decision.track_id) {
            *track_total = track_total.saturating_sub(decision.ram_reserved_bytes);
            if *track_total == 0 {
                self.track_ram_bytes.remove(&decision.track_id);
            }
        }
        if let Some(ref rb) = decision.ring_buffer {
            self.total_stream_bps = self.total_stream_bps.saturating_sub(rb.required_stream_bps);
        }
        Ok(decision)
    }

    pub fn get_decision(&self, clip_id: &str) -> Option<&ClipAllocationDecision> {
        self.decisions.get(clip_id)
    }

    pub fn evaluate_stream_health(
        &self,
        clip_id: &str,
        buffered_bytes: u64,
    ) -> Result<RingBufferHealth, ClipRamDiskError> {
        let decision =
            self.decisions
                .get(clip_id)
                .ok_or_else(|| ClipRamDiskError::ClipNotFound {
                    clip_id: clip_id.to_owned(),
                })?;
        match &decision.ring_buffer {
            Some(rb) => Ok(rb.evaluate_health(buffered_bytes)),
            None => Ok(RingBufferHealth::Healthy),
        }
    }

    pub fn summary(&self) -> ArbitrationSummary {
        let mut ram_clip_count = 0usize;
        let mut disk_stream_clip_count = 0usize;
        let mut total_ring_buffer_bytes = 0u64;
        let mut demoted_clip_ids = BTreeSet::new();

        for (clip_id, decision) in &self.decisions {
            match decision.mode {
                ClipLoadMode::RamFullPreload => ram_clip_count += 1,
                ClipLoadMode::DiskStreamRingBuffer => {
                    disk_stream_clip_count += 1;
                    if let Some(ref rb) = decision.ring_buffer {
                        total_ring_buffer_bytes =
                            total_ring_buffer_bytes.saturating_add(rb.capacity_bytes);
                    }
                }
            }
            if decision.demoted_from_ram {
                demoted_clip_ids.insert(clip_id.clone());
            }
        }

        let effective_global = self.thresholds.effective_global_budget_bytes();
        let ram_utilization_permille = if effective_global == 0 {
            0
        } else {
            let scaled = self.global_ram_bytes.saturating_mul(1_000) / effective_global;
            match u16::try_from(scaled.min(1_000)) {
                Ok(value) => value,
                Err(_) => 1_000,
            }
        };

        ArbitrationSummary {
            total_clips: self.decisions.len(),
            ram_clip_count,
            disk_stream_clip_count,
            total_ram_reserved_bytes: self.global_ram_bytes,
            total_ring_buffer_bytes,
            total_stream_bandwidth_bps: self.total_stream_bps,
            effective_global_budget_bytes: effective_global,
            ram_utilization_permille,
            track_ram_usage: self.track_ram_bytes.clone(),
            demoted_clip_ids,
            pinned_clip_ids: self.pinned_ids.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
