use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SQRT_2_INV: f64 = core::f64::consts::FRAC_1_SQRT_2;
const PI: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhaseScopeError {
    InvalidGridSize(u16),
    InvalidSampleRate(u32),
    InvalidHalfLifeMs(String),
    InvalidRotationDeg(String),
    InvalidPeakCeiling(String),
    InvalidMinActiveEnergy(String),
    InvalidMonoThreshold(String),
    InvalidCollapseWidth(String),
    InvalidAlertHoldMs(String),
    InvalidPruneEpsilon(String),
    InvalidSampleValue,
    EmptyFrameBatch,
    InvalidFrameDuration,
    InvalidSectorCount(usize),
    DuplicateTrackId(u64),
    TrackNotFound(u64),
}

impl fmt::Display for PhaseScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridSize(size) => {
                write!(f, "极坐标网格尺寸 {size} 非法，须为 17 至 257 之间的奇数")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} 非法，须在 8000 至 384000 赫兹范围内")
            }
            Self::InvalidHalfLifeMs(val) => {
                write!(f, "余辉衰减半衰期 {val} 毫秒非法，须在 1.0 至 5000.0 之间")
            }
            Self::InvalidRotationDeg(val) => {
                write!(f, "利萨茹旋转角 {val} 度非法，须在 -90.0 至 90.0 之间")
            }
            Self::InvalidPeakCeiling(val) => {
                write!(f, "峰值上限 {val} 非法，须为有限正数且不超过 16.0")
            }
            Self::InvalidMinActiveEnergy(val) => {
                write!(
                    f,
                    "最小有效能量阈值 {val} 非法，须为 0.0 至 1.0 之间的有限数"
                )
            }
            Self::InvalidMonoThreshold(val) => {
                write!(
                    f,
                    "单声道告警相关性阈值 {val} 非法，须在 -1.0 至 1.0 之间且告警阈值低于恢复阈值"
                )
            }
            Self::InvalidCollapseWidth(val) => {
                write!(f, "单声道坍缩宽度阈值 {val} 非法，须在 0.0 至 1.0 之间")
            }
            Self::InvalidAlertHoldMs(val) => {
                write!(f, "告警保持时长 {val} 毫秒非法，须在 0.0 至 10000.0 之间")
            }
            Self::InvalidPruneEpsilon(val) => {
                write!(f, "网格剪枝阈值 {val} 非法，须在 1e-6 至 0.5 之间")
            }
            Self::InvalidSampleValue => write!(f, "立体声采样包含非有限浮点数"),
            Self::EmptyFrameBatch => write!(f, "采样帧批次不能为空"),
            Self::InvalidFrameDuration => write!(f, "帧间隔毫秒数须为有限正数"),
            Self::InvalidSectorCount(count) => {
                write!(f, "极坐标扇区数量 {count} 非法，须在 4 至 64 之间")
            }
            Self::DuplicateTrackId(id) => write!(f, "混音轨标识 {id} 已存在"),
            Self::TrackNotFound(id) => write!(f, "未找到混音轨标识 {id}"),
        }
    }
}

impl std::error::Error for PhaseScopeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeDisplayMode {
    Lissajous45,
    PolarVector,
    CartesianLr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseScopeConfig {
    pub grid_size: u16,
    pub sample_rate_hz: u32,
    pub decay_half_life_ms: f64,
    pub display_mode: ScopeDisplayMode,
    pub rotation_deg: f64,
    pub peak_ceiling: f64,
    pub min_active_energy: f64,
    pub mono_alert_corr_threshold: f64,
    pub mono_recover_corr_threshold: f64,
    pub mono_collapse_width_threshold: f64,
    pub alert_hold_ms: f64,
    pub prune_epsilon: f64,
}

impl Default for PhaseScopeConfig {
    fn default() -> Self {
        Self {
            grid_size: 65,
            sample_rate_hz: 48_000,
            decay_half_life_ms: 120.0,
            display_mode: ScopeDisplayMode::Lissajous45,
            rotation_deg: 0.0,
            peak_ceiling: 1.0,
            min_active_energy: 1e-5,
            mono_alert_corr_threshold: -0.2,
            mono_recover_corr_threshold: 0.0,
            mono_collapse_width_threshold: 0.05,
            alert_hold_ms: 250.0,
            prune_epsilon: 1e-3,
        }
    }
}

impl PhaseScopeConfig {
    pub fn validate(&self) -> Result<(), PhaseScopeError> {
        if !(17..=257).contains(&self.grid_size) || self.grid_size.is_multiple_of(2) {
            return Err(PhaseScopeError::InvalidGridSize(self.grid_size));
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PhaseScopeError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.decay_half_life_ms.is_finite()
            || !(1.0..=5_000.0).contains(&self.decay_half_life_ms)
        {
            return Err(PhaseScopeError::InvalidHalfLifeMs(format!(
                "{}",
                self.decay_half_life_ms
            )));
        }
        if !self.rotation_deg.is_finite() || !(-90.0..=90.0).contains(&self.rotation_deg) {
            return Err(PhaseScopeError::InvalidRotationDeg(format!(
                "{}",
                self.rotation_deg
            )));
        }
        if !self.peak_ceiling.is_finite()
            || !(0.0..=16.0).contains(&self.peak_ceiling)
            || self.peak_ceiling == 0.0
        {
            return Err(PhaseScopeError::InvalidPeakCeiling(format!(
                "{}",
                self.peak_ceiling
            )));
        }
        if !self.min_active_energy.is_finite() || !(0.0..=1.0).contains(&self.min_active_energy) {
            return Err(PhaseScopeError::InvalidMinActiveEnergy(format!(
                "{}",
                self.min_active_energy
            )));
        }
        if !self.mono_alert_corr_threshold.is_finite()
            || !self.mono_recover_corr_threshold.is_finite()
            || !(-1.0..=1.0).contains(&self.mono_alert_corr_threshold)
            || !(-1.0..=1.0).contains(&self.mono_recover_corr_threshold)
            || self.mono_alert_corr_threshold >= self.mono_recover_corr_threshold
        {
            return Err(PhaseScopeError::InvalidMonoThreshold(format!(
                "{} / {}",
                self.mono_alert_corr_threshold, self.mono_recover_corr_threshold
            )));
        }
        if !self.mono_collapse_width_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.mono_collapse_width_threshold)
        {
            return Err(PhaseScopeError::InvalidCollapseWidth(format!(
                "{}",
                self.mono_collapse_width_threshold
            )));
        }
        if !self.alert_hold_ms.is_finite() || !(0.0..=10_000.0).contains(&self.alert_hold_ms) {
            return Err(PhaseScopeError::InvalidAlertHoldMs(format!(
                "{}",
                self.alert_hold_ms
            )));
        }
        if !self.prune_epsilon.is_finite() || !(1e-6..=0.5).contains(&self.prune_epsilon) {
            return Err(PhaseScopeError::InvalidPruneEpsilon(format!(
                "{}",
                self.prune_epsilon
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

impl StereoSample {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn validate(&self) -> Result<(), PhaseScopeError> {
        if !self.left.is_finite() || !self.right.is_finite() {
            return Err(PhaseScopeError::InvalidSampleValue);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarPoint {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub angle_rad: f64,
}

impl PolarPoint {
    pub fn from_sample(sample: StereoSample, config: &PhaseScopeConfig) -> Self {
        let norm_l = (sample.left / config.peak_ceiling).clamp(-1.0, 1.0);
        let norm_r = (sample.right / config.peak_ceiling).clamp(-1.0, 1.0);

        let (base_x, base_y) = match config.display_mode {
            ScopeDisplayMode::Lissajous45 | ScopeDisplayMode::PolarVector => (
                (norm_l - norm_r) * SQRT_2_INV,
                (norm_l + norm_r) * SQRT_2_INV,
            ),
            ScopeDisplayMode::CartesianLr => (norm_l, norm_r),
        };

        let rot_rad = config.rotation_deg * (PI / 180.0);
        let (sin_r, cos_r) = rot_rad.sin_cos();
        let x = (base_x * cos_r - base_y * sin_r).clamp(-1.0, 1.0);
        let y = (base_x * sin_r + base_y * cos_r).clamp(-1.0, 1.0);
        let radius = x.hypot(y).clamp(0.0, 1.0);
        let angle_rad = y.atan2(x);

        Self {
            x,
            y,
            radius,
            angle_rad,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GridCell {
    pub row: u16,
    pub col: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoAlertLevel {
    Normal,
    MonoCollapse,
    PhaseWarning,
    PhaseInverted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrelationMetrics {
    pub correlation: f64,
    pub stereo_width: f64,
    pub mid_rms: f64,
    pub side_rms: f64,
    pub balance: f64,
    pub peak_radius: f64,
    pub energy_total: f64,
    pub is_active: bool,
}

impl Default for CorrelationMetrics {
    fn default() -> Self {
        Self {
            correlation: 0.0,
            stereo_width: 0.0,
            mid_rms: 0.0,
            side_rms: 0.0,
            balance: 0.0,
            peak_radius: 0.0,
            energy_total: 0.0,
            is_active: false,
        }
    }
}

impl CorrelationMetrics {
    pub fn compute(
        samples: &[StereoSample],
        config: &PhaseScopeConfig,
    ) -> Result<Self, PhaseScopeError> {
        if samples.is_empty() {
            return Err(PhaseScopeError::EmptyFrameBatch);
        }

        let mut sum_ll = 0.0;
        let mut sum_rr = 0.0;
        let mut sum_lr = 0.0;
        let mut sum_mm = 0.0;
        let mut sum_ss = 0.0;
        let mut peak_radius = 0.0_f64;

        for sample in samples {
            sample.validate()?;
            let l = sample.left;
            let r = sample.right;
            sum_ll += l * l;
            sum_rr += r * r;
            sum_lr += l * r;
            let mid = (l + r) * SQRT_2_INV;
            let side = (l - r) * SQRT_2_INV;
            sum_mm += mid * mid;
            sum_ss += side * side;
            let rad = (l / config.peak_ceiling).hypot(r / config.peak_ceiling);
            if rad > peak_radius {
                peak_radius = rad;
            }
        }

        let count = samples.len() as f64;
        let energy_total = sum_ll + sum_rr;
        let is_active = energy_total / count >= config.min_active_energy;

        let correlation = if !is_active {
            0.0
        } else {
            let denom = (sum_ll * sum_rr).sqrt();
            if denom <= 1e-12 {
                0.0
            } else {
                (sum_lr / denom).clamp(-1.0, 1.0)
            }
        };

        let mid_rms = (sum_mm / count).sqrt();
        let side_rms = (sum_ss / count).sqrt();
        let stereo_width = if mid_rms + side_rms <= 1e-12 {
            0.0
        } else {
            (side_rms / (mid_rms + side_rms)).clamp(0.0, 1.0)
        };

        let l_rms = (sum_ll / count).sqrt();
        let r_rms = (sum_rr / count).sqrt();
        let balance = if l_rms + r_rms <= 1e-12 {
            0.0
        } else {
            ((r_rms - l_rms) / (r_rms + l_rms)).clamp(-1.0, 1.0)
        };

        Ok(Self {
            correlation,
            stereo_width,
            mid_rms,
            side_rms,
            balance,
            peak_radius: peak_radius.clamp(0.0, 1.0),
            energy_total,
            is_active,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonoAlertState {
    pub level: MonoAlertLevel,
    pub hold_remaining_ms: f64,
    pub inverted_duration_ms: f64,
    pub collapse_duration_ms: f64,
    pub transition_count: u64,
}

impl Default for MonoAlertState {
    fn default() -> Self {
        Self {
            level: MonoAlertLevel::Normal,
            hold_remaining_ms: 0.0,
            inverted_duration_ms: 0.0,
            collapse_duration_ms: 0.0,
            transition_count: 0,
        }
    }
}

impl MonoAlertState {
    pub fn update(&mut self, metrics: &CorrelationMetrics, dt_ms: f64, config: &PhaseScopeConfig) {
        let prev = self.level;

        if !metrics.is_active {
            if self.hold_remaining_ms > 0.0 {
                self.hold_remaining_ms = (self.hold_remaining_ms - dt_ms).max(0.0);
            }
            if self.hold_remaining_ms == 0.0 {
                self.level = MonoAlertLevel::Normal;
            }
            return;
        }

        let target = if metrics.correlation <= -0.5 {
            self.inverted_duration_ms += dt_ms;
            self.collapse_duration_ms = 0.0;
            MonoAlertLevel::PhaseInverted
        } else if metrics.correlation < config.mono_alert_corr_threshold {
            self.inverted_duration_ms += dt_ms;
            self.collapse_duration_ms = 0.0;
            MonoAlertLevel::PhaseWarning
        } else if metrics.correlation < config.mono_recover_corr_threshold
            && matches!(
                self.level,
                MonoAlertLevel::PhaseWarning | MonoAlertLevel::PhaseInverted
            )
        {
            self.inverted_duration_ms += dt_ms;
            MonoAlertLevel::PhaseWarning
        } else if metrics.stereo_width <= config.mono_collapse_width_threshold
            && metrics.correlation >= config.mono_recover_corr_threshold
        {
            self.collapse_duration_ms += dt_ms;
            self.inverted_duration_ms = 0.0;
            MonoAlertLevel::MonoCollapse
        } else {
            self.inverted_duration_ms = 0.0;
            self.collapse_duration_ms = 0.0;
            MonoAlertLevel::Normal
        };

        if target != MonoAlertLevel::Normal {
            self.level = target;
            self.hold_remaining_ms = config.alert_hold_ms;
        } else if self.hold_remaining_ms > 0.0 {
            self.hold_remaining_ms = (self.hold_remaining_ms - dt_ms).max(0.0);
            if self.hold_remaining_ms == 0.0 {
                self.level = MonoAlertLevel::Normal;
            }
        } else {
            self.level = MonoAlertLevel::Normal;
        }

        if self.level != prev {
            self.transition_count = self.transition_count.saturating_add(1);
        }
    }

    pub fn decay_only(&mut self, dt_ms: f64) {
        let prev = self.level;
        if self.hold_remaining_ms > 0.0 {
            self.hold_remaining_ms = (self.hold_remaining_ms - dt_ms).max(0.0);
        }
        if self.hold_remaining_ms == 0.0 {
            self.level = MonoAlertLevel::Normal;
            self.inverted_duration_ms = 0.0;
            self.collapse_duration_ms = 0.0;
        }
        if self.level != prev {
            self.transition_count = self.transition_count.saturating_add(1);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolarDecayGrid {
    grid_size: u16,
    cells: BTreeMap<GridCell, f64>,
}

impl PolarDecayGrid {
    pub fn new(grid_size: u16) -> Result<Self, PhaseScopeError> {
        if !(17..=257).contains(&grid_size) || grid_size.is_multiple_of(2) {
            return Err(PhaseScopeError::InvalidGridSize(grid_size));
        }
        Ok(Self {
            grid_size,
            cells: BTreeMap::new(),
        })
    }

    pub fn grid_size(&self) -> u16 {
        self.grid_size
    }

    pub fn active_cells(&self) -> &BTreeMap<GridCell, f64> {
        &self.cells
    }

    pub fn active_count(&self) -> usize {
        self.cells.len()
    }

    pub fn clear(&mut self) {
        self.cells.clear();
    }

    pub fn cell_for_point(&self, point: PolarPoint) -> GridCell {
        let max_idx = f64::from(self.grid_size - 1);
        let col_f = ((point.x.clamp(-1.0, 1.0) + 1.0) * 0.5 * max_idx).round();
        let row_f = ((1.0 - point.y.clamp(-1.0, 1.0)) * 0.5 * max_idx).round();
        let col = col_f.clamp(0.0, max_idx) as u16;
        let row = row_f.clamp(0.0, max_idx) as u16;
        GridCell { row, col }
    }

    pub fn deposit_point(&mut self, point: PolarPoint, energy: f64) -> GridCell {
        let cell = self.cell_for_point(point);
        if energy.is_finite() && energy > 0.0 {
            let entry = self.cells.entry(cell).or_insert(0.0);
            *entry = (*entry + energy).clamp(0.0, 1.0);
        }
        cell
    }

    pub fn apply_decay(
        &mut self,
        dt_ms: f64,
        half_life_ms: f64,
        prune_epsilon: f64,
    ) -> Result<usize, PhaseScopeError> {
        if !dt_ms.is_finite() || dt_ms <= 0.0 {
            return Err(PhaseScopeError::InvalidFrameDuration);
        }
        if !half_life_ms.is_finite() || !(1.0..=5_000.0).contains(&half_life_ms) {
            return Err(PhaseScopeError::InvalidHalfLifeMs(format!(
                "{half_life_ms}"
            )));
        }
        if !prune_epsilon.is_finite() || !(1e-6..=0.5).contains(&prune_epsilon) {
            return Err(PhaseScopeError::InvalidPruneEpsilon(format!(
                "{prune_epsilon}"
            )));
        }

        let factor = 0.5_f64.powf(dt_ms / half_life_ms);
        let mut to_remove = Vec::new();
        for (cell, intensity) in &mut self.cells {
            *intensity *= factor;
            if *intensity < prune_epsilon {
                to_remove.push(*cell);
            }
        }
        let pruned = to_remove.len();
        for cell in to_remove {
            self.cells.remove(&cell);
        }
        Ok(pruned)
    }

    pub fn peak_cell(&self) -> Option<(GridCell, f64)> {
        self.cells
            .iter()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(cell, val)| (*cell, *val))
    }

    pub fn quadrant_energies(&self) -> [f64; 4] {
        let center = self.grid_size / 2;
        let mut sums = [0.0_f64; 4];
        for (cell, val) in &self.cells {
            let right = cell.col >= center;
            let top = cell.row <= center;
            let idx = match (top, right) {
                (true, true) => 0,
                (true, false) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            sums[idx] += *val;
        }
        sums
    }

    pub fn polar_sector_histogram(&self, sector_count: usize) -> Result<Vec<f64>, PhaseScopeError> {
        if !(4..=64).contains(&sector_count) {
            return Err(PhaseScopeError::InvalidSectorCount(sector_count));
        }
        let mut hist = vec![0.0_f64; sector_count];
        let center = f64::from(self.grid_size - 1) * 0.5;
        let two_pi = 2.0 * PI;
        for (cell, val) in &self.cells {
            let dx = f64::from(cell.col) - center;
            let dy = center - f64::from(cell.row);
            if dx.abs() <= 1e-9 && dy.abs() <= 1e-9 {
                continue;
            }
            let mut angle = dy.atan2(dx);
            if angle < 0.0 {
                angle += two_pi;
            }
            let raw_idx = (angle / two_pi * sector_count as f64).floor() as usize;
            let idx = raw_idx.min(sector_count - 1);
            hist[idx] += *val;
        }
        Ok(hist)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeFrameSnapshot {
    pub metrics: CorrelationMetrics,
    pub alert_level: MonoAlertLevel,
    pub active_cell_count: usize,
    pub pruned_cell_count: usize,
    pub peak_intensity: f64,
    pub quadrant_energies: [f64; 4],
    pub processed_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LissajousPhaseScope {
    config: PhaseScopeConfig,
    grid: PolarDecayGrid,
    alert: MonoAlertState,
    last_metrics: CorrelationMetrics,
    processed_frames: u64,
}

impl LissajousPhaseScope {
    pub fn new(config: PhaseScopeConfig) -> Result<Self, PhaseScopeError> {
        config.validate()?;
        let grid = PolarDecayGrid::new(config.grid_size)?;
        Ok(Self {
            config,
            grid,
            alert: MonoAlertState::default(),
            last_metrics: CorrelationMetrics::default(),
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> &PhaseScopeConfig {
        &self.config
    }

    pub fn grid(&self) -> &PolarDecayGrid {
        &self.grid
    }

    pub fn alert_state(&self) -> &MonoAlertState {
        &self.alert
    }

    pub fn last_metrics(&self) -> &CorrelationMetrics {
        &self.last_metrics
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn reset(&mut self) {
        self.grid.clear();
        self.alert = MonoAlertState::default();
        self.last_metrics = CorrelationMetrics::default();
        self.processed_frames = 0;
    }

    pub fn process_batch(
        &mut self,
        samples: &[StereoSample],
        dt_ms: f64,
    ) -> Result<ScopeFrameSnapshot, PhaseScopeError> {
        if !dt_ms.is_finite() || dt_ms <= 0.0 {
            return Err(PhaseScopeError::InvalidFrameDuration);
        }
        let metrics = CorrelationMetrics::compute(samples, &self.config)?;
        let pruned = self.grid.apply_decay(
            dt_ms,
            self.config.decay_half_life_ms,
            self.config.prune_epsilon,
        )?;

        let per_sample_energy = (1.0 / (samples.len() as f64).sqrt()).clamp(0.05, 1.0);
        for sample in samples {
            let point = PolarPoint::from_sample(*sample, &self.config);
            self.grid.deposit_point(point, per_sample_energy);
        }

        self.alert.update(&metrics, dt_ms, &self.config);
        self.last_metrics = metrics;
        self.processed_frames = self.processed_frames.saturating_add(samples.len() as u64);

        let peak_intensity = self.grid.peak_cell().map_or(0.0, |(_, v)| v);
        Ok(ScopeFrameSnapshot {
            metrics,
            alert_level: self.alert.level,
            active_cell_count: self.grid.active_count(),
            pruned_cell_count: pruned,
            peak_intensity,
            quadrant_energies: self.grid.quadrant_energies(),
            processed_frames: self.processed_frames,
        })
    }

    pub fn step_decay_only(&mut self, dt_ms: f64) -> Result<ScopeFrameSnapshot, PhaseScopeError> {
        let pruned = self.grid.apply_decay(
            dt_ms,
            self.config.decay_half_life_ms,
            self.config.prune_epsilon,
        )?;
        self.alert.decay_only(dt_ms);
        let peak_intensity = self.grid.peak_cell().map_or(0.0, |(_, v)| v);
        Ok(ScopeFrameSnapshot {
            metrics: self.last_metrics,
            alert_level: self.alert.level,
            active_cell_count: self.grid.active_count(),
            pruned_cell_count: pruned,
            peak_intensity,
            quadrant_energies: self.grid.quadrant_energies(),
            processed_frames: self.processed_frames,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub total_tracks: usize,
    pub alerted_track_count: usize,
    pub active_grid_cells: usize,
}

#[derive(Debug, Clone, Default)]
pub struct PhaseScopeRegistry {
    scopes: BTreeMap<u64, LissajousPhaseScope>,
    alerted_tracks: BTreeSet<u64>,
}

impl PhaseScopeRegistry {
    pub fn new() -> Self {
        Self {
            scopes: BTreeMap::new(),
            alerted_tracks: BTreeSet::new(),
        }
    }

    pub fn register_track(
        &mut self,
        track_id: u64,
        config: PhaseScopeConfig,
    ) -> Result<(), PhaseScopeError> {
        if self.scopes.contains_key(&track_id) {
            return Err(PhaseScopeError::DuplicateTrackId(track_id));
        }
        let scope = LissajousPhaseScope::new(config)?;
        self.scopes.insert(track_id, scope);
        Ok(())
    }

    pub fn unregister_track(&mut self, track_id: u64) -> Result<(), PhaseScopeError> {
        if self.scopes.remove(&track_id).is_none() {
            return Err(PhaseScopeError::TrackNotFound(track_id));
        }
        self.alerted_tracks.remove(&track_id);
        Ok(())
    }

    pub fn track_scope(&self, track_id: u64) -> Option<&LissajousPhaseScope> {
        self.scopes.get(&track_id)
    }

    pub fn alerted_tracks(&self) -> &BTreeSet<u64> {
        &self.alerted_tracks
    }

    pub fn process_track(
        &mut self,
        track_id: u64,
        samples: &[StereoSample],
        dt_ms: f64,
    ) -> Result<ScopeFrameSnapshot, PhaseScopeError> {
        let scope = self
            .scopes
            .get_mut(&track_id)
            .ok_or(PhaseScopeError::TrackNotFound(track_id))?;
        let snapshot = scope.process_batch(samples, dt_ms)?;
        if snapshot.alert_level == MonoAlertLevel::Normal {
            self.alerted_tracks.remove(&track_id);
        } else {
            self.alerted_tracks.insert(track_id);
        }
        Ok(snapshot)
    }

    pub fn summary(&self) -> RegistrySummary {
        let active_grid_cells = self.scopes.values().map(|s| s.grid().active_count()).sum();
        RegistrySummary {
            total_tracks: self.scopes.len(),
            alerted_track_count: self.alerted_tracks.len(),
            active_grid_cells,
        }
    }
}

#[cfg(test)]
mod tests;
