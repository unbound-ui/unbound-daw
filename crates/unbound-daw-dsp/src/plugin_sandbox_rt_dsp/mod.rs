use thiserror::Error;

pub const MAX_SANDBOX_PARAMS: usize = 64;
pub const MAX_SANDBOX_BLOCK_FRAMES: usize = 2048;

const DEFAULT_MAX_OUTPUT_ABS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxFaultCode {
    None,
    BudgetExceeded,
    NonFiniteOutput,
    DenormalBurst,
    InvalidBlockSize,
    InternalTrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxState {
    Active,
    SafeBypass,
    FaultIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SandboxTelemetrySnapshot {
    pub state: SandboxState,
    pub last_fault: SandboxFaultCode,
    pub processed_blocks: u64,
    pub fault_count: u32,
    pub sanitized_samples: u64,
    pub peak_budget_ratio: f32,
    pub max_abs_output: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SandboxRtConfig {
    pub sample_rate_hz: f32,
    pub smoothing_coeff: f32,
    pub max_output_abs: f32,
    pub budget_limit_units: u32,
    pub max_consecutive_faults: u16,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum SandboxRtError {
    #[error("采样率非法")]
    InvalidSampleRate,
    #[error("块长度超过上限")]
    BlockTooLarge,
    #[error("参数索引越界")]
    ParamIndexOutOfBounds,
    #[error("沙箱处于故障隔离状态")]
    FaultIsolated,
}

pub trait PureRustSandboxKernel {
    fn reset(&mut self);
    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        smoothed_params: &[f32; MAX_SANDBOX_PARAMS],
    ) -> SandboxFaultCode;
}

pub struct PluginSandboxRunner<const N: usize = MAX_SANDBOX_PARAMS> {
    config: SandboxRtConfig,
    target_params: [f32; N],
    current_params: [f32; N],
    state: SandboxState,
    last_fault: SandboxFaultCode,
    consecutive_faults: u16,
    processed_blocks: u64,
    fault_count: u32,
    sanitized_samples: u64,
    peak_budget_ratio: f32,
    max_abs_output: f32,
}

impl PluginSandboxRunner<MAX_SANDBOX_PARAMS> {
    pub fn new(config: SandboxRtConfig) -> Result<Self, SandboxRtError> {
        if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
            return Err(SandboxRtError::InvalidSampleRate);
        }

        let smoothing_coeff = if config.smoothing_coeff.is_finite() {
            config.smoothing_coeff.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let max_output_abs = if config.max_output_abs.is_finite() && config.max_output_abs > 0.0 {
            config.max_output_abs
        } else {
            DEFAULT_MAX_OUTPUT_ABS
        };

        Ok(Self {
            config: SandboxRtConfig {
                sample_rate_hz: config.sample_rate_hz,
                smoothing_coeff,
                max_output_abs,
                budget_limit_units: config.budget_limit_units,
                max_consecutive_faults: config.max_consecutive_faults,
            },
            target_params: [0.0; MAX_SANDBOX_PARAMS],
            current_params: [0.0; MAX_SANDBOX_PARAMS],
            state: SandboxState::Active,
            last_fault: SandboxFaultCode::None,
            consecutive_faults: 0,
            processed_blocks: 0,
            fault_count: 0,
            sanitized_samples: 0,
            peak_budget_ratio: 0.0,
            max_abs_output: 0.0,
        })
    }

    pub fn set_target_param(&mut self, index: usize, value: f32) -> Result<(), SandboxRtError> {
        let Some(slot) = self.target_params.get_mut(index) else {
            return Err(SandboxRtError::ParamIndexOutOfBounds);
        };
        *slot = normalize_param(value);
        Ok(())
    }

    pub fn set_safe_bypass(&mut self, enabled: bool) {
        if self.state == SandboxState::FaultIsolated {
            return;
        }
        self.state = if enabled {
            SandboxState::SafeBypass
        } else {
            SandboxState::Active
        };
    }

    pub fn acknowledge_fault_and_recover(&mut self) {
        self.state = SandboxState::Active;
        self.consecutive_faults = 0;
        self.last_fault = SandboxFaultCode::None;
    }

    pub fn telemetry(&self) -> SandboxTelemetrySnapshot {
        SandboxTelemetrySnapshot {
            state: self.state,
            last_fault: self.last_fault,
            processed_blocks: self.processed_blocks,
            fault_count: self.fault_count,
            sanitized_samples: self.sanitized_samples,
            peak_budget_ratio: self.peak_budget_ratio,
            max_abs_output: self.max_abs_output,
        }
    }

    pub fn process_block<K: PureRustSandboxKernel>(
        &mut self,
        kernel: &mut K,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        reported_cost_units: u32,
    ) -> Result<(), SandboxRtError> {
        let frames = in_l.len();
        if frames > MAX_SANDBOX_BLOCK_FRAMES
            || in_r.len() > MAX_SANDBOX_BLOCK_FRAMES
            || out_l.len() > MAX_SANDBOX_BLOCK_FRAMES
            || out_r.len() > MAX_SANDBOX_BLOCK_FRAMES
        {
            return Err(SandboxRtError::BlockTooLarge);
        }

        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            let safe_frames = frames.min(in_r.len()).min(out_l.len()).min(out_r.len());
            self.copy_dry_bypass(in_l, in_r, out_l, out_r, safe_frames);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            self.record_fault(SandboxFaultCode::InvalidBlockSize, kernel);
            return Ok(());
        }

        if frames == 0 {
            return Ok(());
        }

        if self.state == SandboxState::FaultIsolated {
            self.copy_dry_bypass(in_l, in_r, out_l, out_r, frames);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            return Err(SandboxRtError::FaultIsolated);
        }

        self.smooth_params();

        if self.state == SandboxState::SafeBypass {
            self.copy_dry_bypass(in_l, in_r, out_l, out_r, frames);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            return Ok(());
        }

        self.update_budget_ratio(reported_cost_units);
        if reported_cost_units > self.config.budget_limit_units {
            self.copy_dry_bypass(in_l, in_r, out_l, out_r, frames);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            self.record_fault(SandboxFaultCode::BudgetExceeded, kernel);
            return Ok(());
        }

        let kernel_fault =
            kernel.process_stereo_block(in_l, in_r, out_l, out_r, &self.current_params);

        let (non_finite_count, denormal_count, block_max_abs) =
            sanitize_stereo_buffers(out_l, out_r, frames, self.config.max_output_abs);

        self.sanitized_samples = self
            .sanitized_samples
            .saturating_add(non_finite_count)
            .saturating_add(denormal_count);
        if block_max_abs > self.max_abs_output {
            self.max_abs_output = block_max_abs;
        }

        let effective_fault = if kernel_fault != SandboxFaultCode::None {
            kernel_fault
        } else if non_finite_count > 0 {
            SandboxFaultCode::NonFiniteOutput
        } else if denormal_count > 0 {
            SandboxFaultCode::DenormalBurst
        } else {
            SandboxFaultCode::None
        };

        self.processed_blocks = self.processed_blocks.saturating_add(1);

        if effective_fault != SandboxFaultCode::None {
            let isolated_now = self.record_fault(effective_fault, kernel);
            if isolated_now {
                self.copy_dry_bypass(in_l, in_r, out_l, out_r, frames);
            }
        } else {
            self.consecutive_faults = 0;
        }

        Ok(())
    }

    fn smooth_params(&mut self) {
        let coeff = self.config.smoothing_coeff;
        for i in 0..MAX_SANDBOX_PARAMS {
            let target = self.target_params[i];
            let current = self.current_params[i];
            let next = current + coeff * (target - current);
            self.current_params[i] = normalize_param(next);
        }
    }

    fn update_budget_ratio(&mut self, reported_cost_units: u32) {
        if self.config.budget_limit_units == 0 {
            return;
        }
        let ratio = reported_cost_units as f32 / self.config.budget_limit_units as f32;
        if ratio.is_finite() && ratio > self.peak_budget_ratio {
            self.peak_budget_ratio = ratio;
        }
    }

    fn copy_dry_bypass(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        frames: usize,
    ) {
        let max_abs = self.config.max_output_abs;
        let mut sanitized = 0u64;
        let mut block_max = 0.0f32;
        for i in 0..frames {
            let (clean_l, nf_l, dn_l) = sanitize_sample(in_l[i], max_abs);
            let (clean_r, nf_r, dn_r) = sanitize_sample(in_r[i], max_abs);
            out_l[i] = clean_l;
            out_r[i] = clean_r;
            if nf_l || dn_l {
                sanitized = sanitized.saturating_add(1);
            }
            if nf_r || dn_r {
                sanitized = sanitized.saturating_add(1);
            }
            let peak = clean_l.abs().max(clean_r.abs());
            if peak > block_max {
                block_max = peak;
            }
        }
        self.sanitized_samples = self.sanitized_samples.saturating_add(sanitized);
        if block_max > self.max_abs_output {
            self.max_abs_output = block_max;
        }
    }

    fn record_fault<K: PureRustSandboxKernel>(
        &mut self,
        fault: SandboxFaultCode,
        kernel: &mut K,
    ) -> bool {
        self.last_fault = fault;
        self.fault_count = self.fault_count.saturating_add(1);
        self.consecutive_faults = self.consecutive_faults.saturating_add(1);
        let limit = self.config.max_consecutive_faults.max(1);
        if self.consecutive_faults >= limit {
            self.state = SandboxState::FaultIsolated;
            kernel.reset();
            return true;
        }
        false
    }
}

fn normalize_param(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value == 0.0 {
        0.0
    } else {
        value
    }
}

fn sanitize_sample(sample: f32, max_abs: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample.is_subnormal() {
        return (0.0, false, true);
    }
    if sample == 0.0 {
        return (0.0, false, false);
    }
    if sample > max_abs {
        return (max_abs, false, false);
    }
    if sample < -max_abs {
        return (-max_abs, false, false);
    }
    (sample, false, false)
}

fn sanitize_stereo_buffers(
    out_l: &mut [f32],
    out_r: &mut [f32],
    frames: usize,
    max_abs: f32,
) -> (u64, u64, f32) {
    let mut non_finite = 0u64;
    let mut denormal = 0u64;
    let mut block_max = 0.0f32;
    for i in 0..frames {
        let (clean_l, nf_l, dn_l) = sanitize_sample(out_l[i], max_abs);
        let (clean_r, nf_r, dn_r) = sanitize_sample(out_r[i], max_abs);
        out_l[i] = clean_l;
        out_r[i] = clean_r;
        if nf_l {
            non_finite = non_finite.saturating_add(1);
        }
        if nf_r {
            non_finite = non_finite.saturating_add(1);
        }
        if dn_l {
            denormal = denormal.saturating_add(1);
        }
        if dn_r {
            denormal = denormal.saturating_add(1);
        }
        let peak = clean_l.abs().max(clean_r.abs());
        if peak > block_max {
            block_max = peak;
        }
    }
    (non_finite, denormal, block_max)
}

#[cfg(test)]
mod tests;
