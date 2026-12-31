use core::fmt;

pub const MAX_BRIDGE_BLOCK_FRAMES: usize = 2048;
pub const MAX_BRIDGE_PARAMS: usize = 64;
pub const DEFAULT_BYPASS_FADE_FRAMES: usize = 64;
pub const DEFAULT_MAX_OUTPUT_ABS: f32 = 4.0;
pub const DEFAULT_PPQ: u32 = 960;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const DEFAULT_MAX_CONSECUTIVE_FAULTS: u16 = 3;
pub const MAX_RT_DEVIATION_EPS: f32 = 1e-6;

const CERT_SEED: u64 = 0x5742_4F58_5344_4B31;
const PROBE_FRAMES: usize = 64;
const CERT_TOTAL_FRAMES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeState {
    Active,
    SafeBypass,
    FaultIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeFaultCode {
    None,
    TimeoutExceeded,
    NonFiniteOutput,
    DenormalBurst,
    InvalidBlockSize,
    InternalTrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeError {
    InvalidSampleRate,
    BlockTooLarge,
    ParamIndexOutOfBounds,
    InvalidTransport,
    FaultIsolated,
    InvalidBlockSize,
    InvalidTotalFrames,
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率参数非法，必须为有限正数",
            Self::BlockTooLarge => "音频块长度超过沙箱上限",
            Self::ParamIndexOutOfBounds => "参数索引超出允许范围",
            Self::InvalidTransport => "走带时钟快照参数非法",
            Self::FaultIsolated => "扩展沙箱已进入故障隔离状态",
            Self::InvalidBlockSize => "认证块长度必须大于零且不超过上限",
            Self::InvalidTotalFrames => "认证总帧数必须大于零且不超过上限",
        };
        f.write_str(message)
    }
}

impl std::error::Error for BridgeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSnapshot {
    pub ppq: u32,
    pub tick: u64,
    pub sample_frame: u64,
    pub sample_rate_hz: f32,
    pub bpm_milli: u32,
    pub is_playing: bool,
}

impl TransportSnapshot {
    pub const fn new(
        ppq: u32,
        tick: u64,
        sample_frame: u64,
        sample_rate_hz: f32,
        bpm_milli: u32,
        is_playing: bool,
    ) -> Self {
        Self {
            ppq,
            tick,
            sample_frame,
            sample_rate_hz,
            bpm_milli,
            is_playing,
        }
    }

    pub fn validate(&self) -> Result<(), BridgeError> {
        if self.ppq == 0
            || self.bpm_milli == 0
            || !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz <= 0.0
        {
            return Err(BridgeError::InvalidTransport);
        }
        Ok(())
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            tick: 0,
            sample_frame: 0,
            sample_rate_hz,
            bpm_milli: DEFAULT_BPM_MILLI,
            is_playing: true,
        }
    }
}

impl Default for TransportSnapshot {
    fn default() -> Self {
        Self::with_sample_rate(48_000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeConfig {
    pub sample_rate_hz: f32,
    pub smoothing_coeff: f32,
    pub max_output_abs: f32,
    pub budget_limit_units: u32,
    pub max_consecutive_faults: u16,
    pub bypass_fade_frames: usize,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            smoothing_coeff: 0.25,
            max_output_abs: DEFAULT_MAX_OUTPUT_ABS,
            budget_limit_units: 1000,
            max_consecutive_faults: DEFAULT_MAX_CONSECUTIVE_FAULTS,
            bypass_fade_frames: DEFAULT_BYPASS_FADE_FRAMES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeTelemetrySnapshot {
    pub state: BridgeState,
    pub last_fault: BridgeFaultCode,
    pub processed_blocks: u64,
    pub fault_count: u32,
    pub timeout_count: u64,
    pub sanitized_samples: u64,
    pub non_finite_count: u64,
    pub denormal_count: u64,
    pub peak_budget_ratio: f32,
    pub max_abs_output: f32,
    pub bypass_mix: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtensionCertReport {
    pub sample_rate_hz: f32,
    pub zero_nan_inf: bool,
    pub denormal_safe: bool,
    pub offline_bit_exact: bool,
    pub rt_vs_offline_max_delta: f32,
    pub peak_block_budget_ratio: f32,
    pub timeout_isolation_verified: bool,
    pub cert_score: u8,
    pub passed: bool,
}

pub trait MonoExtensionProcessor {
    fn reset(&mut self, sample_rate_hz: f32);
    fn set_param_normalized(&mut self, param_index: usize, value: f32);
    fn process_mono_block(&mut self, input: &[f32], output: &mut [f32]);
}

pub trait StereoExtensionKernel {
    fn reset(&mut self, sample_rate_hz: f32);
    fn set_param_normalized(&mut self, param_index: usize, value: f32);
    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        smoothed_params: &[f32; MAX_BRIDGE_PARAMS],
        transport: &TransportSnapshot,
    ) -> BridgeFaultCode;
}

pub struct WhiteboxToSandboxAdapter<E> {
    left: E,
    right: E,
    last_params: [f32; MAX_BRIDGE_PARAMS],
}

impl<E> WhiteboxToSandboxAdapter<E> {
    pub fn new(left: E, right: E) -> Self {
        Self {
            left,
            right,
            last_params: [0.0; MAX_BRIDGE_PARAMS],
        }
    }

    pub fn into_parts(self) -> (E, E) {
        (self.left, self.right)
    }
}

impl<E: MonoExtensionProcessor> StereoExtensionKernel for WhiteboxToSandboxAdapter<E> {
    fn reset(&mut self, sample_rate_hz: f32) {
        self.left.reset(sample_rate_hz);
        self.right.reset(sample_rate_hz);
    }

    fn set_param_normalized(&mut self, param_index: usize, value: f32) {
        if param_index < MAX_BRIDGE_PARAMS {
            let clean = normalize_unit_param(value);
            self.last_params[param_index] = clean;
            self.left.set_param_normalized(param_index, clean);
            self.right.set_param_normalized(param_index, clean);
        }
    }

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        smoothed_params: &[f32; MAX_BRIDGE_PARAMS],
        transport: &TransportSnapshot,
    ) -> BridgeFaultCode {
        if transport.validate().is_err() {
            return BridgeFaultCode::InternalTrap;
        }
        let frames = in_l.len();
        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            return BridgeFaultCode::InvalidBlockSize;
        }
        for idx in 0..MAX_BRIDGE_PARAMS {
            let value = normalize_unit_param(smoothed_params[idx]);
            if value != self.last_params[idx] {
                self.last_params[idx] = value;
                self.left.set_param_normalized(idx, value);
                self.right.set_param_normalized(idx, value);
            }
        }
        self.left.process_mono_block(in_l, out_l);
        self.right.process_mono_block(in_r, out_r);
        BridgeFaultCode::None
    }
}

pub struct ExtensionRtBridge {
    config: BridgeConfig,
    target_params: [f32; MAX_BRIDGE_PARAMS],
    current_params: [f32; MAX_BRIDGE_PARAMS],
    dry_l: [f32; MAX_BRIDGE_BLOCK_FRAMES],
    dry_r: [f32; MAX_BRIDGE_BLOCK_FRAMES],
    wet_l: [f32; MAX_BRIDGE_BLOCK_FRAMES],
    wet_r: [f32; MAX_BRIDGE_BLOCK_FRAMES],
    state: BridgeState,
    last_fault: BridgeFaultCode,
    consecutive_faults: u16,
    processed_blocks: u64,
    fault_count: u32,
    timeout_count: u64,
    sanitized_samples: u64,
    non_finite_count: u64,
    denormal_count: u64,
    peak_budget_ratio: f32,
    max_abs_output: f32,
    bypass_mix: f32,
}

impl ExtensionRtBridge {
    pub fn new(config: BridgeConfig) -> Result<Self, BridgeError> {
        if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
            return Err(BridgeError::InvalidSampleRate);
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

        let bypass_fade_frames = config.bypass_fade_frames.max(1);

        Ok(Self {
            config: BridgeConfig {
                sample_rate_hz: config.sample_rate_hz,
                smoothing_coeff,
                max_output_abs,
                budget_limit_units: config.budget_limit_units,
                max_consecutive_faults: config.max_consecutive_faults,
                bypass_fade_frames,
            },
            target_params: [0.0; MAX_BRIDGE_PARAMS],
            current_params: [0.0; MAX_BRIDGE_PARAMS],
            dry_l: [0.0; MAX_BRIDGE_BLOCK_FRAMES],
            dry_r: [0.0; MAX_BRIDGE_BLOCK_FRAMES],
            wet_l: [0.0; MAX_BRIDGE_BLOCK_FRAMES],
            wet_r: [0.0; MAX_BRIDGE_BLOCK_FRAMES],
            state: BridgeState::Active,
            last_fault: BridgeFaultCode::None,
            consecutive_faults: 0,
            processed_blocks: 0,
            fault_count: 0,
            timeout_count: 0,
            sanitized_samples: 0,
            non_finite_count: 0,
            denormal_count: 0,
            peak_budget_ratio: 0.0,
            max_abs_output: 0.0,
            bypass_mix: 0.0,
        })
    }

    pub fn state(&self) -> BridgeState {
        self.state
    }

    pub fn set_target_param(&mut self, index: usize, value: f32) -> Result<(), BridgeError> {
        let Some(slot) = self.target_params.get_mut(index) else {
            return Err(BridgeError::ParamIndexOutOfBounds);
        };
        *slot = normalize_unit_param(value);
        Ok(())
    }

    pub fn current_param(&self, index: usize) -> Result<f32, BridgeError> {
        let Some(slot) = self.current_params.get(index) else {
            return Err(BridgeError::ParamIndexOutOfBounds);
        };
        Ok(*slot)
    }

    pub fn set_safe_bypass(&mut self, enabled: bool) {
        if self.state == BridgeState::FaultIsolated {
            return;
        }
        self.state = if enabled {
            BridgeState::SafeBypass
        } else {
            BridgeState::Active
        };
    }

    pub fn enter_fault_isolation(&mut self, fault: BridgeFaultCode) {
        self.state = BridgeState::FaultIsolated;
        self.last_fault = fault;
        self.fault_count = self.fault_count.saturating_add(1);
    }

    pub fn acknowledge_fault_and_recover<K: StereoExtensionKernel>(&mut self, kernel: &mut K) {
        self.state = BridgeState::Active;
        self.consecutive_faults = 0;
        self.last_fault = BridgeFaultCode::None;
        kernel.reset(self.config.sample_rate_hz);
    }

    pub fn telemetry(&self) -> BridgeTelemetrySnapshot {
        BridgeTelemetrySnapshot {
            state: self.state,
            last_fault: self.last_fault,
            processed_blocks: self.processed_blocks,
            fault_count: self.fault_count,
            timeout_count: self.timeout_count,
            sanitized_samples: self.sanitized_samples,
            non_finite_count: self.non_finite_count,
            denormal_count: self.denormal_count,
            peak_budget_ratio: self.peak_budget_ratio,
            max_abs_output: self.max_abs_output,
            bypass_mix: self.bypass_mix,
        }
    }

    pub fn process_stereo_block<K: StereoExtensionKernel>(
        &mut self,
        kernel: &mut K,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        transport: &TransportSnapshot,
        reported_cost_units: u32,
    ) -> Result<(), BridgeError> {
        transport.validate()?;

        let frames = in_l.len();
        if frames > MAX_BRIDGE_BLOCK_FRAMES
            || in_r.len() > MAX_BRIDGE_BLOCK_FRAMES
            || out_l.len() > MAX_BRIDGE_BLOCK_FRAMES
            || out_r.len() > MAX_BRIDGE_BLOCK_FRAMES
        {
            return Err(BridgeError::BlockTooLarge);
        }

        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            let safe_frames = frames.min(in_r.len()).min(out_l.len()).min(out_r.len());
            self.copy_dry_sanitized(in_l, in_r, out_l, out_r, safe_frames);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            self.record_fault(BridgeFaultCode::InvalidBlockSize, kernel);
            return Ok(());
        }

        if frames == 0 {
            return Ok(());
        }

        self.capture_dry_sanitized(in_l, in_r, frames);

        if self.state == BridgeState::FaultIsolated {
            self.render_bypass_fade(out_l, out_r, frames, true, 1.0);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            return Err(BridgeError::FaultIsolated);
        }

        self.smooth_params();

        if self.state == BridgeState::SafeBypass {
            self.render_bypass_fade(out_l, out_r, frames, true, 1.0);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            return Ok(());
        }

        self.update_budget_ratio(reported_cost_units);
        if self.config.budget_limit_units > 0
            && reported_cost_units > self.config.budget_limit_units
        {
            self.timeout_count = self.timeout_count.saturating_add(1);
            self.record_fault(BridgeFaultCode::TimeoutExceeded, kernel);
            self.render_bypass_fade(out_l, out_r, frames, true, 1.0);
            self.processed_blocks = self.processed_blocks.saturating_add(1);
            return Ok(());
        }

        let kernel_fault = kernel.process_stereo_block(
            in_l,
            in_r,
            &mut self.wet_l[..frames],
            &mut self.wet_r[..frames],
            &self.current_params,
            transport,
        );

        let (nf_count, dn_count, block_max_abs) = sanitize_stereo_slices(
            &mut self.wet_l[..frames],
            &mut self.wet_r[..frames],
            frames,
            self.config.max_output_abs,
        );

        self.non_finite_count = self.non_finite_count.saturating_add(nf_count);
        self.denormal_count = self.denormal_count.saturating_add(dn_count);
        self.sanitized_samples = self
            .sanitized_samples
            .saturating_add(nf_count)
            .saturating_add(dn_count);
        if block_max_abs > self.max_abs_output {
            self.max_abs_output = block_max_abs;
        }

        let effective_fault = if kernel_fault != BridgeFaultCode::None {
            kernel_fault
        } else if nf_count > 0 {
            BridgeFaultCode::NonFiniteOutput
        } else if dn_count > 0 {
            BridgeFaultCode::DenormalBurst
        } else {
            BridgeFaultCode::None
        };

        self.processed_blocks = self.processed_blocks.saturating_add(1);

        if effective_fault != BridgeFaultCode::None {
            let isolated_now = self.record_fault(effective_fault, kernel);
            if isolated_now {
                self.render_bypass_fade(out_l, out_r, frames, true, 1.0);
            } else {
                self.render_bypass_fade(out_l, out_r, frames, false, 0.0);
            }
        } else {
            self.consecutive_faults = 0;
            self.render_bypass_fade(out_l, out_r, frames, false, 0.0);
        }

        Ok(())
    }

    fn smooth_params(&mut self) {
        let coeff = self.config.smoothing_coeff;
        for idx in 0..MAX_BRIDGE_PARAMS {
            let target = self.target_params[idx];
            let current = self.current_params[idx];
            let next = current + coeff * (target - current);
            self.current_params[idx] = normalize_unit_param(next);
        }
    }

    fn update_budget_ratio(&mut self, reported_cost_units: u32) {
        if self.config.budget_limit_units == 0 {
            return;
        }
        let ratio = (reported_cost_units as f32) / (self.config.budget_limit_units as f32);
        if ratio.is_finite() && ratio > self.peak_budget_ratio {
            self.peak_budget_ratio = ratio;
        }
    }

    fn capture_dry_sanitized(&mut self, in_l: &[f32], in_r: &[f32], frames: usize) {
        let max_abs = self.config.max_output_abs;
        let mut nf_total = 0_u64;
        let mut dn_total = 0_u64;
        let mut block_max = 0.0_f32;
        for idx in 0..frames {
            let (cl, nfl, dnl) = sanitize_sample(in_l[idx], max_abs);
            let (cr, nfr, dnr) = sanitize_sample(in_r[idx], max_abs);
            self.dry_l[idx] = cl;
            self.dry_r[idx] = cr;
            if nfl {
                nf_total = nf_total.saturating_add(1);
            }
            if nfr {
                nf_total = nf_total.saturating_add(1);
            }
            if dnl {
                dn_total = dn_total.saturating_add(1);
            }
            if dnr {
                dn_total = dn_total.saturating_add(1);
            }
            let peak = cl.abs().max(cr.abs());
            if peak > block_max {
                block_max = peak;
            }
        }
        self.non_finite_count = self.non_finite_count.saturating_add(nf_total);
        self.denormal_count = self.denormal_count.saturating_add(dn_total);
        self.sanitized_samples = self
            .sanitized_samples
            .saturating_add(nf_total)
            .saturating_add(dn_total);
        if block_max > self.max_abs_output {
            self.max_abs_output = block_max;
        }
    }

    fn copy_dry_sanitized(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        frames: usize,
    ) {
        let max_abs = self.config.max_output_abs;
        let mut nf_total = 0_u64;
        let mut dn_total = 0_u64;
        let mut block_max = 0.0_f32;
        for idx in 0..frames {
            let (cl, nfl, dnl) = sanitize_sample(in_l[idx], max_abs);
            let (cr, nfr, dnr) = sanitize_sample(in_r[idx], max_abs);
            out_l[idx] = cl;
            out_r[idx] = cr;
            if nfl {
                nf_total = nf_total.saturating_add(1);
            }
            if nfr {
                nf_total = nf_total.saturating_add(1);
            }
            if dnl {
                dn_total = dn_total.saturating_add(1);
            }
            if dnr {
                dn_total = dn_total.saturating_add(1);
            }
            let peak = cl.abs().max(cr.abs());
            if peak > block_max {
                block_max = peak;
            }
        }
        self.non_finite_count = self.non_finite_count.saturating_add(nf_total);
        self.denormal_count = self.denormal_count.saturating_add(dn_total);
        self.sanitized_samples = self
            .sanitized_samples
            .saturating_add(nf_total)
            .saturating_add(dn_total);
        if block_max > self.max_abs_output {
            self.max_abs_output = block_max;
        }
        self.bypass_mix = 1.0;
    }

    fn render_bypass_fade(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
        frames: usize,
        dry_only: bool,
        target_mix: f32,
    ) {
        let step = 1.0_f32 / (self.config.bypass_fade_frames.max(1) as f32);
        let max_abs = self.config.max_output_abs;
        let mut mix = self.bypass_mix.clamp(0.0, 1.0);
        let mut block_max = 0.0_f32;
        for idx in 0..frames {
            mix = step_toward(mix, target_mix, step);
            let dl = self.dry_l[idx];
            let dr = self.dry_r[idx];
            let (raw_l, raw_r) = if dry_only {
                (dl, dr)
            } else {
                let wet_gain = 1.0_f32 - mix;
                (
                    self.wet_l[idx] * wet_gain + dl * mix,
                    self.wet_r[idx] * wet_gain + dr * mix,
                )
            };
            let (cl, _, _) = sanitize_sample(raw_l, max_abs);
            let (cr, _, _) = sanitize_sample(raw_r, max_abs);
            out_l[idx] = cl;
            out_r[idx] = cr;
            let peak = cl.abs().max(cr.abs());
            if peak > block_max {
                block_max = peak;
            }
        }
        self.bypass_mix = mix;
        if block_max > self.max_abs_output {
            self.max_abs_output = block_max;
        }
    }

    fn record_fault<K: StereoExtensionKernel>(
        &mut self,
        fault: BridgeFaultCode,
        kernel: &mut K,
    ) -> bool {
        self.last_fault = fault;
        self.fault_count = self.fault_count.saturating_add(1);
        self.consecutive_faults = self.consecutive_faults.saturating_add(1);
        let limit = self.config.max_consecutive_faults.max(1);
        if self.consecutive_faults >= limit {
            self.state = BridgeState::FaultIsolated;
            kernel.reset(self.config.sample_rate_hz);
            return true;
        }
        false
    }
}

pub fn run_deterministic_cert<K: StereoExtensionKernel>(
    kernel: &mut K,
    sample_rate_hz: f32,
    block_size: usize,
    total_frames: usize,
) -> Result<ExtensionCertReport, BridgeError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(BridgeError::InvalidSampleRate);
    }
    if block_size == 0 || block_size > MAX_BRIDGE_BLOCK_FRAMES {
        return Err(BridgeError::InvalidBlockSize);
    }
    if total_frames == 0 || total_frames > CERT_TOTAL_FRAMES {
        return Err(BridgeError::InvalidTotalFrames);
    }

    let mut ex_l = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut ex_r = [0.0_f32; CERT_TOTAL_FRAMES];
    fill_deterministic_excitation(&mut ex_l[..total_frames], &mut ex_r[..total_frames]);

    let mut rt_l = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut rt_r = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut off_a_l = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut off_a_r = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut off_b_l = [0.0_f32; CERT_TOTAL_FRAMES];
    let mut off_b_r = [0.0_f32; CERT_TOTAL_FRAMES];

    let transport = TransportSnapshot::with_sample_rate(sample_rate_hz);
    let config = BridgeConfig {
        sample_rate_hz,
        smoothing_coeff: 1.0,
        max_output_abs: DEFAULT_MAX_OUTPUT_ABS,
        budget_limit_units: 1000,
        max_consecutive_faults: 2,
        bypass_fade_frames: 16,
    };

    let mut rt_bridge = ExtensionRtBridge::new(config)?;
    kernel.reset(sample_rate_hz);
    let mut offset = 0_usize;
    while offset < total_frames {
        let end = offset.saturating_add(block_size).min(total_frames);
        let frame_transport = TransportSnapshot {
            sample_frame: offset as u64,
            ..transport
        };
        rt_bridge.process_stereo_block(
            kernel,
            &ex_l[offset..end],
            &ex_r[offset..end],
            &mut rt_l[offset..end],
            &mut rt_r[offset..end],
            &frame_transport,
            100,
        )?;
        offset = end;
    }

    let mut off_bridge_a = ExtensionRtBridge::new(config)?;
    kernel.reset(sample_rate_hz);
    off_bridge_a.process_stereo_block(
        kernel,
        &ex_l[..total_frames],
        &ex_r[..total_frames],
        &mut off_a_l[..total_frames],
        &mut off_a_r[..total_frames],
        &transport,
        100,
    )?;

    let mut off_bridge_b = ExtensionRtBridge::new(config)?;
    kernel.reset(sample_rate_hz);
    off_bridge_b.process_stereo_block(
        kernel,
        &ex_l[..total_frames],
        &ex_r[..total_frames],
        &mut off_b_l[..total_frames],
        &mut off_b_r[..total_frames],
        &transport,
        100,
    )?;

    let mut offline_bit_exact = true;
    let mut zero_nan_inf = true;
    let mut denormal_safe = true;
    let mut rt_vs_offline_max_delta = 0.0_f32;

    for idx in 0..total_frames {
        if off_a_l[idx].to_bits() != off_b_l[idx].to_bits()
            || off_a_r[idx].to_bits() != off_b_r[idx].to_bits()
        {
            offline_bit_exact = false;
        }
        let samples = [rt_l[idx], rt_r[idx], off_a_l[idx], off_a_r[idx]];
        for sample in samples {
            if !sample.is_finite() {
                zero_nan_inf = false;
            } else if sample.is_subnormal() {
                denormal_safe = false;
            }
        }
        let dl = (rt_l[idx] - off_a_l[idx]).abs();
        let dr = (rt_r[idx] - off_a_r[idx]).abs();
        let delta = dl.max(dr);
        if !delta.is_finite() {
            zero_nan_inf = false;
            rt_vs_offline_max_delta = f32::INFINITY;
        } else if delta > rt_vs_offline_max_delta {
            rt_vs_offline_max_delta = delta;
        }
    }

    let mut probe_in_l = [0.25_f32; PROBE_FRAMES];
    let mut probe_in_r = [-0.25_f32; PROBE_FRAMES];
    probe_in_l[0] = f32::NAN;
    probe_in_l[1] = f32::INFINITY;
    probe_in_l[2] = f32::NEG_INFINITY;
    probe_in_r[3] = 1e-40_f32;
    probe_in_r[4] = f32::MIN_POSITIVE * 0.5;
    let mut probe_out_l = [0.0_f32; PROBE_FRAMES];
    let mut probe_out_r = [0.0_f32; PROBE_FRAMES];

    let mut probe_bridge = ExtensionRtBridge::new(config)?;
    kernel.reset(sample_rate_hz);
    probe_bridge.process_stereo_block(
        kernel,
        &probe_in_l,
        &probe_in_r,
        &mut probe_out_l,
        &mut probe_out_r,
        &transport,
        100,
    )?;
    for idx in 0..PROBE_FRAMES {
        if !probe_out_l[idx].is_finite() || !probe_out_r[idx].is_finite() {
            zero_nan_inf = false;
        }
        if probe_out_l[idx].is_subnormal() || probe_out_r[idx].is_subnormal() {
            denormal_safe = false;
        }
    }

    let mut timeout_bridge = ExtensionRtBridge::new(config)?;
    kernel.reset(sample_rate_hz);
    let _ = timeout_bridge.process_stereo_block(
        kernel,
        &ex_l[..PROBE_FRAMES],
        &ex_r[..PROBE_FRAMES],
        &mut probe_out_l,
        &mut probe_out_r,
        &transport,
        2000,
    );
    let _ = timeout_bridge.process_stereo_block(
        kernel,
        &ex_l[..PROBE_FRAMES],
        &ex_r[..PROBE_FRAMES],
        &mut probe_out_l,
        &mut probe_out_r,
        &transport,
        2000,
    );
    let timeout_tel = timeout_bridge.telemetry();
    let timeout_isolation_verified =
        timeout_tel.state == BridgeState::FaultIsolated && timeout_tel.timeout_count >= 2;

    let deterministic_ok = offline_bit_exact
        && rt_vs_offline_max_delta.is_finite()
        && rt_vs_offline_max_delta <= MAX_RT_DEVIATION_EPS;
    let peak_block_budget_ratio = rt_bridge.telemetry().peak_budget_ratio;
    let budget_ok = peak_block_budget_ratio.is_finite() && peak_block_budget_ratio <= 1.0;

    let mut cert_score = 100_u8;
    if !zero_nan_inf {
        cert_score = cert_score.saturating_sub(35);
    }
    if !denormal_safe {
        cert_score = cert_score.saturating_sub(20);
    }
    if !deterministic_ok {
        cert_score = cert_score.saturating_sub(25);
    }
    if !timeout_isolation_verified {
        cert_score = cert_score.saturating_sub(10);
    }
    if !budget_ok {
        cert_score = cert_score.saturating_sub(10);
    }

    let passed = zero_nan_inf
        && denormal_safe
        && deterministic_ok
        && timeout_isolation_verified
        && budget_ok;

    Ok(ExtensionCertReport {
        sample_rate_hz,
        zero_nan_inf,
        denormal_safe,
        offline_bit_exact,
        rt_vs_offline_max_delta,
        peak_block_budget_ratio,
        timeout_isolation_verified,
        cert_score,
        passed,
    })
}

fn fill_deterministic_excitation(out_l: &mut [f32], out_r: &mut [f32]) {
    let mut state = CERT_SEED;
    for idx in 0..out_l.len().min(out_r.len()) {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let bits = z >> 40;
        let noise = ((bits as f32) / ((1_u32 << 24) as f32)) * 2.0 - 1.0;
        let tone_l = ((idx as f32) * 0.0625).sin();
        let tone_r = ((idx as f32) * 0.0625).cos();
        out_l[idx] = (noise * 0.35 + tone_l * 0.45).clamp(-0.95, 0.95);
        out_r[idx] = (noise * 0.35 + tone_r * 0.45).clamp(-0.95, 0.95);
    }
}

fn normalize_unit_param(value: f32) -> f32 {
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

fn sanitize_stereo_slices(
    out_l: &mut [f32],
    out_r: &mut [f32],
    frames: usize,
    max_abs: f32,
) -> (u64, u64, f32) {
    let mut non_finite = 0_u64;
    let mut denormal = 0_u64;
    let mut block_max = 0.0_f32;
    for idx in 0..frames {
        let (cl, nfl, dnl) = sanitize_sample(out_l[idx], max_abs);
        let (cr, nfr, dnr) = sanitize_sample(out_r[idx], max_abs);
        out_l[idx] = cl;
        out_r[idx] = cr;
        if nfl {
            non_finite = non_finite.saturating_add(1);
        }
        if nfr {
            non_finite = non_finite.saturating_add(1);
        }
        if dnl {
            denormal = denormal.saturating_add(1);
        }
        if dnr {
            denormal = denormal.saturating_add(1);
        }
        let peak = cl.abs().max(cr.abs());
        if peak > block_max {
            block_max = peak;
        }
    }
    (non_finite, denormal, block_max)
}

fn step_toward(current: f32, target: f32, max_step: f32) -> f32 {
    if current < target {
        (current + max_step).min(target)
    } else if current > target {
        (current - max_step).max(target)
    } else {
        target
    }
}

#[cfg(test)]
mod tests;
