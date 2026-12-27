use std::path::{Path, PathBuf};

use unbound_daw_core::acoustic::AcousticGatePolicy;
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionSnapshot, AudioToPatchStage, ReferenceAudioMeta,
};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickRange};
use unbound_daw_dsp::{ReferenceWavImportConfig, import_reference_wav};
use unbound_daw_mcp::optimizer::{AudioToPatchInputSource, AudioToPatchSessionConfig};
use unbound_daw_mcp::{FeatureWeights, TargetAcousticFeatures};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, DEFAULT_RENDER_SEED, EngineSnapshot, LOOP_LENGTH_TICKS};

pub const DEFAULT_SOUND_MATCH_ITERATIONS: usize = 8;
pub const SOUND_MATCH_OPTIMIZER_SEED: u64 = 0xE400_2026_0001;

fn default_target_features() -> TargetAcousticFeatures {
    TargetAcousticFeatures {
        spectral_centroid_hz: Some(2_850.0),
        spectral_rolloff_85_hz: Some(5_600.0),
        integrated_lufs: Some(-16.0),
        ..TargetAcousticFeatures::default()
    }
}

impl ShellEngineBridge {
    pub(crate) fn import_reference_wav_path_impl(
        &mut self,
        path: &Path,
    ) -> Result<ReferenceAudioMeta, BridgeError> {
        let imported = import_reference_wav(path, &ReferenceWavImportConfig::default())
            .map_err(|err| BridgeError::InvalidParam(format!("导入参考 WAV 失败：{err}")))?;
        self.reference_wav_path = Some(path.to_path_buf());
        self.reference_audio_meta = Some(imported.meta.clone());
        Ok(imported.meta)
    }

    pub(crate) fn audio_to_patch_start_impl(
        &mut self,
        track_id: TrackId,
        reference_path: Option<PathBuf>,
        max_iterations: usize,
        run_immediately: bool,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        if let Some(ref existing) = self.host.active_audio_to_patch_snapshot()
            && matches!(
                existing.stage,
                AudioToPatchStage::AnalyzingReference
                    | AudioToPatchStage::Optimizing
                    | AudioToPatchStage::ReadyForReview
                    | AudioToPatchStage::PreviewingCandidate
            )
        {
            let _ = self.host.audio_to_patch_rollback(None, None, None);
        }

        let resolved_ref = reference_path.or_else(|| self.reference_wav_path.clone());
        let input_source = if let Some(path) = resolved_ref {
            let meta = self.import_reference_wav_path_impl(&path)?;
            self.reference_audio_meta = Some(meta);
            AudioToPatchInputSource::ReferenceWavPath {
                path,
                import_config: ReferenceWavImportConfig::default(),
            }
        } else {
            AudioToPatchInputSource::TargetFeatures(default_target_features())
        };

        let tick_range = TickRange::new(Tick::ZERO, Tick::new(LOOP_LENGTH_TICKS / 4))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let config = AudioToPatchSessionConfig {
            track_id,
            node_ids: None,
            param_keys: None,
            input_source,
            weights: FeatureWeights::default(),
            sample_rate: self.sample_rate,
            render_seed: DEFAULT_RENDER_SEED,
            optimizer_seed: SOUND_MATCH_OPTIMIZER_SEED,
            tick_range,
            max_iterations: max_iterations.clamp(2, 24),
            max_total_render_secs: 24.0,
            target_distance_threshold: 0.05,
            patience: 6,
            policy: AcousticGatePolicy::default(),
            rollback_on_non_convergence: false,
        };
        let snap = self
            .host
            .audio_to_patch_start(config, run_immediately, None)?;
        self.audio_to_patch_paused = false;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(snap)
    }

    pub(crate) fn audio_to_patch_step_impl(
        &mut self,
        max_steps: usize,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, BridgeError> {
        let Some(current) = self.host.active_audio_to_patch_snapshot() else {
            return Ok(None);
        };
        if !matches!(
            current.stage,
            AudioToPatchStage::AnalyzingReference | AudioToPatchStage::Optimizing
        ) {
            return Ok(Some(current));
        }
        let snap = self.host.audio_to_patch_step(None, max_steps.max(1))?;
        if matches!(
            snap.stage,
            AudioToPatchStage::ReadyForReview | AudioToPatchStage::PreviewingCandidate
        ) {
            self.sync_after_mutation(true, true)?;
        }
        Ok(Some(snap))
    }

    pub(crate) fn audio_to_patch_preview_impl(
        &mut self,
        mode: AudioToPatchPreviewMode,
        candidate_index: Option<usize>,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        let _ = self
            .host
            .audio_to_patch_preview(None, mode, candidate_index)?;
        self.sync_after_mutation(true, true)?;
        self.host
            .active_audio_to_patch_snapshot()
            .ok_or_else(|| BridgeError::InvalidParam("当前无活动的音色匹配会话".to_string()))
    }

    pub(crate) fn audio_to_patch_apply_impl(
        &mut self,
        candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let label = NonEmptyString::new("应用音色匹配候选")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self
            .host
            .audio_to_patch_apply(None, candidate_index, None, Some(label))?;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn audio_to_patch_rollback_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let label = NonEmptyString::new("回滚音色匹配")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self.host.audio_to_patch_rollback(None, None, Some(label))?;
        self.last_actor = Some(Actor::Human);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
