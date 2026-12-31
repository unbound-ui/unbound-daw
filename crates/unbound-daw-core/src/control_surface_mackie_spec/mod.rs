use std::error::Error;
use std::fmt;

pub const MCU_BANK_CHANNELS: usize = 8;
pub const MCU_MASTER_CHANNEL: usize = 8;
pub const MCU_FADER_MAX_14BIT: u16 = 0x3FFF;
pub const MCU_VPOT_CC_BASE: u8 = 0x10;
pub const MCU_VPOT_LED_CC_BASE: u8 = 0x30;
pub const MCU_VPOT_MAX_DELTA: i8 = 63;
pub const MCU_VPOT_LED_MAX_POSITION: u8 = 11;
pub const MCU_NOTE_REC_BASE: u8 = 0x00;
pub const MCU_NOTE_SOLO_BASE: u8 = 0x08;
pub const MCU_NOTE_MUTE_BASE: u8 = 0x10;
pub const MCU_NOTE_SELECT_BASE: u8 = 0x18;
pub const MCU_LCD_ROWS: usize = 2;
pub const MCU_LCD_COLUMNS: usize = 56;
pub const MCU_LCD_TOTAL_CELLS: usize = MCU_LCD_ROWS * MCU_LCD_COLUMNS;
pub const MCU_LCD_STRIP_WIDTH: usize = 7;
pub const MCU_SYSEX_LCD_HEADER: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x14, 0x12];
pub const MCU_SYSEX_END: u8 = 0xF7;
pub const MCU_FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const MCU_FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuSurfaceError {
    InvalidChannel {
        channel: usize,
        max_exclusive: usize,
    },
    InvalidFaderValue {
        value: u16,
    },
    InvalidNormalizedValue {
        value_bits: u32,
    },
    InvalidMidiDataByte {
        byte: u8,
    },
    InvalidVPotDelta {
        delta: i8,
    },
    InvalidVPotLedPosition {
        position: u8,
    },
    InvalidLedVelocity {
        velocity: u8,
    },
    InvalidLcdRow {
        row: usize,
    },
    InvalidLcdOffset {
        offset: usize,
        len: usize,
    },
    InvalidSysExFrame {
        reason: &'static str,
    },
    ShortMidiMessage {
        len: usize,
        expected: usize,
    },
    UnsupportedMidiMessage {
        status: u8,
        data1: u8,
    },
    InvalidBankOffset {
        offset: usize,
        max_offset: usize,
    },
}

impl fmt::Display for McuSurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel {
                channel,
                max_exclusive,
            } => write!(
                f,
                "通道索引越界：收到 {channel}，合法范围为 0..{max_exclusive}"
            ),
            Self::InvalidFaderValue { value } => {
                write!(f, "14 位推子值越界：收到 {value}，最大允许 16383")
            }
            Self::InvalidNormalizedValue { value_bits } => {
                let value = f32::from_bits(*value_bits);
                write!(
                    f,
                    "归一化推子值非法：收到 {value}，要求为 0.0..=1.0 的有限数"
                )
            }
            Self::InvalidMidiDataByte { byte } => {
                write!(f, "MIDI 数据字节最高位必须为 0：收到 0x{byte:02X}")
            }
            Self::InvalidVPotDelta { delta } => {
                write!(
                    f,
                    "V-Pot 编码器相对增量越界：收到 {delta}，合法范围为 -63..=63"
                )
            }
            Self::InvalidVPotLedPosition { position } => {
                write!(f, "V-Pot LED 环位置越界：收到 {position}，最大允许 11")
            }
            Self::InvalidLedVelocity { velocity } => {
                write!(
                    f,
                    "LED 状态力度值非法：收到 0x{velocity:02X}，仅支持 0x00/0x01/0x7F"
                )
            }
            Self::InvalidLcdRow { row } => {
                write!(f, "LCD 行号越界：收到 {row}，合法范围为 0..2")
            }
            Self::InvalidLcdOffset { offset, len } => {
                write!(
                    f,
                    "LCD 写入区间越界：偏移 {offset}，长度 {len}，超出 112 字符容量"
                )
            }
            Self::InvalidSysExFrame { reason } => {
                write!(f, "SysEx 帧格式无效：{reason}")
            }
            Self::ShortMidiMessage { len, expected } => {
                write!(
                    f,
                    "MIDI 消息长度不足：实际 {len} 字节，期望至少 {expected} 字节"
                )
            }
            Self::UnsupportedMidiMessage { status, data1 } => {
                write!(
                    f,
                    "不支持的 Mackie/MCU MIDI 消息：状态 0x{status:02X}，数据 0x{data1:02X}"
                )
            }
            Self::InvalidBankOffset { offset, max_offset } => {
                write!(
                    f,
                    "Bank 偏移越界：请求 {offset}，当前轨道数允许的最大偏移为 {max_offset}"
                )
            }
        }
    }
}

impl Error for McuSurfaceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuFaderTarget {
    Channel(usize),
    Master,
}

impl McuFaderTarget {
    pub fn channel_index(self) -> Result<usize, McuSurfaceError> {
        match self {
            Self::Channel(channel) => {
                ensure_bank_channel(channel)?;
                Ok(channel)
            }
            Self::Master => Ok(MCU_MASTER_CHANNEL),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuFaderEvent {
    pub target: McuFaderTarget,
    pub raw_14bit: u16,
}

impl McuFaderEvent {
    pub fn new(target: McuFaderTarget, raw_14bit: u16) -> Result<Self, McuSurfaceError> {
        target.channel_index()?;
        if raw_14bit > MCU_FADER_MAX_14BIT {
            return Err(McuSurfaceError::InvalidFaderValue { value: raw_14bit });
        }
        Ok(Self { target, raw_14bit })
    }

    pub fn normalized_f32(&self) -> Result<f32, McuSurfaceError> {
        fader_14bit_to_normalized_f32(self.raw_14bit)
    }

    pub fn normalized_f64(&self) -> Result<f64, McuSurfaceError> {
        fader_14bit_to_normalized_f64(self.raw_14bit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuVPotDelta {
    pub channel: usize,
    pub delta: i8,
}

impl McuVPotDelta {
    pub fn new(channel: usize, delta: i8) -> Result<Self, McuSurfaceError> {
        ensure_bank_channel(channel)?;
        if delta.unsigned_abs() > MCU_VPOT_MAX_DELTA as u8 {
            return Err(McuSurfaceError::InvalidVPotDelta { delta });
        }
        Ok(Self { channel, delta })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuVPotLedMode {
    SingleDot = 0,
    BoostCut = 1,
    Wrap = 2,
    Spread = 3,
}

impl McuVPotLedMode {
    pub fn from_bits(bits: u8) -> Result<Self, McuSurfaceError> {
        match bits & 0x03 {
            0 => Ok(Self::SingleDot),
            1 => Ok(Self::BoostCut),
            2 => Ok(Self::Wrap),
            3 => Ok(Self::Spread),
            _ => Err(McuSurfaceError::InvalidVPotLedPosition { position: bits }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuVPotLedRing {
    pub channel: usize,
    pub mode: McuVPotLedMode,
    pub position: u8,
    pub center_dot: bool,
}

impl McuVPotLedRing {
    pub fn new(
        channel: usize,
        mode: McuVPotLedMode,
        position: u8,
        center_dot: bool,
    ) -> Result<Self, McuSurfaceError> {
        ensure_bank_channel(channel)?;
        if position > MCU_VPOT_LED_MAX_POSITION {
            return Err(McuSurfaceError::InvalidVPotLedPosition { position });
        }
        Ok(Self {
            channel,
            mode,
            position,
            center_dot,
        })
    }

    pub fn to_data_byte(&self) -> Result<u8, McuSurfaceError> {
        if self.position > MCU_VPOT_LED_MAX_POSITION {
            return Err(McuSurfaceError::InvalidVPotLedPosition {
                position: self.position,
            });
        }
        let center_bit = if self.center_dot { 0x40 } else { 0x00 };
        let mode_bits = (self.mode as u8) << 4;
        Ok(center_bit | mode_bits | self.position)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuLedKind {
    Rec,
    Solo,
    Mute,
    Select,
}

impl McuLedKind {
    pub fn note_base(self) -> u8 {
        match self {
            Self::Rec => MCU_NOTE_REC_BASE,
            Self::Solo => MCU_NOTE_SOLO_BASE,
            Self::Mute => MCU_NOTE_MUTE_BASE,
            Self::Select => MCU_NOTE_SELECT_BASE,
        }
    }

    pub fn from_note(note: u8) -> Option<(Self, usize)> {
        if note <= MCU_NOTE_REC_BASE + 7 {
            Some((Self::Rec, (note - MCU_NOTE_REC_BASE) as usize))
        } else if note <= MCU_NOTE_SOLO_BASE + 7 {
            Some((Self::Solo, (note - MCU_NOTE_SOLO_BASE) as usize))
        } else if note <= MCU_NOTE_MUTE_BASE + 7 {
            Some((Self::Mute, (note - MCU_NOTE_MUTE_BASE) as usize))
        } else if note <= MCU_NOTE_SELECT_BASE + 7 {
            Some((Self::Select, (note - MCU_NOTE_SELECT_BASE) as usize))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuLedState {
    Off,
    Blinking,
    On,
}

impl McuLedState {
    pub fn to_velocity(self) -> u8 {
        match self {
            Self::Off => 0x00,
            Self::Blinking => 0x01,
            Self::On => 0x7F,
        }
    }

    pub fn from_velocity(velocity: u8) -> Result<Self, McuSurfaceError> {
        match velocity {
            0x00 => Ok(Self::Off),
            0x01 => Ok(Self::Blinking),
            0x7F => Ok(Self::On),
            other => Err(McuSurfaceError::InvalidLedVelocity { velocity: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuLedEvent {
    pub channel: usize,
    pub kind: McuLedKind,
    pub state: McuLedState,
}

impl McuLedEvent {
    pub fn new(
        channel: usize,
        kind: McuLedKind,
        state: McuLedState,
    ) -> Result<Self, McuSurfaceError> {
        ensure_bank_channel(channel)?;
        Ok(Self {
            channel,
            kind,
            state,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdWrite {
    pub offset: u8,
    pub bytes: Vec<u8>,
}

impl McuLcdWrite {
    pub fn new(offset: u8, text: &str) -> Result<Self, McuSurfaceError> {
        let start = offset as usize;
        let max_len =
            MCU_LCD_TOTAL_CELLS
                .checked_sub(start)
                .ok_or(McuSurfaceError::InvalidLcdOffset {
                    offset: start,
                    len: 0,
                })?;
        let bytes = sanitize_lcd_ascii_truncated(text, max_len);
        Ok(Self { offset, bytes })
    }

    pub fn for_strip(row: usize, channel: usize, text: &str) -> Result<Self, McuSurfaceError> {
        ensure_lcd_row(row)?;
        ensure_bank_channel(channel)?;
        let offset = (row * MCU_LCD_COLUMNS + channel * MCU_LCD_STRIP_WIDTH) as u8;
        let bytes = sanitize_lcd_ascii_padded(text, MCU_LCD_STRIP_WIDTH);
        Ok(Self { offset, bytes })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdDisplay {
    cells: [[u8; MCU_LCD_COLUMNS]; MCU_LCD_ROWS],
}

impl Default for McuLcdDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl McuLcdDisplay {
    pub fn new() -> Self {
        Self {
            cells: [[b' '; MCU_LCD_COLUMNS]; MCU_LCD_ROWS],
        }
    }

    pub fn apply_write(&mut self, write: &McuLcdWrite) -> Result<(), McuSurfaceError> {
        let start = write.offset as usize;
        let end =
            start
                .checked_add(write.bytes.len())
                .ok_or(McuSurfaceError::InvalidLcdOffset {
                    offset: start,
                    len: write.bytes.len(),
                })?;
        if end > MCU_LCD_TOTAL_CELLS {
            return Err(McuSurfaceError::InvalidLcdOffset {
                offset: start,
                len: write.bytes.len(),
            });
        }
        for (idx, &raw) in write.bytes.iter().enumerate() {
            let pos = start + idx;
            let row = pos / MCU_LCD_COLUMNS;
            let col = pos % MCU_LCD_COLUMNS;
            self.cells[row][col] = sanitize_ascii_byte(raw);
        }
        Ok(())
    }

    pub fn set_strip(
        &mut self,
        row: usize,
        channel: usize,
        text: &str,
    ) -> Result<(), McuSurfaceError> {
        let write = McuLcdWrite::for_strip(row, channel, text)?;
        self.apply_write(&write)
    }

    pub fn strip_bytes(
        &self,
        row: usize,
        channel: usize,
    ) -> Result<[u8; MCU_LCD_STRIP_WIDTH], McuSurfaceError> {
        ensure_lcd_row(row)?;
        ensure_bank_channel(channel)?;
        let start = channel * MCU_LCD_STRIP_WIDTH;
        let mut out = [b' '; MCU_LCD_STRIP_WIDTH];
        out.copy_from_slice(&self.cells[row][start..start + MCU_LCD_STRIP_WIDTH]);
        Ok(out)
    }

    pub fn strip_text(&self, row: usize, channel: usize) -> Result<String, McuSurfaceError> {
        let bytes = self.strip_bytes(row, channel)?;
        let mut text = String::with_capacity(MCU_LCD_STRIP_WIDTH);
        for b in bytes {
            text.push(b as char);
        }
        Ok(text)
    }

    pub fn row_text(&self, row: usize) -> Result<String, McuSurfaceError> {
        ensure_lcd_row(row)?;
        let mut text = String::with_capacity(MCU_LCD_COLUMNS);
        for b in self.cells[row] {
            text.push(b as char);
        }
        Ok(text)
    }

    pub fn encode_row_sysex(&self, row: usize) -> Result<Vec<u8>, McuSurfaceError> {
        ensure_lcd_row(row)?;
        let write = McuLcdWrite {
            offset: (row * MCU_LCD_COLUMNS) as u8,
            bytes: self.cells[row].to_vec(),
        };
        encode_lcd_sysex(&write)
    }

    pub fn encode_full_sysex(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MCU_SYSEX_LCD_HEADER.len() + 1 + MCU_LCD_TOTAL_CELLS + 1);
        out.extend_from_slice(&MCU_SYSEX_LCD_HEADER);
        out.push(0);
        out.extend_from_slice(&self.cells[0]);
        out.extend_from_slice(&self.cells[1]);
        out.push(MCU_SYSEX_END);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuMessage {
    Fader(McuFaderEvent),
    VPotDelta(McuVPotDelta),
    VPotLedRing(McuVPotLedRing),
    Led(McuLedEvent),
    LcdWrite(McuLcdWrite),
}

pub fn fader_14bit_to_normalized_f32(raw: u16) -> Result<f32, McuSurfaceError> {
    if raw > MCU_FADER_MAX_14BIT {
        return Err(McuSurfaceError::InvalidFaderValue { value: raw });
    }
    Ok(f32::from(raw) / f32::from(MCU_FADER_MAX_14BIT))
}

pub fn fader_14bit_to_normalized_f64(raw: u16) -> Result<f64, McuSurfaceError> {
    if raw > MCU_FADER_MAX_14BIT {
        return Err(McuSurfaceError::InvalidFaderValue { value: raw });
    }
    Ok(f64::from(raw) / f64::from(MCU_FADER_MAX_14BIT))
}

pub fn normalized_f32_to_fader_14bit(value: f32) -> Result<u16, McuSurfaceError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(McuSurfaceError::InvalidNormalizedValue {
            value_bits: value.to_bits(),
        });
    }
    let scaled = (value * f32::from(MCU_FADER_MAX_14BIT)).round();
    Ok(scaled as u16)
}

pub fn normalized_f64_to_fader_14bit(value: f64) -> Result<u16, McuSurfaceError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(McuSurfaceError::InvalidNormalizedValue {
            value_bits: (value as f32).to_bits(),
        });
    }
    let scaled = (value * f64::from(MCU_FADER_MAX_14BIT)).round();
    Ok(scaled as u16)
}

pub fn sanitize_lcd_ascii_truncated(text: &str, max_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(max_len.min(text.len()));
    for ch in text.chars() {
        if out.len() >= max_len {
            break;
        }
        let byte = if ch.is_ascii() {
            sanitize_ascii_byte(ch as u8)
        } else {
            b'?'
        };
        out.push(byte);
    }
    out
}

pub fn sanitize_lcd_ascii_padded(text: &str, width: usize) -> Vec<u8> {
    let mut out = sanitize_lcd_ascii_truncated(text, width);
    while out.len() < width {
        out.push(b' ');
    }
    out
}

pub fn encode_mcu_message(message: &McuMessage) -> Result<Vec<u8>, McuSurfaceError> {
    match message {
        McuMessage::Fader(event) => {
            let channel = event.target.channel_index()?;
            if event.raw_14bit > MCU_FADER_MAX_14BIT {
                return Err(McuSurfaceError::InvalidFaderValue {
                    value: event.raw_14bit,
                });
            }
            let lsb = (event.raw_14bit & 0x7F) as u8;
            let msb = ((event.raw_14bit >> 7) & 0x7F) as u8;
            Ok(vec![0xE0 | (channel as u8), lsb, msb])
        }
        McuMessage::VPotDelta(event) => {
            ensure_bank_channel(event.channel)?;
            if event.delta.unsigned_abs() > MCU_VPOT_MAX_DELTA as u8 {
                return Err(McuSurfaceError::InvalidVPotDelta { delta: event.delta });
            }
            let encoded = if event.delta >= 0 {
                event.delta as u8
            } else {
                0x40 | ((-event.delta) as u8)
            };
            Ok(vec![
                0xB0,
                MCU_VPOT_CC_BASE + (event.channel as u8),
                encoded,
            ])
        }
        McuMessage::VPotLedRing(event) => {
            ensure_bank_channel(event.channel)?;
            let data = event.to_data_byte()?;
            Ok(vec![
                0xB0,
                MCU_VPOT_LED_CC_BASE + (event.channel as u8),
                data,
            ])
        }
        McuMessage::Led(event) => {
            ensure_bank_channel(event.channel)?;
            let note = event.kind.note_base() + (event.channel as u8);
            let velocity = event.state.to_velocity();
            Ok(vec![0x90, note, velocity])
        }
        McuMessage::LcdWrite(write) => encode_lcd_sysex(write),
    }
}

pub fn decode_mcu_message(bytes: &[u8]) -> Result<McuMessage, McuSurfaceError> {
    let &status = bytes.first().ok_or(McuSurfaceError::ShortMidiMessage {
        len: 0,
        expected: 1,
    })?;
    if status == 0xF0 {
        return decode_lcd_sysex(bytes).map(McuMessage::LcdWrite);
    }
    if bytes.len() < 3 {
        return Err(McuSurfaceError::ShortMidiMessage {
            len: bytes.len(),
            expected: 3,
        });
    }
    let data1 = bytes[1];
    let data2 = bytes[2];
    ensure_midi_data_byte(data1)?;
    ensure_midi_data_byte(data2)?;

    if (0xE0..=0xE8).contains(&status) {
        let ch = (status & 0x0F) as usize;
        let target = if ch == MCU_MASTER_CHANNEL {
            McuFaderTarget::Master
        } else {
            McuFaderTarget::Channel(ch)
        };
        let raw_14bit = u16::from(data1) | (u16::from(data2) << 7);
        return Ok(McuMessage::Fader(McuFaderEvent::new(target, raw_14bit)?));
    }

    if status == 0xB0 {
        if (MCU_VPOT_CC_BASE..MCU_VPOT_CC_BASE + MCU_BANK_CHANNELS as u8).contains(&data1) {
            let channel = (data1 - MCU_VPOT_CC_BASE) as usize;
            let delta = if data2 == 0 || data2 == 0x40 {
                0
            } else if data2 < 0x40 {
                data2 as i8
            } else {
                -((data2 & 0x3F) as i8)
            };
            return Ok(McuMessage::VPotDelta(McuVPotDelta::new(channel, delta)?));
        }
        if (MCU_VPOT_LED_CC_BASE..MCU_VPOT_LED_CC_BASE + MCU_BANK_CHANNELS as u8).contains(&data1) {
            let channel = (data1 - MCU_VPOT_LED_CC_BASE) as usize;
            let center_dot = (data2 & 0x40) != 0;
            let mode = McuVPotLedMode::from_bits((data2 >> 4) & 0x03)?;
            let position = data2 & 0x0F;
            return Ok(McuMessage::VPotLedRing(McuVPotLedRing::new(
                channel, mode, position, center_dot,
            )?));
        }
    }

    if status == 0x90
        && let Some((kind, channel)) = McuLedKind::from_note(data1)
    {
        let state = McuLedState::from_velocity(data2)?;
        return Ok(McuMessage::Led(McuLedEvent::new(channel, kind, state)?));
    }

    if status == 0x80
        && let Some((kind, channel)) = McuLedKind::from_note(data1)
    {
        return Ok(McuMessage::Led(McuLedEvent::new(
            channel,
            kind,
            McuLedState::Off,
        )?));
    }

    Err(McuSurfaceError::UnsupportedMidiMessage { status, data1 })
}

pub fn decode_mcu_stream(bytes: &[u8]) -> Result<Vec<McuMessage>, McuSurfaceError> {
    let mut messages = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let status = bytes[cursor];
        if status == 0xF0 {
            let Some(rel_end) = bytes[cursor..].iter().position(|&b| b == MCU_SYSEX_END) else {
                return Err(McuSurfaceError::InvalidSysExFrame {
                    reason: "缺少 0xF7 结束字节",
                });
            };
            let end = cursor + rel_end + 1;
            messages.push(decode_mcu_message(&bytes[cursor..end])?);
            cursor = end;
        } else {
            let end = cursor + 3;
            if end > bytes.len() {
                return Err(McuSurfaceError::ShortMidiMessage {
                    len: bytes.len() - cursor,
                    expected: 3,
                });
            }
            messages.push(decode_mcu_message(&bytes[cursor..end])?);
            cursor = end;
        }
    }
    Ok(messages)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuChannelStripState {
    pub fader_14bit: u16,
    pub vpot_mode: McuVPotLedMode,
    pub vpot_position: u8,
    pub vpot_center_dot: bool,
    pub mute: McuLedState,
    pub solo: McuLedState,
    pub rec: McuLedState,
    pub select: McuLedState,
}

impl Default for McuChannelStripState {
    fn default() -> Self {
        Self::new()
    }
}

impl McuChannelStripState {
    pub fn new() -> Self {
        Self {
            fader_14bit: 0,
            vpot_mode: McuVPotLedMode::SingleDot,
            vpot_position: 0,
            vpot_center_dot: false,
            mute: McuLedState::Off,
            solo: McuLedState::Off,
            rec: McuLedState::Off,
            select: McuLedState::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuSurfaceState {
    bank_offset: usize,
    total_tracks: usize,
    pub master_fader_14bit: u16,
    pub channels: [McuChannelStripState; MCU_BANK_CHANNELS],
    pub lcd: McuLcdDisplay,
}

impl McuSurfaceState {
    pub fn new(total_tracks: usize) -> Self {
        Self {
            bank_offset: 0,
            total_tracks,
            master_fader_14bit: 0,
            channels: [McuChannelStripState::new(); MCU_BANK_CHANNELS],
            lcd: McuLcdDisplay::new(),
        }
    }

    pub fn total_tracks(&self) -> usize {
        self.total_tracks
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn max_bank_offset(&self) -> usize {
        self.total_tracks.saturating_sub(MCU_BANK_CHANNELS)
    }

    pub fn current_bank_index(&self) -> usize {
        self.bank_offset / MCU_BANK_CHANNELS
    }

    pub fn set_total_tracks(&mut self, total_tracks: usize) {
        self.total_tracks = total_tracks;
        let max_offset = self.max_bank_offset();
        if self.bank_offset > max_offset {
            self.bank_offset = max_offset;
        }
    }

    pub fn switch_bank_offset(&mut self, offset: usize) -> Result<usize, McuSurfaceError> {
        let max_offset = self.max_bank_offset();
        if offset > max_offset {
            return Err(McuSurfaceError::InvalidBankOffset { offset, max_offset });
        }
        self.bank_offset = offset;
        Ok(self.bank_offset)
    }

    pub fn shift_bank(&mut self, bank_delta: isize) -> usize {
        let step = bank_delta.saturating_mul(MCU_BANK_CHANNELS as isize);
        self.shift_channels(step)
    }

    pub fn shift_channels(&mut self, channel_delta: isize) -> usize {
        let max_offset = self.max_bank_offset() as i128;
        let next = (self.bank_offset as i128).saturating_add(channel_delta as i128);
        let clamped = next.clamp(0, max_offset) as usize;
        self.bank_offset = clamped;
        self.bank_offset
    }

    pub fn visible_track_index(&self, channel: usize) -> Result<Option<usize>, McuSurfaceError> {
        ensure_bank_channel(channel)?;
        let track = self.bank_offset.saturating_add(channel);
        if track < self.total_tracks {
            Ok(Some(track))
        } else {
            Ok(None)
        }
    }

    pub fn apply_message(
        &mut self,
        message: &McuMessage,
    ) -> Result<Option<usize>, McuSurfaceError> {
        match message {
            McuMessage::Fader(event) => {
                if event.raw_14bit > MCU_FADER_MAX_14BIT {
                    return Err(McuSurfaceError::InvalidFaderValue {
                        value: event.raw_14bit,
                    });
                }
                match event.target {
                    McuFaderTarget::Channel(channel) => {
                        ensure_bank_channel(channel)?;
                        self.channels[channel].fader_14bit = event.raw_14bit;
                        self.visible_track_index(channel)
                    }
                    McuFaderTarget::Master => {
                        self.master_fader_14bit = event.raw_14bit;
                        Ok(None)
                    }
                }
            }
            McuMessage::VPotDelta(event) => {
                ensure_bank_channel(event.channel)?;
                if event.delta.unsigned_abs() > MCU_VPOT_MAX_DELTA as u8 {
                    return Err(McuSurfaceError::InvalidVPotDelta { delta: event.delta });
                }
                let strip = &mut self.channels[event.channel];
                let next = (strip.vpot_position as i16)
                    .saturating_add(event.delta as i16)
                    .clamp(0, MCU_VPOT_LED_MAX_POSITION as i16);
                strip.vpot_position = next as u8;
                self.visible_track_index(event.channel)
            }
            McuMessage::VPotLedRing(event) => {
                ensure_bank_channel(event.channel)?;
                if event.position > MCU_VPOT_LED_MAX_POSITION {
                    return Err(McuSurfaceError::InvalidVPotLedPosition {
                        position: event.position,
                    });
                }
                let strip = &mut self.channels[event.channel];
                strip.vpot_mode = event.mode;
                strip.vpot_position = event.position;
                strip.vpot_center_dot = event.center_dot;
                self.visible_track_index(event.channel)
            }
            McuMessage::Led(event) => {
                ensure_bank_channel(event.channel)?;
                let strip = &mut self.channels[event.channel];
                match event.kind {
                    McuLedKind::Rec => strip.rec = event.state,
                    McuLedKind::Solo => strip.solo = event.state,
                    McuLedKind::Mute => strip.mute = event.state,
                    McuLedKind::Select => strip.select = event.state,
                }
                self.visible_track_index(event.channel)
            }
            McuMessage::LcdWrite(write) => {
                self.lcd.apply_write(write)?;
                Ok(None)
            }
        }
    }

    pub fn state_digest_fnv1a64(&self) -> u64 {
        let mut hash = MCU_FNV1A_OFFSET_BASIS;
        hash = fnv1a64_update(hash, &(self.bank_offset as u64).to_le_bytes());
        hash = fnv1a64_update(hash, &(self.total_tracks as u64).to_le_bytes());
        hash = fnv1a64_update(hash, &self.master_fader_14bit.to_le_bytes());
        for strip in self.channels {
            hash = fnv1a64_update(hash, &strip.fader_14bit.to_le_bytes());
            hash = fnv1a64_update(
                hash,
                &[
                    strip.vpot_mode as u8,
                    strip.vpot_position,
                    u8::from(strip.vpot_center_dot),
                    strip.mute.to_velocity(),
                    strip.solo.to_velocity(),
                    strip.rec.to_velocity(),
                    strip.select.to_velocity(),
                ],
            );
        }
        for row in self.lcd.cells {
            hash = fnv1a64_update(hash, &row);
        }
        hash
    }
}

pub fn fnv1a64_bytes(bytes: &[u8]) -> u64 {
    fnv1a64_update(MCU_FNV1A_OFFSET_BASIS, bytes)
}

fn fnv1a64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(MCU_FNV1A_PRIME);
    }
    hash
}

fn encode_lcd_sysex(write: &McuLcdWrite) -> Result<Vec<u8>, McuSurfaceError> {
    let start = write.offset as usize;
    let end = start
        .checked_add(write.bytes.len())
        .ok_or(McuSurfaceError::InvalidLcdOffset {
            offset: start,
            len: write.bytes.len(),
        })?;
    if end > MCU_LCD_TOTAL_CELLS {
        return Err(McuSurfaceError::InvalidLcdOffset {
            offset: start,
            len: write.bytes.len(),
        });
    }
    let mut out = Vec::with_capacity(MCU_SYSEX_LCD_HEADER.len() + 1 + write.bytes.len() + 1);
    out.extend_from_slice(&MCU_SYSEX_LCD_HEADER);
    out.push(write.offset);
    for &byte in &write.bytes {
        out.push(sanitize_ascii_byte(byte));
    }
    out.push(MCU_SYSEX_END);
    Ok(out)
}

fn decode_lcd_sysex(bytes: &[u8]) -> Result<McuLcdWrite, McuSurfaceError> {
    if bytes.len() < MCU_SYSEX_LCD_HEADER.len() + 2 {
        return Err(McuSurfaceError::InvalidSysExFrame {
            reason: "帧长度小于最小 LCD SysEx 要求",
        });
    }
    if bytes[..MCU_SYSEX_LCD_HEADER.len()] != MCU_SYSEX_LCD_HEADER {
        return Err(McuSurfaceError::InvalidSysExFrame {
            reason: "SysEx 头部不匹配 Mackie/MCU LCD 协议",
        });
    }
    let Some(&end_byte) = bytes.last() else {
        return Err(McuSurfaceError::InvalidSysExFrame {
            reason: "缺少 SysEx 结束字节",
        });
    };
    if end_byte != MCU_SYSEX_END {
        return Err(McuSurfaceError::InvalidSysExFrame {
            reason: "结尾字节不是 0xF7",
        });
    }
    let offset = bytes[MCU_SYSEX_LCD_HEADER.len()];
    ensure_midi_data_byte(offset)?;
    let payload = &bytes[MCU_SYSEX_LCD_HEADER.len() + 1..bytes.len() - 1];
    let start = offset as usize;
    let end = start
        .checked_add(payload.len())
        .ok_or(McuSurfaceError::InvalidLcdOffset {
            offset: start,
            len: payload.len(),
        })?;
    if end > MCU_LCD_TOTAL_CELLS {
        return Err(McuSurfaceError::InvalidLcdOffset {
            offset: start,
            len: payload.len(),
        });
    }
    let mut sanitized = Vec::with_capacity(payload.len());
    for &byte in payload {
        ensure_midi_data_byte(byte)?;
        sanitized.push(sanitize_ascii_byte(byte));
    }
    Ok(McuLcdWrite {
        offset,
        bytes: sanitized,
    })
}

fn sanitize_ascii_byte(byte: u8) -> u8 {
    if (0x20..=0x7E).contains(&byte) {
        byte
    } else {
        b' '
    }
}

fn ensure_bank_channel(channel: usize) -> Result<(), McuSurfaceError> {
    if channel >= MCU_BANK_CHANNELS {
        return Err(McuSurfaceError::InvalidChannel {
            channel,
            max_exclusive: MCU_BANK_CHANNELS,
        });
    }
    Ok(())
}

fn ensure_lcd_row(row: usize) -> Result<(), McuSurfaceError> {
    if row >= MCU_LCD_ROWS {
        return Err(McuSurfaceError::InvalidLcdRow { row });
    }
    Ok(())
}

fn ensure_midi_data_byte(byte: u8) -> Result<(), McuSurfaceError> {
    if byte > 0x7F {
        return Err(McuSurfaceError::InvalidMidiDataByte { byte });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
