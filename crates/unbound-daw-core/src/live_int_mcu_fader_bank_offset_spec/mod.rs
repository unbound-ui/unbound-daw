use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MCU_STRIP_COUNT: usize = 8;
const MCU_PITCH_BEND_MAX: u16 = 0x3FFF;
const MCU_PITCH_BEND_UNITY: u16 = 0x3000;
const MCU_SCRIBBLE_STRIP_WIDTH: usize = 7;
const MCU_SCRIBBLE_VISIBLE_CHARS: usize = 6;
const MCU_SCRIBBLE_COLS: usize = 56;
const MCU_SCRIBBLE_ROW_COUNT: usize = 2;
const MCU_SYSEX_HEADER: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x14, 0x12];
const MCU_SYSEX_END: u8 = 0xF7;
const MCU_FADER_STATUS_BASE: u8 = 0xE0;
const MCU_MASTER_FADER_CHANNEL: u8 = 8;
const MCU_DB_MIN: f64 = -72.0;
const MCU_DB_MAX: f64 = 12.0;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01B3;

#[derive(Debug, Clone, PartialEq)]
pub enum McuSpecError {
    InvalidStripIndex { index: usize },
    InvalidPitchBendChannel { channel: u8 },
    InvalidPitchBendStatus { status: u8 },
    InvalidPitchBendDataByte { byte_name: &'static str, value: u8 },
    PitchBendOutOfRange { value: u16 },
    NonFiniteDb { value: f64 },
    NonFinitePan { value: f64 },
    PanOutOfRange { value: f64 },
    DuplicateTrackId { track_id: u32 },
    TrackNotFound { track_id: u32 },
    InvalidScribbleRow { row: u8 },
    InvalidScribbleOffset { offset: u8, len: usize },
    InvalidSysexFrame { reason: &'static str },
}

impl fmt::Display for McuSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStripIndex { index } => {
                write!(
                    f,
                    "推子通道索引超出范围：{index}，有效范围为 0..{}",
                    MCU_STRIP_COUNT
                )
            }
            Self::InvalidPitchBendChannel { channel } => {
                write!(
                    f,
                    "MCU PitchBend 通道号无效：{channel}，有效范围为 0..={MCU_MASTER_FADER_CHANNEL}"
                )
            }
            Self::InvalidPitchBendStatus { status } => {
                write!(
                    f,
                    "PitchBend 状态字节无效：0x{status:02X}，预期范围为 0xE0..=0xE8"
                )
            }
            Self::InvalidPitchBendDataByte { byte_name, value } => {
                write!(
                    f,
                    "PitchBend {byte_name} 数据字节无效：0x{value:02X}，最高位必须为 0"
                )
            }
            Self::PitchBendOutOfRange { value } => {
                write!(
                    f,
                    "14 位 PitchBend 数值超出范围：{value}，最大允许值为 {MCU_PITCH_BEND_MAX}"
                )
            }
            Self::NonFiniteDb { value } => {
                write!(f, "增益分贝值不是有限实数：{value}")
            }
            Self::NonFinitePan { value } => {
                write!(f, "声像归一化值不是有限实数：{value}")
            }
            Self::PanOutOfRange { value } => {
                write!(f, "声像归一化值超出范围：{value}，有效范围为 -1.0..=1.0")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号重复：{track_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道编号：{track_id}")
            }
            Self::InvalidScribbleRow { row } => {
                write!(f, "涂鸦条 LCD 行号无效：{row}，仅支持 0 或 1")
            }
            Self::InvalidScribbleOffset { offset, len } => {
                write!(
                    f,
                    "涂鸦条 LCD 列偏移或长度越界：offset={offset}，len={len}，最大列数为 {MCU_SCRIBBLE_COLS}"
                )
            }
            Self::InvalidSysexFrame { reason } => {
                write!(f, "MCU LCD SysEx 帧格式无效：{reason}")
            }
        }
    }
}

impl Error for McuSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuBankMode {
    BankByEight,
    ChannelByOne,
}

#[derive(Debug, Clone, PartialEq)]
pub struct McuTrackChannel {
    pub track_id: u32,
    pub name: String,
    pub gain_db: f64,
    pub pan_normalized: f64,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
}

impl McuTrackChannel {
    pub fn new(
        track_id: u32,
        name: impl Into<String>,
        gain_db: f64,
        pan_normalized: f64,
        muted: bool,
        soloed: bool,
        armed: bool,
    ) -> Result<Self, McuSpecError> {
        if !gain_db.is_finite() {
            return Err(McuSpecError::NonFiniteDb { value: gain_db });
        }
        if !pan_normalized.is_finite() {
            return Err(McuSpecError::NonFinitePan {
                value: pan_normalized,
            });
        }
        if !(-1.0..=1.0).contains(&pan_normalized) {
            return Err(McuSpecError::PanOutOfRange {
                value: pan_normalized,
            });
        }
        Ok(Self {
            track_id,
            name: name.into(),
            gain_db: gain_db.clamp(MCU_DB_MIN, MCU_DB_MAX),
            pan_normalized,
            muted,
            soloed,
            armed,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuBankShiftResult {
    pub previous_offset: usize,
    pub new_offset: usize,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuSysexLcdFrame {
    pub row: u8,
    pub col_offset: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuScribbleStripSnapshot {
    pub row_top: [u8; MCU_SCRIBBLE_COLS],
    pub row_bottom: [u8; MCU_SCRIBBLE_COLS],
}

impl McuScribbleStripSnapshot {
    pub fn blank() -> Self {
        Self {
            row_top: [b' '; MCU_SCRIBBLE_COLS],
            row_bottom: [b' '; MCU_SCRIBBLE_COLS],
        }
    }

    pub fn row(&self, row: u8) -> Result<&[u8; MCU_SCRIBBLE_COLS], McuSpecError> {
        match row {
            0 => Ok(&self.row_top),
            1 => Ok(&self.row_bottom),
            _ => Err(McuSpecError::InvalidScribbleRow { row }),
        }
    }
}

pub fn mcu_strip_count() -> usize {
    MCU_STRIP_COUNT
}

pub fn mcu_pitch_bend_max() -> u16 {
    MCU_PITCH_BEND_MAX
}

pub fn mcu_pitch_bend_unity() -> u16 {
    MCU_PITCH_BEND_UNITY
}

pub fn mcu_scribble_cols() -> usize {
    MCU_SCRIBBLE_COLS
}

pub fn encode_pitch_bend(channel: u8, value: u16) -> Result<[u8; 3], McuSpecError> {
    if channel > MCU_MASTER_FADER_CHANNEL {
        return Err(McuSpecError::InvalidPitchBendChannel { channel });
    }
    if value > MCU_PITCH_BEND_MAX {
        return Err(McuSpecError::PitchBendOutOfRange { value });
    }
    let status = MCU_FADER_STATUS_BASE + channel;
    let lsb = (value & 0x7F) as u8;
    let msb = ((value >> 7) & 0x7F) as u8;
    Ok([status, lsb, msb])
}

pub fn decode_pitch_bend(bytes: [u8; 3]) -> Result<(u8, u16), McuSpecError> {
    let status = bytes[0];
    let lsb = bytes[1];
    let msb = bytes[2];
    if status < MCU_FADER_STATUS_BASE || status > MCU_FADER_STATUS_BASE + MCU_MASTER_FADER_CHANNEL {
        return Err(McuSpecError::InvalidPitchBendStatus { status });
    }
    if lsb & 0x80 != 0 {
        return Err(McuSpecError::InvalidPitchBendDataByte {
            byte_name: "LSB",
            value: lsb,
        });
    }
    if msb & 0x80 != 0 {
        return Err(McuSpecError::InvalidPitchBendDataByte {
            byte_name: "MSB",
            value: msb,
        });
    }
    let channel = status - MCU_FADER_STATUS_BASE;
    let value = (u16::from(msb) << 7) | u16::from(lsb);
    Ok((channel, value))
}

pub fn normalize_pitch_bend(value: u16) -> Result<f64, McuSpecError> {
    if value > MCU_PITCH_BEND_MAX {
        return Err(McuSpecError::PitchBendOutOfRange { value });
    }
    Ok(f64::from(value) / f64::from(MCU_PITCH_BEND_MAX))
}

pub fn fader_db_to_pitch_bend(db: f64) -> Result<u16, McuSpecError> {
    if db.is_nan() || db.is_infinite() {
        return Err(McuSpecError::NonFiniteDb { value: db });
    }
    let clamped = db.clamp(MCU_DB_MIN, MCU_DB_MAX);
    let raw = if clamped <= 0.0 {
        let ratio = (clamped - MCU_DB_MIN) / (0.0 - MCU_DB_MIN);
        ratio * f64::from(MCU_PITCH_BEND_UNITY)
    } else {
        let ratio = clamped / MCU_DB_MAX;
        f64::from(MCU_PITCH_BEND_UNITY)
            + ratio * f64::from(MCU_PITCH_BEND_MAX - MCU_PITCH_BEND_UNITY)
    };
    let rounded = raw.round().clamp(0.0, f64::from(MCU_PITCH_BEND_MAX));
    Ok(rounded as u16)
}

pub fn pitch_bend_to_fader_db(value: u16) -> Result<f64, McuSpecError> {
    if value > MCU_PITCH_BEND_MAX {
        return Err(McuSpecError::PitchBendOutOfRange { value });
    }
    if value <= MCU_PITCH_BEND_UNITY {
        let ratio = f64::from(value) / f64::from(MCU_PITCH_BEND_UNITY);
        Ok(MCU_DB_MIN + ratio * (0.0 - MCU_DB_MIN))
    } else {
        let ratio = f64::from(value - MCU_PITCH_BEND_UNITY)
            / f64::from(MCU_PITCH_BEND_MAX - MCU_PITCH_BEND_UNITY);
        Ok(ratio * MCU_DB_MAX)
    }
}

pub fn sanitize_ascii_cell(text: &str) -> [u8; MCU_SCRIBBLE_STRIP_WIDTH] {
    let mut cell = [b' '; MCU_SCRIBBLE_STRIP_WIDTH];
    let mut idx = 0usize;
    for ch in text.chars() {
        if idx >= MCU_SCRIBBLE_VISIBLE_CHARS {
            break;
        }
        let byte = if ch.is_ascii() {
            let b = ch as u8;
            if (0x20..=0x7E).contains(&b) { b } else { b'?' }
        } else {
            b'?'
        };
        cell[idx] = byte;
        idx += 1;
    }
    cell
}

pub fn format_db_short(db: f64) -> String {
    if !db.is_finite() || db <= MCU_DB_MIN {
        return String::from("-inf");
    }
    let rounded_tenths = (db * 10.0).round();
    if rounded_tenths == 0.0 {
        return String::from("0.0dB");
    }
    let tenths_i32 = rounded_tenths as i32;
    let abs_tenths = tenths_i32.unsigned_abs();
    let whole = abs_tenths / 10;
    let frac = abs_tenths % 10;
    if tenths_i32 > 0 {
        format!("+{whole}.{frac}")
    } else {
        format!("-{whole}.{frac}")
    }
}

pub fn encode_lcd_sysex_frame(
    row: u8,
    col_offset: u8,
    text_bytes: &[u8],
) -> Result<Vec<u8>, McuSpecError> {
    if row >= MCU_SCRIBBLE_ROW_COUNT as u8 {
        return Err(McuSpecError::InvalidScribbleRow { row });
    }
    let offset_usize = usize::from(col_offset);
    if offset_usize.saturating_add(text_bytes.len()) > MCU_SCRIBBLE_COLS {
        return Err(McuSpecError::InvalidScribbleOffset {
            offset: col_offset,
            len: text_bytes.len(),
        });
    }
    let mcu_offset = row * (MCU_SCRIBBLE_COLS as u8) + col_offset;
    let mut frame = Vec::with_capacity(MCU_SYSEX_HEADER.len() + 2 + text_bytes.len());
    frame.extend_from_slice(&MCU_SYSEX_HEADER);
    frame.push(mcu_offset);
    for &b in text_bytes {
        let sanitized = if (0x20..=0x7E).contains(&b) { b } else { b'?' };
        frame.push(sanitized);
    }
    frame.push(MCU_SYSEX_END);
    Ok(frame)
}

pub fn decode_lcd_sysex_frame(frame: &[u8]) -> Result<McuSysexLcdFrame, McuSpecError> {
    if frame.len() < MCU_SYSEX_HEADER.len() + 2 {
        return Err(McuSpecError::InvalidSysexFrame {
            reason: "帧长度过短",
        });
    }
    if frame[..MCU_SYSEX_HEADER.len()] != MCU_SYSEX_HEADER {
        return Err(McuSpecError::InvalidSysexFrame {
            reason: "帧头不匹配 MCU LCD 规范",
        });
    }
    if frame[frame.len() - 1] != MCU_SYSEX_END {
        return Err(McuSpecError::InvalidSysexFrame {
            reason: "缺少 0xF7 结束字节",
        });
    }
    let mcu_offset = frame[MCU_SYSEX_HEADER.len()];
    let max_total = (MCU_SCRIBBLE_COLS * MCU_SCRIBBLE_ROW_COUNT) as u8;
    if mcu_offset >= max_total {
        return Err(McuSpecError::InvalidSysexFrame {
            reason: "LCD 偏移超出双行 112 字符范围",
        });
    }
    let row = mcu_offset / (MCU_SCRIBBLE_COLS as u8);
    let col_offset = mcu_offset % (MCU_SCRIBBLE_COLS as u8);
    let payload = frame[MCU_SYSEX_HEADER.len() + 1..frame.len() - 1].to_vec();
    if usize::from(col_offset).saturating_add(payload.len()) > MCU_SCRIBBLE_COLS {
        return Err(McuSpecError::InvalidSysexFrame {
            reason: "LCD 文本载荷跨越行尾边界",
        });
    }
    for &b in &payload {
        if b & 0x80 != 0 {
            return Err(McuSpecError::InvalidSysexFrame {
                reason: "LCD 文本载荷包含非 7 位数据字节",
            });
        }
    }
    Ok(McuSysexLcdFrame {
        row,
        col_offset,
        payload,
    })
}

#[derive(Debug, Clone)]
pub struct McuBankState {
    offset: usize,
    track_order: Vec<u32>,
    tracks: BTreeMap<u32, McuTrackChannel>,
    dirty_strips: BTreeSet<usize>,
    dirty_lcd_rows: BTreeSet<u8>,
}

impl McuBankState {
    pub fn new(tracks: Vec<McuTrackChannel>) -> Result<Self, McuSpecError> {
        let mut track_order = Vec::with_capacity(tracks.len());
        let mut track_map = BTreeMap::new();
        for track in tracks {
            if !track.gain_db.is_finite() {
                return Err(McuSpecError::NonFiniteDb {
                    value: track.gain_db,
                });
            }
            if !track.pan_normalized.is_finite() {
                return Err(McuSpecError::NonFinitePan {
                    value: track.pan_normalized,
                });
            }
            if !(-1.0..=1.0).contains(&track.pan_normalized) {
                return Err(McuSpecError::PanOutOfRange {
                    value: track.pan_normalized,
                });
            }
            if track_map.contains_key(&track.track_id) {
                return Err(McuSpecError::DuplicateTrackId {
                    track_id: track.track_id,
                });
            }
            track_order.push(track.track_id);
            track_map.insert(track.track_id, track);
        }
        let mut dirty_strips = BTreeSet::new();
        for strip in 0..MCU_STRIP_COUNT {
            dirty_strips.insert(strip);
        }
        let mut dirty_lcd_rows = BTreeSet::new();
        dirty_lcd_rows.insert(0);
        dirty_lcd_rows.insert(1);
        Ok(Self {
            offset: 0,
            track_order,
            tracks: track_map,
            dirty_strips,
            dirty_lcd_rows,
        })
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn track_count(&self) -> usize {
        self.track_order.len()
    }

    pub fn max_offset(&self) -> usize {
        self.track_order.len().saturating_sub(MCU_STRIP_COUNT)
    }

    pub fn dirty_strips(&self) -> &BTreeSet<usize> {
        &self.dirty_strips
    }

    pub fn dirty_lcd_rows(&self) -> &BTreeSet<u8> {
        &self.dirty_lcd_rows
    }

    pub fn clear_dirty_flags(&mut self) {
        self.dirty_strips.clear();
        self.dirty_lcd_rows.clear();
    }

    fn mark_all_dirty(&mut self) {
        for strip in 0..MCU_STRIP_COUNT {
            self.dirty_strips.insert(strip);
        }
        self.dirty_lcd_rows.insert(0);
        self.dirty_lcd_rows.insert(1);
    }

    pub fn shift(&mut self, mode: McuBankMode, forward: bool) -> McuBankShiftResult {
        let step = match mode {
            McuBankMode::BankByEight => MCU_STRIP_COUNT,
            McuBankMode::ChannelByOne => 1,
        };
        let target = if forward {
            self.offset.saturating_add(step)
        } else {
            self.offset.saturating_sub(step)
        };
        self.jump_to_offset(target)
    }

    pub fn jump_to_offset(&mut self, target_offset: usize) -> McuBankShiftResult {
        let previous_offset = self.offset;
        let clamped = target_offset.min(self.max_offset());
        self.offset = clamped;
        let changed = clamped != previous_offset;
        if changed {
            self.mark_all_dirty();
        }
        McuBankShiftResult {
            previous_offset,
            new_offset: clamped,
            changed,
        }
    }

    pub fn jump_to_track(&mut self, track_id: u32) -> Result<McuBankShiftResult, McuSpecError> {
        let pos = self.track_order.iter().position(|&id| id == track_id);
        let index = match pos {
            Some(idx) => idx,
            None => return Err(McuSpecError::TrackNotFound { track_id }),
        };
        let aligned = (index / MCU_STRIP_COUNT) * MCU_STRIP_COUNT;
        Ok(self.jump_to_offset(aligned))
    }

    pub fn strip_to_track(
        &self,
        strip_index: usize,
    ) -> Result<Option<&McuTrackChannel>, McuSpecError> {
        if strip_index >= MCU_STRIP_COUNT {
            return Err(McuSpecError::InvalidStripIndex { index: strip_index });
        }
        let track_idx = self.offset.saturating_add(strip_index);
        match self.track_order.get(track_idx) {
            Some(track_id) => Ok(self.tracks.get(track_id)),
            None => Ok(None),
        }
    }

    pub fn visible_tracks(&self) -> Vec<Option<&McuTrackChannel>> {
        let mut out = Vec::with_capacity(MCU_STRIP_COUNT);
        for strip in 0..MCU_STRIP_COUNT {
            let track_idx = self.offset.saturating_add(strip);
            let entry = match self.track_order.get(track_idx) {
                Some(track_id) => self.tracks.get(track_id),
                None => None,
            };
            out.push(entry);
        }
        out
    }

    pub fn update_track_fader_from_pitch_bend(
        &mut self,
        strip_index: usize,
        pitch_bend: u16,
    ) -> Result<Option<u32>, McuSpecError> {
        if strip_index >= MCU_STRIP_COUNT {
            return Err(McuSpecError::InvalidStripIndex { index: strip_index });
        }
        let db = pitch_bend_to_fader_db(pitch_bend)?;
        let track_idx = self.offset.saturating_add(strip_index);
        let track_id = match self.track_order.get(track_idx) {
            Some(&id) => id,
            None => return Ok(None),
        };
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.gain_db = db;
            self.dirty_strips.insert(strip_index);
            self.dirty_lcd_rows.insert(1);
        }
        Ok(Some(track_id))
    }

    pub fn update_track_name(
        &mut self,
        track_id: u32,
        name: impl Into<String>,
    ) -> Result<Option<usize>, McuSpecError> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(McuSpecError::TrackNotFound { track_id }),
        };
        track.name = name.into();
        let pos = self.track_order.iter().position(|&id| id == track_id);
        let strip_opt = match pos {
            Some(idx) if idx >= self.offset && idx < self.offset + MCU_STRIP_COUNT => {
                let strip = idx - self.offset;
                self.dirty_strips.insert(strip);
                self.dirty_lcd_rows.insert(0);
                Some(strip)
            }
            _ => None,
        };
        Ok(strip_opt)
    }

    pub fn render_lcd_row(&self, row: u8) -> Result<[u8; MCU_SCRIBBLE_COLS], McuSpecError> {
        if row >= MCU_SCRIBBLE_ROW_COUNT as u8 {
            return Err(McuSpecError::InvalidScribbleRow { row });
        }
        let mut line = [b' '; MCU_SCRIBBLE_COLS];
        for strip in 0..MCU_STRIP_COUNT {
            let start = strip * MCU_SCRIBBLE_STRIP_WIDTH;
            let track_idx = self.offset.saturating_add(strip);
            let cell = match self
                .track_order
                .get(track_idx)
                .and_then(|id| self.tracks.get(id))
            {
                Some(track) => {
                    if row == 0 {
                        sanitize_ascii_cell(&track.name)
                    } else if track.muted {
                        sanitize_ascii_cell("MUTE")
                    } else if track.soloed {
                        sanitize_ascii_cell("SOLO")
                    } else {
                        let label = format_db_short(track.gain_db);
                        sanitize_ascii_cell(&label)
                    }
                }
                None => [b' '; MCU_SCRIBBLE_STRIP_WIDTH],
            };
            line[start..start + MCU_SCRIBBLE_STRIP_WIDTH].copy_from_slice(&cell);
        }
        Ok(line)
    }

    pub fn snapshot_lcd(&self) -> McuScribbleStripSnapshot {
        let row_top = match self.render_lcd_row(0) {
            Ok(r) => r,
            Err(_) => [b' '; MCU_SCRIBBLE_COLS],
        };
        let row_bottom = match self.render_lcd_row(1) {
            Ok(r) => r,
            Err(_) => [b' '; MCU_SCRIBBLE_COLS],
        };
        McuScribbleStripSnapshot {
            row_top,
            row_bottom,
        }
    }

    pub fn diff_lcd_updates(&self, previous: &McuScribbleStripSnapshot) -> Vec<McuSysexLcdFrame> {
        let current = self.snapshot_lcd();
        let mut frames = Vec::new();
        for row in 0..MCU_SCRIBBLE_ROW_COUNT as u8 {
            let prev_row = match row {
                0 => &previous.row_top,
                _ => &previous.row_bottom,
            };
            let curr_row = match row {
                0 => &current.row_top,
                _ => &current.row_bottom,
            };
            let mut col = 0usize;
            while col < MCU_SCRIBBLE_COLS {
                if prev_row[col] == curr_row[col] {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < MCU_SCRIBBLE_COLS && prev_row[col] != curr_row[col] {
                    col += 1;
                }
                let payload = curr_row[start..col].to_vec();
                frames.push(McuSysexLcdFrame {
                    row,
                    col_offset: start as u8,
                    payload,
                });
            }
        }
        frames
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let offset_bytes = (self.offset as u64).to_le_bytes();
        for b in offset_bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for (&track_id, track) in &self.tracks {
            for b in track_id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
            for b in track.name.as_bytes() {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
            for b in track.gain_db.to_bits().to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
            let flags = (u8::from(track.muted))
                | (u8::from(track.soloed) << 1)
                | (u8::from(track.armed) << 2);
            hash ^= u64::from(flags);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
