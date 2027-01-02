use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn black() -> Self {
        Self { r: 0, g: 0, b: 0 }
    }

    pub fn scaled_brightness(self, permille: u16) -> Self {
        let clamped = u32::from(permille.min(1000));
        let r = ((u32::from(self.r) * clamped) / 1000) as u8;
        let g = ((u32::from(self.g) * clamped) / 1000) as u8;
        let b = ((u32::from(self.b) * clamped) / 1000) as u8;
        Self { r, g, b }
    }

    pub fn blend(self, other: Self, ratio_permille: u16) -> Self {
        let t = u32::from(ratio_permille.min(1000));
        let inv = 1000_u32.saturating_sub(t);
        let r = ((u32::from(self.r) * inv + u32::from(other.r) * t) / 1000) as u8;
        let g = ((u32::from(self.g) * inv + u32::from(other.g) * t) / 1000) as u8;
        let b = ((u32::from(self.b) * inv + u32::from(other.b) * t) / 1000) as u8;
        Self { r, g, b }
    }

    pub fn to_rgb565(self) -> u16 {
        let r = u16::from(self.r >> 3) << 11;
        let g = u16::from(self.g >> 2) << 5;
        let b = u16::from(self.b >> 3);
        r | g | b
    }

    pub fn to_midi_7bit(self) -> (u8, u8, u8) {
        (self.r >> 1, self.g >> 1, self.b >> 1)
    }

    pub fn to_indexed_7bit(self) -> u8 {
        let r = (u16::from(self.r) * 4) / 256;
        let g = (u16::from(self.g) * 7) / 256;
        let b = (u16::from(self.b) * 3) / 256;
        let index = (r * 28 + g * 4 + b).min(127);
        index as u8
    }

    pub fn manhattan_distance(self, other: Self) -> u16 {
        let dr = u16::from(self.r.abs_diff(other.r));
        let dg = u16::from(self.g.abs_diff(other.g));
        let db = u16::from(self.b.abs_diff(other.b));
        dr.saturating_add(dg).saturating_add(db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatrixDimensions {
    pub rows: u8,
    pub cols: u8,
}

impl MatrixDimensions {
    pub fn new(rows: u8, cols: u8) -> Result<Self, LedFeedbackError> {
        if rows == 0 || cols == 0 || rows > 16 || cols > 16 {
            return Err(LedFeedbackError::InvalidMatrixDimensions { rows, cols });
        }
        Ok(Self { rows, cols })
    }

    pub fn total_pads(self) -> usize {
        usize::from(self.rows) * usize::from(self.cols)
    }

    pub fn validate_coord(self, coord: PadCoord) -> Result<(), LedFeedbackError> {
        if coord.row >= self.rows || coord.col >= self.cols {
            return Err(LedFeedbackError::CoordOutOfBounds {
                row: coord.row,
                col: coord.col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        Ok(())
    }

    pub fn to_linear_index(self, coord: PadCoord) -> Result<usize, LedFeedbackError> {
        self.validate_coord(coord)?;
        Ok(usize::from(coord.row) * usize::from(self.cols) + usize::from(coord.col))
    }

    pub fn from_linear_index(self, index: usize) -> Option<PadCoord> {
        if index >= self.total_pads() {
            return None;
        }
        let cols = usize::from(self.cols);
        Some(PadCoord {
            row: (index / cols) as u8,
            col: (index % cols) as u8,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PadCoord {
    pub row: u8,
    pub col: u8,
}

impl PadCoord {
    pub fn new(row: u8, col: u8) -> Self {
        Self { row, col }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadState {
    Empty,
    Loaded,
    Selected,
    Muted,
    Soloed,
    Playing,
    QueuedPlay,
    QueuedStop,
    Recording,
    QueuedRecord,
    ErrorFault,
}

impl PadState {
    pub fn default_color(self) -> RgbColor {
        match self {
            Self::Empty => RgbColor::new(0, 0, 0),
            Self::Loaded => RgbColor::new(48, 88, 136),
            Self::Selected => RgbColor::new(220, 232, 255),
            Self::Muted => RgbColor::new(96, 64, 16),
            Self::Soloed => RgbColor::new(255, 200, 32),
            Self::Playing => RgbColor::new(32, 224, 96),
            Self::QueuedPlay => RgbColor::new(128, 255, 112),
            Self::QueuedStop => RgbColor::new(255, 140, 24),
            Self::Recording => RgbColor::new(255, 28, 28),
            Self::QueuedRecord => RgbColor::new(255, 96, 64),
            Self::ErrorFault => RgbColor::new(255, 0, 180),
        }
    }

    pub fn default_blink_mode(self) -> BlinkMode {
        match self {
            Self::Empty | Self::Loaded | Self::Selected | Self::Muted | Self::Soloed => {
                BlinkMode::Solid
            }
            Self::Playing => BlinkMode::Breathe {
                division: BlinkDivision::Quarter,
                min_permille: 650,
                max_permille: 1000,
            },
            Self::QueuedPlay => BlinkMode::Pulse {
                division: BlinkDivision::Eighth,
                duty_permille: 500,
            },
            Self::QueuedStop => BlinkMode::Pulse {
                division: BlinkDivision::Eighth,
                duty_permille: 400,
            },
            Self::Recording => BlinkMode::Breathe {
                division: BlinkDivision::Half,
                min_permille: 450,
                max_permille: 1000,
            },
            Self::QueuedRecord => BlinkMode::Pulse {
                division: BlinkDivision::Sixteenth,
                duty_permille: 500,
            },
            Self::ErrorFault => BlinkMode::Strobe {
                hz: 6.0,
                duty_permille: 500,
            },
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Self::ErrorFault => 100,
            Self::Recording => 90,
            Self::QueuedRecord => 85,
            Self::QueuedPlay => 80,
            Self::QueuedStop => 78,
            Self::Playing => 70,
            Self::Soloed => 60,
            Self::Selected => 50,
            Self::Muted => 40,
            Self::Loaded => 20,
            Self::Empty => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlinkDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    QuarterTriplet,
    EighthTriplet,
    DottedEighth,
}

impl BlinkDivision {
    pub fn beats_per_cycle(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::DottedEighth => 0.75,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlinkMode {
    Solid,
    Pulse {
        division: BlinkDivision,
        duty_permille: u16,
    },
    Breathe {
        division: BlinkDivision,
        min_permille: u16,
        max_permille: u16,
    },
    Strobe {
        hz: f64,
        duty_permille: u16,
    },
    OneShotFlash {
        duration_ms: u32,
    },
}

impl BlinkMode {
    pub fn validate(self) -> Result<(), LedFeedbackError> {
        match self {
            Self::Solid => Ok(()),
            Self::Pulse { duty_permille, .. } => {
                if duty_permille == 0 || duty_permille > 1000 {
                    return Err(LedFeedbackError::InvalidDutyPermille(duty_permille));
                }
                Ok(())
            }
            Self::Breathe {
                min_permille,
                max_permille,
                ..
            } => {
                if min_permille > 1000 || max_permille > 1000 || min_permille > max_permille {
                    return Err(LedFeedbackError::InvalidBreatheRange {
                        min: min_permille,
                        max: max_permille,
                    });
                }
                Ok(())
            }
            Self::Strobe { hz, duty_permille } => {
                if !hz.is_finite() || hz <= 0.0 || hz > 30.0 {
                    return Err(LedFeedbackError::InvalidStrobeHz(hz));
                }
                if duty_permille == 0 || duty_permille > 1000 {
                    return Err(LedFeedbackError::InvalidDutyPermille(duty_permille));
                }
                Ok(())
            }
            Self::OneShotFlash { duration_ms } => {
                if duration_ms == 0 {
                    return Err(LedFeedbackError::InvalidFlashDuration(duration_ms));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportClock {
    pub bpm: f64,
    pub beat_position: f64,
    pub elapsed_ms: u64,
    pub is_playing: bool,
}

impl TransportClock {
    pub fn new(
        bpm: f64,
        beat_position: f64,
        elapsed_ms: u64,
        is_playing: bool,
    ) -> Result<Self, LedFeedbackError> {
        let clock = Self {
            bpm,
            beat_position,
            elapsed_ms,
            is_playing,
        };
        clock.validate()?;
        Ok(clock)
    }

    pub fn validate(&self) -> Result<(), LedFeedbackError> {
        if !self.bpm.is_finite() || self.bpm < 20.0 || self.bpm > 400.0 {
            return Err(LedFeedbackError::InvalidBpm(self.bpm));
        }
        if !self.beat_position.is_finite() || self.beat_position < 0.0 {
            return Err(LedFeedbackError::InvalidBeatPosition(self.beat_position));
        }
        Ok(())
    }

    pub fn phase_for_division(&self, division: BlinkDivision) -> f64 {
        let beats = division.beats_per_cycle();
        let raw = (self.beat_position / beats).fract();
        if raw < 0.0 { raw + 1.0 } else { raw }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadFeedbackTarget {
    pub coord: PadCoord,
    pub state: PadState,
    pub base_color: RgbColor,
    pub blink_mode: BlinkMode,
    pub brightness_permille: u16,
    pub flash_started_ms: Option<u64>,
    pub dirty_seq: u64,
}

impl PadFeedbackTarget {
    pub fn from_state(coord: PadCoord, state: PadState, dirty_seq: u64) -> Self {
        Self {
            coord,
            state,
            base_color: state.default_color(),
            blink_mode: state.default_blink_mode(),
            brightness_permille: 1000,
            flash_started_ms: None,
            dirty_seq,
        }
    }

    pub fn validate(&self) -> Result<(), LedFeedbackError> {
        if self.brightness_permille > 1000 {
            return Err(LedFeedbackError::InvalidBrightnessPermille(
                self.brightness_permille,
            ));
        }
        self.blink_mode.validate()
    }

    pub fn evaluate_frame(
        &self,
        clock: &TransportClock,
        global_brightness_permille: u16,
    ) -> Result<RgbColor, LedFeedbackError> {
        self.validate()?;
        clock.validate()?;
        if global_brightness_permille > 1000 {
            return Err(LedFeedbackError::InvalidBrightnessPermille(
                global_brightness_permille,
            ));
        }

        let mod_permille: u16 = match self.blink_mode {
            BlinkMode::Solid => 1000,
            BlinkMode::Pulse {
                division,
                duty_permille,
            } => {
                if !clock.is_playing {
                    1000
                } else {
                    let phase = clock.phase_for_division(division);
                    let threshold = f64::from(duty_permille) / 1000.0;
                    if phase < threshold { 1000 } else { 0 }
                }
            }
            BlinkMode::Breathe {
                division,
                min_permille,
                max_permille,
            } => {
                if !clock.is_playing {
                    max_permille
                } else {
                    let phase = clock.phase_for_division(division);
                    let wave = 0.5 - 0.5 * (2.0 * PI * phase).cos();
                    let span = f64::from(max_permille.saturating_sub(min_permille));
                    let value = f64::from(min_permille) + wave * span;
                    value.round().clamp(0.0, 1000.0) as u16
                }
            }
            BlinkMode::Strobe { hz, duty_permille } => {
                let period_ms = 1000.0 / hz;
                let phase = ((clock.elapsed_ms as f64) / period_ms).fract();
                let threshold = f64::from(duty_permille) / 1000.0;
                if phase < threshold { 1000 } else { 0 }
            }
            BlinkMode::OneShotFlash { duration_ms } => match self.flash_started_ms {
                Some(start_ms) => {
                    let elapsed = clock.elapsed_ms.saturating_sub(start_ms);
                    if elapsed < u64::from(duration_ms) {
                        let remain = u64::from(duration_ms).saturating_sub(elapsed);
                        ((remain * 1000) / u64::from(duration_ms)).min(1000) as u16
                    } else {
                        0
                    }
                }
                None => 0,
            },
        };

        let local_scale = u32::from(self.brightness_permille);
        let global_scale = u32::from(global_brightness_permille);
        let mod_scale = u32::from(mod_permille);
        let combined = ((local_scale * global_scale) / 1000 * mod_scale) / 1000;
        Ok(self.base_color.scaled_brightness(combined as u16))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorEncoding {
    RawRgb24,
    Rgb565,
    MidiSevenBitRgb,
    IndexedPalette7Bit,
}

impl ColorEncoding {
    pub fn bytes_per_pad(self) -> usize {
        match self {
            Self::RawRgb24 => 3,
            Self::Rgb565 => 2,
            Self::MidiSevenBitRgb => 3,
            Self::IndexedPalette7Bit => 1,
        }
    }

    pub fn normalize_color(self, color: RgbColor) -> RgbColor {
        match self {
            Self::RawRgb24 => color,
            Self::Rgb565 => RgbColor::new(color.r & 0xF8, color.g & 0xFC, color.b & 0xF8),
            Self::MidiSevenBitRgb => RgbColor::new(color.r & 0xFE, color.g & 0xFE, color.b & 0xFE),
            Self::IndexedPalette7Bit => color,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub max_bytes_per_sec: u32,
    pub max_frames_per_sec: u16,
    pub min_interval_ms: u32,
    pub delta_threshold: u16,
    pub batch_header_bytes: usize,
    pub per_pad_addr_bytes: usize,
    pub max_batch_pads: usize,
    pub allow_keyframe_refresh: bool,
    pub keyframe_interval_ms: u32,
}

impl ThrottleConfig {
    pub fn usb_midi_safe() -> Self {
        Self {
            max_bytes_per_sec: 2400,
            max_frames_per_sec: 30,
            min_interval_ms: 33,
            delta_threshold: 4,
            batch_header_bytes: 6,
            per_pad_addr_bytes: 1,
            max_batch_pads: 64,
            allow_keyframe_refresh: true,
            keyframe_interval_ms: 2000,
        }
    }

    pub fn din_midi_low_bandwidth() -> Self {
        Self {
            max_bytes_per_sec: 1200,
            max_frames_per_sec: 15,
            min_interval_ms: 66,
            delta_threshold: 12,
            batch_header_bytes: 5,
            per_pad_addr_bytes: 1,
            max_batch_pads: 16,
            allow_keyframe_refresh: true,
            keyframe_interval_ms: 4000,
        }
    }

    pub fn validate(&self) -> Result<(), LedFeedbackError> {
        if self.max_bytes_per_sec == 0 {
            return Err(LedFeedbackError::InvalidThrottleBandwidth);
        }
        if self.max_frames_per_sec == 0 || self.min_interval_ms == 0 {
            return Err(LedFeedbackError::InvalidThrottleInterval);
        }
        if self.max_batch_pads == 0 {
            return Err(LedFeedbackError::InvalidMaxBatchPads);
        }
        Ok(())
    }

    pub fn bytes_per_update(self, encoding: ColorEncoding) -> usize {
        self.per_pad_addr_bytes + encoding.bytes_per_pad()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedFramePacket {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub encoding: ColorEncoding,
    pub is_keyframe: bool,
    pub updates: BTreeMap<PadCoord, RgbColor>,
    pub wire_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedFeedbackStats {
    pub emitted_packets_total: u64,
    pub emitted_bytes_total: u64,
    pub dropped_or_coalesced_updates: u64,
    pub pending_deferred_count: usize,
    pub active_pads_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PadLedController {
    dimensions: MatrixDimensions,
    encoding: ColorEncoding,
    throttle: ThrottleConfig,
    global_brightness_permille: u16,
    targets: BTreeMap<PadCoord, PadFeedbackTarget>,
    last_sent: BTreeMap<PadCoord, RgbColor>,
    deferred_coords: BTreeSet<PadCoord>,
    last_emit_ms: Option<u64>,
    last_keyframe_ms: Option<u64>,
    last_clock_ms: Option<u64>,
    packet_seq: u64,
    next_dirty_seq: u64,
    token_bucket_bytes: f64,
    emitted_packets_total: u64,
    emitted_bytes_total: u64,
    dropped_or_coalesced_updates: u64,
}

impl PadLedController {
    pub fn new(
        dimensions: MatrixDimensions,
        encoding: ColorEncoding,
        throttle: ThrottleConfig,
    ) -> Result<Self, LedFeedbackError> {
        throttle.validate()?;
        let initial_bucket = f64::from(throttle.max_bytes_per_sec);
        Ok(Self {
            dimensions,
            encoding,
            throttle,
            global_brightness_permille: 1000,
            targets: BTreeMap::new(),
            last_sent: BTreeMap::new(),
            deferred_coords: BTreeSet::new(),
            last_emit_ms: None,
            last_keyframe_ms: None,
            last_clock_ms: None,
            packet_seq: 0,
            next_dirty_seq: 1,
            token_bucket_bytes: initial_bucket,
            emitted_packets_total: 0,
            emitted_bytes_total: 0,
            dropped_or_coalesced_updates: 0,
        })
    }

    pub fn dimensions(&self) -> MatrixDimensions {
        self.dimensions
    }

    pub fn set_global_brightness(&mut self, permille: u16) -> Result<(), LedFeedbackError> {
        if permille > 1000 {
            return Err(LedFeedbackError::InvalidBrightnessPermille(permille));
        }
        self.global_brightness_permille = permille;
        Ok(())
    }

    pub fn set_pad_state(
        &mut self,
        coord: PadCoord,
        state: PadState,
    ) -> Result<(), LedFeedbackError> {
        self.dimensions.validate_coord(coord)?;
        let seq = self.next_dirty_seq;
        self.next_dirty_seq = self.next_dirty_seq.saturating_add(1);
        let target = PadFeedbackTarget::from_state(coord, state, seq);
        self.targets.insert(coord, target);
        Ok(())
    }

    pub fn set_pad_target(
        &mut self,
        mut target: PadFeedbackTarget,
    ) -> Result<(), LedFeedbackError> {
        self.dimensions.validate_coord(target.coord)?;
        target.validate()?;
        target.dirty_seq = self.next_dirty_seq;
        self.next_dirty_seq = self.next_dirty_seq.saturating_add(1);
        self.targets.insert(target.coord, target);
        Ok(())
    }

    pub fn clear_pad(&mut self, coord: PadCoord) -> Result<(), LedFeedbackError> {
        self.dimensions.validate_coord(coord)?;
        self.targets.remove(&coord);
        self.deferred_coords.insert(coord);
        Ok(())
    }

    pub fn trigger_one_shot_flash(
        &mut self,
        coord: PadCoord,
        color: RgbColor,
        duration_ms: u32,
        started_ms: u64,
    ) -> Result<(), LedFeedbackError> {
        self.dimensions.validate_coord(coord)?;
        if duration_ms == 0 {
            return Err(LedFeedbackError::InvalidFlashDuration(duration_ms));
        }
        let seq = self.next_dirty_seq;
        self.next_dirty_seq = self.next_dirty_seq.saturating_add(1);
        let target = PadFeedbackTarget {
            coord,
            state: PadState::Playing,
            base_color: color,
            blink_mode: BlinkMode::OneShotFlash { duration_ms },
            brightness_permille: 1000,
            flash_started_ms: Some(started_ms),
            dirty_seq: seq,
        };
        self.targets.insert(coord, target);
        Ok(())
    }

    pub fn pending_deferred_count(&self) -> usize {
        self.deferred_coords.len()
    }

    pub fn snapshot_stats(&self) -> LedFeedbackStats {
        LedFeedbackStats {
            emitted_packets_total: self.emitted_packets_total,
            emitted_bytes_total: self.emitted_bytes_total,
            dropped_or_coalesced_updates: self.dropped_or_coalesced_updates,
            pending_deferred_count: self.deferred_coords.len(),
            active_pads_count: self.targets.len(),
        }
    }

    fn refill_tokens(&mut self, now_ms: u64) -> Result<(), LedFeedbackError> {
        if let Some(prev_ms) = self.last_clock_ms {
            if now_ms < prev_ms {
                return Err(LedFeedbackError::TimestampRegression {
                    previous_ms: prev_ms,
                    current_ms: now_ms,
                });
            }
            let dt_ms = now_ms.saturating_sub(prev_ms);
            let added = (dt_ms as f64) * f64::from(self.throttle.max_bytes_per_sec) / 1000.0;
            let cap = f64::from(self.throttle.max_bytes_per_sec);
            self.token_bucket_bytes = (self.token_bucket_bytes + added).min(cap);
        }
        self.last_clock_ms = Some(now_ms);
        Ok(())
    }

    fn min_frame_gap_ms(&self) -> u64 {
        let fps_gap = (1000_u64 + u64::from(self.throttle.max_frames_per_sec) - 1)
            / u64::from(self.throttle.max_frames_per_sec);
        u64::from(self.throttle.min_interval_ms).max(fps_gap)
    }

    pub fn force_keyframe(
        &mut self,
        clock: &TransportClock,
    ) -> Result<LedFramePacket, LedFeedbackError> {
        clock.validate()?;
        self.refill_tokens(clock.elapsed_ms)?;
        let mut updates = BTreeMap::new();
        for (&coord, target) in &self.targets {
            let color = self
                .encoding
                .normalize_color(target.evaluate_frame(clock, self.global_brightness_permille)?);
            updates.insert(coord, color);
            self.last_sent.insert(coord, color);
        }
        self.deferred_coords.clear();
        let per_pad = self.throttle.bytes_per_update(self.encoding);
        let wire_bytes = self.throttle.batch_header_bytes + updates.len() * per_pad;
        self.packet_seq = self.packet_seq.saturating_add(1);
        self.last_emit_ms = Some(clock.elapsed_ms);
        self.last_keyframe_ms = Some(clock.elapsed_ms);
        self.emitted_packets_total = self.emitted_packets_total.saturating_add(1);
        self.emitted_bytes_total = self.emitted_bytes_total.saturating_add(wire_bytes as u64);
        self.token_bucket_bytes = (self.token_bucket_bytes - wire_bytes as f64).max(0.0);
        Ok(LedFramePacket {
            seq: self.packet_seq,
            timestamp_ms: clock.elapsed_ms,
            encoding: self.encoding,
            is_keyframe: true,
            updates,
            wire_bytes,
        })
    }

    pub fn sync_tick(
        &mut self,
        clock: &TransportClock,
    ) -> Result<Option<LedFramePacket>, LedFeedbackError> {
        clock.validate()?;
        self.refill_tokens(clock.elapsed_ms)?;

        let min_gap = self.min_frame_gap_ms();
        if let Some(last_emit) = self.last_emit_ms
            && clock.elapsed_ms.saturating_sub(last_emit) < min_gap
        {
            return Ok(None);
        }

        let need_keyframe = self.throttle.allow_keyframe_refresh
            && self.last_keyframe_ms.is_some_and(|last_kf| {
                clock.elapsed_ms.saturating_sub(last_kf)
                    >= u64::from(self.throttle.keyframe_interval_ms)
            });

        let mut candidates: Vec<(u8, u64, PadCoord, RgbColor)> = Vec::new();
        let mut cleared_coords: Vec<PadCoord> = Vec::new();
        for (&coord, target) in &self.targets {
            let color = self
                .encoding
                .normalize_color(target.evaluate_frame(clock, self.global_brightness_permille)?);
            let changed = match self.last_sent.get(&coord).copied() {
                None => true,
                Some(prev) => {
                    need_keyframe
                        || color.manhattan_distance(prev) >= self.throttle.delta_threshold
                        || (color == RgbColor::black() && prev != RgbColor::black())
                        || self.deferred_coords.contains(&coord)
                }
            };
            if changed {
                candidates.push((target.state.priority(), target.dirty_seq, coord, color));
            }
        }
        for &coord in &self.deferred_coords {
            if !self.targets.contains_key(&coord) {
                cleared_coords.push(coord);
                candidates.push((
                    PadState::Empty.priority(),
                    u64::MAX,
                    coord,
                    RgbColor::black(),
                ));
            }
        }

        if candidates.is_empty() {
            return Ok(None);
        }

        let per_pad = self.throttle.bytes_per_update(self.encoding);
        let min_packet_bytes = self.throttle.batch_header_bytes + per_pad;
        let available_bytes = self.token_bucket_bytes.floor() as usize;
        if available_bytes < min_packet_bytes {
            for &(_, _, coord, _) in &candidates {
                self.deferred_coords.insert(coord);
            }
            self.dropped_or_coalesced_updates = self
                .dropped_or_coalesced_updates
                .saturating_add(candidates.len() as u64);
            return Ok(None);
        }

        let budget_pads =
            (available_bytes.saturating_sub(self.throttle.batch_header_bytes)) / per_pad;
        let max_pads = budget_pads.min(self.throttle.max_batch_pads).max(1);

        candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let mut updates = BTreeMap::new();
        for (idx, (_, _, coord, color)) in candidates.iter().enumerate() {
            if idx < max_pads {
                updates.insert(*coord, *color);
                if self.targets.contains_key(coord) {
                    self.last_sent.insert(*coord, *color);
                } else {
                    self.last_sent.remove(coord);
                }
                self.deferred_coords.remove(coord);
            } else {
                self.deferred_coords.insert(*coord);
                self.dropped_or_coalesced_updates =
                    self.dropped_or_coalesced_updates.saturating_add(1);
            }
        }
        for coord in cleared_coords {
            if !self.targets.contains_key(&coord) && updates.contains_key(&coord) {
                self.deferred_coords.remove(&coord);
            }
        }

        let wire_bytes = self.throttle.batch_header_bytes + updates.len() * per_pad;
        self.packet_seq = self.packet_seq.saturating_add(1);
        self.last_emit_ms = Some(clock.elapsed_ms);
        if need_keyframe {
            self.last_keyframe_ms = Some(clock.elapsed_ms);
        }
        self.emitted_packets_total = self.emitted_packets_total.saturating_add(1);
        self.emitted_bytes_total = self.emitted_bytes_total.saturating_add(wire_bytes as u64);
        self.token_bucket_bytes = (self.token_bucket_bytes - wire_bytes as f64).max(0.0);

        Ok(Some(LedFramePacket {
            seq: self.packet_seq,
            timestamp_ms: clock.elapsed_ms,
            encoding: self.encoding,
            is_keyframe: need_keyframe,
            updates,
            wire_bytes,
        }))
    }

    pub fn format_summary_zh(&self) -> String {
        let stats = self.snapshot_stats();
        format!(
            "打击垫矩阵={}x{} | 已发包={} | 总字节={} | 合并延后={} | 待补发={} | 活跃垫={}",
            self.dimensions.rows,
            self.dimensions.cols,
            stats.emitted_packets_total,
            stats.emitted_bytes_total,
            stats.dropped_or_coalesced_updates,
            stats.pending_deferred_count,
            stats.active_pads_count
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LedFeedbackError {
    InvalidMatrixDimensions {
        rows: u8,
        cols: u8,
    },
    CoordOutOfBounds {
        row: u8,
        col: u8,
        rows: u8,
        cols: u8,
    },
    InvalidBpm(f64),
    InvalidBeatPosition(f64),
    InvalidDutyPermille(u16),
    InvalidBrightnessPermille(u16),
    InvalidBreatheRange {
        min: u16,
        max: u16,
    },
    InvalidStrobeHz(f64),
    InvalidFlashDuration(u32),
    InvalidThrottleBandwidth,
    InvalidThrottleInterval,
    InvalidMaxBatchPads,
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for LedFeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMatrixDimensions { rows, cols } => {
                write!(f, "矩阵尺寸无效：{}x{}（允许范围 1..=16）", rows, cols)
            }
            Self::CoordOutOfBounds {
                row,
                col,
                rows,
                cols,
            } => {
                write!(
                    f,
                    "打击垫坐标越界：({}, {}) 超出 {}x{} 矩阵范围",
                    row, col, rows, cols
                )
            }
            Self::InvalidBpm(bpm) => {
                write!(f, "速度 BPM 无效：{}（允许范围 20.0..=400.0）", bpm)
            }
            Self::InvalidBeatPosition(beat) => {
                write!(f, "拍号位置无效：{}（必须为非负有限数值）", beat)
            }
            Self::InvalidDutyPermille(duty) => {
                write!(f, "占空比千分比无效：{}（允许范围 1..=1000）", duty)
            }
            Self::InvalidBrightnessPermille(val) => {
                write!(f, "亮度千分比无效：{}（允许范围 0..=1000）", val)
            }
            Self::InvalidBreatheRange { min, max } => {
                write!(
                    f,
                    "呼吸亮度范围无效：min={} max={}（需满足 0 <= min <= max <= 1000）",
                    min, max
                )
            }
            Self::InvalidStrobeHz(hz) => {
                write!(f, "频闪频率无效：{} Hz（允许范围 (0.0, 30.0]）", hz)
            }
            Self::InvalidFlashDuration(ms) => {
                write!(f, "单次闪烁时长无效：{} ms（必须大于 0）", ms)
            }
            Self::InvalidThrottleBandwidth => {
                write!(f, "节流带宽上限无效：必须大于 0 字节每秒")
            }
            Self::InvalidThrottleInterval => {
                write!(f, "节流帧率或最小发包间隔无效：必须大于 0")
            }
            Self::InvalidMaxBatchPads => {
                write!(f, "单包最大打击垫数量无效：必须大于 0")
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时钟时间戳回退：当前 {} ms 小于上次 {} ms",
                    current_ms, previous_ms
                )
            }
        }
    }
}

impl std::error::Error for LedFeedbackError {}

#[cfg(test)]
mod tests;
