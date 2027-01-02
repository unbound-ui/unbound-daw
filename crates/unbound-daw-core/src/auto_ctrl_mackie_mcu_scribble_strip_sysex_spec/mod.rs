use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const MACKIE_MANUFACTURER_ID: [u8; 3] = [0x00, 0x00, 0x66];
const CMD_LCD_UPDATE: u8 = 0x12;
const DEVICE_ID_LOGIC_CONTROL: u8 = 0x10;
const DEVICE_ID_LOGIC_CONTROL_XT: u8 = 0x11;
const DEVICE_ID_MCU_MAIN: u8 = 0x14;
const DEVICE_ID_MCU_EXTENDER: u8 = 0x15;
const MAX_SEVEN_BIT: u8 = 0x7F;
const ASCII_PRINTABLE_MIN: u8 = 0x20;
const ASCII_PRINTABLE_MAX: u8 = 0x7E;
const CHANNEL_COUNT: usize = 8;
const CHARS_PER_CHANNEL: usize = 7;
const ROW_WIDTH: usize = CHANNEL_COUNT * CHARS_PER_CHANNEL;
const TOTAL_CELLS: usize = ROW_WIDTH * 2;
const HEADER_LEN: usize = 7;
const MIN_FRAME_LEN: usize = HEADER_LEN + 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum McuDeviceKind {
    LogicControl,
    LogicControlXt,
    McuMain,
    McuExtender,
    Custom(u8),
}

impl McuDeviceKind {
    pub fn device_id(self) -> Result<u8, McuScribbleError> {
        match self {
            Self::LogicControl => Ok(DEVICE_ID_LOGIC_CONTROL),
            Self::LogicControlXt => Ok(DEVICE_ID_LOGIC_CONTROL_XT),
            Self::McuMain => Ok(DEVICE_ID_MCU_MAIN),
            Self::McuExtender => Ok(DEVICE_ID_MCU_EXTENDER),
            Self::Custom(id) => {
                if id <= MAX_SEVEN_BIT {
                    Ok(id)
                } else {
                    Err(McuScribbleError::InvalidDeviceId { value: id })
                }
            }
        }
    }

    pub fn from_device_id(id: u8) -> Result<Self, McuScribbleError> {
        if id > MAX_SEVEN_BIT {
            return Err(McuScribbleError::InvalidDeviceId { value: id });
        }
        let kind = match id {
            DEVICE_ID_LOGIC_CONTROL => Self::LogicControl,
            DEVICE_ID_LOGIC_CONTROL_XT => Self::LogicControlXt,
            DEVICE_ID_MCU_MAIN => Self::McuMain,
            DEVICE_ID_MCU_EXTENDER => Self::McuExtender,
            other => Self::Custom(other),
        };
        Ok(kind)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LogicControl => "逻辑控制主机",
            Self::LogicControlXt => "逻辑控制扩展机",
            Self::McuMain => "麦基主控台",
            Self::McuExtender => "麦基扩展控台",
            Self::Custom(_) => "自定义控台设备",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScribbleRow {
    Top,
    Bottom,
}

impl ScribbleRow {
    pub fn base_offset(self) -> u8 {
        match self {
            Self::Top => 0,
            Self::Bottom => ROW_WIDTH as u8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Top => "上排字符行",
            Self::Bottom => "下排字符行",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuScribbleError {
    InvalidDeviceId {
        value: u8,
    },
    InvalidChannelIndex {
        index: u8,
    },
    InvalidOffset {
        offset: u8,
    },
    PayloadTooLong {
        offset: u8,
        length: usize,
        max_length: usize,
    },
    EmptyPayload,
    InvalidAsciiByte {
        index: usize,
        value: u8,
    },
    FrameTooShort {
        length: usize,
    },
    InvalidSysexBounds {
        start: u8,
        end: u8,
    },
    InvalidManufacturerId {
        bytes: [u8; 3],
    },
    InvalidCommandByte {
        value: u8,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    UnclosedSysexStream {
        offset: usize,
    },
    UnexpectedStreamByte {
        offset: usize,
        value: u8,
    },
}

impl fmt::Display for McuScribbleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId { value } => {
                write!(f, "非法设备编号 0x{value:02X}，必须位于 0x00..=0x7F 范围内")
            }
            Self::InvalidChannelIndex { index } => {
                write!(f, "非法通道索引 {index}，必须位于 0..=7 范围内")
            }
            Self::InvalidOffset { offset } => {
                write!(f, "非法字符偏移量 {offset}，必须位于 0..=111 范围内")
            }
            Self::PayloadTooLong {
                offset,
                length,
                max_length,
            } => {
                write!(
                    f,
                    "字符载荷过长：偏移 {offset} 处长度 {length} 超出上限 {max_length}"
                )
            }
            Self::EmptyPayload => write!(f, "字符载荷不能为空"),
            Self::InvalidAsciiByte { index, value } => {
                write!(
                    f,
                    "第 {index} 个字节 0x{value:02X} 不是可打印的 7 位 ASCII 字符"
                )
            }
            Self::FrameTooShort { length } => {
                write!(
                    f,
                    "系统专属帧长度 {length} 过短，至少需要 {MIN_FRAME_LEN} 字节"
                )
            }
            Self::InvalidSysexBounds { start, end } => {
                write!(
                    f,
                    "系统专属帧起止字节非法：起始 0x{start:02X}，结束 0x{end:02X}"
                )
            }
            Self::InvalidManufacturerId { bytes } => {
                write!(
                    f,
                    "厂商标识非法：收到 [{:02X}, {:02X}, {:02X}]，期望 [00, 00, 66]",
                    bytes[0], bytes[1], bytes[2]
                )
            }
            Self::InvalidCommandByte { value } => {
                write!(f, "命令字节非法：收到 0x{value:02X}，期望 0x12")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(f, "通道数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::UnclosedSysexStream { offset } => {
                write!(f, "偏移 {offset} 处的系统专属帧缺少结束字节 0xF7")
            }
            Self::UnexpectedStreamByte { offset, value } => {
                write!(
                    f,
                    "偏移 {offset} 处出现意外字节 0x{value:02X}，期望系统专属帧起始字节 0xF0"
                )
            }
        }
    }
}

impl Error for McuScribbleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuScribbleFrame {
    device: McuDeviceKind,
    offset: u8,
    payload: Vec<u8>,
}

impl McuScribbleFrame {
    pub fn new(
        device: McuDeviceKind,
        offset: u8,
        payload: Vec<u8>,
    ) -> Result<Self, McuScribbleError> {
        let _ = device.device_id()?;
        validate_offset_and_payload(offset, &payload)?;
        Ok(Self {
            device,
            offset,
            payload,
        })
    }

    pub fn device(&self) -> McuDeviceKind {
        self.device
    }

    pub fn offset(&self) -> u8 {
        self.offset
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn encode(&self) -> Result<Vec<u8>, McuScribbleError> {
        let device_id = self.device.device_id()?;
        validate_offset_and_payload(self.offset, &self.payload)?;
        let mut frame = Vec::with_capacity(HEADER_LEN + self.payload.len() + 1);
        frame.push(SYSEX_START);
        frame.extend_from_slice(&MACKIE_MANUFACTURER_ID);
        frame.push(device_id);
        frame.push(CMD_LCD_UPDATE);
        frame.push(self.offset);
        frame.extend_from_slice(&self.payload);
        frame.push(SYSEX_END);
        Ok(frame)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuScribbleError> {
        if bytes.len() < MIN_FRAME_LEN {
            return Err(McuScribbleError::FrameTooShort {
                length: bytes.len(),
            });
        }
        let start = bytes[0];
        let end = bytes[bytes.len() - 1];
        if start != SYSEX_START || end != SYSEX_END {
            return Err(McuScribbleError::InvalidSysexBounds { start, end });
        }
        let manufacturer = [bytes[1], bytes[2], bytes[3]];
        if manufacturer != MACKIE_MANUFACTURER_ID {
            return Err(McuScribbleError::InvalidManufacturerId {
                bytes: manufacturer,
            });
        }
        let device = McuDeviceKind::from_device_id(bytes[4])?;
        let command = bytes[5];
        if command != CMD_LCD_UPDATE {
            return Err(McuScribbleError::InvalidCommandByte { value: command });
        }
        let offset = bytes[6];
        let payload = bytes[7..bytes.len() - 1].to_vec();
        validate_offset_and_payload(offset, &payload)?;
        Ok(Self {
            device,
            offset,
            payload,
        })
    }

    pub fn row_and_channel(&self) -> Option<(ScribbleRow, u8)> {
        let offset_usize = usize::from(self.offset);
        if offset_usize >= TOTAL_CELLS {
            return None;
        }
        if offset_usize < ROW_WIDTH {
            let channel = (offset_usize / CHARS_PER_CHANNEL) as u8;
            Some((ScribbleRow::Top, channel))
        } else {
            let channel = ((offset_usize - ROW_WIDTH) / CHARS_PER_CHANNEL) as u8;
            Some((ScribbleRow::Bottom, channel))
        }
    }

    pub fn as_ascii_str(&self) -> Result<String, McuScribbleError> {
        validate_ascii_bytes(&self.payload)?;
        String::from_utf8(self.payload.clone())
            .map_err(|_| McuScribbleError::InvalidAsciiByte { index: 0, value: 0 })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScribbleSurfaceState {
    device: McuDeviceKind,
    cells: [u8; TOTAL_CELLS],
    dirty_top: BTreeSet<u8>,
    dirty_bottom: BTreeSet<u8>,
    labels: BTreeMap<(ScribbleRow, u8), String>,
}

impl ScribbleSurfaceState {
    pub fn new(device: McuDeviceKind) -> Result<Self, McuScribbleError> {
        let _ = device.device_id()?;
        Ok(Self {
            device,
            cells: [b' '; TOTAL_CELLS],
            dirty_top: BTreeSet::new(),
            dirty_bottom: BTreeSet::new(),
            labels: BTreeMap::new(),
        })
    }

    pub fn device(&self) -> McuDeviceKind {
        self.device
    }

    pub fn set_channel_text(
        &mut self,
        channel: u8,
        row: ScribbleRow,
        text: &str,
        alignment: TextAlignment,
    ) -> Result<(), McuScribbleError> {
        let start = cell_offset(channel, row)?;
        let formatted = format_cell_ascii(text, alignment);
        self.cells[start..start + CHARS_PER_CHANNEL].copy_from_slice(&formatted);
        self.labels.insert((row, channel), text.to_owned());
        match row {
            ScribbleRow::Top => {
                self.dirty_top.insert(channel);
            }
            ScribbleRow::Bottom => {
                self.dirty_bottom.insert(channel);
            }
        }
        Ok(())
    }

    pub fn clear_channel(&mut self, channel: u8) -> Result<(), McuScribbleError> {
        self.set_channel_text(channel, ScribbleRow::Top, "", TextAlignment::Left)?;
        self.set_channel_text(channel, ScribbleRow::Bottom, "", TextAlignment::Left)?;
        Ok(())
    }

    pub fn clear_all(&mut self) {
        self.cells = [b' '; TOTAL_CELLS];
        self.labels.clear();
        for ch in 0..CHANNEL_COUNT as u8 {
            self.dirty_top.insert(ch);
            self.dirty_bottom.insert(ch);
        }
    }

    pub fn apply_frame(&mut self, frame: &McuScribbleFrame) -> Result<(), McuScribbleError> {
        validate_offset_and_payload(frame.offset, &frame.payload)?;
        let start = usize::from(frame.offset);
        let end = start + frame.payload.len();
        self.cells[start..end].copy_from_slice(&frame.payload);
        for pos in start..end {
            if pos < ROW_WIDTH {
                let ch = (pos / CHARS_PER_CHANNEL) as u8;
                self.dirty_top.insert(ch);
            } else {
                let ch = ((pos - ROW_WIDTH) / CHARS_PER_CHANNEL) as u8;
                self.dirty_bottom.insert(ch);
            }
        }
        Ok(())
    }

    pub fn encode_full_row(&self, row: ScribbleRow) -> Result<McuScribbleFrame, McuScribbleError> {
        let start = usize::from(row.base_offset());
        let payload = self.cells[start..start + ROW_WIDTH].to_vec();
        McuScribbleFrame::new(self.device, row.base_offset(), payload)
    }

    pub fn encode_channel_row(
        &self,
        channel: u8,
        row: ScribbleRow,
    ) -> Result<McuScribbleFrame, McuScribbleError> {
        let start = cell_offset(channel, row)?;
        let payload = self.cells[start..start + CHARS_PER_CHANNEL].to_vec();
        McuScribbleFrame::new(self.device, start as u8, payload)
    }

    pub fn encode_dirty_frames(&mut self) -> Result<Vec<McuScribbleFrame>, McuScribbleError> {
        let mut frames = Vec::new();
        frames.extend(self.coalesce_row_dirty(ScribbleRow::Top)?);
        frames.extend(self.coalesce_row_dirty(ScribbleRow::Bottom)?);
        self.dirty_top.clear();
        self.dirty_bottom.clear();
        Ok(frames)
    }

    pub fn read_channel_text(
        &self,
        channel: u8,
        row: ScribbleRow,
    ) -> Result<String, McuScribbleError> {
        let start = cell_offset(channel, row)?;
        let slice = &self.cells[start..start + CHARS_PER_CHANNEL];
        String::from_utf8(slice.to_vec()).map_err(|_| McuScribbleError::InvalidAsciiByte {
            index: start,
            value: slice[0],
        })
    }

    pub fn channel_snapshot(&self, channel: u8) -> Result<(String, String), McuScribbleError> {
        let top = self.read_channel_text(channel, ScribbleRow::Top)?;
        let bottom = self.read_channel_text(channel, ScribbleRow::Bottom)?;
        Ok((top, bottom))
    }

    pub fn dirty_channels(&self, row: ScribbleRow) -> &BTreeSet<u8> {
        match row {
            ScribbleRow::Top => &self.dirty_top,
            ScribbleRow::Bottom => &self.dirty_bottom,
        }
    }

    pub fn surface_digest(&self) -> u64 {
        let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
        for byte in &self.cells {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01B3);
        }
        hash
    }

    fn coalesce_row_dirty(
        &self,
        row: ScribbleRow,
    ) -> Result<Vec<McuScribbleFrame>, McuScribbleError> {
        let dirty = self.dirty_channels(row);
        let mut frames = Vec::new();
        let mut range_start: Option<u8> = None;
        let mut range_end: u8 = 0;

        for &ch in dirty {
            match range_start {
                None => {
                    range_start = Some(ch);
                    range_end = ch;
                }
                Some(start) if ch == range_end + 1 => {
                    range_end = ch;
                    let _ = start;
                }
                Some(start) => {
                    frames.push(self.build_range_frame(row, start, range_end)?);
                    range_start = Some(ch);
                    range_end = ch;
                }
            }
        }

        if let Some(start) = range_start {
            frames.push(self.build_range_frame(row, start, range_end)?);
        }

        Ok(frames)
    }

    fn build_range_frame(
        &self,
        row: ScribbleRow,
        start_ch: u8,
        end_ch: u8,
    ) -> Result<McuScribbleFrame, McuScribbleError> {
        let start = cell_offset(start_ch, row)?;
        let end = cell_offset(end_ch, row)? + CHARS_PER_CHANNEL;
        let payload = self.cells[start..end].to_vec();
        McuScribbleFrame::new(self.device, start as u8, payload)
    }
}

pub struct McuScribbleBatchCodec;

impl McuScribbleBatchCodec {
    pub fn encode_channel_names(
        device: McuDeviceKind,
        names: &[&str],
        row: ScribbleRow,
        alignment: TextAlignment,
    ) -> Result<McuScribbleFrame, McuScribbleError> {
        if names.len() != CHANNEL_COUNT {
            return Err(McuScribbleError::ChannelCountMismatch {
                expected: CHANNEL_COUNT,
                actual: names.len(),
            });
        }
        let mut payload = Vec::with_capacity(ROW_WIDTH);
        for name in names {
            let cell = format_cell_ascii(name, alignment);
            payload.extend_from_slice(&cell);
        }
        McuScribbleFrame::new(device, row.base_offset(), payload)
    }

    pub fn encode_parameter_strip(
        device: McuDeviceKind,
        labels: &[&str],
        values: &[&str],
        alignment: TextAlignment,
    ) -> Result<(McuScribbleFrame, McuScribbleFrame), McuScribbleError> {
        let top = Self::encode_channel_names(device, labels, ScribbleRow::Top, alignment)?;
        let bottom = Self::encode_channel_names(device, values, ScribbleRow::Bottom, alignment)?;
        Ok((top, bottom))
    }

    pub fn parse_stream(bytes: &[u8]) -> Result<Vec<McuScribbleFrame>, McuScribbleError> {
        let mut frames = Vec::new();
        let mut cursor = 0;
        while cursor < bytes.len() {
            if bytes[cursor] != SYSEX_START {
                return Err(McuScribbleError::UnexpectedStreamByte {
                    offset: cursor,
                    value: bytes[cursor],
                });
            }
            let rel_end = bytes[cursor..]
                .iter()
                .position(|&b| b == SYSEX_END)
                .ok_or(McuScribbleError::UnclosedSysexStream { offset: cursor })?;
            let end = cursor + rel_end + 1;
            let frame = McuScribbleFrame::decode(&bytes[cursor..end])?;
            frames.push(frame);
            cursor = end;
        }
        Ok(frames)
    }
}

pub fn format_cell_ascii(text: &str, alignment: TextAlignment) -> [u8; CHARS_PER_CHANNEL] {
    let mut sanitized = Vec::with_capacity(CHARS_PER_CHANNEL);
    for ch in text.chars() {
        if sanitized.len() == CHARS_PER_CHANNEL {
            break;
        }
        if ch.is_ascii() {
            let byte = ch as u8;
            if (ASCII_PRINTABLE_MIN..=ASCII_PRINTABLE_MAX).contains(&byte) {
                sanitized.push(byte);
            } else {
                sanitized.push(b' ');
            }
        } else {
            sanitized.push(b'?');
        }
    }

    let mut out = [b' '; CHARS_PER_CHANNEL];
    let len = sanitized.len();
    let pad = CHARS_PER_CHANNEL.saturating_sub(len);
    let offset = match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => pad / 2,
        TextAlignment::Right => pad,
    };
    out[offset..offset + len].copy_from_slice(&sanitized);
    out
}

fn cell_offset(channel: u8, row: ScribbleRow) -> Result<usize, McuScribbleError> {
    if usize::from(channel) >= CHANNEL_COUNT {
        return Err(McuScribbleError::InvalidChannelIndex { index: channel });
    }
    Ok(usize::from(row.base_offset()) + usize::from(channel) * CHARS_PER_CHANNEL)
}

fn validate_offset_and_payload(offset: u8, payload: &[u8]) -> Result<(), McuScribbleError> {
    if usize::from(offset) >= TOTAL_CELLS {
        return Err(McuScribbleError::InvalidOffset { offset });
    }
    if payload.is_empty() {
        return Err(McuScribbleError::EmptyPayload);
    }
    let max_length = TOTAL_CELLS - usize::from(offset);
    if payload.len() > max_length {
        return Err(McuScribbleError::PayloadTooLong {
            offset,
            length: payload.len(),
            max_length,
        });
    }
    validate_ascii_bytes(payload)
}

fn validate_ascii_bytes(payload: &[u8]) -> Result<(), McuScribbleError> {
    for (index, &value) in payload.iter().enumerate() {
        if !(ASCII_PRINTABLE_MIN..=ASCII_PRINTABLE_MAX).contains(&value) {
            return Err(McuScribbleError::InvalidAsciiByte { index, value });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
