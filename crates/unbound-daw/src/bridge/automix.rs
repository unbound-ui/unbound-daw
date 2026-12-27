use unbound_daw_core::acoustic::AcousticGatePolicy;
use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage, AutoMixTarget};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{Tick, TickRange};
use unbound_daw_mcp::automix::AutoMixSpaceOptions;
use unbound_daw_mcp::{
    AutoMixSessionConfig, DEFAULT_AUTOMIX_PATIENCE, DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD,
};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, DEFAULT_RENDER_SEED, EngineSnapshot, LOOP_LENGTH_TICKS};

pub const DEFAULT_AUTOMIX_ITERATIONS: usize = 8;
pub const AUTOMIX_OPTIMIZER_SEED: u64 = 0xE500_2026_0001;

impl ShellEngineBridge {
    pub(crate) fn automix_start_impl(
        &mut self,
        target_lufs: Option<f64>,
        max_iterations: usize,
        run_immediately: bool,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        if let Some(ref existing) = self.host.active_automix_snapshot()
            && matches!(
                existing.stage,
                AutoMixStage::AnalyzingStems
                    | AutoMixStage::Optimizing
                    | AutoMixStage::ReadyForReview
                    | AutoMixStage::PreviewingCandidate
            )
        {
            let _ = self.host.automix_rollback(None, None, None);
        }

        let mut target = AutoMixTarget::default();
        if let Some(lufs) = target_lufs {
            target.target_integrated_lufs = lufs.clamp(-36.0, -3.0);
        }
        let tick_range = TickRange::new(Tick::ZERO, Tick::new(LOOP_LENGTH_TICKS / 4))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let config = AutoMixSessionConfig {
            target,
            track_ids: None,
            locked_track_ids: Vec::new(),
            options: AutoMixSpaceOptions::default(),
            sample_rate: self.sample_rate,
            render_seed: DEFAULT_RENDER_SEED,
            optimizer_seed: AUTOMIX_OPTIMIZER_SEED,
            tick_range,
            max_iterations: max_iterations.clamp(2, 24),
            max_total_render_secs: 30.0,
            target_loss_threshold: DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD,
            patience: DEFAULT_AUTOMIX_PATIENCE,
            policy: AcousticGatePolicy::default(),
            rollback_on_non_convergence: false,
        };
        let snap = self.host.automix_start(config, run_immediately, None)?;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(snap)
    }

    pub(crate) fn automix_step_impl(
        &mut self,
        max_steps: usize,
    ) -> Result<Option<AutoMixSessionSnapshot>, BridgeError> {
        let Some(current) = self.host.active_automix_snapshot() else {
            return Ok(None);
        };
        if !matches!(
            current.stage,
            AutoMixStage::AnalyzingStems | AutoMixStage::Optimizing
        ) {
            return Ok(Some(current));
        }
        let snap = self.host.automix_step(None, max_steps.max(1))?;
        if matches!(
            snap.stage,
            AutoMixStage::ReadyForReview | AutoMixStage::PreviewingCandidate
        ) {
            self.sync_after_mutation(true, true)?;
        }
        Ok(Some(snap))
    }

    pub(crate) fn automix_preview_impl(
        &mut self,
        slot: PreviewSlot,
        candidate_index: Option<usize>,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        let _ = self.host.automix_preview(None, slot, candidate_index)?;
        self.sync_after_mutation(true, true)?;
        self.host
            .active_automix_snapshot()
            .ok_or_else(|| BridgeError::InvalidParam("当前无活动的智能混音会话".to_string()))
    }

    pub(crate) fn automix_apply_impl(
        &mut self,
        candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let label = NonEmptyString::new("应用智能混音方案")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self
            .host
            .automix_apply(None, candidate_index, None, Some(label))?;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn automix_rollback_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let label = NonEmptyString::new("回滚智能混音方案")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self.host.automix_rollback(None, None, Some(label))?;
        self.last_actor = Some(Actor::Human);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
