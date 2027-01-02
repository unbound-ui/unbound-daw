use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(test)]
mod tests;

const BPS_SCALE: u32 = 10_000;
const MIN_CUSTOM_HZ: u16 = 15;
const MAX_CUSTOM_HZ: u16 = 480;
const MIN_STAGE_FLOOR_US: u32 = 100;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const CODEC_MAGIC: &str = "UNBOUND_DAW_UI_FRAME_PACING_SPEC_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramePacingError {
    InvalidRefreshRate {
        hz: u16,
    },
    InvalidVrrRange {
        min_hz: u16,
        max_hz: u16,
    },
    InsufficientUsableBudget {
        frame_interval_us: u32,
        safety_margin_us: u32,
    },
    InvalidBudgetShareSum {
        actual_bps: u32,
        expected_bps: u32,
    },
    StageBudgetBelowFloor {
        stage: &'static str,
        allocated_us: u32,
        floor_us: u32,
    },
    InvalidBpsValue {
        field: &'static str,
        value: u32,
    },
    InvalidViewportBounds {
        width: u32,
        height: u32,
    },
    InvalidCoalesceLimit {
        max_rect_count: usize,
    },
    InvalidWidgetIdentifier {
        widget_id: String,
    },
    DuplicateWidgetIdentifier {
        widget_id: String,
    },
    InvalidWidgetCost {
        widget_id: String,
        cost_us: u32,
    },
    InvalidWidgetInterval {
        widget_id: String,
        interval_us: u32,
    },
    InvalidBallisticsParam {
        field: &'static str,
        detail: String,
    },
    InvalidTelemetrySample {
        frame_index: u64,
        detail: String,
    },
    InvalidSelfHealingPolicy {
        field: &'static str,
        detail: String,
    },
    InvalidCodecFormat {
        line: usize,
        detail: String,
    },
    CodecChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for FramePacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRefreshRate { hz } => {
                write!(
                    f,
                    "刷新率配置非法：{}Hz 超出允许范围（{}Hz 至 {}Hz）",
                    hz, MIN_CUSTOM_HZ, MAX_CUSTOM_HZ
                )
            }
            Self::InvalidVrrRange { min_hz, max_hz } => {
                write!(
                    f,
                    "可变刷新率区间非法：下限 {}Hz 不得大于上限 {}Hz 且须在合法范围内",
                    min_hz, max_hz
                )
            }
            Self::InsufficientUsableBudget {
                frame_interval_us,
                safety_margin_us,
            } => {
                write!(
                    f,
                    "可用帧时间预算不足：单帧周期 {} 微秒扣除垂直同步安全余量 {} 微秒后不足以分配各阶段预算",
                    frame_interval_us, safety_margin_us
                )
            }
            Self::InvalidBudgetShareSum {
                actual_bps,
                expected_bps,
            } => {
                write!(
                    f,
                    "阶段预算占比总和非法：实际为 {} 万分比，必须严格等于 {} 万分比",
                    actual_bps, expected_bps
                )
            }
            Self::StageBudgetBelowFloor {
                stage,
                allocated_us,
                floor_us,
            } => {
                write!(
                    f,
                    "渲染阶段“{}”分配预算 {} 微秒低于最低保底要求 {} 微秒",
                    stage, allocated_us, floor_us
                )
            }
            Self::InvalidBpsValue { field, value } => {
                write!(
                    f,
                    "万分比参数“{}”数值非法：{} 超出 0 至 {} 范围",
                    field, value, BPS_SCALE
                )
            }
            Self::InvalidViewportBounds { width, height } => {
                write!(
                    f,
                    "视口尺寸非法：宽度 {} 与高度 {} 均必须大于零",
                    width, height
                )
            }
            Self::InvalidCoalesceLimit { max_rect_count } => {
                write!(f, "脏区矩形数量上限非法：{} 必须至少为 1", max_rect_count)
            }
            Self::InvalidWidgetIdentifier { widget_id } => {
                write!(f, "界面控件标识非法：“{}”不能为空或包含空白字符", widget_id)
            }
            Self::DuplicateWidgetIdentifier { widget_id } => {
                write!(f, "单帧重绘请求中存在重复的控件标识：“{}”", widget_id)
            }
            Self::InvalidWidgetCost { widget_id, cost_us } => {
                write!(
                    f,
                    "控件“{}”预估重绘耗时 {} 微秒非法，必须大于零",
                    widget_id, cost_us
                )
            }
            Self::InvalidWidgetInterval {
                widget_id,
                interval_us,
            } => {
                write!(
                    f,
                    "控件“{}”最小重绘间隔 {} 微秒非法，必须大于零",
                    widget_id, interval_us
                )
            }
            Self::InvalidBallisticsParam { field, detail } => {
                write!(f, "电平表弹道参数“{}”非法：{}", field, detail)
            }
            Self::InvalidTelemetrySample {
                frame_index,
                detail,
            } => {
                write!(f, "第 {} 帧遥测样本非法：{}", frame_index, detail)
            }
            Self::InvalidSelfHealingPolicy { field, detail } => {
                write!(f, "掉帧自愈策略参数“{}”非法：{}", field, detail)
            }
            Self::InvalidCodecFormat { line, detail } => {
                write!(f, "规范文本第 {} 行格式非法：{}", line, detail)
            }
            Self::CodecChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "规范文本完整性校验失败：期望摘要 {:016x}，实际计算摘要 {:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl std::error::Error for FramePacingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefreshProfile {
    Hz60,
    Hz120,
    Hz144,
    Hz240,
    CustomHz(u16),
}

impl RefreshProfile {
    pub fn target_hz(self) -> u16 {
        match self {
            Self::Hz60 => 60,
            Self::Hz120 => 120,
            Self::Hz144 => 144,
            Self::Hz240 => 240,
            Self::CustomHz(hz) => hz,
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        let hz = self.target_hz();
        if !(MIN_CUSTOM_HZ..=MAX_CUSTOM_HZ).contains(&hz) {
            return Err(FramePacingError::InvalidRefreshRate { hz });
        }
        Ok(())
    }

    pub fn frame_interval_us(self) -> Result<u32, FramePacingError> {
        self.validate()?;
        Ok(1_000_000 / u32::from(self.target_hz()))
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Hz60 => String::from("标准 60Hz"),
            Self::Hz120 => String::from("高刷 120Hz"),
            Self::Hz144 => String::from("高刷 144Hz"),
            Self::Hz240 => String::from("超高刷 240Hz"),
            Self::CustomHz(hz) => format!("自定义 {}Hz", hz),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VrrEnvelope {
    pub enabled: bool,
    pub min_hz: u16,
    pub max_hz: u16,
}

impl VrrEnvelope {
    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.min_hz < MIN_CUSTOM_HZ || self.max_hz > MAX_CUSTOM_HZ || self.min_hz > self.max_hz {
            return Err(FramePacingError::InvalidVrrRange {
                min_hz: self.min_hz,
                max_hz: self.max_hz,
            });
        }
        Ok(())
    }

    pub fn clamp_hz(self, requested_hz: u16) -> u16 {
        if !self.enabled {
            return requested_hz;
        }
        requested_hz.clamp(self.min_hz, self.max_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageBudgetSharesBps {
    pub input_and_transport_bps: u32,
    pub meter_redraw_bps: u32,
    pub spectrum_and_waveform_bps: u32,
    pub layout_and_chrome_bps: u32,
    pub gpu_submit_and_present_bps: u32,
}

impl StageBudgetSharesBps {
    pub fn preset_for_profile(profile: RefreshProfile) -> Self {
        match profile {
            RefreshProfile::Hz60 => Self {
                input_and_transport_bps: 1_400,
                meter_redraw_bps: 2_600,
                spectrum_and_waveform_bps: 2_500,
                layout_and_chrome_bps: 2_000,
                gpu_submit_and_present_bps: 1_500,
            },
            RefreshProfile::Hz120 => Self {
                input_and_transport_bps: 1_600,
                meter_redraw_bps: 2_900,
                spectrum_and_waveform_bps: 2_000,
                layout_and_chrome_bps: 1_800,
                gpu_submit_and_present_bps: 1_700,
            },
            RefreshProfile::Hz144 | RefreshProfile::Hz240 | RefreshProfile::CustomHz(_) => Self {
                input_and_transport_bps: 1_700,
                meter_redraw_bps: 3_000,
                spectrum_and_waveform_bps: 1_800,
                layout_and_chrome_bps: 1_700,
                gpu_submit_and_present_bps: 1_800,
            },
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        let total = self
            .input_and_transport_bps
            .saturating_add(self.meter_redraw_bps)
            .saturating_add(self.spectrum_and_waveform_bps)
            .saturating_add(self.layout_and_chrome_bps)
            .saturating_add(self.gpu_submit_and_present_bps);
        if total != BPS_SCALE {
            return Err(FramePacingError::InvalidBudgetShareSum {
                actual_bps: total,
                expected_bps: BPS_SCALE,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudgetPolicy {
    pub profile: RefreshProfile,
    pub vrr: VrrEnvelope,
    pub vblank_safety_margin_us: u32,
    pub audio_isolation_reserve_bps: u32,
    pub critical_meter_borrow_limit_bps: u32,
    pub shares: StageBudgetSharesBps,
}

impl FrameBudgetPolicy {
    pub fn preset(profile: RefreshProfile) -> Result<Self, FramePacingError> {
        profile.validate()?;
        let hz = profile.target_hz();
        let safety_margin_us = match hz {
            0..=60 => 1_500,
            61..=120 => 900,
            121..=144 => 750,
            _ => 500,
        };
        let policy = Self {
            profile,
            vrr: VrrEnvelope {
                enabled: hz >= 120,
                min_hz: 30,
                max_hz: hz.max(60),
            },
            vblank_safety_margin_us: safety_margin_us,
            audio_isolation_reserve_bps: 1_000,
            critical_meter_borrow_limit_bps: 3_500,
            shares: StageBudgetSharesBps::preset_for_profile(profile),
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), FramePacingError> {
        self.profile.validate()?;
        self.vrr.validate()?;
        self.shares.validate()?;
        if self.audio_isolation_reserve_bps > 4_000 {
            return Err(FramePacingError::InvalidBpsValue {
                field: "audio_isolation_reserve_bps",
                value: self.audio_isolation_reserve_bps,
            });
        }
        if self.critical_meter_borrow_limit_bps > BPS_SCALE {
            return Err(FramePacingError::InvalidBpsValue {
                field: "critical_meter_borrow_limit_bps",
                value: self.critical_meter_borrow_limit_bps,
            });
        }
        let _ = self.allocate_for_hz(self.profile.target_hz())?;
        Ok(())
    }

    pub fn allocate_for_hz(
        &self,
        effective_hz: u16,
    ) -> Result<FrameBudgetPartition, FramePacingError> {
        if !(MIN_CUSTOM_HZ..=MAX_CUSTOM_HZ).contains(&effective_hz) {
            return Err(FramePacingError::InvalidRefreshRate { hz: effective_hz });
        }
        let clamped_hz = self.vrr.clamp_hz(effective_hz);
        let frame_interval_us = 1_000_000 / u32::from(clamped_hz);
        if frame_interval_us
            <= self
                .vblank_safety_margin_us
                .saturating_add(MIN_STAGE_FLOOR_US * 5)
        {
            return Err(FramePacingError::InsufficientUsableBudget {
                frame_interval_us,
                safety_margin_us: self.vblank_safety_margin_us,
            });
        }
        let after_vblank = frame_interval_us - self.vblank_safety_margin_us;
        let audio_reserve_us = mul_bps(after_vblank, self.audio_isolation_reserve_bps);
        let usable_ui_us = after_vblank.saturating_sub(audio_reserve_us);
        if usable_ui_us < MIN_STAGE_FLOOR_US * 5 {
            return Err(FramePacingError::InsufficientUsableBudget {
                frame_interval_us,
                safety_margin_us: self
                    .vblank_safety_margin_us
                    .saturating_add(audio_reserve_us),
            });
        }
        let input_and_transport_us = mul_bps(usable_ui_us, self.shares.input_and_transport_bps);
        let meter_redraw_us = mul_bps(usable_ui_us, self.shares.meter_redraw_bps);
        let spectrum_and_waveform_us = mul_bps(usable_ui_us, self.shares.spectrum_and_waveform_bps);
        let layout_and_chrome_us = mul_bps(usable_ui_us, self.shares.layout_and_chrome_bps);
        let assigned = input_and_transport_us
            .saturating_add(meter_redraw_us)
            .saturating_add(spectrum_and_waveform_us)
            .saturating_add(layout_and_chrome_us);
        let gpu_submit_and_present_us = usable_ui_us.saturating_sub(assigned);

        let stages = [
            ("输入与走带", input_and_transport_us),
            ("电平表重绘", meter_redraw_us),
            ("频谱与波形", spectrum_and_waveform_us),
            ("布局与界面框架", layout_and_chrome_us),
            ("图形提交与呈现", gpu_submit_and_present_us),
        ];
        for (stage, allocated_us) in stages {
            if allocated_us < MIN_STAGE_FLOOR_US {
                return Err(FramePacingError::StageBudgetBelowFloor {
                    stage,
                    allocated_us,
                    floor_us: MIN_STAGE_FLOOR_US,
                });
            }
        }
        let critical_borrow_cap_us =
            mul_bps(layout_and_chrome_us, self.critical_meter_borrow_limit_bps);
        Ok(FrameBudgetPartition {
            effective_hz: clamped_hz,
            frame_interval_us,
            vblank_safety_margin_us: self.vblank_safety_margin_us,
            audio_isolation_reserve_us: audio_reserve_us,
            usable_ui_us,
            input_and_transport_us,
            meter_redraw_us,
            spectrum_and_waveform_us,
            layout_and_chrome_us,
            gpu_submit_and_present_us,
            critical_borrow_cap_us,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudgetPartition {
    pub effective_hz: u16,
    pub frame_interval_us: u32,
    pub vblank_safety_margin_us: u32,
    pub audio_isolation_reserve_us: u32,
    pub usable_ui_us: u32,
    pub input_and_transport_us: u32,
    pub meter_redraw_us: u32,
    pub spectrum_and_waveform_us: u32,
    pub layout_and_chrome_us: u32,
    pub gpu_submit_and_present_us: u32,
    pub critical_borrow_cap_us: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportBounds {
    pub width: u32,
    pub height: u32,
}

impl ViewportBounds {
    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.width == 0 || self.height == 0 {
            return Err(FramePacingError::InvalidViewportBounds {
                width: self.width,
                height: self.height,
            });
        }
        Ok(())
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DamageLayer {
    TransportOverlay,
    MeterStrip,
    SpectrumCanvas,
    TimelineArrangement,
    MixerChrome,
    FloatingPluginUi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DirtyRect {
    pub layer: DamageLayer,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl DirtyRect {
    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn clip_to_viewport(self, bounds: ViewportBounds) -> Option<Self> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let x0 = i64::from(self.x).max(0);
        let y0 = i64::from(self.y).max(0);
        let x1 = self.right().min(i64::from(bounds.width));
        let y1 = self.bottom().min(i64::from(bounds.height));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some(Self {
            layer: self.layer,
            x: x0 as i32,
            y: y0 as i32,
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
        })
    }

    pub fn union_with(self, other: Self) -> Self {
        let x0 = i64::from(self.x).min(i64::from(other.x));
        let y0 = i64::from(self.y).min(i64::from(other.y));
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        let layer = if self.layer <= other.layer {
            self.layer
        } else {
            other.layer
        };
        Self {
            layer,
            x: x0 as i32,
            y: y0 as i32,
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
        }
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        let x0 = i64::from(self.x).max(i64::from(other.x));
        let y0 = i64::from(self.y).max(i64::from(other.y));
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 <= x0 || y1 <= y0 {
            return 0;
        }
        (x1 - x0) as u64 * (y1 - y0) as u64
    }

    pub fn is_within_gap(self, other: Self, gap_px: u32) -> bool {
        let gap = i64::from(gap_px);
        let horiz_touch =
            i64::from(self.x) <= other.right() + gap && i64::from(other.x) <= self.right() + gap;
        let vert_touch =
            i64::from(self.y) <= other.bottom() + gap && i64::from(other.y) <= self.bottom() + gap;
        horiz_touch && vert_touch
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalescePolicy {
    pub merge_gap_px: u32,
    pub max_waste_bps: u32,
    pub max_rect_count: usize,
    pub full_redraw_threshold_bps: u32,
    pub cross_layer_merge: bool,
}

impl CoalescePolicy {
    pub fn standard() -> Self {
        Self {
            merge_gap_px: 8,
            max_waste_bps: 2_500,
            max_rect_count: 8,
            full_redraw_threshold_bps: 6_500,
            cross_layer_merge: false,
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.max_waste_bps > BPS_SCALE {
            return Err(FramePacingError::InvalidBpsValue {
                field: "max_waste_bps",
                value: self.max_waste_bps,
            });
        }
        if self.full_redraw_threshold_bps > BPS_SCALE {
            return Err(FramePacingError::InvalidBpsValue {
                field: "full_redraw_threshold_bps",
                value: self.full_redraw_threshold_bps,
            });
        }
        if self.max_rect_count == 0 {
            return Err(FramePacingError::InvalidCoalesceLimit {
                max_rect_count: self.max_rect_count,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescedDamagePlan {
    pub input_rect_count: usize,
    pub clipped_rect_count: usize,
    pub merged_rects: Vec<DirtyRect>,
    pub merge_operations: usize,
    pub promoted_full_redraw: bool,
    pub dirty_pixels: u64,
    pub viewport_pixels: u64,
    pub dirty_coverage_bps: u32,
    pub saved_pixels: u64,
}

pub fn coalesce_dirty_regions(
    bounds: ViewportBounds,
    policy: CoalescePolicy,
    rects: &[DirtyRect],
) -> Result<CoalescedDamagePlan, FramePacingError> {
    bounds.validate()?;
    policy.validate()?;
    let viewport_pixels = bounds.area();
    let mut clipped: Vec<DirtyRect> = rects
        .iter()
        .filter_map(|r| r.clip_to_viewport(bounds))
        .collect();
    let clipped_rect_count = clipped.len();
    clipped.sort();
    clipped.dedup();

    let mut merge_operations = 0usize;
    loop {
        let mut merged_any = false;
        let len = clipped.len();
        let mut best_pair: Option<(usize, usize, u64)> = None;
        for i in 0..len {
            for j in (i + 1)..len {
                let a = clipped[i];
                let b = clipped[j];
                if !policy.cross_layer_merge && a.layer != b.layer {
                    continue;
                }
                let union = a.union_with(b);
                let combined_unique = a
                    .area()
                    .saturating_add(b.area())
                    .saturating_sub(a.intersection_area(b));
                let union_area = union.area();
                let waste = union_area.saturating_sub(combined_unique);
                let waste_bps = if union_area == 0 {
                    0
                } else {
                    ((waste * u64::from(BPS_SCALE)) / union_area) as u32
                };
                let touching = a.is_within_gap(b, policy.merge_gap_px);
                if (touching && waste_bps <= policy.max_waste_bps) || waste == 0 {
                    match best_pair {
                        None => best_pair = Some((i, j, waste)),
                        Some((_, _, prev_waste)) if waste < prev_waste => {
                            best_pair = Some((i, j, waste));
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some((i, j, _)) = best_pair {
            let merged = clipped[i].union_with(clipped[j]);
            clipped.remove(j);
            clipped[i] = merged;
            clipped.sort();
            merge_operations += 1;
            merged_any = true;
        }
        if !merged_any {
            break;
        }
    }

    while clipped.len() > policy.max_rect_count {
        let len = clipped.len();
        let mut best_pair: Option<(usize, usize, u64)> = None;
        for i in 0..len {
            for j in (i + 1)..len {
                let a = clipped[i];
                let b = clipped[j];
                let union = a.union_with(b);
                let combined_unique = a
                    .area()
                    .saturating_add(b.area())
                    .saturating_sub(a.intersection_area(b));
                let waste = union.area().saturating_sub(combined_unique);
                match best_pair {
                    None => best_pair = Some((i, j, waste)),
                    Some((_, _, prev_waste)) if waste < prev_waste => {
                        best_pair = Some((i, j, waste));
                    }
                    _ => {}
                }
            }
        }
        if let Some((i, j, _)) = best_pair {
            let merged = clipped[i].union_with(clipped[j]);
            clipped.remove(j);
            clipped[i] = merged;
            clipped.sort();
            merge_operations += 1;
        } else {
            break;
        }
    }

    let raw_dirty_pixels: u64 = clipped.iter().map(|r| r.area()).sum();
    let dirty_pixels = raw_dirty_pixels.min(viewport_pixels);
    let dirty_coverage_bps = ((dirty_pixels * u64::from(BPS_SCALE)) / viewport_pixels) as u32;
    let promoted_full_redraw =
        !clipped.is_empty() && dirty_coverage_bps >= policy.full_redraw_threshold_bps;

    let (final_rects, final_dirty_pixels, final_coverage_bps) = if promoted_full_redraw {
        let full = DirtyRect {
            layer: DamageLayer::MixerChrome,
            x: 0,
            y: 0,
            width: bounds.width,
            height: bounds.height,
        };
        (vec![full], viewport_pixels, BPS_SCALE)
    } else {
        (clipped, dirty_pixels, dirty_coverage_bps)
    };

    let saved_pixels = viewport_pixels.saturating_sub(final_dirty_pixels);
    Ok(CoalescedDamagePlan {
        input_rect_count: rects.len(),
        clipped_rect_count,
        merged_rects: final_rects,
        merge_operations,
        promoted_full_redraw,
        dirty_pixels: final_dirty_pixels,
        viewport_pixels,
        dirty_coverage_bps: final_coverage_bps,
        saved_pixels,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VisualWidgetKind {
    MasterPeakClipMeter,
    ChannelPeakMeter,
    ChannelRmsMeter,
    LoudnessLufsMeter,
    PhaseCorrelationMeter,
    RealTimeSpectrumAnalyzer,
    OscilloscopeView,
    WaveformScrollView,
    AutomationOverlay,
}

impl VisualWidgetKind {
    pub fn default_priority(self) -> WidgetPriorityClass {
        match self {
            Self::MasterPeakClipMeter => WidgetPriorityClass::Critical,
            Self::ChannelPeakMeter | Self::WaveformScrollView => WidgetPriorityClass::High,
            Self::ChannelRmsMeter | Self::LoudnessLufsMeter | Self::AutomationOverlay => {
                WidgetPriorityClass::Normal
            }
            Self::PhaseCorrelationMeter
            | Self::RealTimeSpectrumAnalyzer
            | Self::OscilloscopeView => WidgetPriorityClass::Low,
        }
    }

    pub fn is_meter_family(self) -> bool {
        matches!(
            self,
            Self::MasterPeakClipMeter
                | Self::ChannelPeakMeter
                | Self::ChannelRmsMeter
                | Self::LoudnessLufsMeter
                | Self::PhaseCorrelationMeter
        )
    }

    pub fn is_spectrum_family(self) -> bool {
        matches!(
            self,
            Self::RealTimeSpectrumAnalyzer
                | Self::OscilloscopeView
                | Self::WaveformScrollView
                | Self::AutomationOverlay
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidgetPriorityClass {
    Critical,
    High,
    Normal,
    Low,
    Background,
}

impl WidgetPriorityClass {
    pub fn boost_one_level(self) -> Self {
        match self {
            Self::Critical => Self::Critical,
            Self::High => Self::Critical,
            Self::Normal => Self::High,
            Self::Low => Self::Normal,
            Self::Background => Self::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetVisibility {
    Visible,
    Occluded,
    Offscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterBallisticsSpec {
    pub peak_release_db_per_sec_milli: u32,
    pub peak_hold_ms: u32,
    pub rms_window_ms: u32,
    pub clip_threshold_db_milli: i32,
    pub visual_deadband_db_milli: u32,
}

impl MeterBallisticsSpec {
    pub fn broadcast_standard() -> Self {
        Self {
            peak_release_db_per_sec_milli: 20_000,
            peak_hold_ms: 1_500,
            rms_window_ms: 300,
            clip_threshold_db_milli: -100,
            visual_deadband_db_milli: 150,
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.peak_release_db_per_sec_milli == 0 {
            return Err(FramePacingError::InvalidBallisticsParam {
                field: "peak_release_db_per_sec_milli",
                detail: String::from("峰值回落速率必须大于零"),
            });
        }
        if self.rms_window_ms == 0 {
            return Err(FramePacingError::InvalidBallisticsParam {
                field: "rms_window_ms",
                detail: String::from("均方根积分窗口时长必须大于零"),
            });
        }
        if self.visual_deadband_db_milli == 0 {
            return Err(FramePacingError::InvalidBallisticsParam {
                field: "visual_deadband_db_milli",
                detail: String::from("视觉重绘死区阈值必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterBallisticsState {
    pub displayed_peak_db_milli: i32,
    pub held_peak_db_milli: i32,
    pub hold_remaining_ms: u32,
    pub displayed_rms_db_milli: i32,
    pub clip_latched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterBallisticsUpdate {
    pub next_state: MeterBallisticsState,
    pub redraw_required: bool,
    pub visual_delta_score: u32,
}

pub fn evaluate_meter_ballistics(
    spec: MeterBallisticsSpec,
    prev: MeterBallisticsState,
    measured_peak_db_milli: i32,
    measured_rms_db_milli: i32,
    dt_ms: u32,
) -> Result<MeterBallisticsUpdate, FramePacingError> {
    spec.validate()?;
    let decay_milli =
        ((u64::from(spec.peak_release_db_per_sec_milli) * u64::from(dt_ms)) / 1_000) as i32;
    let decayed_peak = prev.displayed_peak_db_milli.saturating_sub(decay_milli);
    let next_peak = measured_peak_db_milli.max(decayed_peak);

    let (next_held_peak, next_hold_remaining) = if next_peak >= prev.held_peak_db_milli {
        (next_peak, spec.peak_hold_ms)
    } else if prev.hold_remaining_ms > dt_ms {
        (prev.held_peak_db_milli, prev.hold_remaining_ms - dt_ms)
    } else {
        let post_hold_decay = prev.held_peak_db_milli.saturating_sub(decay_milli);
        (next_peak.max(post_hold_decay), 0)
    };

    let alpha_num = u64::from(dt_ms).min(u64::from(spec.rms_window_ms));
    let alpha_den = u64::from(spec.rms_window_ms);
    let rms_diff = i64::from(measured_rms_db_milli) - i64::from(prev.displayed_rms_db_milli);
    let rms_step = (rms_diff * alpha_num as i64) / alpha_den as i64;
    let next_rms = prev.displayed_rms_db_milli.saturating_add(rms_step as i32);

    let clip_latched = prev.clip_latched || measured_peak_db_milli >= spec.clip_threshold_db_milli;
    let peak_delta = next_peak.abs_diff(prev.displayed_peak_db_milli);
    let hold_delta = next_held_peak.abs_diff(prev.held_peak_db_milli);
    let rms_delta = next_rms.abs_diff(prev.displayed_rms_db_milli);
    let max_delta = peak_delta.max(hold_delta).max(rms_delta);
    let clip_changed = clip_latched != prev.clip_latched;
    let redraw_required = clip_changed || max_delta >= spec.visual_deadband_db_milli;
    let visual_delta_score = if clip_changed {
        BPS_SCALE
    } else {
        ((u64::from(max_delta) * 2_500) / u64::from(spec.visual_deadband_db_milli))
            .min(u64::from(BPS_SCALE)) as u32
    };

    Ok(MeterBallisticsUpdate {
        next_state: MeterBallisticsState {
            displayed_peak_db_milli: next_peak,
            held_peak_db_milli: next_held_peak,
            hold_remaining_ms: next_hold_remaining,
            displayed_rms_db_milli: next_rms,
            clip_latched,
        },
        redraw_required,
        visual_delta_score,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetRedrawRequest {
    pub widget_id: String,
    pub kind: VisualWidgetKind,
    pub priority: WidgetPriorityClass,
    pub visibility: WidgetVisibility,
    pub estimated_cost_us: u32,
    pub min_interval_us: u32,
    pub elapsed_since_last_draw_us: u32,
    pub starvation_frames: u16,
    pub max_starvation_frames: u16,
    pub visual_delta_score: u32,
    pub clip_active: bool,
    pub force_redraw: bool,
    pub dirty_rect: DirtyRect,
}

impl WidgetRedrawRequest {
    pub fn validate(&self) -> Result<(), FramePacingError> {
        if self.widget_id.is_empty() || self.widget_id.chars().any(char::is_whitespace) {
            return Err(FramePacingError::InvalidWidgetIdentifier {
                widget_id: self.widget_id.clone(),
            });
        }
        if self.estimated_cost_us == 0 {
            return Err(FramePacingError::InvalidWidgetCost {
                widget_id: self.widget_id.clone(),
                cost_us: self.estimated_cost_us,
            });
        }
        if self.min_interval_us == 0 {
            return Err(FramePacingError::InvalidWidgetInterval {
                widget_id: self.widget_id.clone(),
                interval_us: self.min_interval_us,
            });
        }
        if self.visual_delta_score > BPS_SCALE {
            return Err(FramePacingError::InvalidBpsValue {
                field: "visual_delta_score",
                value: self.visual_delta_score,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleAction {
    DrawNormalBudget,
    DrawBorrowedBudget,
    SkippedInvisible,
    ThrottledByCadence,
    ThrottledByPowerPolicy,
    DeferredBudgetExhausted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledWidgetDecision {
    pub widget_id: String,
    pub kind: VisualWidgetKind,
    pub effective_priority: WidgetPriorityClass,
    pub starvation_boosted: bool,
    pub action: ScheduleAction,
    pub allocated_us: u32,
    pub next_starvation_frames: u16,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFocusState {
    ForegroundActive,
    ForegroundIdle,
    BackgroundVisible,
    MinimizedOrHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSourceState {
    AcMains,
    BatteryNormal,
    BatterySaver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalPressureLevel {
    Nominal,
    Fair,
    Serious,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironmentContext {
    pub focus: WindowFocusState,
    pub power: PowerSourceState,
    pub thermal: ThermalPressureLevel,
    pub transport_playing: bool,
    pub transport_recording: bool,
    pub idle_elapsed_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottlePolicy {
    pub idle_timeout_ms: u32,
    pub idle_target_hz: u16,
    pub background_visible_hz: u16,
    pub minimized_hz: u16,
    pub battery_saver_cap_hz: u16,
    pub thermal_fair_cap_hz: u16,
    pub thermal_serious_cap_hz: u16,
    pub thermal_critical_cap_hz: u16,
    pub preserve_critical_meters_while_recording: bool,
}

impl ThrottlePolicy {
    pub fn balanced() -> Self {
        Self {
            idle_timeout_ms: 8_000,
            idle_target_hz: 60,
            background_visible_hz: 30,
            minimized_hz: 15,
            battery_saver_cap_hz: 60,
            thermal_fair_cap_hz: 90,
            thermal_serious_cap_hz: 60,
            thermal_critical_cap_hz: 30,
            preserve_critical_meters_while_recording: true,
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        let caps = [
            self.idle_target_hz,
            self.background_visible_hz,
            self.minimized_hz,
            self.battery_saver_cap_hz,
            self.thermal_fair_cap_hz,
            self.thermal_serious_cap_hz,
            self.thermal_critical_cap_hz,
        ];
        for hz in caps {
            if !(MIN_CUSTOM_HZ..=MAX_CUSTOM_HZ).contains(&hz) {
                return Err(FramePacingError::InvalidRefreshRate { hz });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationTier {
    Tier0FullNative,
    Tier1ThrottleSpectrum,
    Tier2HalfRateMeters,
    Tier3Conservative60Hz,
    Tier4EmergencyMinimal,
}

impl DegradationTier {
    pub fn step_down(self) -> Self {
        match self {
            Self::Tier0FullNative => Self::Tier1ThrottleSpectrum,
            Self::Tier1ThrottleSpectrum => Self::Tier2HalfRateMeters,
            Self::Tier2HalfRateMeters => Self::Tier3Conservative60Hz,
            Self::Tier3Conservative60Hz => Self::Tier4EmergencyMinimal,
            Self::Tier4EmergencyMinimal => Self::Tier4EmergencyMinimal,
        }
    }

    pub fn step_up(self) -> Self {
        match self {
            Self::Tier0FullNative => Self::Tier0FullNative,
            Self::Tier1ThrottleSpectrum => Self::Tier0FullNative,
            Self::Tier2HalfRateMeters => Self::Tier1ThrottleSpectrum,
            Self::Tier3Conservative60Hz => Self::Tier2HalfRateMeters,
            Self::Tier4EmergencyMinimal => Self::Tier3Conservative60Hz,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Tier0FullNative => "零级全速原生",
            Self::Tier1ThrottleSpectrum => "一级频谱降频",
            Self::Tier2HalfRateMeters => "二级电平表半速",
            Self::Tier3Conservative60Hz => "三级保守六十赫兹",
            Self::Tier4EmergencyMinimal => "四级应急极简",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleDecision {
    pub effective_hz: u16,
    pub meter_cadence_divisor: u8,
    pub spectrum_cadence_divisor: u8,
    pub suspend_spectrum_widgets: bool,
    pub suspend_background_widgets: bool,
    pub recording_meter_guard_active: bool,
    pub summary_zh: String,
}

pub fn evaluate_throttle_decision(
    base_profile: RefreshProfile,
    policy: ThrottlePolicy,
    env: EnvironmentContext,
    degradation_tier: DegradationTier,
) -> Result<ThrottleDecision, FramePacingError> {
    base_profile.validate()?;
    policy.validate()?;

    let mut target_hz = base_profile.target_hz();
    let mut meter_divisor = 1u8;
    let mut spectrum_divisor = 1u8;
    let mut suspend_spectrum = false;
    let mut suspend_background = false;
    let mut reasons: Vec<&'static str> = Vec::new();

    match env.focus {
        WindowFocusState::ForegroundActive => {
            if !env.transport_playing
                && !env.transport_recording
                && env.idle_elapsed_ms >= policy.idle_timeout_ms
            {
                target_hz = target_hz.min(policy.idle_target_hz);
                spectrum_divisor = spectrum_divisor.max(2);
                reasons.push("前台静止空闲降频");
            }
        }
        WindowFocusState::ForegroundIdle => {
            target_hz = target_hz.min(policy.idle_target_hz);
            spectrum_divisor = spectrum_divisor.max(2);
            reasons.push("前台空闲节能降频");
        }
        WindowFocusState::BackgroundVisible => {
            target_hz = target_hz.min(policy.background_visible_hz);
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(4);
            suspend_background = true;
            reasons.push("后台可见窗口节流");
        }
        WindowFocusState::MinimizedOrHidden => {
            target_hz = target_hz.min(policy.minimized_hz);
            meter_divisor = meter_divisor.max(4);
            spectrum_divisor = spectrum_divisor.max(8);
            suspend_spectrum = true;
            suspend_background = true;
            reasons.push("窗口最小化或隐藏深度节能");
        }
    }

    if env.power == PowerSourceState::BatterySaver {
        target_hz = target_hz.min(policy.battery_saver_cap_hz);
        spectrum_divisor = spectrum_divisor.max(2);
        reasons.push("电池省电模式限频");
    }

    match env.thermal {
        ThermalPressureLevel::Nominal => {}
        ThermalPressureLevel::Fair => {
            target_hz = target_hz.min(policy.thermal_fair_cap_hz);
            spectrum_divisor = spectrum_divisor.max(2);
            reasons.push("轻度热压力节流");
        }
        ThermalPressureLevel::Serious => {
            target_hz = target_hz.min(policy.thermal_serious_cap_hz);
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(4);
            suspend_background = true;
            reasons.push("严重热压力降频");
        }
        ThermalPressureLevel::Critical => {
            target_hz = target_hz.min(policy.thermal_critical_cap_hz);
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(8);
            suspend_spectrum = true;
            suspend_background = true;
            reasons.push("临界热压力保底节流");
        }
    }

    match degradation_tier {
        DegradationTier::Tier0FullNative => {}
        DegradationTier::Tier1ThrottleSpectrum => {
            spectrum_divisor = spectrum_divisor.max(2);
            reasons.push("掉帧自愈一级频谱降频");
        }
        DegradationTier::Tier2HalfRateMeters => {
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(4);
            suspend_background = true;
            reasons.push("掉帧自愈二级电平表半速");
        }
        DegradationTier::Tier3Conservative60Hz => {
            target_hz = target_hz.min(60);
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(4);
            suspend_spectrum = true;
            suspend_background = true;
            reasons.push("掉帧自愈三级保守六十赫兹");
        }
        DegradationTier::Tier4EmergencyMinimal => {
            target_hz = target_hz.min(30);
            meter_divisor = meter_divisor.max(2);
            spectrum_divisor = spectrum_divisor.max(8);
            suspend_spectrum = true;
            suspend_background = true;
            reasons.push("掉帧自愈四级应急极简");
        }
    }

    let recording_meter_guard_active = policy.preserve_critical_meters_while_recording
        && env.transport_recording
        && matches!(
            env.focus,
            WindowFocusState::ForegroundActive | WindowFocusState::ForegroundIdle
        );
    if recording_meter_guard_active {
        meter_divisor = 1;
        target_hz = target_hz.max(60.min(base_profile.target_hz()));
        reasons.push("录音武装关键电平表护航");
    }

    let summary_zh = if reasons.is_empty() {
        format!("维持原生 {}Hz 全速渲染", target_hz)
    } else {
        format!("目标 {}Hz（{}）", target_hz, reasons.join("、"))
    };

    Ok(ThrottleDecision {
        effective_hz: target_hz,
        meter_cadence_divisor: meter_divisor,
        spectrum_cadence_divisor: spectrum_divisor,
        suspend_spectrum_widgets: suspend_spectrum,
        suspend_background_widgets: suspend_background,
        recording_meter_guard_active,
        summary_zh,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSchedulePlan {
    pub partition: FrameBudgetPartition,
    pub throttle: ThrottleDecision,
    pub decisions: Vec<ScheduledWidgetDecision>,
    pub damage_plan: CoalescedDamagePlan,
    pub meter_budget_used_us: u32,
    pub spectrum_budget_used_us: u32,
    pub borrowed_budget_used_us: u32,
    pub drawn_count: usize,
    pub deferred_count: usize,
    pub throttled_count: usize,
    pub skipped_count: usize,
}

pub fn schedule_frame_redraws(
    budget_policy: &FrameBudgetPolicy,
    throttle_policy: ThrottlePolicy,
    coalesce_policy: CoalescePolicy,
    bounds: ViewportBounds,
    env: EnvironmentContext,
    degradation_tier: DegradationTier,
    requests: &[WidgetRedrawRequest],
) -> Result<FrameSchedulePlan, FramePacingError> {
    budget_policy.validate()?;
    throttle_policy.validate()?;
    coalesce_policy.validate()?;
    bounds.validate()?;

    let mut seen_ids = BTreeSet::new();
    for req in requests {
        req.validate()?;
        if !seen_ids.insert(req.widget_id.as_str()) {
            return Err(FramePacingError::DuplicateWidgetIdentifier {
                widget_id: req.widget_id.clone(),
            });
        }
    }

    let throttle = evaluate_throttle_decision(
        budget_policy.profile,
        throttle_policy,
        env,
        degradation_tier,
    )?;
    let partition = budget_policy.allocate_for_hz(throttle.effective_hz)?;

    let mut immediate_decisions: BTreeMap<String, ScheduledWidgetDecision> = BTreeMap::new();
    let mut candidates: Vec<(WidgetPriorityClass, bool, &WidgetRedrawRequest)> = Vec::new();

    for req in requests {
        if req.visibility != WidgetVisibility::Visible {
            immediate_decisions.insert(
                req.widget_id.clone(),
                ScheduledWidgetDecision {
                    widget_id: req.widget_id.clone(),
                    kind: req.kind,
                    effective_priority: req.priority,
                    starvation_boosted: false,
                    action: ScheduleAction::SkippedInvisible,
                    allocated_us: 0,
                    next_starvation_frames: 0,
                    reason_zh: String::from("控件被遮挡或位于视口外，跳过重绘"),
                },
            );
            continue;
        }

        if throttle.suspend_spectrum_widgets && req.kind.is_spectrum_family() && !req.force_redraw {
            immediate_decisions.insert(
                req.widget_id.clone(),
                ScheduledWidgetDecision {
                    widget_id: req.widget_id.clone(),
                    kind: req.kind,
                    effective_priority: req.priority,
                    starvation_boosted: false,
                    action: ScheduleAction::ThrottledByPowerPolicy,
                    allocated_us: 0,
                    next_starvation_frames: req.starvation_frames.saturating_add(1),
                    reason_zh: String::from("受当前节能或降级策略限制，频谱类控件暂停重绘"),
                },
            );
            continue;
        }

        if throttle.suspend_background_widgets
            && req.priority == WidgetPriorityClass::Background
            && !req.force_redraw
        {
            immediate_decisions.insert(
                req.widget_id.clone(),
                ScheduledWidgetDecision {
                    widget_id: req.widget_id.clone(),
                    kind: req.kind,
                    effective_priority: req.priority,
                    starvation_boosted: false,
                    action: ScheduleAction::ThrottledByPowerPolicy,
                    allocated_us: 0,
                    next_starvation_frames: req.starvation_frames.saturating_add(1),
                    reason_zh: String::from("受后台或降级策略限制，背景优先级控件暂停重绘"),
                },
            );
            continue;
        }

        let divisor = if req.kind.is_meter_family() {
            if req.priority == WidgetPriorityClass::Critical
                && throttle.recording_meter_guard_active
            {
                1u32
            } else {
                u32::from(throttle.meter_cadence_divisor)
            }
        } else {
            u32::from(throttle.spectrum_cadence_divisor)
        };
        let effective_interval = req.min_interval_us.saturating_mul(divisor);
        if !req.clip_active
            && !req.force_redraw
            && req.elapsed_since_last_draw_us < effective_interval
        {
            immediate_decisions.insert(
                req.widget_id.clone(),
                ScheduledWidgetDecision {
                    widget_id: req.widget_id.clone(),
                    kind: req.kind,
                    effective_priority: req.priority,
                    starvation_boosted: false,
                    action: ScheduleAction::ThrottledByCadence,
                    allocated_us: 0,
                    next_starvation_frames: req.starvation_frames,
                    reason_zh: format!(
                        "距上次重绘仅 {} 微秒，未达节流间隔 {} 微秒",
                        req.elapsed_since_last_draw_us, effective_interval
                    ),
                },
            );
            continue;
        }

        let starvation_boosted =
            req.max_starvation_frames > 0 && req.starvation_frames >= req.max_starvation_frames;
        let effective_priority = if starvation_boosted {
            req.priority.boost_one_level()
        } else {
            req.priority
        };
        candidates.push((effective_priority, starvation_boosted, req));
    }

    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.clip_active.cmp(&a.2.clip_active))
            .then_with(|| b.2.visual_delta_score.cmp(&a.2.visual_delta_score))
            .then_with(|| a.2.estimated_cost_us.cmp(&b.2.estimated_cost_us))
            .then_with(|| a.2.widget_id.cmp(&b.2.widget_id))
    });

    let mut meter_remaining = partition.meter_redraw_us;
    let mut spectrum_remaining = partition.spectrum_and_waveform_us;
    let mut borrow_remaining = partition.critical_borrow_cap_us;
    let mut drawn_rects: Vec<DirtyRect> = Vec::new();

    for (effective_priority, starvation_boosted, req) in candidates {
        let is_meter = req.kind.is_meter_family();
        let cost = req.estimated_cost_us;

        let (action, allocated_us, reason_zh) = if is_meter {
            if cost <= meter_remaining {
                meter_remaining -= cost;
                (
                    ScheduleAction::DrawNormalBudget,
                    cost,
                    String::from("在电平表常规预算内完成调度"),
                )
            } else if effective_priority == WidgetPriorityClass::Critical
                && cost <= meter_remaining.saturating_add(borrow_remaining)
            {
                let borrow_needed = cost - meter_remaining;
                meter_remaining = 0;
                borrow_remaining -= borrow_needed;
                (
                    ScheduleAction::DrawBorrowedBudget,
                    cost,
                    format!("关键电平表借用布局预留预算 {} 微秒完成调度", borrow_needed),
                )
            } else {
                (
                    ScheduleAction::DeferredBudgetExhausted,
                    0,
                    format!(
                        "电平表剩余预算 {} 微秒不足以容纳耗时 {} 微秒，延后至后续帧",
                        meter_remaining, cost
                    ),
                )
            }
        } else if cost <= spectrum_remaining {
            spectrum_remaining -= cost;
            (
                ScheduleAction::DrawNormalBudget,
                cost,
                String::from("在频谱与波形常规预算内完成调度"),
            )
        } else {
            (
                ScheduleAction::DeferredBudgetExhausted,
                0,
                format!(
                    "频谱与波形剩余预算 {} 微秒不足以容纳耗时 {} 微秒，延后至后续帧",
                    spectrum_remaining, cost
                ),
            )
        };

        let next_starvation = match action {
            ScheduleAction::DrawNormalBudget | ScheduleAction::DrawBorrowedBudget => {
                drawn_rects.push(req.dirty_rect);
                0
            }
            _ => req.starvation_frames.saturating_add(1),
        };

        immediate_decisions.insert(
            req.widget_id.clone(),
            ScheduledWidgetDecision {
                widget_id: req.widget_id.clone(),
                kind: req.kind,
                effective_priority,
                starvation_boosted,
                action,
                allocated_us,
                next_starvation_frames: next_starvation,
                reason_zh,
            },
        );
    }

    let damage_plan = coalesce_dirty_regions(bounds, coalesce_policy, &drawn_rects)?;
    let decisions: Vec<ScheduledWidgetDecision> = immediate_decisions.into_values().collect();
    let mut drawn_count = 0usize;
    let mut deferred_count = 0usize;
    let mut throttled_count = 0usize;
    let mut skipped_count = 0usize;
    for d in &decisions {
        match d.action {
            ScheduleAction::DrawNormalBudget | ScheduleAction::DrawBorrowedBudget => {
                drawn_count += 1;
            }
            ScheduleAction::DeferredBudgetExhausted => deferred_count += 1,
            ScheduleAction::ThrottledByCadence | ScheduleAction::ThrottledByPowerPolicy => {
                throttled_count += 1;
            }
            ScheduleAction::SkippedInvisible => skipped_count += 1,
        }
    }

    Ok(FrameSchedulePlan {
        partition,
        throttle,
        decisions,
        damage_plan,
        meter_budget_used_us: partition.meter_redraw_us - meter_remaining,
        spectrum_budget_used_us: partition.spectrum_and_waveform_us - spectrum_remaining,
        borrowed_budget_used_us: partition.critical_borrow_cap_us - borrow_remaining,
        drawn_count,
        deferred_count,
        throttled_count,
        skipped_count,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTelemetrySample {
    pub frame_index: u64,
    pub target_interval_us: u32,
    pub cpu_draw_us: u32,
    pub gpu_present_us: u32,
    pub actual_frame_us: u32,
}

impl FrameTelemetrySample {
    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.target_interval_us == 0 {
            return Err(FramePacingError::InvalidTelemetrySample {
                frame_index: self.frame_index,
                detail: String::from("目标帧周期不能为零"),
            });
        }
        if self.actual_frame_us == 0 {
            return Err(FramePacingError::InvalidTelemetrySample {
                frame_index: self.frame_index,
                detail: String::from("实际帧耗时不能为零"),
            });
        }
        Ok(())
    }

    pub fn is_dropped(self) -> bool {
        self.actual_frame_us > self.target_interval_us
    }

    pub fn utilization_bps(self) -> u32 {
        let work_us = self
            .cpu_draw_us
            .max(self.gpu_present_us)
            .max(self.actual_frame_us);
        ((u64::from(work_us) * u64::from(BPS_SCALE)) / u64::from(self.target_interval_us))
            .min(u64::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelfHealingPolicy {
    pub window_size: usize,
    pub escalate_consecutive_drops: u16,
    pub escalate_drop_rate_bps: u32,
    pub escalate_p95_utilization_bps: u32,
    pub recover_stable_frames: u16,
    pub recover_p95_utilization_bps: u32,
    pub cooldown_frames: u16,
}

impl SelfHealingPolicy {
    pub fn standard() -> Self {
        Self {
            window_size: 30,
            escalate_consecutive_drops: 3,
            escalate_drop_rate_bps: 1_500,
            escalate_p95_utilization_bps: 9_500,
            recover_stable_frames: 20,
            recover_p95_utilization_bps: 7_500,
            cooldown_frames: 10,
        }
    }

    pub fn validate(self) -> Result<(), FramePacingError> {
        if self.window_size < 4 {
            return Err(FramePacingError::InvalidSelfHealingPolicy {
                field: "window_size",
                detail: String::from("滑动统计窗口长度至少为 4 帧"),
            });
        }
        if self.escalate_consecutive_drops == 0 {
            return Err(FramePacingError::InvalidSelfHealingPolicy {
                field: "escalate_consecutive_drops",
                detail: String::from("连续掉帧降级阈值必须大于零"),
            });
        }
        if self.escalate_drop_rate_bps == 0 || self.escalate_drop_rate_bps > BPS_SCALE {
            return Err(FramePacingError::InvalidSelfHealingPolicy {
                field: "escalate_drop_rate_bps",
                detail: String::from("窗口掉帧率降级阈值必须在 1 至 10000 万分比之间"),
            });
        }
        if self.recover_stable_frames == 0 {
            return Err(FramePacingError::InvalidSelfHealingPolicy {
                field: "recover_stable_frames",
                detail: String::from("自愈恢复所需连续稳定帧数必须大于零"),
            });
        }
        if self.recover_p95_utilization_bps >= self.escalate_p95_utilization_bps {
            return Err(FramePacingError::InvalidSelfHealingPolicy {
                field: "recover_p95_utilization_bps",
                detail: String::from("恢复负载阈值必须严格低于降级负载阈值以避免震荡"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacingHealthState {
    Healthy,
    Pressured,
    Degraded,
    Recovering,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingAuditEvent {
    pub frame_index: u64,
    pub previous_tier: DegradationTier,
    pub next_tier: DegradationTier,
    pub drop_rate_bps: u32,
    pub p95_utilization_bps: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingTickOutcome {
    pub frame_index: u64,
    pub health: PacingHealthState,
    pub current_tier: DegradationTier,
    pub tier_changed: bool,
    pub consecutive_drops: u16,
    pub consecutive_stable: u16,
    pub window_drop_rate_bps: u32,
    pub p95_utilization_bps: u32,
    pub transition_reason_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FramePacingController {
    policy: SelfHealingPolicy,
    window: VecDeque<FrameTelemetrySample>,
    current_tier: DegradationTier,
    consecutive_drops: u16,
    consecutive_stable: u16,
    cooldown_remaining: u16,
    last_frame_index: Option<u64>,
    audit_log: BTreeMap<u64, PacingAuditEvent>,
}

impl FramePacingController {
    pub fn new(policy: SelfHealingPolicy) -> Result<Self, FramePacingError> {
        policy.validate()?;
        Ok(Self {
            policy,
            window: VecDeque::with_capacity(policy.window_size),
            current_tier: DegradationTier::Tier0FullNative,
            consecutive_drops: 0,
            consecutive_stable: 0,
            cooldown_remaining: 0,
            last_frame_index: None,
            audit_log: BTreeMap::new(),
        })
    }

    pub fn current_tier(&self) -> DegradationTier {
        self.current_tier
    }

    pub fn audit_log(&self) -> &BTreeMap<u64, PacingAuditEvent> {
        &self.audit_log
    }

    pub fn ingest_sample(
        &mut self,
        sample: FrameTelemetrySample,
    ) -> Result<PacingTickOutcome, FramePacingError> {
        sample.validate()?;
        if let Some(prev_idx) = self.last_frame_index {
            if sample.frame_index <= prev_idx {
                return Err(FramePacingError::InvalidTelemetrySample {
                    frame_index: sample.frame_index,
                    detail: format!("帧序号必须严格递增，上一帧序号为 {}", prev_idx),
                });
            }
        }
        self.last_frame_index = Some(sample.frame_index);

        if self.window.len() == self.policy.window_size {
            self.window.pop_front();
        }
        self.window.push_back(sample);

        if sample.is_dropped() {
            self.consecutive_drops = self.consecutive_drops.saturating_add(1);
            self.consecutive_stable = 0;
        } else {
            self.consecutive_drops = 0;
            self.consecutive_stable = self.consecutive_stable.saturating_add(1);
        }

        if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
        }

        let dropped_in_window = self.window.iter().filter(|s| s.is_dropped()).count();
        let window_drop_rate_bps =
            ((dropped_in_window as u64 * u64::from(BPS_SCALE)) / self.window.len() as u64) as u32;
        let p95_utilization_bps = compute_p95_utilization_bps(&self.window);

        let previous_tier = self.current_tier;
        let mut transition_reason_zh: Option<String> = None;

        let should_escalate = sample.is_dropped()
            && (self.consecutive_drops >= self.policy.escalate_consecutive_drops
                || (self.window.len() >= 4
                    && window_drop_rate_bps >= self.policy.escalate_drop_rate_bps)
                || (self.window.len() >= 4
                    && p95_utilization_bps >= self.policy.escalate_p95_utilization_bps));

        if should_escalate && self.cooldown_remaining == 0 {
            let next_tier = self.current_tier.step_down();
            if next_tier != self.current_tier {
                self.current_tier = next_tier;
                self.consecutive_drops = 0;
                self.consecutive_stable = 0;
                self.cooldown_remaining = self.policy.cooldown_frames;
                let reason = format!(
                    "触发掉帧保护降级：由{}切换至{}（窗口掉帧率 {} 万分比，九十五分位负载 {} 万分比）",
                    previous_tier.label_zh(),
                    next_tier.label_zh(),
                    window_drop_rate_bps,
                    p95_utilization_bps
                );
                self.audit_log.insert(
                    sample.frame_index,
                    PacingAuditEvent {
                        frame_index: sample.frame_index,
                        previous_tier,
                        next_tier,
                        drop_rate_bps: window_drop_rate_bps,
                        p95_utilization_bps,
                        reason_zh: reason.clone(),
                    },
                );
                transition_reason_zh = Some(reason);
            }
        } else if self.current_tier != DegradationTier::Tier0FullNative
            && self.cooldown_remaining == 0
            && self.consecutive_stable >= self.policy.recover_stable_frames
            && p95_utilization_bps <= self.policy.recover_p95_utilization_bps
        {
            let next_tier = self.current_tier.step_up();
            if next_tier != self.current_tier {
                self.current_tier = next_tier;
                self.consecutive_stable = 0;
                self.cooldown_remaining = self.policy.cooldown_frames;
                let reason = format!(
                    "连续稳定帧达标触发自愈升档：由{}恢复至{}（九十五分位负载 {} 万分比）",
                    previous_tier.label_zh(),
                    next_tier.label_zh(),
                    p95_utilization_bps
                );
                self.audit_log.insert(
                    sample.frame_index,
                    PacingAuditEvent {
                        frame_index: sample.frame_index,
                        previous_tier,
                        next_tier,
                        drop_rate_bps: window_drop_rate_bps,
                        p95_utilization_bps,
                        reason_zh: reason.clone(),
                    },
                );
                transition_reason_zh = Some(reason);
            }
        }

        let health = if self.current_tier == DegradationTier::Tier0FullNative {
            if window_drop_rate_bps > 0
                || p95_utilization_bps >= self.policy.recover_p95_utilization_bps
            {
                PacingHealthState::Pressured
            } else {
                PacingHealthState::Healthy
            }
        } else if self.consecutive_stable >= self.policy.recover_stable_frames / 2
            && p95_utilization_bps <= self.policy.recover_p95_utilization_bps
        {
            PacingHealthState::Recovering
        } else {
            PacingHealthState::Degraded
        };

        Ok(PacingTickOutcome {
            frame_index: sample.frame_index,
            health,
            current_tier: self.current_tier,
            tier_changed: self.current_tier != previous_tier,
            consecutive_drops: self.consecutive_drops,
            consecutive_stable: self.consecutive_stable,
            window_drop_rate_bps,
            p95_utilization_bps,
            transition_reason_zh,
        })
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_u64(h, self.current_tier as u64);
        h = fnv1a_u64(h, u64::from(self.consecutive_drops));
        h = fnv1a_u64(h, u64::from(self.consecutive_stable));
        h = fnv1a_u64(h, u64::from(self.cooldown_remaining));
        h = fnv1a_u64(h, self.last_frame_index.unwrap_or(0));
        h = fnv1a_u64(h, self.window.len() as u64);
        for s in &self.window {
            h = fnv1a_u64(h, s.frame_index);
            h = fnv1a_u64(h, u64::from(s.actual_frame_us));
        }
        h = fnv1a_u64(h, self.audit_log.len() as u64);
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingPlanDiff {
    pub hz_delta: i32,
    pub drawn_count_delta: i32,
    pub deferred_count_delta: i32,
    pub dirty_pixels_delta: i64,
    pub newly_drawn_widgets: BTreeSet<String>,
    pub newly_deferred_widgets: BTreeSet<String>,
}

pub fn diff_pacing_plans(before: &FrameSchedulePlan, after: &FrameSchedulePlan) -> PacingPlanDiff {
    let before_drawn: BTreeSet<String> = before
        .decisions
        .iter()
        .filter(|d| {
            matches!(
                d.action,
                ScheduleAction::DrawNormalBudget | ScheduleAction::DrawBorrowedBudget
            )
        })
        .map(|d| d.widget_id.clone())
        .collect();
    let after_drawn: BTreeSet<String> = after
        .decisions
        .iter()
        .filter(|d| {
            matches!(
                d.action,
                ScheduleAction::DrawNormalBudget | ScheduleAction::DrawBorrowedBudget
            )
        })
        .map(|d| d.widget_id.clone())
        .collect();
    let after_deferred: BTreeSet<String> = after
        .decisions
        .iter()
        .filter(|d| d.action == ScheduleAction::DeferredBudgetExhausted)
        .map(|d| d.widget_id.clone())
        .collect();
    let before_deferred: BTreeSet<String> = before
        .decisions
        .iter()
        .filter(|d| d.action == ScheduleAction::DeferredBudgetExhausted)
        .map(|d| d.widget_id.clone())
        .collect();

    PacingPlanDiff {
        hz_delta: i32::from(after.partition.effective_hz)
            - i32::from(before.partition.effective_hz),
        drawn_count_delta: after.drawn_count as i32 - before.drawn_count as i32,
        deferred_count_delta: after.deferred_count as i32 - before.deferred_count as i32,
        dirty_pixels_delta: after.damage_plan.dirty_pixels as i64
            - before.damage_plan.dirty_pixels as i64,
        newly_drawn_widgets: after_drawn.difference(&before_drawn).cloned().collect(),
        newly_deferred_widgets: after_deferred
            .difference(&before_deferred)
            .cloned()
            .collect(),
    }
}

pub fn render_canonical_report(
    budget_policy: &FrameBudgetPolicy,
    plan: &FrameSchedulePlan,
    controller: &FramePacingController,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "【界面帧步调与电平表重绘预算报告】配置档位：{}",
        budget_policy.profile.label_zh()
    ));
    lines.push(format!(
        "生效刷新率：{}Hz（周期 {} 微秒，垂直同步余量 {} 微秒，音频隔离预留 {} 微秒）",
        plan.partition.effective_hz,
        plan.partition.frame_interval_us,
        plan.partition.vblank_safety_margin_us,
        plan.partition.audio_isolation_reserve_us
    ));
    lines.push(format!(
        "节流决策：{}｜电平表分频 {}x｜频谱分频 {}x｜自愈档位：{}",
        plan.throttle.summary_zh,
        plan.throttle.meter_cadence_divisor,
        plan.throttle.spectrum_cadence_divisor,
        controller.current_tier().label_zh()
    ));
    lines.push(format!(
        "预算消耗：电平表 {}/{} 微秒｜频谱波形 {}/{} 微秒｜借用预留 {}/{} 微秒",
        plan.meter_budget_used_us,
        plan.partition.meter_redraw_us,
        plan.spectrum_budget_used_us,
        plan.partition.spectrum_and_waveform_us,
        plan.borrowed_budget_used_us,
        plan.partition.critical_borrow_cap_us
    ));
    lines.push(format!(
        "脏区合并：输入 {} 块 -> 输出 {} 块（合并 {} 次，覆盖率 {} 万分比，节省 {} 像素，全屏升级：{}）",
        plan.damage_plan.input_rect_count,
        plan.damage_plan.merged_rects.len(),
        plan.damage_plan.merge_operations,
        plan.damage_plan.dirty_coverage_bps,
        plan.damage_plan.saved_pixels,
        if plan.damage_plan.promoted_full_redraw {
            "是"
        } else {
            "否"
        }
    ));
    lines.push(format!(
        "控件调度统计：绘制 {}｜延后 {}｜节流 {}｜跳过 {}｜状态指纹 {:016x}",
        plan.drawn_count,
        plan.deferred_count,
        plan.throttled_count,
        plan.skipped_count,
        controller.compute_state_fingerprint()
    ));
    lines.join("\n")
}

pub fn encode_policy_text(
    budget: &FrameBudgetPolicy,
    throttle: &ThrottlePolicy,
    coalesce: &CoalescePolicy,
    healing: &SelfHealingPolicy,
) -> Result<String, FramePacingError> {
    budget.validate()?;
    throttle.validate()?;
    coalesce.validate()?;
    healing.validate()?;

    let mut body_lines = Vec::new();
    body_lines.push(format!("profile_hz={}", budget.profile.target_hz()));
    body_lines.push(format!("vrr_enabled={}", u8::from(budget.vrr.enabled)));
    body_lines.push(format!("vrr_min_hz={}", budget.vrr.min_hz));
    body_lines.push(format!("vrr_max_hz={}", budget.vrr.max_hz));
    body_lines.push(format!(
        "vblank_safety_margin_us={}",
        budget.vblank_safety_margin_us
    ));
    body_lines.push(format!(
        "audio_isolation_reserve_bps={}",
        budget.audio_isolation_reserve_bps
    ));
    body_lines.push(format!(
        "critical_meter_borrow_limit_bps={}",
        budget.critical_meter_borrow_limit_bps
    ));
    body_lines.push(format!(
        "share_input_bps={}",
        budget.shares.input_and_transport_bps
    ));
    body_lines.push(format!(
        "share_meter_bps={}",
        budget.shares.meter_redraw_bps
    ));
    body_lines.push(format!(
        "share_spectrum_bps={}",
        budget.shares.spectrum_and_waveform_bps
    ));
    body_lines.push(format!(
        "share_layout_bps={}",
        budget.shares.layout_and_chrome_bps
    ));
    body_lines.push(format!(
        "share_gpu_bps={}",
        budget.shares.gpu_submit_and_present_bps
    ));
    body_lines.push(format!("idle_timeout_ms={}", throttle.idle_timeout_ms));
    body_lines.push(format!("idle_target_hz={}", throttle.idle_target_hz));
    body_lines.push(format!(
        "background_visible_hz={}",
        throttle.background_visible_hz
    ));
    body_lines.push(format!("minimized_hz={}", throttle.minimized_hz));
    body_lines.push(format!(
        "battery_saver_cap_hz={}",
        throttle.battery_saver_cap_hz
    ));
    body_lines.push(format!(
        "thermal_fair_cap_hz={}",
        throttle.thermal_fair_cap_hz
    ));
    body_lines.push(format!(
        "thermal_serious_cap_hz={}",
        throttle.thermal_serious_cap_hz
    ));
    body_lines.push(format!(
        "thermal_critical_cap_hz={}",
        throttle.thermal_critical_cap_hz
    ));
    body_lines.push(format!(
        "preserve_recording_meters={}",
        u8::from(throttle.preserve_critical_meters_while_recording)
    ));
    body_lines.push(format!("merge_gap_px={}", coalesce.merge_gap_px));
    body_lines.push(format!("max_waste_bps={}", coalesce.max_waste_bps));
    body_lines.push(format!("max_rect_count={}", coalesce.max_rect_count));
    body_lines.push(format!(
        "full_redraw_threshold_bps={}",
        coalesce.full_redraw_threshold_bps
    ));
    body_lines.push(format!(
        "cross_layer_merge={}",
        u8::from(coalesce.cross_layer_merge)
    ));
    body_lines.push(format!("window_size={}", healing.window_size));
    body_lines.push(format!(
        "escalate_consecutive_drops={}",
        healing.escalate_consecutive_drops
    ));
    body_lines.push(format!(
        "escalate_drop_rate_bps={}",
        healing.escalate_drop_rate_bps
    ));
    body_lines.push(format!(
        "escalate_p95_utilization_bps={}",
        healing.escalate_p95_utilization_bps
    ));
    body_lines.push(format!(
        "recover_stable_frames={}",
        healing.recover_stable_frames
    ));
    body_lines.push(format!(
        "recover_p95_utilization_bps={}",
        healing.recover_p95_utilization_bps
    ));
    body_lines.push(format!("cooldown_frames={}", healing.cooldown_frames));

    let body = body_lines.join("\n");
    let checksum = fnv1a_bytes(body.as_bytes());
    Ok(format!(
        "{}\n{}\nchecksum={:016x}\n",
        CODEC_MAGIC, body, checksum
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPolicyBundle {
    pub budget: FrameBudgetPolicy,
    pub throttle: ThrottlePolicy,
    pub coalesce: CoalescePolicy,
    pub healing: SelfHealingPolicy,
}

pub fn decode_policy_text(text: &str) -> Result<DecodedPolicyBundle, FramePacingError> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 3 || lines[0] != CODEC_MAGIC {
        return Err(FramePacingError::InvalidCodecFormat {
            line: 1,
            detail: String::from("缺少合法的规范文件头标识"),
        });
    }
    let last_line_num = lines.len();
    let checksum_line = lines[lines.len() - 1];
    let checksum_hex = checksum_line.strip_prefix("checksum=").ok_or_else(|| {
        FramePacingError::InvalidCodecFormat {
            line: last_line_num,
            detail: String::from("末尾缺少完整性摘要字段"),
        }
    })?;
    let expected_checksum = u64::from_str_radix(checksum_hex, 16).map_err(|_| {
        FramePacingError::InvalidCodecFormat {
            line: last_line_num,
            detail: String::from("完整性摘要不是合法的十六进制数值"),
        }
    })?;

    let body_slice = &lines[1..lines.len() - 1];
    let body = body_slice.join("\n");
    let actual_checksum = fnv1a_bytes(body.as_bytes());
    if actual_checksum != expected_checksum {
        return Err(FramePacingError::CodecChecksumMismatch {
            expected: expected_checksum,
            actual: actual_checksum,
        });
    }

    let mut kv: BTreeMap<&str, &str> = BTreeMap::new();
    for (idx, line) in body_slice.iter().enumerate() {
        let line_no = idx + 2;
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| FramePacingError::InvalidCodecFormat {
                line: line_no,
                detail: String::from("键值行缺少等号分隔符"),
            })?;
        kv.insert(k, v);
    }

    let hz = parse_u16_field(&kv, "profile_hz")?;
    let profile = match hz {
        60 => RefreshProfile::Hz60,
        120 => RefreshProfile::Hz120,
        144 => RefreshProfile::Hz144,
        240 => RefreshProfile::Hz240,
        other => RefreshProfile::CustomHz(other),
    };
    let budget = FrameBudgetPolicy {
        profile,
        vrr: VrrEnvelope {
            enabled: parse_bool_field(&kv, "vrr_enabled")?,
            min_hz: parse_u16_field(&kv, "vrr_min_hz")?,
            max_hz: parse_u16_field(&kv, "vrr_max_hz")?,
        },
        vblank_safety_margin_us: parse_u32_field(&kv, "vblank_safety_margin_us")?,
        audio_isolation_reserve_bps: parse_u32_field(&kv, "audio_isolation_reserve_bps")?,
        critical_meter_borrow_limit_bps: parse_u32_field(&kv, "critical_meter_borrow_limit_bps")?,
        shares: StageBudgetSharesBps {
            input_and_transport_bps: parse_u32_field(&kv, "share_input_bps")?,
            meter_redraw_bps: parse_u32_field(&kv, "share_meter_bps")?,
            spectrum_and_waveform_bps: parse_u32_field(&kv, "share_spectrum_bps")?,
            layout_and_chrome_bps: parse_u32_field(&kv, "share_layout_bps")?,
            gpu_submit_and_present_bps: parse_u32_field(&kv, "share_gpu_bps")?,
        },
    };
    let throttle = ThrottlePolicy {
        idle_timeout_ms: parse_u32_field(&kv, "idle_timeout_ms")?,
        idle_target_hz: parse_u16_field(&kv, "idle_target_hz")?,
        background_visible_hz: parse_u16_field(&kv, "background_visible_hz")?,
        minimized_hz: parse_u16_field(&kv, "minimized_hz")?,
        battery_saver_cap_hz: parse_u16_field(&kv, "battery_saver_cap_hz")?,
        thermal_fair_cap_hz: parse_u16_field(&kv, "thermal_fair_cap_hz")?,
        thermal_serious_cap_hz: parse_u16_field(&kv, "thermal_serious_cap_hz")?,
        thermal_critical_cap_hz: parse_u16_field(&kv, "thermal_critical_cap_hz")?,
        preserve_critical_meters_while_recording: parse_bool_field(
            &kv,
            "preserve_recording_meters",
        )?,
    };
    let coalesce = CoalescePolicy {
        merge_gap_px: parse_u32_field(&kv, "merge_gap_px")?,
        max_waste_bps: parse_u32_field(&kv, "max_waste_bps")?,
        max_rect_count: parse_usize_field(&kv, "max_rect_count")?,
        full_redraw_threshold_bps: parse_u32_field(&kv, "full_redraw_threshold_bps")?,
        cross_layer_merge: parse_bool_field(&kv, "cross_layer_merge")?,
    };
    let healing = SelfHealingPolicy {
        window_size: parse_usize_field(&kv, "window_size")?,
        escalate_consecutive_drops: parse_u16_field(&kv, "escalate_consecutive_drops")?,
        escalate_drop_rate_bps: parse_u32_field(&kv, "escalate_drop_rate_bps")?,
        escalate_p95_utilization_bps: parse_u32_field(&kv, "escalate_p95_utilization_bps")?,
        recover_stable_frames: parse_u16_field(&kv, "recover_stable_frames")?,
        recover_p95_utilization_bps: parse_u32_field(&kv, "recover_p95_utilization_bps")?,
        cooldown_frames: parse_u16_field(&kv, "cooldown_frames")?,
    };

    budget.validate()?;
    throttle.validate()?;
    coalesce.validate()?;
    healing.validate()?;
    Ok(DecodedPolicyBundle {
        budget,
        throttle,
        coalesce,
        healing,
    })
}

fn mul_bps(value: u32, bps: u32) -> u32 {
    ((u64::from(value) * u64::from(bps)) / u64::from(BPS_SCALE)) as u32
}

fn compute_p95_utilization_bps(window: &VecDeque<FrameTelemetrySample>) -> u32 {
    if window.is_empty() {
        return 0;
    }
    let mut utils: Vec<u32> = window.iter().map(|s| s.utilization_bps()).collect();
    utils.sort_unstable();
    let idx = ((utils.len().saturating_sub(1)) * 95) / 100;
    utils[idx]
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV1A_PRIME);
    }
    h
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn lookup_field<'a>(kv: &'a BTreeMap<&str, &str>, key: &str) -> Result<&'a str, FramePacingError> {
    kv.get(key)
        .copied()
        .ok_or_else(|| FramePacingError::InvalidCodecFormat {
            line: 0,
            detail: format!("缺少必需配置字段“{}”", key),
        })
}

fn parse_u16_field(kv: &BTreeMap<&str, &str>, key: &str) -> Result<u16, FramePacingError> {
    let raw = lookup_field(kv, key)?;
    raw.parse::<u16>()
        .map_err(|_| FramePacingError::InvalidCodecFormat {
            line: 0,
            detail: format!("字段“{}”无法解析为十六位无符号整数", key),
        })
}

fn parse_u32_field(kv: &BTreeMap<&str, &str>, key: &str) -> Result<u32, FramePacingError> {
    let raw = lookup_field(kv, key)?;
    raw.parse::<u32>()
        .map_err(|_| FramePacingError::InvalidCodecFormat {
            line: 0,
            detail: format!("字段“{}”无法解析为三十二位无符号整数", key),
        })
}

fn parse_usize_field(kv: &BTreeMap<&str, &str>, key: &str) -> Result<usize, FramePacingError> {
    let raw = lookup_field(kv, key)?;
    raw.parse::<usize>()
        .map_err(|_| FramePacingError::InvalidCodecFormat {
            line: 0,
            detail: format!("字段“{}”无法解析为无符号计数整数", key),
        })
}

fn parse_bool_field(kv: &BTreeMap<&str, &str>, key: &str) -> Result<bool, FramePacingError> {
    match lookup_field(kv, key)? {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(FramePacingError::InvalidCodecFormat {
            line: 0,
            detail: format!("字段“{}”布尔值必须为 0 或 1", key),
        }),
    }
}
