use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub type DenormalGuardResult<T> = Result<T, DenormalGuardError>;

#[derive(Debug, Clone, PartialEq)]
pub enum DenormalGuardError {
    InvalidScopeDepth {
        current_depth: usize,
        max_depth: usize,
    },
    ScopeStackUnderflow,
    ScopeOwnerMismatch {
        required_id: String,
        actual_id: String,
    },
    ArchControlWordMismatch {
        arch_label: String,
        word_label: String,
    },
    InvalidInjectionAmplitude {
        amplitude: f64,
        min_allowed: f64,
        max_allowed: f64,
    },
    InvalidParam {
        reason: String,
    },
    EmptyPluginIdentifier,
    DuplicatePluginRegistration {
        plugin_id: String,
    },
    PluginNotRegistered {
        plugin_id: String,
    },
    PluginQuarantined {
        plugin_id: String,
        tamper_count: u32,
    },
    PluginTamperRejected {
        plugin_id: String,
        detail: String,
    },
    NonFiniteSampleDetected {
        index: usize,
        channel: usize,
    },
}

impl fmt::Display for DenormalGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScopeDepth {
                current_depth: c,
                max_depth: m,
            } => write!(f, "作用域深度超限：{}/{}", c, m),
            Self::ScopeStackUnderflow => write!(f, "浮点控制字作用域栈为空"),
            Self::ScopeOwnerMismatch {
                required_id: r,
                actual_id: a,
            } => write!(f, "作用域退出不匹配：{} != {}", r, a),
            Self::ArchControlWordMismatch {
                arch_label: a,
                word_label: w,
            } => write!(f, "架构 {} 与控制字 {} 不兼容", a, w),
            Self::InvalidInjectionAmplitude {
                amplitude: v,
                min_allowed: lo,
                max_allowed: hi,
            } => write!(f, "微抖动幅度 {} 越界 [{:e},{:e}]", v, lo, hi),
            Self::InvalidParam { reason } => write!(f, "非规格化防护参数无效：{}", reason),
            Self::EmptyPluginIdentifier => write!(f, "插件标识符不能为空"),
            Self::DuplicatePluginRegistration { plugin_id } => {
                write!(f, "插件 {} 重复注册", plugin_id)
            }
            Self::PluginNotRegistered { plugin_id } => write!(f, "未注册插件 {}", plugin_id),
            Self::PluginQuarantined {
                plugin_id,
                tamper_count,
            } => write!(f, "插件 {} 已因 {} 次篡改被隔离", plugin_id, tamper_count),
            Self::PluginTamperRejected { plugin_id, detail } => {
                write!(f, "插件 {} 被严格拒绝：{}", plugin_id, detail)
            }
            Self::NonFiniteSampleDetected { index, channel } => {
                write!(f, "非有限样本：声道 {} 索引 {}", channel, index)
            }
        }
    }
}

impl std::error::Error for DenormalGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CpuArchKind {
    X86_64,
    AArch64,
    GenericFallback,
}

impl CpuArchKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64 (MXCSR)",
            Self::AArch64 => "AArch64 (FPCR)",
            Self::GenericFallback => "通用纯软件回退架构",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FpRoundingMode {
    NearestEven,
    TowardNegativeInfinity,
    TowardPositiveInfinity,
    TowardZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControlWordDeltaSeverity {
    Informational,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlWordFieldDelta {
    pub field_name: String,
    pub severity: ControlWordDeltaSeverity,
    pub description_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct X86MxcsrWord {
    raw: u32,
}

impl X86MxcsrWord {
    const BIT_DE: u32 = 1 << 1;
    const BIT_UE: u32 = 1 << 4;
    const STICKY_MASK: u32 = 0x003F;
    const BIT_DAZ: u32 = 1 << 6;
    const MASKS_ALL: u32 = 0x1F80;
    const RC_MASK: u32 = 0x6000;
    const BIT_FTZ: u32 = 1 << 15;

    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }
    pub fn raw(self) -> u32 {
        self.raw
    }
    pub fn default_ieee754() -> Self {
        Self::from_raw(Self::MASKS_ALL)
    }
    pub fn standard_dsp_guarded() -> Self {
        Self::from_raw(Self::MASKS_ALL | Self::BIT_FTZ | Self::BIT_DAZ)
    }
    pub fn ftz_enabled(self) -> bool {
        (self.raw & Self::BIT_FTZ) != 0
    }
    pub fn daz_enabled(self) -> bool {
        (self.raw & Self::BIT_DAZ) != 0
    }
    pub fn all_exceptions_masked(self) -> bool {
        (self.raw & Self::MASKS_ALL) == Self::MASKS_ALL
    }
    pub fn is_dsp_denormal_safe(self) -> bool {
        self.ftz_enabled() && self.daz_enabled() && self.all_exceptions_masked()
    }
    pub fn has_denormal_flag(self) -> bool {
        (self.raw & Self::BIT_DE) != 0
    }
    pub fn has_underflow_flag(self) -> bool {
        (self.raw & Self::BIT_UE) != 0
    }
    pub fn rounding_mode(self) -> FpRoundingMode {
        match (self.raw & Self::RC_MASK) >> 13 {
            0 => FpRoundingMode::NearestEven,
            1 => FpRoundingMode::TowardNegativeInfinity,
            2 => FpRoundingMode::TowardPositiveInfinity,
            _ => FpRoundingMode::TowardZero,
        }
    }
    pub fn with_ftz(self, on: bool) -> Self {
        Self::from_raw(if on {
            self.raw | Self::BIT_FTZ
        } else {
            self.raw & !Self::BIT_FTZ
        })
    }
    pub fn with_daz(self, on: bool) -> Self {
        Self::from_raw(if on {
            self.raw | Self::BIT_DAZ
        } else {
            self.raw & !Self::BIT_DAZ
        })
    }
    pub fn clear_sticky_flags(self) -> Self {
        Self::from_raw(self.raw & !Self::STICKY_MASK)
    }
    pub fn with_rounding_mode(self, mode: FpRoundingMode) -> Self {
        let b = match mode {
            FpRoundingMode::NearestEven => 0u32,
            FpRoundingMode::TowardNegativeInfinity => 1,
            FpRoundingMode::TowardPositiveInfinity => 2,
            FpRoundingMode::TowardZero => 3,
        };
        Self::from_raw((self.raw & !Self::RC_MASK) | (b << 13))
    }
    pub fn diff_against(self, b: Self) -> Vec<ControlWordFieldDelta> {
        let mut out = Vec::new();
        let (f, d) = (self.ftz_enabled(), self.daz_enabled());
        if f != b.ftz_enabled() {
            add_delta(&mut out, "MXCSR.FTZ", b.ftz_enabled() && !f, "FTZ 变更");
        }
        if d != b.daz_enabled() {
            add_delta(&mut out, "MXCSR.DAZ", b.daz_enabled() && !d, "DAZ 变更");
        }
        if self.rounding_mode() != b.rounding_mode() {
            add_delta(&mut out, "MXCSR.RC", true, "舍入变更");
        }
        if (self.raw & Self::MASKS_ALL) != (b.raw & Self::MASKS_ALL) {
            let unmasked = !self.all_exceptions_masked();
            add_delta(&mut out, "MXCSR.MASK", unmasked, "异常屏蔽变更");
        }
        if (self.raw & Self::STICKY_MASK) != (b.raw & Self::STICKY_MASK) {
            out.push(ControlWordFieldDelta {
                field_name: String::from("MXCSR.STICKY"),
                severity: ControlWordDeltaSeverity::Informational,
                description_zh: String::from("粘滞标志变更"),
            });
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AArch64FpcrWord {
    raw: u64,
}

impl AArch64FpcrWord {
    const BIT_AH: u64 = 1 << 1;
    const TRAP_MASK: u64 = (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11) | (1 << 12) | (1 << 15);
    const BIT_FZ16: u64 = 1 << 19;
    const RMODE_MASK: u64 = 0b11 << 22;
    const BIT_FZ: u64 = 1 << 24;
    const BIT_DN: u64 = 1 << 25;

    pub fn from_raw(raw: u64) -> Self {
        Self { raw }
    }
    pub fn raw(self) -> u64 {
        self.raw
    }
    pub fn default_ieee754() -> Self {
        Self::from_raw(0)
    }
    pub fn standard_dsp_guarded() -> Self {
        Self::from_raw(Self::BIT_FZ | Self::BIT_FZ16 | Self::BIT_DN)
    }
    pub fn fz_enabled(self) -> bool {
        (self.raw & Self::BIT_FZ) != 0
    }
    pub fn fz16_enabled(self) -> bool {
        (self.raw & Self::BIT_FZ16) != 0
    }
    pub fn dn_enabled(self) -> bool {
        (self.raw & Self::BIT_DN) != 0
    }
    pub fn has_any_trap_enabled(self) -> bool {
        (self.raw & Self::TRAP_MASK) != 0
    }
    pub fn is_dsp_denormal_safe(self) -> bool {
        self.fz_enabled() && !self.has_any_trap_enabled()
    }
    pub fn rounding_mode(self) -> FpRoundingMode {
        match (self.raw & Self::RMODE_MASK) >> 22 {
            0 => FpRoundingMode::NearestEven,
            1 => FpRoundingMode::TowardPositiveInfinity,
            2 => FpRoundingMode::TowardNegativeInfinity,
            _ => FpRoundingMode::TowardZero,
        }
    }
    pub fn with_fz(self, on: bool) -> Self {
        Self::from_raw(if on {
            self.raw | Self::BIT_FZ
        } else {
            self.raw & !Self::BIT_FZ
        })
    }
    pub fn with_alternate_handling(self, on: bool) -> Self {
        Self::from_raw(if on {
            self.raw | Self::BIT_AH
        } else {
            self.raw & !Self::BIT_AH
        })
    }
    pub fn with_rounding_mode(self, mode: FpRoundingMode) -> Self {
        let b = match mode {
            FpRoundingMode::NearestEven => 0u64,
            FpRoundingMode::TowardPositiveInfinity => 1,
            FpRoundingMode::TowardNegativeInfinity => 2,
            FpRoundingMode::TowardZero => 3,
        };
        Self::from_raw((self.raw & !Self::RMODE_MASK) | (b << 22))
    }
    pub fn diff_against(self, b: Self) -> Vec<ControlWordFieldDelta> {
        let mut out = Vec::new();
        let fz = self.fz_enabled();
        if fz != b.fz_enabled() {
            add_delta(&mut out, "FPCR.FZ", b.fz_enabled() && !fz, "FZ 变更");
        }
        if self.fz16_enabled() != b.fz16_enabled() {
            add_delta(&mut out, "FPCR.FZ16", false, "FZ16 变更");
        }
        if self.rounding_mode() != b.rounding_mode() {
            add_delta(&mut out, "FPCR.RMode", true, "舍入变更");
        }
        if (self.raw & Self::TRAP_MASK) != (b.raw & Self::TRAP_MASK) {
            let trap = self.has_any_trap_enabled();
            add_delta(&mut out, "FPCR.TRAPS", trap, "陷阱位变更");
        }
        if (self.raw & Self::BIT_AH) != (b.raw & Self::BIT_AH) {
            add_delta(&mut out, "FPCR.AH", false, "AH 位变更");
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpControlWordSnapshot {
    X86Mxcsr(X86MxcsrWord),
    AArch64Fpcr(AArch64FpcrWord),
    SoftwareOnly {
        software_ftz_active: bool,
        software_daz_active: bool,
    },
}

impl FpControlWordSnapshot {
    pub fn arch(self) -> CpuArchKind {
        match self {
            Self::X86Mxcsr(_) => CpuArchKind::X86_64,
            Self::AArch64Fpcr(_) => CpuArchKind::AArch64,
            Self::SoftwareOnly { .. } => CpuArchKind::GenericFallback,
        }
    }
    pub fn default_ieee754_for(arch: CpuArchKind) -> Self {
        match arch {
            CpuArchKind::X86_64 => Self::X86Mxcsr(X86MxcsrWord::default_ieee754()),
            CpuArchKind::AArch64 => Self::AArch64Fpcr(AArch64FpcrWord::default_ieee754()),
            CpuArchKind::GenericFallback => Self::SoftwareOnly {
                software_ftz_active: false,
                software_daz_active: false,
            },
        }
    }
    pub fn standard_dsp_guarded_for(arch: CpuArchKind) -> Self {
        match arch {
            CpuArchKind::X86_64 => Self::X86Mxcsr(X86MxcsrWord::standard_dsp_guarded()),
            CpuArchKind::AArch64 => Self::AArch64Fpcr(AArch64FpcrWord::standard_dsp_guarded()),
            CpuArchKind::GenericFallback => Self::SoftwareOnly {
                software_ftz_active: true,
                software_daz_active: true,
            },
        }
    }
    pub fn is_denormal_guarded(self) -> bool {
        match self {
            Self::X86Mxcsr(w) => w.is_dsp_denormal_safe(),
            Self::AArch64Fpcr(w) => w.is_dsp_denormal_safe(),
            Self::SoftwareOnly {
                software_ftz_active: f,
                software_daz_active: d,
            } => f && d,
        }
    }
    pub fn apply_contract(self, c: &FpGuardScopeContract) -> Self {
        match self {
            Self::X86Mxcsr(w) => {
                let mut r = (w.raw & !X86MxcsrWord::RC_MASK) | X86MxcsrWord::MASKS_ALL;
                if c.require_ftz {
                    r = (r | X86MxcsrWord::BIT_FTZ) & !X86MxcsrWord::STICKY_MASK;
                }
                if c.require_daz {
                    r |= X86MxcsrWord::BIT_DAZ;
                }
                Self::X86Mxcsr(X86MxcsrWord::from_raw(r))
            }
            Self::AArch64Fpcr(w) => {
                let mut r = w.raw & !(AArch64FpcrWord::RMODE_MASK | AArch64FpcrWord::TRAP_MASK);
                if c.require_ftz {
                    r |= AArch64FpcrWord::BIT_FZ | AArch64FpcrWord::BIT_FZ16;
                }
                Self::AArch64Fpcr(AArch64FpcrWord::from_raw(r))
            }
            Self::SoftwareOnly {
                software_ftz_active: f,
                software_daz_active: d,
            } => Self::SoftwareOnly {
                software_ftz_active: f || c.require_ftz,
                software_daz_active: d || c.require_daz,
            },
        }
    }
    pub fn diff_against(self, base: Self) -> DenormalGuardResult<Vec<ControlWordFieldDelta>> {
        match (self, base) {
            (Self::X86Mxcsr(a), Self::X86Mxcsr(b)) => Ok(a.diff_against(b)),
            (Self::AArch64Fpcr(a), Self::AArch64Fpcr(b)) => Ok(a.diff_against(b)),
            (
                Self::SoftwareOnly {
                    software_ftz_active: cf,
                    software_daz_active: cd,
                },
                Self::SoftwareOnly {
                    software_ftz_active: bf,
                    software_daz_active: bd,
                },
            ) => {
                let mut out = Vec::new();
                if cf != bf {
                    add_delta(&mut out, "SOFT.FTZ", bf && !cf, "软件 FTZ 变更");
                }
                if cd != bd {
                    add_delta(&mut out, "SOFT.DAZ", bd && !cd, "软件 DAZ 变更");
                }
                Ok(out)
            }
            _ => Err(arch_err(base.arch(), self)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpGuardScopeContract {
    pub scope_id: String,
    pub require_ftz: bool,
    pub require_daz: bool,
}

impl FpGuardScopeContract {
    pub fn realtime_audio_root(id: impl Into<String>) -> Self {
        Self {
            scope_id: id.into(),
            require_ftz: true,
            require_daz: true,
        }
    }
    pub fn third_party_plugin(id: impl Into<String>) -> Self {
        Self {
            scope_id: id.into(),
            require_ftz: true,
            require_daz: true,
        }
    }
}

#[derive(Debug, Clone)]
struct ScopeFrame {
    scope_id: String,
    saved_before: FpControlWordSnapshot,
    applied_word: FpControlWordSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeExitAudit {
    pub scope_id: String,
    pub restored_word: FpControlWordSnapshot,
    pub external_drift_deltas: Vec<ControlWordFieldDelta>,
    pub drift_detected: bool,
}

#[derive(Debug, Clone)]
pub struct FpGuardScopeStack {
    arch: CpuArchKind,
    max_depth: usize,
    current_word: FpControlWordSnapshot,
    frames: Vec<ScopeFrame>,
    total_drift_events: u64,
}

impl FpGuardScopeStack {
    pub fn new(
        arch: CpuArchKind,
        init: FpControlWordSnapshot,
        max_depth: usize,
    ) -> DenormalGuardResult<Self> {
        if init.arch() != arch {
            return Err(arch_err(arch, init));
        }
        if max_depth == 0 || max_depth > 64 {
            return Err(DenormalGuardError::InvalidScopeDepth {
                current_depth: 0,
                max_depth,
            });
        }
        Ok(Self {
            arch,
            max_depth,
            current_word: init,
            frames: Vec::new(),
            total_drift_events: 0,
        })
    }
    pub fn current_word(&self) -> FpControlWordSnapshot {
        self.current_word
    }
    pub fn depth(&self) -> usize {
        self.frames.len()
    }
    pub fn total_drift_events(&self) -> u64 {
        self.total_drift_events
    }
    pub fn enter_scope(
        &mut self,
        c: &FpGuardScopeContract,
    ) -> DenormalGuardResult<FpControlWordSnapshot> {
        if self.frames.len() >= self.max_depth {
            return Err(DenormalGuardError::InvalidScopeDepth {
                current_depth: self.frames.len(),
                max_depth: self.max_depth,
            });
        }
        let saved = self.current_word;
        let applied = saved.apply_contract(c);
        self.current_word = applied;
        self.frames.push(ScopeFrame {
            scope_id: c.scope_id.clone(),
            saved_before: saved,
            applied_word: applied,
        });
        Ok(applied)
    }
    pub fn simulate_external_register_mutation(
        &mut self,
        word: FpControlWordSnapshot,
    ) -> DenormalGuardResult<()> {
        if word.arch() != self.arch {
            return Err(arch_err(self.arch, word));
        }
        self.current_word = word;
        Ok(())
    }
    pub fn exit_scope(&mut self, scope_id: &str) -> DenormalGuardResult<ScopeExitAudit> {
        let Some(top) = self.frames.last() else {
            return Err(DenormalGuardError::ScopeStackUnderflow);
        };
        if top.scope_id != scope_id {
            return Err(DenormalGuardError::ScopeOwnerMismatch {
                required_id: top.scope_id.clone(),
                actual_id: String::from(scope_id),
            });
        }
        let Some(f) = self.frames.pop() else {
            return Err(DenormalGuardError::ScopeStackUnderflow);
        };
        let deltas = self.current_word.diff_against(f.applied_word)?;
        let drift = deltas
            .iter()
            .any(|d| d.severity != ControlWordDeltaSeverity::Informational);
        if drift {
            self.total_drift_events += 1;
        }
        self.current_word = f.saved_before;
        Ok(ScopeExitAudit {
            scope_id: f.scope_id,
            restored_word: f.saved_before,
            external_drift_deltas: deltas,
            drift_detected: drift,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormatKind {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    InternalDsp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginRegisterTamperPolicy {
    RestoreAndAudit,
    RestoreAndQuarantine,
    StrictRejectOnTamper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBoundaryContract {
    pub plugin_id: String,
    pub display_name: String,
    pub format: PluginFormatKind,
    pub tamper_policy: PluginRegisterTamperPolicy,
    pub quarantine_threshold: u32,
    pub enable_software_ftz_wrap: bool,
    pub enable_anti_denormal_injection: bool,
}

impl PluginBoundaryContract {
    pub fn standard_third_party(
        id: impl Into<String>,
        name: impl Into<String>,
        format: PluginFormatKind,
    ) -> Self {
        Self {
            plugin_id: id.into(),
            display_name: name.into(),
            format,
            tamper_policy: PluginRegisterTamperPolicy::RestoreAndQuarantine,
            quarantine_threshold: 3,
            enable_software_ftz_wrap: true,
            enable_anti_denormal_injection: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBoundaryAuditEntry {
    pub call_seq: u64,
    pub plugin_id: String,
    pub restored_word: FpControlWordSnapshot,
    pub deltas: Vec<ControlWordFieldDelta>,
    pub tamper_detected: bool,
    pub restoration_applied: bool,
    pub quarantine_triggered: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct PluginBoundaryAuditor {
    contracts: BTreeMap<String, PluginBoundaryContract>,
    stats: BTreeMap<String, (u32, bool)>,
    next_call_seq: u64,
}

impl PluginBoundaryAuditor {
    pub fn new(_max_entries: usize) -> Self {
        Self {
            contracts: BTreeMap::new(),
            stats: BTreeMap::new(),
            next_call_seq: 1,
        }
    }
    pub fn register_plugin(&mut self, c: PluginBoundaryContract) -> DenormalGuardResult<()> {
        if c.plugin_id.trim().is_empty() {
            return Err(DenormalGuardError::EmptyPluginIdentifier);
        }
        if self.contracts.contains_key(&c.plugin_id) {
            return Err(DenormalGuardError::DuplicatePluginRegistration {
                plugin_id: c.plugin_id,
            });
        }
        let id = c.plugin_id.clone();
        self.contracts.insert(id.clone(), c);
        self.stats.insert(id, (0, false));
        Ok(())
    }
    pub fn quarantined_plugins(&self) -> BTreeSet<String> {
        self.stats
            .iter()
            .filter(|(_, (_, q))| *q)
            .map(|(k, _)| k.clone())
            .collect()
    }
    pub fn reset_quarantine(&mut self, id: &str) -> DenormalGuardResult<()> {
        let Some(st) = self.stats.get_mut(id) else {
            return Err(not_reg(id));
        };
        *st = (0, false);
        Ok(())
    }
    pub fn preflight_check(&self, id: &str) -> DenormalGuardResult<&PluginBoundaryContract> {
        let Some(c) = self.contracts.get(id) else {
            return Err(not_reg(id));
        };
        if let Some((cnt, true)) = self.stats.get(id) {
            return Err(DenormalGuardError::PluginQuarantined {
                plugin_id: String::from(id),
                tamper_count: *cnt,
            });
        }
        Ok(c)
    }
    pub fn audit_plugin_call(
        &mut self,
        id: &str,
        before: FpControlWordSnapshot,
        after: FpControlWordSnapshot,
    ) -> DenormalGuardResult<PluginBoundaryAuditEntry> {
        let c = self.preflight_check(id)?.clone();
        let deltas = after.diff_against(before)?;
        let tamper = deltas
            .iter()
            .any(|d| d.severity == ControlWordDeltaSeverity::Critical);
        let mut quar_hit = false;
        if tamper {
            if let Some((cnt, quar)) = self.stats.get_mut(id) {
                *cnt += 1;
                if c.tamper_policy == PluginRegisterTamperPolicy::RestoreAndQuarantine
                    && c.quarantine_threshold > 0
                    && *cnt >= c.quarantine_threshold
                {
                    *quar = true;
                    quar_hit = true;
                }
            }
        }
        let seq = self.next_call_seq;
        self.next_call_seq += 1;
        let summary_zh = if !tamper {
            format!("插件 {} 边界控制字完好", c.display_name)
        } else if quar_hit {
            format!("插件 {} 篡改达阈值已隔离", c.display_name)
        } else {
            format!("插件 {} 篡改控制字已恢复", c.display_name)
        };
        if tamper && c.tamper_policy == PluginRegisterTamperPolicy::StrictRejectOnTamper {
            return Err(DenormalGuardError::PluginTamperRejected {
                plugin_id: String::from(id),
                detail: summary_zh,
            });
        }
        Ok(PluginBoundaryAuditEntry {
            call_seq: seq,
            plugin_id: String::from(id),
            restored_word: before,
            deltas,
            tamper_detected: tamper,
            restoration_applied: after != before,
            quarantine_triggered: quar_hit,
            summary_zh,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoftwareFtzPolicy {
    pub flush_threshold_f32: f32,
    pub flush_threshold_f64: f64,
    pub sanitize_non_finite: bool,
}

impl SoftwareFtzPolicy {
    pub fn default_policy() -> Self {
        Self {
            flush_threshold_f32: 1.0e-30_f32,
            flush_threshold_f64: 1.0e-300_f64,
            sanitize_non_finite: true,
        }
    }
    pub fn validate(&self) -> DenormalGuardResult<()> {
        if !(self.flush_threshold_f32.is_finite()
            && self.flush_threshold_f32 > 0.0
            && self.flush_threshold_f64.is_finite()
            && self.flush_threshold_f64 > 0.0)
        {
            return Err(param_err("软件零冲刷阈值须为正有限值"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SoftwareFtzStats {
    pub total_samples: u64,
    pub subnormal_flushed: u64,
    pub below_threshold_flushed: u64,
    pub non_finite_zeroed: u64,
}

impl SoftwareFtzStats {
    pub fn total_flushed(&self) -> u64 {
        self.subnormal_flushed + self.below_threshold_flushed + self.non_finite_zeroed
    }
}

#[derive(Debug, Clone)]
pub struct SoftwareFtzProcessor {
    policy: SoftwareFtzPolicy,
    cumulative_stats: SoftwareFtzStats,
}

impl SoftwareFtzProcessor {
    pub fn new(policy: SoftwareFtzPolicy) -> DenormalGuardResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            cumulative_stats: SoftwareFtzStats::default(),
        })
    }
    fn run_block<T: Copy>(
        &mut self,
        ch: usize,
        buf: &mut [T],
        thresh: f64,
        inspect: fn(T) -> (bool, bool, f64),
        zero: T,
    ) -> DenormalGuardResult<SoftwareFtzStats> {
        if buf.is_empty() {
            return Err(param_err("软件 FTZ 缓冲区为空"));
        }
        let mut st = SoftwareFtzStats::default();
        for (i, s) in buf.iter_mut().enumerate() {
            let (fin, sub, abs_v) = inspect(*s);
            st.total_samples += 1;
            if !fin {
                if !self.policy.sanitize_non_finite {
                    return Err(DenormalGuardError::NonFiniteSampleDetected {
                        index: i,
                        channel: ch,
                    });
                }
                st.non_finite_zeroed += 1;
                *s = zero;
            } else if abs_v != 0.0 && sub {
                st.subnormal_flushed += 1;
                *s = zero;
            } else if abs_v != 0.0 && abs_v < thresh {
                st.below_threshold_flushed += 1;
                *s = zero;
            }
        }
        self.cumulative_stats.total_samples += st.total_samples;
        self.cumulative_stats.subnormal_flushed += st.subnormal_flushed;
        self.cumulative_stats.below_threshold_flushed += st.below_threshold_flushed;
        self.cumulative_stats.non_finite_zeroed += st.non_finite_zeroed;
        Ok(st)
    }
    pub fn process_block_f32(
        &mut self,
        ch: usize,
        buf: &mut [f32],
    ) -> DenormalGuardResult<SoftwareFtzStats> {
        let t = self.policy.flush_threshold_f32 as f64;
        self.run_block(
            ch,
            buf,
            t,
            |v| (v.is_finite(), v.is_subnormal(), (v as f64).abs()),
            0.0_f32,
        )
    }
    pub fn process_block_f64(
        &mut self,
        ch: usize,
        buf: &mut [f64],
    ) -> DenormalGuardResult<SoftwareFtzStats> {
        let t = self.policy.flush_threshold_f64;
        self.run_block(
            ch,
            buf,
            t,
            |v| (v.is_finite(), v.is_subnormal(), v.abs()),
            0.0_f64,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AntiDenormalInjectionMode {
    Disabled,
    AlternatingDcOffset,
    TriangularMicroNoise,
    NyquistAlternatingPulse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiDenormalInjectionConfig {
    pub mode: AntiDenormalInjectionMode,
    pub amplitude_f64: f64,
    pub prng_seed: u64,
    pub activity_gate_abs: f64,
}

impl AntiDenormalInjectionConfig {
    const MIN_AMP: f64 = 1.0e-26;
    const MAX_AMP: f64 = 1.0e-15;
    pub fn default_alternating_dc() -> Self {
        Self {
            mode: AntiDenormalInjectionMode::AlternatingDcOffset,
            amplitude_f64: 1.0e-20,
            prng_seed: 0x9E37_79B9_7F4A_7C15,
            activity_gate_abs: 0.0,
        }
    }
    pub fn default_tpdf_micro_noise() -> Self {
        Self {
            mode: AntiDenormalInjectionMode::TriangularMicroNoise,
            amplitude_f64: 1.0e-20,
            prng_seed: 0xD1B5_4A32_D192_ED03,
            activity_gate_abs: 1.0e-8,
        }
    }
    pub fn validate(&self) -> DenormalGuardResult<()> {
        if self.mode == AntiDenormalInjectionMode::Disabled {
            return Ok(());
        }
        let amp = self.amplitude_f64;
        if !amp.is_finite() || amp < Self::MIN_AMP || amp > Self::MAX_AMP {
            return Err(DenormalGuardError::InvalidInjectionAmplitude {
                amplitude: amp,
                min_allowed: Self::MIN_AMP,
                max_allowed: Self::MAX_AMP,
            });
        }
        if !self.activity_gate_abs.is_finite() || self.activity_gate_abs < 0.0 {
            return Err(param_err("微抖动门控阈值须非负"));
        }
        Ok(())
    }
    pub fn injection_floor_dbfs(&self) -> f64 {
        if self.mode == AntiDenormalInjectionMode::Disabled {
            f64::NEG_INFINITY
        } else {
            linear_to_dbfs(self.amplitude_f64)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AntiDenormalInjectionReport {
    pub samples_visited: u64,
    pub samples_injected: u64,
    pub cumulative_dc_sum: f64,
}

impl AntiDenormalInjectionReport {
    pub fn mean_dc_offset(&self) -> f64 {
        if self.samples_injected == 0 {
            0.0
        } else {
            self.cumulative_dc_sum / self.samples_injected as f64
        }
    }
}

#[derive(Debug, Clone)]
pub struct AntiDenormalInjector {
    config: AntiDenormalInjectionConfig,
    prng_state: u64,
    polarity_positive: bool,
}

impl AntiDenormalInjector {
    pub fn new(config: AntiDenormalInjectionConfig) -> DenormalGuardResult<Self> {
        config.validate()?;
        let prng_state = if config.prng_seed == 0 {
            0xA076_1D64_78BD_642F
        } else {
            config.prng_seed
        };
        Ok(Self {
            config,
            prng_state,
            polarity_positive: true,
        })
    }
    fn next_unit(&mut self) -> f64 {
        let mut x = self.prng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.prng_state = if x == 0 { 0x9E37_79B9_7F4A_7C15 } else { x };
        (((self.prng_state >> 11) as f64) / ((1u64 << 53) as f64)) * 2.0 - 1.0
    }
    fn step_delta(&mut self, idx: usize, abs_v: f64, rep: &mut AntiDenormalInjectionReport) -> f64 {
        if self.config.activity_gate_abs > 0.0 && abs_v > self.config.activity_gate_abs {
            return 0.0;
        }
        let amp = self.config.amplitude_f64;
        let d = match self.config.mode {
            AntiDenormalInjectionMode::Disabled => 0.0,
            AntiDenormalInjectionMode::AlternatingDcOffset => {
                self.polarity_positive = !self.polarity_positive;
                if self.polarity_positive { -amp } else { amp }
            }
            AntiDenormalInjectionMode::TriangularMicroNoise => {
                0.5 * (self.next_unit() + self.next_unit()) * amp
            }
            AntiDenormalInjectionMode::NyquistAlternatingPulse => {
                if (idx & 1) == 0 {
                    amp
                } else {
                    -amp
                }
            }
        };
        rep.samples_injected += 1;
        rep.cumulative_dc_sum += d;
        d
    }
    fn inject_slice<T: Copy>(
        &mut self,
        buf: &mut [T],
        abs_fn: fn(T) -> f64,
        add_fn: fn(T, f64) -> T,
    ) -> DenormalGuardResult<AntiDenormalInjectionReport> {
        if buf.is_empty() {
            return Err(param_err("微抖动注入缓冲区为空"));
        }
        let mut rep = AntiDenormalInjectionReport {
            samples_visited: buf.len() as u64,
            ..Default::default()
        };
        if self.config.mode != AntiDenormalInjectionMode::Disabled {
            for (i, s) in buf.iter_mut().enumerate() {
                let d = self.step_delta(i, abs_fn(*s), &mut rep);
                *s = add_fn(*s, d);
            }
        }
        Ok(rep)
    }
    pub fn inject_block_f32(
        &mut self,
        buf: &mut [f32],
    ) -> DenormalGuardResult<AntiDenormalInjectionReport> {
        self.inject_slice(buf, |v| (v as f64).abs(), |v, d| v + d as f32)
    }
    pub fn inject_block_f64(
        &mut self,
        buf: &mut [f64],
    ) -> DenormalGuardResult<AntiDenormalInjectionReport> {
        self.inject_slice(buf, f64::abs, |v, d| v + d)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailDecayState {
    ActiveSignal,
    DecayingTail,
    SilenceHoldCountdown,
    FlushedSleeping,
    Bypassed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailSilenceDetectorConfig {
    pub sample_rate_hz: u32,
    pub silence_threshold_dbfs: f64,
    pub wake_threshold_dbfs: f64,
    pub hold_duration_ms: u32,
    pub force_flush_subnormal_ratio: f64,
}

impl TailSilenceDetectorConfig {
    pub fn standard_reverb_tail(sr: u32) -> Self {
        Self {
            sample_rate_hz: sr,
            silence_threshold_dbfs: -120.0,
            wake_threshold_dbfs: -108.0,
            hold_duration_ms: 250,
            force_flush_subnormal_ratio: 0.15,
        }
    }
    pub fn validate(&self) -> DenormalGuardResult<()> {
        let ok = (8000..=768_000).contains(&self.sample_rate_hz)
            && (-240.0..=-20.0).contains(&self.silence_threshold_dbfs)
            && self.wake_threshold_dbfs >= self.silence_threshold_dbfs
            && (1..=30_000).contains(&self.hold_duration_ms)
            && self.force_flush_subnormal_ratio > 0.0
            && self.force_flush_subnormal_ratio <= 1.0;
        if !ok {
            return Err(param_err("尾音静默配置非法"));
        }
        Ok(())
    }
    pub fn required_hold_samples(&self) -> u64 {
        ((self.sample_rate_hz as u64).saturating_mul(self.hold_duration_ms as u64) / 1000).max(1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailBlockObservation {
    pub block_size: usize,
    pub input_peak_abs: f64,
    pub output_peak_abs: f64,
    pub output_rms: f64,
    pub subnormal_sample_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailStepDecision {
    pub current_state: TailDecayState,
    pub should_flush_filter_state: bool,
    pub should_skip_dsp_processing: bool,
    pub remaining_hold_samples: u64,
    pub reason_zh: String,
}

#[derive(Debug, Clone)]
pub struct IirReverbTailMonitor {
    config: TailSilenceDetectorConfig,
    state: TailDecayState,
    silent_samples: u64,
    total_sleep_blocks: u64,
    total_forced_denormal_flushes: u64,
}

impl IirReverbTailMonitor {
    pub fn new(node_id: &str, config: TailSilenceDetectorConfig) -> DenormalGuardResult<Self> {
        config.validate()?;
        if node_id.trim().is_empty() {
            return Err(DenormalGuardError::EmptyPluginIdentifier);
        }
        Ok(Self {
            config,
            state: TailDecayState::ActiveSignal,
            silent_samples: 0,
            total_sleep_blocks: 0,
            total_forced_denormal_flushes: 0,
        })
    }
    pub fn total_forced_denormal_flushes(&self) -> u64 {
        self.total_forced_denormal_flushes
    }
    pub fn observe_block(
        &mut self,
        obs: &TailBlockObservation,
    ) -> DenormalGuardResult<TailStepDecision> {
        if !(1..=65_536).contains(&obs.block_size)
            || obs.input_peak_abs < 0.0
            || obs.output_peak_abs < 0.0
            || obs.output_rms < 0.0
        {
            return Err(param_err("尾音观测参数无效"));
        }
        if self.state == TailDecayState::Bypassed {
            return Ok(tail_dec(self.state, false, true, 0, "已旁路"));
        }
        let (sil, wake, hold) = (
            dbfs_to_linear(self.config.silence_threshold_dbfs),
            dbfs_to_linear(self.config.wake_threshold_dbfs),
            self.config.required_hold_samples(),
        );
        let sub_ratio = obs.subnormal_sample_count as f64 / obs.block_size as f64;
        let out_silent = obs.output_peak_abs <= sil && obs.output_rms <= sil;
        if obs.input_peak_abs >= wake {
            self.state = TailDecayState::ActiveSignal;
            self.silent_samples = 0;
            return Ok(tail_dec(self.state, false, false, hold, "输入唤醒"));
        }
        if self.state == TailDecayState::FlushedSleeping {
            self.total_sleep_blocks += 1;
            return Ok(tail_dec(self.state, false, true, 0, "保持休眠"));
        }
        if sub_ratio >= self.config.force_flush_subnormal_ratio && out_silent {
            self.state = TailDecayState::FlushedSleeping;
            self.silent_samples = hold;
            self.total_forced_denormal_flushes += 1;
            self.total_sleep_blocks += 1;
            return Ok(tail_dec(self.state, true, true, 0, "非规格化爆发提前清零"));
        }
        if !out_silent {
            self.state = TailDecayState::DecayingTail;
            self.silent_samples = 0;
            return Ok(tail_dec(self.state, false, false, hold, "尾音衰减中"));
        }
        self.silent_samples = self.silent_samples.saturating_add(obs.block_size as u64);
        if self.silent_samples >= hold {
            self.state = TailDecayState::FlushedSleeping;
            self.total_sleep_blocks += 1;
            Ok(tail_dec(self.state, true, true, 0, "静默期满清零休眠"))
        } else {
            self.state = TailDecayState::SilenceHoldCountdown;
            let rem = hold.saturating_sub(self.silent_samples);
            let msg = format!("静默倒计时剩余 {} 采样", rem);
            Ok(tail_dec(self.state, false, false, rem, &msg))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpikeAttributionCategory {
    NormalBaseline,
    DenormalSubnormalTrap,
    PluginControlWordTamper,
    IirTailUnderflowRunaway,
    CombinedDenormalAndTamper,
    ExternalSchedulerOrThermalJitter,
}

impl SpikeAttributionCategory {
    pub fn is_denormal_related(self) -> bool {
        !matches!(
            self,
            Self::NormalBaseline | Self::ExternalSchedulerOrThermalJitter
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuSpikeSample {
    pub block_index: u64,
    pub plugin_id: String,
    pub block_duration_us: f64,
    pub budget_us: f64,
    pub baseline_us: f64,
    pub subnormal_count: usize,
    pub block_size: usize,
    pub control_word_tampered: bool,
    pub tail_state: TailDecayState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpikeAttributionReport {
    pub category: SpikeAttributionCategory,
    pub severity_score: u8,
    pub latency_ratio: f64,
    pub denormal_density: f64,
    pub diagnosis_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpikeWindowSummary {
    pub total_samples_analyzed: u64,
    pub spike_count: u64,
    pub denormal_related_spikes: u64,
    pub category_histogram: BTreeMap<SpikeAttributionCategory, u64>,
}

#[derive(Debug, Clone)]
pub struct CpuSpikeAttributor {
    spike_ratio_threshold: f64,
    subnormal_density_threshold: f64,
    budget_warning_ratio: f64,
    total_analyzed: u64,
    spike_count: u64,
    denormal_related_spikes: u64,
    category_histogram: BTreeMap<SpikeAttributionCategory, u64>,
}

impl CpuSpikeAttributor {
    pub fn new(
        spike_ratio: f64,
        density_thresh: f64,
        budget_warn: f64,
    ) -> DenormalGuardResult<Self> {
        if !(spike_ratio > 1.0
            && density_thresh > 0.0
            && density_thresh <= 1.0
            && budget_warn > 0.0
            && budget_warn <= 2.0)
        {
            return Err(param_err("尖峰归因阈值非法"));
        }
        Ok(Self {
            spike_ratio_threshold: spike_ratio,
            subnormal_density_threshold: density_thresh,
            budget_warning_ratio: budget_warn,
            total_analyzed: 0,
            spike_count: 0,
            denormal_related_spikes: 0,
            category_histogram: BTreeMap::new(),
        })
    }
    pub fn analyze_sample(
        &mut self,
        s: &CpuSpikeSample,
    ) -> DenormalGuardResult<SpikeAttributionReport> {
        if s.block_size == 0
            || s.block_duration_us < 0.0
            || s.budget_us <= 0.0
            || s.baseline_us <= 0.0
        {
            return Err(param_err("CPU 尖峰遥测样本无效"));
        }
        let (ratio, util, density) = (
            s.block_duration_us / s.baseline_us,
            s.block_duration_us / s.budget_us,
            s.subnormal_count as f64 / s.block_size as f64,
        );
        self.total_analyzed += 1;
        let is_spike = ratio >= self.spike_ratio_threshold || util >= self.budget_warning_ratio;
        let has_den = density >= self.subnormal_density_threshold;
        let in_tail = matches!(
            s.tail_state,
            TailDecayState::DecayingTail | TailDecayState::SilenceHoldCountdown
        );
        let cat = if !is_spike {
            SpikeAttributionCategory::NormalBaseline
        } else if s.control_word_tampered && has_den {
            SpikeAttributionCategory::CombinedDenormalAndTamper
        } else if s.control_word_tampered {
            SpikeAttributionCategory::PluginControlWordTamper
        } else if has_den && in_tail {
            SpikeAttributionCategory::IirTailUnderflowRunaway
        } else if has_den {
            SpikeAttributionCategory::DenormalSubnormalTrap
        } else {
            SpikeAttributionCategory::ExternalSchedulerOrThermalJitter
        };
        let diag = match cat {
            SpikeAttributionCategory::NormalBaseline => format!("块 #{} 正常", s.block_index),
            SpikeAttributionCategory::CombinedDenormalAndTamper => {
                format!("插件 {} 篡改叠加非规格化", s.plugin_id)
            }
            SpikeAttributionCategory::PluginControlWordTamper => {
                format!("插件 {} 篡改控制字", s.plugin_id)
            }
            SpikeAttributionCategory::IirTailUnderflowRunaway => {
                format!("节点 {} 尾音下溢失控", s.plugin_id)
            }
            SpikeAttributionCategory::DenormalSubnormalTrap => {
                format!("块 #{} 非规格化陷阱", s.block_index)
            }
            SpikeAttributionCategory::ExternalSchedulerOrThermalJitter => {
                format!("块 #{} 外部调度抖动", s.block_index)
            }
        };
        *self.category_histogram.entry(cat).or_insert(0) += 1;
        if is_spike {
            self.spike_count += 1;
            if cat.is_denormal_related() {
                self.denormal_related_spikes += 1;
            }
        }
        Ok(SpikeAttributionReport {
            category: cat,
            severity_score: compute_severity(cat, ratio, util, density),
            latency_ratio: ratio,
            denormal_density: density,
            diagnosis_zh: diag,
        })
    }
    pub fn summarize_window(&self) -> SpikeWindowSummary {
        SpikeWindowSummary {
            total_samples_analyzed: self.total_analyzed,
            spike_count: self.spike_count,
            denormal_related_spikes: self.denormal_related_spikes,
            category_histogram: self.category_histogram.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DenormalGuardPolicyProfile {
    RealtimeStrict,
    PluginCompatBalanced,
    OfflineMasteringPrecision,
    DiagnosticAuditOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalGuardPolicyConfig {
    pub profile: DenormalGuardPolicyProfile,
    pub arch: CpuArchKind,
    pub software_ftz: SoftwareFtzPolicy,
    pub injection: AntiDenormalInjectionConfig,
    pub default_tail_silence: TailSilenceDetectorConfig,
}

impl DenormalGuardPolicyConfig {
    pub fn for_profile(profile: DenormalGuardPolicyProfile, arch: CpuArchKind, sr: u32) -> Self {
        let injection = match profile {
            DenormalGuardPolicyProfile::RealtimeStrict => {
                AntiDenormalInjectionConfig::default_alternating_dc()
            }
            DenormalGuardPolicyProfile::PluginCompatBalanced => {
                AntiDenormalInjectionConfig::default_tpdf_micro_noise()
            }
            _ => AntiDenormalInjectionConfig {
                mode: AntiDenormalInjectionMode::Disabled,
                amplitude_f64: 1.0e-20,
                prng_seed: 1,
                activity_gate_abs: 0.0,
            },
        };
        let mut default_tail_silence = TailSilenceDetectorConfig::standard_reverb_tail(sr);
        if profile == DenormalGuardPolicyProfile::RealtimeStrict {
            default_tail_silence.silence_threshold_dbfs = -132.0;
            default_tail_silence.wake_threshold_dbfs = -120.0;
            default_tail_silence.hold_duration_ms = 80;
            default_tail_silence.force_flush_subnormal_ratio = 0.10;
        }
        Self {
            profile,
            arch,
            software_ftz: SoftwareFtzPolicy::default_policy(),
            injection,
            default_tail_silence,
        }
    }
    pub fn validate(&self) -> DenormalGuardResult<()> {
        self.software_ftz.validate()?;
        self.injection.validate()?;
        self.default_tail_silence.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginBlockExecutionOutcome {
    pub injection_report: AntiDenormalInjectionReport,
    pub ftz_stats: SoftwareFtzStats,
    pub boundary_audit: PluginBoundaryAuditEntry,
    pub tail_decision: TailStepDecision,
    pub spike_report: SpikeAttributionReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalGuardHealthScorecard {
    pub hardware_ftz_protected: bool,
    pub total_blocks_audited: u64,
    pub total_plugin_tampers: u64,
    pub quarantined_plugin_count: usize,
    pub denormal_spike_count: u64,
    pub health_score: u8,
    pub audit_fingerprint_hex: String,
    pub recommendations_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DenormalGuardOrchestrator {
    config: DenormalGuardPolicyConfig,
    scope_stack: FpGuardScopeStack,
    plugin_auditor: PluginBoundaryAuditor,
    software_ftz: SoftwareFtzProcessor,
    injector: AntiDenormalInjector,
    tail_monitors: BTreeMap<String, IirReverbTailMonitor>,
    spike_attributor: CpuSpikeAttributor,
    total_blocks_audited: u64,
}

impl DenormalGuardOrchestrator {
    pub fn new(c: DenormalGuardPolicyConfig) -> DenormalGuardResult<Self> {
        c.validate()?;
        let init = FpControlWordSnapshot::default_ieee754_for(c.arch);
        Ok(Self {
            scope_stack: FpGuardScopeStack::new(c.arch, init, 16)?,
            plugin_auditor: PluginBoundaryAuditor::new(256),
            software_ftz: SoftwareFtzProcessor::new(c.software_ftz.clone())?,
            injector: AntiDenormalInjector::new(c.injection.clone())?,
            tail_monitors: BTreeMap::new(),
            spike_attributor: CpuSpikeAttributor::new(2.0, 0.05, 0.75)?,
            config: c,
            total_blocks_audited: 0,
        })
    }
    pub fn scope_stack(&self) -> &FpGuardScopeStack {
        &self.scope_stack
    }
    pub fn register_plugin_node(
        &mut self,
        c: PluginBoundaryContract,
        tail_cfg: Option<TailSilenceDetectorConfig>,
    ) -> DenormalGuardResult<()> {
        let id = c.plugin_id.clone();
        let chosen = match tail_cfg {
            Some(x) => x,
            None => self.config.default_tail_silence.clone(),
        };
        let mon = IirReverbTailMonitor::new(&id, chosen)?;
        self.plugin_auditor.register_plugin(c)?;
        self.tail_monitors.insert(id, mon);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn process_plugin_block_f32(
        &mut self,
        pid: &str,
        blk: u64,
        in_pk: f64,
        buf: &mut [f32],
        post: FpControlWordSnapshot,
        dur: f64,
        bud: f64,
        base: f64,
    ) -> DenormalGuardResult<PluginBlockExecutionOutcome> {
        if buf.is_empty() {
            return Err(param_err("插件缓冲区为空"));
        }
        let c = self.plugin_auditor.preflight_check(pid)?.clone();
        let pre_sub = count_subnormals_f32(buf);
        let sid = format!("plugin:{}:blk:{}", pid, blk);
        let sc = FpGuardScopeContract {
            scope_id: sid.clone(),
            require_ftz: self.config.profile
                != DenormalGuardPolicyProfile::OfflineMasteringPrecision,
            require_daz: self.config.profile
                != DenormalGuardPolicyProfile::OfflineMasteringPrecision,
        };
        let applied = self.scope_stack.enter_scope(&sc)?;
        let active = self.config.profile != DenormalGuardPolicyProfile::DiagnosticAuditOnly;
        let injection_report = if c.enable_anti_denormal_injection && active {
            self.injector.inject_block_f32(buf)?
        } else {
            AntiDenormalInjectionReport::default()
        };
        self.scope_stack.simulate_external_register_mutation(post)?;
        let ftz_stats = if c.enable_software_ftz_wrap && active {
            self.software_ftz.process_block_f32(0, buf)?
        } else {
            SoftwareFtzStats::default()
        };
        let b_res = self.plugin_auditor.audit_plugin_call(pid, applied, post);
        let _exit = self.scope_stack.exit_scope(&sid)?;
        let boundary_audit = b_res?;
        let (out_pk, out_rms) = compute_peak_and_rms_f32(buf);
        let obs = TailBlockObservation {
            block_size: buf.len(),
            input_peak_abs: in_pk,
            output_peak_abs: out_pk,
            output_rms: out_rms,
            subnormal_sample_count: pre_sub,
        };
        let tail_decision = match self.tail_monitors.get_mut(pid) {
            Some(m) => m.observe_block(&obs)?,
            None => return Err(not_reg(pid)),
        };
        let spike_report = self.spike_attributor.analyze_sample(&CpuSpikeSample {
            block_index: blk,
            plugin_id: String::from(pid),
            block_duration_us: dur,
            budget_us: bud,
            baseline_us: base,
            subnormal_count: pre_sub,
            block_size: buf.len(),
            control_word_tampered: boundary_audit.tamper_detected,
            tail_state: tail_decision.current_state,
        })?;
        self.total_blocks_audited += 1;
        Ok(PluginBlockExecutionOutcome {
            injection_report,
            ftz_stats,
            boundary_audit,
            tail_decision,
            spike_report,
        })
    }
    pub fn build_health_scorecard(&self) -> DenormalGuardHealthScorecard {
        let win = self.spike_attributor.summarize_window();
        let quar = self.plugin_auditor.quarantined_plugins().len();
        let tampers: u64 = self
            .plugin_auditor
            .stats
            .values()
            .map(|(c, _)| *c as u64)
            .sum();
        let sleep: u64 = self
            .tail_monitors
            .values()
            .map(|m| m.total_sleep_blocks)
            .sum();
        let subs = self.software_ftz.cumulative_stats.subnormal_flushed;
        let hw_ftz = matches!(self.config.arch, CpuArchKind::X86_64 | CpuArchKind::AArch64)
            && self.config.profile != DenormalGuardPolicyProfile::OfflineMasteringPrecision;
        let pen = (tampers.min(5) * 8
            + (quar as u64).min(3) * 10
            + win.denormal_related_spikes.min(5) * 7) as i32;
        let mut recs = Vec::new();
        if tampers > 0 {
            recs.push(String::from("存在插件篡改控制字记录，请审查隔离名单"));
        }
        if win.denormal_related_spikes > 0 {
            recs.push(String::from("出现非规格化相关尖峰，建议开启交变微抖动"));
        }
        if self.config.arch != CpuArchKind::X86_64 {
            recs.push(String::from("当前架构无硬件 DAZ，保持软件冲刷兜底"));
        }
        if recs.is_empty() {
            recs.push(String::from("浮点非规格化防护链路运行稳定"));
        }
        let m = [
            self.total_blocks_audited,
            subs,
            tampers,
            quar as u64,
            sleep,
            win.denormal_related_spikes,
        ];
        let mut h: u64 = 0xCBF2_9CE4_8422_2325;
        for w in [self.config.arch as u64 + 1, self.config.profile as u64 + 11]
            .into_iter()
            .chain(m)
        {
            for b in w.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
        let fp = format!("{:016x}", h);
        DenormalGuardHealthScorecard {
            hardware_ftz_protected: hw_ftz,
            total_blocks_audited: self.total_blocks_audited,
            total_plugin_tampers: tampers,
            quarantined_plugin_count: quar,
            denormal_spike_count: win.denormal_related_spikes,
            health_score: (100 - pen).clamp(0, 100) as u8,
            audit_fingerprint_hex: fp,
            recommendations_zh: recs,
        }
    }
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    10.0_f64.powf(dbfs / 20.0)
}
pub fn linear_to_dbfs(v: f64) -> f64 {
    if v <= 0.0 || !v.is_finite() {
        f64::NEG_INFINITY
    } else {
        20.0 * v.log10()
    }
}
pub fn count_subnormals_f32(samples: &[f32]) -> usize {
    samples.iter().filter(|s| s.is_subnormal()).count()
}
pub fn count_subnormals_f64(samples: &[f64]) -> usize {
    samples.iter().filter(|s| s.is_subnormal()).count()
}

fn param_err(msg: &str) -> DenormalGuardError {
    DenormalGuardError::InvalidParam {
        reason: String::from(msg),
    }
}
fn not_reg(id: &str) -> DenormalGuardError {
    DenormalGuardError::PluginNotRegistered {
        plugin_id: String::from(id),
    }
}
fn arch_err(arch: CpuArchKind, w: FpControlWordSnapshot) -> DenormalGuardError {
    DenormalGuardError::ArchControlWordMismatch {
        arch_label: String::from(arch.label_zh()),
        word_label: String::from(w.arch().label_zh()),
    }
}

fn add_delta(out: &mut Vec<ControlWordFieldDelta>, field: &str, crit: bool, desc: &str) {
    let severity = if crit {
        ControlWordDeltaSeverity::Critical
    } else {
        ControlWordDeltaSeverity::Warning
    };
    out.push(ControlWordFieldDelta {
        field_name: String::from(field),
        severity,
        description_zh: String::from(desc),
    });
}

fn tail_dec(
    state: TailDecayState,
    flush: bool,
    skip: bool,
    rem: u64,
    reason: &str,
) -> TailStepDecision {
    TailStepDecision {
        current_state: state,
        should_flush_filter_state: flush,
        should_skip_dsp_processing: skip,
        remaining_hold_samples: rem,
        reason_zh: String::from(reason),
    }
}

fn compute_peak_and_rms_f32(samples: &[f32]) -> (f64, f64) {
    let (mut pk, mut sq) = (0.0_f64, 0.0_f64);
    for s in samples {
        if s.is_finite() {
            let v = *s as f64;
            pk = pk.max(v.abs());
            sq += v * v;
        }
    }
    (pk, (sq / samples.len().max(1) as f64).sqrt())
}

fn compute_severity(cat: SpikeAttributionCategory, ratio: f64, util: f64, density: f64) -> u8 {
    let base = match cat {
        SpikeAttributionCategory::NormalBaseline => return 0,
        SpikeAttributionCategory::ExternalSchedulerOrThermalJitter => 25.0,
        SpikeAttributionCategory::DenormalSubnormalTrap => 45.0,
        SpikeAttributionCategory::IirTailUnderflowRunaway => 50.0,
        SpikeAttributionCategory::PluginControlWordTamper => 55.0,
        SpikeAttributionCategory::CombinedDenormalAndTamper => 65.0,
    };
    let u = if util >= 1.0 {
        15.0
    } else if util >= 0.8 {
        8.0
    } else {
        0.0
    };
    let b = ((ratio - 1.0).max(0.0) * 6.0).min(20.0) + u + (density * 15.0).min(15.0);
    (base + b).round().clamp(1.0, 100.0) as u8
}

#[cfg(test)]
mod tests;
