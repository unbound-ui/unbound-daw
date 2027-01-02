#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MIN_PPQ: u16 = 96;
const MAX_PPQ: u16 = 15_360;
const MIN_BEATS_PER_BAR: u8 = 1;
const MAX_BEATS_PER_BAR: u8 = 16;
const MIN_THRESHOLD_DBFS: f64 = -96.0;
const MAX_THRESHOLD_DBFS: f64 = 0.0;
const MIN_SLICE_INTERVAL_MS: f64 = 5.0;
const MAX_SLICE_INTERVAL_MS: f64 = 2_000.0;
const MIN_WINDOW_SIZE_FRAMES: usize = 32;
const MAX_WINDOW_SIZE_FRAMES: usize = 8_192;
const MIN_HOP_SIZE_FRAMES: usize = 16;
const MAX_ZERO_CROSSING_SEARCH_FRAMES: usize = 2_048;
const MAX_ALLOWED_SLICE_COUNT: usize = 4_096;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_PATTERN_BARS: u8 = 1;
const MAX_PATTERN_BARS: u8 = 16;
const MIN_GROOVE_OFFSET_RATIO: f64 = 0.05;
const MAX_GROOVE_OFFSET_RATIO: f64 = 0.5;
const MIN_VELOCITY_SCALE: f64 = 0.1;
const MAX_VELOCITY_SCALE: f64 = 2.0;
const SILENCE_AMPLITUDE_FLOOR: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AudioClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SliceMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GrooveTemplateId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiTrackId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransientSliceGrooveError {
    EmptyAudioBuffer,
    NonFiniteAudioSample {
        index: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm_milli: u32,
    },
    InvalidPpq {
        ppq: u16,
    },
    InvalidTimeSignature {
        beats_per_bar: u8,
        beat_unit: u8,
    },
    NonFiniteConfigParameter {
        field_zh: &'static str,
    },
    ConfigOutOfRange {
        field_zh: &'static str,
    },
    InvalidWindowHopRelation {
        window_size: usize,
        hop_size: usize,
    },
    InvalidMidiValue {
        field_zh: &'static str,
        value: u8,
    },
    InvalidDurationBounds {
        min_ticks: u64,
        max_ticks: u64,
    },
    InvalidSpectralSplit {
        low_split: FloatBits,
        high_split: FloatBits,
    },
    MarkerOutOfBounds {
        frame_position: u64,
        total_frames: u64,
    },
    DuplicateMarkerPosition {
        frame_position: u64,
    },
    MarkerNotFound {
        marker_id: SliceMarkerId,
    },
    MarkerLocked {
        marker_id: SliceMarkerId,
    },
    NoSliceMarkersAvailable,
    EmptyTemplateName,
    TickOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FloatBits(pub u64);

impl Display for TransientSliceGrooveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyAudioBuffer => write!(f, "音频采样缓冲区为空，无法执行瞬态切片检测"),
            Self::NonFiniteAudioSample { index } => {
                write!(f, "音频采样索引 {index} 包含非有限浮点数值")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} 赫兹超出允许范围（8000 至 384000 赫兹）"
                )
            }
            Self::InvalidTempo { bpm_milli } => {
                write!(
                    f,
                    "速度值 {bpm_milli} 毫拍每分钟超出允许范围（20000 至 400000）"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数 {ppq} 超出允许范围（96 至 15360）")
            }
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => {
                write!(
                    f,
                    "拍号 {beats_per_bar}/{beat_unit} 无效，每小节拍数须为 1 至 16 且拍号分母须为 2、4、8 或 16"
                )
            }
            Self::NonFiniteConfigParameter { field_zh } => {
                write!(f, "配置参数“{field_zh}”包含非有限数值")
            }
            Self::ConfigOutOfRange { field_zh } => {
                write!(f, "配置参数“{field_zh}”超出有效范围")
            }
            Self::InvalidWindowHopRelation {
                window_size,
                hop_size,
            } => {
                write!(f, "分析步长 {hop_size} 帧不得大于分析窗口 {window_size} 帧")
            }
            Self::InvalidMidiValue { field_zh, value } => {
                write!(f, "MIDI 参数“{field_zh}”数值 {value} 超出协议上限")
            }
            Self::InvalidDurationBounds {
                min_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "音符时值区间无效：最小时值 {min_ticks} 刻度大于最大时值 {max_ticks} 刻度或为零"
                )
            }
            Self::InvalidSpectralSplit { .. } => {
                write!(
                    f,
                    "频谱亮度分频阈值无效，低频分界必须严格小于高频分界且位于 0 到 1 之间"
                )
            }
            Self::MarkerOutOfBounds {
                frame_position,
                total_frames,
            } => {
                write!(
                    f,
                    "切片标记位置 {frame_position} 帧超出音频总长度 {total_frames} 帧"
                )
            }
            Self::DuplicateMarkerPosition { frame_position } => {
                write!(f, "位置 {frame_position} 帧已存在切片标记，禁止重复创建")
            }
            Self::MarkerNotFound { marker_id } => {
                write!(f, "找不到编号为 {} 的切片标记", marker_id.0)
            }
            Self::MarkerLocked { marker_id } => {
                write!(f, "切片标记 {} 已锁定，无法移动或删除", marker_id.0)
            }
            Self::NoSliceMarkersAvailable => {
                write!(f, "当前没有可用的切片标记，无法导出鼓组音符或提取律动模板")
            }
            Self::EmptyTemplateName => write!(f, "律动模板名称不能为空白文本"),
            Self::TickOverflow => write!(f, "时间线刻度换算发生整数溢出"),
        }
    }
}

impl Error for TransientSliceGrooveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum GrooveGridDivision {
    Quarter,
    Eighth,
    #[default]
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl GrooveGridDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符网格",
            Self::Eighth => "八分音符网格",
            Self::Sixteenth => "十六分音符网格",
            Self::ThirtySecond => "三十二分音符网格",
            Self::EighthTriplet => "八分三连音网格",
            Self::SixteenthTriplet => "十六分三连音网格",
        }
    }

    pub fn subdivisions_per_quarter(self) -> u64 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Sixteenth => 4,
            Self::ThirtySecond => 8,
            Self::EighthTriplet => 3,
            Self::SixteenthTriplet => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTimebase {
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
    pub ppq: u16,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl Default for AudioTimebase {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            ppq: 960,
            beats_per_bar: 4,
            beat_unit: 4,
        }
    }
}

impl AudioTimebase {
    pub fn validate(&self) -> Result<(), TransientSliceGrooveError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TransientSliceGrooveError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.bpm_milli < MIN_BPM_MILLI || self.bpm_milli > MAX_BPM_MILLI {
            return Err(TransientSliceGrooveError::InvalidTempo {
                bpm_milli: self.bpm_milli,
            });
        }
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(TransientSliceGrooveError::InvalidPpq { ppq: self.ppq });
        }
        let valid_unit = matches!(self.beat_unit, 2 | 4 | 8 | 16);
        if self.beats_per_bar < MIN_BEATS_PER_BAR
            || self.beats_per_bar > MAX_BEATS_PER_BAR
            || !valid_unit
        {
            return Err(TransientSliceGrooveError::InvalidTimeSignature {
                beats_per_bar: self.beats_per_bar,
                beat_unit: self.beat_unit,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(&self) -> u64 {
        let quarter_ticks = u64::from(self.ppq);
        let scaled = quarter_ticks.saturating_mul(4);
        let beat_ticks = scaled / u64::from(self.beat_unit.max(1));
        beat_ticks.saturating_mul(u64::from(self.beats_per_bar))
    }

    pub fn grid_step_ticks(&self, division: GrooveGridDivision) -> u64 {
        let denom = division.subdivisions_per_quarter();
        let step = u64::from(self.ppq) / denom;
        step.max(1)
    }

    pub fn frames_to_ticks(&self, frames: u64) -> Result<u64, TransientSliceGrooveError> {
        self.validate()?;
        let numerator = u128::from(frames)
            .checked_mul(u128::from(self.bpm_milli))
            .and_then(|v| v.checked_mul(u128::from(self.ppq)))
            .ok_or(TransientSliceGrooveError::TickOverflow)?;
        let denominator = u128::from(self.sample_rate_hz) * 60_000_u128;
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| TransientSliceGrooveError::TickOverflow)
    }

    pub fn ticks_to_frames(&self, ticks: u64) -> Result<u64, TransientSliceGrooveError> {
        self.validate()?;
        let numerator = u128::from(ticks)
            .checked_mul(u128::from(self.sample_rate_hz))
            .and_then(|v| v.checked_mul(60_000_u128))
            .ok_or(TransientSliceGrooveError::TickOverflow)?;
        let denominator = u128::from(self.bpm_milli) * u128::from(self.ppq);
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| TransientSliceGrooveError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransientAnalysisAlgorithm {
    EnergyFlux,
    HighFrequencyContent,
    #[default]
    ComplexOnsetHybrid,
}

impl TransientAnalysisAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EnergyFlux => "能量通量瞬态检测",
            Self::HighFrequencyContent => "高频能量突增检测",
            Self::ComplexOnsetHybrid => "复合包络高频混合检测",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientDetectionConfig {
    pub algorithm: TransientAnalysisAlgorithm,
    pub sensitivity: f64,
    pub threshold_dbfs: f64,
    pub min_slice_interval_ms: f64,
    pub window_size_frames: usize,
    pub hop_size_frames: usize,
    pub zero_crossing_search_frames: usize,
    pub max_slice_count: usize,
}

impl Default for TransientDetectionConfig {
    fn default() -> Self {
        Self {
            algorithm: TransientAnalysisAlgorithm::ComplexOnsetHybrid,
            sensitivity: 0.65,
            threshold_dbfs: -36.0,
            min_slice_interval_ms: 45.0,
            window_size_frames: 256,
            hop_size_frames: 64,
            zero_crossing_search_frames: 128,
            max_slice_count: 512,
        }
    }
}

impl TransientDetectionConfig {
    pub fn validate(&self) -> Result<(), TransientSliceGrooveError> {
        ensure_finite(self.sensitivity, "瞬态灵敏度")?;
        if !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "瞬态灵敏度",
            });
        }
        ensure_finite(self.threshold_dbfs, "静音门限分贝")?;
        if !(MIN_THRESHOLD_DBFS..=MAX_THRESHOLD_DBFS).contains(&self.threshold_dbfs) {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "静音门限分贝",
            });
        }
        ensure_finite(self.min_slice_interval_ms, "最小切片间隔毫秒")?;
        if !(MIN_SLICE_INTERVAL_MS..=MAX_SLICE_INTERVAL_MS).contains(&self.min_slice_interval_ms) {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "最小切片间隔毫秒",
            });
        }
        if self.window_size_frames < MIN_WINDOW_SIZE_FRAMES
            || self.window_size_frames > MAX_WINDOW_SIZE_FRAMES
        {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "分析窗口帧数",
            });
        }
        if self.hop_size_frames < MIN_HOP_SIZE_FRAMES {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "分析步长帧数",
            });
        }
        if self.hop_size_frames > self.window_size_frames {
            return Err(TransientSliceGrooveError::InvalidWindowHopRelation {
                window_size: self.window_size_frames,
                hop_size: self.hop_size_frames,
            });
        }
        if self.zero_crossing_search_frames > MAX_ZERO_CROSSING_SEARCH_FRAMES {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "零交叉吸附搜索半径",
            });
        }
        if self.max_slice_count == 0 || self.max_slice_count > MAX_ALLOWED_SLICE_COUNT {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "最大切片数量上限",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceMarkerOrigin {
    AutoDetected,
    UserInserted,
    UserAdjusted,
}

impl SliceMarkerOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoDetected => "自动瞬态检测",
            Self::UserInserted => "手动添加标记",
            Self::UserAdjusted => "手动微调位置",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceMarker {
    pub id: SliceMarkerId,
    pub frame_position: u64,
    pub tick_position: u64,
    pub peak_amplitude: f64,
    pub peak_dbfs: f64,
    pub spectral_brightness: f64,
    pub confidence: f64,
    pub locked: bool,
    pub origin: SliceMarkerOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSliceInterval {
    pub marker_id: SliceMarkerId,
    pub slice_index: usize,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientAnalysisReport {
    pub clip_id: AudioClipId,
    pub total_frames: u64,
    pub algorithm: TransientAnalysisAlgorithm,
    pub markers: Vec<SliceMarker>,
    pub noise_floor_dbfs: f64,
    pub diagnostic_summary_zh: String,
}

pub struct TransientDetector;

impl TransientDetector {
    pub fn detect(
        clip_id: AudioClipId,
        samples: &[f32],
        timebase: &AudioTimebase,
        config: &TransientDetectionConfig,
    ) -> Result<TransientAnalysisReport, TransientSliceGrooveError> {
        if samples.is_empty() {
            return Err(TransientSliceGrooveError::EmptyAudioBuffer);
        }
        timebase.validate()?;
        config.validate()?;
        for (index, &sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(TransientSliceGrooveError::NonFiniteAudioSample { index });
            }
        }

        let total_frames = samples.len();
        let window = config.window_size_frames.min(total_frames).max(1);
        let hop = config.hop_size_frames.min(window).max(1);
        let threshold_linear = dbfs_to_linear(config.threshold_dbfs);
        let min_gap_frames = ((config.min_slice_interval_ms * f64::from(timebase.sample_rate_hz))
            / 1_000.0)
            .round()
            .max(1.0) as usize;

        let mut frame_starts = Vec::new();
        let mut rms_values = Vec::new();
        let mut hf_values = Vec::new();
        let mut peak_values = Vec::new();
        let mut pos = 0_usize;
        while pos < total_frames {
            let end = (pos + window).min(total_frames);
            let slice = &samples[pos..end];
            let (rms, hf, peak) = measure_window_features(slice);
            frame_starts.push(pos);
            rms_values.push(rms);
            hf_values.push(hf);
            peak_values.push(peak);
            if end == total_frames {
                break;
            }
            pos = pos.saturating_add(hop);
        }

        let mut novelty = Vec::with_capacity(frame_starts.len());
        for idx in 0..frame_starts.len() {
            let prev_rms = if idx == 0 { 0.0 } else { rms_values[idx - 1] };
            let prev_hf = if idx == 0 { 0.0 } else { hf_values[idx - 1] };
            let energy_flux = (rms_values[idx] - prev_rms).max(0.0);
            let hf_flux = (hf_values[idx] - prev_hf).max(0.0);
            let score = match config.algorithm {
                TransientAnalysisAlgorithm::EnergyFlux => energy_flux,
                TransientAnalysisAlgorithm::HighFrequencyContent => hf_flux,
                TransientAnalysisAlgorithm::ComplexOnsetHybrid => {
                    0.55 * energy_flux + 0.45 * hf_flux
                }
            };
            novelty.push(score);
        }

        let mean_novelty = if novelty.is_empty() {
            0.0
        } else {
            novelty.iter().sum::<f64>() / (novelty.len() as f64)
        };
        let sensitivity_multiplier = 2.6 - 2.1 * config.sensitivity;
        let adaptive_floor = (mean_novelty * sensitivity_multiplier).max(threshold_linear * 0.25);

        let mut markers = Vec::new();
        let mut last_accepted_frame: Option<usize> = None;
        let mut next_id = 1_u64;

        for idx in 0..novelty.len() {
            if markers.len() >= config.max_slice_count {
                break;
            }
            let cur_score = novelty[idx];
            if cur_score < adaptive_floor || peak_values[idx] < threshold_linear {
                continue;
            }
            let prev_score = if idx == 0 { 0.0 } else { novelty[idx - 1] };
            let next_score = if idx + 1 >= novelty.len() {
                0.0
            } else {
                novelty[idx + 1]
            };
            let is_local_peak =
                cur_score >= prev_score && cur_score >= next_score && cur_score > 0.0;
            if !is_local_peak {
                continue;
            }

            let raw_frame =
                refine_onset_frame(samples, frame_starts[idx], window, threshold_linear);
            let snapped_frame =
                snap_to_zero_crossing(samples, raw_frame, config.zero_crossing_search_frames);
            if let Some(prev_frame) = last_accepted_frame {
                if snapped_frame <= prev_frame || snapped_frame - prev_frame < min_gap_frames {
                    continue;
                }
            }

            let analysis_end = (snapped_frame + window * 2).min(total_frames);
            let segment = &samples[snapped_frame..analysis_end];
            let peak_amp = measure_peak(segment).clamp(0.0, 1.0);
            let peak_dbfs = linear_to_dbfs(peak_amp);
            let brightness = measure_spectral_brightness(segment);
            let confidence = (cur_score / (cur_score + adaptive_floor + 1e-9)).clamp(0.0, 1.0);
            let frame_u64 = snapped_frame as u64;
            let tick_position = timebase.frames_to_ticks(frame_u64)?;

            markers.push(SliceMarker {
                id: SliceMarkerId(next_id),
                frame_position: frame_u64,
                tick_position,
                peak_amplitude: peak_amp,
                peak_dbfs,
                spectral_brightness: brightness,
                confidence,
                locked: false,
                origin: SliceMarkerOrigin::AutoDetected,
            });
            next_id = next_id.saturating_add(1);
            last_accepted_frame = Some(snapped_frame);
        }

        let min_rms = rms_values.iter().copied().fold(f64::INFINITY, f64::min);
        let noise_floor_dbfs = if min_rms.is_finite() {
            linear_to_dbfs(min_rms)
        } else {
            MIN_THRESHOLD_DBFS
        };

        let diagnostic_summary_zh = format!(
            "已完成{}，共分析 {} 帧并检出 {} 个有效瞬态切片标记",
            config.algorithm.label_zh(),
            total_frames,
            markers.len()
        );

        Ok(TransientAnalysisReport {
            clip_id,
            total_frames: total_frames as u64,
            algorithm: config.algorithm,
            markers,
            noise_floor_dbfs,
            diagnostic_summary_zh,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceMarkerSession {
    clip_id: AudioClipId,
    total_frames: u64,
    timebase: AudioTimebase,
    markers: BTreeMap<SliceMarkerId, SliceMarker>,
    occupied_frames: BTreeSet<u64>,
    next_marker_id: u64,
    revision: u64,
}

impl SliceMarkerSession {
    pub fn from_report(
        report: &TransientAnalysisReport,
        timebase: AudioTimebase,
    ) -> Result<Self, TransientSliceGrooveError> {
        timebase.validate()?;
        let mut markers = BTreeMap::new();
        let mut occupied_frames = BTreeSet::new();
        let mut max_id = 0_u64;
        for marker in &report.markers {
            if marker.frame_position >= report.total_frames {
                return Err(TransientSliceGrooveError::MarkerOutOfBounds {
                    frame_position: marker.frame_position,
                    total_frames: report.total_frames,
                });
            }
            if !occupied_frames.insert(marker.frame_position) {
                return Err(TransientSliceGrooveError::DuplicateMarkerPosition {
                    frame_position: marker.frame_position,
                });
            }
            max_id = max_id.max(marker.id.0);
            markers.insert(marker.id, marker.clone());
        }
        Ok(Self {
            clip_id: report.clip_id,
            total_frames: report.total_frames,
            timebase,
            markers,
            occupied_frames,
            next_marker_id: max_id.saturating_add(1),
            revision: 1,
        })
    }

    pub fn clip_id(&self) -> AudioClipId {
        self.clip_id
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn timebase(&self) -> AudioTimebase {
        self.timebase
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn insert_manual_marker(
        &mut self,
        frame_position: u64,
        peak_amplitude: f64,
        spectral_brightness: f64,
    ) -> Result<SliceMarker, TransientSliceGrooveError> {
        ensure_finite(peak_amplitude, "切片峰值振幅")?;
        ensure_finite(spectral_brightness, "频谱亮度特征")?;
        if frame_position >= self.total_frames {
            return Err(TransientSliceGrooveError::MarkerOutOfBounds {
                frame_position,
                total_frames: self.total_frames,
            });
        }
        if self.occupied_frames.contains(&frame_position) {
            return Err(TransientSliceGrooveError::DuplicateMarkerPosition { frame_position });
        }
        let clamped_peak = peak_amplitude.clamp(0.0, 1.0);
        let clamped_bright = spectral_brightness.clamp(0.0, 1.0);
        let tick_position = self.timebase.frames_to_ticks(frame_position)?;
        let marker = SliceMarker {
            id: SliceMarkerId(self.next_marker_id),
            frame_position,
            tick_position,
            peak_amplitude: clamped_peak,
            peak_dbfs: linear_to_dbfs(clamped_peak),
            spectral_brightness: clamped_bright,
            confidence: 1.0,
            locked: false,
            origin: SliceMarkerOrigin::UserInserted,
        };
        self.next_marker_id = self.next_marker_id.saturating_add(1);
        self.occupied_frames.insert(frame_position);
        self.markers.insert(marker.id, marker.clone());
        self.revision = self.revision.saturating_add(1);
        Ok(marker)
    }

    pub fn set_marker_locked(
        &mut self,
        marker_id: SliceMarkerId,
        locked: bool,
    ) -> Result<(), TransientSliceGrooveError> {
        let Some(marker) = self.markers.get_mut(&marker_id) else {
            return Err(TransientSliceGrooveError::MarkerNotFound { marker_id });
        };
        marker.locked = locked;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn move_marker(
        &mut self,
        marker_id: SliceMarkerId,
        new_frame_position: u64,
    ) -> Result<SliceMarker, TransientSliceGrooveError> {
        if new_frame_position >= self.total_frames {
            return Err(TransientSliceGrooveError::MarkerOutOfBounds {
                frame_position: new_frame_position,
                total_frames: self.total_frames,
            });
        }
        let Some(existing) = self.markers.get(&marker_id) else {
            return Err(TransientSliceGrooveError::MarkerNotFound { marker_id });
        };
        if existing.locked {
            return Err(TransientSliceGrooveError::MarkerLocked { marker_id });
        }
        if existing.frame_position != new_frame_position
            && self.occupied_frames.contains(&new_frame_position)
        {
            return Err(TransientSliceGrooveError::DuplicateMarkerPosition {
                frame_position: new_frame_position,
            });
        }
        let new_tick = self.timebase.frames_to_ticks(new_frame_position)?;
        let old_frame = existing.frame_position;
        self.occupied_frames.remove(&old_frame);
        self.occupied_frames.insert(new_frame_position);
        let Some(marker) = self.markers.get_mut(&marker_id) else {
            return Err(TransientSliceGrooveError::MarkerNotFound { marker_id });
        };
        marker.frame_position = new_frame_position;
        marker.tick_position = new_tick;
        marker.origin = SliceMarkerOrigin::UserAdjusted;
        let updated = marker.clone();
        self.revision = self.revision.saturating_add(1);
        Ok(updated)
    }

    pub fn remove_marker(
        &mut self,
        marker_id: SliceMarkerId,
    ) -> Result<SliceMarker, TransientSliceGrooveError> {
        let Some(existing) = self.markers.get(&marker_id) else {
            return Err(TransientSliceGrooveError::MarkerNotFound { marker_id });
        };
        if existing.locked {
            return Err(TransientSliceGrooveError::MarkerLocked { marker_id });
        }
        let Some(removed) = self.markers.remove(&marker_id) else {
            return Err(TransientSliceGrooveError::MarkerNotFound { marker_id });
        };
        self.occupied_frames.remove(&removed.frame_position);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn ordered_markers(&self) -> Vec<SliceMarker> {
        let mut list: Vec<SliceMarker> = self.markers.values().cloned().collect();
        list.sort_by_key(|m| (m.frame_position, m.id));
        list
    }

    pub fn slice_intervals(&self) -> Result<Vec<AudioSliceInterval>, TransientSliceGrooveError> {
        let ordered = self.ordered_markers();
        if ordered.is_empty() {
            return Ok(Vec::new());
        }
        let total_ticks = self.timebase.frames_to_ticks(self.total_frames)?;
        let mut intervals = Vec::with_capacity(ordered.len());
        for (idx, marker) in ordered.iter().enumerate() {
            let (end_frame, end_tick) = if idx + 1 < ordered.len() {
                (
                    ordered[idx + 1].frame_position,
                    ordered[idx + 1].tick_position,
                )
            } else {
                (self.total_frames, total_ticks)
            };
            intervals.push(AudioSliceInterval {
                marker_id: marker.id,
                slice_index: idx,
                start_frame: marker.frame_position,
                end_frame,
                start_tick: marker.tick_position,
                end_tick: end_tick.max(marker.tick_position),
            });
        }
        Ok(intervals)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrumKitRole {
    Kick,
    Snare,
    ClosedHiHat,
    OpenHiHat,
    Tom,
    Percussion,
    CustomSlice,
}

impl DrumKitRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::ClosedHiHat => "闭镲",
            Self::OpenHiHat => "开镲",
            Self::Tom => "通鼓",
            Self::Percussion => "打击乐",
            Self::CustomSlice => "自定义切片",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumKitMappingMode {
    ChromaticFromNote {
        base_note: u8,
    },
    SingleNote {
        note: u8,
        role: DrumKitRole,
    },
    SpectralDrumClassify {
        kick_note: u8,
        snare_note: u8,
        hihat_note: u8,
        low_split: f64,
        high_split: f64,
    },
    ExplicitSliceMap {
        slice_to_note: BTreeMap<usize, u8>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VelocityMappingCurve {
    #[default]
    Linear,
    Logarithmic,
    Compressed,
    Fixed(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumKitExportConfig {
    pub target_track_id: MidiTrackId,
    pub midi_channel: u8,
    pub mapping_mode: DrumKitMappingMode,
    pub fallback_note: u8,
    pub velocity_curve: VelocityMappingCurve,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub min_note_duration_ticks: u64,
    pub max_note_duration_ticks: u64,
    pub legato_trim_overlap: bool,
    pub quantize_strength: f64,
    pub quantize_grid: GrooveGridDivision,
}

impl Default for DrumKitExportConfig {
    fn default() -> Self {
        Self {
            target_track_id: MidiTrackId(1),
            midi_channel: 9,
            mapping_mode: DrumKitMappingMode::SpectralDrumClassify {
                kick_note: 36,
                snare_note: 38,
                hihat_note: 42,
                low_split: 0.14,
                high_split: 0.42,
            },
            fallback_note: 36,
            velocity_curve: VelocityMappingCurve::Linear,
            min_velocity: 24,
            max_velocity: 127,
            min_note_duration_ticks: 60,
            max_note_duration_ticks: 480,
            legato_trim_overlap: true,
            quantize_strength: 0.0,
            quantize_grid: GrooveGridDivision::Sixteenth,
        }
    }
}

impl DrumKitExportConfig {
    pub fn validate(&self) -> Result<(), TransientSliceGrooveError> {
        if self.midi_channel > MAX_MIDI_CHANNEL {
            return Err(TransientSliceGrooveError::InvalidMidiValue {
                field_zh: "MIDI 通道号",
                value: self.midi_channel,
            });
        }
        if self.fallback_note > MAX_MIDI_NOTE {
            return Err(TransientSliceGrooveError::InvalidMidiValue {
                field_zh: "默认回退音高",
                value: self.fallback_note,
            });
        }
        if self.min_velocity == 0 || self.min_velocity > MAX_MIDI_NOTE {
            return Err(TransientSliceGrooveError::InvalidMidiValue {
                field_zh: "最小力度",
                value: self.min_velocity,
            });
        }
        if self.max_velocity < self.min_velocity || self.max_velocity > MAX_MIDI_NOTE {
            return Err(TransientSliceGrooveError::InvalidMidiValue {
                field_zh: "最大力度",
                value: self.max_velocity,
            });
        }
        if let VelocityMappingCurve::Fixed(fixed_vel) = self.velocity_curve {
            if fixed_vel == 0 || fixed_vel > MAX_MIDI_NOTE {
                return Err(TransientSliceGrooveError::InvalidMidiValue {
                    field_zh: "固定力度",
                    value: fixed_vel,
                });
            }
        }
        if self.min_note_duration_ticks == 0
            || self.min_note_duration_ticks > self.max_note_duration_ticks
        {
            return Err(TransientSliceGrooveError::InvalidDurationBounds {
                min_ticks: self.min_note_duration_ticks,
                max_ticks: self.max_note_duration_ticks,
            });
        }
        ensure_finite(self.quantize_strength, "量化强度")?;
        if !(0.0..=1.0).contains(&self.quantize_strength) {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "量化强度",
            });
        }
        match &self.mapping_mode {
            DrumKitMappingMode::ChromaticFromNote { base_note } => {
                if *base_note > MAX_MIDI_NOTE {
                    return Err(TransientSliceGrooveError::InvalidMidiValue {
                        field_zh: "半音阶起始音高",
                        value: *base_note,
                    });
                }
            }
            DrumKitMappingMode::SingleNote { note, .. } => {
                if *note > MAX_MIDI_NOTE {
                    return Err(TransientSliceGrooveError::InvalidMidiValue {
                        field_zh: "单音符映射音高",
                        value: *note,
                    });
                }
            }
            DrumKitMappingMode::SpectralDrumClassify {
                kick_note,
                snare_note,
                hihat_note,
                low_split,
                high_split,
            } => {
                for (field_zh, note) in [
                    ("底鼓音高", *kick_note),
                    ("军鼓音高", *snare_note),
                    ("踩镲音高", *hihat_note),
                ] {
                    if note > MAX_MIDI_NOTE {
                        return Err(TransientSliceGrooveError::InvalidMidiValue {
                            field_zh,
                            value: note,
                        });
                    }
                }
                if !low_split.is_finite()
                    || !high_split.is_finite()
                    || *low_split <= 0.0
                    || *high_split >= 1.0
                    || *low_split >= *high_split
                {
                    return Err(TransientSliceGrooveError::InvalidSpectralSplit {
                        low_split: FloatBits(low_split.to_bits()),
                        high_split: FloatBits(high_split.to_bits()),
                    });
                }
            }
            DrumKitMappingMode::ExplicitSliceMap { slice_to_note } => {
                for &note in slice_to_note.values() {
                    if note > MAX_MIDI_NOTE {
                        return Err(TransientSliceGrooveError::InvalidMidiValue {
                            field_zh: "显式切片映射音高",
                            value: note,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiDrumNoteEvent {
    pub slice_id: SliceMarkerId,
    pub slice_index: usize,
    pub midi_note: u8,
    pub midi_channel: u8,
    pub role: DrumKitRole,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiDrumExportPlan {
    pub clip_id: AudioClipId,
    pub target_track_id: MidiTrackId,
    pub notes: Vec<MidiDrumNoteEvent>,
    pub note_count_by_pitch: BTreeMap<u8, usize>,
    pub role_histogram: BTreeMap<DrumKitRole, usize>,
    pub total_span_ticks: u64,
    pub summary_zh: String,
}

pub fn export_slices_to_midi_drum_kit(
    session: &SliceMarkerSession,
    config: &DrumKitExportConfig,
) -> Result<MidiDrumExportPlan, TransientSliceGrooveError> {
    config.validate()?;
    let ordered = session.ordered_markers();
    if ordered.is_empty() {
        return Err(TransientSliceGrooveError::NoSliceMarkersAvailable);
    }
    let intervals = session.slice_intervals()?;
    let grid_step = session.timebase().grid_step_ticks(config.quantize_grid);

    let mut notes = Vec::with_capacity(ordered.len());
    for (idx, marker) in ordered.iter().enumerate() {
        let interval = &intervals[idx];
        let (midi_note, role) = resolve_drum_note(idx, marker, config);
        let quantized_start =
            apply_partial_quantize(marker.tick_position, grid_step, config.quantize_strength);
        let raw_span = interval.end_tick.saturating_sub(interval.start_tick);
        let clamped_duration = raw_span
            .max(config.min_note_duration_ticks)
            .min(config.max_note_duration_ticks);
        let velocity = map_amplitude_to_velocity(
            marker.peak_amplitude,
            config.velocity_curve,
            config.min_velocity,
            config.max_velocity,
        );
        notes.push(MidiDrumNoteEvent {
            slice_id: marker.id,
            slice_index: idx,
            midi_note,
            midi_channel: config.midi_channel,
            role,
            start_tick: quantized_start,
            duration_ticks: clamped_duration,
            velocity,
            source_start_frame: interval.start_frame,
            source_end_frame: interval.end_frame,
        });
    }

    notes.sort_by_key(|n| (n.start_tick, n.slice_index, n.midi_note));

    if config.legato_trim_overlap {
        let mut last_idx_by_pitch: BTreeMap<u8, usize> = BTreeMap::new();
        for cur_idx in 0..notes.len() {
            let pitch = notes[cur_idx].midi_note;
            let cur_start = notes[cur_idx].start_tick;
            if let Some(&prev_idx) = last_idx_by_pitch.get(&pitch) {
                let prev_start = notes[prev_idx].start_tick;
                let prev_end = prev_start.saturating_add(notes[prev_idx].duration_ticks);
                if prev_end > cur_start {
                    let trimmed = cur_start.saturating_sub(prev_start).max(1);
                    notes[prev_idx].duration_ticks = trimmed;
                }
            }
            last_idx_by_pitch.insert(pitch, cur_idx);
        }
    }

    let mut note_count_by_pitch = BTreeMap::new();
    let mut role_histogram = BTreeMap::new();
    let mut total_span_ticks = 0_u64;
    for note in &notes {
        *note_count_by_pitch.entry(note.midi_note).or_insert(0) += 1;
        *role_histogram.entry(note.role).or_insert(0) += 1;
        let end_tick = note.start_tick.saturating_add(note.duration_ticks);
        if end_tick > total_span_ticks {
            total_span_ticks = end_tick;
        }
    }

    let summary_zh = format!(
        "已将音频片段 {} 的 {} 个切片标记导出至 MIDI 轨道 {}，共映射 {} 种鼓组音高",
        session.clip_id().0,
        notes.len(),
        config.target_track_id.0,
        note_count_by_pitch.len()
    );

    Ok(MidiDrumExportPlan {
        clip_id: session.clip_id(),
        target_track_id: config.target_track_id,
        notes,
        note_count_by_pitch,
        role_histogram,
        total_span_ticks,
        summary_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveExtractConfig {
    pub template_id: GrooveTemplateId,
    pub name_zh: String,
    pub grid_division: GrooveGridDivision,
    pub pattern_bars: u8,
    pub max_offset_ratio: f64,
    pub reference_velocity: u8,
}

impl Default for GrooveExtractConfig {
    fn default() -> Self {
        Self {
            template_id: GrooveTemplateId(1),
            name_zh: "鼓组律动模板".to_owned(),
            grid_division: GrooveGridDivision::Sixteenth,
            pattern_bars: 1,
            max_offset_ratio: 0.45,
            reference_velocity: 100,
        }
    }
}

impl GrooveExtractConfig {
    pub fn validate(&self) -> Result<(), TransientSliceGrooveError> {
        if self.name_zh.trim().is_empty() {
            return Err(TransientSliceGrooveError::EmptyTemplateName);
        }
        if self.pattern_bars < MIN_PATTERN_BARS || self.pattern_bars > MAX_PATTERN_BARS {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "律动周期小节数",
            });
        }
        ensure_finite(self.max_offset_ratio, "最大网格偏移比例")?;
        if !(MIN_GROOVE_OFFSET_RATIO..=MAX_GROOVE_OFFSET_RATIO).contains(&self.max_offset_ratio) {
            return Err(TransientSliceGrooveError::ConfigOutOfRange {
                field_zh: "最大网格偏移比例",
            });
        }
        if self.reference_velocity == 0 || self.reference_velocity > MAX_MIDI_NOTE {
            return Err(TransientSliceGrooveError::InvalidMidiValue {
                field_zh: "参考基准力度",
                value: self.reference_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveSlotOffset {
    pub slot_index: u32,
    pub timing_offset_ticks: i64,
    pub timing_offset_ratio: f64,
    pub velocity_scale: f64,
    pub sample_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveTemplate {
    pub id: GrooveTemplateId,
    pub name_zh: String,
    pub source_clip_id: AudioClipId,
    pub grid_division: GrooveGridDivision,
    pub grid_step_ticks: u64,
    pub pattern_length_ticks: u64,
    pub slots: BTreeMap<u32, GrooveSlotOffset>,
    pub estimated_swing_percent: f64,
    pub average_abs_timing_deviation_ticks: f64,
    pub summary_zh: String,
}

pub fn extract_groove_template(
    session: &SliceMarkerSession,
    config: &GrooveExtractConfig,
) -> Result<GrooveTemplate, TransientSliceGrooveError> {
    config.validate()?;
    let ordered = session.ordered_markers();
    if ordered.is_empty() {
        return Err(TransientSliceGrooveError::NoSliceMarkersAvailable);
    }

    let timebase = session.timebase();
    let grid_step = timebase.grid_step_ticks(config.grid_division);
    let pattern_length_ticks = timebase
        .ticks_per_bar()
        .checked_mul(u64::from(config.pattern_bars))
        .ok_or(TransientSliceGrooveError::TickOverflow)?;
    let slots_per_pattern = (pattern_length_ticks / grid_step).max(1);
    let max_offset_ticks = ((grid_step as f64) * config.max_offset_ratio).round() as i64;

    let mut slot_accumulators: BTreeMap<u32, (i128, f64, usize)> = BTreeMap::new();
    let mut abs_deviation_sum = 0.0_f64;
    let mut accepted_count = 0_usize;

    for marker in &ordered {
        let nearest_grid_idx = (marker.tick_position + grid_step / 2) / grid_step;
        let nearest_grid_tick = nearest_grid_idx.saturating_mul(grid_step);
        let signed_offset = (marker.tick_position as i128) - (nearest_grid_tick as i128);
        if signed_offset.abs() > i128::from(max_offset_ticks) {
            continue;
        }
        let wrapped_slot = (nearest_grid_idx % slots_per_pattern) as u32;
        let vel_ratio = (marker.peak_amplitude * 127.0 / f64::from(config.reference_velocity))
            .clamp(MIN_VELOCITY_SCALE, MAX_VELOCITY_SCALE);
        let entry = slot_accumulators.entry(wrapped_slot).or_insert((0, 0.0, 0));
        entry.0 += signed_offset;
        entry.1 += vel_ratio;
        entry.2 += 1;
        abs_deviation_sum += signed_offset.unsigned_abs() as f64;
        accepted_count += 1;
    }

    let mut slots = BTreeMap::new();
    let mut odd_offset_sum = 0.0_f64;
    let mut odd_count = 0_usize;
    let mut even_offset_sum = 0.0_f64;
    let mut even_count = 0_usize;

    for (slot_index, (offset_sum, vel_sum, count)) in slot_accumulators {
        let count_i128 = count as i128;
        let avg_offset = if offset_sum >= 0 {
            (offset_sum + count_i128 / 2) / count_i128
        } else {
            (offset_sum - count_i128 / 2) / count_i128
        } as i64;
        let ratio = (avg_offset as f64) / (grid_step as f64);
        let avg_vel_scale =
            (vel_sum / (count as f64)).clamp(MIN_VELOCITY_SCALE, MAX_VELOCITY_SCALE);
        if slot_index % 2 == 1 {
            odd_offset_sum += ratio;
            odd_count += 1;
        } else {
            even_offset_sum += ratio;
            even_count += 1;
        }
        slots.insert(
            slot_index,
            GrooveSlotOffset {
                slot_index,
                timing_offset_ticks: avg_offset,
                timing_offset_ratio: ratio,
                velocity_scale: avg_vel_scale,
                sample_count: count,
            },
        );
    }

    let mean_odd = if odd_count == 0 {
        0.0
    } else {
        odd_offset_sum / (odd_count as f64)
    };
    let mean_even = if even_count == 0 {
        0.0
    } else {
        even_offset_sum / (even_count as f64)
    };
    let estimated_swing_percent = (50.0 + (mean_odd - mean_even) * 50.0).clamp(25.0, 75.0);
    let average_abs_timing_deviation_ticks = if accepted_count == 0 {
        0.0
    } else {
        abs_deviation_sum / (accepted_count as f64)
    };

    let summary_zh = format!(
        "已基于{}提取律动模板“{}”，覆盖 {} 个有效槽位，估算摇摆度 {:.1}%",
        config.grid_division.label_zh(),
        config.name_zh.trim(),
        slots.len(),
        estimated_swing_percent
    );

    Ok(GrooveTemplate {
        id: config.template_id,
        name_zh: config.name_zh.trim().to_owned(),
        source_clip_id: session.clip_id(),
        grid_division: config.grid_division,
        grid_step_ticks: grid_step,
        pattern_length_ticks,
        slots,
        estimated_swing_percent,
        average_abs_timing_deviation_ticks,
        summary_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveApplyConfig {
    pub quantize_base_strength: f64,
    pub timing_strength: f64,
    pub velocity_strength: f64,
}

impl Default for GrooveApplyConfig {
    fn default() -> Self {
        Self {
            quantize_base_strength: 1.0,
            timing_strength: 1.0,
            velocity_strength: 0.75,
        }
    }
}

impl GrooveApplyConfig {
    pub fn validate(&self) -> Result<(), TransientSliceGrooveError> {
        for (field_zh, value) in [
            ("基础量化强度", self.quantize_base_strength),
            ("律动时间强度", self.timing_strength),
            ("律动力度强度", self.velocity_strength),
        ] {
            ensure_finite(value, field_zh)?;
            if !(0.0..=1.0).contains(&value) {
                return Err(TransientSliceGrooveError::ConfigOutOfRange { field_zh });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveApplyResult {
    pub template_id: GrooveTemplateId,
    pub notes: Vec<MidiDrumNoteEvent>,
    pub adjusted_note_count: usize,
    pub max_timing_shift_ticks: u64,
    pub summary_zh: String,
}

pub fn apply_groove_template(
    notes: &[MidiDrumNoteEvent],
    template: &GrooveTemplate,
    config: &GrooveApplyConfig,
) -> Result<GrooveApplyResult, TransientSliceGrooveError> {
    config.validate()?;
    let grid_step = template.grid_step_ticks.max(1);
    let slots_per_pattern = (template.pattern_length_ticks / grid_step).max(1);

    let mut transformed = Vec::with_capacity(notes.len());
    let mut adjusted_note_count = 0_usize;
    let mut max_timing_shift_ticks = 0_u64;

    for note in notes {
        let mut updated = note.clone();
        let nearest_grid_idx = (note.start_tick + grid_step / 2) / grid_step;
        let nearest_grid_tick = nearest_grid_idx.saturating_mul(grid_step);
        let slot_index = (nearest_grid_idx % slots_per_pattern) as u32;

        if let Some(slot) = template.slots.get(&slot_index) {
            let base_tick =
                apply_partial_quantize(note.start_tick, grid_step, config.quantize_base_strength);
            let groove_delta =
                ((slot.timing_offset_ticks as f64) * config.timing_strength).round() as i64;
            let shifted_signed = (base_tick as i128) + i128::from(groove_delta);
            let new_start_tick = if shifted_signed < 0 {
                0_u64
            } else {
                u64::try_from(shifted_signed)
                    .map_err(|_| TransientSliceGrooveError::TickOverflow)?
            };

            let target_vel = (f64::from(note.velocity) * slot.velocity_scale).clamp(1.0, 127.0);
            let blended_vel = f64::from(note.velocity)
                + (target_vel - f64::from(note.velocity)) * config.velocity_strength;
            let new_velocity = blended_vel.round().clamp(1.0, 127.0) as u8;

            let abs_shift = new_start_tick.abs_diff(note.start_tick);
            if abs_shift > max_timing_shift_ticks {
                max_timing_shift_ticks = abs_shift;
            }
            if new_start_tick != note.start_tick || new_velocity != note.velocity {
                adjusted_note_count += 1;
            }
            updated.start_tick = new_start_tick;
            updated.velocity = new_velocity;
        } else {
            let base_tick =
                apply_partial_quantize(note.start_tick, grid_step, config.quantize_base_strength);
            let abs_shift = base_tick.abs_diff(note.start_tick);
            if abs_shift > max_timing_shift_ticks {
                max_timing_shift_ticks = abs_shift;
            }
            if base_tick != note.start_tick {
                adjusted_note_count += 1;
            }
            updated.start_tick = base_tick;
            let _ = nearest_grid_tick;
        }

        transformed.push(updated);
    }

    transformed.sort_by_key(|n| (n.start_tick, n.slice_index, n.midi_note));

    let summary_zh = format!(
        "已将律动模板“{}”应用至 {} 个音符，其中 {} 个音符产生时间或力度微调，最大时间位移 {} 刻度",
        template.name_zh,
        transformed.len(),
        adjusted_note_count,
        max_timing_shift_ticks
    );

    Ok(GrooveApplyResult {
        template_id: template.id,
        notes: transformed,
        adjusted_note_count,
        max_timing_shift_ticks,
        summary_zh,
    })
}

fn ensure_finite(value: f64, field_zh: &'static str) -> Result<(), TransientSliceGrooveError> {
    if !value.is_finite() {
        return Err(TransientSliceGrooveError::NonFiniteConfigParameter { field_zh });
    }
    Ok(())
}

fn dbfs_to_linear(dbfs: f64) -> f64 {
    10.0_f64.powf(dbfs / 20.0)
}

fn linear_to_dbfs(linear: f64) -> f64 {
    if linear <= SILENCE_AMPLITUDE_FLOOR {
        MIN_THRESHOLD_DBFS
    } else {
        (20.0 * linear.log10()).clamp(MIN_THRESHOLD_DBFS, MAX_THRESHOLD_DBFS)
    }
}

fn measure_window_features(slice: &[f32]) -> (f64, f64, f64) {
    if slice.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut sum_sq = 0.0_f64;
    let mut hf_sum_sq = 0.0_f64;
    let mut peak = 0.0_f64;
    let mut prev = f64::from(slice[0]);
    for &sample in slice {
        let val = f64::from(sample);
        let abs_val = val.abs();
        if abs_val > peak {
            peak = abs_val;
        }
        sum_sq += val * val;
        let diff = val - prev;
        hf_sum_sq += diff * diff;
        prev = val;
    }
    let len = slice.len() as f64;
    let rms = (sum_sq / len).sqrt();
    let hf = (hf_sum_sq / len).sqrt();
    (rms, hf, peak)
}

fn measure_peak(slice: &[f32]) -> f64 {
    let mut peak = 0.0_f64;
    for &sample in slice {
        let abs_val = f64::from(sample).abs();
        if abs_val > peak {
            peak = abs_val;
        }
    }
    peak
}

fn measure_spectral_brightness(slice: &[f32]) -> f64 {
    if slice.len() < 2 {
        return 0.0;
    }
    let mut crossings = 0_usize;
    for pair in slice.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if (a <= 0.0 && b > 0.0) || (a >= 0.0 && b < 0.0) {
            crossings += 1;
        }
    }
    ((crossings as f64) / ((slice.len() - 1) as f64)).clamp(0.0, 1.0)
}

fn refine_onset_frame(
    samples: &[f32],
    window_start: usize,
    window_size: usize,
    threshold_linear: f64,
) -> usize {
    let end = (window_start + window_size).min(samples.len());
    let onset_gate = threshold_linear * 0.5;
    for idx in window_start..end {
        if f64::from(samples[idx]).abs() >= onset_gate {
            return idx;
        }
    }
    window_start
}

fn snap_to_zero_crossing(samples: &[f32], frame: usize, search_radius: usize) -> usize {
    if search_radius == 0 || samples.len() < 2 || frame >= samples.len() {
        return frame;
    }
    let start = frame.saturating_sub(search_radius);
    let mut best_frame = frame;
    let mut best_distance = usize::MAX;
    for idx in start..frame {
        let a = samples[idx];
        let b = samples[idx + 1];
        let crosses = (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0);
        if crosses {
            let candidate = if a.abs() <= b.abs() { idx } else { idx + 1 };
            let distance = frame.abs_diff(candidate);
            if distance < best_distance {
                best_distance = distance;
                best_frame = candidate;
            }
        }
    }
    best_frame
}

fn apply_partial_quantize(tick: u64, grid_step: u64, strength: f64) -> u64 {
    if strength <= 0.0 || grid_step == 0 {
        return tick;
    }
    let nearest_grid = ((tick + grid_step / 2) / grid_step).saturating_mul(grid_step);
    let delta = (nearest_grid as f64) - (tick as f64);
    let adjusted = (tick as f64) + delta * strength;
    if adjusted <= 0.0 {
        0
    } else {
        adjusted.round() as u64
    }
}

fn map_amplitude_to_velocity(
    peak_amplitude: f64,
    curve: VelocityMappingCurve,
    min_velocity: u8,
    max_velocity: u8,
) -> u8 {
    let clamped_amp = peak_amplitude.clamp(0.0, 1.0);
    let shaped = match curve {
        VelocityMappingCurve::Linear => clamped_amp,
        VelocityMappingCurve::Logarithmic => (1.0 + 9.0 * clamped_amp).log10(),
        VelocityMappingCurve::Compressed => clamped_amp.powf(0.55),
        VelocityMappingCurve::Fixed(fixed) => return fixed.clamp(1, MAX_MIDI_NOTE),
    };
    let span = f64::from(max_velocity.saturating_sub(min_velocity));
    let mapped = f64::from(min_velocity) + shaped * span;
    mapped.round().clamp(1.0, 127.0) as u8
}

fn resolve_drum_note(
    slice_index: usize,
    marker: &SliceMarker,
    config: &DrumKitExportConfig,
) -> (u8, DrumKitRole) {
    match &config.mapping_mode {
        DrumKitMappingMode::ChromaticFromNote { base_note } => {
            let offset = match u8::try_from(slice_index) {
                Ok(val) => val,
                Err(_) => MAX_MIDI_NOTE,
            };
            let note = base_note.saturating_add(offset).min(MAX_MIDI_NOTE);
            (note, DrumKitRole::CustomSlice)
        }
        DrumKitMappingMode::SingleNote { note, role } => (*note, *role),
        DrumKitMappingMode::SpectralDrumClassify {
            kick_note,
            snare_note,
            hihat_note,
            low_split,
            high_split,
        } => {
            if marker.spectral_brightness < *low_split {
                (*kick_note, DrumKitRole::Kick)
            } else if marker.spectral_brightness < *high_split {
                (*snare_note, DrumKitRole::Snare)
            } else {
                (*hihat_note, DrumKitRole::ClosedHiHat)
            }
        }
        DrumKitMappingMode::ExplicitSliceMap { slice_to_note } => {
            let note = match slice_to_note.get(&slice_index) {
                Some(&mapped) => mapped,
                None => config.fallback_note,
            };
            let role = match note {
                35 | 36 => DrumKitRole::Kick,
                38 | 40 => DrumKitRole::Snare,
                42 | 44 => DrumKitRole::ClosedHiHat,
                46 => DrumKitRole::OpenHiHat,
                41 | 43 | 45 | 47 | 48 | 50 => DrumKitRole::Tom,
                _ => DrumKitRole::Percussion,
            };
            (note, role)
        }
    }
}
