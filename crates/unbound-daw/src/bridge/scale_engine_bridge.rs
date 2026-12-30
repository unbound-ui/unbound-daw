use std::collections::BTreeMap;

use thiserror::Error;
use unbound_daw_core::disk_stream_cache::WatermarkLevel;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::offline_bounce_queue::{
    BounceDeterminismProof, BounceJobPriority, BounceJobSpec, BounceJobStatus, BounceQueueError,
    BounceQueueMetrics, OfflineBounceQueue, OfflineBounceQueuePort, ProjectLoadStage,
};
use unbound_daw_core::track_freeze_orchestrator::{
    FreezeInvalidationReason, FreezeOrchestratorError, FreezePlanReport, FreezeScopeMode,
    FreezeTargetSpec, TrackFreezeLedger, TrackFreezeOrchestrator, TrackFreezeOrchestratorPort,
    UnfreezeRestorePlan, load_project_freeze_ledger,
};
use unbound_daw_dsp::realtime_load_shedder::{
    LoadShedderConfig, LoadShedderSnapshot, LoadShedderTelemetryPort, MAX_PROFILER_TRACKS,
    RealtimeLoadShedder, ShedTier, TrackCpuHotspot,
};

use crate::views::bounce_queue_console_ui::{BounceQueueConsoleState, BounceQueueRowItem};
use crate::views::project_health_heatmap_ui::{
    DoctorHealthBadge, HeatmapTrackCell, ProjectHealthHeatmapState,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SCALE_ENGINE_MAX_TRACKS: usize = MAX_PROFILER_TRACKS;
const DEFAULT_STREAM_CACHE_HARD_MB: f32 = 256.0;
const SOFT_WATERMARK_RATIO: f32 = 0.75;
const HARD_WATERMARK_RATIO: f32 = 0.92;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScaleEngineBridgeError {
    #[error("冻结编排失败：{0}")]
    Freeze(#[from] FreezeOrchestratorError),
    #[error("离线并轨队列操作失败：{0}")]
    Bounce(#[from] BounceQueueError),
    #[error("控制室离线旁路未开启，已拦截本次冻结或并轨操作")]
    ControlRoomBypassRequired,
    #[error("实时性能槽位 {slot} 超出 128 轨上限")]
    TrackSlotOutOfRange { slot: usize },
    #[error("轨道编号 {0} 无效")]
    InvalidTrackId(u64),
}

#[must_use]
pub const fn invalidation_reason_label_zh(reason: FreezeInvalidationReason) -> &'static str {
    match reason {
        FreezeInvalidationReason::UpToDate => "冻结有效",
        FreezeInvalidationReason::ClipEdited => "片段已变更需重冻",
        FreezeInvalidationReason::DspParamChanged => "效果链参数已变更",
        FreezeInvalidationReason::AutomationEdited => "自动化曲线已变更",
        FreezeInvalidationReason::SampleRateMismatch => "采样率不匹配",
        FreezeInvalidationReason::AssetMissingOrCorrupt => "冻结资产缺失或校验失败",
    }
}

#[must_use]
pub const fn shed_tier_label_zh(tier: ShedTier) -> &'static str {
    match tier {
        ShedTier::Nominal => "运行正常",
        ShedTier::AdvisoryFreeze => "建议冻结热点轨",
        ShedTier::SuspendNonAudibleAnalysis => "暂停非听觉分析",
        ShedTier::BypassNonEssentialTails => "旁路非关键尾音",
        ShedTier::EmergencyAutoFreezeCandidate => "紧急保护模式",
    }
}

#[must_use]
pub const fn load_stage_label_zh(stage: ProjectLoadStage) -> &'static str {
    match stage {
        ProjectLoadStage::L0SkeletonMetadata => "工程骨架与轨道",
        ProjectLoadStage::L1ViewportPeakPyramids => "视口波形金字塔",
        ProjectLoadStage::L2BackgroundStreamPrefetch => "后台流式预读",
        ProjectLoadStage::ReadyInteractive => "已进入可交互就绪",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeSyncEntry {
    pub track_id: TrackId,
    pub scope: FreezeScopeMode,
    pub frozen: bool,
    pub invalidation: FreezeInvalidationReason,
    pub invalidated_label_zh: &'static str,
    pub bypassed_node_count: usize,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeSyncReport {
    pub total_tracks: usize,
    pub frozen_count: usize,
    pub stale_count: usize,
    pub entries: Vec<TrackFreezeSyncEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleBounceSubmitRequest {
    pub track_id: TrackId,
    pub priority: BounceJobPriority,
    pub label_zh: String,
    pub estimated_frames: u64,
    pub estimated_memory_bytes: usize,
    pub control_room_offline_bypass: bool,
    pub register_peak_pyramid: bool,
    pub register_stream_cache: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDiagnosticsSnapshot {
    pub shed_tier: ShedTier,
    pub tier_label_zh: &'static str,
    pub total_budget_us: f32,
    pub total_used_us: f32,
    pub cpu_load_pct: f32,
    pub xrun_risk_score: f32,
    pub active_track_count: u16,
    pub recovery_recommended: bool,
    pub top_hotspots: [TrackCpuHotspot; 16],
    pub doctor_badge: DoctorHealthBadge,
    pub queue_metrics: BounceQueueMetrics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleRecoveryReport {
    pub previous_tier: ShedTier,
    pub restored_tier: ShedTier,
    pub restored_track_count: usize,
    pub cancelled_pending_jobs: usize,
    pub status_message_zh: String,
}

#[derive(Debug, Clone)]
pub struct ScaleEngineBridge {
    orchestrator: TrackFreezeOrchestrator,
    bounce_queue: OfflineBounceQueue,
    load_shedder: RealtimeLoadShedder,
    load_shedder_config: LoadShedderConfig,
    last_watermark: WatermarkLevel,
    last_snapshot: LoadShedderSnapshot,
    freeze_states: BTreeMap<TrackId, TrackFreezeSyncEntry>,
    load_stage: ProjectLoadStage,
    l0_elapsed_ms: u32,
    l1_elapsed_ms: u32,
    l2_elapsed_ms: u32,
    stream_cache_used_mb: f32,
    stream_cache_hard_mb: f32,
}

impl ScaleEngineBridge {
    pub fn new(
        sample_rate_hz: u32,
        max_concurrent_bounce_jobs: usize,
        control_room_offline_bypass: bool,
    ) -> Result<Self, ScaleEngineBridgeError> {
        let orchestrator =
            TrackFreezeOrchestrator::new(sample_rate_hz, control_room_offline_bypass)?;
        let load_shedder_config = LoadShedderConfig::default();
        Ok(Self {
            orchestrator,
            bounce_queue: OfflineBounceQueue::new(max_concurrent_bounce_jobs),
            load_shedder: RealtimeLoadShedder::new(load_shedder_config),
            load_shedder_config,
            last_watermark: WatermarkLevel::Normal,
            last_snapshot: LoadShedderSnapshot::default(),
            freeze_states: BTreeMap::new(),
            load_stage: ProjectLoadStage::ReadyInteractive,
            l0_elapsed_ms: 0,
            l1_elapsed_ms: 0,
            l2_elapsed_ms: 0,
            stream_cache_used_mb: 0.0,
            stream_cache_hard_mb: DEFAULT_STREAM_CACHE_HARD_MB,
        })
    }

    #[must_use]
    pub fn with_load_shedder_config(mut self, config: LoadShedderConfig) -> Self {
        self.load_shedder_config = config;
        self.load_shedder = RealtimeLoadShedder::new(config);
        self
    }

    pub fn set_control_room_offline_bypass(&mut self, enabled: bool) {
        self.orchestrator.control_room_offline_bypass = enabled;
    }

    #[must_use]
    pub const fn watermark_level(&self) -> WatermarkLevel {
        self.last_watermark
    }

    pub fn set_stream_cache_usage(&mut self, used_mb: f32, hard_mb: f32) {
        let safe_hard = if hard_mb.is_finite() && hard_mb > 1.0 {
            hard_mb
        } else {
            DEFAULT_STREAM_CACHE_HARD_MB
        };
        let safe_used = if used_mb.is_finite() && used_mb >= 0.0 {
            used_mb
        } else {
            0.0
        };
        self.stream_cache_hard_mb = safe_hard;
        self.stream_cache_used_mb = safe_used;
        let ratio = safe_used / safe_hard;
        self.last_watermark = if ratio >= HARD_WATERMARK_RATIO {
            WatermarkLevel::HardLimitReached
        } else if ratio >= SOFT_WATERMARK_RATIO {
            WatermarkLevel::SoftExceeded
        } else {
            WatermarkLevel::Normal
        };
    }

    pub fn set_load_stage_timings(
        &mut self,
        stage: ProjectLoadStage,
        l0_ms: u32,
        l1_ms: u32,
        l2_ms: u32,
    ) {
        self.load_stage = stage;
        self.l0_elapsed_ms = l0_ms;
        self.l1_elapsed_ms = l1_ms;
        self.l2_elapsed_ms = l2_ms;
    }

    pub fn sync_freeze_states_from_project(&mut self, project: &Project) -> TrackFreezeSyncReport {
        let ledger = load_project_freeze_ledger(project);
        self.freeze_states.clear();

        let mut entries = Vec::with_capacity(project.tracks.len().min(SCALE_ENGINE_MAX_TRACKS));
        let mut frozen_count = 0usize;
        let mut stale_count = 0usize;

        for (slot, (&track_id, _track)) in project
            .tracks
            .iter()
            .take(SCALE_ENGINE_MAX_TRACKS)
            .enumerate()
        {
            if let Some(record) = ledger.get(track_id) {
                let reason = self.orchestrator.evaluate_invalidation(project, track_id);
                let is_valid = reason == FreezeInvalidationReason::UpToDate;
                if is_valid {
                    frozen_count += 1;
                } else {
                    stale_count += 1;
                }
                self.load_shedder.set_track_frozen_rt(slot, is_valid);
                let entry = TrackFreezeSyncEntry {
                    track_id,
                    scope: record.scope,
                    frozen: is_valid,
                    invalidation: reason,
                    invalidated_label_zh: invalidation_reason_label_zh(reason),
                    bypassed_node_count: record.bypassed_node_ids.len(),
                    fingerprint_fnv1a: record.fingerprint.combined_fnv1a,
                };
                self.freeze_states.insert(track_id, entry.clone());
                entries.push(entry);
            } else {
                self.load_shedder.set_track_frozen_rt(slot, false);
                let entry = TrackFreezeSyncEntry {
                    track_id,
                    scope: FreezeScopeMode::FullTrackPreFader,
                    frozen: false,
                    invalidation: FreezeInvalidationReason::UpToDate,
                    invalidated_label_zh: "未冻结",
                    bypassed_node_count: 0,
                    fingerprint_fnv1a: 0,
                };
                self.freeze_states.insert(track_id, entry.clone());
                entries.push(entry);
            }
        }

        TrackFreezeSyncReport {
            total_tracks: entries.len(),
            frozen_count,
            stale_count,
            entries,
        }
    }

    pub fn plan_track_freezes(
        &self,
        project: &Project,
        targets: &[FreezeTargetSpec],
    ) -> Result<FreezePlanReport, ScaleEngineBridgeError> {
        if !self.orchestrator.control_room_offline_bypass {
            return Err(ScaleEngineBridgeError::ControlRoomBypassRequired);
        }
        Ok(self.orchestrator.build_freeze_plan(project, targets)?)
    }

    pub fn plan_track_unfreeze(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> Result<UnfreezeRestorePlan, ScaleEngineBridgeError> {
        Ok(self
            .orchestrator
            .build_unfreeze_restore_plan(project, track_id)?)
    }

    pub fn commit_track_freeze(
        &mut self,
        project: &mut Project,
        track_id: TrackId,
        scope: FreezeScopeMode,
        pdc_samples: u32,
        asset_sha256_hex: String,
    ) -> Result<TrackFreezeLedger, ScaleEngineBridgeError> {
        if !self.orchestrator.control_room_offline_bypass {
            return Err(ScaleEngineBridgeError::ControlRoomBypassRequired);
        }
        self.orchestrator
            .set_track_pdc_samples(track_id, pdc_samples);
        let target = FreezeTargetSpec {
            track_id,
            scope,
            sample_rate_hz: self.orchestrator.sample_rate_hz,
            pdc_samples,
            control_room_offline_bypass: true,
        };
        let plan = self.orchestrator.build_freeze_plan(project, &[target])?;
        let Some(entry) = plan.entries.first() else {
            return Ok(load_project_freeze_ledger(project));
        };
        let ledger = self
            .orchestrator
            .commit_freeze_record(project, entry, asset_sha256_hex)?;
        self.freeze_states.insert(
            track_id,
            TrackFreezeSyncEntry {
                track_id,
                scope: entry.scope,
                frozen: true,
                invalidation: FreezeInvalidationReason::UpToDate,
                invalidated_label_zh: invalidation_reason_label_zh(
                    FreezeInvalidationReason::UpToDate,
                ),
                bypassed_node_count: entry.bypassed_node_ids.len(),
                fingerprint_fnv1a: entry.fingerprint.combined_fnv1a,
            },
        );
        Ok(ledger)
    }

    pub fn apply_track_unfreeze(
        &mut self,
        project: &mut Project,
        track_id: TrackId,
    ) -> Result<UnfreezeRestorePlan, ScaleEngineBridgeError> {
        let plan = self.orchestrator.apply_unfreeze_record(project, track_id)?;
        self.freeze_states.insert(
            track_id,
            TrackFreezeSyncEntry {
                track_id,
                scope: plan.scope,
                frozen: false,
                invalidation: FreezeInvalidationReason::UpToDate,
                invalidated_label_zh: "未冻结",
                bypassed_node_count: 0,
                fingerprint_fnv1a: 0,
            },
        );
        Ok(plan)
    }

    pub fn submit_bounce_job(
        &mut self,
        req: ScaleBounceSubmitRequest,
    ) -> Result<u64, ScaleEngineBridgeError> {
        if !self.orchestrator.control_room_offline_bypass || !req.control_room_offline_bypass {
            return Err(ScaleEngineBridgeError::ControlRoomBypassRequired);
        }
        let spec = BounceJobSpec {
            job_id: 0,
            track_id: req.track_id,
            priority: req.priority,
            label_zh: req.label_zh,
            estimated_frames: req.estimated_frames,
            estimated_memory_bytes: req.estimated_memory_bytes,
            control_room_offline_bypass: true,
            register_peak_pyramid: req.register_peak_pyramid,
            register_stream_cache: req.register_stream_cache,
        };
        Ok(self.bounce_queue.enqueue(spec)?)
    }

    pub fn cancel_bounce_job(&mut self, job_id: u64) -> bool {
        self.bounce_queue.cancel(job_id)
    }

    pub fn retry_bounce_job(&mut self, job_id: u64) -> Result<(), ScaleEngineBridgeError> {
        Ok(self.bounce_queue.retry_job(job_id)?)
    }

    pub fn next_runnable_bounce_job(&mut self) -> Option<BounceJobSpec> {
        self.bounce_queue.next_runnable(self.last_watermark)
    }

    pub fn update_bounce_progress(
        &mut self,
        job_id: u64,
        progress_ratio: f32,
    ) -> Result<(), ScaleEngineBridgeError> {
        Ok(self.bounce_queue.update_progress(job_id, progress_ratio)?)
    }

    pub fn fail_bounce_job(
        &mut self,
        job_id: u64,
        reason_zh: String,
    ) -> Result<(), ScaleEngineBridgeError> {
        Ok(self.bounce_queue.fail_job(job_id, reason_zh)?)
    }

    pub fn complete_bounce_job(
        &mut self,
        job_id: u64,
        proof: BounceDeterminismProof,
    ) -> Result<(), ScaleEngineBridgeError> {
        Ok(self.bounce_queue.complete_job(job_id, proof)?)
    }

    #[must_use]
    pub fn queue_metrics(&self) -> BounceQueueMetrics {
        self.bounce_queue.metrics()
    }

    pub fn configure_profiler_track(
        &mut self,
        slot: usize,
        track_id: TrackId,
        static_weight: f32,
        frozen: bool,
    ) -> Result<(), ScaleEngineBridgeError> {
        if slot >= SCALE_ENGINE_MAX_TRACKS {
            return Err(ScaleEngineBridgeError::TrackSlotOutOfRange { slot });
        }
        self.load_shedder
            .configure_track_slot(slot, track_id.get(), static_weight, frozen);
        Ok(())
    }

    pub fn record_track_block(
        &mut self,
        slot: usize,
        track_id: TrackId,
        elapsed_us: f32,
        pdc_samples: u32,
    ) -> Result<(), ScaleEngineBridgeError> {
        if slot >= SCALE_ENGINE_MAX_TRACKS {
            return Err(ScaleEngineBridgeError::TrackSlotOutOfRange { slot });
        }
        self.load_shedder
            .record_track_block_rt(slot, track_id.get(), elapsed_us, pdc_samples);
        Ok(())
    }

    pub fn evaluate_rt_budget(&mut self, block_budget_us: f32) -> ShedTier {
        let tier = self.load_shedder.evaluate_block_rt(block_budget_us);
        self.last_snapshot = self.load_shedder.snapshot_rt();
        tier
    }

    pub fn capture_diagnostics_snapshot(&mut self) -> ScaleDiagnosticsSnapshot {
        self.last_snapshot = self.load_shedder.snapshot_rt();
        self.build_diagnostics_snapshot(self.last_snapshot)
    }

    pub fn ingest_rt_snapshot(
        &mut self,
        snapshot: LoadShedderSnapshot,
    ) -> ScaleDiagnosticsSnapshot {
        self.last_snapshot = snapshot;
        self.build_diagnostics_snapshot(snapshot)
    }

    fn build_diagnostics_snapshot(
        &self,
        snapshot: LoadShedderSnapshot,
    ) -> ScaleDiagnosticsSnapshot {
        let cpu_load_pct = if snapshot.total_budget_us.is_finite()
            && snapshot.total_budget_us > 0.0
            && snapshot.total_used_us.is_finite()
        {
            ((snapshot.total_used_us / snapshot.total_budget_us) * 100.0).clamp(0.0, 200.0)
        } else {
            0.0
        };
        let queue_metrics = self.bounce_queue.metrics();
        let doctor_badge = if snapshot.active_tier >= ShedTier::BypassNonEssentialTails
            || queue_metrics.failed_count > 0
            || self.last_watermark == WatermarkLevel::HardLimitReached
        {
            DoctorHealthBadge::NeedsRepair
        } else if snapshot.active_tier >= ShedTier::AdvisoryFreeze
            || self.last_watermark == WatermarkLevel::SoftExceeded
        {
            DoctorHealthBadge::Advisory
        } else {
            DoctorHealthBadge::Healthy
        };
        ScaleDiagnosticsSnapshot {
            shed_tier: snapshot.active_tier,
            tier_label_zh: shed_tier_label_zh(snapshot.active_tier),
            total_budget_us: snapshot.total_budget_us,
            total_used_us: snapshot.total_used_us,
            cpu_load_pct,
            xrun_risk_score: snapshot.xrun_risk_score,
            active_track_count: snapshot.active_track_count,
            recovery_recommended: snapshot.active_tier > ShedTier::Nominal,
            top_hotspots: snapshot.top_hotspots,
            doctor_badge,
            queue_metrics,
        }
    }

    pub fn one_click_recover(
        &mut self,
        unfreeze_all: bool,
        cancel_queued_low_priority: bool,
    ) -> ScaleRecoveryReport {
        let previous_tier = self.last_snapshot.active_tier;
        self.load_shedder = RealtimeLoadShedder::new(self.load_shedder_config);
        self.last_snapshot.active_tier = ShedTier::Nominal;
        self.last_snapshot.xrun_risk_score = 0.0;
        self.last_snapshot.total_used_us = 0.0;

        let mut restored_track_count = 0usize;
        if unfreeze_all {
            for (slot, entry) in self.freeze_states.values_mut().enumerate() {
                if entry.frozen {
                    entry.frozen = false;
                    entry.invalidation = FreezeInvalidationReason::UpToDate;
                    entry.invalidated_label_zh = "未冻结";
                    entry.bypassed_node_count = 0;
                    restored_track_count += 1;
                }
                if slot < SCALE_ENGINE_MAX_TRACKS {
                    self.load_shedder.set_track_frozen_rt(slot, false);
                }
            }
        }

        let mut cancelled_pending_jobs = 0usize;
        if cancel_queued_low_priority {
            let to_cancel: Vec<u64> = self
                .bounce_queue
                .snapshot_jobs()
                .into_iter()
                .filter(|rec| {
                    rec.status == BounceJobStatus::Queued
                        && rec.spec.priority == BounceJobPriority::MixdownBatch
                })
                .map(|rec| rec.spec.job_id)
                .collect();
            for job_id in to_cancel {
                if self.bounce_queue.cancel(job_id) {
                    cancelled_pending_jobs += 1;
                }
            }
        }

        let status_message_zh = format!(
            "已从「{}」一键恢复至正常模式：解冻 {} 轨，取消低优排队作业 {} 项",
            shed_tier_label_zh(previous_tier),
            restored_track_count,
            cancelled_pending_jobs
        );

        ScaleRecoveryReport {
            previous_tier,
            restored_tier: ShedTier::Nominal,
            restored_track_count,
            cancelled_pending_jobs,
            status_message_zh,
        }
    }

    pub fn sync_heatmap_state(&self, heatmap: &mut ProjectHealthHeatmapState) {
        heatmap.stream_cache_used_mb = self.stream_cache_used_mb;
        heatmap.stream_cache_hard_mb = self.stream_cache_hard_mb;
        heatmap.shed_tier = self.last_snapshot.active_tier;

        let mut hotspot_map: BTreeMap<u64, TrackCpuHotspot> = BTreeMap::new();
        for hotspot in &self.last_snapshot.top_hotspots {
            if hotspot.track_id != 0 {
                hotspot_map.insert(hotspot.track_id, *hotspot);
            }
        }

        for cell in &mut heatmap.tracks {
            if let Ok(tid) = TrackId::new(cell.track_id)
                && let Some(freeze_entry) = self.freeze_states.get(&tid)
            {
                cell.frozen = freeze_entry.frozen;
            }
            if let Some(hotspot) = hotspot_map.get(&cell.track_id) {
                cell.cpu_share_pct = hotspot.cpu_share_pct;
                cell.pdc_samples = hotspot.pdc_samples;
                cell.freeze_priority_score = hotspot.freeze_priority_score;
                cell.frozen = hotspot.frozen;
            }
        }

        let has_stale = self
            .freeze_states
            .values()
            .any(|entry| entry.invalidation != FreezeInvalidationReason::UpToDate);
        let metrics = self.bounce_queue.metrics();
        heatmap.doctor_badge = if metrics.failed_count > 0
            || self.last_snapshot.active_tier >= ShedTier::BypassNonEssentialTails
        {
            DoctorHealthBadge::NeedsRepair
        } else if has_stale || self.last_snapshot.active_tier >= ShedTier::AdvisoryFreeze {
            DoctorHealthBadge::Advisory
        } else {
            DoctorHealthBadge::Healthy
        };

        heatmap.recompute_aggregates();
        heatmap.status_message_zh = format!(
            "降载等级：{} · 冻结轨 {} 条",
            shed_tier_label_zh(self.last_snapshot.active_tier),
            self.freeze_states.values().filter(|e| e.frozen).count()
        );
    }

    pub fn sync_bounce_console_state(&self, console: &mut BounceQueueConsoleState) {
        console.load_stage = self.load_stage;
        console.total_tracks = self.freeze_states.len().min(SCALE_ENGINE_MAX_TRACKS) as u16;
        console.l0_elapsed_ms = self.l0_elapsed_ms;
        console.l1_elapsed_ms = self.l1_elapsed_ms;
        console.l2_elapsed_ms = self.l2_elapsed_ms;
        console.watermark = self.last_watermark;
        console.stream_cache_used_mb = self.stream_cache_used_mb;
        console.stream_cache_hard_mb = self.stream_cache_hard_mb;

        let jobs = self.bounce_queue.snapshot_jobs();
        console.jobs = jobs
            .into_iter()
            .map(|rec| BounceQueueRowItem {
                job_id: rec.spec.job_id,
                title_zh: rec.spec.label_zh,
                priority: rec.spec.priority,
                status: rec.status,
                progress_ratio: rec.progress_ratio,
                control_room_bypass_verified: rec.spec.control_room_offline_bypass,
                rt_offline_max_abs_diff: rec
                    .proof
                    .as_ref()
                    .map(|proof| proof.rt_offline_max_abs_diff),
                retry_count: rec.retry_count,
                failure_reason_zh: rec.last_error,
            })
            .collect();
    }

    #[must_use]
    pub fn build_heatmap_from_freeze_states(
        &self,
        theme_id: DawThemeId,
    ) -> ProjectHealthHeatmapState {
        let mut tracks = Vec::with_capacity(self.freeze_states.len());
        for entry in self.freeze_states.values() {
            let id_raw = entry.track_id.get();
            tracks.push(HeatmapTrackCell {
                track_id: id_raw,
                track_name_zh: format!("第 {id_raw:03} 轨"),
                cpu_share_pct: if entry.frozen { 0.2 } else { 1.0 },
                memory_mb: 2.0,
                pdc_samples: 0,
                frozen: entry.frozen,
                freeze_priority_score: if entry.frozen { 0.0 } else { 10.0 },
            });
        }
        let mut state = ProjectHealthHeatmapState::showcase_128_tracks(theme_id);
        if !tracks.is_empty() {
            state.tracks = tracks;
        }
        self.sync_heatmap_state(&mut state);
        state
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use unbound_daw_core::TrackRecordArm;
    use unbound_daw_core::freeze::TrackFreezeState;
    use unbound_daw_core::id::{PatchNodeId, TrackId};
    use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
    use unbound_daw_core::offline_bounce_queue::{
        BounceDeterminismProof, BounceJobPriority, BounceJobStatus, ProjectLoadStage,
    };
    use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
    use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
    use unbound_daw_core::track_freeze_orchestrator::{FreezeInvalidationReason, FreezeScopeMode};
    use unbound_daw_dsp::realtime_load_shedder::ShedTier;

    use super::{
        SCALE_ENGINE_MAX_TRACKS, ScaleBounceSubmitRequest, ScaleEngineBridge,
        ScaleEngineBridgeError, invalidation_reason_label_zh, load_stage_label_zh,
        shed_tier_label_zh,
    };
    use crate::views::bounce_queue_console_ui::BounceQueueConsoleState;
    use crate::views::project_health_heatmap_ui::ProjectHealthHeatmapState;
    use crate::views::studio_theme::ssot::DawThemeId;

    fn make_project_with_tracks(count: usize) -> Result<(Project, Vec<TrackId>), String> {
        let name =
            NonEmptyString::new("百轨规模测试工程".to_string()).map_err(|e| e.to_string())?;
        let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
        let ts = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
        let mut project = Project::new(name, Timebase::new(bpm, ts));
        let mut track_ids = Vec::with_capacity(count);
        for idx in 0..count {
            let tid = project
                .id_allocator
                .allocate_track()
                .map_err(|e| e.to_string())?;
            let out_id = project
                .id_allocator
                .allocate_patch_node()
                .map_err(|e| e.to_string())?;
            let out_kind = NodeKindId::new("fx.output".to_string()).map_err(|e| e.to_string())?;
            let mut nodes = BTreeMap::new();
            nodes.insert(
                out_id,
                PatchNode {
                    id: out_id,
                    kind: out_kind,
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
            let patch = PatchGraph {
                nodes,
                edges: Vec::new(),
                output_node: out_id,
            };
            let tname =
                NonEmptyString::new(format!("轨道 {}", idx + 1)).map_err(|e| e.to_string())?;
            let track = Track {
                id: tid,
                name: tname,
                color: 0,
                gain_db: GainDb::UNITY,
                pan: Pan::CENTER,
                mute: false,
                solo: false,
                record_arm: TrackRecordArm::Disarmed,
                bus_target: BusTarget::Master,
                clips: Vec::new(),
                audio_clips: Vec::new(),
                patch,
                freeze_state: TrackFreezeState::Unfrozen,
                sends: Vec::new(),
                folder_id: None,
                input_route: Default::default(),
                extra_fields: BTreeMap::new(),
            };
            let _: PatchNodeId = out_id;
            project.tracks.insert(tid, track);
            track_ids.push(tid);
        }
        Ok((project, track_ids))
    }

    fn valid_sha256() -> String {
        "a".repeat(64)
    }

    #[test]
    fn sync_128_tracks_freeze_states_respects_limit() -> Result<(), String> {
        let (project, _) = make_project_with_tracks(136)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;
        let report = bridge.sync_freeze_states_from_project(&project);
        assert_eq!(report.total_tracks, SCALE_ENGINE_MAX_TRACKS);
        assert_eq!(report.frozen_count, 0);
        assert_eq!(report.stale_count, 0);
        Ok(())
    }

    #[test]
    fn commit_and_unfreeze_track_roundtrip() -> Result<(), String> {
        let (mut project, ids) = make_project_with_tracks(2)?;
        let target = ids[0];
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;
        let ledger = bridge
            .commit_track_freeze(
                &mut project,
                target,
                FreezeScopeMode::FullTrackPreFader,
                64,
                valid_sha256(),
            )
            .map_err(|e| e.to_string())?;
        assert!(ledger.get(target).is_some());

        let report = bridge.sync_freeze_states_from_project(&project);
        assert_eq!(report.frozen_count, 1);

        let restored = bridge
            .apply_track_unfreeze(&mut project, target)
            .map_err(|e| e.to_string())?;
        assert_eq!(restored.track_id, target);
        let report_after = bridge.sync_freeze_states_from_project(&project);
        assert_eq!(report_after.frozen_count, 0);
        Ok(())
    }

    #[test]
    fn bypass_guard_blocks_freeze_and_bounce_submit() -> Result<(), String> {
        let (mut project, ids) = make_project_with_tracks(1)?;
        let target = ids[0];
        let mut bridge = ScaleEngineBridge::new(48_000, 2, false).map_err(|e| e.to_string())?;

        let freeze_err = bridge.commit_track_freeze(
            &mut project,
            target,
            FreezeScopeMode::FullTrackPreFader,
            0,
            valid_sha256(),
        );
        assert!(matches!(
            freeze_err,
            Err(ScaleEngineBridgeError::ControlRoomBypassRequired)
        ));

        let bounce_err = bridge.submit_bounce_job(ScaleBounceSubmitRequest {
            track_id: target,
            priority: BounceJobPriority::FreezeUrgent,
            label_zh: "拦截测试".to_string(),
            estimated_frames: 48_000,
            estimated_memory_bytes: 1024,
            control_room_offline_bypass: true,
            register_peak_pyramid: true,
            register_stream_cache: true,
        });
        assert!(matches!(
            bounce_err,
            Err(ScaleEngineBridgeError::ControlRoomBypassRequired)
        ));
        Ok(())
    }

    #[test]
    fn bounce_queue_priority_dispatch_and_cancel() -> Result<(), String> {
        let (_, ids) = make_project_with_tracks(3)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;

        let low_id = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[0],
                priority: BounceJobPriority::MixdownBatch,
                label_zh: "批量混音作业".to_string(),
                estimated_frames: 96_000,
                estimated_memory_bytes: 4096,
                control_room_offline_bypass: true,
                register_peak_pyramid: false,
                register_stream_cache: false,
            })
            .map_err(|e| e.to_string())?;
        let urgent_id = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[1],
                priority: BounceJobPriority::FreezeUrgent,
                label_zh: "紧急冻结作业".to_string(),
                estimated_frames: 48_000,
                estimated_memory_bytes: 2048,
                control_room_offline_bypass: true,
                register_peak_pyramid: true,
                register_stream_cache: true,
            })
            .map_err(|e| e.to_string())?;

        let first = bridge.next_runnable_bounce_job();
        assert_eq!(first.map(|j| j.job_id), Some(urgent_id));
        assert!(bridge.cancel_bounce_job(low_id));
        let metrics = bridge.queue_metrics();
        assert_eq!(metrics.running_count, 1);
        assert_eq!(metrics.cancelled_count, 1);
        Ok(())
    }

    #[test]
    fn hard_watermark_throttles_mixdown_batch() -> Result<(), String> {
        let (_, ids) = make_project_with_tracks(1)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;
        bridge.set_stream_cache_usage(248.0, 256.0);

        let _ = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[0],
                priority: BounceJobPriority::MixdownBatch,
                label_zh: "高水位节流作业".to_string(),
                estimated_frames: 48_000,
                estimated_memory_bytes: 2048,
                control_room_offline_bypass: true,
                register_peak_pyramid: false,
                register_stream_cache: false,
            })
            .map_err(|e| e.to_string())?;

        assert!(bridge.next_runnable_bounce_job().is_none());
        assert!(bridge.queue_metrics().throttled_low_priority_count >= 1);
        Ok(())
    }

    #[test]
    fn bounce_complete_enforces_parity_limit() -> Result<(), String> {
        let (_, ids) = make_project_with_tracks(1)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 1, true).map_err(|e| e.to_string())?;
        let job_id = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[0],
                priority: BounceJobPriority::StemBounce,
                label_zh: "一致性校验并轨".to_string(),
                estimated_frames: 48_000,
                estimated_memory_bytes: 1024,
                control_room_offline_bypass: true,
                register_peak_pyramid: true,
                register_stream_cache: true,
            })
            .map_err(|e| e.to_string())?;
        let _ = bridge.next_runnable_bounce_job();

        let bad_proof = BounceDeterminismProof {
            job_id,
            control_room_bypass_verified: true,
            output_sha256_hex: valid_sha256(),
            rt_offline_max_abs_diff: 1.0e-3,
            peak_pyramid_registered: true,
        };
        assert!(bridge.complete_bounce_job(job_id, bad_proof).is_err());

        let good_proof = BounceDeterminismProof {
            job_id,
            control_room_bypass_verified: true,
            output_sha256_hex: valid_sha256(),
            rt_offline_max_abs_diff: 1.0e-7,
            peak_pyramid_registered: true,
        };
        bridge
            .complete_bounce_job(job_id, good_proof)
            .map_err(|e| e.to_string())?;
        assert_eq!(bridge.queue_metrics().completed_count, 1);
        Ok(())
    }

    #[test]
    fn rt_load_shedder_escalates_and_one_click_recovers() -> Result<(), String> {
        let (mut project, ids) = make_project_with_tracks(2)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;
        let _ = bridge
            .commit_track_freeze(
                &mut project,
                ids[0],
                FreezeScopeMode::FullTrackPreFader,
                0,
                valid_sha256(),
            )
            .map_err(|e| e.to_string())?;
        let _ = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[1],
                priority: BounceJobPriority::MixdownBatch,
                label_zh: "待取消混音".to_string(),
                estimated_frames: 48_000,
                estimated_memory_bytes: 1024,
                control_room_offline_bypass: true,
                register_peak_pyramid: false,
                register_stream_cache: false,
            })
            .map_err(|e| e.to_string())?;

        bridge
            .configure_profiler_track(0, ids[1], 10.0, false)
            .map_err(|e| e.to_string())?;
        for _ in 0..4 {
            bridge
                .record_track_block(0, ids[1], 10_500.0, 128)
                .map_err(|e| e.to_string())?;
            let _ = bridge.evaluate_rt_budget(10_000.0);
        }

        let diag = bridge.capture_diagnostics_snapshot();
        assert!(diag.shed_tier >= ShedTier::AdvisoryFreeze);
        assert!(diag.recovery_recommended);

        let recovery = bridge.one_click_recover(true, true);
        assert_eq!(recovery.restored_tier, ShedTier::Nominal);
        assert_eq!(recovery.restored_track_count, 1);
        assert_eq!(recovery.cancelled_pending_jobs, 1);
        assert!(recovery.status_message_zh.contains("一键恢复"));
        Ok(())
    }

    #[test]
    fn sync_heatmap_and_bounce_console_states() -> Result<(), String> {
        let (mut project, ids) = make_project_with_tracks(2)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 2, true).map_err(|e| e.to_string())?;
        bridge.set_stream_cache_usage(180.0, 256.0);
        bridge.set_load_stage_timings(ProjectLoadStage::L2BackgroundStreamPrefetch, 80, 175, 320);

        let _ = bridge
            .commit_track_freeze(
                &mut project,
                ids[0],
                FreezeScopeMode::FullTrackPreFader,
                32,
                valid_sha256(),
            )
            .map_err(|e| e.to_string())?;
        let _ = bridge
            .submit_bounce_job(ScaleBounceSubmitRequest {
                track_id: ids[1],
                priority: BounceJobPriority::StemBounce,
                label_zh: "同步控制台分轨".to_string(),
                estimated_frames: 48_000,
                estimated_memory_bytes: 2048,
                control_room_offline_bypass: true,
                register_peak_pyramid: true,
                register_stream_cache: true,
            })
            .map_err(|e| e.to_string())?;

        let mut heatmap = ProjectHealthHeatmapState::showcase_128_tracks(DawThemeId::StudioDark);
        bridge.sync_heatmap_state(&mut heatmap);
        assert!((heatmap.stream_cache_used_mb - 180.0).abs() < 0.01);

        let mut console = BounceQueueConsoleState::empty(DawThemeId::StudioDark);
        bridge.sync_bounce_console_state(&mut console);
        assert_eq!(
            console.load_stage,
            ProjectLoadStage::L2BackgroundStreamPrefetch
        );
        assert_eq!(console.jobs.len(), 1);
        assert_eq!(console.jobs[0].status, BounceJobStatus::Queued);
        Ok(())
    }

    #[test]
    fn profiler_slot_bounds_and_zh_labels() -> Result<(), String> {
        let (_, ids) = make_project_with_tracks(1)?;
        let mut bridge = ScaleEngineBridge::new(48_000, 1, true).map_err(|e| e.to_string())?;
        let err = bridge.configure_profiler_track(SCALE_ENGINE_MAX_TRACKS, ids[0], 1.0, false);
        assert!(matches!(
            err,
            Err(ScaleEngineBridgeError::TrackSlotOutOfRange { .. })
        ));
        assert_eq!(
            invalidation_reason_label_zh(FreezeInvalidationReason::ClipEdited),
            "片段已变更需重冻"
        );
        assert_eq!(shed_tier_label_zh(ShedTier::Nominal), "运行正常");
        assert_eq!(
            load_stage_label_zh(ProjectLoadStage::ReadyInteractive),
            "已进入可交互就绪"
        );
        Ok(())
    }
}
