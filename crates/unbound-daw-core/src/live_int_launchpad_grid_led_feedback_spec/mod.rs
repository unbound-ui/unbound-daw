use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PHYSICAL_GRID_ROWS: u8 = 8;
const PHYSICAL_GRID_COLS: u8 = 8;
const PHYSICAL_GRID_CELLS: usize = 64;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const MAX_PALETTE_INDEX: u8 = 127;
const MIDI_STATUS_NOTE_ON_BASE: u8 = 0x90;
const MIDI_SYSEX_START: u8 = 0xF0;
const MIDI_SYSEX_END: u8 = 0xF7;
const SYSEX_CMD_LED_LIGHTING: u8 = 0x03;
const SYSEX_ENTRY_KIND_PALETTE: u8 = 0x00;
const SYSEX_ENTRY_KIND_RGB: u8 = 0x03;
const SYSEX_DEFAULT_MANUFACTURER: [u8; 3] = [0x00, 0x20, 0x29];
const SYSEX_DEFAULT_MODEL_ID: u8 = 0x02;
const SYSEX_DEFAULT_DEVICE_ID: u8 = 0x0D;
const MIN_TARGET_FPS: u8 = 1;
const MAX_TARGET_FPS: u8 = 60;
const DEFAULT_TARGET_FPS: u8 = 24;
const DEFAULT_MAX_BYTES_PER_FRAME: usize = 160;
const DEFAULT_MAX_BYTES_PER_SECOND: usize = 2048;
const DEFAULT_BURST_CAPACITY_BYTES: usize = 512;
const DEFAULT_RESERVE_CONTROL_BYTES: usize = 32;
const DEFAULT_MAX_SYSEX_ENTRIES: usize = 16;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const NOTE_ROW_STRIDE_PROGRAMMER: u8 = 10;
const NOTE_BASE_PROGRAMMER: u8 = 11;
const NOTE_ROW_STRIDE_LIVE_SESSION: u8 = 16;
const MAX_MIDI_CHANNEL: u8 = 15;
const STARVATION_PROMOTION_FRAMES: u32 = 6;
const MILLI_SCALE: u16 = 1000;
const BPS_SCALE: u32 = 10_000;
const PI_TWO: f64 = std::f64::consts::TAU;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedSpecError {
    OutOfGridBounds {
        row: u8,
        col: u8,
    },
    InvalidViewportDimension {
        width: u8,
        height: u8,
    },
    EmptyProjectMatrix {
        tracks: usize,
        scenes: usize,
    },
    MatrixCoordOutOfBounds {
        track: usize,
        scene: usize,
        tracks: usize,
        scenes: usize,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidPaletteIndex {
        index: u8,
    },
    InvalidRgbComponent {
        channel_name: &'static str,
        value: u8,
    },
    InvalidTargetFps {
        fps: u8,
    },
    InvalidBpm {
        bpm_millis: i64,
    },
    InvalidBandwidthConfig {
        reason: &'static str,
    },
    InvalidSysexHeader {
        reason: &'static str,
    },
    InvalidSysexFraming {
        reason: &'static str,
    },
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    EmptySysexChunk,
    MidiPacketDataOverflow {
        byte: u8,
    },
}

impl fmt::Display for LedSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfGridBounds { row, col } => {
                write!(f, "物理网格坐标越界：行 {row}，列 {col}（有效范围为 0..8）")
            }
            Self::InvalidViewportDimension { width, height } => {
                write!(
                    f,
                    "视口尺寸非法：宽 {width}，高 {height}（必须为 1..=8 且不超过物理网格）"
                )
            }
            Self::EmptyProjectMatrix { tracks, scenes } => {
                write!(
                    f,
                    "工程矩阵尺寸非法：轨道数 {tracks}，场景数 {scenes}（至少为 1）"
                )
            }
            Self::MatrixCoordOutOfBounds {
                track,
                scene,
                tracks,
                scenes,
            } => {
                write!(
                    f,
                    "工程矩阵坐标越界：轨道 {track}/{tracks}，场景 {scene}/{scenes}"
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号非法：{note}（有效范围为 0..=127）")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道非法：{channel}（有效范围为 0..=15）")
            }
            Self::InvalidPaletteIndex { index } => {
                write!(f, "调色板索引非法：{index}（有效范围为 0..=127）")
            }
            Self::InvalidRgbComponent {
                channel_name,
                value,
            } => {
                write!(
                    f,
                    "7 位 RGB 通道 {channel_name} 数值非法：{value}（有效范围为 0..=127）"
                )
            }
            Self::InvalidTargetFps { fps } => {
                write!(f, "目标帧率非法：{fps}（有效范围为 1..=60 FPS）")
            }
            Self::InvalidBpm { bpm_millis } => {
                write!(
                    f,
                    "节拍速度非法：{bpm_millis} 毫拍每分钟（有效范围为 20..=400 BPM）"
                )
            }
            Self::InvalidBandwidthConfig { reason } => {
                write!(f, "带宽预算配置非法：{reason}")
            }
            Self::InvalidSysexHeader { reason } => {
                write!(f, "SysEx 包头非法：{reason}")
            }
            Self::InvalidSysexFraming { reason } => {
                write!(f, "SysEx 帧结构非法：{reason}")
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳回退：上次 {previous_ms} 毫秒，本次 {current_ms} 毫秒"
                )
            }
            Self::EmptySysexChunk => {
                write!(f, "SysEx 批量刷新分片不能为空")
            }
            Self::MidiPacketDataOverflow { byte } => {
                write!(f, "MIDI 数据字节溢出：0x{byte:02X}（必须小于等于 0x7F）")
            }
        }
    }
}

impl Error for LedSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GridCoord {
    pub row: u8,
    pub col: u8,
}

impl GridCoord {
    pub fn new(row: u8, col: u8) -> Result<Self, LedSpecError> {
        if row >= PHYSICAL_GRID_ROWS || col >= PHYSICAL_GRID_COLS {
            return Err(LedSpecError::OutOfGridBounds { row, col });
        }
        Ok(Self { row, col })
    }

    pub fn bit_index(self) -> usize {
        (self.row as usize) * (PHYSICAL_GRID_COLS as usize) + (self.col as usize)
    }

    pub fn from_bit_index(index: usize) -> Result<Self, LedSpecError> {
        if index >= PHYSICAL_GRID_CELLS {
            let row = (index / (PHYSICAL_GRID_COLS as usize)) as u8;
            let col = (index % (PHYSICAL_GRID_COLS as usize)) as u8;
            return Err(LedSpecError::OutOfGridBounds { row, col });
        }
        let row = (index / (PHYSICAL_GRID_COLS as usize)) as u8;
        let col = (index % (PHYSICAL_GRID_COLS as usize)) as u8;
        Ok(Self { row, col })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatrixCoord {
    pub track: usize,
    pub scene: usize,
}

impl MatrixCoord {
    pub fn new(track: usize, scene: usize) -> Self {
        Self { track, scene }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixDimensions {
    pub tracks: usize,
    pub scenes: usize,
}

impl MatrixDimensions {
    pub fn new(tracks: usize, scenes: usize) -> Result<Self, LedSpecError> {
        if tracks == 0 || scenes == 0 {
            return Err(LedSpecError::EmptyProjectMatrix { tracks, scenes });
        }
        Ok(Self { tracks, scenes })
    }

    pub fn contains(self, coord: MatrixCoord) -> bool {
        coord.track < self.tracks && coord.scene < self.scenes
    }

    pub fn validate_coord(self, coord: MatrixCoord) -> Result<(), LedSpecError> {
        if !self.contains(coord) {
            return Err(LedSpecError::MatrixCoordOutOfBounds {
                track: coord.track,
                scene: coord.scene,
                tracks: self.tracks,
                scenes: self.scenes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiLayoutMode {
    Programmer,
    LiveSession,
}

impl MidiLayoutMode {
    pub fn coord_to_note(self, coord: GridCoord) -> Result<u8, LedSpecError> {
        let valid = GridCoord::new(coord.row, coord.col)?;
        let note = match self {
            Self::Programmer => {
                let inverted_row = (PHYSICAL_GRID_ROWS - 1).saturating_sub(valid.row);
                NOTE_BASE_PROGRAMMER
                    .saturating_add(inverted_row.saturating_mul(NOTE_ROW_STRIDE_PROGRAMMER))
                    .saturating_add(valid.col)
            }
            Self::LiveSession => valid
                .row
                .saturating_mul(NOTE_ROW_STRIDE_LIVE_SESSION)
                .saturating_add(valid.col),
        };
        if note > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidMidiNote { note });
        }
        Ok(note)
    }

    pub fn note_to_coord(self, note: u8) -> Result<GridCoord, LedSpecError> {
        if note > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidMidiNote { note });
        }
        match self {
            Self::Programmer => {
                if note < NOTE_BASE_PROGRAMMER {
                    return Err(LedSpecError::InvalidMidiNote { note });
                }
                let offset = note - NOTE_BASE_PROGRAMMER;
                let inverted_row = offset / NOTE_ROW_STRIDE_PROGRAMMER;
                let col = offset % NOTE_ROW_STRIDE_PROGRAMMER;
                if inverted_row >= PHYSICAL_GRID_ROWS || col >= PHYSICAL_GRID_COLS {
                    return Err(LedSpecError::InvalidMidiNote { note });
                }
                let row = (PHYSICAL_GRID_ROWS - 1) - inverted_row;
                GridCoord::new(row, col)
            }
            Self::LiveSession => {
                let row = note / NOTE_ROW_STRIDE_LIVE_SESSION;
                let col = note % NOTE_ROW_STRIDE_LIVE_SESSION;
                GridCoord::new(row, col)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollRequest {
    pub direction: ScrollDirection,
    pub step: usize,
    pub clamp_to_bounds: bool,
}

impl ScrollRequest {
    pub fn new(direction: ScrollDirection, step: usize) -> Self {
        Self {
            direction,
            step,
            clamp_to_bounds: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportBox {
    pub origin_track: usize,
    pub origin_scene: usize,
    pub width: u8,
    pub height: u8,
}

impl Default for ViewportBox {
    fn default() -> Self {
        Self {
            origin_track: 0,
            origin_scene: 0,
            width: PHYSICAL_GRID_COLS,
            height: PHYSICAL_GRID_ROWS,
        }
    }
}

impl ViewportBox {
    pub fn new(
        origin_track: usize,
        origin_scene: usize,
        width: u8,
        height: u8,
    ) -> Result<Self, LedSpecError> {
        if width == 0 || height == 0 || width > PHYSICAL_GRID_COLS || height > PHYSICAL_GRID_ROWS {
            return Err(LedSpecError::InvalidViewportDimension { width, height });
        }
        Ok(Self {
            origin_track,
            origin_scene,
            width,
            height,
        })
    }

    pub fn physical_to_matrix(self, coord: GridCoord) -> Result<MatrixCoord, LedSpecError> {
        let valid = GridCoord::new(coord.row, coord.col)?;
        if valid.col >= self.width || valid.row >= self.height {
            return Err(LedSpecError::OutOfGridBounds {
                row: valid.row,
                col: valid.col,
            });
        }
        Ok(MatrixCoord {
            track: self.origin_track.saturating_add(valid.col as usize),
            scene: self.origin_scene.saturating_add(valid.row as usize),
        })
    }

    pub fn matrix_to_physical(self, coord: MatrixCoord) -> Option<GridCoord> {
        let rel_track = coord.track.checked_sub(self.origin_track)?;
        let rel_scene = coord.scene.checked_sub(self.origin_scene)?;
        if rel_track >= self.width as usize || rel_scene >= self.height as usize {
            return None;
        }
        GridCoord::new(rel_scene as u8, rel_track as u8).ok()
    }

    pub fn visible_mask(self) -> DirtyMask {
        let mut mask = DirtyMask::empty();
        for row in 0..self.height {
            for col in 0..self.width {
                if let Ok(coord) = GridCoord::new(row, col) {
                    mask.set(coord);
                }
            }
        }
        mask
    }

    pub fn clamp_to_matrix(&mut self, dims: MatrixDimensions) -> bool {
        let max_origin_track = dims.tracks.saturating_sub(self.width as usize);
        let max_origin_scene = dims.scenes.saturating_sub(self.height as usize);
        let mut clamped = false;
        if self.origin_track > max_origin_track {
            self.origin_track = max_origin_track;
            clamped = true;
        }
        if self.origin_scene > max_origin_scene {
            self.origin_scene = max_origin_scene;
            clamped = true;
        }
        clamped
    }

    pub fn scroll(&mut self, request: ScrollRequest, dims: MatrixDimensions) -> ScrollResult {
        let old_track = self.origin_track;
        let old_scene = self.origin_scene;
        let max_origin_track = dims.tracks.saturating_sub(self.width as usize);
        let max_origin_scene = dims.scenes.saturating_sub(self.height as usize);
        let mut clamped = false;

        match request.direction {
            ScrollDirection::Left => {
                if request.step > self.origin_track {
                    self.origin_track = 0;
                    clamped = true;
                } else {
                    self.origin_track = self.origin_track.saturating_sub(request.step);
                }
            }
            ScrollDirection::Right => {
                let target = self.origin_track.saturating_add(request.step);
                if request.clamp_to_bounds && target > max_origin_track {
                    self.origin_track = max_origin_track;
                    clamped = true;
                } else {
                    self.origin_track = target;
                }
            }
            ScrollDirection::Up => {
                if request.step > self.origin_scene {
                    self.origin_scene = 0;
                    clamped = true;
                } else {
                    self.origin_scene = self.origin_scene.saturating_sub(request.step);
                }
            }
            ScrollDirection::Down => {
                let target = self.origin_scene.saturating_add(request.step);
                if request.clamp_to_bounds && target > max_origin_scene {
                    self.origin_scene = max_origin_scene;
                    clamped = true;
                } else {
                    self.origin_scene = target;
                }
            }
        }

        let moved_tracks = self.origin_track as isize - old_track as isize;
        let moved_scenes = self.origin_scene as isize - old_scene as isize;
        let dirty_mask = if moved_tracks != 0 || moved_scenes != 0 {
            self.visible_mask()
        } else {
            DirtyMask::empty()
        };

        ScrollResult {
            viewport: *self,
            moved_tracks,
            moved_scenes,
            clamped,
            dirty_mask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollResult {
    pub viewport: ViewportBox,
    pub moved_tracks: isize,
    pub moved_scenes: isize,
    pub clamped: bool,
    pub dirty_mask: DirtyMask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyMask {
    bits: u64,
}

impl DirtyMask {
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn full() -> Self {
        Self { bits: u64::MAX }
    }

    pub fn from_raw(bits: u64) -> Self {
        Self { bits }
    }

    pub fn raw(self) -> u64 {
        self.bits
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn count(self) -> usize {
        self.bits.count_ones() as usize
    }

    pub fn set(&mut self, coord: GridCoord) {
        if coord.row < PHYSICAL_GRID_ROWS && coord.col < PHYSICAL_GRID_COLS {
            self.bits |= 1u64 << coord.bit_index();
        }
    }

    pub fn clear(&mut self, coord: GridCoord) {
        if coord.row < PHYSICAL_GRID_ROWS && coord.col < PHYSICAL_GRID_COLS {
            self.bits &= !(1u64 << coord.bit_index());
        }
    }

    pub fn contains(self, coord: GridCoord) -> bool {
        if coord.row >= PHYSICAL_GRID_ROWS || coord.col >= PHYSICAL_GRID_COLS {
            return false;
        }
        (self.bits & (1u64 << coord.bit_index())) != 0
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    pub fn intersect(self, other: Self) -> Self {
        Self {
            bits: self.bits & other.bits,
        }
    }

    pub fn difference(self, other: Self) -> Self {
        Self {
            bits: self.bits & !other.bits,
        }
    }

    pub fn coords(self) -> Vec<GridCoord> {
        let mut list = Vec::with_capacity(self.count());
        let mut remaining = self.bits;
        while remaining != 0 {
            let idx = remaining.trailing_zeros() as usize;
            if let Ok(coord) = GridCoord::from_bit_index(idx) {
                list.push(coord);
            }
            remaining &= remaining - 1;
        }
        list
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipCellState {
    Empty,
    Stopped { color_index: u8 },
    Playing { color_index: u8 },
    QueuedLaunch { color_index: u8 },
    QueuedStop { color_index: u8 },
    Recording { color_index: u8 },
    QueuedRecord { color_index: u8 },
    SelectedEmpty,
    TrackMuted,
    TrackArmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CellPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

impl ClipCellState {
    pub fn priority(self) -> CellPriority {
        match self {
            Self::Recording { .. } | Self::QueuedRecord { .. } => CellPriority::Critical,
            Self::Playing { .. } | Self::QueuedLaunch { .. } | Self::QueuedStop { .. } => {
                CellPriority::High
            }
            Self::Stopped { .. } | Self::TrackArmed | Self::TrackMuted => CellPriority::Normal,
            Self::Empty | Self::SelectedEmpty => CellPriority::Low,
        }
    }

    pub fn validate(self) -> Result<(), LedSpecError> {
        match self {
            Self::Stopped { color_index }
            | Self::Playing { color_index }
            | Self::QueuedLaunch { color_index }
            | Self::QueuedStop { color_index }
            | Self::Recording { color_index }
            | Self::QueuedRecord { color_index } => {
                if color_index > MAX_PALETTE_INDEX {
                    return Err(LedSpecError::InvalidPaletteIndex { index: color_index });
                }
                Ok(())
            }
            Self::Empty | Self::SelectedEmpty | Self::TrackMuted | Self::TrackArmed => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedAnimationMode {
    Static,
    Pulse,
    Flash,
    DualColorBreath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatSubdivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
}

impl BeatSubdivision {
    pub fn cycles_per_beat(self) -> f64 {
        match self {
            Self::Whole => 0.25,
            Self::Half => 0.5,
            Self::Quarter => 1.0,
            Self::Eighth => 2.0,
            Self::Sixteenth => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedOutputMode {
    PaletteIndex,
    RgbSysEx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedTargetColor {
    Palette { index: u8 },
    Rgb7Bit { r: u8, g: u8, b: u8 },
}

impl LedTargetColor {
    pub fn validate(self) -> Result<(), LedSpecError> {
        match self {
            Self::Palette { index } => {
                if index > MAX_PALETTE_INDEX {
                    return Err(LedSpecError::InvalidPaletteIndex { index });
                }
                Ok(())
            }
            Self::Rgb7Bit { r, g, b } => {
                if r > MAX_MIDI_DATA_BYTE {
                    return Err(LedSpecError::InvalidRgbComponent {
                        channel_name: "R",
                        value: r,
                    });
                }
                if g > MAX_MIDI_DATA_BYTE {
                    return Err(LedSpecError::InvalidRgbComponent {
                        channel_name: "G",
                        value: g,
                    });
                }
                if b > MAX_MIDI_DATA_BYTE {
                    return Err(LedSpecError::InvalidRgbComponent {
                        channel_name: "B",
                        value: b,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedBehaviorSpec {
    pub mode: LedAnimationMode,
    pub primary: LedTargetColor,
    pub secondary: LedTargetColor,
    pub subdivision: BeatSubdivision,
}

impl LedBehaviorSpec {
    pub fn from_cell_state(state: ClipCellState) -> Result<Self, LedSpecError> {
        state.validate()?;
        let spec = match state {
            ClipCellState::Empty => Self {
                mode: LedAnimationMode::Static,
                primary: LedTargetColor::Palette { index: 0 },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::SelectedEmpty => Self {
                mode: LedAnimationMode::Static,
                primary: LedTargetColor::Palette { index: 3 },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::Stopped { color_index } => Self {
                mode: LedAnimationMode::Static,
                primary: LedTargetColor::Palette { index: color_index },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::Playing { color_index } => Self {
                mode: LedAnimationMode::DualColorBreath,
                primary: LedTargetColor::Palette { index: 21 },
                secondary: LedTargetColor::Palette { index: color_index },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::QueuedLaunch { color_index } => Self {
                mode: LedAnimationMode::Flash,
                primary: LedTargetColor::Palette { index: 21 },
                secondary: LedTargetColor::Palette { index: color_index },
                subdivision: BeatSubdivision::Eighth,
            },
            ClipCellState::QueuedStop { color_index } => Self {
                mode: LedAnimationMode::Flash,
                primary: LedTargetColor::Palette { index: color_index },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Eighth,
            },
            ClipCellState::Recording { color_index } => Self {
                mode: LedAnimationMode::DualColorBreath,
                primary: LedTargetColor::Palette { index: 5 },
                secondary: LedTargetColor::Palette { index: color_index },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::QueuedRecord { color_index } => Self {
                mode: LedAnimationMode::Flash,
                primary: LedTargetColor::Palette { index: 5 },
                secondary: LedTargetColor::Palette { index: color_index },
                subdivision: BeatSubdivision::Eighth,
            },
            ClipCellState::TrackMuted => Self {
                mode: LedAnimationMode::Static,
                primary: LedTargetColor::Palette { index: 9 },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Quarter,
            },
            ClipCellState::TrackArmed => Self {
                mode: LedAnimationMode::Pulse,
                primary: LedTargetColor::Palette { index: 5 },
                secondary: LedTargetColor::Palette { index: 0 },
                subdivision: BeatSubdivision::Half,
            },
        };
        spec.primary.validate()?;
        spec.secondary.validate()?;
        Ok(spec)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteEntry {
    pub index: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl PaletteEntry {
    pub fn new(index: u8, r: u8, g: u8, b: u8) -> Result<Self, LedSpecError> {
        if index > MAX_PALETTE_INDEX {
            return Err(LedSpecError::InvalidPaletteIndex { index });
        }
        if r > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidRgbComponent {
                channel_name: "R",
                value: r,
            });
        }
        if g > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidRgbComponent {
                channel_name: "G",
                value: g,
            });
        }
        if b > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidRgbComponent {
                channel_name: "B",
                value: b,
            });
        }
        Ok(Self { index, r, g, b })
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        (self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone)]
pub struct LedPalette {
    entries: BTreeMap<u8, PaletteEntry>,
}

impl Default for LedPalette {
    fn default() -> Self {
        Self::launchpad_standard()
    }
}

impl LedPalette {
    pub fn launchpad_standard() -> Self {
        let mut entries = BTreeMap::new();
        for index in 0..=MAX_PALETTE_INDEX {
            let (r, g, b) = default_palette_rgb(index);
            entries.insert(index, PaletteEntry { index, r, g, b });
        }
        Self { entries }
    }

    pub fn override_entry(&mut self, entry: PaletteEntry) -> Result<(), LedSpecError> {
        let valid = PaletteEntry::new(entry.index, entry.r, entry.g, entry.b)?;
        self.entries.insert(valid.index, valid);
        Ok(())
    }

    pub fn resolve_rgb(&self, color: LedTargetColor) -> Result<(u8, u8, u8), LedSpecError> {
        color.validate()?;
        match color {
            LedTargetColor::Palette { index } => Ok(self
                .entries
                .get(&index)
                .map_or((0, 0, 0), |entry| entry.rgb())),
            LedTargetColor::Rgb7Bit { r, g, b } => Ok((r, g, b)),
        }
    }

    pub fn nearest_index(&self, rgb: (u8, u8, u8)) -> u8 {
        let mut best_index = 0u8;
        let mut best_dist = u32::MAX;
        for (idx, entry) in &self.entries {
            let dr = entry.r as i32 - rgb.0 as i32;
            let dg = entry.g as i32 - rgb.1 as i32;
            let db = entry.b as i32 - rgb.2 as i32;
            let dist = (dr * dr + dg * dg + db * db) as u32;
            if dist < best_dist {
                best_dist = dist;
                best_index = *idx;
            }
        }
        best_index
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn default_palette_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0 => (0, 0, 0),
        1 => (28, 28, 28),
        2 => (62, 62, 62),
        3 => (127, 127, 127),
        5 => (127, 0, 0),
        6 => (64, 0, 0),
        9 => (127, 60, 0),
        13 => (127, 127, 0),
        17 => (64, 127, 0),
        21 => (0, 127, 0),
        22 => (0, 64, 0),
        29 => (0, 127, 64),
        33 => (0, 127, 127),
        37 => (0, 80, 127),
        41 => (0, 40, 127),
        45 => (0, 0, 127),
        49 => (64, 0, 127),
        53 => (127, 0, 127),
        57 => (127, 0, 64),
        _ => {
            let group = index % 6;
            let level = ((index / 6).min(15) * 8).min(MAX_MIDI_DATA_BYTE);
            let boost = level.max(16).min(MAX_MIDI_DATA_BYTE);
            match group {
                0 => (level, level, level),
                1 => (boost, level / 3, level / 3),
                2 => (boost, (boost / 2).min(MAX_MIDI_DATA_BYTE), level / 4),
                3 => (level / 3, boost, level / 3),
                4 => (level / 3, level / 2, boost),
                _ => (boost, level / 4, boost),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportPhase {
    pub beat_position: f64,
    pub bpm: f64,
    pub is_playing: bool,
    pub frame_timestamp_ms: u64,
}

impl TransportPhase {
    pub fn new(
        beat_position: f64,
        bpm: f64,
        is_playing: bool,
        frame_timestamp_ms: u64,
    ) -> Result<Self, LedSpecError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            let bpm_millis = if bpm.is_finite() {
                (bpm * 1000.0).round() as i64
            } else {
                -1
            };
            return Err(LedSpecError::InvalidBpm { bpm_millis });
        }
        let sanitized_beat = if beat_position.is_finite() && beat_position >= 0.0 {
            beat_position
        } else {
            0.0
        };
        Ok(Self {
            beat_position: sanitized_beat,
            bpm,
            is_playing,
            frame_timestamp_ms,
        })
    }

    pub fn normalized_phase(self, subdivision: BeatSubdivision) -> f64 {
        let base_beats = if self.is_playing {
            self.beat_position
        } else {
            let secs = (self.frame_timestamp_ms as f64) / 1000.0;
            secs * (self.bpm / 60.0)
        };
        let cycles = base_beats * subdivision.cycles_per_beat();
        cycles - cycles.floor()
    }
}

pub fn evaluate_wave_milli(mode: LedAnimationMode, phase: f64) -> u16 {
    let clamped = phase.clamp(0.0, 1.0);
    let value = match mode {
        LedAnimationMode::Static => 1.0,
        LedAnimationMode::Flash => {
            if clamped < 0.5 {
                1.0
            } else {
                0.0
            }
        }
        LedAnimationMode::Pulse | LedAnimationMode::DualColorBreath => {
            0.5 - 0.5 * (clamped * PI_TWO).cos()
        }
    };
    (value.clamp(0.0, 1.0) * (MILLI_SCALE as f64)).round() as u16
}

fn lerp_u8(a: u8, b: u8, t_milli: u16) -> u8 {
    let inv = MILLI_SCALE.saturating_sub(t_milli) as u32;
    let t = t_milli.min(MILLI_SCALE) as u32;
    let blended = (a as u32 * inv + b as u32 * t + 500) / (MILLI_SCALE as u32);
    blended.min(MAX_MIDI_DATA_BYTE as u32) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedCellFrame {
    pub coord: GridCoord,
    pub mode: LedAnimationMode,
    pub output_mode: LedOutputMode,
    pub primary_rgb: (u8, u8, u8),
    pub secondary_rgb: (u8, u8, u8),
    pub rendered_rgb: (u8, u8, u8),
    pub rendered_index: u8,
    pub brightness_7bit: u8,
    pub phase_milli: u16,
    pub priority: CellPriority,
}

impl ResolvedCellFrame {
    pub fn evaluate(
        coord: GridCoord,
        state: ClipCellState,
        palette: &LedPalette,
        transport: TransportPhase,
        output_mode: LedOutputMode,
    ) -> Result<Self, LedSpecError> {
        let valid_coord = GridCoord::new(coord.row, coord.col)?;
        let behavior = LedBehaviorSpec::from_cell_state(state)?;
        let primary_rgb = palette.resolve_rgb(behavior.primary)?;
        let secondary_rgb = palette.resolve_rgb(behavior.secondary)?;
        let phase = transport.normalized_phase(behavior.subdivision);
        let phase_milli = (phase.clamp(0.0, 1.0) * (MILLI_SCALE as f64)).round() as u16;
        let wave_milli = evaluate_wave_milli(behavior.mode, phase);

        let rendered_rgb = match behavior.mode {
            LedAnimationMode::Static => primary_rgb,
            LedAnimationMode::Pulse => (
                lerp_u8(0, primary_rgb.0, wave_milli),
                lerp_u8(0, primary_rgb.1, wave_milli),
                lerp_u8(0, primary_rgb.2, wave_milli),
            ),
            LedAnimationMode::Flash | LedAnimationMode::DualColorBreath => (
                lerp_u8(secondary_rgb.0, primary_rgb.0, wave_milli),
                lerp_u8(secondary_rgb.1, primary_rgb.1, wave_milli),
                lerp_u8(secondary_rgb.2, primary_rgb.2, wave_milli),
            ),
        };

        let rendered_index = match (behavior.mode, output_mode) {
            (LedAnimationMode::Static, _) => match behavior.primary {
                LedTargetColor::Palette { index } => index,
                LedTargetColor::Rgb7Bit { .. } => palette.nearest_index(rendered_rgb),
            },
            (LedAnimationMode::Flash, LedOutputMode::PaletteIndex) => {
                if wave_milli >= MILLI_SCALE / 2 {
                    match behavior.primary {
                        LedTargetColor::Palette { index } => index,
                        LedTargetColor::Rgb7Bit { .. } => palette.nearest_index(primary_rgb),
                    }
                } else {
                    match behavior.secondary {
                        LedTargetColor::Palette { index } => index,
                        LedTargetColor::Rgb7Bit { .. } => palette.nearest_index(secondary_rgb),
                    }
                }
            }
            _ => palette.nearest_index(rendered_rgb),
        };

        let brightness_7bit = rendered_rgb.0.max(rendered_rgb.1).max(rendered_rgb.2);

        Ok(Self {
            coord: valid_coord,
            mode: behavior.mode,
            output_mode,
            primary_rgb,
            secondary_rgb,
            rendered_rgb,
            rendered_index,
            brightness_7bit,
            phase_milli,
            priority: state.priority(),
        })
    }

    pub fn hardware_equivalent(&self, other: &Self) -> bool {
        if self.output_mode != other.output_mode {
            return false;
        }
        match self.output_mode {
            LedOutputMode::PaletteIndex => self.rendered_index == other.rendered_index,
            LedOutputMode::RgbSysEx => self.rendered_rgb == other.rendered_rgb,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRateLimiter {
    target_fps: u8,
    min_interval_ms: u64,
    last_emit_ms: Option<u64>,
    throttled_frames: u64,
}

impl FrameRateLimiter {
    pub fn new(target_fps: u8) -> Result<Self, LedSpecError> {
        if !(MIN_TARGET_FPS..=MAX_TARGET_FPS).contains(&target_fps) {
            return Err(LedSpecError::InvalidTargetFps { fps: target_fps });
        }
        let min_interval_ms = (1000u64 + (target_fps as u64) - 1) / (target_fps as u64);
        Ok(Self {
            target_fps,
            min_interval_ms: min_interval_ms.max(1),
            last_emit_ms: None,
            throttled_frames: 0,
        })
    }

    pub fn target_fps(&self) -> u8 {
        self.target_fps
    }

    pub fn min_interval_ms(&self) -> u64 {
        self.min_interval_ms
    }

    pub fn throttled_frames(&self) -> u64 {
        self.throttled_frames
    }

    pub fn allow_emit(&mut self, now_ms: u64, force: bool) -> Result<bool, LedSpecError> {
        if let Some(prev) = self.last_emit_ms {
            if now_ms < prev {
                return Err(LedSpecError::TimestampRegression {
                    previous_ms: prev,
                    current_ms: now_ms,
                });
            }
            if !force && now_ms.saturating_sub(prev) < self.min_interval_ms {
                self.throttled_frames = self.throttled_frames.saturating_add(1);
                return Ok(false);
            }
        }
        self.last_emit_ms = Some(now_ms);
        Ok(true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiSysexHeader {
    pub manufacturer: [u8; 3],
    pub model_id: u8,
    pub device_id: u8,
}

impl Default for MidiSysexHeader {
    fn default() -> Self {
        Self {
            manufacturer: SYSEX_DEFAULT_MANUFACTURER,
            model_id: SYSEX_DEFAULT_MODEL_ID,
            device_id: SYSEX_DEFAULT_DEVICE_ID,
        }
    }
}

impl MidiSysexHeader {
    pub fn validate(self) -> Result<(), LedSpecError> {
        for byte in self.manufacturer {
            if byte > MAX_MIDI_DATA_BYTE {
                return Err(LedSpecError::InvalidSysexHeader {
                    reason: "制造商标识字节超过 7 位上限",
                });
            }
        }
        if self.model_id > MAX_MIDI_DATA_BYTE || self.device_id > MAX_MIDI_DATA_BYTE {
            return Err(LedSpecError::InvalidSysexHeader {
                reason: "型号或设备标识字节超过 7 位上限",
            });
        }
        Ok(())
    }

    pub fn byte_len(self) -> usize {
        6
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbSysExEntry {
    pub note: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteSysExEntry {
    pub note: u8,
    pub index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiMessagePacket {
    NoteLed {
        channel: u8,
        note: u8,
        palette_index: u8,
    },
    RgbSysExChunk {
        header: MidiSysexHeader,
        entries: Vec<RgbSysExEntry>,
    },
    PaletteSysExChunk {
        header: MidiSysexHeader,
        entries: Vec<PaletteSysExEntry>,
    },
}

impl MidiMessagePacket {
    pub fn wire_byte_len(&self) -> usize {
        match self {
            Self::NoteLed { .. } => 3,
            Self::RgbSysExChunk { header, entries } => {
                header.byte_len() + 1 + entries.len() * 5 + 1
            }
            Self::PaletteSysExChunk { header, entries } => {
                header.byte_len() + 1 + entries.len() * 3 + 1
            }
        }
    }

    pub fn to_wire_bytes(&self) -> Result<Vec<u8>, LedSpecError> {
        match self {
            Self::NoteLed {
                channel,
                note,
                palette_index,
            } => {
                if *channel > MAX_MIDI_CHANNEL {
                    return Err(LedSpecError::InvalidMidiChannel { channel: *channel });
                }
                if *note > MAX_MIDI_DATA_BYTE {
                    return Err(LedSpecError::InvalidMidiNote { note: *note });
                }
                if *palette_index > MAX_PALETTE_INDEX {
                    return Err(LedSpecError::InvalidPaletteIndex {
                        index: *palette_index,
                    });
                }
                Ok(vec![
                    MIDI_STATUS_NOTE_ON_BASE | *channel,
                    *note,
                    *palette_index,
                ])
            }
            Self::RgbSysExChunk { header, entries } => {
                header.validate()?;
                if entries.is_empty() {
                    return Err(LedSpecError::EmptySysexChunk);
                }
                let mut bytes = Vec::with_capacity(self.wire_byte_len());
                bytes.push(MIDI_SYSEX_START);
                bytes.extend_from_slice(&header.manufacturer);
                bytes.push(header.model_id);
                bytes.push(header.device_id);
                bytes.push(SYSEX_CMD_LED_LIGHTING);
                for entry in entries {
                    validate_7bit(entry.note)?;
                    validate_7bit(entry.r)?;
                    validate_7bit(entry.g)?;
                    validate_7bit(entry.b)?;
                    bytes.push(SYSEX_ENTRY_KIND_RGB);
                    bytes.push(entry.note);
                    bytes.push(entry.r);
                    bytes.push(entry.g);
                    bytes.push(entry.b);
                }
                bytes.push(MIDI_SYSEX_END);
                Ok(bytes)
            }
            Self::PaletteSysExChunk { header, entries } => {
                header.validate()?;
                if entries.is_empty() {
                    return Err(LedSpecError::EmptySysexChunk);
                }
                let mut bytes = Vec::with_capacity(self.wire_byte_len());
                bytes.push(MIDI_SYSEX_START);
                bytes.extend_from_slice(&header.manufacturer);
                bytes.push(header.model_id);
                bytes.push(header.device_id);
                bytes.push(SYSEX_CMD_LED_LIGHTING);
                for entry in entries {
                    validate_7bit(entry.note)?;
                    validate_7bit(entry.index)?;
                    bytes.push(SYSEX_ENTRY_KIND_PALETTE);
                    bytes.push(entry.note);
                    bytes.push(entry.index);
                }
                bytes.push(MIDI_SYSEX_END);
                Ok(bytes)
            }
        }
    }

    pub fn from_wire_bytes(bytes: &[u8]) -> Result<Self, LedSpecError> {
        if bytes.is_empty() {
            return Err(LedSpecError::InvalidSysexFraming {
                reason: "消息字节为空",
            });
        }
        if bytes[0] & 0xF0 == MIDI_STATUS_NOTE_ON_BASE {
            if bytes.len() != 3 {
                return Err(LedSpecError::InvalidSysexFraming {
                    reason: "Note LED 消息长度必须为 3 字节",
                });
            }
            let channel = bytes[0] & 0x0F;
            validate_7bit(bytes[1])?;
            validate_7bit(bytes[2])?;
            return Ok(Self::NoteLed {
                channel,
                note: bytes[1],
                palette_index: bytes[2],
            });
        }
        if bytes[0] != MIDI_SYSEX_START || *bytes.last().unwrap_or(&0) != MIDI_SYSEX_END {
            return Err(LedSpecError::InvalidSysexFraming {
                reason: "SysEx 消息必须以 0xF0 开始并以 0xF7 结束",
            });
        }
        if bytes.len() < 8 {
            return Err(LedSpecError::InvalidSysexFraming {
                reason: "SysEx 消息长度不足包头最小要求",
            });
        }
        let header = MidiSysexHeader {
            manufacturer: [bytes[1], bytes[2], bytes[3]],
            model_id: bytes[4],
            device_id: bytes[5],
        };
        header.validate()?;
        if bytes[6] != SYSEX_CMD_LED_LIGHTING {
            return Err(LedSpecError::InvalidSysexFraming {
                reason: "未知的 LED 灯光 SysEx 命令字",
            });
        }
        let payload = &bytes[7..bytes.len() - 1];
        if payload.is_empty() {
            return Err(LedSpecError::EmptySysexChunk);
        }
        match payload[0] {
            SYSEX_ENTRY_KIND_RGB => {
                if payload.len() % 5 != 0 {
                    return Err(LedSpecError::InvalidSysexFraming {
                        reason: "RGB SysEx 条目字节长度未对齐 5 字节",
                    });
                }
                let mut entries = Vec::with_capacity(payload.len() / 5);
                for chunk in payload.chunks_exact(5) {
                    if chunk[0] != SYSEX_ENTRY_KIND_RGB {
                        return Err(LedSpecError::InvalidSysexFraming {
                            reason: "RGB SysEx 分片内混入非 RGB 条目",
                        });
                    }
                    validate_7bit(chunk[1])?;
                    validate_7bit(chunk[2])?;
                    validate_7bit(chunk[3])?;
                    validate_7bit(chunk[4])?;
                    entries.push(RgbSysExEntry {
                        note: chunk[1],
                        r: chunk[2],
                        g: chunk[3],
                        b: chunk[4],
                    });
                }
                Ok(Self::RgbSysExChunk { header, entries })
            }
            SYSEX_ENTRY_KIND_PALETTE => {
                if payload.len() % 3 != 0 {
                    return Err(LedSpecError::InvalidSysexFraming {
                        reason: "调色板 SysEx 条目字节长度未对齐 3 字节",
                    });
                }
                let mut entries = Vec::with_capacity(payload.len() / 3);
                for chunk in payload.chunks_exact(3) {
                    if chunk[0] != SYSEX_ENTRY_KIND_PALETTE {
                        return Err(LedSpecError::InvalidSysexFraming {
                            reason: "调色板 SysEx 分片内混入非调色板条目",
                        });
                    }
                    validate_7bit(chunk[1])?;
                    validate_7bit(chunk[2])?;
                    entries.push(PaletteSysExEntry {
                        note: chunk[1],
                        index: chunk[2],
                    });
                }
                Ok(Self::PaletteSysExChunk { header, entries })
            }
            _ => Err(LedSpecError::InvalidSysexFraming {
                reason: "未知的 SysEx 色彩条目类型",
            }),
        }
    }
}

fn validate_7bit(byte: u8) -> Result<(), LedSpecError> {
    if byte > MAX_MIDI_DATA_BYTE {
        return Err(LedSpecError::MidiPacketDataOverflow { byte });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandwidthBudgetConfig {
    pub max_bytes_per_frame: usize,
    pub max_bytes_per_second: usize,
    pub burst_capacity_bytes: usize,
    pub reserve_control_bytes: usize,
    pub prefer_bulk_sysex: bool,
    pub max_sysex_entries_per_packet: usize,
}

impl Default for BandwidthBudgetConfig {
    fn default() -> Self {
        Self {
            max_bytes_per_frame: DEFAULT_MAX_BYTES_PER_FRAME,
            max_bytes_per_second: DEFAULT_MAX_BYTES_PER_SECOND,
            burst_capacity_bytes: DEFAULT_BURST_CAPACITY_BYTES,
            reserve_control_bytes: DEFAULT_RESERVE_CONTROL_BYTES,
            prefer_bulk_sysex: true,
            max_sysex_entries_per_packet: DEFAULT_MAX_SYSEX_ENTRIES,
        }
    }
}

impl BandwidthBudgetConfig {
    pub fn conservative_usb1() -> Self {
        Self {
            max_bytes_per_frame: 64,
            max_bytes_per_second: 1024,
            burst_capacity_bytes: 192,
            reserve_control_bytes: 24,
            prefer_bulk_sysex: true,
            max_sysex_entries_per_packet: 8,
        }
    }

    pub fn high_throughput_rgb() -> Self {
        Self {
            max_bytes_per_frame: 360,
            max_bytes_per_second: 4096,
            burst_capacity_bytes: 1024,
            reserve_control_bytes: 48,
            prefer_bulk_sysex: true,
            max_sysex_entries_per_packet: 24,
        }
    }

    pub fn validate(self) -> Result<(), LedSpecError> {
        if self.max_bytes_per_frame < 8 {
            return Err(LedSpecError::InvalidBandwidthConfig {
                reason: "单帧最大字节预算不能小于 8 字节",
            });
        }
        if self.max_bytes_per_second < self.max_bytes_per_frame {
            return Err(LedSpecError::InvalidBandwidthConfig {
                reason: "每秒最大字节预算不能小于单帧预算",
            });
        }
        if self.burst_capacity_bytes < self.max_bytes_per_frame {
            return Err(LedSpecError::InvalidBandwidthConfig {
                reason: "突发容量不能小于单帧最大字节预算",
            });
        }
        if self.reserve_control_bytes >= self.max_bytes_per_frame {
            return Err(LedSpecError::InvalidBandwidthConfig {
                reason: "控制信令预留字节必须小于单帧最大字节预算",
            });
        }
        if self.max_sysex_entries_per_packet == 0 {
            return Err(LedSpecError::InvalidBandwidthConfig {
                reason: "单个 SysEx 分片最大条目数至少为 1",
            });
        }
        Ok(())
    }

    pub fn effective_frame_limit(self) -> usize {
        self.max_bytes_per_frame
            .saturating_sub(self.reserve_control_bytes)
    }
}

#[derive(Debug, Clone)]
pub struct TokenBucketBudget {
    config: BandwidthBudgetConfig,
    available_bytes: usize,
    last_refill_ms: Option<u64>,
    total_sent_bytes: u64,
    total_deferred_cells: u64,
    total_frames_emitted: u64,
}

impl TokenBucketBudget {
    pub fn new(config: BandwidthBudgetConfig) -> Result<Self, LedSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            available_bytes: config.burst_capacity_bytes,
            last_refill_ms: None,
            total_sent_bytes: 0,
            total_deferred_cells: 0,
            total_frames_emitted: 0,
        })
    }

    pub fn config(&self) -> BandwidthBudgetConfig {
        self.config
    }

    pub fn available_bytes(&self) -> usize {
        self.available_bytes
    }

    pub fn total_sent_bytes(&self) -> u64 {
        self.total_sent_bytes
    }

    pub fn total_deferred_cells(&self) -> u64 {
        self.total_deferred_cells
    }

    pub fn total_frames_emitted(&self) -> u64 {
        self.total_frames_emitted
    }

    pub fn refill(&mut self, now_ms: u64) -> Result<(), LedSpecError> {
        if let Some(prev) = self.last_refill_ms {
            if now_ms < prev {
                return Err(LedSpecError::TimestampRegression {
                    previous_ms: prev,
                    current_ms: now_ms,
                });
            }
            let elapsed_ms = now_ms - prev;
            let added =
                ((elapsed_ms as u128) * (self.config.max_bytes_per_second as u128) / 1000) as usize;
            self.available_bytes = self
                .available_bytes
                .saturating_add(added)
                .min(self.config.burst_capacity_bytes);
        }
        self.last_refill_ms = Some(now_ms);
        Ok(())
    }

    pub fn frame_allowance(&self) -> usize {
        self.available_bytes
            .min(self.config.effective_frame_limit())
    }

    pub fn record_emission(&mut self, bytes_sent: usize, deferred_cells: usize) {
        self.available_bytes = self.available_bytes.saturating_sub(bytes_sent);
        self.total_sent_bytes = self.total_sent_bytes.saturating_add(bytes_sent as u64);
        self.total_deferred_cells = self
            .total_deferred_cells
            .saturating_add(deferred_cells as u64);
        if bytes_sent > 0 {
            self.total_frames_emitted = self.total_frames_emitted.saturating_add(1);
        }
    }

    pub fn utilization_bps(&self, window_bytes: usize) -> u32 {
        let cap = self.config.effective_frame_limit();
        if cap == 0 {
            return 0;
        }
        let ratio = ((window_bytes as u64) * (BPS_SCALE as u64)) / (cap as u64);
        ratio.min(BPS_SCALE as u64) as u32
    }
}

#[derive(Debug, Clone)]
pub struct GridDiffEngine {
    last_sent: BTreeMap<GridCoord, ResolvedCellFrame>,
    stale_age: BTreeMap<GridCoord, u32>,
    force_full_sync: bool,
    full_sync_count: u64,
}

impl Default for GridDiffEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GridDiffEngine {
    pub fn new() -> Self {
        Self {
            last_sent: BTreeMap::new(),
            stale_age: BTreeMap::new(),
            force_full_sync: true,
            full_sync_count: 0,
        }
    }

    pub fn request_full_sync(&mut self) {
        self.force_full_sync = true;
    }

    pub fn full_sync_count(&self) -> u64 {
        self.full_sync_count
    }

    pub fn compute_dirty_mask(
        &self,
        next_frames: &BTreeMap<GridCoord, ResolvedCellFrame>,
    ) -> DirtyMask {
        if self.force_full_sync {
            let mut mask = DirtyMask::empty();
            for coord in next_frames.keys() {
                mask.set(*coord);
            }
            return mask;
        }
        let mut mask = DirtyMask::empty();
        for (coord, next_frame) in next_frames {
            match self.last_sent.get(coord) {
                Some(prev_frame) if prev_frame.hardware_equivalent(next_frame) => {}
                _ => mask.set(*coord),
            }
        }
        mask
    }

    pub fn commit_updates(
        &mut self,
        next_frames: &BTreeMap<GridCoord, ResolvedCellFrame>,
        updated_mask: DirtyMask,
        deferred_mask: DirtyMask,
    ) {
        if self.force_full_sync && deferred_mask.is_empty() {
            self.force_full_sync = false;
            self.full_sync_count = self.full_sync_count.saturating_add(1);
        }
        for coord in updated_mask.coords() {
            if let Some(frame) = next_frames.get(&coord) {
                self.last_sent.insert(coord, *frame);
                self.stale_age.remove(&coord);
            }
        }
        for coord in deferred_mask.coords() {
            let age = self.stale_age.entry(coord).or_insert(0);
            *age = age.saturating_add(1);
        }
    }

    pub fn cell_age(&self, coord: GridCoord) -> u32 {
        self.stale_age.get(&coord).copied().unwrap_or(0)
    }

    pub fn tracked_cells(&self) -> usize {
        self.last_sent.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBatchPlan {
    pub packets: Vec<MidiMessagePacket>,
    pub total_bytes: usize,
    pub dirty_mask: DirtyMask,
    pub updated_mask: DirtyMask,
    pub deferred_mask: DirtyMask,
    pub dropped_for_throttle: bool,
    pub utilization_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryReport {
    pub viewport: ViewportBox,
    pub tracked_cells: usize,
    pub total_sent_bytes: u64,
    pub total_deferred_cells: u64,
    pub total_frames_emitted: u64,
    pub throttled_frames: u64,
    pub full_sync_count: u64,
    pub available_tokens: usize,
}

pub struct FeedbackScheduler {
    viewport: ViewportBox,
    matrix_dims: MatrixDimensions,
    palette: LedPalette,
    layout_mode: MidiLayoutMode,
    output_mode: LedOutputMode,
    midi_channel: u8,
    sysex_header: MidiSysexHeader,
    limiter: FrameRateLimiter,
    budget: TokenBucketBudget,
    diff_engine: GridDiffEngine,
}

impl FeedbackScheduler {
    pub fn new(
        matrix_dims: MatrixDimensions,
        layout_mode: MidiLayoutMode,
        output_mode: LedOutputMode,
        target_fps: u8,
        budget_config: BandwidthBudgetConfig,
    ) -> Result<Self, LedSpecError> {
        let mut viewport = ViewportBox::default();
        viewport.clamp_to_matrix(matrix_dims);
        let limiter = FrameRateLimiter::new(target_fps)?;
        let budget = TokenBucketBudget::new(budget_config)?;
        let sysex_header = MidiSysexHeader::default();
        sysex_header.validate()?;
        Ok(Self {
            viewport,
            matrix_dims,
            palette: LedPalette::launchpad_standard(),
            layout_mode,
            output_mode,
            midi_channel: 0,
            sysex_header,
            limiter,
            budget,
            diff_engine: GridDiffEngine::new(),
        })
    }

    pub fn with_defaults(matrix_dims: MatrixDimensions) -> Result<Self, LedSpecError> {
        Self::new(
            matrix_dims,
            MidiLayoutMode::Programmer,
            LedOutputMode::RgbSysEx,
            DEFAULT_TARGET_FPS,
            BandwidthBudgetConfig::default(),
        )
    }

    pub fn set_midi_channel(&mut self, channel: u8) -> Result<(), LedSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(LedSpecError::InvalidMidiChannel { channel });
        }
        self.midi_channel = channel;
        Ok(())
    }

    pub fn set_output_mode(&mut self, mode: LedOutputMode) {
        if self.output_mode != mode {
            self.output_mode = mode;
            self.diff_engine.request_full_sync();
        }
    }

    pub fn palette_mut(&mut self) -> &mut LedPalette {
        &mut self.palette
    }

    pub fn viewport(&self) -> ViewportBox {
        self.viewport
    }

    pub fn scroll(&mut self, request: ScrollRequest) -> ScrollResult {
        let res = self.viewport.scroll(request, self.matrix_dims);
        if !res.dirty_mask.is_empty() {
            self.diff_engine.request_full_sync();
        }
        res
    }

    pub fn request_full_sync(&mut self) {
        self.diff_engine.request_full_sync();
    }

    pub fn telemetry(&self) -> TelemetryReport {
        TelemetryReport {
            viewport: self.viewport,
            tracked_cells: self.diff_engine.tracked_cells(),
            total_sent_bytes: self.budget.total_sent_bytes(),
            total_deferred_cells: self.budget.total_deferred_cells(),
            total_frames_emitted: self.budget.total_frames_emitted(),
            throttled_frames: self.limiter.throttled_frames(),
            full_sync_count: self.diff_engine.full_sync_count(),
            available_tokens: self.budget.available_bytes(),
        }
    }

    pub fn plan_frame(
        &mut self,
        matrix_states: &BTreeMap<MatrixCoord, ClipCellState>,
        transport: TransportPhase,
        force_emit: bool,
    ) -> Result<FrameBatchPlan, LedSpecError> {
        if !self
            .limiter
            .allow_emit(transport.frame_timestamp_ms, force_emit)?
        {
            return Ok(FrameBatchPlan {
                packets: Vec::new(),
                total_bytes: 0,
                dirty_mask: DirtyMask::empty(),
                updated_mask: DirtyMask::empty(),
                deferred_mask: DirtyMask::empty(),
                dropped_for_throttle: true,
                utilization_bps: 0,
            });
        }

        self.budget.refill(transport.frame_timestamp_ms)?;

        let mut next_frames = BTreeMap::new();
        for row in 0..PHYSICAL_GRID_ROWS {
            for col in 0..PHYSICAL_GRID_COLS {
                let coord = GridCoord::new(row, col)?;
                let cell_state = if col < self.viewport.width && row < self.viewport.height {
                    let mcoord = self.viewport.physical_to_matrix(coord)?;
                    if self.matrix_dims.contains(mcoord) {
                        matrix_states
                            .get(&mcoord)
                            .copied()
                            .unwrap_or(ClipCellState::Empty)
                    } else {
                        ClipCellState::Empty
                    }
                } else {
                    ClipCellState::Empty
                };
                let frame = ResolvedCellFrame::evaluate(
                    coord,
                    cell_state,
                    &self.palette,
                    transport,
                    self.output_mode,
                )?;
                next_frames.insert(coord, frame);
            }
        }

        let dirty_mask = self.diff_engine.compute_dirty_mask(&next_frames);
        if dirty_mask.is_empty() {
            return Ok(FrameBatchPlan {
                packets: Vec::new(),
                total_bytes: 0,
                dirty_mask,
                updated_mask: DirtyMask::empty(),
                deferred_mask: DirtyMask::empty(),
                dropped_for_throttle: false,
                utilization_bps: 0,
            });
        }

        let mut candidates = Vec::new();
        for coord in dirty_mask.coords() {
            if let Some(frame) = next_frames.get(&coord) {
                let age = self.diff_engine.cell_age(coord);
                let promoted = age >= STARVATION_PROMOTION_FRAMES;
                candidates.push((promoted, frame.priority, age, coord, *frame));
            }
        }
        candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.3.cmp(&b.3))
        });

        let allowance = self.budget.frame_allowance();
        let config = self.budget.config();
        let mut packets = Vec::new();
        let mut updated_mask = DirtyMask::empty();
        let mut deferred_mask = DirtyMask::empty();
        let mut total_bytes = 0usize;

        if config.prefer_bulk_sysex {
            let mut rgb_batch = Vec::new();
            let mut pal_batch = Vec::new();
            let mut batch_coords = Vec::new();
            let sysex_overhead = self.sysex_header.byte_len() + 2;
            let entry_cost = match self.output_mode {
                LedOutputMode::RgbSysEx => 5usize,
                LedOutputMode::PaletteIndex => 3usize,
            };

            for (_, _, _, coord, frame) in candidates {
                let note = self.layout_mode.coord_to_note(coord)?;
                let current_len = batch_coords.len();
                let will_start_new_chunk =
                    current_len == 0 || current_len >= config.max_sysex_entries_per_packet;
                let incremental_cost = if will_start_new_chunk {
                    sysex_overhead + entry_cost
                } else {
                    entry_cost
                };

                if total_bytes.saturating_add(incremental_cost) > allowance {
                    deferred_mask.set(coord);
                    continue;
                }

                if current_len >= config.max_sysex_entries_per_packet {
                    flush_sysex_batch(
                        self.sysex_header,
                        &mut rgb_batch,
                        &mut pal_batch,
                        &mut batch_coords,
                        &mut packets,
                    );
                }

                match self.output_mode {
                    LedOutputMode::RgbSysEx => rgb_batch.push(RgbSysExEntry {
                        note,
                        r: frame.rendered_rgb.0,
                        g: frame.rendered_rgb.1,
                        b: frame.rendered_rgb.2,
                    }),
                    LedOutputMode::PaletteIndex => pal_batch.push(PaletteSysExEntry {
                        note,
                        index: frame.rendered_index,
                    }),
                }
                batch_coords.push(coord);
                updated_mask.set(coord);
                total_bytes = total_bytes.saturating_add(incremental_cost);
            }

            flush_sysex_batch(
                self.sysex_header,
                &mut rgb_batch,
                &mut pal_batch,
                &mut batch_coords,
                &mut packets,
            );
        } else {
            for (_, _, _, coord, frame) in candidates {
                let note = self.layout_mode.coord_to_note(coord)?;
                let cost = 3usize;
                if total_bytes.saturating_add(cost) > allowance {
                    deferred_mask.set(coord);
                    continue;
                }
                packets.push(MidiMessagePacket::NoteLed {
                    channel: self.midi_channel,
                    note,
                    palette_index: frame.rendered_index,
                });
                updated_mask.set(coord);
                total_bytes = total_bytes.saturating_add(cost);
            }
        }

        self.diff_engine
            .commit_updates(&next_frames, updated_mask, deferred_mask);
        self.budget
            .record_emission(total_bytes, deferred_mask.count());
        let utilization_bps = self.budget.utilization_bps(total_bytes);

        Ok(FrameBatchPlan {
            packets,
            total_bytes,
            dirty_mask,
            updated_mask,
            deferred_mask,
            dropped_for_throttle: false,
            utilization_bps,
        })
    }

    pub fn collect_active_notes(&self, mask: DirtyMask) -> Result<BTreeSet<u8>, LedSpecError> {
        let mut notes = BTreeSet::new();
        for coord in mask.coords() {
            notes.insert(self.layout_mode.coord_to_note(coord)?);
        }
        Ok(notes)
    }
}

fn flush_sysex_batch(
    header: MidiSysexHeader,
    rgb_batch: &mut Vec<RgbSysExEntry>,
    pal_batch: &mut Vec<PaletteSysExEntry>,
    batch_coords: &mut Vec<GridCoord>,
    packets: &mut Vec<MidiMessagePacket>,
) {
    if !rgb_batch.is_empty() {
        packets.push(MidiMessagePacket::RgbSysExChunk {
            header,
            entries: std::mem::take(rgb_batch),
        });
    } else if !pal_batch.is_empty() {
        packets.push(MidiMessagePacket::PaletteSysExChunk {
            header,
            entries: std::mem::take(pal_batch),
        });
    }
    batch_coords.clear();
}

#[cfg(test)]
mod tests;
