use rtrb::{Consumer, Producer};
use triple_buffer::Output;
use unbound_daw_dsp::{CompiledAutomationLanePatch, CompiledRenderPlan};

use super::LinearEngineSnapshot;
use crate::backend::AudioError;
use crate::command::EngineCommand;
use crate::rt_budget::{RealtimePerfSnapshot, TelemetrySubscriber};
use crate::rt_safety::{DecimatedDbfsTelemetry, DecimatedTelemetryConsumer};
use crate::snapshot::EngineSnapshot;
use crate::telemetry_fft::{TelemetryFftConsumer, TelemetryFftSnapshot};

pub struct AudioEngineController {
    plan_tx: Producer<Box<CompiledRenderPlan>>,
    retired_rx: Consumer<Box<CompiledRenderPlan>>,
    lane_patch_tx: Producer<Box<CompiledAutomationLanePatch>>,
    retired_lane_rx: Consumer<Box<CompiledAutomationLanePatch>>,
    cmd_tx: Producer<EngineCommand>,
    snapshot_rx: Output<LinearEngineSnapshot>,
    perf_rx: TelemetrySubscriber,
    telemetry_fft_rx: TelemetryFftConsumer,
    linear_telemetry_rx: DecimatedTelemetryConsumer,
}

impl AudioEngineController {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        plan_tx: Producer<Box<CompiledRenderPlan>>,
        retired_rx: Consumer<Box<CompiledRenderPlan>>,
        lane_patch_tx: Producer<Box<CompiledAutomationLanePatch>>,
        retired_lane_rx: Consumer<Box<CompiledAutomationLanePatch>>,
        cmd_tx: Producer<EngineCommand>,
        snapshot_rx: Output<LinearEngineSnapshot>,
        perf_rx: TelemetrySubscriber,
        telemetry_fft_rx: TelemetryFftConsumer,
        linear_telemetry_rx: DecimatedTelemetryConsumer,
    ) -> Self {
        Self {
            plan_tx,
            retired_rx,
            lane_patch_tx,
            retired_lane_rx,
            cmd_tx,
            snapshot_rx,
            perf_rx,
            telemetry_fft_rx,
            linear_telemetry_rx,
        }
    }

    pub fn drain_retired_plans(&mut self) -> usize {
        let mut drained = 0usize;
        while let Ok(plan) = self.retired_rx.pop() {
            drop(plan);
            drained += 1;
        }
        drained
    }

    pub fn push_plan(&mut self, plan: Box<CompiledRenderPlan>) -> Result<(), AudioError> {
        self.drain_retired_plans();
        self.push_plan_without_drain(plan)
    }

    pub fn push_plan_without_drain(
        &mut self,
        plan: Box<CompiledRenderPlan>,
    ) -> Result<(), AudioError> {
        self.plan_tx
            .push(plan)
            .map_err(|_| AudioError::PlanQueueFull)
    }

    pub fn drain_retired_automation_patches(&mut self) -> usize {
        let mut drained = 0usize;
        while let Ok(patch) = self.retired_lane_rx.pop() {
            drop(patch);
            drained += 1;
        }
        drained
    }

    pub fn push_automation_patch(
        &mut self,
        patch: Box<CompiledAutomationLanePatch>,
    ) -> Result<(), AudioError> {
        self.drain_retired_automation_patches();
        self.push_automation_patch_without_drain(patch)
    }

    pub fn push_automation_patch_without_drain(
        &mut self,
        patch: Box<CompiledAutomationLanePatch>,
    ) -> Result<(), AudioError> {
        self.lane_patch_tx
            .push(patch)
            .map_err(|_| AudioError::AutomationPatchQueueFull)
    }

    pub fn send_command(&mut self, command: EngineCommand) -> Result<(), AudioError> {
        self.cmd_tx
            .push(command)
            .map_err(|_| AudioError::CommandQueueFull)
    }

    pub fn latest_snapshot(&mut self) -> EngineSnapshot {
        self.snapshot_rx.read().to_engine_snapshot()
    }

    pub fn latest_decimated_telemetry(&mut self) -> DecimatedDbfsTelemetry {
        self.linear_telemetry_rx.read_latest_dbfs()
    }

    pub fn latest_perf_snapshot(&mut self) -> RealtimePerfSnapshot {
        self.perf_rx.latest()
    }

    pub fn perf_snapshot_updated(&self) -> bool {
        self.perf_rx.updated()
    }

    pub fn latest_telemetry_fft_snapshot(&mut self) -> TelemetryFftSnapshot {
        self.telemetry_fft_rx.latest()
    }

    pub fn telemetry_fft_updated(&self) -> bool {
        self.telemetry_fft_rx.updated()
    }

    pub fn telemetry_fft_consumer_mut(&mut self) -> &mut TelemetryFftConsumer {
        &mut self.telemetry_fft_rx
    }
}
