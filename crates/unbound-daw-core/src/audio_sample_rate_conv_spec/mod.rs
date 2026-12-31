use core::error::Error;
use core::fmt;

pub const MAX_ALLOWED_CLOCK_DRIFT_PPM: f64 = 5_000.0;
pub const MAX_STOPBAND_ATTENUATION_DB: f64 = 200.0;
pub const MAX_PASSBAND_RIPPLE_DB: f64 = 1.0;
pub const MAX_TRANSITION_BANDWIDTH_RATIO: f64 = 0.5;
pub const MIN_DRAFT_STOPBAND_DB: f64 = 48.0;
pub const MIN_BALANCED_STOPBAND_DB: f64 = 80.0;
pub const MIN_MASTERING_STOPBAND_DB: f64 = 110.0;
pub const MIN_LINEAR_PHASE_STOPBAND_DB: f64 = 120.0;
pub const MAX_PHASE_ERROR_SAMPLES_LIMIT: f64 = 1_024.0;
pub const MAX_SUPPORTED_CHANNELS: usize = 256;
pub const MIN_QUANT_BITS: u32 = 16;
pub const MAX_QUANT_BITS: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SrcSpecError {
    UnsupportedSampleRate,
    ZeroRatioComponent,
    RatioOverflow,
    InvalidStopbandAttenuation,
    InvalidPassbandRipple,
    InvalidTransitionBandwidth,
    InvalidTapCount,
    LinearPhaseRequiresOddTaps,
    InvalidGroupDelay,
    InvalidBlockFrames,
    InvalidChannelCount,
    InvalidSampleByteWidth,
    InvalidClockDriftPpm,
    InvalidPhaseErrorBudget,
    InvalidQuantBits,
    BufferEstimateOverflow,
    RealtimeHeapAllocationForbidden,
    RealtimeHeapDeallocationForbidden,
    InsufficientPreallocatedScratch,
}

impl SrcSpecError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::UnsupportedSampleRate => "不支持的采样率参数，仅支持标准专业采样率档位",
            Self::ZeroRatioComponent => "采样率转换倍率分子与分母必须大于零",
            Self::RatioOverflow => "采样率转换倍率计算发生整数溢出",
            Self::InvalidStopbandAttenuation => "阻带衰减参数无效或未达到当前滤波器档位下限",
            Self::InvalidPassbandRipple => "通带纹波参数超出允许范围",
            Self::InvalidTransitionBandwidth => "过渡带宽度比例必须在开区间与零点五之间",
            Self::InvalidTapCount => "滤波器抽头数量无效或上下界关系错误",
            Self::LinearPhaseRequiresOddTaps => "线性相位滤波器最小抽头数必须为奇数",
            Self::InvalidGroupDelay => "群延迟帧数超出滤波器抽头允许范围",
            Self::InvalidBlockFrames => "音频缓冲块帧数必须大于零",
            Self::InvalidChannelCount => "声道数量超出实时音频契约支持范围",
            Self::InvalidSampleByteWidth => "采样字节宽度必须大于零",
            Self::InvalidClockDriftPpm => "时钟漂移百万分率参数非有限或超出允许上限",
            Self::InvalidPhaseErrorBudget => "相位累积误差预算非有限或超出允许范围",
            Self::InvalidQuantBits => "相位步进量化位宽超出支持范围",
            Self::BufferEstimateOverflow => "缓冲块帧数上界或字节数估算发生整数溢出",
            Self::RealtimeHeapAllocationForbidden => "实时模式严禁在音频回调中发生动态堆分配",
            Self::RealtimeHeapDeallocationForbidden => "实时模式严禁在音频回调中发生动态堆释放",
            Self::InsufficientPreallocatedScratch => "预分配草稿缓冲帧数不足以容纳输出上界",
        }
    }
}

impl fmt::Display for SrcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for SrcSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRate {
    Hz44100 = 44_100,
    Hz48000 = 48_000,
    Hz88200 = 88_200,
    Hz96000 = 96_000,
    Hz176400 = 176_400,
    Hz192000 = 192_000,
}

impl SampleRate {
    pub const ALL: [Self; 6] = [
        Self::Hz44100,
        Self::Hz48000,
        Self::Hz88200,
        Self::Hz96000,
        Self::Hz176400,
        Self::Hz192000,
    ];

    pub const fn as_hz(self) -> u32 {
        self as u32
    }

    pub const fn from_hz(hz: u32) -> Result<Self, SrcSpecError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(SrcSpecError::UnsupportedSampleRate),
        }
    }

    pub const fn is_base_44100_family(self) -> bool {
        matches!(self, Self::Hz44100 | Self::Hz88200 | Self::Hz176400)
    }

    pub const fn is_base_48000_family(self) -> bool {
        matches!(self, Self::Hz48000 | Self::Hz96000 | Self::Hz192000)
    }

    pub const fn same_clock_family(self, other: Self) -> bool {
        (self.is_base_44100_family() && other.is_base_44100_family())
            || (self.is_base_48000_family() && other.is_base_48000_family())
    }

    pub fn nyquist_hz(self) -> f64 {
        f64::from(self.as_hz()) * 0.5
    }
}

pub const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversionRatio {
    numerator: u64,
    denominator: u64,
}

impl ConversionRatio {
    pub const fn from_raw(numerator: u64, denominator: u64) -> Result<Self, SrcSpecError> {
        if numerator == 0 || denominator == 0 {
            return Err(SrcSpecError::ZeroRatioComponent);
        }
        let divisor = gcd_u64(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub const fn from_rates(source: SampleRate, target: SampleRate) -> Result<Self, SrcSpecError> {
        Self::from_raw(target.as_hz() as u64, source.as_hz() as u64)
    }

    pub const fn numerator(self) -> u64 {
        self.numerator
    }

    pub const fn denominator(self) -> u64 {
        self.denominator
    }

    pub const fn is_identity(self) -> bool {
        self.numerator == 1 && self.denominator == 1
    }

    pub const fn is_upsampling(self) -> bool {
        self.numerator > self.denominator
    }

    pub const fn is_downsampling(self) -> bool {
        self.numerator < self.denominator
    }

    pub const fn reciprocal(self) -> Self {
        Self {
            numerator: self.denominator,
            denominator: self.numerator,
        }
    }

    pub fn checked_compose(self, other: Self) -> Result<Self, SrcSpecError> {
        let d1 = gcd_u64(self.numerator, other.denominator);
        let d2 = gcd_u64(other.numerator, self.denominator);
        let num = (self.numerator / d1)
            .checked_mul(other.numerator / d2)
            .ok_or(SrcSpecError::RatioOverflow)?;
        let den = (self.denominator / d2)
            .checked_mul(other.denominator / d1)
            .ok_or(SrcSpecError::RatioOverflow)?;
        Self::from_raw(num, den)
    }

    pub fn as_f64(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTier {
    Draft,
    Balanced,
    Mastering,
    LinearPhase,
}

impl FilterTier {
    pub const ALL: [Self; 4] = [
        Self::Draft,
        Self::Balanced,
        Self::Mastering,
        Self::LinearPhase,
    ];

    pub const fn min_stopband_attenuation_db(self) -> f64 {
        match self {
            Self::Draft => MIN_DRAFT_STOPBAND_DB,
            Self::Balanced => MIN_BALANCED_STOPBAND_DB,
            Self::Mastering => MIN_MASTERING_STOPBAND_DB,
            Self::LinearPhase => MIN_LINEAR_PHASE_STOPBAND_DB,
        }
    }

    pub const fn default_spec(self) -> FilterTierSpec {
        match self {
            Self::Draft => FilterTierSpec {
                tier: self,
                group_delay_frames: 7,
                stopband_attenuation_db: 60.0,
                passband_ripple_db: 0.25,
                transition_bandwidth_ratio: 0.22,
                min_tap_count: 15,
                max_tap_count: 63,
                requires_realtime_alloc_free: true,
            },
            Self::Balanced => FilterTierSpec {
                tier: self,
                group_delay_frames: 31,
                stopband_attenuation_db: 96.0,
                passband_ripple_db: 0.05,
                transition_bandwidth_ratio: 0.12,
                min_tap_count: 63,
                max_tap_count: 255,
                requires_realtime_alloc_free: true,
            },
            Self::Mastering => FilterTierSpec {
                tier: self,
                group_delay_frames: 127,
                stopband_attenuation_db: 128.0,
                passband_ripple_db: 0.01,
                transition_bandwidth_ratio: 0.06,
                min_tap_count: 255,
                max_tap_count: 1_023,
                requires_realtime_alloc_free: true,
            },
            Self::LinearPhase => FilterTierSpec {
                tier: self,
                group_delay_frames: 255,
                stopband_attenuation_db: 144.0,
                passband_ripple_db: 0.005,
                transition_bandwidth_ratio: 0.04,
                min_tap_count: 511,
                max_tap_count: 4_095,
                requires_realtime_alloc_free: true,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterTierSpec {
    pub tier: FilterTier,
    pub group_delay_frames: u32,
    pub stopband_attenuation_db: f64,
    pub passband_ripple_db: f64,
    pub transition_bandwidth_ratio: f64,
    pub min_tap_count: u32,
    pub max_tap_count: u32,
    pub requires_realtime_alloc_free: bool,
}

impl FilterTierSpec {
    pub fn validate(&self) -> Result<(), SrcSpecError> {
        let min_stopband = self.tier.min_stopband_attenuation_db();
        if !self.stopband_attenuation_db.is_finite()
            || self.stopband_attenuation_db < min_stopband
            || self.stopband_attenuation_db > MAX_STOPBAND_ATTENUATION_DB
        {
            return Err(SrcSpecError::InvalidStopbandAttenuation);
        }
        if !self.passband_ripple_db.is_finite()
            || self.passband_ripple_db < 0.0
            || self.passband_ripple_db > MAX_PASSBAND_RIPPLE_DB
        {
            return Err(SrcSpecError::InvalidPassbandRipple);
        }
        if !self.transition_bandwidth_ratio.is_finite()
            || self.transition_bandwidth_ratio <= 0.0
            || self.transition_bandwidth_ratio > MAX_TRANSITION_BANDWIDTH_RATIO
        {
            return Err(SrcSpecError::InvalidTransitionBandwidth);
        }
        if self.min_tap_count == 0 || self.min_tap_count > self.max_tap_count {
            return Err(SrcSpecError::InvalidTapCount);
        }
        if matches!(self.tier, FilterTier::LinearPhase) && self.min_tap_count % 2 == 0 {
            return Err(SrcSpecError::LinearPhaseRequiresOddTaps);
        }
        let max_delay = self.max_tap_count;
        if self.group_delay_frames > max_delay {
            return Err(SrcSpecError::InvalidGroupDelay);
        }
        if matches!(self.tier, FilterTier::LinearPhase) {
            let expected_min_delay = (self.min_tap_count - 1) / 2;
            if self.group_delay_frames < expected_min_delay {
                return Err(SrcSpecError::InvalidGroupDelay);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionMode {
    Realtime,
    OfflineBounce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealtimeAllocContract {
    pub mode: ExecutionMode,
    pub allow_heap_alloc_in_callback: bool,
    pub allow_heap_dealloc_in_callback: bool,
    pub preallocated_scratch_frames: usize,
    pub max_channels: usize,
}

impl RealtimeAllocContract {
    pub const fn strict_realtime(preallocated_scratch_frames: usize, max_channels: usize) -> Self {
        Self {
            mode: ExecutionMode::Realtime,
            allow_heap_alloc_in_callback: false,
            allow_heap_dealloc_in_callback: false,
            preallocated_scratch_frames,
            max_channels,
        }
    }

    pub fn validate(&self, required_output_frames: usize) -> Result<(), SrcSpecError> {
        if self.max_channels == 0 || self.max_channels > MAX_SUPPORTED_CHANNELS {
            return Err(SrcSpecError::InvalidChannelCount);
        }
        if matches!(self.mode, ExecutionMode::Realtime) {
            if self.allow_heap_alloc_in_callback {
                return Err(SrcSpecError::RealtimeHeapAllocationForbidden);
            }
            if self.allow_heap_dealloc_in_callback {
                return Err(SrcSpecError::RealtimeHeapDeallocationForbidden);
            }
            if self.preallocated_scratch_frames < required_output_frames {
                return Err(SrcSpecError::InsufficientPreallocatedScratch);
            }
        }
        Ok(())
    }

    pub fn required_scratch_bytes(
        &self,
        required_output_frames: usize,
        bytes_per_sample: usize,
    ) -> Result<usize, SrcSpecError> {
        if self.max_channels == 0 || self.max_channels > MAX_SUPPORTED_CHANNELS {
            return Err(SrcSpecError::InvalidChannelCount);
        }
        if bytes_per_sample == 0 {
            return Err(SrcSpecError::InvalidSampleByteWidth);
        }
        self.max_channels
            .checked_mul(required_output_frames)
            .and_then(|samples| samples.checked_mul(bytes_per_sample))
            .ok_or(SrcSpecError::BufferEstimateOverflow)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkFrameBound {
    pub input_frames: usize,
    pub min_output_frames: usize,
    pub max_output_frames: usize,
    pub filter_margin_frames: usize,
    pub drift_margin_frames: usize,
}

pub fn estimate_output_frame_bound(
    input_frames: usize,
    ratio: ConversionRatio,
    filter_spec: &FilterTierSpec,
    max_clock_drift_ppm: f64,
) -> Result<ChunkFrameBound, SrcSpecError> {
    if input_frames == 0 {
        return Err(SrcSpecError::InvalidBlockFrames);
    }
    filter_spec.validate()?;
    if !max_clock_drift_ppm.is_finite()
        || max_clock_drift_ppm < 0.0
        || max_clock_drift_ppm > MAX_ALLOWED_CLOCK_DRIFT_PPM
    {
        return Err(SrcSpecError::InvalidClockDriftPpm);
    }

    let num = u128::from(ratio.numerator());
    let den = u128::from(ratio.denominator());
    let scaled = (input_frames as u128)
        .checked_mul(num)
        .ok_or(SrcSpecError::BufferEstimateOverflow)?;
    let floor_u128 = scaled / den;
    let rem = scaled % den;
    let ceil_u128 = if rem == 0 {
        floor_u128
    } else {
        floor_u128
            .checked_add(1)
            .ok_or(SrcSpecError::BufferEstimateOverflow)?
    };

    let min_output_frames =
        usize::try_from(floor_u128).map_err(|_| SrcSpecError::BufferEstimateOverflow)?;
    let nominal_ceil_frames =
        usize::try_from(ceil_u128).map_err(|_| SrcSpecError::BufferEstimateOverflow)?;

    let drift_frames_f64 = (nominal_ceil_frames as f64) * (max_clock_drift_ppm / 1_000_000.0);
    if !drift_frames_f64.is_finite() || drift_frames_f64 < 0.0 {
        return Err(SrcSpecError::InvalidClockDriftPpm);
    }
    let drift_margin_frames = ceil_non_negative_f64_to_usize(drift_frames_f64)?;
    let filter_margin_frames = (filter_spec.group_delay_frames as usize)
        .checked_add(1)
        .ok_or(SrcSpecError::BufferEstimateOverflow)?;
    let max_output_frames = nominal_ceil_frames
        .checked_add(drift_margin_frames)
        .and_then(|v| v.checked_add(filter_margin_frames))
        .ok_or(SrcSpecError::BufferEstimateOverflow)?;

    Ok(ChunkFrameBound {
        input_frames,
        min_output_frames,
        max_output_frames,
        filter_margin_frames,
        drift_margin_frames,
    })
}

fn ceil_non_negative_f64_to_usize(value: f64) -> Result<usize, SrcSpecError> {
    if !value.is_finite() || value < 0.0 {
        return Err(SrcSpecError::BufferEstimateOverflow);
    }
    let rounded = value.ceil();
    if rounded > usize::MAX as f64 {
        return Err(SrcSpecError::BufferEstimateOverflow);
    }
    Ok(rounded as usize)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftPhaseBudget {
    pub max_clock_drift_ppm: f64,
    pub max_phase_error_samples: f64,
    pub accumulated_error_per_block_samples: f64,
    pub estimated_frames_before_resync: u64,
}

pub fn evaluate_drift_phase_budget(
    input_block_frames: usize,
    ratio: ConversionRatio,
    max_clock_drift_ppm: f64,
    max_phase_error_samples: f64,
) -> Result<DriftPhaseBudget, SrcSpecError> {
    if input_block_frames == 0 {
        return Err(SrcSpecError::InvalidBlockFrames);
    }
    if !max_clock_drift_ppm.is_finite()
        || max_clock_drift_ppm < 0.0
        || max_clock_drift_ppm > MAX_ALLOWED_CLOCK_DRIFT_PPM
    {
        return Err(SrcSpecError::InvalidClockDriftPpm);
    }
    if !max_phase_error_samples.is_finite()
        || max_phase_error_samples <= 0.0
        || max_phase_error_samples > MAX_PHASE_ERROR_SAMPLES_LIMIT
    {
        return Err(SrcSpecError::InvalidPhaseErrorBudget);
    }

    let drift_ratio = max_clock_drift_ppm / 1_000_000.0;
    let nominal_out_per_block = (input_block_frames as f64) * ratio.as_f64();
    let accumulated_error_per_block_samples = nominal_out_per_block * drift_ratio;
    if !accumulated_error_per_block_samples.is_finite() {
        return Err(SrcSpecError::InvalidPhaseErrorBudget);
    }

    let estimated_frames_before_resync = if drift_ratio == 0.0 {
        u64::MAX
    } else {
        let frames_f64 = max_phase_error_samples / drift_ratio;
        if !frames_f64.is_finite() || frames_f64 >= u64::MAX as f64 {
            u64::MAX
        } else {
            frames_f64.floor() as u64
        }
    };

    Ok(DriftPhaseBudget {
        max_clock_drift_ppm,
        max_phase_error_samples,
        accumulated_error_per_block_samples,
        estimated_frames_before_resync,
    })
}

pub fn phase_step_quantization_error(
    ratio: ConversionRatio,
    quant_bits: u32,
) -> Result<f64, SrcSpecError> {
    if !(MIN_QUANT_BITS..=MAX_QUANT_BITS).contains(&quant_bits) {
        return Err(SrcSpecError::InvalidQuantBits);
    }
    let scale = (1u128 << quant_bits) as f64;
    let ideal_step = ratio.reciprocal().as_f64();
    let half_ulp = 0.5 / scale;
    let err = half_ulp.max(ideal_step * half_ulp * 0.0);
    if !err.is_finite() {
        return Err(SrcSpecError::InvalidPhaseErrorBudget);
    }
    Ok(err)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SrcContractSpec {
    pub source_rate: SampleRate,
    pub target_rate: SampleRate,
    pub filter_spec: FilterTierSpec,
    pub alloc_contract: RealtimeAllocContract,
    pub input_block_frames: usize,
    pub bytes_per_sample: usize,
    pub max_clock_drift_ppm: f64,
    pub max_phase_error_samples: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SrcContractReport {
    pub ratio: ConversionRatio,
    pub same_clock_family: bool,
    pub frame_bound: ChunkFrameBound,
    pub drift_budget: DriftPhaseBudget,
    pub required_scratch_bytes: usize,
    pub is_realtime_alloc_free: bool,
}

impl SrcContractSpec {
    pub fn validate(&self) -> Result<SrcContractReport, SrcSpecError> {
        let ratio = ConversionRatio::from_rates(self.source_rate, self.target_rate)?;
        self.filter_spec.validate()?;
        let frame_bound = estimate_output_frame_bound(
            self.input_block_frames,
            ratio,
            &self.filter_spec,
            self.max_clock_drift_ppm,
        )?;
        let drift_budget = evaluate_drift_phase_budget(
            self.input_block_frames,
            ratio,
            self.max_clock_drift_ppm,
            self.max_phase_error_samples,
        )?;
        self.alloc_contract
            .validate(frame_bound.max_output_frames)?;
        let required_scratch_bytes = self
            .alloc_contract
            .required_scratch_bytes(frame_bound.max_output_frames, self.bytes_per_sample)?;
        let is_realtime_alloc_free = !self.alloc_contract.allow_heap_alloc_in_callback
            && !self.alloc_contract.allow_heap_dealloc_in_callback;

        Ok(SrcContractReport {
            ratio,
            same_clock_family: self.source_rate.same_clock_family(self.target_rate),
            frame_bound,
            drift_budget,
            required_scratch_bytes,
            is_realtime_alloc_free,
        })
    }
}

#[cfg(test)]
mod tests;
