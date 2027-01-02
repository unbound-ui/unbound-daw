use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const BPM_EPSILON: f64 = 1.0e-12;
const TIME_EPSILON: f64 = 1.0e-12;
const BEAT_EPSILON: f64 = 1.0e-12;
const MAX_DENOMINATOR: u16 = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidTicksPerQuarter {
        ticks_per_quarter: u32,
    },
    InvalidBpm {
        bpm: f64,
    },
    NegativeOrNonFiniteBeat {
        beat: f64,
    },
    NegativeOrNonFiniteSeconds {
        seconds: f64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    IncompatibleTicksForDenominator {
        ticks_per_quarter: u32,
        denominator: u16,
    },
    InvalidBarNumber {
        bar: u32,
    },
    InvalidBarBeatTick {
        bar: u32,
        beat: u16,
        tick: u32,
    },
    CannotRemoveAnchorNode,
    TempoNodeNotFound {
        beat: f64,
    },
    InvalidLoopRange {
        start_beat: f64,
        end_beat: f64,
    },
    LoopFrameSpanTooShort {
        start_frame: u64,
        end_frame: u64,
    },
    InvalidGridStep {
        step: f64,
    },
    InvalidAuditRange {
        start_beat: f64,
        end_beat: f64,
        steps: usize,
    },
    SampleFrameOverflow {
        seconds: f64,
    },
    EmptyTempoMap,
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率必须大于零，当前值为 {}", sample_rate)
            }
            Self::InvalidTicksPerQuarter { ticks_per_quarter } => {
                write!(
                    f,
                    "每四分音符刻度数必须大于零，当前值为 {}",
                    ticks_per_quarter
                )
            }
            Self::InvalidBpm { bpm } => {
                write!(
                    f,
                    "速度值必须为有限数且位于 [{}, {}] 范围内，当前值为 {}",
                    MIN_BPM, MAX_BPM, bpm
                )
            }
            Self::NegativeOrNonFiniteBeat { beat } => {
                write!(f, "拍坐标必须为非负有限数，当前值为 {}", beat)
            }
            Self::NegativeOrNonFiniteSeconds { seconds } => {
                write!(f, "时间秒数必须为非负有限数，当前值为 {}", seconds)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "非法拍号 {}/{}，分子须不小于 1 且分母须为不超过 {} 的 2 的幂",
                    numerator, denominator, MAX_DENOMINATOR
                )
            }
            Self::IncompatibleTicksForDenominator {
                ticks_per_quarter,
                denominator,
            } => {
                write!(
                    f,
                    "每四分音符刻度数 {} 无法被分母 {} 整除换算为整数拍刻度",
                    ticks_per_quarter, denominator
                )
            }
            Self::InvalidBarNumber { bar } => {
                write!(f, "小节号必须从 1 开始，当前值为 {}", bar)
            }
            Self::InvalidBarBeatTick { bar, beat, tick } => {
                write!(f, "非法小节拍刻度坐标 {}:{}:{}", bar, beat, tick)
            }
            Self::CannotRemoveAnchorNode => {
                write!(f, "禁止删除位于第 0 拍的起始变速锚点")
            }
            Self::TempoNodeNotFound { beat } => {
                write!(f, "未找到位于第 {} 拍的变速节点", beat)
            }
            Self::InvalidLoopRange {
                start_beat,
                end_beat,
            } => {
                write!(
                    f,
                    "非法循环区间 [{}, {}]，起止拍必须为非负有限数且结束拍大于起始拍",
                    start_beat, end_beat
                )
            }
            Self::LoopFrameSpanTooShort {
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "循环区间对应的采样帧跨度不足 1 帧，起始帧 {} 结束帧 {}",
                    start_frame, end_frame
                )
            }
            Self::InvalidGridStep { step } => {
                write!(f, "自定义网格步长必须为正有限数，当前值为 {}", step)
            }
            Self::InvalidAuditRange {
                start_beat,
                end_beat,
                steps,
            } => {
                write!(
                    f,
                    "非法审计区间 [{}, {}] 或采样点数 {}",
                    start_beat, end_beat, steps
                )
            }
            Self::SampleFrameOverflow { seconds } => {
                write!(f, "时间 {} 秒换算采样帧超出无符号整数范围", seconds)
            }
            Self::EmptyTempoMap => write!(f, "变速表不能为空"),
        }
    }
}

impl std::error::Error for TempoMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoCurve {
    Step,
    LinearRamp,
    LogRamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub beat: f64,
    pub bpm: f64,
    pub curve: TempoCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TempoMapError> {
        if numerator == 0
            || denominator == 0
            || denominator > MAX_DENOMINATOR
            || !denominator.is_power_of_two()
        {
            return Err(TempoMapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beat_unit_quarters(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn bar_length_quarters(self) -> f64 {
        f64::from(self.numerator) * self.beat_unit_quarters()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat: u16,
    pub tick: u32,
}

impl BarBeatTick {
    pub fn new(bar: u32, beat: u16, tick: u32) -> Result<Self, TempoMapError> {
        if bar == 0 || beat == 0 {
            return Err(TempoMapError::InvalidBarBeatTick { bar, beat, tick });
        }
        Ok(Self { bar, beat, tick })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopRange {
    pub start_beat: f64,
    pub end_beat: f64,
}

impl LoopRange {
    pub fn new(start_beat: f64, end_beat: f64) -> Result<Self, TempoMapError> {
        if !start_beat.is_finite()
            || !end_beat.is_finite()
            || start_beat < 0.0
            || end_beat <= start_beat
        {
            return Err(TempoMapError::InvalidLoopRange {
                start_beat,
                end_beat,
            });
        }
        Ok(Self {
            start_beat,
            end_beat,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopMappedPosition {
    pub cycle_index: u64,
    pub sample_frame: u64,
    pub beat: f64,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridDivision {
    Bar,
    Beat,
    Quarter,
    Eighth,
    Sixteenth,
    TripletEighth,
    CustomBeatStep(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnappedPosition {
    pub beat: f64,
    pub seconds: f64,
    pub sample_frame: u64,
    pub bar_beat_tick: BarBeatTick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncrementalRecomputeStats {
    pub preserved_segments: usize,
    pub recomputed_segments: usize,
    pub total_segments: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundTripAuditReport {
    pub sample_points: usize,
    pub max_beat_error: f64,
    pub max_seconds_error: f64,
    pub max_sample_frame_error: f64,
    pub monotonic_ok: bool,
    pub within_one_sample_frame: bool,
}

#[derive(Debug, Clone, Copy)]
struct OrderedBeat(f64);

impl OrderedBeat {
    fn new(beat: f64) -> Result<Self, TempoMapError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(TempoMapError::NegativeOrNonFiniteBeat { beat });
        }
        let normalized = if beat == 0.0 { 0.0 } else { beat };
        Ok(Self(normalized))
    }

    fn value(self) -> f64 {
        self.0
    }
}

impl PartialEq for OrderedBeat {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0) == Ordering::Equal
    }
}

impl Eq for OrderedBeat {}

impl PartialOrd for OrderedBeat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedBeat {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CompiledSegment {
    start_beat: f64,
    end_beat: Option<f64>,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurve,
    start_seconds: f64,
    end_seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SignatureRegion {
    start_bar: u32,
    end_bar: Option<u32>,
    start_beat: f64,
    end_beat: Option<f64>,
    signature: TimeSignature,
}

#[derive(Debug, Clone)]
pub struct TempoMap {
    sample_rate: u32,
    ticks_per_quarter: u32,
    tempo_nodes: BTreeMap<OrderedBeat, TempoNode>,
    segments: Vec<CompiledSegment>,
    time_signatures: BTreeMap<u32, TimeSignature>,
    signature_regions: Vec<SignatureRegion>,
}

impl TempoMap {
    pub fn new(
        sample_rate: u32,
        ticks_per_quarter: u32,
        initial_bpm: f64,
        initial_signature: TimeSignature,
    ) -> Result<Self, TempoMapError> {
        if sample_rate == 0 {
            return Err(TempoMapError::InvalidSampleRate { sample_rate });
        }
        if ticks_per_quarter == 0 {
            return Err(TempoMapError::InvalidTicksPerQuarter { ticks_per_quarter });
        }
        validate_bpm(initial_bpm)?;
        validate_ticks_for_signature(ticks_per_quarter, initial_signature)?;

        let mut tempo_nodes = BTreeMap::new();
        let zero_key = OrderedBeat::new(0.0)?;
        tempo_nodes.insert(
            zero_key,
            TempoNode {
                beat: 0.0,
                bpm: initial_bpm,
                curve: TempoCurve::Step,
            },
        );

        let mut time_signatures = BTreeMap::new();
        time_signatures.insert(1, initial_signature);

        let mut map = Self {
            sample_rate,
            ticks_per_quarter,
            tempo_nodes,
            segments: Vec::new(),
            time_signatures,
            signature_regions: Vec::new(),
        };
        let _ = map.recompute_segments_from(0)?;
        map.rebuild_signature_regions();
        Ok(map)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn ticks_per_quarter(&self) -> u32 {
        self.ticks_per_quarter
    }

    pub fn tempo_node_count(&self) -> usize {
        self.tempo_nodes.len()
    }

    pub fn upsert_tempo_node(
        &mut self,
        beat: f64,
        bpm: f64,
        curve: TempoCurve,
    ) -> Result<IncrementalRecomputeStats, TempoMapError> {
        validate_bpm(bpm)?;
        let key = OrderedBeat::new(beat)?;
        self.tempo_nodes.insert(
            key,
            TempoNode {
                beat: key.value(),
                bpm,
                curve,
            },
        );
        let node_index = self.find_node_index(key);
        let dirty_from = node_index.saturating_sub(1);
        self.recompute_segments_from(dirty_from)
    }

    pub fn update_tempo_node(
        &mut self,
        beat: f64,
        bpm: f64,
        curve: TempoCurve,
    ) -> Result<IncrementalRecomputeStats, TempoMapError> {
        validate_bpm(bpm)?;
        let key = OrderedBeat::new(beat)?;
        if !self.tempo_nodes.contains_key(&key) {
            return Err(TempoMapError::TempoNodeNotFound { beat: key.value() });
        }
        self.tempo_nodes.insert(
            key,
            TempoNode {
                beat: key.value(),
                bpm,
                curve,
            },
        );
        let node_index = self.find_node_index(key);
        let dirty_from = node_index.saturating_sub(1);
        self.recompute_segments_from(dirty_from)
    }

    pub fn remove_tempo_node(
        &mut self,
        beat: f64,
    ) -> Result<IncrementalRecomputeStats, TempoMapError> {
        let key = OrderedBeat::new(beat)?;
        if key.value() == 0.0 {
            return Err(TempoMapError::CannotRemoveAnchorNode);
        }
        if !self.tempo_nodes.contains_key(&key) {
            return Err(TempoMapError::TempoNodeNotFound { beat: key.value() });
        }
        let old_index = self.find_node_index(key);
        self.tempo_nodes.remove(&key);
        let dirty_from = old_index.saturating_sub(1);
        self.recompute_segments_from(dirty_from)
    }

    pub fn set_time_signature(
        &mut self,
        bar: u32,
        signature: TimeSignature,
    ) -> Result<(), TempoMapError> {
        if bar == 0 {
            return Err(TempoMapError::InvalidBarNumber { bar });
        }
        validate_ticks_for_signature(self.ticks_per_quarter, signature)?;
        self.time_signatures.insert(bar, signature);
        self.rebuild_signature_regions();
        Ok(())
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let seg = self.segment_for_beat(beat)?;
        match seg.end_beat {
            None => Ok(seg.start_bpm),
            Some(end_beat) => {
                let delta_b = end_beat - seg.start_beat;
                if delta_b <= BEAT_EPSILON {
                    return Ok(seg.start_bpm);
                }
                let u = (beat - seg.start_beat).clamp(0.0, delta_b);
                match seg.curve {
                    TempoCurve::Step => Ok(seg.start_bpm),
                    TempoCurve::LinearRamp => {
                        let ratio = u / delta_b;
                        Ok(seg.start_bpm + (seg.end_bpm - seg.start_bpm) * ratio)
                    }
                    TempoCurve::LogRamp => {
                        let ratio = u / delta_b;
                        Ok(seg.start_bpm * (seg.end_bpm / seg.start_bpm).powf(ratio))
                    }
                }
            }
        }
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let seg = self.segment_for_beat(beat)?;
        let u = (beat - seg.start_beat).max(0.0);
        let dt = match seg.end_beat {
            None => (60.0 / seg.start_bpm) * u,
            Some(end_beat) => {
                let delta_b = end_beat - seg.start_beat;
                integrate_beat_to_seconds(u, delta_b, seg.start_bpm, seg.end_bpm, seg.curve)
            }
        };
        Ok(seg.start_seconds + dt)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let seconds = validate_non_negative_seconds(seconds)?;
        let seg = self.segment_for_seconds(seconds)?;
        let dt = (seconds - seg.start_seconds).max(0.0);
        let u = match seg.end_beat {
            None => (seg.start_bpm / 60.0) * dt,
            Some(end_beat) => {
                let delta_b = end_beat - seg.start_beat;
                let max_dt = match seg.end_seconds {
                    Some(end_s) => (end_s - seg.start_seconds).max(0.0),
                    None => dt,
                };
                let clamped_dt = dt.min(max_dt);
                invert_seconds_to_beat(clamped_dt, delta_b, seg.start_bpm, seg.end_bpm, seg.curve)
            }
        };
        Ok(seg.start_beat + u)
    }

    pub fn seconds_to_sample_exact(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let seconds = validate_non_negative_seconds(seconds)?;
        let exact = seconds * f64::from(self.sample_rate);
        if !exact.is_finite() || exact < 0.0 || exact > (u64::MAX as f64) {
            return Err(TempoMapError::SampleFrameOverflow { seconds });
        }
        Ok(exact)
    }

    pub fn seconds_to_sample_frame(&self, seconds: f64) -> Result<u64, TempoMapError> {
        let exact = self.seconds_to_sample_exact(seconds)?;
        Ok(exact.round() as u64)
    }

    pub fn sample_frame_to_seconds(&self, frame: u64) -> f64 {
        (frame as f64) / f64::from(self.sample_rate)
    }

    pub fn beat_to_sample_frame(&self, beat: f64) -> Result<u64, TempoMapError> {
        let seconds = self.beat_to_seconds(beat)?;
        self.seconds_to_sample_frame(seconds)
    }

    pub fn sample_frame_to_beat(&self, frame: u64) -> Result<f64, TempoMapError> {
        let seconds = self.sample_frame_to_seconds(frame);
        self.seconds_to_beat(seconds)
    }

    pub fn bar_beat_tick_to_beat(&self, bbt: BarBeatTick) -> Result<f64, TempoMapError> {
        if bbt.bar == 0 || bbt.beat == 0 {
            return Err(TempoMapError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let region = self.region_for_bar(bbt.bar)?;
        if bbt.beat > region.signature.numerator {
            return Err(TempoMapError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let ticks_per_sig_beat = self.ticks_per_sig_beat(region.signature);
        if u64::from(bbt.tick) >= ticks_per_sig_beat {
            return Err(TempoMapError::InvalidBarBeatTick {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
            });
        }
        let bars_offset = f64::from(bbt.bar - region.start_bar);
        let beats_offset = f64::from(bbt.beat - 1);
        let ticks_quarters = f64::from(bbt.tick) / f64::from(self.ticks_per_quarter);
        Ok(region.start_beat
            + bars_offset * region.signature.bar_length_quarters()
            + beats_offset * region.signature.beat_unit_quarters()
            + ticks_quarters)
    }

    pub fn beat_to_bar_beat_tick(&self, beat: f64) -> Result<BarBeatTick, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let region_idx = self.region_index_for_beat(beat)?;
        let region = self.signature_regions[region_idx];
        let offset_quarters = (beat - region.start_beat).max(0.0);
        let total_ticks = (offset_quarters * f64::from(self.ticks_per_quarter)).round() as u64;
        let ticks_per_sig_beat = self.ticks_per_sig_beat(region.signature);
        let ticks_per_bar = ticks_per_sig_beat * u64::from(region.signature.numerator);
        let bars_elapsed = (total_ticks / ticks_per_bar) as u32;
        let candidate_bar = region.start_bar.saturating_add(bars_elapsed);

        if let Some(end_bar) = region.end_bar {
            if candidate_bar >= end_bar && region_idx + 1 < self.signature_regions.len() {
                return Ok(BarBeatTick {
                    bar: end_bar,
                    beat: 1,
                    tick: 0,
                });
            }
        }

        let rem_bar_ticks = total_ticks % ticks_per_bar;
        let beats_elapsed = (rem_bar_ticks / ticks_per_sig_beat) as u16;
        let tick = (rem_bar_ticks % ticks_per_sig_beat) as u32;
        Ok(BarBeatTick {
            bar: candidate_bar,
            beat: beats_elapsed + 1,
            tick,
        })
    }

    pub fn wrap_beat_in_loop(beat: f64, loop_range: LoopRange) -> Result<f64, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let valid_loop = LoopRange::new(loop_range.start_beat, loop_range.end_beat)?;
        if beat < valid_loop.start_beat {
            return Ok(beat);
        }
        let span = valid_loop.end_beat - valid_loop.start_beat;
        let offset = (beat - valid_loop.start_beat).rem_euclid(span);
        Ok(valid_loop.start_beat + offset)
    }

    pub fn map_transport_sample_in_loop(
        &self,
        transport_sample: u64,
        loop_range: LoopRange,
    ) -> Result<LoopMappedPosition, TempoMapError> {
        let valid_loop = LoopRange::new(loop_range.start_beat, loop_range.end_beat)?;
        let start_frame = self.beat_to_sample_frame(valid_loop.start_beat)?;
        let end_frame = self.beat_to_sample_frame(valid_loop.end_beat)?;
        if end_frame <= start_frame {
            return Err(TempoMapError::LoopFrameSpanTooShort {
                start_frame,
                end_frame,
            });
        }
        if transport_sample < start_frame {
            let seconds = self.sample_frame_to_seconds(transport_sample);
            let beat = self.seconds_to_beat(seconds)?;
            return Ok(LoopMappedPosition {
                cycle_index: 0,
                sample_frame: transport_sample,
                beat,
                seconds,
            });
        }
        let loop_len = end_frame - start_frame;
        let elapsed = transport_sample - start_frame;
        let cycle_index = elapsed / loop_len;
        let wrapped_frame = start_frame + (elapsed % loop_len);
        let seconds = self.sample_frame_to_seconds(wrapped_frame);
        let beat = self.seconds_to_beat(seconds)?;
        Ok(LoopMappedPosition {
            cycle_index,
            sample_frame: wrapped_frame,
            beat,
            seconds,
        })
    }

    pub fn snap_beat_to_grid(
        &self,
        beat: f64,
        division: GridDivision,
        mode: SnapMode,
    ) -> Result<SnappedPosition, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let region_idx = self.region_index_for_beat(beat)?;
        let region = self.signature_regions[region_idx];

        let (anchor, step) = match division {
            GridDivision::Bar => (region.start_beat, region.signature.bar_length_quarters()),
            GridDivision::Beat => (region.start_beat, region.signature.beat_unit_quarters()),
            GridDivision::Quarter => (region.start_beat, 1.0),
            GridDivision::Eighth => (region.start_beat, 0.5),
            GridDivision::Sixteenth => (region.start_beat, 0.25),
            GridDivision::TripletEighth => (region.start_beat, 1.0 / 3.0),
            GridDivision::CustomBeatStep(s) => {
                if !s.is_finite() || s <= 0.0 {
                    return Err(TempoMapError::InvalidGridStep { step: s });
                }
                (region.start_beat, s)
            }
        };

        let rel = (beat - anchor) / step;
        let snapped_idx = match mode {
            SnapMode::Floor => (rel + BEAT_EPSILON).floor(),
            SnapMode::Ceil => (rel - BEAT_EPSILON).ceil(),
            SnapMode::Nearest => rel.round(),
        };
        let mut snapped_beat = (anchor + snapped_idx * step).max(0.0);
        if let Some(region_end_beat) = region.end_beat {
            if snapped_beat > region_end_beat + BEAT_EPSILON {
                snapped_beat = region_end_beat;
            }
        }
        let seconds = self.beat_to_seconds(snapped_beat)?;
        let sample_frame = self.seconds_to_sample_frame(seconds)?;
        let bar_beat_tick = self.beat_to_bar_beat_tick(snapped_beat)?;
        Ok(SnappedPosition {
            beat: snapped_beat,
            seconds,
            sample_frame,
            bar_beat_tick,
        })
    }

    pub fn snap_sample_frame_to_grid(
        &self,
        frame: u64,
        division: GridDivision,
        mode: SnapMode,
    ) -> Result<SnappedPosition, TempoMapError> {
        let beat = self.sample_frame_to_beat(frame)?;
        self.snap_beat_to_grid(beat, division, mode)
    }

    pub fn audit_monotonicity_and_roundtrip(
        &self,
        start_beat: f64,
        end_beat: f64,
        steps: usize,
    ) -> Result<RoundTripAuditReport, TempoMapError> {
        if !start_beat.is_finite()
            || !end_beat.is_finite()
            || start_beat < 0.0
            || end_beat <= start_beat
            || steps < 2
        {
            return Err(TempoMapError::InvalidAuditRange {
                start_beat,
                end_beat,
                steps,
            });
        }

        let mut max_beat_error = 0.0_f64;
        let mut max_seconds_error = 0.0_f64;
        let mut max_sample_frame_error = 0.0_f64;
        let mut monotonic_ok = true;
        let mut prev_seconds: Option<f64> = None;
        let mut prev_frame: Option<u64> = None;

        let denom = (steps - 1) as f64;
        for i in 0..steps {
            let ratio = (i as f64) / denom;
            let beat = start_beat + (end_beat - start_beat) * ratio;
            let seconds = self.beat_to_seconds(beat)?;
            let frame = self.seconds_to_sample_frame(seconds)?;

            if let Some(ps) = prev_seconds {
                if seconds <= ps {
                    monotonic_ok = false;
                }
            }
            if let Some(pf) = prev_frame {
                if frame < pf {
                    monotonic_ok = false;
                }
            }
            prev_seconds = Some(seconds);
            prev_frame = Some(frame);

            let beat_rt = self.seconds_to_beat(seconds)?;
            let seconds_rt = self.beat_to_seconds(beat_rt)?;
            let beat_err = (beat_rt - beat).abs();
            let sec_err = (seconds_rt - seconds).abs();
            if beat_err > max_beat_error {
                max_beat_error = beat_err;
            }
            if sec_err > max_seconds_error {
                max_seconds_error = sec_err;
            }

            let frame_to_beat = self.sample_frame_to_beat(frame)?;
            let frame_rt_exact =
                self.seconds_to_sample_exact(self.beat_to_seconds(frame_to_beat)?)?;
            let frame_err = (frame_rt_exact - (frame as f64)).abs();
            if frame_err > max_sample_frame_error {
                max_sample_frame_error = frame_err;
            }
        }

        Ok(RoundTripAuditReport {
            sample_points: steps,
            max_beat_error,
            max_seconds_error,
            max_sample_frame_error,
            monotonic_ok,
            within_one_sample_frame: max_sample_frame_error < 1.0,
        })
    }

    fn find_node_index(&self, target: OrderedBeat) -> usize {
        self.tempo_nodes.keys().take_while(|k| **k < target).count()
    }

    fn recompute_segments_from(
        &mut self,
        dirty_from: usize,
    ) -> Result<IncrementalRecomputeStats, TempoMapError> {
        if self.tempo_nodes.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        let nodes: Vec<TempoNode> = self.tempo_nodes.values().copied().collect();
        let preserved = dirty_from.min(self.segments.len());
        self.segments.truncate(preserved);

        let mut acc_seconds = if preserved == 0 {
            0.0
        } else {
            match self.segments[preserved - 1].end_seconds {
                Some(end_s) => end_s,
                None => self.segments[preserved - 1].start_seconds,
            }
        };

        for idx in preserved..nodes.len() {
            let current = nodes[idx];
            if idx + 1 < nodes.len() {
                let next = nodes[idx + 1];
                let delta_b = next.beat - current.beat;
                let duration = integrate_beat_to_seconds(
                    delta_b,
                    delta_b,
                    current.bpm,
                    next.bpm,
                    current.curve,
                );
                let end_seconds = acc_seconds + duration;
                self.segments.push(CompiledSegment {
                    start_beat: current.beat,
                    end_beat: Some(next.beat),
                    start_bpm: current.bpm,
                    end_bpm: next.bpm,
                    curve: current.curve,
                    start_seconds: acc_seconds,
                    end_seconds: Some(end_seconds),
                });
                acc_seconds = end_seconds;
            } else {
                self.segments.push(CompiledSegment {
                    start_beat: current.beat,
                    end_beat: None,
                    start_bpm: current.bpm,
                    end_bpm: current.bpm,
                    curve: TempoCurve::Step,
                    start_seconds: acc_seconds,
                    end_seconds: None,
                });
            }
        }

        Ok(IncrementalRecomputeStats {
            preserved_segments: preserved,
            recomputed_segments: nodes.len() - preserved,
            total_segments: self.segments.len(),
        })
    }

    fn rebuild_signature_regions(&mut self) {
        self.signature_regions.clear();
        let entries: Vec<(u32, TimeSignature)> = self
            .time_signatures
            .iter()
            .map(|(&bar, &sig)| (bar, sig))
            .collect();
        let mut acc_beat = 0.0_f64;
        for idx in 0..entries.len() {
            let (start_bar, signature) = entries[idx];
            if idx + 1 < entries.len() {
                let next_bar = entries[idx + 1].0;
                let bar_count = f64::from(next_bar - start_bar);
                let end_beat = acc_beat + bar_count * signature.bar_length_quarters();
                self.signature_regions.push(SignatureRegion {
                    start_bar,
                    end_bar: Some(next_bar),
                    start_beat: acc_beat,
                    end_beat: Some(end_beat),
                    signature,
                });
                acc_beat = end_beat;
            } else {
                self.signature_regions.push(SignatureRegion {
                    start_bar,
                    end_bar: None,
                    start_beat: acc_beat,
                    end_beat: None,
                    signature,
                });
            }
        }
    }

    fn ticks_per_sig_beat(&self, signature: TimeSignature) -> u64 {
        (u64::from(self.ticks_per_quarter) * 4) / u64::from(signature.denominator)
    }

    fn segment_for_beat(&self, beat: f64) -> Result<CompiledSegment, TempoMapError> {
        if self.segments.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_beat <= beat)
            .saturating_sub(1);
        Ok(self.segments[idx])
    }

    fn segment_for_seconds(&self, seconds: f64) -> Result<CompiledSegment, TempoMapError> {
        if self.segments.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds)
            .saturating_sub(1);
        Ok(self.segments[idx])
    }

    fn region_for_bar(&self, bar: u32) -> Result<SignatureRegion, TempoMapError> {
        if self.signature_regions.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        let idx = self
            .signature_regions
            .partition_point(|reg| reg.start_bar <= bar)
            .saturating_sub(1);
        Ok(self.signature_regions[idx])
    }

    fn region_index_for_beat(&self, beat: f64) -> Result<usize, TempoMapError> {
        if self.signature_regions.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        Ok(self
            .signature_regions
            .partition_point(|reg| reg.start_beat <= beat)
            .saturating_sub(1))
    }
}

fn validate_bpm(bpm: f64) -> Result<(), TempoMapError> {
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(TempoMapError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_non_negative_beat(beat: f64) -> Result<f64, TempoMapError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(TempoMapError::NegativeOrNonFiniteBeat { beat });
    }
    Ok(if beat == 0.0 { 0.0 } else { beat })
}

fn validate_non_negative_seconds(seconds: f64) -> Result<f64, TempoMapError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoMapError::NegativeOrNonFiniteSeconds { seconds });
    }
    Ok(if seconds == 0.0 { 0.0 } else { seconds })
}

fn validate_ticks_for_signature(
    ticks_per_quarter: u32,
    signature: TimeSignature,
) -> Result<(), TempoMapError> {
    if (u64::from(ticks_per_quarter) * 4) % u64::from(signature.denominator) != 0 {
        return Err(TempoMapError::IncompatibleTicksForDenominator {
            ticks_per_quarter,
            denominator: signature.denominator,
        });
    }
    Ok(())
}

fn integrate_beat_to_seconds(
    u: f64,
    delta_b: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurve,
) -> f64 {
    if u <= 0.0 || delta_b <= BEAT_EPSILON {
        return 0.0;
    }
    let u_clamped = u.min(delta_b);
    match curve {
        TempoCurve::Step => (60.0 / start_bpm) * u_clamped,
        TempoCurve::LinearRamp => {
            if (end_bpm - start_bpm).abs() <= BPM_EPSILON {
                return (60.0 / start_bpm) * u_clamped;
            }
            let slope = (end_bpm - start_bpm) / delta_b;
            (60.0 / slope) * ((slope * u_clamped) / start_bpm).ln_1p()
        }
        TempoCurve::LogRamp => {
            if (end_bpm - start_bpm).abs() <= BPM_EPSILON {
                return (60.0 / start_bpm) * u_clamped;
            }
            let alpha = (end_bpm / start_bpm).ln() / delta_b;
            -(60.0 / (start_bpm * alpha)) * (-alpha * u_clamped).exp_m1()
        }
    }
}

fn invert_seconds_to_beat(
    dt: f64,
    delta_b: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurve,
) -> f64 {
    if dt <= TIME_EPSILON || delta_b <= BEAT_EPSILON {
        return 0.0;
    }
    let raw = match curve {
        TempoCurve::Step => (start_bpm / 60.0) * dt,
        TempoCurve::LinearRamp => {
            if (end_bpm - start_bpm).abs() <= BPM_EPSILON {
                (start_bpm / 60.0) * dt
            } else {
                let slope = (end_bpm - start_bpm) / delta_b;
                (start_bpm / slope) * ((slope * dt) / 60.0).exp_m1()
            }
        }
        TempoCurve::LogRamp => {
            if (end_bpm - start_bpm).abs() <= BPM_EPSILON {
                (start_bpm / 60.0) * dt
            } else {
                let alpha = (end_bpm / start_bpm).ln() / delta_b;
                let arg = (-(start_bpm * alpha * dt) / 60.0).max(-1.0 + 1.0e-15);
                -(1.0 / alpha) * arg.ln_1p()
            }
        }
    };
    raw.clamp(0.0, delta_b)
}

#[cfg(test)]
mod tests;
