use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_daw_audio::{MidiChannelFilter, MidiInputEvent, MidiInputRoute};
use unbound_daw_core::autosave::{
    AutosaveSlotEntry, RecoveryAction, RecoveryCandidate, RecoveryOutcome, apply_recovery_action,
    detect_recovery_candidate, mark_clean_shutdown, write_autosave_slot,
};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::Project;
use unbound_daw_core::persistence::write_bytes_atomic;
use unbound_daw_core::smf::{
    SmfExportOptions, SmfImportOptions, export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::tx_wal::{
    DEFAULT_CHECKPOINT_EVERY_TXS, DEFAULT_GROUP_COMMIT_MAX_DELAY_MS, DEFAULT_MAX_WAL_TOTAL_BYTES,
    DEFAULT_SEGMENT_MAX_BYTES, TxWalEngine, WalWriterConfig, is_inside_temp_dir,
};
use unbound_daw_mcp::McpSessionHost;

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, SmfExportResult, SmfImportResult};

pub const DEFAULT_SMF_FILE_NAME: &str = "unbound-daw-export.mid";
pub const DEFAULT_AUTOSAVE_PROJECT_KEY: &str = "unbound-daw-active";

pub(crate) fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn default_autosave_dir() -> PathBuf {
    let persistent_base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .filter(|v| !v.is_empty())
                .map(|home| PathBuf::from(home).join("AppData").join("Local"))
        })
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(".unbound-daw-data")
        });
    let candidate = persistent_base.join("unbound-daw").join("autosave");
    if is_inside_temp_dir(&candidate) {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".unbound-daw-data")
            .join("autosave")
    } else {
        candidate
    }
}

pub(crate) fn default_wal_dir(autosave_dir: &Path) -> PathBuf {
    autosave_dir.join("tx_wal")
}

fn count_project_notes(project: &Project) -> usize {
    project
        .tracks
        .values()
        .flat_map(|t| t.clips.values())
        .map(|c| c.notes.len())
        .sum()
}

fn write_bytes_synced(path: &Path, bytes: &[u8]) -> Result<(), BridgeError> {
    write_bytes_atomic(path, bytes)
        .map_err(|err| BridgeError::ExportIo(format!("原子写入目标文件失败：{err}")))
}

impl ShellEngineBridge {
    pub(crate) fn export_smf_impl(
        &self,
        output_dir: &Path,
        file_name: &str,
    ) -> Result<SmfExportResult, BridgeError> {
        fs::create_dir_all(output_dir)
            .map_err(|err| BridgeError::ExportIo(format!("创建导出目录失败：{err}")))?;
        let trimmed = file_name.trim();
        let sanitized = if trimmed.is_empty() {
            DEFAULT_SMF_FILE_NAME.to_string()
        } else if trimmed.ends_with(".mid") || trimmed.ends_with(".midi") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.mid")
        };
        let path = output_dir.join(&sanitized);
        let project = self.host.active_audio_snapshot();
        let bytes = export_smf_bytes(&project, &SmfExportOptions::default())
            .map_err(|err| BridgeError::ExportIo(format!("标准 MIDI 编码失败：{err}")))?;
        write_bytes_synced(&path, &bytes)?;
        Ok(SmfExportResult {
            path,
            bytes: bytes.len() as u64,
            track_count: project.tracks.len(),
            note_count: count_project_notes(&project),
        })
    }

    pub(crate) fn import_smf_impl(&mut self, path: &Path) -> Result<SmfImportResult, BridgeError> {
        let raw = fs::read(path)
            .map_err(|err| BridgeError::ExportIo(format!("读取 MIDI 文件失败：{err}")))?;
        let mut options = SmfImportOptions::default();
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && !stem.trim().is_empty()
        {
            options.project_name = stem.trim().to_string();
        }
        let output = import_smf_bytes(&raw, &options, self.host.registry())
            .map_err(|err| BridgeError::InvalidParam(format!("解析 MIDI 文件失败：{err}")))?;
        let project_name = output.project.name.as_str().to_string();
        let track_count = output.project.tracks.len();
        let note_count = count_project_notes(&output.project);
        let warning_count = output.report.warnings.len();
        self.reload_project(output.project)?;
        Ok(SmfImportResult {
            path: path.to_path_buf(),
            project_name,
            track_count,
            note_count,
            warning_count,
        })
    }

    pub(crate) fn attach_tx_wal_best_effort(&mut self) {
        let wal_dir = default_wal_dir(&self.autosave_dir);
        let config = WalWriterConfig::persistent(
            wal_dir,
            DEFAULT_SEGMENT_MAX_BYTES,
            DEFAULT_GROUP_COMMIT_MAX_DELAY_MS,
            DEFAULT_CHECKPOINT_EVERY_TXS,
            DEFAULT_MAX_WAL_TOTAL_BYTES,
        );
        let engine = TxWalEngine::open(config.clone())
            .or_else(|_| TxWalEngine::open_recovering_stale_lease(config).map(|(wal, _)| wal));
        if let Ok(wal) = engine {
            self.host.bus_mut().attach_wal(wal);
        }
    }

    pub(crate) fn reload_project(&mut self, project: Project) -> Result<(), BridgeError> {
        let _ = self.host.bus_mut().clean_shutdown_wal();
        let allocator = project.id_allocator.clone();
        let history = HistoryConfig::new(128)?;
        let host = McpSessionHost::from_project(project, history)?;
        self.host = host;
        self.allocator = allocator;
        self.active_track_index = 0;
        self.last_collab_diff = None;
        self.attach_tx_wal_best_effort();
        self.sync_after_mutation(true, true)?;
        Ok(())
    }

    pub(crate) fn write_autosave_snapshot_impl(
        &mut self,
    ) -> Result<AutosaveSlotEntry, BridgeError> {
        let project = self.host.bus().snapshot();
        let slot = write_autosave_slot(
            &self.autosave_dir,
            DEFAULT_AUTOSAVE_PROJECT_KEY,
            None,
            &project,
            &self.autosave_policy,
            now_unix_ms(),
        )
        .map_err(|err| BridgeError::ExportIo(format!("自动保存失败：{err}")))?;
        self.last_autosaved_revision = project.revision.get();
        Ok(slot)
    }

    pub(crate) fn mark_autosave_clean_shutdown_impl(&mut self) -> Result<(), BridgeError> {
        let rev = ProjectRevision::new(self.host.bus().revision().get());
        let _ = self.host.bus_mut().clean_shutdown_wal();
        mark_clean_shutdown(&self.autosave_dir, rev)
            .map_err(|err| BridgeError::ExportIo(format!("标记安全退出失败：{err}")))
    }

    pub(crate) fn detect_startup_recovery_impl(&self) -> Option<RecoveryCandidate> {
        detect_recovery_candidate(&self.autosave_dir, self.host.registry())
            .ok()
            .flatten()
    }

    pub(crate) fn apply_startup_recovery_impl(
        &mut self,
        action: RecoveryAction,
    ) -> Result<Option<crate::bridge::EngineSnapshot>, BridgeError> {
        let outcome = apply_recovery_action(&self.autosave_dir, action, self.host.registry())
            .map_err(|err| BridgeError::ExportIo(format!("执行恢复动作失败：{err}")))?;
        match outcome {
            RecoveryOutcome::Recovered { outcome, .. } => {
                self.reload_project(outcome.project)?;
                Ok(Some(self.build_snapshot()))
            }
            RecoveryOutcome::Discarded { .. } | RecoveryOutcome::BackedUp { .. } => Ok(None),
        }
    }

    pub(crate) fn push_midi_input_bytes_impl(
        &mut self,
        bytes: [u8; 3],
    ) -> Result<usize, BridgeError> {
        let event = MidiInputEvent::from_short_bytes(bytes, 0)
            .ok_or_else(|| BridgeError::InvalidParam("无效的 3 字节 MIDI 短消息".to_string()))?;
        self.midi_producer
            .push(event)
            .map_err(|_| BridgeError::InvalidParam("MIDI 输入缓冲已满".to_string()))?;
        let drained = self.drain_midi_input_queue();
        Ok(drained)
    }

    pub(crate) fn drain_midi_input_queue(&mut self) -> usize {
        let Some(target_track) = self
            .ordered_track_ids()
            .get(self.active_track_index)
            .copied()
            .or_else(|| self.ordered_track_ids().first().copied())
        else {
            return 0;
        };
        let route = MidiInputRoute {
            filter: MidiChannelFilter::All,
            target_track,
        };
        let stats = self
            .midi_consumer
            .drain_to_engine_commands(route, &mut self.controller);
        self.midi_drained_count = self
            .midi_drained_count
            .saturating_add(stats.forwarded as u64);
        stats.forwarded
    }
}
