use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipResidencyMode {
    RamResident,
    HybridHeadPlusStream,
    DiskStreamOnly,
    UnloadedCold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipTier {
    ActivePlaying,
    ArmedNextScene,
    QueuedFollowAction,
    HotStandby,
    ColdArchive,
}

impl ClipTier {
    fn rank(self) -> u8 {
        match self {
            Self::ActivePlaying => 0,
            Self::ArmedNextScene => 1,
            Self::QueuedFollowAction => 2,
            Self::HotStandby => 3,
            Self::ColdArchive => 4,
        }
    }

    fn as_tag(self) -> u8 {
        self.rank()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BudgetPressureLevel {
    Normal,
    Elevated,
    Critical,
    Emergency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThrashDegradeStage {
    Healthy,
    ThrottlePrefetch,
    ShrinkStandbyHead,
    DemoteColdToStream,
    EmergencyDropNonActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchReadiness {
    SeamlessReady,
    WaitForHeadBuffer,
    FallbackCrossfadeStream,
    BlockedInsufficientIo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchTriggerAction {
    SwitchImmediate,
    QuantizedSeamless,
    DeferWithPrewarm,
    FallbackRamTailCrossfade,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreloadBudgetError {
    InvalidConfig(String),
    InvalidClipProfile(String),
    ClipNotFound(String),
    DuplicateClipId(String),
    ArithmeticOverflow(String),
}

impl fmt::Display for PreloadBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "预载预算配置无效：{msg}"),
            Self::InvalidClipProfile(msg) => write!(f, "演出片段画像无效：{msg}"),
            Self::ClipNotFound(id) => write!(f, "未找到演出片段：{id}"),
            Self::DuplicateClipId(id) => write!(f, "演出片段标识重复：{id}"),
            Self::ArithmeticOverflow(msg) => write!(f, "预算计算溢出：{msg}"),
        }
    }
}

impl Error for PreloadBudgetError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadBudgetConfig {
    pub total_ram_budget_bytes: u64,
    pub reserved_engine_bytes: u64,
    pub max_disk_bandwidth_bps: u64,
    pub disk_safety_margin_permille: u16,
    pub head_buffer_ms: u32,
    pub stream_chunk_bytes: u64,
    pub thrash_fault_rate_elevated: u32,
    pub thrash_fault_rate_critical: u32,
    pub thrash_fault_rate_emergency: u32,
    pub elevated_ram_permille: u16,
    pub critical_ram_permille: u16,
    pub emergency_ram_permille: u16,
    pub min_crossfade_ms: u32,
}

impl Default for PreloadBudgetConfig {
    fn default() -> Self {
        Self {
            total_ram_budget_bytes: 512 * 1024 * 1024,
            reserved_engine_bytes: 64 * 1024 * 1024,
            max_disk_bandwidth_bps: 120 * 1024 * 1024,
            disk_safety_margin_permille: 200,
            head_buffer_ms: 250,
            stream_chunk_bytes: 64 * 1024,
            thrash_fault_rate_elevated: 32,
            thrash_fault_rate_critical: 128,
            thrash_fault_rate_emergency: 256,
            elevated_ram_permille: 750,
            critical_ram_permille: 880,
            emergency_ram_permille: 950,
            min_crossfade_ms: 15,
        }
    }
}

impl PreloadBudgetConfig {
    pub fn validate(&self) -> Result<(), PreloadBudgetError> {
        if self.total_ram_budget_bytes == 0 {
            return Err(PreloadBudgetError::InvalidConfig(
                "总内存预算必须大于零".to_string(),
            ));
        }
        if self.reserved_engine_bytes >= self.total_ram_budget_bytes {
            return Err(PreloadBudgetError::InvalidConfig(
                "引擎保留内存必须小于总内存预算".to_string(),
            ));
        }
        if self.max_disk_bandwidth_bps == 0 {
            return Err(PreloadBudgetError::InvalidConfig(
                "磁盘最大带宽必须大于零".to_string(),
            ));
        }
        if self.disk_safety_margin_permille > 500 {
            return Err(PreloadBudgetError::InvalidConfig(
                "磁盘安全余量不得超过千分之五百".to_string(),
            ));
        }
        if self.head_buffer_ms < 20 {
            return Err(PreloadBudgetError::InvalidConfig(
                "流式头部预读缓冲时长不得少于二十毫秒".to_string(),
            ));
        }
        if self.stream_chunk_bytes < 4096 || !self.stream_chunk_bytes.is_power_of_two() {
            return Err(PreloadBudgetError::InvalidConfig(
                "流式分块大小必须至少为四千零九十六字节且为二的幂".to_string(),
            ));
        }
        if !(self.thrash_fault_rate_elevated < self.thrash_fault_rate_critical
            && self.thrash_fault_rate_critical < self.thrash_fault_rate_emergency)
        {
            return Err(PreloadBudgetError::InvalidConfig(
                "缺页抖动阈值必须满足轻度小于严重小于紧急".to_string(),
            ));
        }
        if !(self.elevated_ram_permille < self.critical_ram_permille
            && self.critical_ram_permille < self.emergency_ram_permille
            && self.emergency_ram_permille <= 1000)
        {
            return Err(PreloadBudgetError::InvalidConfig(
                "内存水位阈值必须递增且不超过千分之千".to_string(),
            ));
        }
        if self.min_crossfade_ms == 0 || self.min_crossfade_ms > 500 {
            return Err(PreloadBudgetError::InvalidConfig(
                "最小无缝交叉淡化时长须在一至五百毫秒之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn usable_ram_bytes(&self) -> u64 {
        self.total_ram_budget_bytes
            .saturating_sub(self.reserved_engine_bytes)
    }

    pub fn usable_disk_bps(&self) -> u64 {
        let keep_permille = 1000u64.saturating_sub(u64::from(self.disk_safety_margin_permille));
        u64::try_from((u128::from(self.max_disk_bandwidth_bps) * u128::from(keep_permille)) / 1000)
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipAudioProfile {
    pub clip_id: String,
    pub scene_index: u32,
    pub track_index: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bytes_per_sample: u16,
    pub duration_ms: u64,
    pub tier: ClipTier,
    pub pinned_ram: bool,
    pub loop_enabled: bool,
    pub last_triggered_ms: u64,
    pub estimated_trigger_weight: u16,
}

impl ClipAudioProfile {
    pub fn validate(&self) -> Result<(), PreloadBudgetError> {
        if self.clip_id.trim().is_empty() {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "片段标识不能为空".to_string(),
            ));
        }
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "采样率须在八千至三十八万四千赫兹之间".to_string(),
            ));
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "声道数须在一至六十四之间".to_string(),
            ));
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4) {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "每采样字节数仅支持二、三或四字节".to_string(),
            ));
        }
        if self.duration_ms == 0 {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "片段时长必须大于零毫秒".to_string(),
            ));
        }
        if self.estimated_trigger_weight > 1000 {
            return Err(PreloadBudgetError::InvalidClipProfile(
                "预计触发权重不得超过一千".to_string(),
            ));
        }
        let _ = self.total_pcm_bytes()?;
        Ok(())
    }

    pub fn byte_rate_bps(&self) -> Result<u64, PreloadBudgetError> {
        let rate = u128::from(self.sample_rate_hz)
            .checked_mul(u128::from(self.channels))
            .and_then(|v| v.checked_mul(u128::from(self.bytes_per_sample)))
            .ok_or_else(|| {
                PreloadBudgetError::ArithmeticOverflow("计算字节速率时发生溢出".to_string())
            })?;
        u64::try_from(rate).map_err(|_| {
            PreloadBudgetError::ArithmeticOverflow("字节速率超出六十四位整数范围".to_string())
        })
    }

    pub fn total_pcm_bytes(&self) -> Result<u64, PreloadBudgetError> {
        let bps = u128::from(self.byte_rate_bps()?);
        let bytes = bps
            .checked_mul(u128::from(self.duration_ms))
            .ok_or_else(|| {
                PreloadBudgetError::ArithmeticOverflow("计算片段总字节数时发生溢出".to_string())
            })?
            / 1000;
        u64::try_from(bytes.max(1)).map_err(|_| {
            PreloadBudgetError::ArithmeticOverflow("片段总字节数超出六十四位整数范围".to_string())
        })
    }

    pub fn head_buffer_bytes(
        &self,
        head_buffer_ms: u32,
        chunk_bytes: u64,
    ) -> Result<u64, PreloadBudgetError> {
        let total = self.total_pcm_bytes()?;
        let bps = u128::from(self.byte_rate_bps()?);
        let raw_head = bps
            .checked_mul(u128::from(head_buffer_ms))
            .ok_or_else(|| {
                PreloadBudgetError::ArithmeticOverflow("计算头部预读字节数时发生溢出".to_string())
            })?
            .div_ceil(1000);
        let raw_u64 = u64::try_from(raw_head).map_err(|_| {
            PreloadBudgetError::ArithmeticOverflow("头部预读字节数超出六十四位整数范围".to_string())
        })?;
        let aligned = align_up_chunk(raw_u64.max(1), chunk_bytes);
        Ok(aligned.min(total))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationEntry {
    pub clip_id: String,
    pub tier: ClipTier,
    pub mode: ClipResidencyMode,
    pub allocated_ram_bytes: u64,
    pub reserved_disk_bps: u64,
    pub head_buffer_ready_bytes: u64,
    pub pinned: bool,
    pub eviction_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAllocationPlan {
    pub usable_ram_bytes: u64,
    pub used_ram_bytes: u64,
    pub usable_disk_bps: u64,
    pub used_disk_bps: u64,
    pub ram_pressure: BudgetPressureLevel,
    pub io_pressure: BudgetPressureLevel,
    pub entries: BTreeMap<String, AllocationEntry>,
    pub ram_resident_clips: BTreeSet<String>,
    pub hybrid_clips: BTreeSet<String>,
    pub disk_stream_clips: BTreeSet<String>,
    pub unloaded_clips: BTreeSet<String>,
    pub over_committed_pinned_bytes: u64,
    pub plan_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrashTelemetry {
    pub page_faults_per_sec: u32,
    pub disk_read_latency_ms: u32,
    pub stream_underrun_count: u32,
    pub active_ram_used_bytes: u64,
    pub active_disk_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegradeDecision {
    pub stage: ThrashDegradeStage,
    pub prefetch_scale_permille: u16,
    pub head_buffer_scale_permille: u16,
    pub demoted_clips: BTreeSet<String>,
    pub dropped_clips: BTreeSet<String>,
    pub preserved_active_clips: BTreeSet<String>,
    pub estimated_ram_freed_bytes: u64,
    pub estimated_disk_freed_bps: u64,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessSwitchRequest {
    pub outgoing_clip_id: Option<String>,
    pub incoming_clip_id: String,
    pub time_to_boundary_ms: u32,
    pub buffered_head_bytes: u64,
    pub estimated_disk_startup_ms: u32,
    pub quantized_launch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessSwitchPlan {
    pub readiness: SwitchReadiness,
    pub action: SwitchTriggerAction,
    pub required_head_bytes: u64,
    pub missing_head_bytes: u64,
    pub prewarm_deadline_ms: u32,
    pub crossfade_ms: u32,
    pub allow_zero_glitch_switch: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct PreloadBudgetEngine {
    config: PreloadBudgetConfig,
    clips: BTreeMap<String, ClipAudioProfile>,
}

impl PreloadBudgetEngine {
    pub fn new(config: PreloadBudgetConfig) -> Result<Self, PreloadBudgetError> {
        config.validate()?;
        Ok(Self {
            config,
            clips: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &PreloadBudgetConfig {
        &self.config
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn register_clip(&mut self, profile: ClipAudioProfile) -> Result<(), PreloadBudgetError> {
        profile.validate()?;
        if self.clips.contains_key(&profile.clip_id) {
            return Err(PreloadBudgetError::DuplicateClipId(profile.clip_id));
        }
        self.clips.insert(profile.clip_id.clone(), profile);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: &str) -> Result<ClipAudioProfile, PreloadBudgetError> {
        self.clips
            .remove(clip_id)
            .ok_or_else(|| PreloadBudgetError::ClipNotFound(clip_id.to_string()))
    }

    pub fn update_tier(
        &mut self,
        clip_id: &str,
        tier: ClipTier,
        last_triggered_ms: u64,
    ) -> Result<(), PreloadBudgetError> {
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PreloadBudgetError::ClipNotFound(clip_id.to_string()))?;
        clip.tier = tier;
        clip.last_triggered_ms = last_triggered_ms;
        Ok(())
    }

    pub fn compute_allocation_plan(&self) -> Result<BudgetAllocationPlan, PreloadBudgetError> {
        let usable_ram = self.config.usable_ram_bytes();
        let usable_disk = self.config.usable_disk_bps();
        let mut remaining_ram = usable_ram;
        let mut remaining_disk = usable_disk;
        let mut used_ram = 0u64;
        let mut used_disk = 0u64;
        let mut over_committed_pinned = 0u64;

        let mut ordered: Vec<&ClipAudioProfile> = self.clips.values().collect();
        ordered.sort_by(|a, b| {
            b.pinned_ram
                .cmp(&a.pinned_ram)
                .then_with(|| a.tier.rank().cmp(&b.tier.rank()))
                .then_with(|| b.estimated_trigger_weight.cmp(&a.estimated_trigger_weight))
                .then_with(|| b.last_triggered_ms.cmp(&a.last_triggered_ms))
                .then_with(|| a.clip_id.cmp(&b.clip_id))
        });

        let mut entries = BTreeMap::new();
        let mut ram_resident_clips = BTreeSet::new();
        let mut hybrid_clips = BTreeSet::new();
        let mut disk_stream_clips = BTreeSet::new();
        let mut unloaded_clips = BTreeSet::new();

        for clip in ordered {
            let total_bytes = clip.total_pcm_bytes()?;
            let bps = clip.byte_rate_bps()?;
            let head_bytes =
                clip.head_buffer_bytes(self.config.head_buffer_ms, self.config.stream_chunk_bytes)?;

            let entry = if clip.pinned_ram {
                if total_bytes <= remaining_ram {
                    remaining_ram = remaining_ram.saturating_sub(total_bytes);
                } else {
                    over_committed_pinned =
                        over_committed_pinned.saturating_add(total_bytes - remaining_ram);
                    remaining_ram = 0;
                }
                used_ram = used_ram.saturating_add(total_bytes);
                ram_resident_clips.insert(clip.clip_id.clone());
                AllocationEntry {
                    clip_id: clip.clip_id.clone(),
                    tier: clip.tier,
                    mode: ClipResidencyMode::RamResident,
                    allocated_ram_bytes: total_bytes,
                    reserved_disk_bps: 0,
                    head_buffer_ready_bytes: total_bytes,
                    pinned: true,
                    eviction_reason: None,
                }
            } else {
                match clip.tier {
                    ClipTier::ActivePlaying | ClipTier::ArmedNextScene => {
                        if total_bytes <= remaining_ram {
                            remaining_ram = remaining_ram.saturating_sub(total_bytes);
                            used_ram = used_ram.saturating_add(total_bytes);
                            ram_resident_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::RamResident,
                                allocated_ram_bytes: total_bytes,
                                reserved_disk_bps: 0,
                                head_buffer_ready_bytes: total_bytes,
                                pinned: false,
                                eviction_reason: None,
                            }
                        } else if head_bytes <= remaining_ram && bps <= remaining_disk {
                            remaining_ram = remaining_ram.saturating_sub(head_bytes);
                            remaining_disk = remaining_disk.saturating_sub(bps);
                            used_ram = used_ram.saturating_add(head_bytes);
                            used_disk = used_disk.saturating_add(bps);
                            hybrid_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::HybridHeadPlusStream,
                                allocated_ram_bytes: head_bytes,
                                reserved_disk_bps: bps,
                                head_buffer_ready_bytes: head_bytes,
                                pinned: false,
                                eviction_reason: Some("内存余量不足已转为头缓冲加流式".to_string()),
                            }
                        } else if bps <= remaining_disk {
                            remaining_disk = remaining_disk.saturating_sub(bps);
                            used_disk = used_disk.saturating_add(bps);
                            disk_stream_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::DiskStreamOnly,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: bps,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: Some("头缓冲预算不足已降级为纯流式".to_string()),
                            }
                        } else {
                            unloaded_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::UnloadedCold,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: 0,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: Some("内存与磁盘带宽均已耗尽".to_string()),
                            }
                        }
                    }
                    ClipTier::QueuedFollowAction | ClipTier::HotStandby => {
                        let prefer_ram_small = total_bytes <= head_bytes.saturating_mul(2);
                        if prefer_ram_small && total_bytes <= remaining_ram {
                            remaining_ram = remaining_ram.saturating_sub(total_bytes);
                            used_ram = used_ram.saturating_add(total_bytes);
                            ram_resident_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::RamResident,
                                allocated_ram_bytes: total_bytes,
                                reserved_disk_bps: 0,
                                head_buffer_ready_bytes: total_bytes,
                                pinned: false,
                                eviction_reason: None,
                            }
                        } else if head_bytes <= remaining_ram && bps <= remaining_disk {
                            remaining_ram = remaining_ram.saturating_sub(head_bytes);
                            remaining_disk = remaining_disk.saturating_sub(bps);
                            used_ram = used_ram.saturating_add(head_bytes);
                            used_disk = used_disk.saturating_add(bps);
                            hybrid_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::HybridHeadPlusStream,
                                allocated_ram_bytes: head_bytes,
                                reserved_disk_bps: bps,
                                head_buffer_ready_bytes: head_bytes,
                                pinned: false,
                                eviction_reason: None,
                            }
                        } else if bps <= remaining_disk {
                            remaining_disk = remaining_disk.saturating_sub(bps);
                            used_disk = used_disk.saturating_add(bps);
                            disk_stream_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::DiskStreamOnly,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: bps,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: Some("待命片段降级为纯磁盘流式".to_string()),
                            }
                        } else {
                            unloaded_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::UnloadedCold,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: 0,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: Some("待命预算不足保持冷卸载".to_string()),
                            }
                        }
                    }
                    ClipTier::ColdArchive => {
                        if bps <= remaining_disk {
                            remaining_disk = remaining_disk.saturating_sub(bps);
                            used_disk = used_disk.saturating_add(bps);
                            disk_stream_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::DiskStreamOnly,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: bps,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: None,
                            }
                        } else {
                            unloaded_clips.insert(clip.clip_id.clone());
                            AllocationEntry {
                                clip_id: clip.clip_id.clone(),
                                tier: clip.tier,
                                mode: ClipResidencyMode::UnloadedCold,
                                allocated_ram_bytes: 0,
                                reserved_disk_bps: 0,
                                head_buffer_ready_bytes: 0,
                                pinned: false,
                                eviction_reason: Some("归档片段等待按需预载".to_string()),
                            }
                        }
                    }
                }
            };

            entries.insert(entry.clip_id.clone(), entry);
        }

        let ram_pressure = classify_pressure(
            used_ram,
            usable_ram,
            self.config.elevated_ram_permille,
            self.config.critical_ram_permille,
            self.config.emergency_ram_permille,
        );
        let io_pressure = classify_pressure(
            used_disk,
            usable_disk,
            self.config.elevated_ram_permille,
            self.config.critical_ram_permille,
            self.config.emergency_ram_permille,
        );
        let plan_fingerprint = compute_plan_fingerprint(&entries, used_ram, used_disk);

        Ok(BudgetAllocationPlan {
            usable_ram_bytes: usable_ram,
            used_ram_bytes: used_ram,
            usable_disk_bps: usable_disk,
            used_disk_bps: used_disk,
            ram_pressure,
            io_pressure,
            entries,
            ram_resident_clips,
            hybrid_clips,
            disk_stream_clips,
            unloaded_clips,
            over_committed_pinned_bytes: over_committed_pinned,
            plan_fingerprint,
        })
    }

    pub fn evaluate_thrash_degrade(
        &self,
        plan: &BudgetAllocationPlan,
        telemetry: &ThrashTelemetry,
    ) -> DegradeDecision {
        let stage = classify_thrash_stage(&self.config, plan, telemetry);
        let mut preserved_active_clips = BTreeSet::new();
        let mut demoted_clips = BTreeSet::new();
        let mut dropped_clips = BTreeSet::new();
        let mut estimated_ram_freed_bytes = 0u64;
        let mut estimated_disk_freed_bps = 0u64;

        for (id, entry) in &plan.entries {
            if entry.tier == ClipTier::ActivePlaying || entry.pinned {
                preserved_active_clips.insert(id.clone());
                continue;
            }
            match stage {
                ThrashDegradeStage::Healthy | ThrashDegradeStage::ThrottlePrefetch => {}
                ThrashDegradeStage::ShrinkStandbyHead => {
                    if matches!(entry.tier, ClipTier::HotStandby | ClipTier::ColdArchive)
                        && entry.mode == ClipResidencyMode::HybridHeadPlusStream
                    {
                        estimated_ram_freed_bytes =
                            estimated_ram_freed_bytes.saturating_add(entry.allocated_ram_bytes / 2);
                    }
                }
                ThrashDegradeStage::DemoteColdToStream => {
                    if entry.tier == ClipTier::ColdArchive
                        && matches!(
                            entry.mode,
                            ClipResidencyMode::RamResident
                                | ClipResidencyMode::HybridHeadPlusStream
                        )
                    {
                        demoted_clips.insert(id.clone());
                        estimated_ram_freed_bytes =
                            estimated_ram_freed_bytes.saturating_add(entry.allocated_ram_bytes);
                    } else if entry.tier == ClipTier::HotStandby
                        && entry.mode == ClipResidencyMode::RamResident
                    {
                        demoted_clips.insert(id.clone());
                        estimated_ram_freed_bytes =
                            estimated_ram_freed_bytes.saturating_add(entry.allocated_ram_bytes / 2);
                    }
                }
                ThrashDegradeStage::EmergencyDropNonActive => {
                    if matches!(entry.tier, ClipTier::HotStandby | ClipTier::ColdArchive)
                        && entry.mode != ClipResidencyMode::UnloadedCold
                    {
                        dropped_clips.insert(id.clone());
                        estimated_ram_freed_bytes =
                            estimated_ram_freed_bytes.saturating_add(entry.allocated_ram_bytes);
                        estimated_disk_freed_bps =
                            estimated_disk_freed_bps.saturating_add(entry.reserved_disk_bps);
                    } else if entry.tier == ClipTier::QueuedFollowAction
                        && entry.mode == ClipResidencyMode::RamResident
                    {
                        demoted_clips.insert(id.clone());
                        estimated_ram_freed_bytes =
                            estimated_ram_freed_bytes.saturating_add(entry.allocated_ram_bytes / 2);
                    }
                }
            }
        }

        let (prefetch_scale_permille, head_buffer_scale_permille, rationale) = match stage {
            ThrashDegradeStage::Healthy => {
                (1000, 1000, "运行平稳，维持全额预读与头部缓冲".to_string())
            }
            ThrashDegradeStage::ThrottlePrefetch => (
                700,
                1000,
                "检测到轻度缺页或延迟上升，将预读速率下调至七成".to_string(),
            ),
            ThrashDegradeStage::ShrinkStandbyHead => (
                500,
                500,
                "压力升高，收缩待命与归档片段的头部预读缓冲".to_string(),
            ),
            ThrashDegradeStage::DemoteColdToStream => (
                350,
                400,
                "严重缺页抖动，降级非活跃冷片段为流式读取并保护在播轨".to_string(),
            ),
            ThrashDegradeStage::EmergencyDropNonActive => (
                200,
                250,
                "紧急内存或抖动告警，卸载全部非关键待命与归档片段".to_string(),
            ),
        };

        DegradeDecision {
            stage,
            prefetch_scale_permille,
            head_buffer_scale_permille,
            demoted_clips,
            dropped_clips,
            preserved_active_clips,
            estimated_ram_freed_bytes,
            estimated_disk_freed_bps,
            rationale,
        }
    }

    pub fn plan_seamless_switch(
        &self,
        plan: &BudgetAllocationPlan,
        telemetry: &ThrashTelemetry,
        req: &SeamlessSwitchRequest,
    ) -> Result<SeamlessSwitchPlan, PreloadBudgetError> {
        let incoming = self
            .clips
            .get(&req.incoming_clip_id)
            .ok_or_else(|| PreloadBudgetError::ClipNotFound(req.incoming_clip_id.clone()))?;
        let entry = plan
            .entries
            .get(&req.incoming_clip_id)
            .ok_or_else(|| PreloadBudgetError::ClipNotFound(req.incoming_clip_id.clone()))?;

        let required_head_bytes = match entry.mode {
            ClipResidencyMode::RamResident => incoming.total_pcm_bytes()?,
            ClipResidencyMode::HybridHeadPlusStream
            | ClipResidencyMode::DiskStreamOnly
            | ClipResidencyMode::UnloadedCold => incoming
                .head_buffer_bytes(self.config.head_buffer_ms, self.config.stream_chunk_bytes)?,
        };

        let effective_buffered = req.buffered_head_bytes.max(entry.head_buffer_ready_bytes);
        let missing_head_bytes = required_head_bytes.saturating_sub(effective_buffered);
        let stage = classify_thrash_stage(&self.config, plan, telemetry);

        let outgoing_ready = req
            .outgoing_clip_id
            .as_ref()
            .and_then(|id| plan.entries.get(id))
            .is_some_and(|e| e.mode == ClipResidencyMode::RamResident);

        if entry.mode == ClipResidencyMode::RamResident && missing_head_bytes == 0 {
            let action = if req.quantized_launch {
                SwitchTriggerAction::QuantizedSeamless
            } else {
                SwitchTriggerAction::SwitchImmediate
            };
            return Ok(SeamlessSwitchPlan {
                readiness: SwitchReadiness::SeamlessReady,
                action,
                required_head_bytes,
                missing_head_bytes: 0,
                prewarm_deadline_ms: 0,
                crossfade_ms: self.config.min_crossfade_ms,
                allow_zero_glitch_switch: true,
                message: "目标片段已全量常驻内存，可执行零毛刺无缝切换".to_string(),
            });
        }

        if entry.mode == ClipResidencyMode::HybridHeadPlusStream && missing_head_bytes == 0 {
            let healthy_io = stage != ThrashDegradeStage::EmergencyDropNonActive;
            if healthy_io {
                let action = if req.quantized_launch {
                    SwitchTriggerAction::QuantizedSeamless
                } else {
                    SwitchTriggerAction::SwitchImmediate
                };
                return Ok(SeamlessSwitchPlan {
                    readiness: SwitchReadiness::SeamlessReady,
                    action,
                    required_head_bytes,
                    missing_head_bytes: 0,
                    prewarm_deadline_ms: 0,
                    crossfade_ms: self.config.min_crossfade_ms,
                    allow_zero_glitch_switch: true,
                    message: "目标片段头部缓冲就绪，可无缝切换并衔接磁盘流式".to_string(),
                });
            }
        }

        if req.time_to_boundary_ms >= req.estimated_disk_startup_ms
            && stage != ThrashDegradeStage::EmergencyDropNonActive
        {
            let prewarm_deadline_ms = req
                .time_to_boundary_ms
                .saturating_sub(req.estimated_disk_startup_ms);
            return Ok(SeamlessSwitchPlan {
                readiness: SwitchReadiness::WaitForHeadBuffer,
                action: SwitchTriggerAction::DeferWithPrewarm,
                required_head_bytes,
                missing_head_bytes,
                prewarm_deadline_ms,
                crossfade_ms: self.config.min_crossfade_ms.saturating_mul(2),
                allow_zero_glitch_switch: true,
                message: "目标片段需在量化边界前完成头部预热后再无缝切入".to_string(),
            });
        }

        if outgoing_ready || entry.mode != ClipResidencyMode::UnloadedCold {
            return Ok(SeamlessSwitchPlan {
                readiness: SwitchReadiness::FallbackCrossfadeStream,
                action: SwitchTriggerAction::FallbackRamTailCrossfade,
                required_head_bytes,
                missing_head_bytes,
                prewarm_deadline_ms: 0,
                crossfade_ms: self.config.min_crossfade_ms.saturating_mul(4),
                allow_zero_glitch_switch: false,
                message: "预热时间不足或磁盘处于高抖动，启用延展交叉淡化降级切换".to_string(),
            });
        }

        Ok(SeamlessSwitchPlan {
            readiness: SwitchReadiness::BlockedInsufficientIo,
            action: SwitchTriggerAction::DeferWithPrewarm,
            required_head_bytes,
            missing_head_bytes,
            prewarm_deadline_ms: req.estimated_disk_startup_ms,
            crossfade_ms: self.config.min_crossfade_ms.saturating_mul(4),
            allow_zero_glitch_switch: false,
            message: "目标片段未加载且当前带宽受限，暂缓切换并优先预热".to_string(),
        })
    }
}

fn align_up_chunk(value: u64, chunk: u64) -> u64 {
    if chunk == 0 {
        return value;
    }
    let rem = value % chunk;
    if rem == 0 {
        value
    } else {
        value.saturating_add(chunk - rem)
    }
}

fn classify_pressure(
    used: u64,
    usable: u64,
    elevated_permille: u16,
    critical_permille: u16,
    emergency_permille: u16,
) -> BudgetPressureLevel {
    if usable == 0 {
        return if used == 0 {
            BudgetPressureLevel::Normal
        } else {
            BudgetPressureLevel::Emergency
        };
    }
    let ratio_permille = u128::from(used).saturating_mul(1000) / u128::from(usable);
    if ratio_permille >= u128::from(emergency_permille) {
        BudgetPressureLevel::Emergency
    } else if ratio_permille >= u128::from(critical_permille) {
        BudgetPressureLevel::Critical
    } else if ratio_permille >= u128::from(elevated_permille) {
        BudgetPressureLevel::Elevated
    } else {
        BudgetPressureLevel::Normal
    }
}

fn classify_thrash_stage(
    config: &PreloadBudgetConfig,
    plan: &BudgetAllocationPlan,
    telemetry: &ThrashTelemetry,
) -> ThrashDegradeStage {
    let ram_level = classify_pressure(
        telemetry.active_ram_used_bytes.max(plan.used_ram_bytes),
        plan.usable_ram_bytes,
        config.elevated_ram_permille,
        config.critical_ram_permille,
        config.emergency_ram_permille,
    );
    let faults = telemetry.page_faults_per_sec;
    let underruns = telemetry.stream_underrun_count;
    let latency = telemetry.disk_read_latency_ms;

    if faults >= config.thrash_fault_rate_emergency
        || ram_level == BudgetPressureLevel::Emergency
        || underruns >= 4
        || latency >= 150
    {
        ThrashDegradeStage::EmergencyDropNonActive
    } else if faults >= config.thrash_fault_rate_critical
        || ram_level == BudgetPressureLevel::Critical
        || underruns >= 2
        || latency >= 80
    {
        ThrashDegradeStage::DemoteColdToStream
    } else if ram_level == BudgetPressureLevel::Elevated || latency >= 45 {
        ThrashDegradeStage::ShrinkStandbyHead
    } else if faults >= config.thrash_fault_rate_elevated || underruns >= 1 {
        ThrashDegradeStage::ThrottlePrefetch
    } else {
        ThrashDegradeStage::Healthy
    }
}

fn compute_plan_fingerprint(
    entries: &BTreeMap<String, AllocationEntry>,
    used_ram: u64,
    used_disk: u64,
) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x100000001b3u64);
        }
    };
    mix(&used_ram.to_le_bytes());
    mix(&used_disk.to_le_bytes());
    for (id, entry) in entries {
        mix(id.as_bytes());
        mix(&[entry.tier.as_tag()]);
        mix(&[match entry.mode {
            ClipResidencyMode::RamResident => 1,
            ClipResidencyMode::HybridHeadPlusStream => 2,
            ClipResidencyMode::DiskStreamOnly => 3,
            ClipResidencyMode::UnloadedCold => 4,
        }]);
        mix(&entry.allocated_ram_bytes.to_le_bytes());
        mix(&entry.reserved_disk_bps.to_le_bytes());
        mix(&[u8::from(entry.pinned)]);
    }
    hash
}

#[cfg(test)]
mod tests;
