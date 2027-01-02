use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-12;
const DEFAULT_CENTER_DETENT: f64 = 0.02;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StereoPanMode {
    Balance,
    DualPan,
    CombinedStereo,
}

impl StereoPanMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Balance => "balance",
            Self::DualPan => "dual_pan",
            Self::CombinedStereo => "combined_stereo",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Balance => "传统平衡声像",
            Self::DualPan => "双声像独立边界",
            Self::CombinedStereo => "组合宽度折叠声像",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    Linear,
    ConstantPowerMinus3Db,
    BalancedMinus4p5Db,
    ConstantGainMinus6Db,
    ConstantPowerTaperedMinus3Db,
}

impl PanLaw {
    pub fn center_attenuation_db(self) -> f64 {
        match self {
            Self::Linear => -6.020_599_913_279_624,
            Self::ConstantPowerMinus3Db => -3.010_299_956_639_812,
            Self::BalancedMinus4p5Db => -4.515_449_934_959_718,
            Self::ConstantGainMinus6Db => -6.020_599_913_279_624,
            Self::ConstantPowerTaperedMinus3Db => -3.010_299_956_639_812,
        }
    }

    pub fn eval(self, pan: f64) -> (f64, f64) {
        let p = pan.clamp(-1.0, 1.0);
        let t = 0.5 * (p + 1.0);
        match self {
            Self::Linear => (1.0 - t, t),
            Self::ConstantPowerMinus3Db => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::BalancedMinus4p5Db => {
                let angle = t * FRAC_PI_2;
                let left = (angle.cos() * (1.0 - t)).sqrt();
                let right = (angle.sin() * t).sqrt();
                (left, right)
            }
            Self::ConstantGainMinus6Db => (1.0 - t, t),
            Self::ConstantPowerTaperedMinus3Db => {
                let angle = t * FRAC_PI_2;
                let taper = 1.0 - 0.5 * (1.0 - (2.0 * t - 1.0).abs());
                let raw_l = angle.cos();
                let raw_r = angle.sin();
                let scale = 1.0 - 0.08 * (1.0 - taper);
                (raw_l * scale, raw_r * scale)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DualBoundaryPolicy {
    AllowSwap,
    ClampNoCross,
    RejectCross,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CombinedFoldPolicy {
    PreserveCenter,
    ClampEdges,
    RejectOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhasePolarity {
    Normal,
    Inverted,
}

impl PhasePolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonoFoldMode {
    Off,
    MidSum,
    LeftOnly,
    RightOnly,
    SideDifference,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StereoPanSpecError {
    ChannelIdEmpty,
    ChannelAlreadyExists(String),
    ChannelNotFound(String),
    NonFiniteParameter {
        field: &'static str,
    },
    RangeExceeded {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    DualBoundaryCrossed {
        left: f64,
        right: f64,
    },
    CombinedOverflow {
        center: f64,
        width: f64,
    },
    ParameterLocked(String),
    PresetNameEmpty,
    PresetNotFound(String),
    InvalidTrimRange {
        trim_db: f64,
    },
}

impl fmt::Display for StereoPanSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelIdEmpty => write!(f, "通道标识不能为空"),
            Self::ChannelAlreadyExists(id) => write!(f, "通道标识已存在：{}", id),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道：{}", id),
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {} 必须为有限数值，不能为 NaN 或无穷大", field)
            }
            Self::RangeExceeded {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "参数 {} 数值 {} 超出允许范围 [{}, {}]",
                field, value, min, max
            ),
            Self::DualBoundaryCrossed { left, right } => write!(
                f,
                "双声像左右边界交叉且策略拒绝交叉：左={}, 右={}",
                left, right
            ),
            Self::CombinedOverflow { center, width } => write!(
                f,
                "组合声像溢出且策略拒绝溢出：中心={}, 宽度={}",
                center, width
            ),
            Self::ParameterLocked(id) => write!(f, "通道 {} 声像参数已锁定，拒绝修改", id),
            Self::PresetNameEmpty => write!(f, "预设名称不能为空"),
            Self::PresetNotFound(name) => write!(f, "未找到声像预设：{}", name),
            Self::InvalidTrimRange { trim_db } => write!(
                f,
                "输出微调增益 {} dB 超出允许范围 [{}, {}]",
                trim_db, MIN_TRIM_DB, MAX_TRIM_DB
            ),
        }
    }
}

impl std::error::Error for StereoPanSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPanMatrix {
    pub ll: f64,
    pub rl: f64,
    pub lr: f64,
    pub rr: f64,
    pub swapped: bool,
    pub folded: bool,
    pub clamped: bool,
    pub effective_left: f64,
    pub effective_right: f64,
}

impl StereoPanMatrix {
    pub fn process_sample(&self, left_in: f64, right_in: f64) -> (f64, f64) {
        let out_l = self.ll * left_in + self.rl * right_in;
        let out_r = self.lr * left_in + self.rr * right_in;
        (out_l, out_r)
    }

    pub fn mono_energy_estimate(&self) -> f64 {
        let sum_l = self.ll + self.rl;
        let sum_r = self.lr + self.rr;
        0.5 * (sum_l * sum_l + sum_r * sum_r)
    }

    pub fn peak_channel_gain(&self) -> f64 {
        let l = self.ll.abs() + self.rl.abs();
        let r = self.lr.abs() + self.rr.abs();
        l.max(r)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoPanParams {
    pub mode: StereoPanMode,
    pub law: PanLaw,
    pub balance: f64,
    pub dual_left: f64,
    pub dual_right: f64,
    pub dual_policy: DualBoundaryPolicy,
    pub combined_center: f64,
    pub combined_width: f64,
    pub combined_policy: CombinedFoldPolicy,
    pub polarity_left: PhasePolarity,
    pub polarity_right: PhasePolarity,
    pub mono_fold: MonoFoldMode,
    pub center_detent: f64,
    pub output_trim_db: f64,
    pub locked: bool,
}

impl Default for StereoPanParams {
    fn default() -> Self {
        Self {
            mode: StereoPanMode::Balance,
            law: PanLaw::ConstantPowerMinus3Db,
            balance: 0.0,
            dual_left: -1.0,
            dual_right: 1.0,
            dual_policy: DualBoundaryPolicy::AllowSwap,
            combined_center: 0.0,
            combined_width: 1.0,
            combined_policy: CombinedFoldPolicy::PreserveCenter,
            polarity_left: PhasePolarity::Normal,
            polarity_right: PhasePolarity::Normal,
            mono_fold: MonoFoldMode::Off,
            center_detent: DEFAULT_CENTER_DETENT,
            output_trim_db: 0.0,
            locked: false,
        }
    }
}

impl StereoPanParams {
    pub fn validate(&self) -> Result<(), StereoPanSpecError> {
        ensure_unit("balance", self.balance)?;
        ensure_unit("dual_left", self.dual_left)?;
        ensure_unit("dual_right", self.dual_right)?;
        ensure_unit("combined_center", self.combined_center)?;
        ensure_range("combined_width", self.combined_width, -1.0, 2.0)?;
        ensure_range("center_detent", self.center_detent, 0.0, 0.25)?;
        if !self.output_trim_db.is_finite() {
            return Err(StereoPanSpecError::NonFiniteParameter {
                field: "output_trim_db",
            });
        }
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.output_trim_db) {
            return Err(StereoPanSpecError::InvalidTrimRange {
                trim_db: self.output_trim_db,
            });
        }
        Ok(())
    }

    pub fn resolve_dual_bounds(&self) -> Result<(f64, f64, bool), StereoPanSpecError> {
        ensure_unit("dual_left", self.dual_left)?;
        ensure_unit("dual_right", self.dual_right)?;
        if self.dual_left <= self.dual_right + EPS {
            return Ok((self.dual_left, self.dual_right, false));
        }
        match self.dual_policy {
            DualBoundaryPolicy::AllowSwap => Ok((self.dual_left, self.dual_right, false)),
            DualBoundaryPolicy::ClampNoCross => {
                let mid = 0.5 * (self.dual_left + self.dual_right);
                let clamped = mid.clamp(-1.0, 1.0);
                Ok((clamped, clamped, true))
            }
            DualBoundaryPolicy::RejectCross => Err(StereoPanSpecError::DualBoundaryCrossed {
                left: self.dual_left,
                right: self.dual_right,
            }),
        }
    }

    pub fn resolve_combined_bounds(&self) -> Result<(f64, f64, bool), StereoPanSpecError> {
        ensure_unit("combined_center", self.combined_center)?;
        ensure_range("combined_width", self.combined_width, -1.0, 2.0)?;
        let half = 0.5 * self.combined_width;
        let raw_left = self.combined_center - half;
        let raw_right = self.combined_center + half;
        let out_of_range = raw_left < -1.0 - EPS
            || raw_left > 1.0 + EPS
            || raw_right < -1.0 - EPS
            || raw_right > 1.0 + EPS;
        if !out_of_range {
            return Ok((raw_left.clamp(-1.0, 1.0), raw_right.clamp(-1.0, 1.0), false));
        }
        match self.combined_policy {
            CombinedFoldPolicy::PreserveCenter => {
                let room = (1.0 - self.combined_center.abs()).max(0.0);
                let sign = if self.combined_width < 0.0 { -1.0 } else { 1.0 };
                let folded_half = half.abs().min(room);
                let left = (self.combined_center - sign * folded_half).clamp(-1.0, 1.0);
                let right = (self.combined_center + sign * folded_half).clamp(-1.0, 1.0);
                Ok((left, right, true))
            }
            CombinedFoldPolicy::ClampEdges => {
                Ok((raw_left.clamp(-1.0, 1.0), raw_right.clamp(-1.0, 1.0), true))
            }
            CombinedFoldPolicy::RejectOverflow => Err(StereoPanSpecError::CombinedOverflow {
                center: self.combined_center,
                width: self.combined_width,
            }),
        }
    }

    pub fn resolve(&self) -> Result<StereoPanMatrix, StereoPanSpecError> {
        self.validate()?;
        let trim_linear = db_to_linear(self.output_trim_db);
        let pol_l = self.polarity_left.sign() * trim_linear;
        let pol_r = self.polarity_right.sign() * trim_linear;

        let (mut ll, mut rl, mut lr, mut rr, swapped, folded, clamped, eff_l, eff_r) =
            match self.mode {
                StereoPanMode::Balance => {
                    let b = apply_detent(self.balance, self.center_detent);
                    let (gl, gr) = if b < 0.0 {
                        (1.0, (1.0 + b).clamp(0.0, 1.0))
                    } else if b > 0.0 {
                        ((1.0 - b).clamp(0.0, 1.0), 1.0)
                    } else {
                        (1.0, 1.0)
                    };
                    (gl, 0.0, 0.0, gr, false, false, false, -1.0, 1.0)
                }
                StereoPanMode::DualPan => {
                    let (dl, dr, was_clamped) = self.resolve_dual_bounds()?;
                    let l_pos = apply_detent(dl, self.center_detent);
                    let r_pos = apply_detent(dr, self.center_detent);
                    let (ll_g, lr_g) = self.law.eval(l_pos);
                    let (rl_g, rr_g) = self.law.eval(r_pos);
                    let is_swapped = l_pos > r_pos + EPS;
                    (
                        ll_g,
                        rl_g,
                        lr_g,
                        rr_g,
                        is_swapped,
                        false,
                        was_clamped,
                        l_pos,
                        r_pos,
                    )
                }
                StereoPanMode::CombinedStereo => {
                    let (cl, cr, was_folded) = self.resolve_combined_bounds()?;
                    let l_pos = apply_detent(cl, self.center_detent);
                    let r_pos = apply_detent(cr, self.center_detent);
                    let (ll_g, lr_g) = self.law.eval(l_pos);
                    let (rl_g, rr_g) = self.law.eval(r_pos);
                    let is_swapped = l_pos > r_pos + EPS;
                    (
                        ll_g, rl_g, lr_g, rr_g, is_swapped, was_folded, was_folded, l_pos, r_pos,
                    )
                }
            };

        ll *= pol_l;
        lr *= pol_l;
        rl *= pol_r;
        rr *= pol_r;

        match self.mono_fold {
            MonoFoldMode::Off => {}
            MonoFoldMode::MidSum => {
                let m_l = 0.5 * (ll + lr);
                let m_r = 0.5 * (rl + rr);
                ll = m_l;
                lr = m_l;
                rl = m_r;
                rr = m_r;
            }
            MonoFoldMode::LeftOnly => {
                lr = ll;
                rr = rl;
            }
            MonoFoldMode::RightOnly => {
                ll = lr;
                rl = rr;
            }
            MonoFoldMode::SideDifference => {
                let s_l = 0.5 * (ll - lr);
                let s_r = 0.5 * (rl - rr);
                ll = s_l;
                lr = -s_l;
                rl = s_r;
                rr = -s_r;
            }
        }

        Ok(StereoPanMatrix {
            ll,
            rl,
            lr,
            rr,
            swapped,
            folded,
            clamped,
            effective_left: eff_l,
            effective_right: eff_r,
        })
    }

    pub fn convert_mode(&mut self, target: StereoPanMode) -> Result<(), StereoPanSpecError> {
        self.validate()?;
        if self.mode == target {
            return Ok(());
        }
        let (src_l, src_r) = match self.mode {
            StereoPanMode::Balance => {
                let b = self.balance;
                if b < 0.0 {
                    (-1.0, (1.0 + 2.0 * b).clamp(-1.0, 1.0))
                } else {
                    ((2.0 * b - 1.0).clamp(-1.0, 1.0), 1.0)
                }
            }
            StereoPanMode::DualPan => {
                let (l, r, _) = self.resolve_dual_bounds()?;
                (l, r)
            }
            StereoPanMode::CombinedStereo => {
                let (l, r, _) = self.resolve_combined_bounds()?;
                (l, r)
            }
        };

        match target {
            StereoPanMode::Balance => {
                let center = 0.5 * (src_l + src_r);
                self.balance = center.clamp(-1.0, 1.0);
            }
            StereoPanMode::DualPan => {
                self.dual_left = src_l.clamp(-1.0, 1.0);
                self.dual_right = src_r.clamp(-1.0, 1.0);
            }
            StereoPanMode::CombinedStereo => {
                let center = (0.5 * (src_l + src_r)).clamp(-1.0, 1.0);
                let width = (src_r - src_l).clamp(-1.0, 2.0);
                self.combined_center = center;
                self.combined_width = width;
            }
        }
        self.mode = target;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleAuditReport {
    pub channel_count: usize,
    pub locked_count: usize,
    pub swapped_count: usize,
    pub folded_count: usize,
    pub mono_folded_count: usize,
    pub mode_histogram: BTreeMap<String, usize>,
    pub fingerprint_fnv64: u64,
}

#[derive(Debug, Clone, Default)]
pub struct StereoPanConsoleRegistry {
    channels: BTreeMap<String, StereoPanParams>,
    presets: BTreeMap<String, StereoPanParams>,
    pinned_channels: BTreeSet<String>,
}

impl StereoPanConsoleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_channel(
        &mut self,
        channel_id: &str,
        params: StereoPanParams,
    ) -> Result<(), StereoPanSpecError> {
        let trimmed = channel_id.trim();
        if trimmed.is_empty() {
            return Err(StereoPanSpecError::ChannelIdEmpty);
        }
        if self.channels.contains_key(trimmed) {
            return Err(StereoPanSpecError::ChannelAlreadyExists(
                trimmed.to_string(),
            ));
        }
        params.validate()?;
        self.channels.insert(trimmed.to_string(), params);
        Ok(())
    }

    pub fn get_channel(&self, channel_id: &str) -> Option<&StereoPanParams> {
        self.channels.get(channel_id.trim())
    }

    pub fn set_channel_params(
        &mut self,
        channel_id: &str,
        params: StereoPanParams,
    ) -> Result<(), StereoPanSpecError> {
        let trimmed = channel_id.trim();
        let entry = self
            .channels
            .get_mut(trimmed)
            .ok_or_else(|| StereoPanSpecError::ChannelNotFound(trimmed.to_string()))?;
        if entry.locked {
            return Err(StereoPanSpecError::ParameterLocked(trimmed.to_string()));
        }
        params.validate()?;
        *entry = params;
        Ok(())
    }

    pub fn set_channel_locked(
        &mut self,
        channel_id: &str,
        locked: bool,
    ) -> Result<(), StereoPanSpecError> {
        let trimmed = channel_id.trim();
        let entry = self
            .channels
            .get_mut(trimmed)
            .ok_or_else(|| StereoPanSpecError::ChannelNotFound(trimmed.to_string()))?;
        entry.locked = locked;
        if locked {
            self.pinned_channels.insert(trimmed.to_string());
        } else {
            self.pinned_channels.remove(trimmed);
        }
        Ok(())
    }

    pub fn convert_channel_mode(
        &mut self,
        channel_id: &str,
        target: StereoPanMode,
    ) -> Result<(), StereoPanSpecError> {
        let trimmed = channel_id.trim();
        let entry = self
            .channels
            .get_mut(trimmed)
            .ok_or_else(|| StereoPanSpecError::ChannelNotFound(trimmed.to_string()))?;
        if entry.locked {
            return Err(StereoPanSpecError::ParameterLocked(trimmed.to_string()));
        }
        entry.convert_mode(target)
    }

    pub fn resolve_channel(&self, channel_id: &str) -> Result<StereoPanMatrix, StereoPanSpecError> {
        let trimmed = channel_id.trim();
        let entry = self
            .channels
            .get(trimmed)
            .ok_or_else(|| StereoPanSpecError::ChannelNotFound(trimmed.to_string()))?;
        entry.resolve()
    }

    pub fn save_preset(
        &mut self,
        name: &str,
        params: StereoPanParams,
    ) -> Result<(), StereoPanSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StereoPanSpecError::PresetNameEmpty);
        }
        params.validate()?;
        self.presets.insert(trimmed.to_string(), params);
        Ok(())
    }

    pub fn apply_preset(
        &mut self,
        channel_id: &str,
        preset_name: &str,
    ) -> Result<(), StereoPanSpecError> {
        let preset_trimmed = preset_name.trim();
        let preset = self
            .presets
            .get(preset_trimmed)
            .cloned()
            .ok_or_else(|| StereoPanSpecError::PresetNotFound(preset_trimmed.to_string()))?;
        self.set_channel_params(channel_id, preset)
    }

    pub fn set_batch_mono_fold(&mut self, mode: MonoFoldMode) -> usize {
        let mut updated = 0usize;
        for params in self.channels.values_mut() {
            if !params.locked {
                params.mono_fold = mode;
                updated += 1;
            }
        }
        updated
    }

    pub fn locked_channel_ids(&self) -> Vec<String> {
        self.pinned_channels.iter().cloned().collect()
    }

    pub fn audit(&self) -> Result<ConsoleAuditReport, StereoPanSpecError> {
        let mut locked_count = 0usize;
        let mut swapped_count = 0usize;
        let mut folded_count = 0usize;
        let mut mono_folded_count = 0usize;
        let mut mode_histogram: BTreeMap<String, usize> = BTreeMap::new();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

        for (id, params) in &self.channels {
            let matrix = params.resolve()?;
            if params.locked {
                locked_count += 1;
            }
            if matrix.swapped {
                swapped_count += 1;
            }
            if matrix.folded {
                folded_count += 1;
            }
            if params.mono_fold != MonoFoldMode::Off {
                mono_folded_count += 1;
            }
            *mode_histogram
                .entry(params.mode.as_str().to_string())
                .or_insert(0) += 1;

            hash = fnv1a_bytes(hash, id.as_bytes());
            hash = fnv1a_bytes(hash, params.mode.as_str().as_bytes());
            hash = fnv1a_bytes(hash, &matrix.ll.to_bits().to_le_bytes());
            hash = fnv1a_bytes(hash, &matrix.rl.to_bits().to_le_bytes());
            hash = fnv1a_bytes(hash, &matrix.lr.to_bits().to_le_bytes());
            hash = fnv1a_bytes(hash, &matrix.rr.to_bits().to_le_bytes());
        }

        Ok(ConsoleAuditReport {
            channel_count: self.channels.len(),
            locked_count,
            swapped_count,
            folded_count,
            mono_folded_count,
            mode_histogram,
            fingerprint_fnv64: hash,
        })
    }
}

fn ensure_unit(field: &'static str, value: f64) -> Result<(), StereoPanSpecError> {
    ensure_range(field, value, -1.0, 1.0)
}

fn ensure_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), StereoPanSpecError> {
    if !value.is_finite() {
        return Err(StereoPanSpecError::NonFiniteParameter { field });
    }
    if value < min || value > max {
        return Err(StereoPanSpecError::RangeExceeded {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn apply_detent(value: f64, detent: f64) -> f64 {
    if value.abs() <= detent { 0.0 } else { value }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
