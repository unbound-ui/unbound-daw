use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_SCALE_BPS: u32 = 2_500;
const MAX_SCALE_BPS: u32 = 80_000;
const BASE_SCALE_BPS: u32 = 10_000;
const MIN_LOGICAL_DIM: f64 = 1.0;
const MAX_LOGICAL_DIM: f64 = 65_536.0;
const MIN_PHYSICAL_DIM: u32 = 1;
const MAX_ALIGNMENT: u32 = 256;
const DEFAULT_MAX_TEXTURE_DIM: u32 = 16_384;
const DEFAULT_MAX_FRAME_PIXELS: u64 = 16_777_216 * 4;
const DEFAULT_MAX_FRAME_BYTES: u64 = 512 * 1024 * 1024;
const DEFAULT_BYTES_PER_PIXEL: u32 = 4;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_HISTORY_ENTRIES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HidpiNegotiationError {
    InvalidScaleValue(String),
    ScaleOutOfRange {
        scale_bps: u32,
        min_bps: u32,
        max_bps: u32,
    },
    EmptyDiscreteScaleSet,
    InvalidScaleRange {
        min_bps: u32,
        max_bps: u32,
    },
    InvalidLogicalSize {
        width: String,
        height: String,
    },
    InvalidLogicalBounds(String),
    InvalidAspectRatio {
        width_ratio: u32,
        height_ratio: u32,
    },
    InvalidStepSize {
        step_w: f64_repr::F64Bits,
        step_h: f64_repr::F64Bits,
    },
    InvalidPhysicalSize {
        width: u32,
        height: u32,
    },
    InvalidAlignment(u32),
    InvalidPixelFormatBpp(u32),
    InvalidTextureLimit(u32),
    InvalidFrameBudget(String),
    FrameExceedsMemoryBudget {
        required_bytes: u64,
        max_bytes: u64,
    },
    FrameExceedsPixelBudget {
        required_pixels: u64,
        max_pixels: u64,
    },
    FrameArithmeticOverflow(String),
    EmptyMonitorId,
    DuplicateMonitorId(u32),
    MonitorNotFound(u32),
    EmptyTopology,
    InvalidWindowId,
    InvalidPluginId,
    InvalidDwellTicks(u32),
    ChecksumMismatch {
        stored_checksum: u64,
        actual: u64,
    },
    PresetNotFound(String),
}

pub mod f64_repr {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct F64Bits(pub u64);

    impl F64Bits {
        pub fn from_f64(value: f64) -> Self {
            let normalized = if value == 0.0 { 0.0 } else { value };
            Self(normalized.to_bits())
        }

        pub fn to_f64(self) -> f64 {
            f64::from_bits(self.0)
        }
    }
}

impl fmt::Display for HidpiNegotiationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleValue(raw) => write!(f, "缩放因子数值非法: {raw}"),
            Self::ScaleOutOfRange {
                scale_bps,
                min_bps,
                max_bps,
            } => write!(
                f,
                "缩放因子基点 {scale_bps} 超出允许范围 [{min_bps}, {max_bps}]"
            ),
            Self::EmptyDiscreteScaleSet => write!(f, "离散缩放因子集合不能为空"),
            Self::InvalidScaleRange { min_bps, max_bps } => {
                write!(f, "连续缩放范围无效: 最小值 {min_bps} 大于最大值 {max_bps}")
            }
            Self::InvalidLogicalSize { width, height } => {
                write!(f, "逻辑尺寸非法: 宽={width}, 高={height}")
            }
            Self::InvalidLogicalBounds(detail) => write!(f, "逻辑尺寸上下界无效: {detail}"),
            Self::InvalidAspectRatio {
                width_ratio,
                height_ratio,
            } => write!(
                f,
                "宽高比锁定参数非法: {width_ratio}:{height_ratio}，分子与分母必须大于零"
            ),
            Self::InvalidStepSize { step_w, step_h } => write!(
                f,
                "步进量化尺寸非法: step_w={}, step_h={}",
                step_w.to_f64(),
                step_h.to_f64()
            ),
            Self::InvalidPhysicalSize { width, height } => {
                write!(f, "物理像素尺寸非法: 宽={width}, 高={height}")
            }
            Self::InvalidAlignment(align) => {
                write!(
                    f,
                    "帧尺寸对齐因子非法: {align}，必须位于 [1, {MAX_ALIGNMENT}] 且为 2 的幂或偶数"
                )
            }
            Self::InvalidPixelFormatBpp(bpp) => {
                write!(f, "每像素字节数非法: {bpp}，必须大于零且不超过 16")
            }
            Self::InvalidTextureLimit(limit) => {
                write!(
                    f,
                    "最大纹理边长非法: {limit}，必须大于等于 {MIN_PHYSICAL_DIM}"
                )
            }
            Self::InvalidFrameBudget(detail) => write!(f, "帧预算策略非法: {detail}"),
            Self::FrameExceedsMemoryBudget {
                required_bytes,
                max_bytes,
            } => write!(
                f,
                "帧缓冲显存占用超出预算: 需要 {required_bytes} 字节，上限 {max_bytes} 字节"
            ),
            Self::FrameExceedsPixelBudget {
                required_pixels,
                max_pixels,
            } => write!(
                f,
                "帧缓冲像素总数超出预算: 需要 {required_pixels} 像素，上限 {max_pixels} 像素"
            ),
            Self::FrameArithmeticOverflow(detail) => write!(f, "像素尺寸算术溢出: {detail}"),
            Self::EmptyMonitorId => write!(f, "显示器标识不能为空或零"),
            Self::DuplicateMonitorId(id) => write!(f, "显示器标识重复注册: {id}"),
            Self::MonitorNotFound(id) => write!(f, "未找到指定的显示器标识: {id}"),
            Self::EmptyTopology => write!(f, "显示器拓扑表不能为空"),
            Self::InvalidWindowId => write!(f, "插件窗口标识不能为空"),
            Self::InvalidPluginId => write!(f, "插件标识不能为空"),
            Self::InvalidDwellTicks(ticks) => {
                write!(f, "跨屏防抖驻留帧数非法: {ticks}，必须大于零且不超过 600")
            }
            Self::ChecksumMismatch {
                stored_checksum,
                actual,
            } => {
                write!(
                    f,
                    "协商清单校验和不匹配: 期望 0x{stored_checksum:016x}，实际 0x{actual:016x}"
                )
            }
            Self::PresetNotFound(name) => write!(f, "未找到指定的缩放协商预设: {name}"),
        }
    }
}

impl Error for HidpiNegotiationError {}

pub type NegotiationResult<T> = Result<T, HidpiNegotiationError>;

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_i32(hash: &mut u64, value: i32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_bits().to_le_bytes());
}

fn fnv1a_update_bool(hash: &mut u64, value: bool) {
    let byte = if value { 1u8 } else { 0u8 };
    fnv1a_update_bytes(hash, &[byte]);
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update_u64(hash, text.len() as u64);
    fnv1a_update_bytes(hash, text.as_bytes());
}

fn validate_scale_bps(scale_bps: u32) -> NegotiationResult<u32> {
    if !(MIN_SCALE_BPS..=MAX_SCALE_BPS).contains(&scale_bps) {
        return Err(HidpiNegotiationError::ScaleOutOfRange {
            scale_bps,
            min_bps: MIN_SCALE_BPS,
            max_bps: MAX_SCALE_BPS,
        });
    }
    Ok(scale_bps)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScaleFactor {
    bps: u32,
}

impl ScaleFactor {
    pub fn from_bps(bps: u32) -> NegotiationResult<Self> {
        let checked = validate_scale_bps(bps)?;
        Ok(Self { bps: checked })
    }

    pub fn from_f64(raw: f64) -> NegotiationResult<Self> {
        if !raw.is_finite() || raw <= 0.0 {
            return Err(HidpiNegotiationError::InvalidScaleValue(format!("{raw}")));
        }
        let scaled = raw * f64::from(BASE_SCALE_BPS);
        if !scaled.is_finite() || scaled < 0.0 || scaled > f64::from(u32::MAX) {
            return Err(HidpiNegotiationError::InvalidScaleValue(format!("{raw}")));
        }
        let bps = scaled.round() as u32;
        Self::from_bps(bps)
    }

    pub fn one() -> Self {
        Self {
            bps: BASE_SCALE_BPS,
        }
    }

    pub fn bps(self) -> u32 {
        self.bps
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.bps) / f64::from(BASE_SCALE_BPS)
    }

    pub fn is_integer(self) -> bool {
        self.bps.is_multiple_of(BASE_SCALE_BPS)
    }

    pub fn percent(self) -> f64 {
        f64::from(self.bps) / 100.0
    }

    pub fn checked_mul(self, other: Self) -> NegotiationResult<Self> {
        let product = u64::from(self.bps)
            .checked_mul(u64::from(other.bps))
            .ok_or_else(|| {
                HidpiNegotiationError::FrameArithmeticOverflow("缩放因子相乘溢出".to_string())
            })?;
        let rounded = product
            .checked_add(u64::from(BASE_SCALE_BPS / 2))
            .ok_or_else(|| {
                HidpiNegotiationError::FrameArithmeticOverflow("缩放因子舍入溢出".to_string())
            })?
            / u64::from(BASE_SCALE_BPS);
        let narrowed = u32::try_from(rounded).map_err(|_| {
            HidpiNegotiationError::FrameArithmeticOverflow("缩放因子超出 u32 范围".to_string())
        })?;
        Self::from_bps(narrowed)
    }

    pub fn abs_diff_bps(self, other: Self) -> u32 {
        self.bps.abs_diff(other.bps)
    }

    pub fn round_to_integer(self) -> NegotiationResult<Self> {
        let int_part = (self.bps + BASE_SCALE_BPS / 2) / BASE_SCALE_BPS;
        let clamped = int_part.max(1);
        let candidate = clamped.checked_mul(BASE_SCALE_BPS).ok_or_else(|| {
            HidpiNegotiationError::FrameArithmeticOverflow("整数缩放取整溢出".to_string())
        })?;
        Self::from_bps(candidate.min(MAX_SCALE_BPS))
    }
}

impl fmt::Display for ScaleFactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}x", self.as_f64())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

impl LogicalPoint {
    pub fn new(x: f64, y: f64) -> NegotiationResult<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(HidpiNegotiationError::InvalidLogicalBounds(format!(
                "逻辑坐标必须为有限值: x={x}, y={y}"
            )));
        }
        Ok(Self { x, y })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

impl LogicalSize {
    pub fn new(width: f64, height: f64) -> NegotiationResult<Self> {
        if !width.is_finite()
            || !height.is_finite()
            || width < MIN_LOGICAL_DIM
            || height < MIN_LOGICAL_DIM
            || width > MAX_LOGICAL_DIM
            || height > MAX_LOGICAL_DIM
        {
            return Err(HidpiNegotiationError::InvalidLogicalSize {
                width: format!("{width}"),
                height: format!("{height}"),
            });
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> f64 {
        self.width * self.height
    }

    pub fn aspect_ratio(self) -> f64 {
        self.width / self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub origin: LogicalPoint,
    pub size: LogicalSize,
}

impl LogicalRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> NegotiationResult<Self> {
        let origin = LogicalPoint::new(x, y)?;
        let size = LogicalSize::new(width, height)?;
        Ok(Self { origin, size })
    }

    pub fn right(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn bottom(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn intersection_area(self, other: Self) -> f64 {
        let x0 = self.origin.x.max(other.origin.x);
        let y0 = self.origin.y.max(other.origin.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 <= x0 || y1 <= y0 {
            0.0
        } else {
            (x1 - x0) * (y1 - y0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

impl PhysicalPoint {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

impl PhysicalSize {
    pub fn new(width: u32, height: u32) -> NegotiationResult<Self> {
        if width < MIN_PHYSICAL_DIM || height < MIN_PHYSICAL_DIM {
            return Err(HidpiNegotiationError::InvalidPhysicalSize { width, height });
        }
        Ok(Self { width, height })
    }

    pub fn checked_pixel_count(self) -> NegotiationResult<u64> {
        u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .ok_or_else(|| {
                HidpiNegotiationError::FrameArithmeticOverflow("像素总数乘法溢出".to_string())
            })
    }

    pub fn checked_memory_bytes(self, bytes_per_pixel: u32) -> NegotiationResult<u64> {
        if bytes_per_pixel == 0 || bytes_per_pixel > 16 {
            return Err(HidpiNegotiationError::InvalidPixelFormatBpp(
                bytes_per_pixel,
            ));
        }
        let pixels = self.checked_pixel_count()?;
        pixels
            .checked_mul(u64::from(bytes_per_pixel))
            .ok_or_else(|| {
                HidpiNegotiationError::FrameArithmeticOverflow("帧缓冲字节数乘法溢出".to_string())
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub origin: PhysicalPoint,
    pub size: PhysicalSize,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> NegotiationResult<Self> {
        let size = PhysicalSize::new(width, height)?;
        Ok(Self {
            origin: PhysicalPoint::new(x, y),
            size,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameInsets {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl FrameInsets {
    pub fn zero() -> Self {
        Self {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        }
    }

    pub fn horizontal(self) -> u32 {
        self.left.saturating_add(self.right)
    }

    pub fn vertical(self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingPolicy {
    RoundNearestHalfUp,
    RoundNearestHalfToEven,
    Floor,
    Ceil,
    AlignToEven,
    AlignToMultiple(u32),
}

impl RoundingPolicy {
    pub fn validate(self) -> NegotiationResult<()> {
        if let Self::AlignToMultiple(multiple) = self
            && (multiple == 0
                || multiple > MAX_ALIGNMENT
                || (!multiple.is_multiple_of(2) && multiple != 1))
        {
            return Err(HidpiNegotiationError::InvalidAlignment(multiple));
        }
        Ok(())
    }

    pub fn round_dim(self, raw_value: f64) -> NegotiationResult<u32> {
        self.validate()?;
        if !raw_value.is_finite() || raw_value <= 0.0 {
            return Err(HidpiNegotiationError::InvalidPhysicalSize {
                width: 0,
                height: 0,
            });
        }
        let base = match self {
            Self::RoundNearestHalfUp => (raw_value + 0.5).floor(),
            Self::RoundNearestHalfToEven => {
                let floored = raw_value.floor();
                let frac = raw_value - floored;
                match frac.partial_cmp(&0.5) {
                    Some(Ordering::Less) => floored,
                    Some(Ordering::Greater) => floored + 1.0,
                    Some(Ordering::Equal) => {
                        let floored_u64 = floored as u64;
                        if floored_u64.is_multiple_of(2) {
                            floored
                        } else {
                            floored + 1.0
                        }
                    }
                    None => raw_value.round(),
                }
            }
            Self::Floor => raw_value.floor(),
            Self::Ceil => raw_value.ceil(),
            Self::AlignToEven => (raw_value + 0.5).floor(),
            Self::AlignToMultiple(_) => (raw_value + 0.5).floor(),
        };
        if !base.is_finite() || base > f64::from(u32::MAX) {
            return Err(HidpiNegotiationError::FrameArithmeticOverflow(
                "舍入后的像素边长超出 u32 上限".to_string(),
            ));
        }
        let clamped_base = (base as u32).max(MIN_PHYSICAL_DIM);
        match self {
            Self::AlignToEven => {
                if clamped_base.is_multiple_of(2) {
                    Ok(clamped_base)
                } else {
                    clamped_base.checked_add(1).ok_or_else(|| {
                        HidpiNegotiationError::FrameArithmeticOverflow(
                            "偶数对齐加法溢出".to_string(),
                        )
                    })
                }
            }
            Self::AlignToMultiple(multiple) => {
                if multiple <= 1 {
                    Ok(clamped_base)
                } else {
                    let rem = clamped_base % multiple;
                    if rem == 0 {
                        Ok(clamped_base)
                    } else {
                        let pad = multiple - rem;
                        clamped_base.checked_add(pad).ok_or_else(|| {
                            HidpiNegotiationError::FrameArithmeticOverflow(
                                "倍数值对齐加法溢出".to_string(),
                            )
                        })
                    }
                }
            }
            _ => Ok(clamped_base),
        }
    }

    fn tag_id(self) -> u32 {
        match self {
            Self::RoundNearestHalfUp => 1,
            Self::RoundNearestHalfToEven => 2,
            Self::Floor => 3,
            Self::Ceil => 4,
            Self::AlignToEven => 5,
            Self::AlignToMultiple(_) => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostDpiAwareness {
    Unaware,
    SystemAware,
    PerMonitorV1,
    PerMonitorV2,
    WaylandFractional,
    MacOsBackingScale,
}

impl HostDpiAwareness {
    pub fn supports_per_monitor_scale(self) -> bool {
        matches!(
            self,
            Self::PerMonitorV1
                | Self::PerMonitorV2
                | Self::WaylandFractional
                | Self::MacOsBackingScale
        )
    }

    pub fn supports_fractional_native(self) -> bool {
        matches!(self, Self::PerMonitorV2 | Self::WaylandFractional)
    }

    fn tag_id(self) -> u32 {
        match self {
            Self::Unaware => 1,
            Self::SystemAware => 2,
            Self::PerMonitorV1 => 3,
            Self::PerMonitorV2 => 4,
            Self::WaylandFractional => 5,
            Self::MacOsBackingScale => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginScaleCapability {
    FixedScaleOnly(ScaleFactor),
    IntegerScalesOnly { min_factor: u32, max_factor: u32 },
    DiscreteScales(BTreeSet<u32>),
    ContinuousRange { min_bps: u32, max_bps: u32 },
    HostDrivenAutoScale,
}

impl PluginScaleCapability {
    pub fn validate(&self) -> NegotiationResult<()> {
        match self {
            Self::FixedScaleOnly(scale) => {
                validate_scale_bps(scale.bps())?;
                Ok(())
            }
            Self::IntegerScalesOnly {
                min_factor,
                max_factor,
            } => {
                if *min_factor == 0 || *min_factor > *max_factor {
                    return Err(HidpiNegotiationError::InvalidScaleRange {
                        min_bps: min_factor.saturating_mul(BASE_SCALE_BPS),
                        max_bps: max_factor.saturating_mul(BASE_SCALE_BPS),
                    });
                }
                let min_bps = min_factor.checked_mul(BASE_SCALE_BPS).ok_or_else(|| {
                    HidpiNegotiationError::FrameArithmeticOverflow(
                        "最小整数缩放倍率溢出".to_string(),
                    )
                })?;
                let max_bps = max_factor.checked_mul(BASE_SCALE_BPS).ok_or_else(|| {
                    HidpiNegotiationError::FrameArithmeticOverflow(
                        "最大整数缩放倍率溢出".to_string(),
                    )
                })?;
                validate_scale_bps(min_bps)?;
                validate_scale_bps(max_bps)?;
                Ok(())
            }
            Self::DiscreteScales(set) => {
                if set.is_empty() {
                    return Err(HidpiNegotiationError::EmptyDiscreteScaleSet);
                }
                for bps in set {
                    validate_scale_bps(*bps)?;
                }
                Ok(())
            }
            Self::ContinuousRange { min_bps, max_bps } => {
                if min_bps > max_bps {
                    return Err(HidpiNegotiationError::InvalidScaleRange {
                        min_bps: *min_bps,
                        max_bps: *max_bps,
                    });
                }
                validate_scale_bps(*min_bps)?;
                validate_scale_bps(*max_bps)?;
                Ok(())
            }
            Self::HostDrivenAutoScale => Ok(()),
        }
    }

    pub fn resolve_scale(&self, desired: ScaleFactor) -> NegotiationResult<(ScaleFactor, bool)> {
        self.validate()?;
        match self {
            Self::FixedScaleOnly(fixed) => Ok((*fixed, fixed.bps() != desired.bps())),
            Self::IntegerScalesOnly {
                min_factor,
                max_factor,
            } => {
                let rounded = desired.round_to_integer()?;
                let raw_factor = rounded.bps() / BASE_SCALE_BPS;
                let clamped_factor = raw_factor.clamp(*min_factor, *max_factor);
                let result = ScaleFactor::from_bps(clamped_factor * BASE_SCALE_BPS)?;
                Ok((result, result.bps() != desired.bps()))
            }
            Self::DiscreteScales(set) => {
                let mut best_bps = 0u32;
                let mut best_diff = u32::MAX;
                for candidate in set {
                    let diff = candidate.abs_diff(desired.bps());
                    if diff < best_diff || (diff == best_diff && *candidate > best_bps) {
                        best_diff = diff;
                        best_bps = *candidate;
                    }
                }
                let result = ScaleFactor::from_bps(best_bps)?;
                Ok((result, result.bps() != desired.bps()))
            }
            Self::ContinuousRange { min_bps, max_bps } => {
                let clamped = desired.bps().clamp(*min_bps, *max_bps);
                let result = ScaleFactor::from_bps(clamped)?;
                Ok((result, clamped != desired.bps()))
            }
            Self::HostDrivenAutoScale => Ok((desired, false)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResizePolicy {
    Fixed,
    AspectLocked { width_ratio: u32, height_ratio: u32 },
    StepQuantized { step_w: f64, step_h: f64 },
    Freeform,
}

impl ResizePolicy {
    pub fn validate(self) -> NegotiationResult<()> {
        match self {
            Self::Fixed | Self::Freeform => Ok(()),
            Self::AspectLocked {
                width_ratio,
                height_ratio,
            } => {
                if width_ratio == 0 || height_ratio == 0 {
                    return Err(HidpiNegotiationError::InvalidAspectRatio {
                        width_ratio,
                        height_ratio,
                    });
                }
                Ok(())
            }
            Self::StepQuantized { step_w, step_h } => {
                if !step_w.is_finite() || !step_h.is_finite() || step_w <= 0.0 || step_h <= 0.0 {
                    return Err(HidpiNegotiationError::InvalidStepSize {
                        step_w: f64_repr::F64Bits::from_f64(step_w),
                        step_h: f64_repr::F64Bits::from_f64(step_h),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalBounds {
    pub min_size: LogicalSize,
    pub max_size: LogicalSize,
}

impl LogicalBounds {
    pub fn new(min_size: LogicalSize, max_size: LogicalSize) -> NegotiationResult<Self> {
        if min_size.width > max_size.width || min_size.height > max_size.height {
            return Err(HidpiNegotiationError::InvalidLogicalBounds(format!(
                "最小尺寸 ({}, {}) 大于最大尺寸 ({}, {})",
                min_size.width, min_size.height, max_size.width, max_size.height
            )));
        }
        Ok(Self { min_size, max_size })
    }

    pub fn clamp(self, size: LogicalSize) -> (LogicalSize, bool) {
        let clamped_w = size.width.clamp(self.min_size.width, self.max_size.width);
        let clamped_h = size
            .height
            .clamp(self.min_size.height, self.max_size.height);
        let changed = (clamped_w - size.width).abs() > f64::EPSILON
            || (clamped_h - size.height).abs() > f64::EPSILON;
        (
            LogicalSize {
                width: clamped_w,
                height: clamped_h,
            },
            changed,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDescriptor {
    pub id: u32,
    pub label: String,
    pub logical_rect: LogicalRect,
    pub physical_size: PhysicalSize,
    pub scale_factor: ScaleFactor,
    pub is_primary: bool,
    pub supports_fractional: bool,
    pub refresh_rate_millihz: u32,
    pub hdr_capable: bool,
}

impl MonitorDescriptor {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u32,
        label: impl Into<String>,
        logical_rect: LogicalRect,
        physical_size: PhysicalSize,
        scale_factor: ScaleFactor,
        is_primary: bool,
        supports_fractional: bool,
        refresh_rate_millihz: u32,
        hdr_capable: bool,
    ) -> NegotiationResult<Self> {
        if id == 0 {
            return Err(HidpiNegotiationError::EmptyMonitorId);
        }
        Ok(Self {
            id,
            label: label.into(),
            logical_rect,
            physical_size,
            scale_factor,
            is_primary,
            supports_fractional,
            refresh_rate_millihz,
            hdr_capable,
        })
    }

    pub fn effective_dpi(&self) -> f64 {
        96.0 * self.scale_factor.as_f64()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayTopology {
    monitors: BTreeMap<u32, MonitorDescriptor>,
}

impl DisplayTopology {
    pub fn new() -> Self {
        Self {
            monitors: BTreeMap::new(),
        }
    }

    pub fn register_monitor(&mut self, monitor: MonitorDescriptor) -> NegotiationResult<()> {
        if monitor.id == 0 {
            return Err(HidpiNegotiationError::EmptyMonitorId);
        }
        if self.monitors.contains_key(&monitor.id) {
            return Err(HidpiNegotiationError::DuplicateMonitorId(monitor.id));
        }
        self.monitors.insert(monitor.id, monitor);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&MonitorDescriptor> {
        self.monitors.get(&id)
    }

    pub fn len(&self) -> usize {
        self.monitors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.monitors.is_empty()
    }

    pub fn primary_monitor(&self) -> NegotiationResult<&MonitorDescriptor> {
        if self.monitors.is_empty() {
            return Err(HidpiNegotiationError::EmptyTopology);
        }
        for monitor in self.monitors.values() {
            if monitor.is_primary {
                return Ok(monitor);
            }
        }
        match self.monitors.values().next() {
            Some(first) => Ok(first),
            None => Err(HidpiNegotiationError::EmptyTopology),
        }
    }

    pub fn resolve_monitor_for_rect(
        &self,
        window_rect: LogicalRect,
    ) -> NegotiationResult<&MonitorDescriptor> {
        if self.monitors.is_empty() {
            return Err(HidpiNegotiationError::EmptyTopology);
        }
        let mut best_id: Option<u32> = None;
        let mut best_area = -1.0;
        for (id, monitor) in &self.monitors {
            let area = monitor.logical_rect.intersection_area(window_rect);
            if area > best_area {
                best_area = area;
                best_id = Some(*id);
            }
        }
        if best_area <= 0.0 {
            return self.primary_monitor();
        }
        match best_id.and_then(|id| self.monitors.get(&id)) {
            Some(found) => Ok(found),
            None => self.primary_monitor(),
        }
    }

    pub fn max_scale_factor(&self) -> NegotiationResult<ScaleFactor> {
        if self.monitors.is_empty() {
            return Err(HidpiNegotiationError::EmptyTopology);
        }
        let mut max_bps = MIN_SCALE_BPS;
        for monitor in self.monitors.values() {
            if monitor.scale_factor.bps() > max_bps {
                max_bps = monitor.scale_factor.bps();
            }
        }
        ScaleFactor::from_bps(max_bps)
    }

    pub fn monitor_ids(&self) -> BTreeSet<u32> {
        self.monitors.keys().copied().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudgetPolicy {
    pub max_texture_dim: u32,
    pub max_frame_pixels: u64,
    pub max_frame_bytes: u64,
    pub bytes_per_pixel: u32,
    pub enforce_memory_budget: bool,
    pub preserve_aspect_on_clamp: bool,
}

impl Default for FrameBudgetPolicy {
    fn default() -> Self {
        Self {
            max_texture_dim: DEFAULT_MAX_TEXTURE_DIM,
            max_frame_pixels: DEFAULT_MAX_FRAME_PIXELS,
            max_frame_bytes: DEFAULT_MAX_FRAME_BYTES,
            bytes_per_pixel: DEFAULT_BYTES_PER_PIXEL,
            enforce_memory_budget: true,
            preserve_aspect_on_clamp: true,
        }
    }
}

impl FrameBudgetPolicy {
    pub fn validate(&self) -> NegotiationResult<()> {
        if self.max_texture_dim < MIN_PHYSICAL_DIM {
            return Err(HidpiNegotiationError::InvalidTextureLimit(
                self.max_texture_dim,
            ));
        }
        if self.bytes_per_pixel == 0 || self.bytes_per_pixel > 16 {
            return Err(HidpiNegotiationError::InvalidPixelFormatBpp(
                self.bytes_per_pixel,
            ));
        }
        if self.max_frame_pixels == 0 {
            return Err(HidpiNegotiationError::InvalidFrameBudget(
                "最大像素总数必须大于零".to_string(),
            ));
        }
        if self.max_frame_bytes == 0 {
            return Err(HidpiNegotiationError::InvalidFrameBudget(
                "最大显存字节预算必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn check_frame_size(&self, size: PhysicalSize) -> NegotiationResult<u64> {
        self.validate()?;
        let pixels = size.checked_pixel_count()?;
        if pixels > self.max_frame_pixels {
            return Err(HidpiNegotiationError::FrameExceedsPixelBudget {
                required_pixels: pixels,
                max_pixels: self.max_frame_pixels,
            });
        }
        let bytes = size.checked_memory_bytes(self.bytes_per_pixel)?;
        if self.enforce_memory_budget && bytes > self.max_frame_bytes {
            return Err(HidpiNegotiationError::FrameExceedsMemoryBudget {
                required_bytes: bytes,
                max_bytes: self.max_frame_bytes,
            });
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationRequest {
    pub window_id: String,
    pub plugin_id: String,
    pub desired_logical_size: LogicalSize,
    pub logical_bounds: LogicalBounds,
    pub resize_policy: ResizePolicy,
    pub plugin_capability: PluginScaleCapability,
    pub host_awareness: HostDpiAwareness,
    pub monitor_id: u32,
    pub monitor_scale: ScaleFactor,
    pub system_scale: ScaleFactor,
    pub user_zoom: ScaleFactor,
    pub rounding_policy: RoundingPolicy,
    pub frame_budget: FrameBudgetPolicy,
}

impl NegotiationRequest {
    pub fn validate(&self) -> NegotiationResult<()> {
        if self.window_id.trim().is_empty() {
            return Err(HidpiNegotiationError::InvalidWindowId);
        }
        if self.plugin_id.trim().is_empty() {
            return Err(HidpiNegotiationError::InvalidPluginId);
        }
        if self.monitor_id == 0 {
            return Err(HidpiNegotiationError::EmptyMonitorId);
        }
        let _ = LogicalSize::new(
            self.desired_logical_size.width,
            self.desired_logical_size.height,
        )?;
        self.resize_policy.validate()?;
        self.plugin_capability.validate()?;
        self.rounding_policy.validate()?;
        self.frame_budget.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationDecision {
    pub window_id: String,
    pub plugin_id: String,
    pub monitor_id: u32,
    pub negotiated_logical_size: LogicalSize,
    pub host_target_scale: ScaleFactor,
    pub effective_plugin_scale: ScaleFactor,
    pub compositor_scale: ScaleFactor,
    pub raw_physical_size: PhysicalSize,
    pub aligned_physical_size: PhysicalSize,
    pub viewport_rect: PhysicalRect,
    pub padding: FrameInsets,
    pub estimated_frame_bytes: u64,
    pub max_subpixel_drift_px: f64,
    pub host_bitmap_scaling_required: bool,
    pub discrete_scale_snapped: bool,
    pub logical_bounds_clamped: bool,
    pub texture_limit_clamped: bool,
    pub checksum: u64,
}

impl NegotiationDecision {
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_str(&mut hash, &self.window_id);
        fnv1a_update_str(&mut hash, &self.plugin_id);
        fnv1a_update_u32(&mut hash, self.monitor_id);
        fnv1a_update_f64(&mut hash, self.negotiated_logical_size.width);
        fnv1a_update_f64(&mut hash, self.negotiated_logical_size.height);
        fnv1a_update_u32(&mut hash, self.host_target_scale.bps());
        fnv1a_update_u32(&mut hash, self.effective_plugin_scale.bps());
        fnv1a_update_u32(&mut hash, self.compositor_scale.bps());
        fnv1a_update_u32(&mut hash, self.raw_physical_size.width);
        fnv1a_update_u32(&mut hash, self.raw_physical_size.height);
        fnv1a_update_u32(&mut hash, self.aligned_physical_size.width);
        fnv1a_update_u32(&mut hash, self.aligned_physical_size.height);
        fnv1a_update_i32(&mut hash, self.viewport_rect.origin.x);
        fnv1a_update_i32(&mut hash, self.viewport_rect.origin.y);
        fnv1a_update_u32(&mut hash, self.viewport_rect.size.width);
        fnv1a_update_u32(&mut hash, self.viewport_rect.size.height);
        fnv1a_update_u32(&mut hash, self.padding.left);
        fnv1a_update_u32(&mut hash, self.padding.top);
        fnv1a_update_u32(&mut hash, self.padding.right);
        fnv1a_update_u32(&mut hash, self.padding.bottom);
        fnv1a_update_u64(&mut hash, self.estimated_frame_bytes);
        fnv1a_update_f64(&mut hash, self.max_subpixel_drift_px);
        fnv1a_update_bool(&mut hash, self.host_bitmap_scaling_required);
        fnv1a_update_bool(&mut hash, self.discrete_scale_snapped);
        fnv1a_update_bool(&mut hash, self.logical_bounds_clamped);
        fnv1a_update_bool(&mut hash, self.texture_limit_clamped);
        hash
    }

    pub fn verify_checksum(&self) -> NegotiationResult<()> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(HidpiNegotiationError::ChecksumMismatch {
                stored_checksum: self.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "窗口={} 插件={} 显示器={} 逻辑={:.1}x{:.1} 目标缩放={} 实际缩放={} 合成缩放={} 物理帧={}x{} 显存={}B 位图缩放={} 校验=0x{:016x}",
            self.window_id,
            self.plugin_id,
            self.monitor_id,
            self.negotiated_logical_size.width,
            self.negotiated_logical_size.height,
            self.host_target_scale,
            self.effective_plugin_scale,
            self.compositor_scale,
            self.aligned_physical_size.width,
            self.aligned_physical_size.height,
            self.estimated_frame_bytes,
            if self.host_bitmap_scaling_required {
                "是"
            } else {
                "否"
            },
            self.checksum
        )
    }
}

fn apply_resize_policy(
    desired: LogicalSize,
    bounds: LogicalBounds,
    policy: ResizePolicy,
) -> (LogicalSize, bool) {
    let (clamped, bounds_clamped) = bounds.clamp(desired);
    let adjusted = match policy {
        ResizePolicy::Fixed => bounds.min_size,
        ResizePolicy::Freeform => clamped,
        ResizePolicy::AspectLocked {
            width_ratio,
            height_ratio,
        } => {
            let ratio = f64::from(width_ratio) / f64::from(height_ratio);
            let candidate_h = clamped.width / ratio;
            if candidate_h <= bounds.max_size.height && candidate_h >= bounds.min_size.height {
                LogicalSize {
                    width: clamped.width,
                    height: candidate_h,
                }
            } else {
                let target_h = candidate_h.clamp(bounds.min_size.height, bounds.max_size.height);
                let target_w =
                    (target_h * ratio).clamp(bounds.min_size.width, bounds.max_size.width);
                LogicalSize {
                    width: target_w,
                    height: target_h,
                }
            }
        }
        ResizePolicy::StepQuantized { step_w, step_h } => {
            let steps_w = (clamped.width / step_w).round().max(1.0);
            let steps_h = (clamped.height / step_h).round().max(1.0);
            let quantized_w =
                (steps_w * step_w).clamp(bounds.min_size.width, bounds.max_size.width);
            let quantized_h =
                (steps_h * step_h).clamp(bounds.min_size.height, bounds.max_size.height);
            LogicalSize {
                width: quantized_w,
                height: quantized_h,
            }
        }
    };
    let changed = bounds_clamped
        || (adjusted.width - desired.width).abs() > f64::EPSILON
        || (adjusted.height - desired.height).abs() > f64::EPSILON;
    (adjusted, changed)
}

fn compute_host_target_scale(req: &NegotiationRequest) -> NegotiationResult<ScaleFactor> {
    let base_scale = match req.host_awareness {
        HostDpiAwareness::Unaware => ScaleFactor::one(),
        HostDpiAwareness::SystemAware => req.system_scale,
        HostDpiAwareness::PerMonitorV1 => req.monitor_scale.round_to_integer()?,
        HostDpiAwareness::PerMonitorV2
        | HostDpiAwareness::WaylandFractional
        | HostDpiAwareness::MacOsBackingScale => req.monitor_scale,
    };
    base_scale.checked_mul(req.user_zoom)
}

fn clamp_physical_to_texture_limit(
    size: PhysicalSize,
    max_dim: u32,
    preserve_aspect: bool,
) -> NegotiationResult<(PhysicalSize, bool)> {
    if size.width <= max_dim && size.height <= max_dim {
        return Ok((size, false));
    }
    if !preserve_aspect {
        let width = size.width.min(max_dim).max(MIN_PHYSICAL_DIM);
        let height = size.height.min(max_dim).max(MIN_PHYSICAL_DIM);
        return Ok((PhysicalSize::new(width, height)?, true));
    }
    let scale_w = f64::from(max_dim) / f64::from(size.width);
    let scale_h = f64::from(max_dim) / f64::from(size.height);
    let ratio = scale_w.min(scale_h);
    let width = ((f64::from(size.width) * ratio).floor() as u32)
        .max(MIN_PHYSICAL_DIM)
        .min(max_dim);
    let height = ((f64::from(size.height) * ratio).floor() as u32)
        .max(MIN_PHYSICAL_DIM)
        .min(max_dim);
    Ok((PhysicalSize::new(width, height)?, true))
}

#[derive(Debug, Clone, Default)]
pub struct FrameNegotiator {
    audit_log: BTreeMap<u64, NegotiationDecision>,
    next_seq: u64,
}

impl FrameNegotiator {
    pub fn new() -> Self {
        Self {
            audit_log: BTreeMap::new(),
            next_seq: 1,
        }
    }

    pub fn negotiate(
        &mut self,
        request: &NegotiationRequest,
    ) -> NegotiationResult<NegotiationDecision> {
        request.validate()?;

        let (negotiated_logical_size, logical_bounds_clamped) = apply_resize_policy(
            request.desired_logical_size,
            request.logical_bounds,
            request.resize_policy,
        );

        let host_target_scale = compute_host_target_scale(request)?;
        let (effective_plugin_scale, discrete_scale_snapped) =
            request.plugin_capability.resolve_scale(host_target_scale)?;

        let compositor_ratio =
            f64::from(host_target_scale.bps()) / f64::from(effective_plugin_scale.bps());
        let compositor_scale = ScaleFactor::from_f64(compositor_ratio)?;
        let host_bitmap_scaling_required = host_target_scale.bps() != effective_plugin_scale.bps();

        let exact_w = negotiated_logical_size.width * effective_plugin_scale.as_f64();
        let exact_h = negotiated_logical_size.height * effective_plugin_scale.as_f64();

        let raw_w = request.rounding_policy.round_dim(exact_w)?;
        let raw_h = request.rounding_policy.round_dim(exact_h)?;
        let raw_physical_size = PhysicalSize::new(raw_w, raw_h)?;

        let drift_w = (f64::from(raw_w) - exact_w).abs();
        let drift_h = (f64::from(raw_h) - exact_h).abs();
        let max_subpixel_drift_px = drift_w.max(drift_h);

        let (clamped_size, texture_limit_clamped) = clamp_physical_to_texture_limit(
            raw_physical_size,
            request.frame_budget.max_texture_dim,
            request.frame_budget.preserve_aspect_on_clamp,
        )?;

        let aligned_physical_size = match request.rounding_policy {
            RoundingPolicy::AlignToEven => {
                let aw = RoundingPolicy::AlignToEven
                    .round_dim(f64::from(clamped_size.width))?
                    .min(request.frame_budget.max_texture_dim);
                let ah = RoundingPolicy::AlignToEven
                    .round_dim(f64::from(clamped_size.height))?
                    .min(request.frame_budget.max_texture_dim);
                PhysicalSize::new(aw, ah)?
            }
            RoundingPolicy::AlignToMultiple(multiple) => {
                let aligned_w = if clamped_size.width.is_multiple_of(multiple) {
                    clamped_size.width
                } else {
                    let cand = RoundingPolicy::AlignToMultiple(multiple)
                        .round_dim(f64::from(clamped_size.width))?;
                    cand.min(request.frame_budget.max_texture_dim)
                };
                let aligned_h = if clamped_size.height.is_multiple_of(multiple) {
                    clamped_size.height
                } else {
                    let cand = RoundingPolicy::AlignToMultiple(multiple)
                        .round_dim(f64::from(clamped_size.height))?;
                    cand.min(request.frame_budget.max_texture_dim)
                };
                PhysicalSize::new(aligned_w, aligned_h)?
            }
            _ => clamped_size,
        };

        let pad_w = aligned_physical_size
            .width
            .saturating_sub(clamped_size.width);
        let pad_h = aligned_physical_size
            .height
            .saturating_sub(clamped_size.height);
        let padding = FrameInsets {
            left: 0,
            top: 0,
            right: pad_w,
            bottom: pad_h,
        };
        let viewport_rect = PhysicalRect::new(0, 0, clamped_size.width, clamped_size.height)?;

        let estimated_frame_bytes = request
            .frame_budget
            .check_frame_size(aligned_physical_size)?;

        let mut decision = NegotiationDecision {
            window_id: request.window_id.clone(),
            plugin_id: request.plugin_id.clone(),
            monitor_id: request.monitor_id,
            negotiated_logical_size,
            host_target_scale,
            effective_plugin_scale,
            compositor_scale,
            raw_physical_size,
            aligned_physical_size,
            viewport_rect,
            padding,
            estimated_frame_bytes,
            max_subpixel_drift_px,
            host_bitmap_scaling_required,
            discrete_scale_snapped,
            logical_bounds_clamped,
            texture_limit_clamped,
            checksum: 0,
        };
        decision.checksum = decision.compute_checksum();

        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.audit_log.insert(seq, decision.clone());
        while self.audit_log.len() > MAX_HISTORY_ENTRIES {
            if let Some(first_key) = self.audit_log.keys().next().copied() {
                self.audit_log.remove(&first_key);
            } else {
                break;
            }
        }
        Ok(decision)
    }

    pub fn history(&self) -> &BTreeMap<u64, NegotiationDecision> {
        &self.audit_log
    }

    pub fn clear_history(&mut self) {
        self.audit_log.clear();
    }

    pub fn build_report(&self) -> NegotiationAuditReport {
        let mut total_decisions = 0usize;
        let mut bitmap_scaling_count = 0usize;
        let mut discrete_snap_count = 0usize;
        let mut bounds_clamp_count = 0usize;
        let mut texture_clamp_count = 0usize;
        let mut max_memory_bytes = 0u64;
        let mut max_drift_px = 0.0f64;
        let mut distinct_scales = BTreeSet::new();
        let mut hash = FNV_OFFSET_BASIS;

        for (seq, decision) in &self.audit_log {
            total_decisions += 1;
            if decision.host_bitmap_scaling_required {
                bitmap_scaling_count += 1;
            }
            if decision.discrete_scale_snapped {
                discrete_snap_count += 1;
            }
            if decision.logical_bounds_clamped {
                bounds_clamp_count += 1;
            }
            if decision.texture_limit_clamped {
                texture_clamp_count += 1;
            }
            if decision.estimated_frame_bytes > max_memory_bytes {
                max_memory_bytes = decision.estimated_frame_bytes;
            }
            if decision.max_subpixel_drift_px > max_drift_px {
                max_drift_px = decision.max_subpixel_drift_px;
            }
            distinct_scales.insert(decision.effective_plugin_scale.bps());
            fnv1a_update_u64(&mut hash, *seq);
            fnv1a_update_u64(&mut hash, decision.checksum);
        }

        NegotiationAuditReport {
            total_decisions,
            bitmap_scaling_count,
            discrete_snap_count,
            bounds_clamp_count,
            texture_clamp_count,
            max_memory_bytes,
            max_drift_px,
            distinct_scales,
            report_checksum: hash,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationAuditReport {
    pub total_decisions: usize,
    pub bitmap_scaling_count: usize,
    pub discrete_snap_count: usize,
    pub bounds_clamp_count: usize,
    pub texture_clamp_count: usize,
    pub max_memory_bytes: u64,
    pub max_drift_px: f64,
    pub distinct_scales: BTreeSet<u32>,
    pub report_checksum: u64,
}

impl NegotiationAuditReport {
    pub fn format_manifest_zh(&self) -> String {
        format!(
            "ARCH_HIDPI_NEGOTIATION_REPORT_V1|决策总数={}|位图缩放={}|离散吸附={}|逻辑限幅={}|纹理限幅={}|峰值显存={}B|最大亚像素漂移={:.4}px|校验=0x{:016x}",
            self.total_decisions,
            self.bitmap_scaling_count,
            self.discrete_snap_count,
            self.bounds_clamp_count,
            self.texture_clamp_count,
            self.max_memory_bytes,
            self.max_drift_px,
            self.report_checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionOutcome {
    NoChange {
        active_monitor: u32,
        active_scale: ScaleFactor,
    },
    PendingDwell {
        active_monitor: u32,
        target_monitor: u32,
        remaining_ticks: u32,
    },
    Committed {
        from_monitor: u32,
        to_monitor: u32,
        old_scale: ScaleFactor,
        new_scale: ScaleFactor,
        scale_changed: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionTracker {
    active_monitor: u32,
    active_scale: ScaleFactor,
    pending_monitor: Option<u32>,
    pending_scale: Option<ScaleFactor>,
    pending_ticks: u32,
    required_dwell_ticks: u32,
}

impl TransitionTracker {
    pub fn new(
        initial_monitor: u32,
        initial_scale: ScaleFactor,
        required_dwell_ticks: u32,
    ) -> NegotiationResult<Self> {
        if initial_monitor == 0 {
            return Err(HidpiNegotiationError::EmptyMonitorId);
        }
        if required_dwell_ticks == 0 || required_dwell_ticks > 600 {
            return Err(HidpiNegotiationError::InvalidDwellTicks(
                required_dwell_ticks,
            ));
        }
        Ok(Self {
            active_monitor: initial_monitor,
            active_scale: initial_scale,
            pending_monitor: None,
            pending_scale: None,
            pending_ticks: 0,
            required_dwell_ticks,
        })
    }

    pub fn active_monitor(&self) -> u32 {
        self.active_monitor
    }

    pub fn active_scale(&self) -> ScaleFactor {
        self.active_scale
    }

    pub fn observe_monitor(
        &mut self,
        monitor_id: u32,
        scale: ScaleFactor,
    ) -> NegotiationResult<TransitionOutcome> {
        if monitor_id == 0 {
            return Err(HidpiNegotiationError::EmptyMonitorId);
        }
        if monitor_id == self.active_monitor {
            self.pending_monitor = None;
            self.pending_scale = None;
            self.pending_ticks = 0;
            if scale.bps() != self.active_scale.bps() {
                let old_scale = self.active_scale;
                self.active_scale = scale;
                return Ok(TransitionOutcome::Committed {
                    from_monitor: self.active_monitor,
                    to_monitor: monitor_id,
                    old_scale,
                    new_scale: scale,
                    scale_changed: true,
                });
            }
            return Ok(TransitionOutcome::NoChange {
                active_monitor: self.active_monitor,
                active_scale: self.active_scale,
            });
        }

        if self.pending_monitor == Some(monitor_id) {
            self.pending_ticks = self.pending_ticks.saturating_add(1);
            self.pending_scale = Some(scale);
        } else {
            self.pending_monitor = Some(monitor_id);
            self.pending_scale = Some(scale);
            self.pending_ticks = 1;
        }

        if self.pending_ticks >= self.required_dwell_ticks {
            let from_monitor = self.active_monitor;
            let old_scale = self.active_scale;
            let new_scale = match self.pending_scale {
                Some(s) => s,
                None => scale,
            };
            self.active_monitor = monitor_id;
            self.active_scale = new_scale;
            self.pending_monitor = None;
            self.pending_scale = None;
            self.pending_ticks = 0;
            Ok(TransitionOutcome::Committed {
                from_monitor,
                to_monitor: monitor_id,
                old_scale,
                new_scale,
                scale_changed: old_scale.bps() != new_scale.bps(),
            })
        } else {
            Ok(TransitionOutcome::PendingDwell {
                active_monitor: self.active_monitor,
                target_monitor: monitor_id,
                remaining_ticks: self.required_dwell_ticks - self.pending_ticks,
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatorPresetProfile {
    pub preset_id: String,
    pub display_name: String,
    pub host_awareness: HostDpiAwareness,
    pub plugin_capability: PluginScaleCapability,
    pub rounding_policy: RoundingPolicy,
    pub frame_budget: FrameBudgetPolicy,
}

#[derive(Debug, Clone, Default)]
pub struct NegotiatorPresetRegistry {
    presets: BTreeMap<String, NegotiatorPresetProfile>,
}

impl NegotiatorPresetRegistry {
    pub fn with_built_in_defaults() -> NegotiationResult<Self> {
        let mut registry = Self {
            presets: BTreeMap::new(),
        };

        let mut win_discrete = BTreeSet::new();
        win_discrete.insert(10_000);
        win_discrete.insert(12_500);
        win_discrete.insert(15_000);
        win_discrete.insert(17_500);
        win_discrete.insert(20_000);
        win_discrete.insert(25_000);

        registry.insert(NegotiatorPresetProfile {
            preset_id: "windows-pmv2-fractional".to_string(),
            display_name: "Windows Per-Monitor V2 分数缩放".to_string(),
            host_awareness: HostDpiAwareness::PerMonitorV2,
            plugin_capability: PluginScaleCapability::ContinuousRange {
                min_bps: 5_000,
                max_bps: 40_000,
            },
            rounding_policy: RoundingPolicy::RoundNearestHalfToEven,
            frame_budget: FrameBudgetPolicy::default(),
        });

        registry.insert(NegotiatorPresetProfile {
            preset_id: "windows-discrete-steps".to_string(),
            display_name: "Windows 标准档位离散缩放".to_string(),
            host_awareness: HostDpiAwareness::PerMonitorV2,
            plugin_capability: PluginScaleCapability::DiscreteScales(win_discrete),
            rounding_policy: RoundingPolicy::AlignToEven,
            frame_budget: FrameBudgetPolicy::default(),
        });

        registry.insert(NegotiatorPresetProfile {
            preset_id: "macos-retina-integer".to_string(),
            display_name: "macOS Retina 整数倍缩放".to_string(),
            host_awareness: HostDpiAwareness::MacOsBackingScale,
            plugin_capability: PluginScaleCapability::IntegerScalesOnly {
                min_factor: 1,
                max_factor: 3,
            },
            rounding_policy: RoundingPolicy::RoundNearestHalfUp,
            frame_budget: FrameBudgetPolicy {
                max_texture_dim: 16_384,
                max_frame_pixels: 33_554_432,
                max_frame_bytes: 268_435_456,
                bytes_per_pixel: 8,
                enforce_memory_budget: true,
                preserve_aspect_on_clamp: true,
            },
        });

        registry.insert(NegotiatorPresetProfile {
            preset_id: "wayland-fractional-aligned".to_string(),
            display_name: "Wayland 分数缩放偶数对齐".to_string(),
            host_awareness: HostDpiAwareness::WaylandFractional,
            plugin_capability: PluginScaleCapability::HostDrivenAutoScale,
            rounding_policy: RoundingPolicy::AlignToMultiple(8),
            frame_budget: FrameBudgetPolicy::default(),
        });

        registry.insert(NegotiatorPresetProfile {
            preset_id: "legacy-fixed-1x".to_string(),
            display_name: "传统固定 100% 缩放插件".to_string(),
            host_awareness: HostDpiAwareness::Unaware,
            plugin_capability: PluginScaleCapability::FixedScaleOnly(ScaleFactor::one()),
            rounding_policy: RoundingPolicy::Floor,
            frame_budget: FrameBudgetPolicy::default(),
        });

        for profile in registry.presets.values() {
            profile.plugin_capability.validate()?;
            profile.rounding_policy.validate()?;
            profile.frame_budget.validate()?;
        }

        Ok(registry)
    }

    pub fn insert(&mut self, profile: NegotiatorPresetProfile) {
        self.presets.insert(profile.preset_id.clone(), profile);
    }

    pub fn get(&self, preset_id: &str) -> NegotiationResult<&NegotiatorPresetProfile> {
        match self.presets.get(preset_id) {
            Some(found) => Ok(found),
            None => Err(HidpiNegotiationError::PresetNotFound(preset_id.to_string())),
        }
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn preset_ids(&self) -> BTreeSet<String> {
        self.presets.keys().cloned().collect()
    }
}

pub fn negotiate_fingerprint(
    decision: &NegotiationDecision,
    rounding: RoundingPolicy,
    awareness: HostDpiAwareness,
) -> u64 {
    let mut hash = decision.compute_checksum();
    fnv1a_update_u32(&mut hash, rounding.tag_id());
    fnv1a_update_u32(&mut hash, awareness.tag_id());
    hash
}

#[cfg(test)]
mod tests;
