use unbound_daw_core::acoustic::{AcousticGatePolicy, ExportAcousticSummary};
use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::id::{AudioClipId, ClipId, TrackId};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, EngineSnapshot};

impl ShellEngineBridge {
    pub(crate) fn apply_tempo_write_op_impl(
        &mut self,
        op: TempoWriteOp,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.dispatch_single_command(actor, "编辑速度轨", Command::ApplyTempoWriteOp { op })?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn apply_time_signature_write_op_impl(
        &mut self,
        op: TimeSignatureWriteOp,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.dispatch_single_command(
            actor,
            "编辑拍号轨",
            Command::ApplyTimeSignatureWriteOp { op },
        )?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn set_audio_clip_stretch_mode_impl(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        mode: AudioStretchMode,
        ratio_milli: Option<StretchRatioMilli>,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        let audio_clip_id = AudioClipId::new(clip_id.get());
        self.dispatch_single_command(
            actor,
            "切换音频片段伸缩模式",
            Command::SetAudioClipStretchMode {
                track_id,
                clip_id: audio_clip_id,
                stretch_mode: mode,
                stretch_ratio_milli: ratio_milli,
                source_bpm_milli: None,
            },
        )?;
        self.sync_after_mutation(true, false)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn last_export_summary_impl(&self) -> Option<ExportAcousticSummary> {
        self.last_detailed_export_report.as_ref().map(|report| {
            ExportAcousticSummary::from_detailed_report_with_policy(
                report,
                &AcousticGatePolicy::clean_mix(),
            )
        })
    }
}
