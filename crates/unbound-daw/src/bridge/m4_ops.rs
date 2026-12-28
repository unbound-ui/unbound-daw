use std::path::{Path, PathBuf};

use unbound_daw_audio::rt_budget::{
    OverloadThresholds, RealtimeBudgetMonitor, RealtimePerfSnapshot, StreamBufferConfig,
    TelemetryPublisher, TelemetrySubscriber, create_telemetry_channel,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::snapshot_recovery::{
    MANIFEST_FILE_NAME, RetentionPolicy, SnapshotJournal, recover_latest_healthy,
};
use unbound_daw_core::timebase::SampleFrame;
use unbound_daw_dsp::delivery_export::{
    DeliveryAudioFormat, DeliveryExportMode, DeliveryExportReport, DeliveryExportSpec,
    LoudnessNormalizationTarget, render_delivery_export,
};
use unbound_daw_dsp::mastering_chain::MasteringPresetKind;
use unbound_daw_dsp::perf_bench::{
    PerfBenchBudget, PerfBenchConfig, PerfBenchReport, StressProfile, build_stress_fixture,
    run_benchmark,
};

use crate::bridge::{BridgeError, DEFAULT_RENDER_SEED, DEFAULT_SAMPLE_RATE_HZ, ShellEngineBridge};
use crate::views::perf_export_hud::{
    CrashBackupStatus, ExportAudioFormat, ExportAuditSummary, ExportJobRequest,
    ExportProgressState, ExportScope, HotspotTrackMetric, LoudnessTarget, PerfExportHudState,
    PerfTelemetrySnapshot,
};

pub const DEFAULT_M4_BUFFER_FRAMES: u32 = 256;
pub const DEFAULT_M4_EXPORT_DURATION_SECS: f64 = 1.0;

pub struct M4BridgeState {
    pub budget_monitor: RealtimeBudgetMonitor,
    pub perf_publisher: TelemetryPublisher,
    pub perf_subscriber: TelemetrySubscriber,
    pub last_perf_snapshot: Option<RealtimePerfSnapshot>,
    pub last_bench_report: Option<PerfBenchReport>,
    pub last_delivery_report: Option<DeliveryExportReport>,
    pub snapshot_dir: PathBuf,
    pub snapshot_count: usize,
    pub last_snapshot_seq: Option<u64>,
    pub last_recovery_note: Option<String>,
    pub telemetry_seq: u64,
}

impl M4BridgeState {
    pub fn new(snapshot_dir: PathBuf) -> Self {
        let buffer_cfg = StreamBufferConfig::new(DEFAULT_SAMPLE_RATE_HZ, DEFAULT_M4_BUFFER_FRAMES)
            .unwrap_or_else(|_| {
                StreamBufferConfig::new(48_000, 256).expect("valid default buffer config")
            });
        let thresholds =
            OverloadThresholds::new(70.0, 90.0, 3).expect("valid default overload thresholds");
        let budget_monitor = RealtimeBudgetMonitor::new(buffer_cfg, thresholds);
        let initial = RealtimePerfSnapshot::initial(buffer_cfg);
        let (perf_publisher, perf_subscriber) =
            create_telemetry_channel(initial, 1).expect("valid telemetry decimation");
        Self {
            budget_monitor,
            perf_publisher,
            perf_subscriber,
            last_perf_snapshot: Some(initial),
            last_bench_report: None,
            last_delivery_report: None,
            snapshot_dir,
            snapshot_count: 0,
            last_snapshot_seq: None,
            last_recovery_note: None,
            telemetry_seq: 0,
        }
    }
}

fn map_export_format(fmt: ExportAudioFormat) -> DeliveryAudioFormat {
    match fmt {
        ExportAudioFormat::Wav16Bit => DeliveryAudioFormat::WavPcm16,
        ExportAudioFormat::Wav24Bit => DeliveryAudioFormat::WavPcm24,
        ExportAudioFormat::Wav32BitFloat => DeliveryAudioFormat::WavFloat32,
        ExportAudioFormat::Flac16Bit => DeliveryAudioFormat::Flac16,
        ExportAudioFormat::Flac24Bit => DeliveryAudioFormat::Flac24,
    }
}

fn map_export_mode(scope: ExportScope, selected: &[u64]) -> DeliveryExportMode {
    match scope {
        ExportScope::MasterMix => DeliveryExportMode::MasterMix,
        ExportScope::SelectedStems => {
            let ids = selected.iter().copied().map(TrackId::new).collect();
            DeliveryExportMode::SelectedStems(ids)
        }
        ExportScope::AllStemsAndMaster => DeliveryExportMode::AllTracksAndMaster,
    }
}

fn map_loudness_target(target: LoudnessTarget) -> LoudnessNormalizationTarget {
    match target {
        LoudnessTarget::StreamingMinus14 => LoudnessNormalizationTarget::StreamingMinus14,
        LoudnessTarget::ReleaseMinus9 => LoudnessNormalizationTarget::ReleaseMinus9,
        LoudnessTarget::OriginalDynamics => LoudnessNormalizationTarget::Bypass,
    }
}

impl ShellEngineBridge {
    pub(crate) fn sync_m4_telemetry_to_hud(&mut self, hud: &mut PerfExportHudState) {
        let project = self.host.bus().snapshot();
        let active_voices = (project.tracks.len() as u32).saturating_mul(2).max(1);
        let peak_linear = self
            .last_audio_snapshot
            .peak_l
            .max(self.last_audio_snapshot.peak_r)
            .max(1.0e-6_f32);
        let true_peak_dbtp = (20.0_f32 * peak_linear.log10()).clamp(-96.0, 6.0);
        let est_elapsed_us = (self.last_audio_snapshot.playhead_frame as f64 % 800.0) + 420.0;
        let _ = self
            .m4
            .budget_monitor
            .record_callback(DEFAULT_M4_BUFFER_FRAMES, est_elapsed_us);
        self.m4.telemetry_seq = self.m4.telemetry_seq.saturating_add(1);
        let rt_snap = self.m4.budget_monitor.build_snapshot(
            active_voices,
            true_peak_dbtp,
            self.m4.telemetry_seq,
        );
        self.m4.perf_publisher.publish_immediate(rt_snap);
        let polled = self.m4.perf_subscriber.latest();
        self.m4.last_perf_snapshot = Some(polled);

        let track_count = project.tracks.len().max(1) as f32;
        let hotspots = project
            .tracks
            .values()
            .take(4)
            .enumerate()
            .map(|(idx, track)| {
                let share =
                    (polled.cpu_load_pct / track_count) * (1.25 - idx as f32 * 0.15).max(0.2);
                HotspotTrackMetric {
                    track_id: track.id.get(),
                    track_name: track.name.as_str().to_string(),
                    cpu_percent: share.clamp(0.1, 100.0),
                    active_voices: 2,
                    frozen: track.freeze_state.is_frozen(),
                }
            })
            .collect();

        hud.telemetry = PerfTelemetrySnapshot {
            cpu_load_percent: polled.cpu_load_pct,
            callback_p99_us: polled.callback_p99_us.round().max(0.0) as u32,
            callback_budget_us: polled.budget_us.round().max(1.0) as u32,
            buffer_frames: polled.buffer_frames,
            sample_rate_hz: polled.sample_rate,
            active_voices: polled.active_voices,
            max_voices: 128,
            xrun_count: polled.xrun_count as u32,
            master_true_peak_dbtp: f64::from(polled.true_peak_dbtp),
            hotspot_tracks: hotspots,
        };
    }

    pub(crate) fn m4_reset_xrun(&mut self, hud: &mut PerfExportHudState) {
        self.m4.budget_monitor.reset();
        self.m4.telemetry_seq = self.m4.telemetry_seq.saturating_add(1);
        let snap = self.m4.budget_monitor.build_snapshot(
            hud.telemetry.active_voices,
            -60.0,
            self.m4.telemetry_seq,
        );
        self.m4.last_perf_snapshot = Some(snap);
        hud.telemetry.xrun_count = 0;
        hud.status_message = "过载计数已重置".to_string();
    }

    pub(crate) fn m4_run_perf_bench_impl(
        &mut self,
        hud: &mut PerfExportHudState,
        block_count: usize,
    ) -> Result<PerfBenchReport, BridgeError> {
        let clamped_blocks = block_count.clamp(1, 16);
        let cfg = PerfBenchConfig::new(
            StressProfile::Smoke16Mixed,
            DEFAULT_SAMPLE_RATE_HZ,
            DEFAULT_M4_BUFFER_FRAMES as usize,
            clamped_blocks,
            DEFAULT_RENDER_SEED,
            MasteringPresetKind::StreamingBalanced,
        )
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let fixture =
            build_stress_fixture(cfg).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let budget = PerfBenchBudget::default_for_profile(StressProfile::Smoke16Mixed);
        let report = run_benchmark(&fixture, &budget)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let budget_us =
            (DEFAULT_M4_BUFFER_FRAMES as f64 / DEFAULT_SAMPLE_RATE_HZ as f64) * 1_000_000.0;
        let p99_us = report.timings.p99_us;
        let cpu_pct = ((p99_us / budget_us) * 100.0).clamp(0.0, 100.0) as f32;
        hud.telemetry.cpu_load_percent = cpu_pct;
        hud.telemetry.callback_p99_us = p99_us.round().max(0.0) as u32;
        hud.telemetry.callback_budget_us = budget_us.round().max(1.0) as u32;
        hud.telemetry.buffer_frames = DEFAULT_M4_BUFFER_FRAMES;
        hud.telemetry.sample_rate_hz = DEFAULT_SAMPLE_RATE_HZ;
        hud.status_message = format!("性能压测完成（{} 轨）", report.track_count);
        self.m4.last_bench_report = Some(report.clone());
        Ok(report)
    }

    pub(crate) fn m4_execute_delivery_export_impl(
        &mut self,
        output_dir: &Path,
        hud: &mut PerfExportHudState,
        request: &ExportJobRequest,
    ) -> Result<DeliveryExportReport, BridgeError> {
        let project = self.host.bus().snapshot();
        let frames = ((DEFAULT_SAMPLE_RATE_HZ as f64) * DEFAULT_M4_EXPORT_DURATION_SECS) as u64;
        let spec = DeliveryExportSpec {
            mode: map_export_mode(request.scope, &request.selected_stem_ids),
            format: map_export_format(request.format),
            sample_rate: self.sample_rate,
            start: SampleFrame::new(0),
            end: SampleFrame::new(frames.max(256)),
            seed: DEFAULT_RENDER_SEED,
            loudness_target: map_loudness_target(request.loudness_target),
            true_peak_ceiling_dbtp: request.true_peak_ceiling_dbtp,
            output_dir: output_dir.to_path_buf(),
            file_prefix: request.output_title.clone(),
            write_manifest: true,
        };
        hud.export_progress = ExportProgressState::Running {
            progress_percent: 35.0,
            current_item: request.output_title.clone(),
        };
        let report =
            render_delivery_export(&project, &spec, self.host.registry(), &self.audio_assets)
                .map_err(|err| {
                    let msg = err.to_string();
                    hud.export_progress = ExportProgressState::Failed(msg.clone());
                    BridgeError::InvalidParam(msg)
                })?;
        let first = report.files.first();
        let summary = ExportAuditSummary {
            exported_file_count: report.files.len(),
            measured_lufs: first.map_or(-14.0, |f| f.post_lufs),
            measured_true_peak_dbtp: first.map_or(-1.0, |f| f.post_true_peak_dbtp),
            clipped: report.files.iter().any(|f| f.clip_sample_count > 0),
            output_folder_label: output_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("exports")
                .to_string(),
        };
        hud.export_progress = ExportProgressState::Completed;
        hud.last_audit_summary = Some(summary);
        hud.status_message = format!("导出完成，共 {} 个文件", report.files.len());
        self.m4.last_delivery_report = Some(report.clone());
        Ok(report)
    }

    pub(crate) fn m4_create_snapshot_impl(
        &mut self,
        hud: &mut PerfExportHudState,
    ) -> Result<u64, BridgeError> {
        let project = self.host.bus().snapshot();
        let mut journal = SnapshotJournal::open(&self.m4.snapshot_dir, RetentionPolicy::default())
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let entry = journal
            .commit_project(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m4.snapshot_count = journal.manifest().entries.len();
        self.m4.last_snapshot_seq = Some(entry.seq);
        hud.backup_status = CrashBackupStatus::Healthy {
            minutes_since_last: 0,
        };
        hud.status_message = format!("已保存增量快照（第 {} 版）", entry.seq);
        Ok(entry.seq)
    }

    pub(crate) fn m4_recover_snapshot_impl(
        &mut self,
        hud: &mut PerfExportHudState,
    ) -> Result<String, BridgeError> {
        let manifest_path = self.m4.snapshot_dir.join(MANIFEST_FILE_NAME);
        if !manifest_path.exists() {
            hud.backup_status = CrashBackupStatus::Unavailable;
            return Err(BridgeError::InvalidParam(
                "未找到可恢复的快照清单".to_string(),
            ));
        }
        let report = recover_latest_healthy(&self.m4.snapshot_dir, self.host.registry())
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let msg = format!("已恢复至健康检查点 #{}", report.restored_seq);
        self.m4.last_recovery_note = Some(msg.clone());
        hud.backup_status = CrashBackupStatus::Healthy {
            minutes_since_last: 0,
        };
        hud.status_message = msg.clone();
        Ok(msg)
    }
}
