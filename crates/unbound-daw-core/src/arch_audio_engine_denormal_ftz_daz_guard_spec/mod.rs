use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_BLOCK_SIZE: usize = 1;
const MAX_BLOCK_SIZE: usize = 65_536;
const MIN_CHANNEL_COUNT: usize = 1;
const MAX_CHANNEL_COUNT: usize = 256;
const MIN_ANTI_DENORMAL_AMPLITUDE: f64 = 1.0e-30;
const MAX_ANTI_DENORMAL_AMPLITUDE: f64 = 1.0e-12;
const DEFAULT_ANTI_DENORMAL_AMPLITUDE: f64 = 1.0e-25;
const DEFAULT_SUBNORMAL_GUARD_THRESHOLD: f64 = 1.0e-20;
const MIN_OVERLOAD_THRESHOLD_DBFS: f64 = 6.0;
const MAX_OVERLOAD_THRESHOLD_DBFS: f64 = 60.0;
const DEFAULT_OVERLOAD_THRESHOLD_DBFS: f64 = 24.0;
const DEFAULT_SOFT_CLIP_CEILING_DBFS: f64 = 18.0;
const MAX_DECAY_RAMP_SAMPLES: usize = 4_096;
const DEFAULT_DECAY_RAMP_SAMPLES: usize = 64;
const MAX_GUARD_NESTING_DEPTH: usize = 64;
const DEFAULT_GUARD_NESTING_DEPTH: usize = 16;
const MAX_REGISTRY_SPECS: usize = 128;
const F32_MIN_NORMAL_ABS: f64 = 1.1754943508222875e-38;
const F64_MIN_NORMAL_ABS: f64 = 2.2250738585072014e-308;
const NEGATIVE_INFINITY_FLOOR_DBFS: f64 = -300.0;

const X86_MXCSR_FTZ_BIT: u64 = 1 << 15;
const X86_MXCSR_DAZ_BIT: u64 = 1 << 6;
const AARCH64_FPCR_FZ_BIT: u64 = 1 << 24;
const AARCH64_FPCR_FZ16_BIT: u64 = 1 << 19;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum DenormalGuardError {
    InvalidSampleRate {
        actual_hz: f64,
    },
    InvalidBlockSize {
        actual: usize,
    },
    InvalidChannelCount {
        actual: usize,
    },
    InvalidAntiDenormalAmplitude {
        actual: f64,
    },
    InvalidSubnormalGuardThreshold {
        actual: f64,
    },
    InvalidOverloadThresholdDb {
        actual_dbfs: f64,
    },
    InvalidSoftClipCeilingDb {
        ceiling_dbfs: f64,
        overload_dbfs: f64,
    },
    InvalidFaultStrikeThreshold {
        field_name: &'static str,
        actual: u32,
    },
    InvalidRecoveryBlocks {
        actual: u32,
    },
    InvalidDecayRampSamples {
        actual: usize,
    },
    InvalidNestingDepthLimit {
        actual: usize,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyPluginId,
    DuplicatePluginId {
        plugin_id: String,
    },
    PluginNotFound {
        plugin_id: String,
    },
    NestedGuardDepthExceeded {
        max_depth: usize,
    },
    ScopeMismatchOnRestore {
        expected_scope_id: u64,
        actual_scope_id: u64,
    },
    EmptyScopeStack,
    RegistryLimitExceeded {
        limit: usize,
    },
    PresetNotFound {
        preset_name: String,
    },
}

impl fmt::Display for DenormalGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { actual_hz } => write!(
                f,
                "采样率无效：{} Hz，必须为有限正数且位于 {} Hz 至 {} Hz 之间",
                actual_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidBlockSize { actual } => write!(
                f,
                "音频块大小无效：{}，必须位于 {} 至 {} 采样之间",
                actual, MIN_BLOCK_SIZE, MAX_BLOCK_SIZE
            ),
            Self::InvalidChannelCount { actual } => write!(
                f,
                "声道数无效：{}，必须位于 {} 至 {} 之间",
                actual, MIN_CHANNEL_COUNT, MAX_CHANNEL_COUNT
            ),
            Self::InvalidAntiDenormalAmplitude { actual } => write!(
                f,
                "防非规格化偏置幅度无效：{:e}，必须为有限正数且位于 {:e} 至 {:e} 之间",
                actual, MIN_ANTI_DENORMAL_AMPLITUDE, MAX_ANTI_DENORMAL_AMPLITUDE
            ),
            Self::InvalidSubnormalGuardThreshold { actual } => write!(
                f,
                "亚规格化防护阈值无效：{:e}，必须为有限正数且大于 0",
                actual
            ),
            Self::InvalidOverloadThresholdDb { actual_dbfs } => write!(
                f,
                "超高电平熔断阈值无效：{:.2} dBFS，必须为有限值且位于 +{:.1} dBFS 至 +{:.1} dBFS 之间",
                actual_dbfs, MIN_OVERLOAD_THRESHOLD_DBFS, MAX_OVERLOAD_THRESHOLD_DBFS
            ),
            Self::InvalidSoftClipCeilingDb {
                ceiling_dbfs,
                overload_dbfs,
            } => write!(
                f,
                "限幅安全上限无效：{:.2} dBFS，必须为有限值且不高于超高电平熔断阈值 +{:.2} dBFS",
                ceiling_dbfs, overload_dbfs
            ),
            Self::InvalidFaultStrikeThreshold { field_name, actual } => write!(
                f,
                "故障隔离计数阈值无效（字段：{}，当前值：{}），必须至少为 1 次",
                field_name, actual
            ),
            Self::InvalidRecoveryBlocks { actual } => {
                write!(f, "故障恢复观察块数无效：{}，必须至少为 1 块", actual)
            }
            Self::InvalidDecayRampSamples { actual } => write!(
                f,
                "静音淡出斜坡采样数无效：{}，必须位于 0 至 {} 之间",
                actual, MAX_DECAY_RAMP_SAMPLES
            ),
            Self::InvalidNestingDepthLimit { actual } => write!(
                f,
                "FTZ/DAZ 守卫嵌套深度上限无效：{}，必须位于 1 至 {} 之间",
                actual, MAX_GUARD_NESTING_DEPTH
            ),
            Self::BufferLengthMismatch { expected, actual } => write!(
                f,
                "音频缓冲长度不匹配：期望 {} 个采样，实际提供 {} 个采样",
                expected, actual
            ),
            Self::EmptyPluginId => write!(f, "插件节点标识不能为空或仅包含空白字符"),
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "插件节点标识已存在，禁止重复注册：{}", plugin_id)
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到指定的插件节点：{}", plugin_id)
            }
            Self::NestedGuardDepthExceeded { max_depth } => write!(
                f,
                "FTZ/DAZ 作用域守卫嵌套深度超过上限（最大允许 {} 层）",
                max_depth
            ),
            Self::ScopeMismatchOnRestore {
                expected_scope_id,
                actual_scope_id,
            } => write!(
                f,
                "FTZ/DAZ 作用域退出顺序不匹配：期望退出作用域 #{}，实际传入 #{}",
                expected_scope_id, actual_scope_id
            ),
            Self::EmptyScopeStack => {
                write!(f, "当前不存在活跃的 FTZ/DAZ 作用域守卫，无法执行恢复")
            }
            Self::RegistryLimitExceeded { limit } => {
                write!(f, "防护规范注册表容量已达上限（最多 {} 条）", limit)
            }
            Self::PresetNotFound { preset_name } => {
                write!(f, "未找到指定的防护预设名称：{}", preset_name)
            }
        }
    }
}

impl Error for DenormalGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: &'static str,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuArchitecture {
    X86_64,
    Aarch64,
    Riscv64,
    Wasm32,
    GenericPortable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundingMode {
    NearestEven,
    TowardZero,
    TowardPositiveInf,
    TowardNegativeInf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FtzDazMode {
    Disabled,
    FlushToZeroOnly,
    DenormalsAreZeroOnly,
    FtzAndDaz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FtzDazArchCapability {
    pub arch: CpuArchitecture,
    pub supports_ftz: bool,
    pub supports_daz: bool,
    pub register_name: &'static str,
    pub ftz_bit_mask: u64,
    pub daz_bit_mask: u64,
    pub requires_software_fallback: bool,
    pub estimated_denormal_penalty_cycles: u32,
}

impl CpuArchitecture {
    pub fn capability(self) -> FtzDazArchCapability {
        match self {
            Self::X86_64 => FtzDazArchCapability {
                arch: self,
                supports_ftz: true,
                supports_daz: true,
                register_name: "MXCSR",
                ftz_bit_mask: X86_MXCSR_FTZ_BIT,
                daz_bit_mask: X86_MXCSR_DAZ_BIT,
                requires_software_fallback: false,
                estimated_denormal_penalty_cycles: 140,
            },
            Self::Aarch64 => FtzDazArchCapability {
                arch: self,
                supports_ftz: true,
                supports_daz: true,
                register_name: "FPCR",
                ftz_bit_mask: AARCH64_FPCR_FZ_BIT,
                daz_bit_mask: AARCH64_FPCR_FZ_BIT | AARCH64_FPCR_FZ16_BIT,
                requires_software_fallback: false,
                estimated_denormal_penalty_cycles: 35,
            },
            Self::Riscv64 => FtzDazArchCapability {
                arch: self,
                supports_ftz: false,
                supports_daz: false,
                register_name: "FCSR",
                ftz_bit_mask: 0,
                daz_bit_mask: 0,
                requires_software_fallback: true,
                estimated_denormal_penalty_cycles: 80,
            },
            Self::Wasm32 => FtzDazArchCapability {
                arch: self,
                supports_ftz: false,
                supports_daz: false,
                register_name: "WASM_CANONICAL_IEEE754",
                ftz_bit_mask: 0,
                daz_bit_mask: 0,
                requires_software_fallback: true,
                estimated_denormal_penalty_cycles: 95,
            },
            Self::GenericPortable => FtzDazArchCapability {
                arch: self,
                supports_ftz: false,
                supports_daz: false,
                register_name: "SOFTWARE_PORTABLE",
                ftz_bit_mask: 0,
                daz_bit_mask: 0,
                requires_software_fallback: true,
                estimated_denormal_penalty_cycles: 100,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareFpControlWord {
    pub arch: CpuArchitecture,
    pub ftz_enabled: bool,
    pub daz_enabled: bool,
    pub rounding_mode: RoundingMode,
    pub exception_mask_bits: u32,
    pub raw_register_image: u64,
}

impl HardwareFpControlWord {
    pub fn default_ieee754(arch: CpuArchitecture) -> Self {
        Self {
            arch,
            ftz_enabled: false,
            daz_enabled: false,
            rounding_mode: RoundingMode::NearestEven,
            exception_mask_bits: 0x1F80,
            raw_register_image: 0x1F80,
        }
    }

    pub fn apply_mode(self, mode: FtzDazMode, enforce_nearest_even: bool) -> (Self, bool) {
        let cap = self.arch.capability();
        let want_ftz = matches!(mode, FtzDazMode::FlushToZeroOnly | FtzDazMode::FtzAndDaz);
        let want_daz = matches!(
            mode,
            FtzDazMode::DenormalsAreZeroOnly | FtzDazMode::FtzAndDaz
        );

        let actual_ftz = want_ftz && cap.supports_ftz;
        let actual_daz = want_daz && cap.supports_daz;
        let needs_sw_fallback = (want_ftz && !cap.supports_ftz) || (want_daz && !cap.supports_daz);

        let mut raw = self.raw_register_image & !(cap.ftz_bit_mask | cap.daz_bit_mask);
        if actual_ftz {
            raw |= cap.ftz_bit_mask;
        }
        if actual_daz {
            raw |= cap.daz_bit_mask;
        }

        let rounding_mode = if enforce_nearest_even {
            RoundingMode::NearestEven
        } else {
            self.rounding_mode
        };

        let next = Self {
            arch: self.arch,
            ftz_enabled: actual_ftz,
            daz_enabled: actual_daz,
            rounding_mode,
            exception_mask_bits: self.exception_mask_bits,
            raw_register_image: raw,
        };
        (next, needs_sw_fallback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtzDazScopePolicy {
    pub mode: FtzDazMode,
    pub enforce_nearest_even_rounding: bool,
    pub max_nesting_depth: usize,
    pub fallback_to_software_flush_when_unsupported: bool,
    pub verify_register_integrity_on_exit: bool,
}

impl Default for FtzDazScopePolicy {
    fn default() -> Self {
        Self {
            mode: FtzDazMode::FtzAndDaz,
            enforce_nearest_even_rounding: true,
            max_nesting_depth: DEFAULT_GUARD_NESTING_DEPTH,
            fallback_to_software_flush_when_unsupported: true,
            verify_register_integrity_on_exit: true,
        }
    }
}

impl FtzDazScopePolicy {
    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        if self.max_nesting_depth == 0 || self.max_nesting_depth > MAX_GUARD_NESTING_DEPTH {
            return Err(DenormalGuardError::InvalidNestingDepthLimit {
                actual: self.max_nesting_depth,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FtzDazScopeToken {
    pub scope_id: u64,
    pub depth: usize,
    pub saved_state: HardwareFpControlWord,
    pub applied_state: HardwareFpControlWord,
    pub software_fallback_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeRestoreReport {
    pub scope_id: u64,
    pub restored_state: HardwareFpControlWord,
    pub register_clobber_detected: bool,
    pub observed_before_restore: HardwareFpControlWord,
    pub software_fallback_was_active: bool,
}

#[derive(Debug, Clone)]
pub struct FtzDazScopeStack {
    current_state: HardwareFpControlWord,
    active_tokens: Vec<FtzDazScopeToken>,
    next_scope_id: u64,
    total_entered: u64,
    clobber_count: u64,
}

impl FtzDazScopeStack {
    pub fn new(arch: CpuArchitecture) -> Self {
        Self {
            current_state: HardwareFpControlWord::default_ieee754(arch),
            active_tokens: Vec::new(),
            next_scope_id: 1,
            total_entered: 0,
            clobber_count: 0,
        }
    }

    pub fn current_state(&self) -> HardwareFpControlWord {
        self.current_state
    }

    pub fn active_depth(&self) -> usize {
        self.active_tokens.len()
    }

    pub fn total_scopes_entered(&self) -> u64 {
        self.total_entered
    }

    pub fn clobber_count(&self) -> u64 {
        self.clobber_count
    }

    pub fn is_ftz_effective(&self) -> bool {
        self.current_state.ftz_enabled
    }

    pub fn is_daz_effective(&self) -> bool {
        self.current_state.daz_enabled
    }

    pub fn enter_scope(
        &mut self,
        policy: &FtzDazScopePolicy,
    ) -> Result<FtzDazScopeToken, DenormalGuardError> {
        policy.validate()?;
        if self.active_tokens.len() >= policy.max_nesting_depth {
            return Err(DenormalGuardError::NestedGuardDepthExceeded {
                max_depth: policy.max_nesting_depth,
            });
        }
        let saved_state = self.current_state;
        let (applied_state, needs_sw) =
            saved_state.apply_mode(policy.mode, policy.enforce_nearest_even_rounding);
        let software_fallback_active =
            needs_sw && policy.fallback_to_software_flush_when_unsupported;
        let scope_id = self.next_scope_id;
        self.next_scope_id = self.next_scope_id.saturating_add(1);
        self.total_entered = self.total_entered.saturating_add(1);
        self.current_state = applied_state;

        let token = FtzDazScopeToken {
            scope_id,
            depth: self.active_tokens.len() + 1,
            saved_state,
            applied_state,
            software_fallback_active,
        };
        self.active_tokens.push(token);
        Ok(token)
    }

    pub fn simulate_plugin_register_clobber(&mut self, clobbered: HardwareFpControlWord) {
        self.current_state = clobbered;
    }

    pub fn exit_scope(
        &mut self,
        token: FtzDazScopeToken,
        verify_integrity: bool,
    ) -> Result<ScopeRestoreReport, DenormalGuardError> {
        let Some(top) = self.active_tokens.last().copied() else {
            return Err(DenormalGuardError::EmptyScopeStack);
        };
        if top.scope_id != token.scope_id {
            return Err(DenormalGuardError::ScopeMismatchOnRestore {
                expected_scope_id: top.scope_id,
                actual_scope_id: token.scope_id,
            });
        }
        self.active_tokens.pop();
        let observed = self.current_state;
        let register_clobber_detected = verify_integrity && observed != top.applied_state;
        if register_clobber_detected {
            self.clobber_count = self.clobber_count.saturating_add(1);
        }
        self.current_state = top.saved_state;
        Ok(ScopeRestoreReport {
            scope_id: top.scope_id,
            restored_state: top.saved_state,
            register_clobber_detected,
            observed_before_restore: observed,
            software_fallback_was_active: top.software_fallback_active,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AntiDenormalStrategy {
    Disabled,
    AlternatingNyquistDc,
    BlockAlternatingPolarity,
    TriangularDitherMicroNoise,
    AdaptiveSilentChannelOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiDenormalConfig {
    pub strategy: AntiDenormalStrategy,
    pub amplitude: f64,
    pub subnormal_guard_threshold: f64,
    pub seed: u64,
    pub apply_before_plugin: bool,
    pub strip_after_chain: bool,
}

impl Default for AntiDenormalConfig {
    fn default() -> Self {
        Self {
            strategy: AntiDenormalStrategy::AlternatingNyquistDc,
            amplitude: DEFAULT_ANTI_DENORMAL_AMPLITUDE,
            subnormal_guard_threshold: DEFAULT_SUBNORMAL_GUARD_THRESHOLD,
            seed: 0x5EED_DA7A_9701_0001,
            apply_before_plugin: true,
            strip_after_chain: false,
        }
    }
}

impl AntiDenormalConfig {
    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        if !self.amplitude.is_finite()
            || self.amplitude < MIN_ANTI_DENORMAL_AMPLITUDE
            || self.amplitude > MAX_ANTI_DENORMAL_AMPLITUDE
        {
            return Err(DenormalGuardError::InvalidAntiDenormalAmplitude {
                actual: self.amplitude,
            });
        }
        if !self.subnormal_guard_threshold.is_finite() || self.subnormal_guard_threshold <= 0.0 {
            return Err(DenormalGuardError::InvalidSubnormalGuardThreshold {
                actual: self.subnormal_guard_threshold,
            });
        }
        Ok(())
    }

    pub fn peak_noise_floor_dbfs(&self) -> f64 {
        linear_to_dbfs(self.amplitude)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiasInjectionReport {
    pub strategy: AntiDenormalStrategy,
    pub samples_visited: usize,
    pub samples_modified: usize,
    pub cumulative_dc_bias: f64,
    pub max_abs_bias_applied: f64,
}

#[derive(Debug, Clone)]
pub struct AntiDenormalInjector {
    config: AntiDenormalConfig,
    sample_step: u64,
    block_step: u64,
    prng_state: u64,
}

impl AntiDenormalInjector {
    pub fn new(config: AntiDenormalConfig) -> Result<Self, DenormalGuardError> {
        config.validate()?;
        let seed = if config.seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            config.seed
        };
        Ok(Self {
            config,
            sample_step: 0,
            block_step: 0,
            prng_state: seed,
        })
    }

    pub fn config(&self) -> &AntiDenormalConfig {
        &self.config
    }

    fn next_unit_bipolar(&mut self) -> f64 {
        let mut x = self.prng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.prng_state = x;
        let mantissa = (x >> 11) as f64 / ((1_u64 << 53) as f64);
        mantissa * 2.0 - 1.0
    }

    pub fn next_bias_sample(&mut self, current_abs: f64) -> f64 {
        let amp = self.config.amplitude;
        match self.config.strategy {
            AntiDenormalStrategy::Disabled => 0.0,
            AntiDenormalStrategy::AlternatingNyquistDc => {
                let sign = if (self.sample_step & 1) == 0 {
                    1.0
                } else {
                    -1.0
                };
                self.sample_step = self.sample_step.wrapping_add(1);
                sign * amp
            }
            AntiDenormalStrategy::BlockAlternatingPolarity => {
                let sign = if (self.block_step & 1) == 0 {
                    1.0
                } else {
                    -1.0
                };
                self.sample_step = self.sample_step.wrapping_add(1);
                sign * amp
            }
            AntiDenormalStrategy::TriangularDitherMicroNoise => {
                let u1 = self.next_unit_bipolar();
                let u2 = self.next_unit_bipolar();
                self.sample_step = self.sample_step.wrapping_add(1);
                0.5 * (u1 + u2) * amp
            }
            AntiDenormalStrategy::AdaptiveSilentChannelOnly => {
                let sign = if (self.sample_step & 1) == 0 {
                    1.0
                } else {
                    -1.0
                };
                self.sample_step = self.sample_step.wrapping_add(1);
                if current_abs < self.config.subnormal_guard_threshold {
                    sign * amp
                } else {
                    0.0
                }
            }
        }
    }

    pub fn inject_f32_block(&mut self, samples: &mut [f32]) -> BiasInjectionReport {
        let mut modified = 0_usize;
        let mut dc_sum = 0.0_f64;
        let mut max_bias = 0.0_f64;

        if self.config.strategy != AntiDenormalStrategy::Disabled {
            for sample in samples.iter_mut() {
                if !sample.is_finite() {
                    continue;
                }
                let bias = self.next_bias_sample(f64::from(sample.abs()));
                if bias != 0.0 {
                    *sample = (*sample as f64 + bias) as f32;
                    modified += 1;
                    dc_sum += bias;
                    if bias.abs() > max_bias {
                        max_bias = bias.abs();
                    }
                }
            }
        }

        self.block_step = self.block_step.wrapping_add(1);
        BiasInjectionReport {
            strategy: self.config.strategy,
            samples_visited: samples.len(),
            samples_modified: modified,
            cumulative_dc_bias: dc_sum,
            max_abs_bias_applied: max_bias,
        }
    }

    pub fn inject_f64_block(&mut self, samples: &mut [f64]) -> BiasInjectionReport {
        let mut modified = 0_usize;
        let mut dc_sum = 0.0_f64;
        let mut max_bias = 0.0_f64;

        if self.config.strategy != AntiDenormalStrategy::Disabled {
            for sample in samples.iter_mut() {
                if !sample.is_finite() {
                    continue;
                }
                let bias = self.next_bias_sample(sample.abs());
                if bias != 0.0 {
                    *sample += bias;
                    modified += 1;
                    dc_sum += bias;
                    if bias.abs() > max_bias {
                        max_bias = bias.abs();
                    }
                }
            }
        }

        self.block_step = self.block_step.wrapping_add(1);
        BiasInjectionReport {
            strategy: self.config.strategy,
            samples_visited: samples.len(),
            samples_modified: modified,
            cumulative_dc_bias: dc_sum,
            max_abs_bias_applied: max_bias,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleAnomalyKind {
    NaN,
    PositiveInfinity,
    NegativeInfinity,
    OverloadAboveCeiling,
    Subnormal,
    NegativeZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SanitizationAction {
    MuteSampleToZero,
    MuteEntireChannelBlock,
    MuteAllChannelsBlock,
    ClampToSafetyCeiling,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusSanitizerConfig {
    pub sample_rate_hz: f64,
    pub max_block_size: usize,
    pub channel_count: usize,
    pub overload_threshold_dbfs: f64,
    pub soft_clip_ceiling_dbfs: f64,
    pub nan_inf_action: SanitizationAction,
    pub overload_action: SanitizationAction,
    pub flush_subnormals_in_software: bool,
    pub normalize_negative_zero: bool,
    pub mute_decay_ramp_samples: usize,
    pub latch_mute_blocks_after_trip: u32,
}

impl Default for BusSanitizerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            max_block_size: 512,
            channel_count: 2,
            overload_threshold_dbfs: DEFAULT_OVERLOAD_THRESHOLD_DBFS,
            soft_clip_ceiling_dbfs: DEFAULT_SOFT_CLIP_CEILING_DBFS,
            nan_inf_action: SanitizationAction::MuteAllChannelsBlock,
            overload_action: SanitizationAction::MuteEntireChannelBlock,
            flush_subnormals_in_software: true,
            normalize_negative_zero: true,
            mute_decay_ramp_samples: DEFAULT_DECAY_RAMP_SAMPLES,
            latch_mute_blocks_after_trip: 4,
        }
    }
}

impl BusSanitizerConfig {
    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DenormalGuardError::InvalidSampleRate {
                actual_hz: self.sample_rate_hz,
            });
        }
        if self.max_block_size < MIN_BLOCK_SIZE || self.max_block_size > MAX_BLOCK_SIZE {
            return Err(DenormalGuardError::InvalidBlockSize {
                actual: self.max_block_size,
            });
        }
        if self.channel_count < MIN_CHANNEL_COUNT || self.channel_count > MAX_CHANNEL_COUNT {
            return Err(DenormalGuardError::InvalidChannelCount {
                actual: self.channel_count,
            });
        }
        if !self.overload_threshold_dbfs.is_finite()
            || self.overload_threshold_dbfs < MIN_OVERLOAD_THRESHOLD_DBFS
            || self.overload_threshold_dbfs > MAX_OVERLOAD_THRESHOLD_DBFS
        {
            return Err(DenormalGuardError::InvalidOverloadThresholdDb {
                actual_dbfs: self.overload_threshold_dbfs,
            });
        }
        if !self.soft_clip_ceiling_dbfs.is_finite()
            || self.soft_clip_ceiling_dbfs > self.overload_threshold_dbfs
        {
            return Err(DenormalGuardError::InvalidSoftClipCeilingDb {
                ceiling_dbfs: self.soft_clip_ceiling_dbfs,
                overload_dbfs: self.overload_threshold_dbfs,
            });
        }
        if self.mute_decay_ramp_samples > MAX_DECAY_RAMP_SAMPLES {
            return Err(DenormalGuardError::InvalidDecayRampSamples {
                actual: self.mute_decay_ramp_samples,
            });
        }
        Ok(())
    }

    pub fn overload_threshold_linear(&self) -> f64 {
        dbfs_to_linear(self.overload_threshold_dbfs)
    }

    pub fn soft_clip_ceiling_linear(&self) -> f64 {
        dbfs_to_linear(self.soft_clip_ceiling_dbfs)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSanitizeStats {
    pub channel_index: usize,
    pub nan_count: u64,
    pub pos_inf_count: u64,
    pub neg_inf_count: u64,
    pub overload_count: u64,
    pub subnormal_flushed_count: u64,
    pub neg_zero_normalized_count: u64,
    pub peak_before_dbfs: f64,
    pub peak_after_dbfs: f64,
    pub channel_muted_by_breaker: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockSanitizeReport {
    pub frames: usize,
    pub channels: usize,
    pub nan_count: u64,
    pub pos_inf_count: u64,
    pub neg_inf_count: u64,
    pub overload_count: u64,
    pub subnormal_flushed_count: u64,
    pub neg_zero_normalized_count: u64,
    pub peak_before_dbfs: f64,
    pub peak_after_dbfs: f64,
    pub circuit_breaker_tripped: bool,
    pub latch_mute_active: bool,
    pub action_taken: Option<SanitizationAction>,
    pub first_fault_frame: Option<usize>,
    pub first_fault_channel: Option<usize>,
    pub per_channel: Vec<ChannelSanitizeStats>,
}

impl BlockSanitizeReport {
    pub fn total_nan_inf_count(&self) -> u64 {
        self.nan_count
            .saturating_add(self.pos_inf_count)
            .saturating_add(self.neg_inf_count)
    }

    pub fn has_severe_fault(&self) -> bool {
        self.total_nan_inf_count() > 0 || self.overload_count > 0
    }
}

#[derive(Debug, Clone)]
pub struct OutputBusSanitizer {
    config: BusSanitizerConfig,
    overload_linear: f64,
    soft_clip_linear: f64,
    latch_remaining_blocks: Vec<u32>,
    channel_recovery_gain: Vec<f64>,
}

impl OutputBusSanitizer {
    pub fn new(config: BusSanitizerConfig) -> Result<Self, DenormalGuardError> {
        config.validate()?;
        let overload_linear = config.overload_threshold_linear();
        let soft_clip_linear = config.soft_clip_ceiling_linear();
        let channels = config.channel_count;
        Ok(Self {
            config,
            overload_linear,
            soft_clip_linear,
            latch_remaining_blocks: vec![0; channels],
            channel_recovery_gain: vec![1.0; channels],
        })
    }

    pub fn config(&self) -> &BusSanitizerConfig {
        &self.config
    }

    pub fn reset_latches(&mut self) {
        for slot in &mut self.latch_remaining_blocks {
            *slot = 0;
        }
        for gain in &mut self.channel_recovery_gain {
            *gain = 1.0;
        }
    }

    pub fn latch_remaining_for_channel(&self, channel: usize) -> Option<u32> {
        self.latch_remaining_blocks.get(channel).copied()
    }

    pub fn sanitize_interleaved_f32(
        &mut self,
        samples: &mut [f32],
        frames: usize,
    ) -> Result<BlockSanitizeReport, DenormalGuardError> {
        let channels = self.config.channel_count;
        if frames == 0 || frames > self.config.max_block_size {
            return Err(DenormalGuardError::InvalidBlockSize { actual: frames });
        }
        let expected = frames.saturating_mul(channels);
        if samples.len() != expected {
            return Err(DenormalGuardError::BufferLengthMismatch {
                expected,
                actual: samples.len(),
            });
        }

        let mut work = Vec::with_capacity(expected);
        for &s in samples.iter() {
            work.push(f64::from(s));
        }
        let report = self.sanitize_interleaved_core(&mut work, frames, true);
        for (dst, src) in samples.iter_mut().zip(work.into_iter()) {
            *dst = src as f32;
        }
        Ok(report)
    }

    pub fn sanitize_interleaved_f64(
        &mut self,
        samples: &mut [f64],
        frames: usize,
    ) -> Result<BlockSanitizeReport, DenormalGuardError> {
        let channels = self.config.channel_count;
        if frames == 0 || frames > self.config.max_block_size {
            return Err(DenormalGuardError::InvalidBlockSize { actual: frames });
        }
        let expected = frames.saturating_mul(channels);
        if samples.len() != expected {
            return Err(DenormalGuardError::BufferLengthMismatch {
                expected,
                actual: samples.len(),
            });
        }
        Ok(self.sanitize_interleaved_core(samples, frames, false))
    }

    pub fn sanitize_planar_f32(
        &mut self,
        channels_buf: &mut [&mut [f32]],
    ) -> Result<BlockSanitizeReport, DenormalGuardError> {
        let channels = self.config.channel_count;
        if channels_buf.len() != channels {
            return Err(DenormalGuardError::BufferLengthMismatch {
                expected: channels,
                actual: channels_buf.len(),
            });
        }
        let frames = channels_buf[0].len();
        if frames == 0 || frames > self.config.max_block_size {
            return Err(DenormalGuardError::InvalidBlockSize { actual: frames });
        }
        for ch_slice in channels_buf.iter() {
            if ch_slice.len() != frames {
                return Err(DenormalGuardError::BufferLengthMismatch {
                    expected: frames,
                    actual: ch_slice.len(),
                });
            }
        }

        let mut interleaved = vec![0.0_f64; frames * channels];
        for frame in 0..frames {
            for ch in 0..channels {
                interleaved[frame * channels + ch] = f64::from(channels_buf[ch][frame]);
            }
        }
        let report = self.sanitize_interleaved_core(&mut interleaved, frames, true);
        for frame in 0..frames {
            for ch in 0..channels {
                channels_buf[ch][frame] = interleaved[frame * channels + ch] as f32;
            }
        }
        Ok(report)
    }

    fn sanitize_interleaved_core(
        &mut self,
        samples: &mut [f64],
        frames: usize,
        is_f32_source: bool,
    ) -> BlockSanitizeReport {
        let channels = self.config.channel_count;
        let subnormal_floor = if is_f32_source {
            F32_MIN_NORMAL_ABS
        } else {
            F64_MIN_NORMAL_ABS
        };

        let mut per_channel = Vec::with_capacity(channels);
        for ch in 0..channels {
            per_channel.push(ChannelSanitizeStats {
                channel_index: ch,
                nan_count: 0,
                pos_inf_count: 0,
                neg_inf_count: 0,
                overload_count: 0,
                subnormal_flushed_count: 0,
                neg_zero_normalized_count: 0,
                peak_before_dbfs: NEGATIVE_INFINITY_FLOOR_DBFS,
                peak_after_dbfs: NEGATIVE_INFINITY_FLOOR_DBFS,
                channel_muted_by_breaker: false,
            });
        }

        let mut total_nan = 0_u64;
        let mut total_pos_inf = 0_u64;
        let mut total_neg_inf = 0_u64;
        let mut total_overload = 0_u64;
        let mut total_subnormal = 0_u64;
        let mut total_neg_zero = 0_u64;
        let mut global_peak_before = 0.0_f64;
        let mut first_fault_frame: Option<usize> = None;
        let mut first_fault_channel: Option<usize> = None;

        let mut channel_has_nan_inf = vec![false; channels];
        let mut channel_has_overload = vec![false; channels];
        let mut channel_peak_before = vec![0.0_f64; channels];

        for frame in 0..frames {
            for ch in 0..channels {
                let idx = frame * channels + ch;
                let value = samples[idx];
                if value.is_nan() {
                    total_nan += 1;
                    per_channel[ch].nan_count += 1;
                    channel_has_nan_inf[ch] = true;
                    if first_fault_frame.is_none() {
                        first_fault_frame = Some(frame);
                        first_fault_channel = Some(ch);
                    }
                    samples[idx] = 0.0;
                } else if value.is_infinite() {
                    if value.is_sign_positive() {
                        total_pos_inf += 1;
                        per_channel[ch].pos_inf_count += 1;
                    } else {
                        total_neg_inf += 1;
                        per_channel[ch].neg_inf_count += 1;
                    }
                    channel_has_nan_inf[ch] = true;
                    if first_fault_frame.is_none() {
                        first_fault_frame = Some(frame);
                        first_fault_channel = Some(ch);
                    }
                    samples[idx] = 0.0;
                } else {
                    let abs_val = value.abs();
                    if abs_val > channel_peak_before[ch] {
                        channel_peak_before[ch] = abs_val;
                    }
                    if abs_val > global_peak_before {
                        global_peak_before = abs_val;
                    }

                    if abs_val > self.overload_linear {
                        total_overload += 1;
                        per_channel[ch].overload_count += 1;
                        channel_has_overload[ch] = true;
                        if first_fault_frame.is_none() {
                            first_fault_frame = Some(frame);
                            first_fault_channel = Some(ch);
                        }
                        if self.config.overload_action == SanitizationAction::ClampToSafetyCeiling {
                            samples[idx] = value.signum() * self.soft_clip_linear;
                        } else {
                            samples[idx] = 0.0;
                        }
                    } else if self.config.flush_subnormals_in_software
                        && abs_val > 0.0
                        && abs_val < subnormal_floor
                    {
                        total_subnormal += 1;
                        per_channel[ch].subnormal_flushed_count += 1;
                        samples[idx] = 0.0;
                    } else if self.config.normalize_negative_zero
                        && value == 0.0
                        && value.is_sign_negative()
                    {
                        total_neg_zero += 1;
                        per_channel[ch].neg_zero_normalized_count += 1;
                        samples[idx] = 0.0;
                    }
                }
            }
        }

        let any_nan_inf = total_nan > 0 || total_pos_inf > 0 || total_neg_inf > 0;
        let any_overload = total_overload > 0;
        let mut mute_all = false;
        let mut mute_channel = vec![false; channels];
        let mut action_taken: Option<SanitizationAction> = None;

        if any_nan_inf {
            action_taken = Some(self.config.nan_inf_action);
            match self.config.nan_inf_action {
                SanitizationAction::MuteAllChannelsBlock => {
                    mute_all = true;
                }
                SanitizationAction::MuteEntireChannelBlock => {
                    for ch in 0..channels {
                        if channel_has_nan_inf[ch] {
                            mute_channel[ch] = true;
                        }
                    }
                }
                SanitizationAction::MuteSampleToZero | SanitizationAction::ClampToSafetyCeiling => {
                }
            }
        }

        if any_overload {
            if action_taken.is_none() {
                action_taken = Some(self.config.overload_action);
            }
            match self.config.overload_action {
                SanitizationAction::MuteAllChannelsBlock => {
                    mute_all = true;
                    action_taken = Some(SanitizationAction::MuteAllChannelsBlock);
                }
                SanitizationAction::MuteEntireChannelBlock => {
                    for ch in 0..channels {
                        if channel_has_overload[ch] {
                            mute_channel[ch] = true;
                        }
                    }
                }
                SanitizationAction::MuteSampleToZero | SanitizationAction::ClampToSafetyCeiling => {
                }
            }
        }

        let mut latch_mute_active = false;
        for ch in 0..channels {
            let tripped_here = mute_all || mute_channel[ch];
            if tripped_here {
                self.latch_remaining_blocks[ch] = self.config.latch_mute_blocks_after_trip;
                self.channel_recovery_gain[ch] = 0.0;
                per_channel[ch].channel_muted_by_breaker = true;
                latch_mute_active = true;
                for frame in 0..frames {
                    samples[frame * channels + ch] = 0.0;
                }
            } else if self.latch_remaining_blocks[ch] > 0 {
                self.latch_remaining_blocks[ch] -= 1;
                self.channel_recovery_gain[ch] = 0.0;
                per_channel[ch].channel_muted_by_breaker = true;
                latch_mute_active = true;
                for frame in 0..frames {
                    samples[frame * channels + ch] = 0.0;
                }
            } else if self.channel_recovery_gain[ch] < 1.0 {
                let ramp = self.config.mute_decay_ramp_samples.max(1) as f64;
                let step = 1.0 / ramp;
                for frame in 0..frames {
                    let gain = (self.channel_recovery_gain[ch] + step).min(1.0);
                    self.channel_recovery_gain[ch] = gain;
                    samples[frame * channels + ch] *= gain;
                }
            }
        }

        let mut global_peak_after = 0.0_f64;
        for ch in 0..channels {
            let mut ch_peak_after = 0.0_f64;
            for frame in 0..frames {
                let a = samples[frame * channels + ch].abs();
                if a > ch_peak_after {
                    ch_peak_after = a;
                }
            }
            if ch_peak_after > global_peak_after {
                global_peak_after = ch_peak_after;
            }
            per_channel[ch].peak_before_dbfs = linear_to_dbfs(channel_peak_before[ch]);
            per_channel[ch].peak_after_dbfs = linear_to_dbfs(ch_peak_after);
        }

        let circuit_breaker_tripped = mute_all || mute_channel.iter().any(|&m| m);
        BlockSanitizeReport {
            frames,
            channels,
            nan_count: total_nan,
            pos_inf_count: total_pos_inf,
            neg_inf_count: total_neg_inf,
            overload_count: total_overload,
            subnormal_flushed_count: total_subnormal,
            neg_zero_normalized_count: total_neg_zero,
            peak_before_dbfs: linear_to_dbfs(global_peak_before),
            peak_after_dbfs: linear_to_dbfs(global_peak_after),
            circuit_breaker_tripped,
            latch_mute_active,
            action_taken,
            first_fault_frame,
            first_fault_channel,
            per_channel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginHealthState {
    Healthy,
    Degraded,
    QuarantinedBypass,
    HardIsolatedMuted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationPolicy {
    pub nan_inf_strikes_to_isolate: u32,
    pub overload_strikes_to_isolate: u32,
    pub subnormal_burst_threshold: u64,
    pub subnormal_strikes_to_degrade: u32,
    pub register_clobber_strikes_to_isolate: u32,
    pub auto_recover_clean_blocks: u32,
    pub bypass_passthrough_on_quarantine: bool,
}

impl Default for IsolationPolicy {
    fn default() -> Self {
        Self {
            nan_inf_strikes_to_isolate: 1,
            overload_strikes_to_isolate: 3,
            subnormal_burst_threshold: 16,
            subnormal_strikes_to_degrade: 2,
            register_clobber_strikes_to_isolate: 1,
            auto_recover_clean_blocks: 128,
            bypass_passthrough_on_quarantine: false,
        }
    }
}

impl IsolationPolicy {
    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        if self.nan_inf_strikes_to_isolate == 0 {
            return Err(DenormalGuardError::InvalidFaultStrikeThreshold {
                field_name: "nan_inf_strikes_to_isolate",
                actual: 0,
            });
        }
        if self.overload_strikes_to_isolate == 0 {
            return Err(DenormalGuardError::InvalidFaultStrikeThreshold {
                field_name: "overload_strikes_to_isolate",
                actual: 0,
            });
        }
        if self.subnormal_strikes_to_degrade == 0 {
            return Err(DenormalGuardError::InvalidFaultStrikeThreshold {
                field_name: "subnormal_strikes_to_degrade",
                actual: 0,
            });
        }
        if self.register_clobber_strikes_to_isolate == 0 {
            return Err(DenormalGuardError::InvalidFaultStrikeThreshold {
                field_name: "register_clobber_strikes_to_isolate",
                actual: 0,
            });
        }
        if self.auto_recover_clean_blocks == 0 {
            return Err(DenormalGuardError::InvalidRecoveryBlocks { actual: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotRecord {
    pub plugin_id: String,
    pub display_name: String,
    pub bus_name: String,
    pub insert_index: u32,
    pub state: PluginHealthState,
    pub nan_inf_strikes: u32,
    pub overload_strikes: u32,
    pub subnormal_burst_strikes: u32,
    pub register_clobber_strikes: u32,
    pub total_nan_inf_samples: u64,
    pub total_overload_samples: u64,
    pub total_subnormal_samples: u64,
    pub clean_blocks_since_fault: u32,
    pub last_fault_block_index: Option<u64>,
    pub last_fault_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PluginFaultIsolator {
    policy: IsolationPolicy,
    slots: BTreeMap<String, PluginSlotRecord>,
    quarantined_ids: BTreeSet<String>,
    hard_isolated_ids: BTreeSet<String>,
}

impl PluginFaultIsolator {
    pub fn new(policy: IsolationPolicy) -> Result<Self, DenormalGuardError> {
        policy.validate()?;
        Ok(Self {
            policy,
            slots: BTreeMap::new(),
            quarantined_ids: BTreeSet::new(),
            hard_isolated_ids: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> &IsolationPolicy {
        &self.policy
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: &str,
        display_name: &str,
        bus_name: &str,
        insert_index: u32,
    ) -> Result<(), DenormalGuardError> {
        if plugin_id.trim().is_empty() {
            return Err(DenormalGuardError::EmptyPluginId);
        }
        if self.slots.contains_key(plugin_id) {
            return Err(DenormalGuardError::DuplicatePluginId {
                plugin_id: plugin_id.to_string(),
            });
        }
        let record = PluginSlotRecord {
            plugin_id: plugin_id.to_string(),
            display_name: display_name.to_string(),
            bus_name: bus_name.to_string(),
            insert_index,
            state: PluginHealthState::Healthy,
            nan_inf_strikes: 0,
            overload_strikes: 0,
            subnormal_burst_strikes: 0,
            register_clobber_strikes: 0,
            total_nan_inf_samples: 0,
            total_overload_samples: 0,
            total_subnormal_samples: 0,
            clean_blocks_since_fault: 0,
            last_fault_block_index: None,
            last_fault_reason: None,
        };
        self.slots.insert(plugin_id.to_string(), record);
        Ok(())
    }

    pub fn record_block_outcome(
        &mut self,
        plugin_id: &str,
        block_index: u64,
        report: &BlockSanitizeReport,
        register_clobbered: bool,
    ) -> Result<PluginHealthState, DenormalGuardError> {
        let Some(slot) = self.slots.get_mut(plugin_id) else {
            return Err(DenormalGuardError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            });
        };

        let nan_inf = report.total_nan_inf_count();
        let overload = report.overload_count;
        let subnormal = report.subnormal_flushed_count;

        slot.total_nan_inf_samples = slot.total_nan_inf_samples.saturating_add(nan_inf);
        slot.total_overload_samples = slot.total_overload_samples.saturating_add(overload);
        slot.total_subnormal_samples = slot.total_subnormal_samples.saturating_add(subnormal);

        let mut fault_occurred = false;

        if nan_inf > 0 {
            slot.nan_inf_strikes = slot.nan_inf_strikes.saturating_add(1);
            slot.last_fault_block_index = Some(block_index);
            slot.last_fault_reason = Some(format!(
                "第 {} 块检测到 {} 个 NaN/Inf 异常采样",
                block_index, nan_inf
            ));
            fault_occurred = true;
        }

        if overload > 0 {
            slot.overload_strikes = slot.overload_strikes.saturating_add(1);
            slot.last_fault_block_index = Some(block_index);
            slot.last_fault_reason = Some(format!(
                "第 {} 块检测到 {} 个超高电平过载采样（峰值 {:.1} dBFS）",
                block_index, overload, report.peak_before_dbfs
            ));
            fault_occurred = true;
        }

        if register_clobbered {
            slot.register_clobber_strikes = slot.register_clobber_strikes.saturating_add(1);
            slot.last_fault_block_index = Some(block_index);
            slot.last_fault_reason = Some(format!(
                "第 {} 块检测到插件篡改浮点控制寄存器（MXCSR/FPCR）",
                block_index
            ));
            fault_occurred = true;
        }

        if subnormal >= self.policy.subnormal_burst_threshold {
            slot.subnormal_burst_strikes = slot.subnormal_burst_strikes.saturating_add(1);
            if !fault_occurred {
                slot.last_fault_block_index = Some(block_index);
                slot.last_fault_reason = Some(format!(
                    "第 {} 块检测到 {} 个非规格化浮点采样突增",
                    block_index, subnormal
                ));
            }
            fault_occurred = true;
        }

        if fault_occurred {
            slot.clean_blocks_since_fault = 0;
            if slot.nan_inf_strikes >= self.policy.nan_inf_strikes_to_isolate
                || slot.register_clobber_strikes >= self.policy.register_clobber_strikes_to_isolate
            {
                slot.state = PluginHealthState::HardIsolatedMuted;
                self.hard_isolated_ids.insert(plugin_id.to_string());
                self.quarantined_ids.remove(plugin_id);
            } else if slot.overload_strikes >= self.policy.overload_strikes_to_isolate {
                slot.state = if self.policy.bypass_passthrough_on_quarantine {
                    self.quarantined_ids.insert(plugin_id.to_string());
                    PluginHealthState::QuarantinedBypass
                } else {
                    self.hard_isolated_ids.insert(plugin_id.to_string());
                    PluginHealthState::HardIsolatedMuted
                };
            } else if slot.subnormal_burst_strikes >= self.policy.subnormal_strikes_to_degrade
                || slot.overload_strikes > 0
                || slot.nan_inf_strikes > 0
            {
                if slot.state == PluginHealthState::Healthy {
                    slot.state = PluginHealthState::Degraded;
                }
            }
        } else {
            slot.clean_blocks_since_fault = slot.clean_blocks_since_fault.saturating_add(1);
            if slot.state == PluginHealthState::Degraded
                && slot.clean_blocks_since_fault >= self.policy.auto_recover_clean_blocks
            {
                slot.state = PluginHealthState::Healthy;
                slot.overload_strikes = 0;
                slot.subnormal_burst_strikes = 0;
            }
        }

        Ok(slot.state)
    }

    pub fn should_process_plugin(&self, plugin_id: &str) -> Result<bool, DenormalGuardError> {
        let Some(slot) = self.slots.get(plugin_id) else {
            return Err(DenormalGuardError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            });
        };
        Ok(matches!(
            slot.state,
            PluginHealthState::Healthy | PluginHealthState::Degraded
        ))
    }

    pub fn reset_plugin_isolation(&mut self, plugin_id: &str) -> Result<(), DenormalGuardError> {
        let Some(slot) = self.slots.get_mut(plugin_id) else {
            return Err(DenormalGuardError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            });
        };
        slot.state = PluginHealthState::Healthy;
        slot.nan_inf_strikes = 0;
        slot.overload_strikes = 0;
        slot.subnormal_burst_strikes = 0;
        slot.register_clobber_strikes = 0;
        slot.clean_blocks_since_fault = 0;
        slot.last_fault_reason = None;
        self.quarantined_ids.remove(plugin_id);
        self.hard_isolated_ids.remove(plugin_id);
        Ok(())
    }

    pub fn record(&self, plugin_id: &str) -> Option<&PluginSlotRecord> {
        self.slots.get(plugin_id)
    }

    pub fn quarantined_plugins(&self) -> &BTreeSet<String> {
        &self.quarantined_ids
    }

    pub fn hard_isolated_plugins(&self) -> &BTreeSet<String> {
        &self.hard_isolated_ids
    }

    pub fn identify_primary_culprit(&self) -> Option<String> {
        let mut best: Option<&PluginSlotRecord> = None;
        for slot in self.slots.values() {
            if slot.state == PluginHealthState::Healthy && slot.total_nan_inf_samples == 0 {
                continue;
            }
            let replace = match best {
                None => true,
                Some(current) => {
                    let score_new = culprit_priority_tuple(slot);
                    let score_cur = culprit_priority_tuple(current);
                    score_new > score_cur
                }
            };
            if replace {
                best = Some(slot);
            }
        }
        best.map(|s| s.plugin_id.clone())
    }

    pub fn snapshot_by_bus(&self) -> BTreeMap<String, Vec<PluginSlotRecord>> {
        let mut grouped: BTreeMap<String, Vec<PluginSlotRecord>> = BTreeMap::new();
        for slot in self.slots.values() {
            grouped
                .entry(slot.bus_name.clone())
                .or_default()
                .push(slot.clone());
        }
        for list in grouped.values_mut() {
            list.sort_by_key(|s| (s.insert_index, s.plugin_id.clone()));
        }
        grouped
    }
}

fn culprit_priority_tuple(slot: &PluginSlotRecord) -> (u8, u64, u64, u32) {
    let state_rank = match slot.state {
        PluginHealthState::HardIsolatedMuted => 3,
        PluginHealthState::QuarantinedBypass => 2,
        PluginHealthState::Degraded => 1,
        PluginHealthState::Healthy => 0,
    };
    let reverse_insert = u32::MAX.saturating_sub(slot.insert_index);
    (
        state_rank,
        slot.total_nan_inf_samples,
        slot.total_overload_samples,
        reverse_insert,
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalGuardTelemetry {
    pub blocks_processed: u64,
    pub samples_processed: u64,
    pub ftz_daz_scopes_entered: u64,
    pub ftz_daz_software_fallback_blocks: u64,
    pub register_clobber_detections: u64,
    pub anti_denormal_blocks_injected: u64,
    pub nan_samples_sanitized: u64,
    pub pos_inf_samples_sanitized: u64,
    pub neg_inf_samples_sanitized: u64,
    pub overload_samples_sanitized: u64,
    pub subnormal_samples_flushed: u64,
    pub neg_zero_samples_normalized: u64,
    pub circuit_breaker_trips: u64,
    pub plugins_quarantined_total: u64,
    pub plugins_hard_isolated_total: u64,
    pub anomaly_histogram: BTreeMap<SampleAnomalyKind, u64>,
    pub max_observed_peak_dbfs: f64,
}

impl Default for DenormalGuardTelemetry {
    fn default() -> Self {
        Self {
            blocks_processed: 0,
            samples_processed: 0,
            ftz_daz_scopes_entered: 0,
            ftz_daz_software_fallback_blocks: 0,
            register_clobber_detections: 0,
            anti_denormal_blocks_injected: 0,
            nan_samples_sanitized: 0,
            pos_inf_samples_sanitized: 0,
            neg_inf_samples_sanitized: 0,
            overload_samples_sanitized: 0,
            subnormal_samples_flushed: 0,
            neg_zero_samples_normalized: 0,
            circuit_breaker_trips: 0,
            plugins_quarantined_total: 0,
            plugins_hard_isolated_total: 0,
            anomaly_histogram: BTreeMap::new(),
            max_observed_peak_dbfs: NEGATIVE_INFINITY_FLOOR_DBFS,
        }
    }
}

impl DenormalGuardTelemetry {
    pub fn record_sanitize_report(&mut self, report: &BlockSanitizeReport) {
        self.blocks_processed = self.blocks_processed.saturating_add(1);
        let block_samples = (report.frames as u64).saturating_mul(report.channels as u64);
        self.samples_processed = self.samples_processed.saturating_add(block_samples);

        self.nan_samples_sanitized = self.nan_samples_sanitized.saturating_add(report.nan_count);
        self.pos_inf_samples_sanitized = self
            .pos_inf_samples_sanitized
            .saturating_add(report.pos_inf_count);
        self.neg_inf_samples_sanitized = self
            .neg_inf_samples_sanitized
            .saturating_add(report.neg_inf_count);
        self.overload_samples_sanitized = self
            .overload_samples_sanitized
            .saturating_add(report.overload_count);
        self.subnormal_samples_flushed = self
            .subnormal_samples_flushed
            .saturating_add(report.subnormal_flushed_count);
        self.neg_zero_samples_normalized = self
            .neg_zero_samples_normalized
            .saturating_add(report.neg_zero_normalized_count);

        if report.circuit_breaker_tripped {
            self.circuit_breaker_trips = self.circuit_breaker_trips.saturating_add(1);
        }
        if report.peak_before_dbfs > self.max_observed_peak_dbfs {
            self.max_observed_peak_dbfs = report.peak_before_dbfs;
        }

        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::NaN,
            report.nan_count,
        );
        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::PositiveInfinity,
            report.pos_inf_count,
        );
        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::NegativeInfinity,
            report.neg_inf_count,
        );
        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::OverloadAboveCeiling,
            report.overload_count,
        );
        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::Subnormal,
            report.subnormal_flushed_count,
        );
        add_histogram(
            &mut self.anomaly_histogram,
            SampleAnomalyKind::NegativeZero,
            report.neg_zero_normalized_count,
        );
    }

    pub fn deterministic_fingerprint_fnv1a64(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        let fields = [
            self.blocks_processed,
            self.samples_processed,
            self.ftz_daz_scopes_entered,
            self.ftz_daz_software_fallback_blocks,
            self.register_clobber_detections,
            self.anti_denormal_blocks_injected,
            self.nan_samples_sanitized,
            self.pos_inf_samples_sanitized,
            self.neg_inf_samples_sanitized,
            self.overload_samples_sanitized,
            self.subnormal_samples_flushed,
            self.neg_zero_samples_normalized,
            self.circuit_breaker_trips,
            self.plugins_quarantined_total,
            self.plugins_hard_isolated_total,
        ];
        for val in fields {
            for b in val.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(FNV1A_PRIME);
            }
        }
        h
    }
}

fn add_histogram(map: &mut BTreeMap<SampleAnomalyKind, u64>, key: SampleAnomalyKind, count: u64) {
    if count > 0 {
        let entry = map.entry(key).or_insert(0);
        *entry = entry.saturating_add(count);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalGuardSpec {
    pub spec_name: String,
    pub target_arch: CpuArchitecture,
    pub ftz_daz_policy: FtzDazScopePolicy,
    pub anti_denormal: AntiDenormalConfig,
    pub bus_sanitizer: BusSanitizerConfig,
    pub isolation: IsolationPolicy,
}

impl Default for DenormalGuardSpec {
    fn default() -> Self {
        Self {
            spec_name: "default_realtime_audio_guard".to_string(),
            target_arch: CpuArchitecture::X86_64,
            ftz_daz_policy: FtzDazScopePolicy::default(),
            anti_denormal: AntiDenormalConfig::default(),
            bus_sanitizer: BusSanitizerConfig::default(),
            isolation: IsolationPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardSpecAuditReport {
    pub spec_name: String,
    pub compliant: bool,
    pub hardware_ftz_daz_ready: bool,
    pub software_fallback_ready: bool,
    pub diagnostics: Vec<DiagnosticEntry>,
}

impl DenormalGuardSpec {
    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        self.ftz_daz_policy.validate()?;
        self.anti_denormal.validate()?;
        self.bus_sanitizer.validate()?;
        self.isolation.validate()?;
        Ok(())
    }

    pub fn audit(&self) -> Result<GuardSpecAuditReport, DenormalGuardError> {
        self.validate()?;
        let cap = self.target_arch.capability();
        let mut diagnostics = Vec::new();
        let mut compliant = true;

        let hardware_ftz_daz_ready = cap.supports_ftz
            && cap.supports_daz
            && self.ftz_daz_policy.mode == FtzDazMode::FtzAndDaz;

        let software_fallback_ready = self.bus_sanitizer.flush_subnormals_in_software
            && self.anti_denormal.strategy != AntiDenormalStrategy::Disabled;

        if !hardware_ftz_daz_ready && !software_fallback_ready {
            compliant = false;
            diagnostics.push(DiagnosticEntry {
                code: "DENORMAL_NO_EFFECTIVE_PROTECTION",
                severity: DiagnosticSeverity::Critical,
                message:
                    "当前目标架构未同时启用硬件 FTZ/DAZ 且缺少软件非规格化清零与防非规格化偏置兜底"
                        .to_string(),
            });
        } else if !hardware_ftz_daz_ready {
            diagnostics.push(DiagnosticEntry {
                code: "DENORMAL_SOFTWARE_FALLBACK_ACTIVE",
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "目标架构 {:?} 不支持完整硬件 FTZ/DAZ，已由软件非规格化清零与微幅交变偏置兜底",
                    self.target_arch
                ),
            });
        }

        if self.bus_sanitizer.nan_inf_action == SanitizationAction::ClampToSafetyCeiling {
            compliant = false;
            diagnostics.push(DiagnosticEntry {
                code: "NAN_INF_INVALID_CLAMP_POLICY",
                severity: DiagnosticSeverity::Critical,
                message: "NaN/Inf 故障不允许仅采用限幅策略，必须执行清零或整块熔断静音".to_string(),
            });
        }

        if !self.ftz_daz_policy.verify_register_integrity_on_exit {
            diagnostics.push(DiagnosticEntry {
                code: "REGISTER_INTEGRITY_CHECK_DISABLED",
                severity: DiagnosticSeverity::Warning,
                message: "未开启作用域退出寄存器完整性校验，可能遗漏第三方插件篡改 MXCSR/FPCR 行为"
                    .to_string(),
            });
        }

        if self.anti_denormal.peak_noise_floor_dbfs() > -240.0 {
            diagnostics.push(DiagnosticEntry {
                code: "ANTI_DENORMAL_NOISE_FLOOR_ELEVATED",
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "防非规格化偏置底噪偏高（{:.1} dBFS），推荐保持在 -400 dBFS 以下（约 1e-25）",
                    self.anti_denormal.peak_noise_floor_dbfs()
                ),
            });
        }

        if diagnostics.is_empty() {
            diagnostics.push(DiagnosticEntry {
                code: "GUARD_SPEC_OPTIMAL",
                severity: DiagnosticSeverity::Info,
                message: "实时音频线程 FTZ/DAZ、微幅偏置与熔断清洗规范完全符合架构标准".to_string(),
            });
        }

        Ok(GuardSpecAuditReport {
            spec_name: self.spec_name.clone(),
            compliant,
            hardware_ftz_daz_ready,
            software_fallback_ready,
            diagnostics,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardedPluginBlockOutcome {
    pub plugin_id: String,
    pub block_index: u64,
    pub skipped_due_to_isolation: bool,
    pub bias_report: Option<BiasInjectionReport>,
    pub sanitize_report: BlockSanitizeReport,
    pub restore_report: ScopeRestoreReport,
    pub plugin_state_after: PluginHealthState,
}

#[derive(Debug, Clone)]
pub struct DenormalGuardRuntime {
    spec: DenormalGuardSpec,
    scope_stack: FtzDazScopeStack,
    injector: AntiDenormalInjector,
    sanitizer: OutputBusSanitizer,
    isolator: PluginFaultIsolator,
    telemetry: DenormalGuardTelemetry,
    block_counter: u64,
}

impl DenormalGuardRuntime {
    pub fn new(spec: DenormalGuardSpec) -> Result<Self, DenormalGuardError> {
        spec.validate()?;
        let scope_stack = FtzDazScopeStack::new(spec.target_arch);
        let injector = AntiDenormalInjector::new(spec.anti_denormal.clone())?;
        let sanitizer = OutputBusSanitizer::new(spec.bus_sanitizer.clone())?;
        let isolator = PluginFaultIsolator::new(spec.isolation.clone())?;
        Ok(Self {
            spec,
            scope_stack,
            injector,
            sanitizer,
            isolator,
            telemetry: DenormalGuardTelemetry::default(),
            block_counter: 0,
        })
    }

    pub fn spec(&self) -> &DenormalGuardSpec {
        &self.spec
    }

    pub fn scope_stack(&self) -> &FtzDazScopeStack {
        &self.scope_stack
    }

    pub fn scope_stack_mut(&mut self) -> &mut FtzDazScopeStack {
        &mut self.scope_stack
    }

    pub fn isolator(&self) -> &PluginFaultIsolator {
        &self.isolator
    }

    pub fn isolator_mut(&mut self) -> &mut PluginFaultIsolator {
        &mut self.isolator
    }

    pub fn telemetry(&self) -> &DenormalGuardTelemetry {
        &self.telemetry
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: &str,
        display_name: &str,
        bus_name: &str,
        insert_index: u32,
    ) -> Result<(), DenormalGuardError> {
        self.isolator
            .register_plugin(plugin_id, display_name, bus_name, insert_index)
    }

    pub fn process_plugin_block_f32<F>(
        &mut self,
        plugin_id: &str,
        interleaved_samples: &mut [f32],
        frames: usize,
        mut plugin_dsp: F,
    ) -> Result<GuardedPluginBlockOutcome, DenormalGuardError>
    where
        F: FnMut(&mut [f32], &mut FtzDazScopeStack),
    {
        let should_run = self.isolator.should_process_plugin(plugin_id)?;
        let prev_state = self
            .isolator
            .record(plugin_id)
            .map(|r| r.state)
            .unwrap_or(PluginHealthState::Healthy);

        self.block_counter = self.block_counter.saturating_add(1);
        let block_index = self.block_counter;

        let token = self.scope_stack.enter_scope(&self.spec.ftz_daz_policy)?;
        self.telemetry.ftz_daz_scopes_entered =
            self.telemetry.ftz_daz_scopes_entered.saturating_add(1);
        if token.software_fallback_active {
            self.telemetry.ftz_daz_software_fallback_blocks = self
                .telemetry
                .ftz_daz_software_fallback_blocks
                .saturating_add(1);
        }

        let mut bias_report = None;
        let skipped_due_to_isolation = !should_run;

        if should_run {
            if self.spec.anti_denormal.apply_before_plugin
                && self.spec.anti_denormal.strategy != AntiDenormalStrategy::Disabled
            {
                let report = self.injector.inject_f32_block(interleaved_samples);
                self.telemetry.anti_denormal_blocks_injected = self
                    .telemetry
                    .anti_denormal_blocks_injected
                    .saturating_add(1);
                bias_report = Some(report);
            }
            plugin_dsp(interleaved_samples, &mut self.scope_stack);
        } else if prev_state == PluginHealthState::HardIsolatedMuted {
            for sample in interleaved_samples.iter_mut() {
                *sample = 0.0;
            }
        }

        let sanitize_report = self
            .sanitizer
            .sanitize_interleaved_f32(interleaved_samples, frames)?;
        let restore_report = self.scope_stack.exit_scope(
            token,
            self.spec.ftz_daz_policy.verify_register_integrity_on_exit,
        )?;

        if restore_report.register_clobber_detected {
            self.telemetry.register_clobber_detections =
                self.telemetry.register_clobber_detections.saturating_add(1);
        }

        self.telemetry.record_sanitize_report(&sanitize_report);

        let plugin_state_after = if should_run {
            let next_state = self.isolator.record_block_outcome(
                plugin_id,
                block_index,
                &sanitize_report,
                restore_report.register_clobber_detected,
            )?;
            if next_state == PluginHealthState::QuarantinedBypass
                && prev_state != PluginHealthState::QuarantinedBypass
            {
                self.telemetry.plugins_quarantined_total =
                    self.telemetry.plugins_quarantined_total.saturating_add(1);
            }
            if next_state == PluginHealthState::HardIsolatedMuted
                && prev_state != PluginHealthState::HardIsolatedMuted
            {
                self.telemetry.plugins_hard_isolated_total =
                    self.telemetry.plugins_hard_isolated_total.saturating_add(1);
            }
            next_state
        } else {
            prev_state
        };

        Ok(GuardedPluginBlockOutcome {
            plugin_id: plugin_id.to_string(),
            block_index,
            skipped_due_to_isolation,
            bias_report,
            sanitize_report,
            restore_report,
            plugin_state_after,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DenormalGuardRegistry {
    specs: BTreeMap<String, DenormalGuardSpec>,
}

impl Default for DenormalGuardRegistry {
    fn default() -> Self {
        Self::with_builtin_presets()
    }
}

impl DenormalGuardRegistry {
    pub fn empty() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn with_builtin_presets() -> Self {
        let mut reg = Self::empty();
        for spec in builtin_guard_presets() {
            let _ = reg.register_spec(spec);
        }
        reg
    }

    pub fn register_spec(&mut self, spec: DenormalGuardSpec) -> Result<(), DenormalGuardError> {
        spec.validate()?;
        if self.specs.len() >= MAX_REGISTRY_SPECS && !self.specs.contains_key(&spec.spec_name) {
            return Err(DenormalGuardError::RegistryLimitExceeded {
                limit: MAX_REGISTRY_SPECS,
            });
        }
        self.specs.insert(spec.spec_name.clone(), spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&DenormalGuardSpec, DenormalGuardError> {
        self.specs
            .get(name)
            .ok_or_else(|| DenormalGuardError::PresetNotFound {
                preset_name: name.to_string(),
            })
    }

    pub fn list_names(&self) -> Vec<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn audit_all(&self) -> Result<BTreeMap<String, GuardSpecAuditReport>, DenormalGuardError> {
        let mut reports = BTreeMap::new();
        for (name, spec) in &self.specs {
            reports.insert(name.clone(), spec.audit()?);
        }
        Ok(reports)
    }
}

pub fn builtin_guard_presets() -> Vec<DenormalGuardSpec> {
    let x86_realtime = DenormalGuardSpec {
        spec_name: "realtime_low_latency_x86_64".to_string(),
        target_arch: CpuArchitecture::X86_64,
        ftz_daz_policy: FtzDazScopePolicy::default(),
        anti_denormal: AntiDenormalConfig::default(),
        bus_sanitizer: BusSanitizerConfig::default(),
        isolation: IsolationPolicy::default(),
    };

    let aarch64_realtime = DenormalGuardSpec {
        spec_name: "realtime_apple_silicon_aarch64".to_string(),
        target_arch: CpuArchitecture::Aarch64,
        ftz_daz_policy: FtzDazScopePolicy::default(),
        anti_denormal: AntiDenormalConfig::default(),
        bus_sanitizer: BusSanitizerConfig {
            sample_rate_hz: 96_000.0,
            max_block_size: 256,
            channel_count: 2,
            ..BusSanitizerConfig::default()
        },
        isolation: IsolationPolicy::default(),
    };

    let wasm_portable = DenormalGuardSpec {
        spec_name: "portable_software_fallback_wasm32".to_string(),
        target_arch: CpuArchitecture::Wasm32,
        ftz_daz_policy: FtzDazScopePolicy {
            mode: FtzDazMode::FtzAndDaz,
            enforce_nearest_even_rounding: true,
            max_nesting_depth: 8,
            fallback_to_software_flush_when_unsupported: true,
            verify_register_integrity_on_exit: true,
        },
        anti_denormal: AntiDenormalConfig {
            strategy: AntiDenormalStrategy::TriangularDitherMicroNoise,
            amplitude: 1.0e-25,
            subnormal_guard_threshold: 1.0e-20,
            seed: 0x2027_0102_0097_0003,
            apply_before_plugin: true,
            strip_after_chain: false,
        },
        bus_sanitizer: BusSanitizerConfig {
            sample_rate_hz: 48_000.0,
            max_block_size: 128,
            channel_count: 2,
            flush_subnormals_in_software: true,
            ..BusSanitizerConfig::default()
        },
        isolation: IsolationPolicy::default(),
    };

    let mastering_f64 = DenormalGuardSpec {
        spec_name: "mastering_ultra_clean_f64".to_string(),
        target_arch: CpuArchitecture::X86_64,
        ftz_daz_policy: FtzDazScopePolicy::default(),
        anti_denormal: AntiDenormalConfig {
            strategy: AntiDenormalStrategy::AdaptiveSilentChannelOnly,
            amplitude: 1.0e-28,
            subnormal_guard_threshold: 1.0e-24,
            seed: 0x2027_0102_0097_0004,
            apply_before_plugin: true,
            strip_after_chain: true,
        },
        bus_sanitizer: BusSanitizerConfig {
            sample_rate_hz: 192_000.0,
            max_block_size: 1024,
            channel_count: 2,
            overload_threshold_dbfs: 18.0,
            soft_clip_ceiling_dbfs: 12.0,
            overload_action: SanitizationAction::ClampToSafetyCeiling,
            mute_decay_ramp_samples: 128,
            latch_mute_blocks_after_trip: 2,
            ..BusSanitizerConfig::default()
        },
        isolation: IsolationPolicy {
            nan_inf_strikes_to_isolate: 1,
            overload_strikes_to_isolate: 2,
            subnormal_burst_threshold: 8,
            subnormal_strikes_to_degrade: 1,
            register_clobber_strikes_to_isolate: 1,
            auto_recover_clean_blocks: 256,
            bypass_passthrough_on_quarantine: true,
        },
    };

    let strict_sandbox = DenormalGuardSpec {
        spec_name: "strict_plugin_sandbox_audit".to_string(),
        target_arch: CpuArchitecture::X86_64,
        ftz_daz_policy: FtzDazScopePolicy {
            mode: FtzDazMode::FtzAndDaz,
            enforce_nearest_even_rounding: true,
            max_nesting_depth: 32,
            fallback_to_software_flush_when_unsupported: true,
            verify_register_integrity_on_exit: true,
        },
        anti_denormal: AntiDenormalConfig {
            strategy: AntiDenormalStrategy::AlternatingNyquistDc,
            amplitude: 1.0e-25,
            subnormal_guard_threshold: 1.0e-20,
            seed: 0x2027_0102_0097_0005,
            apply_before_plugin: true,
            strip_after_chain: false,
        },
        bus_sanitizer: BusSanitizerConfig {
            sample_rate_hz: 48_000.0,
            max_block_size: 512,
            channel_count: 8,
            overload_threshold_dbfs: 24.0,
            soft_clip_ceiling_dbfs: 18.0,
            nan_inf_action: SanitizationAction::MuteAllChannelsBlock,
            overload_action: SanitizationAction::MuteAllChannelsBlock,
            flush_subnormals_in_software: true,
            normalize_negative_zero: true,
            mute_decay_ramp_samples: 64,
            latch_mute_blocks_after_trip: 6,
        },
        isolation: IsolationPolicy {
            nan_inf_strikes_to_isolate: 1,
            overload_strikes_to_isolate: 1,
            subnormal_burst_threshold: 4,
            subnormal_strikes_to_degrade: 1,
            register_clobber_strikes_to_isolate: 1,
            auto_recover_clean_blocks: 512,
            bypass_passthrough_on_quarantine: false,
        },
    };

    vec![
        x86_realtime,
        aarch64_realtime,
        wasm_portable,
        mastering_f64,
        strict_sandbox,
    ]
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn linear_to_dbfs(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return NEGATIVE_INFINITY_FLOOR_DBFS;
    }
    let db = 20.0 * linear.log10();
    if db < NEGATIVE_INFINITY_FLOOR_DBFS {
        NEGATIVE_INFINITY_FLOOR_DBFS
    } else {
        db
    }
}

pub fn is_f32_subnormal_value(sample: f32) -> bool {
    sample != 0.0 && sample.is_finite() && sample.is_subnormal()
}

pub fn is_f64_subnormal_value(sample: f64) -> bool {
    sample != 0.0 && sample.is_finite() && sample.is_subnormal()
}
