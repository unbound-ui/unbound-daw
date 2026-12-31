use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const BINAURAL_HUD_MAX_PRIMITIVES: usize = 950;
pub const BINAURAL_HUD_HARD_CAP_PRIMITIVES: usize = 2400;
pub const RT_BUDGET_RATIO_LIMIT: f32 = 0.35;
pub const RT_DEGRADE_THRESHOLD_RATIO: f32 = 0.85;
pub const MAX_INTEGRATED_LOUDNESS_LKFS: f32 = -18.0;
pub const MAX_TRUE_PEAK_DBTP: f32 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnifiedBedLayout {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl UnifiedBedLayout {
    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    #[must_use]
    pub const fn max_dynamic_objects(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinauralMonitorMode {
    StereoDownmix,
    BinauralHrtf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReflectionQualityTier {
    FullSixWall,
    SimplifiedBilateral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceLevel {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtBudgetTierSpec {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub callback_period_us: u32,
    pub spatial_budget_us: u32,
    pub hrtf_budget_us: u32,
    pub panner_budget_us: u32,
    pub reflection_lfe_budget_us: u32,
}

pub const SPATIAL_RT_BUDGET_TIERS: [RtBudgetTierSpec; 4] = [
    RtBudgetTierSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        callback_period_us: 2_667,
        spatial_budget_us: 933,
        hrtf_budget_us: 420,
        panner_budget_us: 310,
        reflection_lfe_budget_us: 203,
    },
    RtBudgetTierSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 64,
        callback_period_us: 1_333,
        spatial_budget_us: 466,
        hrtf_budget_us: 210,
        panner_budget_us: 155,
        reflection_lfe_budget_us: 101,
    },
    RtBudgetTierSpec {
        sample_rate_hz: 96_000,
        buffer_frames: 128,
        callback_period_us: 1_333,
        spatial_budget_us: 466,
        hrtf_budget_us: 210,
        panner_budget_us: 155,
        reflection_lfe_budget_us: 101,
    },
    RtBudgetTierSpec {
        sample_rate_hz: 96_000,
        buffer_frames: 64,
        callback_period_us: 667,
        spatial_budget_us: 233,
        hrtf_budget_us: 105,
        panner_budget_us: 78,
        reflection_lfe_budget_us: 50,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageTimingUs {
    pub hrtf_us: u32,
    pub panner_us: u32,
    pub reflection_lfe_us: u32,
}

impl StageTimingUs {
    #[must_use]
    pub const fn total_us(self) -> u32 {
        self.hrtf_us
            .saturating_add(self.panner_us)
            .saturating_add(self.reflection_lfe_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessComplianceState {
    pub integrated_lkfs: f32,
    pub true_peak_dbtp: f32,
}

impl LoudnessComplianceState {
    #[must_use]
    pub fn sanitize(self) -> Self {
        Self {
            integrated_lkfs: if self.integrated_lkfs.is_finite() {
                self.integrated_lkfs
            } else {
                0.0
            },
            true_peak_dbtp: if self.true_peak_dbtp.is_finite() {
                self.true_peak_dbtp
            } else {
                0.0
            },
        }
    }

    #[must_use]
    pub fn compliance(self) -> ComplianceLevel {
        if !self.integrated_lkfs.is_finite() || !self.true_peak_dbtp.is_finite() {
            return ComplianceLevel::Fail;
        }
        if self.integrated_lkfs > MAX_INTEGRATED_LOUDNESS_LKFS
            || self.true_peak_dbtp > MAX_TRUE_PEAK_DBTP
        {
            ComplianceLevel::Fail
        } else if self.integrated_lkfs > MAX_INTEGRATED_LOUDNESS_LKFS - 1.0
            || self.true_peak_dbtp > MAX_TRUE_PEAK_DBTP - 0.5
        {
            ComplianceLevel::Warning
        } else {
            ComplianceLevel::Pass
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinauralMonitorHudError {
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    NonFiniteMetric {
        field_zh: &'static str,
    },
    InvalidBudgetTierIndex {
        index: usize,
    },
    PrimitiveBudgetExceeded {
        emitted: usize,
        max_allowed: usize,
    },
}

impl BinauralMonitorHudError {
    #[must_use]
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::ChannelBudgetExceeded { .. } => "全景声床声道与动态对象总数超出 128 通道上限",
            Self::NonFiniteMetric { .. } => "遥测指标包含非法数值（非有限数或无穷大）",
            Self::InvalidBudgetTierIndex { .. } => "实时延迟预算档位索引超出范围",
            Self::PrimitiveBudgetExceeded { .. } => "绘制原语数量超出双耳监听面板预算上限",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralMonitorHudState {
    pub theme_id: DawThemeId,
    pub layout: UnifiedBedLayout,
    pub active_objects: usize,
    pub monitor_mode: BinauralMonitorMode,
    pub crossfeed_auto_bypassed: bool,
    pub distance_mode: BinauralDistanceMode,
    pub active_tier_index: usize,
    pub stage_timing: StageTimingUs,
    pub xrun_count: u64,
    pub loudness: LoudnessComplianceState,
    pub reflection_tier: ReflectionQualityTier,
    pub headphone_eq_slot_active: bool,
    pub speaker_rms: [f32; MAX_SPEAKER_CHANNELS],
    pub total_hoa_energy: f64,
    pub total_speaker_energy: f64,
    pub adm_fingerprint: u64,
}

impl Default for BinauralMonitorHudState {
    fn default() -> Self {
        let mut speaker_rms = [0.0; MAX_SPEAKER_CHANNELS];
        let mut idx = 0;
        while idx < MAX_SPEAKER_CHANNELS {
            let ratio = idx as f32 / MAX_SPEAKER_CHANNELS as f32;
            speaker_rms[idx] = if idx < 12 { 0.42 - ratio * 0.22 } else { 0.14 };
            idx += 1;
        }
        Self {
            theme_id: DawThemeId::Dark,
            layout: UnifiedBedLayout::Atmos714,
            active_objects: 24,
            monitor_mode: BinauralMonitorMode::BinauralHrtf,
            crossfeed_auto_bypassed: true,
            distance_mode: BinauralDistanceMode::Near,
            active_tier_index: 0,
            stage_timing: StageTimingUs {
                hrtf_us: 268,
                panner_us: 194,
                reflection_lfe_us: 118,
            },
            xrun_count: 0,
            loudness: LoudnessComplianceState {
                integrated_lkfs: -19.6,
                true_peak_dbtp: -1.8,
            },
            reflection_tier: ReflectionQualityTier::FullSixWall,
            headphone_eq_slot_active: true,
            speaker_rms,
            total_hoa_energy: 0.94,
            total_speaker_energy: 0.96,
            adm_fingerprint: 0xcbf2_9ce4_8422_2325,
        }
    }
}

impl BinauralMonitorHudState {
    pub fn enforce_crossfeed_interlock(&mut self) {
        self.crossfeed_auto_bypassed =
            matches!(self.monitor_mode, BinauralMonitorMode::BinauralHrtf);
    }

    #[must_use]
    pub const fn active_tier(&self) -> RtBudgetTierSpec {
        let idx = if self.active_tier_index < SPATIAL_RT_BUDGET_TIERS.len() {
            self.active_tier_index
        } else {
            0
        };
        SPATIAL_RT_BUDGET_TIERS[idx]
    }

    #[must_use]
    pub const fn total_channels(&self) -> usize {
        self.layout
            .channel_count()
            .saturating_add(self.active_objects)
    }

    #[must_use]
    pub fn spatial_budget_ratio(&self) -> f32 {
        let budget = self.active_tier().spatial_budget_us.max(1) as f32;
        (self.stage_timing.total_us() as f32 / budget).max(0.0)
    }

    #[must_use]
    pub fn callback_share_ratio(&self) -> f32 {
        let period = self.active_tier().callback_period_us.max(1) as f32;
        (self.stage_timing.total_us() as f32 / period).max(0.0)
    }

    pub fn update_reflection_degradation(&mut self) {
        if self.spatial_budget_ratio() >= RT_DEGRADE_THRESHOLD_RATIO {
            self.reflection_tier = ReflectionQualityTier::SimplifiedBilateral;
        } else {
            self.reflection_tier = ReflectionQualityTier::FullSixWall;
        }
    }

    pub fn validate(&self) -> Result<(), BinauralMonitorHudError> {
        if self.active_tier_index >= SPATIAL_RT_BUDGET_TIERS.len() {
            return Err(BinauralMonitorHudError::InvalidBudgetTierIndex {
                index: self.active_tier_index,
            });
        }
        let requested = self.total_channels();
        if requested > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(BinauralMonitorHudError::ChannelBudgetExceeded {
                requested,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        if !self.loudness.integrated_lkfs.is_finite() || !self.loudness.true_peak_dbtp.is_finite() {
            return Err(BinauralMonitorHudError::NonFiniteMetric {
                field_zh: "响度与真峰值指标",
            });
        }
        if !self.total_hoa_energy.is_finite() || !self.total_speaker_energy.is_finite() {
            return Err(BinauralMonitorHudError::NonFiniteMetric {
                field_zh: "声场能量指标",
            });
        }
        for rms in self.speaker_rms {
            if !rms.is_finite() {
                return Err(BinauralMonitorHudError::NonFiniteMetric {
                    field_zh: "扬声器均方根电平",
                });
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn budget_compliance(&self) -> ComplianceLevel {
        let ratio = self.spatial_budget_ratio();
        if self.xrun_count > 0 || ratio > 1.0 {
            ComplianceLevel::Fail
        } else if ratio >= RT_DEGRADE_THRESHOLD_RATIO {
            ComplianceLevel::Warning
        } else {
            ComplianceLevel::Pass
        }
    }

    #[must_use]
    pub fn channel_compliance(&self) -> ComplianceLevel {
        let total = self.total_channels();
        if total > MAX_ATMOS_TOTAL_CHANNELS {
            ComplianceLevel::Fail
        } else if total >= MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(8) {
            ComplianceLevel::Warning
        } else {
            ComplianceLevel::Pass
        }
    }

    #[must_use]
    pub fn interlock_compliance(&self) -> ComplianceLevel {
        if matches!(self.monitor_mode, BinauralMonitorMode::BinauralHrtf)
            && !self.crossfeed_auto_bypassed
        {
            ComplianceLevel::Fail
        } else {
            ComplianceLevel::Pass
        }
    }

    #[must_use]
    pub fn overall_compliance(&self) -> ComplianceLevel {
        let levels = [
            self.budget_compliance(),
            self.channel_compliance(),
            self.interlock_compliance(),
            self.loudness.compliance(),
        ];
        let mut worst = ComplianceLevel::Pass;
        for level in levels {
            if matches!(level, ComplianceLevel::Fail) {
                return ComplianceLevel::Fail;
            }
            if matches!(level, ComplianceLevel::Warning) {
                worst = ComplianceLevel::Warning;
            }
        }
        worst
    }

    pub fn apply_action(&mut self, action: BinauralMonitorHudAction) {
        match action {
            BinauralMonitorHudAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
            BinauralMonitorHudAction::SetMonitorMode(mode) => {
                self.monitor_mode = mode;
                self.enforce_crossfeed_interlock();
            }
            BinauralMonitorHudAction::SetBedLayout(layout) => {
                self.layout = layout;
                let max_obj = layout.max_dynamic_objects();
                if self.active_objects > max_obj {
                    self.active_objects = max_obj;
                }
            }
            BinauralMonitorHudAction::SetDistanceMode(mode) => {
                self.distance_mode = mode;
            }
            BinauralMonitorHudAction::SelectBudgetTier(idx) => {
                if idx < SPATIAL_RT_BUDGET_TIERS.len() {
                    self.active_tier_index = idx;
                    self.update_reflection_degradation();
                }
            }
            BinauralMonitorHudAction::ToggleHeadphoneEqSlot => {
                self.headphone_eq_slot_active = !self.headphone_eq_slot_active;
            }
            BinauralMonitorHudAction::UpdateTiming(timing) => {
                self.stage_timing = timing;
                self.update_reflection_degradation();
            }
            BinauralMonitorHudAction::UpdateLoudness(loudness) => {
                self.loudness = loudness.sanitize();
            }
            BinauralMonitorHudAction::SetActiveObjects(count) => {
                self.active_objects = count;
            }
            BinauralMonitorHudAction::SetXrunCount(count) => {
                self.xrun_count = count;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinauralMonitorHudAction {
    SetTheme(DawThemeId),
    SetMonitorMode(BinauralMonitorMode),
    SetBedLayout(UnifiedBedLayout),
    SetDistanceMode(BinauralDistanceMode),
    SelectBudgetTier(usize),
    ToggleHeadphoneEqSlot,
    UpdateTiming(StageTimingUs),
    UpdateLoudness(LoudnessComplianceState),
    SetActiveObjects(usize),
    SetXrunCount(u64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralMonitorHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub kpi_rect: Rect,
    pub tier_matrix_rect: Rect,
    pub stage_bars_rect: Rect,
    pub checklist_rect: Rect,
    pub speaker_strip_rect: Rect,
    pub footer_rect: Rect,
}

impl BinauralMonitorHudLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0_f32;
        let gap = 8.0_f32;
        let x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);
        let mut y = rect.origin.y + pad;

        let header_h = 50.0;
        let header_rect = Rect::new(x, y, inner_w, header_h);
        y += header_h + gap;

        let kpi_h = 62.0;
        let kpi_rect = Rect::new(x, y, inner_w, kpi_h);
        y += kpi_h + gap;

        let half_w = (inner_w - gap) * 0.5;
        let mid_h = 126.0;
        let tier_matrix_rect = Rect::new(x, y, half_w, mid_h);
        let stage_bars_rect = Rect::new(x + half_w + gap, y, half_w, mid_h);
        y += mid_h + gap;

        let check_h = 88.0;
        let checklist_rect = Rect::new(x, y, inner_w, check_h);
        y += check_h + gap;

        let footer_h = 28.0;
        let remaining_h = (rect.origin.y + rect.size.y - pad - footer_h - gap - y).max(52.0);
        let speaker_strip_rect = Rect::new(x, y, inner_w, remaining_h);
        y += remaining_h + gap;

        let footer_rect = Rect::new(x, y, inner_w, footer_h);

        Self {
            root_rect: rect,
            header_rect,
            kpi_rect,
            tier_matrix_rect,
            stage_bars_rect,
            checklist_rect,
            speaker_strip_rect,
            footer_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BinauralMonitorHudRenderStats {
    pub header_primitives: usize,
    pub kpi_primitives: usize,
    pub tier_matrix_primitives: usize,
    pub stage_bars_primitives: usize,
    pub checklist_primitives: usize,
    pub speaker_strip_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}
