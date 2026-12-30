use super::{
    MAX_SANDBOX_BLOCK_FRAMES, MAX_SANDBOX_PARAMS, PluginSandboxRunner, PureRustSandboxKernel,
    SandboxFaultCode, SandboxRtConfig, SandboxRtError, SandboxState,
};
use assert_no_alloc::assert_no_alloc;

fn default_config() -> SandboxRtConfig {
    SandboxRtConfig {
        sample_rate_hz: 48_000.0,
        smoothing_coeff: 0.25,
        max_output_abs: 2.0,
        budget_limit_units: 100,
        max_consecutive_faults: 3,
    }
}

struct GainKernel {
    reset_count: u32,
    last_param0: f32,
}

impl GainKernel {
    fn new() -> Self {
        Self {
            reset_count: 0,
            last_param0: 0.0,
        }
    }
}

impl PureRustSandboxKernel for GainKernel {
    fn reset(&mut self) {
        self.reset_count = self.reset_count.saturating_add(1);
    }

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        smoothed_params: &[f32; MAX_SANDBOX_PARAMS],
    ) -> SandboxFaultCode {
        let gain = smoothed_params[0];
        self.last_param0 = gain;
        for i in 0..in_l.len() {
            out_l[i] = in_l[i] * gain;
            out_r[i] = in_r[i] * gain;
        }
        SandboxFaultCode::None
    }
}

struct DirtyKernel {
    sample_l: f32,
    sample_r: f32,
    fault: SandboxFaultCode,
    reset_count: u32,
}

impl PureRustSandboxKernel for DirtyKernel {
    fn reset(&mut self) {
        self.reset_count = self.reset_count.saturating_add(1);
    }

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        _in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        _smoothed_params: &[f32; MAX_SANDBOX_PARAMS],
    ) -> SandboxFaultCode {
        for i in 0..in_l.len() {
            out_l[i] = self.sample_l;
            out_r[i] = self.sample_r;
        }
        self.fault
    }
}

#[test]
fn new_rejects_invalid_sample_rate() {
    for bad_rate in [0.0, -48_000.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut cfg = default_config();
        cfg.sample_rate_hz = bad_rate;
        assert!(matches!(
            PluginSandboxRunner::new(cfg),
            Err(SandboxRtError::InvalidSampleRate)
        ));
    }
}

#[test]
fn new_accepts_valid_config_and_initializes_telemetry() -> Result<(), SandboxRtError> {
    let runner = PluginSandboxRunner::new(default_config())?;
    let snap = runner.telemetry();
    assert_eq!(snap.state, SandboxState::Active);
    assert_eq!(snap.last_fault, SandboxFaultCode::None);
    assert_eq!(snap.processed_blocks, 0);
    assert_eq!(snap.fault_count, 0);
    assert_eq!(snap.sanitized_samples, 0);
    assert_eq!(snap.peak_budget_ratio, 0.0);
    assert_eq!(snap.max_abs_output, 0.0);
    Ok(())
}

#[test]
fn set_target_param_validates_bounds_and_sanitizes_values() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    assert_eq!(
        runner.set_target_param(MAX_SANDBOX_PARAMS, 0.5),
        Err(SandboxRtError::ParamIndexOutOfBounds)
    );
    runner.set_target_param(0, f32::NAN)?;
    runner.set_target_param(1, f32::INFINITY)?;
    runner.set_target_param(2, f32::MIN_POSITIVE * 0.5)?;
    let mut kernel = GainKernel::new();
    let in_l = [1.0f32; 4];
    let in_r = [1.0f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(kernel.last_param0, 0.0);
    assert_eq!(out_l, [0.0f32; 4]);
    Ok(())
}

#[test]
fn rt_zero_alloc_1024_blocks_of_256_frames() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    runner.set_target_param(0, 0.5)?;
    let mut kernel = GainKernel::new();
    let in_l = [0.25f32; 256];
    let in_r = [-0.25f32; 256];
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];

    let result = assert_no_alloc(|| {
        for _ in 0..1024 {
            runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 40)?;
        }
        Ok(())
    });
    result?;

    let snap = runner.telemetry();
    assert_eq!(snap.processed_blocks, 1024);
    assert_eq!(snap.fault_count, 0);
    assert_eq!(snap.state, SandboxState::Active);
    assert!((snap.peak_budget_ratio - 0.4).abs() < 1e-6);
    Ok(())
}

#[test]
fn parameter_smoothing_converges_monotonically() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    runner.set_target_param(0, 1.0)?;
    let mut kernel = GainKernel::new();
    let in_l = [1.0f32; 4];
    let in_r = [1.0f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    let mut prev = 0.0f32;
    for _ in 0..12 {
        runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
        assert!(kernel.last_param0 > prev);
        assert!(kernel.last_param0 <= 1.0);
        prev = kernel.last_param0;
    }
    assert!(prev > 0.95);
    Ok(())
}

#[test]
fn sanitizes_nan_and_inf_outputs_and_counts_samples() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = DirtyKernel {
        sample_l: f32::NAN,
        sample_r: f32::INFINITY,
        fault: SandboxFaultCode::None,
        reset_count: 0,
    };
    let in_l = [0.5f32; 8];
    let in_r = [-0.5f32; 8];
    let mut out_l = [1.0f32; 8];
    let mut out_r = [1.0f32; 8];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 20)?;
    assert_eq!(out_l, [0.0f32; 8]);
    assert_eq!(out_r, [0.0f32; 8]);
    let snap = runner.telemetry();
    assert_eq!(snap.last_fault, SandboxFaultCode::NonFiniteOutput);
    assert_eq!(snap.sanitized_samples, 16);
    assert_eq!(snap.fault_count, 1);

    kernel.sample_l = f32::NEG_INFINITY;
    kernel.sample_r = f32::NAN;
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 20)?;
    assert_eq!(out_l, [0.0f32; 8]);
    assert_eq!(out_r, [0.0f32; 8]);
    assert_eq!(runner.telemetry().sanitized_samples, 32);
    Ok(())
}

#[test]
fn sanitizes_denormal_outputs_and_records_denormal_burst() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let subnormal = f32::MIN_POSITIVE * 0.25;
    assert!(subnormal.is_subnormal());
    let mut kernel = DirtyKernel {
        sample_l: subnormal,
        sample_r: -subnormal,
        fault: SandboxFaultCode::None,
        reset_count: 0,
    };
    let in_l = [0.1f32; 4];
    let in_r = [0.2f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l, [0.0f32; 4]);
    assert_eq!(out_r, [0.0f32; 4]);
    let snap = runner.telemetry();
    assert_eq!(snap.last_fault, SandboxFaultCode::DenormalBurst);
    assert_eq!(snap.sanitized_samples, 8);
    assert_eq!(snap.fault_count, 1);
    Ok(())
}

#[test]
fn clamps_outputs_exceeding_max_output_abs() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = DirtyKernel {
        sample_l: 10.0,
        sample_r: -10.0,
        fault: SandboxFaultCode::None,
        reset_count: 0,
    };
    let in_l = [0.0f32; 4];
    let in_r = [0.0f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l, [2.0f32; 4]);
    assert_eq!(out_r, [-2.0f32; 4]);
    assert_eq!(runner.telemetry().max_abs_output, 2.0);
    assert_eq!(runner.telemetry().fault_count, 0);
    Ok(())
}

#[test]
fn budget_exceeded_triggers_fault_and_dry_bypass() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = GainKernel::new();
    let in_l = [0.3f32; 8];
    let in_r = [-0.4f32; 8];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);
    let snap = runner.telemetry();
    assert_eq!(snap.last_fault, SandboxFaultCode::BudgetExceeded);
    assert_eq!(snap.fault_count, 1);
    assert!((snap.peak_budget_ratio - 1.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn consecutive_faults_isolate_and_output_dry_bypass() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = DirtyKernel {
        sample_l: f32::NAN,
        sample_r: f32::NAN,
        fault: SandboxFaultCode::None,
        reset_count: 0,
    };
    let in_l = [0.2f32; 4];
    let in_r = [-0.3f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;

    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    assert_eq!(kernel.reset_count, 1);
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);

    let err = runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10);
    assert_eq!(err, Err(SandboxRtError::FaultIsolated));
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);
    Ok(())
}

#[test]
fn acknowledge_fault_and_recover_restores_active_state() -> Result<(), SandboxRtError> {
    let mut cfg = default_config();
    cfg.max_consecutive_faults = 1;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    runner.set_target_param(0, 1.0)?;

    let mut dirty = DirtyKernel {
        sample_l: f32::NAN,
        sample_r: f32::NAN,
        fault: SandboxFaultCode::None,
        reset_count: 0,
    };
    let in_l = [0.4f32; 4];
    let in_r = [-0.4f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut dirty, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);

    runner.acknowledge_fault_and_recover();
    let snap = runner.telemetry();
    assert_eq!(snap.state, SandboxState::Active);
    assert_eq!(snap.last_fault, SandboxFaultCode::None);
    assert_eq!(snap.fault_count, 1);

    let mut clean = GainKernel::new();
    runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    Ok(())
}

#[test]
fn safe_bypass_passes_dry_signal_and_preserves_isolation() -> Result<(), SandboxRtError> {
    let mut cfg = default_config();
    cfg.max_consecutive_faults = 1;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = GainKernel::new();
    let in_l = [0.6f32; 4];
    let in_r = [-0.6f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.set_safe_bypass(true);
    assert_eq!(runner.telemetry().state, SandboxState::SafeBypass);
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);

    runner.set_safe_bypass(false);
    assert_eq!(runner.telemetry().state, SandboxState::Active);

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 999)?;
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    runner.set_safe_bypass(false);
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    Ok(())
}

#[test]
fn block_too_large_returns_error() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = GainKernel::new();
    let large = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES + 1];
    let mut out_l = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES + 1];
    let mut out_r = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES + 1];

    let err = runner.process_block(&mut kernel, &large, &large, &mut out_l, &mut out_r, 10);
    assert_eq!(err, Err(SandboxRtError::BlockTooLarge));
    Ok(())
}

#[test]
fn mismatched_block_size_records_invalid_block_size_fault() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(default_config())?;
    let mut kernel = GainKernel::new();
    let in_l = [0.5f32; 8];
    let in_r = [-0.5f32; 4];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::InvalidBlockSize
    );
    assert_eq!(runner.telemetry().fault_count, 1);
    assert_eq!(&out_l[..4], &[0.5f32; 4]);
    assert_eq!(&out_r[..4], &[-0.5f32; 4]);
    Ok(())
}

#[test]
fn kernel_internal_trap_isolates_after_threshold() -> Result<(), SandboxRtError> {
    let mut cfg = default_config();
    cfg.max_consecutive_faults = 2;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = DirtyKernel {
        sample_l: 0.1,
        sample_r: 0.1,
        fault: SandboxFaultCode::InternalTrap,
        reset_count: 0,
    };
    let in_l = [0.2f32; 4];
    let in_r = [-0.2f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::InternalTrap
    );

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    assert_eq!(kernel.reset_count, 1);
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);
    Ok(())
}

#[test]
fn clean_block_resets_consecutive_fault_counter() -> Result<(), SandboxRtError> {
    let mut cfg = default_config();
    cfg.max_consecutive_faults = 2;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = GainKernel::new();
    let in_l = [0.2f32; 4];
    let in_r = [-0.2f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    assert_eq!(runner.telemetry().fault_count, 2);
    Ok(())
}
