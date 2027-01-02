use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripLayoutMode {
    CompactNarrow,
    Standard,
    ExpandedWide,
}

impl StripLayoutMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::CompactNarrow => "窄幅紧凑",
            Self::Standard => "标准常规",
            Self::ExpandedWide => "宽幅展开",
        }
    }

    pub fn supports_dual_column_controls(self) -> bool {
        matches!(self, Self::ExpandedWide)
    }

    pub fn supports_inline_send_labels(self) -> bool {
        matches!(self, Self::Standard | Self::ExpandedWide)
    }

    pub fn recommended_min_width_px(self) -> f32 {
        match self {
            Self::CompactNarrow => 52.0,
            Self::Standard => 78.0,
            Self::ExpandedWide => 124.0,
        }
    }

    pub fn recommended_default_width_px(self) -> f32 {
        match self {
            Self::CompactNarrow => 60.0,
            Self::Standard => 96.0,
            Self::ExpandedWide => 148.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripSectionKind {
    Header,
    InputGain,
    InsertRack,
    SendMatrix,
    EqPreview,
    DynamicsBadge,
    PanControl,
    FaderAndMeter,
    MuteSoloArm,
    FooterRouting,
}

impl StripSectionKind {
    pub fn all() -> [Self; 10] {
        [
            Self::Header,
            Self::InputGain,
            Self::InsertRack,
            Self::SendMatrix,
            Self::EqPreview,
            Self::DynamicsBadge,
            Self::PanControl,
            Self::FaderAndMeter,
            Self::MuteSoloArm,
            Self::FooterRouting,
        ]
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Header => "通道标题",
            Self::InputGain => "输入增益",
            Self::InsertRack => "插入效果器槽",
            Self::SendMatrix => "发送矩阵",
            Self::EqPreview => "均衡曲线预览",
            Self::DynamicsBadge => "动态处理徽章",
            Self::PanControl => "声像旋钮",
            Self::FaderAndMeter => "推子与电平表",
            Self::MuteSoloArm => "静音独奏录音",
            Self::FooterRouting => "输出路由脚注",
        }
    }

    pub fn is_core_section(self) -> bool {
        matches!(
            self,
            Self::Header | Self::FaderAndMeter | Self::MuteSoloArm | Self::FooterRouting
        )
    }

    pub fn collapse_priority(self) -> u8 {
        match self {
            Self::EqPreview => 1,
            Self::DynamicsBadge => 2,
            Self::InputGain => 3,
            Self::SendMatrix => 4,
            Self::InsertRack => 5,
            Self::PanControl => 6,
            Self::FooterRouting => 7,
            Self::Header => 8,
            Self::MuteSoloArm => 9,
            Self::FaderAndMeter => 10,
        }
    }

    pub fn base_height_px(self, mode: StripLayoutMode) -> f32 {
        match (self, mode) {
            (Self::Header, StripLayoutMode::CompactNarrow) => 28.0,
            (Self::Header, StripLayoutMode::Standard) => 34.0,
            (Self::Header, StripLayoutMode::ExpandedWide) => 40.0,
            (Self::InputGain, StripLayoutMode::CompactNarrow) => 26.0,
            (Self::InputGain, StripLayoutMode::Standard) => 32.0,
            (Self::InputGain, StripLayoutMode::ExpandedWide) => 36.0,
            (Self::InsertRack, StripLayoutMode::CompactNarrow) => 48.0,
            (Self::InsertRack, StripLayoutMode::Standard) => 68.0,
            (Self::InsertRack, StripLayoutMode::ExpandedWide) => 84.0,
            (Self::SendMatrix, StripLayoutMode::CompactNarrow) => 36.0,
            (Self::SendMatrix, StripLayoutMode::Standard) => 56.0,
            (Self::SendMatrix, StripLayoutMode::ExpandedWide) => 72.0,
            (Self::EqPreview, StripLayoutMode::CompactNarrow) => 24.0,
            (Self::EqPreview, StripLayoutMode::Standard) => 40.0,
            (Self::EqPreview, StripLayoutMode::ExpandedWide) => 56.0,
            (Self::DynamicsBadge, StripLayoutMode::CompactNarrow) => 20.0,
            (Self::DynamicsBadge, StripLayoutMode::Standard) => 26.0,
            (Self::DynamicsBadge, StripLayoutMode::ExpandedWide) => 34.0,
            (Self::PanControl, StripLayoutMode::CompactNarrow) => 26.0,
            (Self::PanControl, StripLayoutMode::Standard) => 30.0,
            (Self::PanControl, StripLayoutMode::ExpandedWide) => 36.0,
            (Self::FaderAndMeter, StripLayoutMode::CompactNarrow) => 120.0,
            (Self::FaderAndMeter, StripLayoutMode::Standard) => 150.0,
            (Self::FaderAndMeter, StripLayoutMode::ExpandedWide) => 176.0,
            (Self::MuteSoloArm, StripLayoutMode::CompactNarrow) => 26.0,
            (Self::MuteSoloArm, StripLayoutMode::Standard) => 30.0,
            (Self::MuteSoloArm, StripLayoutMode::ExpandedWide) => 34.0,
            (Self::FooterRouting, StripLayoutMode::CompactNarrow) => 22.0,
            (Self::FooterRouting, StripLayoutMode::Standard) => 26.0,
            (Self::FooterRouting, StripLayoutMode::ExpandedWide) => 30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripVisibilityPolicy {
    AlwaysVisible,
    StandardAndWide,
    WideOnly,
    CollapsibleOnTightHeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStripRole {
    AudioTrack,
    InstrumentTrack,
    BusReturn,
    MasterBus,
    VcaGroup,
}

impl ChannelStripRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::InstrumentTrack => "乐器轨",
            Self::BusReturn => "总线返回",
            Self::MasterBus => "主输出总线",
            Self::VcaGroup => "压控放大编组",
        }
    }

    pub fn default_width_bias_px(self) -> f32 {
        match self {
            Self::AudioTrack => 0.0,
            Self::InstrumentTrack => 4.0,
            Self::BusReturn => 8.0,
            Self::MasterBus => 20.0,
            Self::VcaGroup => -4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }

    pub fn contains_point(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionPlacement {
    pub kind: StripSectionKind,
    pub rect: LayoutRect,
    pub visible: bool,
    pub compact_badge_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    InvalidStripWidth {
        width_px: f32,
    },
    InvalidStripHeight {
        height_px: f32,
    },
    InvalidDpiScale {
        scale: f32,
    },
    InvalidThresholdOrder {
        narrow_max: f32,
        standard_max: f32,
    },
    InvalidHysteresis {
        hysteresis_px: f32,
    },
    InvalidGap {
        gap_px: f32,
    },
    InvalidPadding {
        padding_px: f32,
    },
    InvalidViewportWidth {
        width_px: f32,
    },
    EmptyChannelId,
    DuplicateChannelId {
        channel_id: String,
    },
    InsufficientHeightForCoreSections {
        available_px: f32,
        required_px: f32,
    },
    ZeroWidthAfterPadding {
        width_px: f32,
        padding_px: f32,
    },
    InvalidSectionRect {
        kind: StripSectionKind,
    },
    SectionOverlapDetected {
        first: StripSectionKind,
        second: StripSectionKind,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStripWidth { width_px } => {
                write!(f, "通道条宽度无效：{width_px} 像素，必须为大于零的有限数值")
            }
            Self::InvalidStripHeight { height_px } => {
                write!(
                    f,
                    "通道条高度无效：{height_px} 像素，必须为大于零的有限数值"
                )
            }
            Self::InvalidDpiScale { scale } => {
                write!(f, "缩放倍率无效：{scale}，必须为大于零的有限数值")
            }
            Self::InvalidThresholdOrder {
                narrow_max,
                standard_max,
            } => {
                write!(
                    f,
                    "自适应断点顺序无效：窄幅上限 {narrow_max} 必须小于标准上限 {standard_max}"
                )
            }
            Self::InvalidHysteresis { hysteresis_px } => {
                write!(
                    f,
                    "断点滞回宽度无效：{hysteresis_px} 像素，不能为负数或非有限值"
                )
            }
            Self::InvalidGap { gap_px } => {
                write!(f, "间距无效：{gap_px} 像素，不能为负数或非有限值")
            }
            Self::InvalidPadding { padding_px } => {
                write!(f, "内边距无效：{padding_px} 像素，不能为负数或非有限值")
            }
            Self::InvalidViewportWidth { width_px } => {
                write!(f, "视口宽度无效：{width_px} 像素，必须为大于零的有限数值")
            }
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "发现重复的通道标识：{channel_id}")
            }
            Self::InsufficientHeightForCoreSections {
                available_px,
                required_px,
            } => {
                write!(
                    f,
                    "可用高度不足以容纳核心分区：可用 {available_px} 像素，至少需要 {required_px} 像素"
                )
            }
            Self::ZeroWidthAfterPadding {
                width_px,
                padding_px,
            } => {
                write!(
                    f,
                    "扣除内边距后通道条有效宽度不足：总宽 {width_px} 像素，单侧内边距 {padding_px} 像素"
                )
            }
            Self::InvalidSectionRect { kind } => {
                write!(f, "分区矩形坐标或尺寸无效：{}", kind.display_name())
            }
            Self::SectionOverlapDetected { first, second } => {
                write!(
                    f,
                    "检测到分区重叠：{} 与 {}",
                    first.display_name(),
                    second.display_name()
                )
            }
        }
    }
}

impl Error for LayoutError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveBreakpointSpec {
    pub narrow_min_px: f32,
    pub narrow_max_px: f32,
    pub standard_max_px: f32,
    pub wide_max_px: f32,
    pub hysteresis_px: f32,
}

impl Default for AdaptiveBreakpointSpec {
    fn default() -> Self {
        Self {
            narrow_min_px: 52.0,
            narrow_max_px: 77.0,
            standard_max_px: 123.0,
            wide_max_px: 220.0,
            hysteresis_px: 4.0,
        }
    }
}

impl AdaptiveBreakpointSpec {
    pub fn validate(&self) -> Result<(), LayoutError> {
        if !self.narrow_min_px.is_finite() || self.narrow_min_px <= 0.0 {
            return Err(LayoutError::InvalidStripWidth {
                width_px: self.narrow_min_px,
            });
        }
        if !self.narrow_max_px.is_finite()
            || !self.standard_max_px.is_finite()
            || self.narrow_max_px <= self.narrow_min_px
            || self.narrow_max_px >= self.standard_max_px
        {
            return Err(LayoutError::InvalidThresholdOrder {
                narrow_max: self.narrow_max_px,
                standard_max: self.standard_max_px,
            });
        }
        if !self.wide_max_px.is_finite() || self.wide_max_px <= self.standard_max_px {
            return Err(LayoutError::InvalidStripWidth {
                width_px: self.wide_max_px,
            });
        }
        if !self.hysteresis_px.is_finite() || self.hysteresis_px < 0.0 {
            return Err(LayoutError::InvalidHysteresis {
                hysteresis_px: self.hysteresis_px,
            });
        }
        Ok(())
    }

    pub fn resolve_mode(
        &self,
        width_px: f32,
        previous_mode: Option<StripLayoutMode>,
    ) -> Result<StripLayoutMode, LayoutError> {
        self.validate()?;
        if !width_px.is_finite() || width_px <= 0.0 {
            return Err(LayoutError::InvalidStripWidth { width_px });
        }
        let h = self.hysteresis_px;
        let mode = match previous_mode {
            Some(StripLayoutMode::CompactNarrow) => {
                if width_px > self.standard_max_px + h {
                    StripLayoutMode::ExpandedWide
                } else if width_px > self.narrow_max_px + h {
                    StripLayoutMode::Standard
                } else {
                    StripLayoutMode::CompactNarrow
                }
            }
            Some(StripLayoutMode::Standard) => {
                if width_px < self.narrow_max_px - h {
                    StripLayoutMode::CompactNarrow
                } else if width_px > self.standard_max_px + h {
                    StripLayoutMode::ExpandedWide
                } else {
                    StripLayoutMode::Standard
                }
            }
            Some(StripLayoutMode::ExpandedWide) => {
                if width_px < self.narrow_max_px - h {
                    StripLayoutMode::CompactNarrow
                } else if width_px < self.standard_max_px - h {
                    StripLayoutMode::Standard
                } else {
                    StripLayoutMode::ExpandedWide
                }
            }
            None => {
                if width_px <= self.narrow_max_px {
                    StripLayoutMode::CompactNarrow
                } else if width_px <= self.standard_max_px {
                    StripLayoutMode::Standard
                } else {
                    StripLayoutMode::ExpandedWide
                }
            }
        };
        Ok(mode)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripDensitySpec {
    pub padding_x_px: f32,
    pub padding_y_px: f32,
    pub section_gap_px: f32,
    pub meter_column_width_px: f32,
    pub fader_track_width_px: f32,
    pub min_touch_target_px: f32,
}

impl StripDensitySpec {
    pub fn for_mode(mode: StripLayoutMode) -> Self {
        match mode {
            StripLayoutMode::CompactNarrow => Self {
                padding_x_px: 4.0,
                padding_y_px: 4.0,
                section_gap_px: 3.0,
                meter_column_width_px: 10.0,
                fader_track_width_px: 18.0,
                min_touch_target_px: 20.0,
            },
            StripLayoutMode::Standard => Self {
                padding_x_px: 6.0,
                padding_y_px: 6.0,
                section_gap_px: 5.0,
                meter_column_width_px: 14.0,
                fader_track_width_px: 26.0,
                min_touch_target_px: 24.0,
            },
            StripLayoutMode::ExpandedWide => Self {
                padding_x_px: 8.0,
                padding_y_px: 8.0,
                section_gap_px: 6.0,
                meter_column_width_px: 20.0,
                fader_track_width_px: 32.0,
                min_touch_target_px: 28.0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LayoutError> {
        if !self.padding_x_px.is_finite() || self.padding_x_px < 0.0 {
            return Err(LayoutError::InvalidPadding {
                padding_px: self.padding_x_px,
            });
        }
        if !self.padding_y_px.is_finite() || self.padding_y_px < 0.0 {
            return Err(LayoutError::InvalidPadding {
                padding_px: self.padding_y_px,
            });
        }
        if !self.section_gap_px.is_finite() || self.section_gap_px < 0.0 {
            return Err(LayoutError::InvalidGap {
                gap_px: self.section_gap_px,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionPolicySpec {
    policies: BTreeMap<StripSectionKind, StripVisibilityPolicy>,
}

impl Default for SectionPolicySpec {
    fn default() -> Self {
        let mut policies = BTreeMap::new();
        policies.insert(
            StripSectionKind::Header,
            StripVisibilityPolicy::AlwaysVisible,
        );
        policies.insert(
            StripSectionKind::InputGain,
            StripVisibilityPolicy::StandardAndWide,
        );
        policies.insert(
            StripSectionKind::InsertRack,
            StripVisibilityPolicy::CollapsibleOnTightHeight,
        );
        policies.insert(
            StripSectionKind::SendMatrix,
            StripVisibilityPolicy::CollapsibleOnTightHeight,
        );
        policies.insert(StripSectionKind::EqPreview, StripVisibilityPolicy::WideOnly);
        policies.insert(
            StripSectionKind::DynamicsBadge,
            StripVisibilityPolicy::StandardAndWide,
        );
        policies.insert(
            StripSectionKind::PanControl,
            StripVisibilityPolicy::AlwaysVisible,
        );
        policies.insert(
            StripSectionKind::FaderAndMeter,
            StripVisibilityPolicy::AlwaysVisible,
        );
        policies.insert(
            StripSectionKind::MuteSoloArm,
            StripVisibilityPolicy::AlwaysVisible,
        );
        policies.insert(
            StripSectionKind::FooterRouting,
            StripVisibilityPolicy::AlwaysVisible,
        );
        Self { policies }
    }
}

impl SectionPolicySpec {
    pub fn set_policy(&mut self, kind: StripSectionKind, policy: StripVisibilityPolicy) {
        self.policies.insert(kind, policy);
    }

    pub fn policy_for(&self, kind: StripSectionKind) -> StripVisibilityPolicy {
        self.policies
            .get(&kind)
            .copied()
            .unwrap_or(StripVisibilityPolicy::AlwaysVisible)
    }

    pub fn is_visible_in_mode(&self, kind: StripSectionKind, mode: StripLayoutMode) -> bool {
        match self.policy_for(kind) {
            StripVisibilityPolicy::AlwaysVisible
            | StripVisibilityPolicy::CollapsibleOnTightHeight => true,
            StripVisibilityPolicy::StandardAndWide => {
                matches!(
                    mode,
                    StripLayoutMode::Standard | StripLayoutMode::ExpandedWide
                )
            }
            StripVisibilityPolicy::WideOnly => matches!(mode, StripLayoutMode::ExpandedWide),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripInput {
    pub channel_id: String,
    pub role: ChannelStripRole,
    pub preferred_mode: Option<StripLayoutMode>,
    pub custom_width_px: Option<f32>,
    pub collapsed_sections: BTreeSet<StripSectionKind>,
    pub insert_slot_count: usize,
    pub send_slot_count: usize,
}

impl ChannelStripInput {
    pub fn new(channel_id: impl Into<String>, role: ChannelStripRole) -> Self {
        Self {
            channel_id: channel_id.into(),
            role,
            preferred_mode: None,
            custom_width_px: None,
            collapsed_sections: BTreeSet::new(),
            insert_slot_count: 4,
            send_slot_count: 2,
        }
    }

    pub fn validate(&self) -> Result<(), LayoutError> {
        if self.channel_id.trim().is_empty() {
            return Err(LayoutError::EmptyChannelId);
        }
        if let Some(width_px) = self.custom_width_px
            && (!width_px.is_finite() || width_px <= 0.0)
        {
            return Err(LayoutError::InvalidStripWidth { width_px });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripLayout {
    pub channel_id: String,
    pub role: ChannelStripRole,
    pub mode: StripLayoutMode,
    pub bounds: LayoutRect,
    pub inner_width_px: f32,
    pub meter_rect: LayoutRect,
    pub fader_rect: LayoutRect,
    pub sections: Vec<SectionPlacement>,
    pub collapsed_due_to_height: BTreeSet<StripSectionKind>,
    pub dual_column_controls: bool,
    pub inline_send_labels: bool,
    pub total_content_height_px: f32,
    pub overflow_px: f32,
}

impl ChannelStripLayout {
    pub fn visible_section_count(&self) -> usize {
        self.sections.iter().filter(|s| s.visible).count()
    }

    pub fn find_section(&self, kind: StripSectionKind) -> Option<&SectionPlacement> {
        self.sections.iter().find(|s| s.kind == kind)
    }

    pub fn has_overlap(&self) -> bool {
        let visible: Vec<&SectionPlacement> = self.sections.iter().filter(|s| s.visible).collect();
        for i in 0..visible.len() {
            for j in (i + 1)..visible.len() {
                if visible[i].rect.intersects(&visible[j].rect) {
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerRackLayoutPlan {
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub dpi_scale: f32,
    pub strips: Vec<ChannelStripLayout>,
    pub total_width_px: f32,
    pub horizontal_scroll_needed: bool,
    pub mode_counts: BTreeMap<StripLayoutMode, usize>,
}

impl MixerRackLayoutPlan {
    pub fn strip_by_id(&self, channel_id: &str) -> Option<&ChannelStripLayout> {
        self.strips.iter().find(|s| s.channel_id == channel_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerStripLayoutEngine {
    pub breakpoints: AdaptiveBreakpointSpec,
    pub section_policies: SectionPolicySpec,
    pub strip_gap_px: f32,
}

impl Default for MixerStripLayoutEngine {
    fn default() -> Self {
        Self {
            breakpoints: AdaptiveBreakpointSpec::default(),
            section_policies: SectionPolicySpec::default(),
            strip_gap_px: 2.0,
        }
    }
}

impl MixerStripLayoutEngine {
    pub fn new(
        breakpoints: AdaptiveBreakpointSpec,
        section_policies: SectionPolicySpec,
        strip_gap_px: f32,
    ) -> Result<Self, LayoutError> {
        breakpoints.validate()?;
        if !strip_gap_px.is_finite() || strip_gap_px < 0.0 {
            return Err(LayoutError::InvalidGap {
                gap_px: strip_gap_px,
            });
        }
        Ok(Self {
            breakpoints,
            section_policies,
            strip_gap_px,
        })
    }

    pub fn snap_to_physical_pixel(logical_px: f32, dpi_scale: f32) -> Result<f32, LayoutError> {
        if !dpi_scale.is_finite() || dpi_scale <= 0.0 {
            return Err(LayoutError::InvalidDpiScale { scale: dpi_scale });
        }
        if !logical_px.is_finite() {
            return Err(LayoutError::InvalidStripWidth {
                width_px: logical_px,
            });
        }
        Ok((logical_px * dpi_scale).round() / dpi_scale)
    }

    pub fn compute_single_strip(
        &self,
        input: &ChannelStripInput,
        width_px: f32,
        height_px: f32,
        dpi_scale: f32,
        origin_x: f32,
        previous_mode: Option<StripLayoutMode>,
    ) -> Result<ChannelStripLayout, LayoutError> {
        input.validate()?;
        self.breakpoints.validate()?;
        if !width_px.is_finite() || width_px <= 0.0 {
            return Err(LayoutError::InvalidStripWidth { width_px });
        }
        if !height_px.is_finite() || height_px <= 0.0 {
            return Err(LayoutError::InvalidStripHeight { height_px });
        }
        if !dpi_scale.is_finite() || dpi_scale <= 0.0 {
            return Err(LayoutError::InvalidDpiScale { scale: dpi_scale });
        }

        let clamped_width =
            width_px.clamp(self.breakpoints.narrow_min_px, self.breakpoints.wide_max_px);
        let mode = match input.preferred_mode {
            Some(preferred) => preferred,
            None => self
                .breakpoints
                .resolve_mode(clamped_width, previous_mode)?,
        };
        let density = StripDensitySpec::for_mode(mode);
        density.validate()?;

        let inner_width = clamped_width - density.padding_x_px * 2.0;
        if inner_width <= 0.0 {
            return Err(LayoutError::ZeroWidthAfterPadding {
                width_px: clamped_width,
                padding_px: density.padding_x_px,
            });
        }

        let usable_height = (height_px - density.padding_y_px * 2.0).max(0.0);
        let mut active_sections: BTreeSet<StripSectionKind> = BTreeSet::new();
        for kind in StripSectionKind::all() {
            if input.collapsed_sections.contains(&kind) && !kind.is_core_section() {
                continue;
            }
            if self.section_policies.is_visible_in_mode(kind, mode) {
                active_sections.insert(kind);
            }
        }

        let required_core_height = Self::sum_section_heights(
            StripSectionKind::all()
                .into_iter()
                .filter(|k| k.is_core_section()),
            mode,
            density.section_gap_px,
            input,
        );
        if usable_height < required_core_height {
            return Err(LayoutError::InsufficientHeightForCoreSections {
                available_px: usable_height,
                required_px: required_core_height,
            });
        }

        let mut collapsed_due_to_height = BTreeSet::new();
        let mut current_total = Self::sum_section_heights(
            active_sections.iter().copied(),
            mode,
            density.section_gap_px,
            input,
        );

        if current_total > usable_height {
            let mut candidates: Vec<StripSectionKind> = active_sections
                .iter()
                .copied()
                .filter(|k| !k.is_core_section())
                .collect();
            candidates.sort_by_key(|k| k.collapse_priority());

            for kind in candidates {
                if current_total <= usable_height {
                    break;
                }
                active_sections.remove(&kind);
                collapsed_due_to_height.insert(kind);
                current_total = Self::sum_section_heights(
                    active_sections.iter().copied(),
                    mode,
                    density.section_gap_px,
                    input,
                );
            }
        }

        let extra_height = (usable_height - current_total).max(0.0);
        let snapped_x = Self::snap_to_physical_pixel(origin_x, dpi_scale)?;
        let snapped_width = Self::snap_to_physical_pixel(clamped_width, dpi_scale)?;
        let snapped_height = Self::snap_to_physical_pixel(height_px, dpi_scale)?;
        let inner_x = Self::snap_to_physical_pixel(snapped_x + density.padding_x_px, dpi_scale)?;

        let mut cursor_y = density.padding_y_px;
        let mut sections = Vec::with_capacity(StripSectionKind::all().len());
        let mut meter_rect = LayoutRect::new(inner_x, density.padding_y_px, 0.0, 0.0);
        let mut fader_rect = LayoutRect::new(inner_x, density.padding_y_px, 0.0, 0.0);

        for kind in StripSectionKind::all() {
            let visible = active_sections.contains(&kind);
            if !visible {
                sections.push(SectionPlacement {
                    kind,
                    rect: LayoutRect::new(inner_x, cursor_y, inner_width, 0.0),
                    visible: false,
                    compact_badge_only: false,
                });
                continue;
            }

            let mut sec_height = Self::section_height(kind, mode, input);
            if matches!(kind, StripSectionKind::FaderAndMeter) {
                sec_height += extra_height;
            }
            let snapped_y = Self::snap_to_physical_pixel(cursor_y, dpi_scale)?;
            let snapped_sec_h = Self::snap_to_physical_pixel(sec_height, dpi_scale)?;
            let rect = LayoutRect::new(inner_x, snapped_y, inner_width, snapped_sec_h);

            if matches!(kind, StripSectionKind::FaderAndMeter) {
                let meter_w = density.meter_column_width_px.min(inner_width * 0.4);
                let gap = 4.0_f32.min(inner_width * 0.1);
                let fader_w = (inner_width - meter_w - gap)
                    .max(density.fader_track_width_px.min(inner_width * 0.5));
                let fader_x = inner_x;
                let meter_x = (inner_x + fader_w + gap).min(inner_x + inner_width - meter_w);
                fader_rect = LayoutRect::new(fader_x, snapped_y, fader_w, snapped_sec_h);
                meter_rect = LayoutRect::new(meter_x, snapped_y, meter_w, snapped_sec_h);
            }

            let compact_badge_only = matches!(mode, StripLayoutMode::CompactNarrow)
                && matches!(
                    kind,
                    StripSectionKind::InsertRack
                        | StripSectionKind::SendMatrix
                        | StripSectionKind::DynamicsBadge
                );

            sections.push(SectionPlacement {
                kind,
                rect,
                visible: true,
                compact_badge_only,
            });
            cursor_y += sec_height + density.section_gap_px;
        }

        let total_content_height_px = current_total + extra_height;
        let overflow_px = (current_total - usable_height).max(0.0);

        Ok(ChannelStripLayout {
            channel_id: input.channel_id.clone(),
            role: input.role,
            mode,
            bounds: LayoutRect::new(snapped_x, 0.0, snapped_width, snapped_height),
            inner_width_px: inner_width,
            meter_rect,
            fader_rect,
            sections,
            collapsed_due_to_height,
            dual_column_controls: mode.supports_dual_column_controls(),
            inline_send_labels: mode.supports_inline_send_labels(),
            total_content_height_px,
            overflow_px,
        })
    }

    pub fn compute_rack_layout(
        &self,
        inputs: &[ChannelStripInput],
        viewport_width_px: f32,
        viewport_height_px: f32,
        dpi_scale: f32,
        previous_modes: &BTreeMap<String, StripLayoutMode>,
    ) -> Result<MixerRackLayoutPlan, LayoutError> {
        self.breakpoints.validate()?;
        if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
            return Err(LayoutError::InvalidViewportWidth {
                width_px: viewport_width_px,
            });
        }
        if !viewport_height_px.is_finite() || viewport_height_px <= 0.0 {
            return Err(LayoutError::InvalidStripHeight {
                height_px: viewport_height_px,
            });
        }
        if !dpi_scale.is_finite() || dpi_scale <= 0.0 {
            return Err(LayoutError::InvalidDpiScale { scale: dpi_scale });
        }

        let mut seen_ids = BTreeSet::new();
        for input in inputs {
            input.validate()?;
            if !seen_ids.insert(input.channel_id.as_str()) {
                return Err(LayoutError::DuplicateChannelId {
                    channel_id: input.channel_id.clone(),
                });
            }
        }

        let count = inputs.len();
        let total_gap = if count > 1 {
            self.strip_gap_px * (count - 1) as f32
        } else {
            0.0
        };
        let available_for_strips = (viewport_width_px - total_gap).max(0.0);
        let even_share = if count > 0 {
            available_for_strips / count as f32
        } else {
            self.breakpoints.narrow_min_px
        };

        let mut strips = Vec::with_capacity(count);
        let mut mode_counts = BTreeMap::new();
        let mut cursor_x = 0.0;

        for input in inputs {
            let target_width = match input.custom_width_px {
                Some(custom) => custom,
                None => match input.preferred_mode {
                    Some(preferred) => {
                        preferred.recommended_default_width_px()
                            + input.role.default_width_bias_px()
                    }
                    None => (even_share + input.role.default_width_bias_px())
                        .clamp(self.breakpoints.narrow_min_px, self.breakpoints.wide_max_px),
                },
            };

            let prev = previous_modes.get(&input.channel_id).copied();
            let layout = self.compute_single_strip(
                input,
                target_width,
                viewport_height_px,
                dpi_scale,
                cursor_x,
                prev,
            )?;

            *mode_counts.entry(layout.mode).or_insert(0) += 1;
            cursor_x += layout.bounds.width + self.strip_gap_px;
            strips.push(layout);
        }

        let total_width_px = if strips.is_empty() {
            0.0
        } else {
            cursor_x - self.strip_gap_px
        };
        let horizontal_scroll_needed = total_width_px > viewport_width_px + 0.5;

        let plan = MixerRackLayoutPlan {
            viewport_width_px,
            viewport_height_px,
            dpi_scale,
            strips,
            total_width_px,
            horizontal_scroll_needed,
            mode_counts,
        };
        Self::validate_rack_invariants(&plan)?;
        Ok(plan)
    }

    pub fn validate_rack_invariants(plan: &MixerRackLayoutPlan) -> Result<(), LayoutError> {
        for strip in &plan.strips {
            let visible: Vec<&SectionPlacement> =
                strip.sections.iter().filter(|s| s.visible).collect();
            for sec in &visible {
                if !sec.rect.is_valid() {
                    return Err(LayoutError::InvalidSectionRect { kind: sec.kind });
                }
            }
            for i in 0..visible.len() {
                for j in (i + 1)..visible.len() {
                    if visible[i].rect.intersects(&visible[j].rect) {
                        return Err(LayoutError::SectionOverlapDetected {
                            first: visible[i].kind,
                            second: visible[j].kind,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn section_height(
        kind: StripSectionKind,
        mode: StripLayoutMode,
        input: &ChannelStripInput,
    ) -> f32 {
        let base = kind.base_height_px(mode);
        match kind {
            StripSectionKind::InsertRack => {
                let slot_bonus = (input.insert_slot_count.saturating_sub(4) as f32) * 8.0;
                base + slot_bonus.min(32.0)
            }
            StripSectionKind::SendMatrix => {
                let slot_bonus = (input.send_slot_count.saturating_sub(2) as f32) * 8.0;
                base + slot_bonus.min(24.0)
            }
            _ => base,
        }
    }

    fn sum_section_heights<I>(
        sections: I,
        mode: StripLayoutMode,
        gap_px: f32,
        input: &ChannelStripInput,
    ) -> f32
    where
        I: IntoIterator<Item = StripSectionKind>,
    {
        let mut total = 0.0;
        let mut count = 0usize;
        for kind in sections {
            total += Self::section_height(kind, mode, input);
            count += 1;
        }
        if count > 1 {
            total += gap_px * (count - 1) as f32;
        }
        total
    }
}

#[cfg(test)]
mod tests;
