#[path = "../src/plugin_sandbox_rt_dsp/mod.rs"]
mod plugin_sandbox_rt_dsp;

use assert_no_alloc::assert_no_alloc;
use plugin_sandbox_rt_dsp::{
    MAX_SANDBOX_BLOCK_FRAMES, MAX_SANDBOX_PARAMS, PluginSandboxRunner, PureRustSandboxKernel,
    SandboxFaultCode, SandboxRtConfig, SandboxRtError, SandboxState,
};

fn base_config() -> SandboxRtConfig {
    SandboxRtConfig {
        sample_rate_hz: 48_000.0,
        smoothing_coeff: 0.25,
        max_output_abs: 2.0,
        budget_limit_units: 100,
        max_consecutive_faults: 3,
    }
}

struct SpyGainKernel {
    process_calls: u64,
    reset_calls: u32,
    last_params: [f32; MAX_SANDBOX_PARAMS],
}

impl SpyGainKernel {
    fn new() -> Self {
        Self {
            process_calls: 0,
            reset_calls: 0,
            last_params: [0.0; MAX_SANDBOX_PARAMS],
        }
    }
}

impl PureRustSandboxKernel for SpyGainKernel {
    fn reset(&mut self) {
        self.reset_calls = self.reset_calls.saturating_add(1);
    }

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        smoothed_params: &[f32; MAX_SANDBOX_PARAMS],
    ) -> SandboxFaultCode {
        self.process_calls = self.process_calls.saturating_add(1);
        self.last_params = *smoothed_params;
        let gain = smoothed_params[0];
        for i in 0..in_l.len() {
            out_l[i] = in_l[i] * gain;
            out_r[i] = in_r[i] * gain;
        }
        SandboxFaultCode::None
    }
}

struct ScriptedKernel {
    next_l: f32,
    next_r: f32,
    next_fault: SandboxFaultCode,
    process_calls: u64,
    reset_calls: u32,
}

impl ScriptedKernel {
    fn new(next_l: f32, next_r: f32, next_fault: SandboxFaultCode) -> Self {
        Self {
            next_l,
            next_r,
            next_fault,
            process_calls: 0,
            reset_calls: 0,
        }
    }
}

impl PureRustSandboxKernel for ScriptedKernel {
    fn reset(&mut self) {
        self.reset_calls = self.reset_calls.saturating_add(1);
    }

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        _in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        _smoothed_params: &[f32; MAX_SANDBOX_PARAMS],
    ) -> SandboxFaultCode {
        self.process_calls = self.process_calls.saturating_add(1);
        for i in 0..in_l.len() {
            out_l[i] = self.next_l;
            out_r[i] = self.next_r;
        }
        self.next_fault
    }
}

struct PatternKernel {
    pattern_l: [f32; 4],
    pattern_r: [f32; 4],
    fault: SandboxFaultCode,
    reset_calls: u32,
}

impl PureRustSandboxKernel for PatternKernel {
    fn reset(&mut self) {
        self.reset_calls = self.reset_calls.saturating_add(1);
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
            out_l[i] = self.pattern_l[i % self.pattern_l.len()];
            out_r[i] = self.pattern_r[i % self.pattern_r.len()];
        }
        self.fault
    }
}

#[test]
fn integration_config_validation_and_fallbacks() -> Result<(), SandboxRtError> {
    for bad_rate in [
        0.0,
        -1.0,
        -48_000.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut cfg = base_config();
        cfg.sample_rate_hz = bad_rate;
        assert_eq!(
            PluginSandboxRunner::new(cfg).err(),
            Some(SandboxRtError::InvalidSampleRate)
        );
    }

    let mut fallback_cfg = base_config();
    fallback_cfg.smoothing_coeff = f32::NAN;
    fallback_cfg.max_output_abs = -3.0;
    let mut runner = PluginSandboxRunner::new(fallback_cfg)?;
    runner.set_target_param(0, 1.0)?;
    let mut kernel = ScriptedKernel::new(9.5, -9.5, SandboxFaultCode::None);
    let in_l = [0.25f32; 4];
    let in_r = [-0.25f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l, [4.0f32; 4]);
    assert_eq!(out_r, [-4.0f32; 4]);
    assert_eq!(runner.telemetry().max_abs_output, 4.0);

    let mut gain_kernel = SpyGainKernel::new();
    runner.process_block(&mut gain_kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(gain_kernel.last_params[0], 0.0);
    assert_eq!(out_l, [0.0f32; 4]);
    Ok(())
}

#[test]
fn integration_zero_alloc_across_steady_dirty_budget_and_recovery_paths()
-> Result<(), SandboxRtError> {
    let mut cfg = base_config();
    cfg.max_consecutive_faults = 2;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    runner.set_target_param(0, 0.75)?;
    runner.set_target_param(MAX_SANDBOX_PARAMS - 1, -0.5)?;
    let mut gain = SpyGainKernel::new();
    let mut dirty = ScriptedKernel::new(f32::NAN, f32::MIN_POSITIVE * 0.25, SandboxFaultCode::None);

    let in_l = [0.5f32; 256];
    let in_r = [-0.5f32; 256];
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];

    let result = assert_no_alloc(|| -> Result<(), SandboxRtError> {
        for i in 0..512u32 {
            let cost = if i % 64 == 0 { 120 } else { 50 };
            runner.process_block(&mut gain, &in_l, &in_r, &mut out_l, &mut out_r, cost)?;
        }
        runner.set_safe_bypass(true);
        runner.process_block(&mut gain, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
        runner.set_safe_bypass(false);

        runner.process_block(&mut dirty, &in_l, &in_r, &mut out_l, &mut out_r, 20)?;
        runner.process_block(&mut dirty, &in_l, &in_r, &mut out_l, &mut out_r, 20)?;
        let iso = runner.process_block(&mut gain, &in_l, &in_r, &mut out_l, &mut out_r, 20);
        assert_eq!(iso, Err(SandboxRtError::FaultIsolated));

        runner.acknowledge_fault_and_recover();
        runner.process_block(&mut gain, &in_l, &in_r, &mut out_l, &mut out_r, 30)?;
        Ok(())
    });
    result?;

    let snap = runner.telemetry();
    assert_eq!(snap.state, SandboxState::Active);
    assert_eq!(snap.processed_blocks, 517);
    assert_eq!(snap.last_fault, SandboxFaultCode::None);
    assert_eq!(dirty.reset_calls, 1);
    assert!((snap.peak_budget_ratio - 1.2).abs() < 1e-6);
    assert_eq!(snap.sanitized_samples, 1024);
    Ok(())
}

#[test]
fn integration_parameter_smoothing_clamping_and_sanitization() -> Result<(), SandboxRtError> {
    let mut cfg = base_config();
    cfg.smoothing_coeff = 2.5;
    let mut instant_runner = PluginSandboxRunner::new(cfg)?;
    assert_eq!(
        instant_runner.set_target_param(MAX_SANDBOX_PARAMS, 1.0),
        Err(SandboxRtError::ParamIndexOutOfBounds)
    );
    instant_runner.set_target_param(0, 0.8)?;
    instant_runner.set_target_param(1, f32::NAN)?;
    instant_runner.set_target_param(2, f32::INFINITY)?;
    instant_runner.set_target_param(3, f32::NEG_INFINITY)?;
    instant_runner.set_target_param(4, f32::MIN_POSITIVE * 0.5)?;
    instant_runner.set_target_param(5, -0.0)?;
    instant_runner.set_target_param(MAX_SANDBOX_PARAMS - 1, -0.6)?;

    let mut kernel = SpyGainKernel::new();
    let in_l = [1.0f32; 4];
    let in_r = [-1.0f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    instant_runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;

    assert_eq!(kernel.last_params[0], 0.8);
    assert_eq!(kernel.last_params[MAX_SANDBOX_PARAMS - 1], -0.6);
    for value in &kernel.last_params[1..=5] {
        assert_eq!(value.to_bits(), 0.0f32.to_bits());
    }

    let mut smooth_runner = PluginSandboxRunner::new(base_config())?;
    smooth_runner.set_target_param(0, 1.0)?;
    let mut prev = 0.0f32;
    for _ in 0..10 {
        smooth_runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
        let current = kernel.last_params[0];
        assert!(current > prev && current <= 1.0);
        prev = current;
    }

    smooth_runner.set_target_param(0, 0.0)?;
    for _ in 0..10 {
        smooth_runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
        let current = kernel.last_params[0];
        assert!(current < prev && current >= 0.0);
        prev = current;
    }
    assert!(prev < 0.06);
    Ok(())
}

#[test]
fn integration_full_chain_sanitization_counts_active_and_dry_bypass() -> Result<(), SandboxRtError>
{
    let subnormal = f32::MIN_POSITIVE * 0.25;
    assert!(subnormal.is_subnormal());

    let mut cfg = base_config();
    cfg.max_consecutive_faults = 5;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut pattern = PatternKernel {
        pattern_l: [f32::NAN, f32::INFINITY, subnormal, -0.0],
        pattern_r: [f32::NEG_INFINITY, -subnormal, -0.0, 0.5],
        fault: SandboxFaultCode::None,
        reset_calls: 0,
    };
    let in_l = [f32::NAN, subnormal, -0.0, 3.5];
    let in_r = [f32::INFINITY, -subnormal, -3.5, 0.25];
    let mut out_l = [1.0f32; 4];
    let mut out_r = [1.0f32; 4];

    runner.process_block(&mut pattern, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l[0].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[1].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[2].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[3].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[0].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[1].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[2].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[3], 0.5);
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::NonFiniteOutput
    );
    assert_eq!(runner.telemetry().sanitized_samples, 5);
    assert_eq!(runner.telemetry().max_abs_output, 0.5);

    runner.set_safe_bypass(true);
    runner.process_block(&mut pattern, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(out_l[0].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[1].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[2].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_l[3], 2.0);
    assert_eq!(out_r[0].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[1].to_bits(), 0.0f32.to_bits());
    assert_eq!(out_r[2], -2.0);
    assert_eq!(out_r[3], 0.25);
    assert_eq!(runner.telemetry().sanitized_samples, 9);
    assert_eq!(runner.telemetry().max_abs_output, 2.0);

    runner.set_safe_bypass(false);
    runner.process_block(&mut pattern, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::BudgetExceeded
    );
    assert_eq!(runner.telemetry().sanitized_samples, 13);
    assert_eq!(out_l[3], 2.0);
    assert_eq!(out_r[2], -2.0);
    Ok(())
}

#[test]
fn integration_fault_precedence_and_denormal_burst_detection() -> Result<(), SandboxRtError> {
    let subnormal = f32::MIN_POSITIVE * 0.5;
    let mut cfg = base_config();
    cfg.max_consecutive_faults = 4;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = ScriptedKernel::new(f32::NAN, subnormal, SandboxFaultCode::InternalTrap);
    let in_l = [0.1f32; 4];
    let in_r = [-0.1f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::InternalTrap
    );
    assert_eq!(runner.telemetry().sanitized_samples, 8);

    kernel.next_fault = SandboxFaultCode::None;
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::NonFiniteOutput
    );
    assert_eq!(runner.telemetry().sanitized_samples, 16);

    kernel.next_l = subnormal;
    kernel.next_r = -subnormal;
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::DenormalBurst
    );
    assert_eq!(runner.telemetry().sanitized_samples, 24);
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    Ok(())
}

#[test]
fn integration_output_limiter_tracks_peak_without_faulting() -> Result<(), SandboxRtError> {
    let mut cfg = base_config();
    cfg.max_output_abs = 1.25;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = ScriptedKernel::new(5.0, -3.0, SandboxFaultCode::None);
    let in_l = [0.0f32; 8];
    let in_r = [0.0f32; 8];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 25)?;
    assert_eq!(out_l, [1.25f32; 8]);
    assert_eq!(out_r, [-1.25f32; 8]);
    assert_eq!(runner.telemetry().max_abs_output, 1.25);
    assert_eq!(runner.telemetry().fault_count, 0);
    assert_eq!(runner.telemetry().sanitized_samples, 0);

    kernel.next_l = 0.25;
    kernel.next_r = -0.25;
    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 25)?;
    assert_eq!(out_l, [0.25f32; 8]);
    assert_eq!(out_r, [-0.25f32; 8]);
    assert_eq!(runner.telemetry().max_abs_output, 1.25);
    Ok(())
}

#[test]
fn integration_budget_limit_boundary_and_zero_budget() -> Result<(), SandboxRtError> {
    let mut runner = PluginSandboxRunner::new(base_config())?;
    runner.set_target_param(0, 0.5)?;
    let mut kernel = SpyGainKernel::new();
    let in_l = [0.8f32; 4];
    let in_r = [-0.8f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 100)?;
    assert_eq!(kernel.process_calls, 1);
    assert_eq!(runner.telemetry().fault_count, 0);
    assert!((runner.telemetry().peak_budget_ratio - 1.0).abs() < 1e-6);

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 101)?;
    assert_eq!(kernel.process_calls, 1);
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::BudgetExceeded
    );
    assert!((runner.telemetry().peak_budget_ratio - 1.01).abs() < 1e-6);

    runner.process_block(&mut kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert!((runner.telemetry().peak_budget_ratio - 1.01).abs() < 1e-6);

    let mut zero_cfg = base_config();
    zero_cfg.budget_limit_units = 0;
    let mut zero_runner = PluginSandboxRunner::new(zero_cfg)?;
    let mut zero_kernel = SpyGainKernel::new();
    zero_runner.process_block(&mut zero_kernel, &in_l, &in_r, &mut out_l, &mut out_r, 1)?;
    assert_eq!(zero_kernel.process_calls, 0);
    assert_eq!(
        zero_runner.telemetry().last_fault,
        SandboxFaultCode::BudgetExceeded
    );
    assert_eq!(zero_runner.telemetry().peak_budget_ratio, 0.0);
    Ok(())
}

#[test]
fn integration_block_size_boundaries_and_mismatch_isolation() -> Result<(), SandboxRtError> {
    let mut cfg = base_config();
    cfg.max_consecutive_faults = 2;
    let mut runner = PluginSandboxRunner::new(cfg)?;
    let mut kernel = SpyGainKernel::new();

    let empty: [f32; 0] = [];
    let mut empty_out_l: [f32; 0] = [];
    let mut empty_out_r: [f32; 0] = [];
    runner.process_block(
        &mut kernel,
        &empty,
        &empty,
        &mut empty_out_l,
        &mut empty_out_r,
        10,
    )?;
    assert_eq!(runner.telemetry().processed_blocks, 0);
    assert_eq!(kernel.process_calls, 0);

    let max_in = vec![0.25f32; MAX_SANDBOX_BLOCK_FRAMES];
    let mut max_out_l = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES];
    let mut max_out_r = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES];
    runner.process_block(
        &mut kernel,
        &max_in,
        &max_in,
        &mut max_out_l,
        &mut max_out_r,
        10,
    )?;
    assert_eq!(runner.telemetry().processed_blocks, 1);

    let too_big = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES + 1];
    let mut big_out = vec![0.0f32; MAX_SANDBOX_BLOCK_FRAMES + 1];
    assert_eq!(
        runner.process_block(
            &mut kernel,
            &too_big,
            &max_in,
            &mut max_out_l,
            &mut max_out_r,
            10
        ),
        Err(SandboxRtError::BlockTooLarge)
    );
    assert_eq!(
        runner.process_block(
            &mut kernel,
            &max_in,
            &max_in,
            &mut big_out,
            &mut max_out_r,
            10
        ),
        Err(SandboxRtError::BlockTooLarge)
    );

    let short = [0.5f32; 3];
    let long = [0.7f32; 6];
    let mut out_l = [0.0f32; 6];
    let mut out_r = [0.0f32; 6];
    runner.process_block(&mut kernel, &long, &short, &mut out_l, &mut out_r, 10)?;
    assert_eq!(
        runner.telemetry().last_fault,
        SandboxFaultCode::InvalidBlockSize
    );
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    assert_eq!(&out_l[..3], &[0.7f32; 3]);
    assert_eq!(&out_r[..3], &[0.5f32; 3]);

    runner.process_block(&mut kernel, &long, &short, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    assert_eq!(kernel.reset_calls, 1);
    Ok(())
}

#[test]
fn integration_mixed_consecutive_faults_isolate_and_explicit_recovery() -> Result<(), SandboxRtError>
{
    let mut cfg = base_config();
    cfg.max_consecutive_faults = 0;
    let mut one_shot = PluginSandboxRunner::new(cfg)?;
    let mut k1 = ScriptedKernel::new(0.1, 0.1, SandboxFaultCode::InternalTrap);
    let in_l = [0.3f32; 4];
    let in_r = [-0.3f32; 4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    one_shot.process_block(&mut k1, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(one_shot.telemetry().state, SandboxState::FaultIsolated);
    assert_eq!(k1.reset_calls, 1);

    let mut runner = PluginSandboxRunner::new(base_config())?;
    runner.set_target_param(0, 0.5)?;
    let mut clean = SpyGainKernel::new();
    let mut nan_kernel = ScriptedKernel::new(f32::NAN, 0.0, SandboxFaultCode::None);

    runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    runner.process_block(&mut nan_kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);

    runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(runner.telemetry().state, SandboxState::Active);

    runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 150)?;
    runner.process_block(&mut nan_kernel, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    let mut trap = ScriptedKernel::new(0.2, 0.2, SandboxFaultCode::InternalTrap);
    runner.process_block(&mut trap, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;

    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    assert_eq!(trap.reset_calls, 1);
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);

    runner.set_safe_bypass(true);
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);
    runner.set_safe_bypass(false);
    assert_eq!(runner.telemetry().state, SandboxState::FaultIsolated);

    let blocked_calls = clean.process_calls;
    assert_eq!(
        runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 10),
        Err(SandboxRtError::FaultIsolated)
    );
    assert_eq!(clean.process_calls, blocked_calls);
    assert_eq!(out_l, in_l);
    assert_eq!(out_r, in_r);

    let before_recover = runner.telemetry();
    runner.acknowledge_fault_and_recover();
    let after_recover = runner.telemetry();
    assert_eq!(after_recover.state, SandboxState::Active);
    assert_eq!(after_recover.last_fault, SandboxFaultCode::None);
    assert_eq!(after_recover.fault_count, before_recover.fault_count);
    assert_eq!(
        after_recover.processed_blocks,
        before_recover.processed_blocks
    );
    assert_eq!(
        after_recover.sanitized_samples,
        before_recover.sanitized_samples
    );
    assert_eq!(
        after_recover.peak_budget_ratio,
        before_recover.peak_budget_ratio
    );

    runner.process_block(&mut clean, &in_l, &in_r, &mut out_l, &mut out_r, 10)?;
    assert_eq!(clean.process_calls, blocked_calls + 1);
    assert_eq!(runner.telemetry().state, SandboxState::Active);
    Ok(())
}
