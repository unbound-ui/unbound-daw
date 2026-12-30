use serde::{Deserialize, Serialize};

use super::error::McuProtocolError;

pub const MCU_CHANNEL_COUNT: usize = 8;
pub const MCU_MASTER_CHANNEL_INDEX: u8 = 8;
pub const MCU_FADER_MAX_14BIT: u16 = 16_383;
pub const MCU_LCD_COLUMNS: usize = 56;
pub const MCU_LCD_ROWS: usize = 2;
pub const MCU_LCD_TOTAL_CELLS: usize = MCU_LCD_COLUMNS * MCU_LCD_ROWS;
pub const MCU_LCD_CHANNEL_WIDTH: usize = 7;
pub const MCU_SYSEX_LCD_HEADER: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x14, 0x12];
pub const MCU_SYSEX_END: u8 = 0xF7;
pub const MCU_TIMECODE_DIGITS: usize = 10;
pub const MCU_VPOT_LED_MAX_POSITION: u8 = 11;
pub const MCU_VPOT_MAX_DELTA: i8 = 63;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuFaderTarget {
    Channel(u8),
    Master,
}

impl McuFaderTarget {
    pub fn midi_channel(self) -> Result<u8, McuProtocolError> {
        match self {
            Self::Channel(ch) => {
                if usize::from(ch) < MCU_CHANNEL_COUNT {
                    Ok(ch)
                } else {
                    Err(McuProtocolError::InvalidChannel {
                        channel: ch,
                        max: (MCU_CHANNEL_COUNT - 1) as u8,
                    })
                }
            }
            Self::Master => Ok(MCU_MASTER_CHANNEL_INDEX),
        }
    }

    pub fn from_midi_channel(channel: u8) -> Result<Self, McuProtocolError> {
        if usize::from(channel) < MCU_CHANNEL_COUNT {
            Ok(Self::Channel(channel))
        } else if channel == MCU_MASTER_CHANNEL_INDEX {
            Ok(Self::Master)
        } else {
            Err(McuProtocolError::InvalidChannel {
                channel,
                max: MCU_MASTER_CHANNEL_INDEX,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuFaderMessage {
    pub target: McuFaderTarget,
    pub value_14bit: u16,
}

impl McuFaderMessage {
    pub fn new(target: McuFaderTarget, value_14bit: u16) -> Result<Self, McuProtocolError> {
        let _ = target.midi_channel()?;
        if value_14bit > MCU_FADER_MAX_14BIT {
            return Err(McuProtocolError::InvalidFaderValue(value_14bit));
        }
        Ok(Self {
            target,
            value_14bit,
        })
    }

    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        let ch = self.target.midi_channel()?;
        if self.value_14bit > MCU_FADER_MAX_14BIT {
            return Err(McuProtocolError::InvalidFaderValue(self.value_14bit));
        }
        let lsb = (self.value_14bit & 0x7F) as u8;
        let msb = ((self.value_14bit >> 7) & 0x7F) as u8;
        Ok([0xE0 | ch, lsb, msb])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes.len() > 3 {
            return Err(McuProtocolError::TrailingBytes {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let status = bytes[0];
        if (status & 0xF0) != 0xE0 {
            return Err(McuProtocolError::UnsupportedStatusByte(status));
        }
        let target = McuFaderTarget::from_midi_channel(status & 0x0F)?;
        let lsb = ensure_data_byte(bytes[1])?;
        let msb = ensure_data_byte(bytes[2])?;
        let value_14bit = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self {
            target,
            value_14bit,
        })
    }

    pub fn normalized_f32(self) -> f32 {
        fader_14bit_to_normalized_f32(self.value_14bit)
    }

    pub fn normalized_f64(self) -> f64 {
        fader_14bit_to_normalized_f64(self.value_14bit)
    }
}

pub fn fader_14bit_to_normalized_f32(value_14bit: u16) -> f32 {
    let clamped = value_14bit.min(MCU_FADER_MAX_14BIT);
    f32::from(clamped) / f32::from(MCU_FADER_MAX_14BIT)
}

pub fn fader_14bit_to_normalized_f64(value_14bit: u16) -> f64 {
    let clamped = value_14bit.min(MCU_FADER_MAX_14BIT);
    f64::from(clamped) / f64::from(MCU_FADER_MAX_14BIT)
}

pub fn normalized_f32_to_fader_14bit(normalized: f32) -> Result<u16, McuProtocolError> {
    if !normalized.is_finite() {
        return Err(McuProtocolError::NonFiniteFloat);
    }
    let clamped = normalized.clamp(0.0, 1.0);
    let scaled = (clamped * f32::from(MCU_FADER_MAX_14BIT)).round();
    Ok((scaled as u16).min(MCU_FADER_MAX_14BIT))
}

pub fn normalized_f64_to_fader_14bit(normalized: f64) -> Result<u16, McuProtocolError> {
    if !normalized.is_finite() {
        return Err(McuProtocolError::NonFiniteFloat);
    }
    let clamped = normalized.clamp(0.0, 1.0);
    let scaled = (clamped * f64::from(MCU_FADER_MAX_14BIT)).round();
    Ok((scaled as u16).min(MCU_FADER_MAX_14BIT))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuVPotDelta {
    pub channel: u8,
    pub delta: i8,
}

impl McuVPotDelta {
    pub fn new(channel: u8, delta: i8) -> Result<Self, McuProtocolError> {
        ensure_strip_channel(channel)?;
        if delta == 0 || !(-MCU_VPOT_MAX_DELTA..=MCU_VPOT_MAX_DELTA).contains(&delta) {
            return Err(McuProtocolError::InvalidVPotDelta(delta));
        }
        Ok(Self { channel, delta })
    }

    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        ensure_strip_channel(self.channel)?;
        if self.delta == 0 || !(-MCU_VPOT_MAX_DELTA..=MCU_VPOT_MAX_DELTA).contains(&self.delta) {
            return Err(McuProtocolError::InvalidVPotDelta(self.delta));
        }
        let value = if self.delta < 0 {
            0x40 | ((-self.delta) as u8)
        } else {
            self.delta as u8
        };
        Ok([0xB0, 0x10 + self.channel, value])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes.len() > 3 {
            return Err(McuProtocolError::TrailingBytes {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != 0xB0 {
            return Err(McuProtocolError::UnsupportedStatusByte(bytes[0]));
        }
        let cc = ensure_data_byte(bytes[1])?;
        if !(0x10..=0x17).contains(&cc) {
            return Err(McuProtocolError::UnsupportedController(cc));
        }
        let val = ensure_data_byte(bytes[2])?;
        let steps = (val & 0x3F) as i8;
        if steps == 0 {
            return Err(McuProtocolError::InvalidVPotDelta(0));
        }
        let delta = if (val & 0x40) != 0 { -steps } else { steps };
        Ok(Self {
            channel: cc - 0x10,
            delta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuVPotLedMode {
    Single = 0,
    BoostCut = 1,
    Wrap = 2,
    Spread = 3,
}

impl McuVPotLedMode {
    pub fn from_bits(bits: u8) -> Result<Self, McuProtocolError> {
        match bits {
            0 => Ok(Self::Single),
            1 => Ok(Self::BoostCut),
            2 => Ok(Self::Wrap),
            3 => Ok(Self::Spread),
            _ => Err(McuProtocolError::InvalidVPotLedMode(bits)),
        }
    }

    pub fn to_bits(self) -> u8 {
        match self {
            Self::Single => 0,
            Self::BoostCut => 1,
            Self::Wrap => 2,
            Self::Spread => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuVPotLedRing {
    pub channel: u8,
    pub mode: McuVPotLedMode,
    pub position: u8,
    pub center_led: bool,
}

impl McuVPotLedRing {
    pub fn new(
        channel: u8,
        mode: McuVPotLedMode,
        position: u8,
        center_led: bool,
    ) -> Result<Self, McuProtocolError> {
        ensure_strip_channel(channel)?;
        if position > MCU_VPOT_LED_MAX_POSITION {
            return Err(McuProtocolError::InvalidVPotLedPosition(position));
        }
        Ok(Self {
            channel,
            mode,
            position,
            center_led,
        })
    }

    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        ensure_strip_channel(self.channel)?;
        if self.position > MCU_VPOT_LED_MAX_POSITION {
            return Err(McuProtocolError::InvalidVPotLedPosition(self.position));
        }
        let center_bit = if self.center_led { 0x40 } else { 0x00 };
        let mode_bits = self.mode.to_bits() << 4;
        let value = center_bit | mode_bits | (self.position & 0x0F);
        Ok([0xB0, 0x30 + self.channel, value])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes.len() > 3 {
            return Err(McuProtocolError::TrailingBytes {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != 0xB0 {
            return Err(McuProtocolError::UnsupportedStatusByte(bytes[0]));
        }
        let cc = ensure_data_byte(bytes[1])?;
        if !(0x30..=0x37).contains(&cc) {
            return Err(McuProtocolError::UnsupportedController(cc));
        }
        let val = ensure_data_byte(bytes[2])?;
        let center_led = (val & 0x40) != 0;
        let mode = McuVPotLedMode::from_bits((val >> 4) & 0x03)?;
        let position = val & 0x0F;
        if position > MCU_VPOT_LED_MAX_POSITION {
            return Err(McuProtocolError::InvalidVPotLedPosition(position));
        }
        Ok(Self {
            channel: cc - 0x30,
            mode,
            position,
            center_led,
        })
    }

    pub fn segment_mask(self) -> u16 {
        if self.position == 0 || self.position > MCU_VPOT_LED_MAX_POSITION {
            return 0;
        }
        let idx = self.position - 1;
        match self.mode {
            McuVPotLedMode::Single => 1u16 << idx,
            McuVPotLedMode::BoostCut => {
                let center = 5u8;
                let lo = idx.min(center);
                let hi = idx.max(center);
                let mut mask = 0u16;
                for bit in lo..=hi {
                    mask |= 1u16 << bit;
                }
                mask
            }
            McuVPotLedMode::Wrap => {
                let mut mask = 0u16;
                for bit in 0..=idx {
                    mask |= 1u16 << bit;
                }
                mask
            }
            McuVPotLedMode::Spread => {
                let center = 5u8;
                let spread = idx.min(5);
                let lo = center.saturating_sub(spread);
                let hi = (center + spread).min(10);
                let mut mask = 0u16;
                for bit in lo..=hi {
                    mask |= 1u16 << bit;
                }
                mask
            }
        }
    }
}

pub fn sanitize_lcd_ascii(input: &str, width: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width);
    for ch in input.chars().take(width) {
        if ch.is_ascii() {
            let b = ch as u8;
            if (0x20..=0x7E).contains(&b) {
                out.push(b);
            } else {
                out.push(b' ');
            }
        } else {
            out.push(b' ');
        }
    }
    while out.len() < width {
        out.push(b' ');
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuLcdWrite {
    pub offset: u8,
    pub text: String,
}

impl McuLcdWrite {
    pub fn new(offset: u8, text: &str) -> Result<Self, McuProtocolError> {
        let max_len = MCU_LCD_TOTAL_CELLS.saturating_sub(usize::from(offset));
        if usize::from(offset) >= MCU_LCD_TOTAL_CELLS {
            return Err(McuProtocolError::InvalidLcdBounds {
                offset,
                len: text.chars().count(),
            });
        }
        let sanitized_bytes = sanitize_lcd_ascii_trunc(text, max_len);
        let sanitized = String::from_utf8(sanitized_bytes).unwrap_or_default();
        Ok(Self {
            offset,
            text: sanitized,
        })
    }

    pub fn new_padded(offset: u8, text: &str, width: usize) -> Result<Self, McuProtocolError> {
        let end = usize::from(offset)
            .checked_add(width)
            .ok_or(McuProtocolError::InvalidLcdBounds { offset, len: width })?;
        if end > MCU_LCD_TOTAL_CELLS {
            return Err(McuProtocolError::InvalidLcdBounds { offset, len: width });
        }
        let sanitized_bytes = sanitize_lcd_ascii(text, width);
        let sanitized = String::from_utf8(sanitized_bytes).unwrap_or_default();
        Ok(Self {
            offset,
            text: sanitized,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, McuProtocolError> {
        let bytes = self.text.as_bytes();
        let end = usize::from(self.offset).checked_add(bytes.len()).ok_or(
            McuProtocolError::InvalidLcdBounds {
                offset: self.offset,
                len: bytes.len(),
            },
        )?;
        if usize::from(self.offset) >= MCU_LCD_TOTAL_CELLS || end > MCU_LCD_TOTAL_CELLS {
            return Err(McuProtocolError::InvalidLcdBounds {
                offset: self.offset,
                len: bytes.len(),
            });
        }
        let mut frame = Vec::with_capacity(MCU_SYSEX_LCD_HEADER.len() + 2 + bytes.len());
        frame.extend_from_slice(&MCU_SYSEX_LCD_HEADER);
        frame.push(self.offset);
        for &b in bytes {
            if (0x20..=0x7E).contains(&b) {
                frame.push(b);
            } else {
                frame.push(b' ');
            }
        }
        frame.push(MCU_SYSEX_END);
        Ok(frame)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < MCU_SYSEX_LCD_HEADER.len() + 2 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: MCU_SYSEX_LCD_HEADER.len() + 2,
                actual: bytes.len(),
            });
        }
        if !bytes.starts_with(&MCU_SYSEX_LCD_HEADER) || bytes[bytes.len() - 1] != MCU_SYSEX_END {
            return Err(McuProtocolError::InvalidSysExFrame);
        }
        let offset = ensure_data_byte(bytes[MCU_SYSEX_LCD_HEADER.len()])?;
        let payload = &bytes[MCU_SYSEX_LCD_HEADER.len() + 1..bytes.len() - 1];
        let end = usize::from(offset).checked_add(payload.len()).ok_or(
            McuProtocolError::InvalidLcdBounds {
                offset,
                len: payload.len(),
            },
        )?;
        if usize::from(offset) >= MCU_LCD_TOTAL_CELLS || end > MCU_LCD_TOTAL_CELLS {
            return Err(McuProtocolError::InvalidLcdBounds {
                offset,
                len: payload.len(),
            });
        }
        let mut text = String::with_capacity(payload.len());
        for &b in payload {
            let clean = ensure_data_byte(b)?;
            if (0x20..=0x7E).contains(&clean) {
                text.push(clean as char);
            } else {
                text.push(' ');
            }
        }
        Ok(Self { offset, text })
    }
}

fn sanitize_lcd_ascii_trunc(input: &str, max_width: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len().min(max_width));
    for ch in input.chars().take(max_width) {
        if ch.is_ascii() {
            let b = ch as u8;
            if (0x20..=0x7E).contains(&b) {
                out.push(b);
            } else {
                out.push(b' ');
            }
        } else {
            out.push(b' ');
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdDisplay {
    pub top_row: [u8; MCU_LCD_COLUMNS],
    pub bottom_row: [u8; MCU_LCD_COLUMNS],
}

impl Default for McuLcdDisplay {
    fn default() -> Self {
        Self::new_blank()
    }
}

impl McuLcdDisplay {
    pub fn new_blank() -> Self {
        Self {
            top_row: [b' '; MCU_LCD_COLUMNS],
            bottom_row: [b' '; MCU_LCD_COLUMNS],
        }
    }

    pub fn set_row(&mut self, row: u8, text: &str) -> Result<(), McuProtocolError> {
        let sanitized = sanitize_lcd_ascii(text, MCU_LCD_COLUMNS);
        match row {
            0 => {
                self.top_row.copy_from_slice(&sanitized);
                Ok(())
            }
            1 => {
                self.bottom_row.copy_from_slice(&sanitized);
                Ok(())
            }
            _ => Err(McuProtocolError::InvalidLcdRow(row)),
        }
    }

    pub fn set_channel_cell(
        &mut self,
        row: u8,
        channel: u8,
        text: &str,
    ) -> Result<(), McuProtocolError> {
        ensure_strip_channel(channel)?;
        let sanitized = sanitize_lcd_ascii(text, MCU_LCD_CHANNEL_WIDTH);
        let start = usize::from(channel) * MCU_LCD_CHANNEL_WIDTH;
        let end = start + MCU_LCD_CHANNEL_WIDTH;
        match row {
            0 => {
                self.top_row[start..end].copy_from_slice(&sanitized);
                Ok(())
            }
            1 => {
                self.bottom_row[start..end].copy_from_slice(&sanitized);
                Ok(())
            }
            _ => Err(McuProtocolError::InvalidLcdRow(row)),
        }
    }

    pub fn apply_write(&mut self, write: &McuLcdWrite) -> Result<(), McuProtocolError> {
        let bytes = write.text.as_bytes();
        let start = usize::from(write.offset);
        let end = start
            .checked_add(bytes.len())
            .ok_or(McuProtocolError::InvalidLcdBounds {
                offset: write.offset,
                len: bytes.len(),
            })?;
        if start >= MCU_LCD_TOTAL_CELLS || end > MCU_LCD_TOTAL_CELLS {
            return Err(McuProtocolError::InvalidLcdBounds {
                offset: write.offset,
                len: bytes.len(),
            });
        }
        for (idx, &b) in bytes.iter().enumerate() {
            let cell = start + idx;
            let clean = if (0x20..=0x7E).contains(&b) { b } else { b' ' };
            if cell < MCU_LCD_COLUMNS {
                self.top_row[cell] = clean;
            } else {
                self.bottom_row[cell - MCU_LCD_COLUMNS] = clean;
            }
        }
        Ok(())
    }

    pub fn row_str(&self, row: u8) -> Result<String, McuProtocolError> {
        let slice = match row {
            0 => &self.top_row,
            1 => &self.bottom_row,
            _ => return Err(McuProtocolError::InvalidLcdRow(row)),
        };
        Ok(String::from_utf8_lossy(slice).into_owned())
    }

    pub fn encode_row_sysex(&self, row: u8) -> Result<Vec<u8>, McuProtocolError> {
        let (offset, text) = match row {
            0 => (0u8, String::from_utf8_lossy(&self.top_row).into_owned()),
            1 => (
                MCU_LCD_COLUMNS as u8,
                String::from_utf8_lossy(&self.bottom_row).into_owned(),
            ),
            _ => return Err(McuProtocolError::InvalidLcdRow(row)),
        };
        McuLcdWrite { offset, text }.encode()
    }

    pub fn encode_full_sysex(&self) -> Result<Vec<u8>, McuProtocolError> {
        let mut combined = String::with_capacity(MCU_LCD_TOTAL_CELLS);
        combined.push_str(&String::from_utf8_lossy(&self.top_row));
        combined.push_str(&String::from_utf8_lossy(&self.bottom_row));
        McuLcdWrite {
            offset: 0,
            text: combined,
        }
        .encode()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuTransportButton {
    Marker,
    Nudge,
    Cycle,
    Drop,
    Replace,
    Click,
    SoloGlobal,
    Rewind,
    FastForward,
    Stop,
    Play,
    Record,
}

impl McuTransportButton {
    pub fn note_number(self) -> u8 {
        match self {
            Self::Marker => 0x54,
            Self::Nudge => 0x55,
            Self::Cycle => 0x56,
            Self::Drop => 0x57,
            Self::Replace => 0x58,
            Self::Click => 0x59,
            Self::SoloGlobal => 0x5A,
            Self::Rewind => 0x5B,
            Self::FastForward => 0x5C,
            Self::Stop => 0x5D,
            Self::Play => 0x5E,
            Self::Record => 0x5F,
        }
    }

    pub fn from_note_number(note: u8) -> Option<Self> {
        match note {
            0x54 => Some(Self::Marker),
            0x55 => Some(Self::Nudge),
            0x56 => Some(Self::Cycle),
            0x57 => Some(Self::Drop),
            0x58 => Some(Self::Replace),
            0x59 => Some(Self::Click),
            0x5A => Some(Self::SoloGlobal),
            0x5B => Some(Self::Rewind),
            0x5C => Some(Self::FastForward),
            0x5D => Some(Self::Stop),
            0x5E => Some(Self::Play),
            0x5F => Some(Self::Record),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuChannelButtonKind {
    RecArm,
    Solo,
    Mute,
    Select,
    VPotPress,
    FaderTouch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuButton {
    Channel {
        channel: u8,
        kind: McuChannelButtonKind,
    },
    MasterFaderTouch,
    BankLeft,
    BankRight,
    ChannelLeft,
    ChannelRight,
    Transport(McuTransportButton),
}

impl McuButton {
    pub fn note_number(self) -> Result<u8, McuProtocolError> {
        match self {
            Self::Channel { channel, kind } => {
                ensure_strip_channel(channel)?;
                let base = match kind {
                    McuChannelButtonKind::RecArm => 0x00,
                    McuChannelButtonKind::Solo => 0x08,
                    McuChannelButtonKind::Mute => 0x10,
                    McuChannelButtonKind::Select => 0x18,
                    McuChannelButtonKind::VPotPress => 0x20,
                    McuChannelButtonKind::FaderTouch => 0x68,
                };
                Ok(base + channel)
            }
            Self::MasterFaderTouch => Ok(0x70),
            Self::BankLeft => Ok(0x2E),
            Self::BankRight => Ok(0x2F),
            Self::ChannelLeft => Ok(0x30),
            Self::ChannelRight => Ok(0x31),
            Self::Transport(btn) => Ok(btn.note_number()),
        }
    }

    pub fn from_note_number(note: u8) -> Result<Self, McuProtocolError> {
        match note {
            0x00..=0x07 => Ok(Self::Channel {
                channel: note,
                kind: McuChannelButtonKind::RecArm,
            }),
            0x08..=0x0F => Ok(Self::Channel {
                channel: note - 0x08,
                kind: McuChannelButtonKind::Solo,
            }),
            0x10..=0x17 => Ok(Self::Channel {
                channel: note - 0x10,
                kind: McuChannelButtonKind::Mute,
            }),
            0x18..=0x1F => Ok(Self::Channel {
                channel: note - 0x18,
                kind: McuChannelButtonKind::Select,
            }),
            0x20..=0x27 => Ok(Self::Channel {
                channel: note - 0x20,
                kind: McuChannelButtonKind::VPotPress,
            }),
            0x2E => Ok(Self::BankLeft),
            0x2F => Ok(Self::BankRight),
            0x30 => Ok(Self::ChannelLeft),
            0x31 => Ok(Self::ChannelRight),
            0x68..=0x6F => Ok(Self::Channel {
                channel: note - 0x68,
                kind: McuChannelButtonKind::FaderTouch,
            }),
            0x70 => Ok(Self::MasterFaderTouch),
            other => McuTransportButton::from_note_number(other)
                .map(Self::Transport)
                .ok_or(McuProtocolError::UnsupportedNoteNumber(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum McuLedState {
    Off,
    Blink,
    On,
}

impl McuLedState {
    pub fn to_velocity(self) -> u8 {
        match self {
            Self::Off => 0x00,
            Self::Blink => 0x01,
            Self::On => 0x7F,
        }
    }

    pub fn from_velocity(velocity: u8) -> Result<Self, McuProtocolError> {
        match velocity {
            0x00 => Ok(Self::Off),
            0x01 => Ok(Self::Blink),
            0x7F => Ok(Self::On),
            _ => Err(McuProtocolError::InvalidLedVelocity(velocity)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuLedMessage {
    pub button: McuButton,
    pub state: McuLedState,
}

impl McuLedMessage {
    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        let note = self.button.note_number()?;
        Ok([0x90, note, self.state.to_velocity()])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes.len() > 3 {
            return Err(McuProtocolError::TrailingBytes {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != 0x90 {
            return Err(McuProtocolError::UnsupportedStatusByte(bytes[0]));
        }
        let note = ensure_data_byte(bytes[1])?;
        let vel = ensure_data_byte(bytes[2])?;
        let button = McuButton::from_note_number(note)?;
        let state = McuLedState::from_velocity(vel)?;
        Ok(Self { button, state })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuButtonEvent {
    pub button: McuButton,
    pub pressed: bool,
}

impl McuButtonEvent {
    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        let state = if self.pressed {
            McuLedState::On
        } else {
            McuLedState::Off
        };
        McuLedMessage {
            button: self.button,
            state,
        }
        .encode()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        let msg = McuLedMessage::decode(bytes)?;
        match msg.state {
            McuLedState::On => Ok(Self {
                button: msg.button,
                pressed: true,
            }),
            McuLedState::Off => Ok(Self {
                button: msg.button,
                pressed: false,
            }),
            McuLedState::Blink => Err(McuProtocolError::InvalidLedVelocity(0x01)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuTimecodeDigit {
    pub index: u8,
    pub character: char,
    pub dot: bool,
}

impl McuTimecodeDigit {
    pub fn new(index: u8, character: char, dot: bool) -> Result<Self, McuProtocolError> {
        if usize::from(index) >= MCU_TIMECODE_DIGITS {
            return Err(McuProtocolError::InvalidTimecodeDigitIndex(index));
        }
        let _ = encode_timecode_char(character)?;
        Ok(Self {
            index,
            character,
            dot,
        })
    }

    pub fn encode(self) -> Result<[u8; 3], McuProtocolError> {
        if usize::from(self.index) >= MCU_TIMECODE_DIGITS {
            return Err(McuProtocolError::InvalidTimecodeDigitIndex(self.index));
        }
        let code = encode_timecode_char(self.character)?;
        let val = if self.dot { code | 0x40 } else { code };
        Ok([0xB0, 0x40 + self.index, val])
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuProtocolError> {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes.len() > 3 {
            return Err(McuProtocolError::TrailingBytes {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != 0xB0 {
            return Err(McuProtocolError::UnsupportedStatusByte(bytes[0]));
        }
        let cc = ensure_data_byte(bytes[1])?;
        if !(0x40..=0x49).contains(&cc) {
            return Err(McuProtocolError::UnsupportedController(cc));
        }
        let val = ensure_data_byte(bytes[2])?;
        let dot = (val & 0x40) != 0;
        let character = decode_timecode_char(val & 0x3F);
        Ok(Self {
            index: cc - 0x40,
            character,
            dot,
        })
    }
}

fn encode_timecode_char(ch: char) -> Result<u8, McuProtocolError> {
    if !ch.is_ascii() {
        return Err(McuProtocolError::UnsupportedTimecodeChar(ch));
    }
    let b = ch as u8;
    if (0x20..=0x3F).contains(&b) {
        Ok(b)
    } else if (0x40..=0x5F).contains(&b) {
        Ok(b - 0x40)
    } else {
        Err(McuProtocolError::UnsupportedTimecodeChar(ch))
    }
}

fn decode_timecode_char(code: u8) -> char {
    let masked = code & 0x3F;
    if masked < 0x20 {
        (masked + 0x40) as char
    } else {
        masked as char
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuTimecodeCell {
    pub character: char,
    pub dot: bool,
}

impl Default for McuTimecodeCell {
    fn default() -> Self {
        Self {
            character: ' ',
            dot: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct McuTimecodeDisplay {
    pub digits: [McuTimecodeCell; MCU_TIMECODE_DIGITS],
}

impl McuTimecodeDisplay {
    pub fn from_left_to_right(text: &str, dot_mask_ltr: u16) -> Result<Self, McuProtocolError> {
        let mut display = Self::default();
        let chars: Vec<char> = text.chars().collect();
        if chars.len() > MCU_TIMECODE_DIGITS {
            return Err(McuProtocolError::InvalidTimecodeDigitIndex(
                chars.len().min(usize::from(u8::MAX)) as u8,
            ));
        }
        let pad = MCU_TIMECODE_DIGITS - chars.len();
        for (ltr_idx, &ch) in chars.iter().enumerate() {
            let _ = encode_timecode_char(ch)?;
            let pos_ltr = pad + ltr_idx;
            let rtl_idx = (MCU_TIMECODE_DIGITS - 1) - pos_ltr;
            let dot = ((dot_mask_ltr >> pos_ltr) & 1) != 0;
            display.digits[rtl_idx] = McuTimecodeCell { character: ch, dot };
        }
        Ok(display)
    }

    pub fn apply_digit(&mut self, digit: McuTimecodeDigit) -> Result<(), McuProtocolError> {
        let idx = usize::from(digit.index);
        if idx >= MCU_TIMECODE_DIGITS {
            return Err(McuProtocolError::InvalidTimecodeDigitIndex(digit.index));
        }
        self.digits[idx] = McuTimecodeCell {
            character: digit.character,
            dot: digit.dot,
        };
        Ok(())
    }

    pub fn to_left_to_right_string(&self) -> String {
        let mut out = String::with_capacity(MCU_TIMECODE_DIGITS);
        for idx in (0..MCU_TIMECODE_DIGITS).rev() {
            out.push(self.digits[idx].character);
        }
        out
    }

    pub fn encode_messages(&self) -> Result<Vec<[u8; 3]>, McuProtocolError> {
        let mut out = Vec::with_capacity(MCU_TIMECODE_DIGITS);
        for (idx, cell) in self.digits.iter().enumerate() {
            let digit = McuTimecodeDigit::new(idx as u8, cell.character, cell.dot)?;
            out.push(digit.encode()?);
        }
        Ok(out)
    }

    pub fn encode_stream(&self) -> Result<Vec<u8>, McuProtocolError> {
        let mut bytes = Vec::with_capacity(MCU_TIMECODE_DIGITS * 3);
        for msg in self.encode_messages()? {
            bytes.extend_from_slice(&msg);
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum McuMessage {
    Fader(McuFaderMessage),
    VPotDelta(McuVPotDelta),
    VPotLedRing(McuVPotLedRing),
    LcdWrite(McuLcdWrite),
    Led(McuLedMessage),
    TimecodeDigit(McuTimecodeDigit),
}

pub fn encode_mcu_message(message: &McuMessage) -> Result<Vec<u8>, McuProtocolError> {
    match message {
        McuMessage::Fader(m) => Ok(m.encode()?.to_vec()),
        McuMessage::VPotDelta(m) => Ok(m.encode()?.to_vec()),
        McuMessage::VPotLedRing(m) => Ok(m.encode()?.to_vec()),
        McuMessage::LcdWrite(m) => m.encode(),
        McuMessage::Led(m) => Ok(m.encode()?.to_vec()),
        McuMessage::TimecodeDigit(m) => Ok(m.encode()?.to_vec()),
    }
}

pub fn decode_mcu_message(bytes: &[u8]) -> Result<McuMessage, McuProtocolError> {
    let Some(&status) = bytes.first() else {
        return Err(McuProtocolError::EmptyMessage);
    };
    if status == 0xF0 {
        return McuLcdWrite::decode(bytes).map(McuMessage::LcdWrite);
    }
    if (status & 0xF0) == 0xE0 {
        return McuFaderMessage::decode(bytes).map(McuMessage::Fader);
    }
    if status == 0x90 {
        return McuLedMessage::decode(bytes).map(McuMessage::Led);
    }
    if status == 0xB0 {
        if bytes.len() < 3 {
            return Err(McuProtocolError::TruncatedMessage {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let cc = ensure_data_byte(bytes[1])?;
        return match cc {
            0x10..=0x17 => McuVPotDelta::decode(bytes).map(McuMessage::VPotDelta),
            0x30..=0x37 => McuVPotLedRing::decode(bytes).map(McuMessage::VPotLedRing),
            0x40..=0x49 => McuTimecodeDigit::decode(bytes).map(McuMessage::TimecodeDigit),
            _ => Err(McuProtocolError::UnsupportedController(cc)),
        };
    }
    Err(McuProtocolError::UnsupportedStatusByte(status))
}

pub fn decode_mcu_stream(bytes: &[u8]) -> Result<Vec<McuMessage>, McuProtocolError> {
    let mut messages = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let status = bytes[cursor];
        if status == 0xF0 {
            let rel_end = bytes[cursor..]
                .iter()
                .position(|&b| b == MCU_SYSEX_END)
                .ok_or(McuProtocolError::InvalidSysExFrame)?;
            let end = cursor + rel_end + 1;
            messages.push(decode_mcu_message(&bytes[cursor..end])?);
            cursor = end;
        } else {
            let end = cursor
                .checked_add(3)
                .ok_or(McuProtocolError::TruncatedMessage {
                    expected: 3,
                    actual: bytes.len() - cursor,
                })?;
            if end > bytes.len() {
                return Err(McuProtocolError::TruncatedMessage {
                    expected: 3,
                    actual: bytes.len() - cursor,
                });
            }
            messages.push(decode_mcu_message(&bytes[cursor..end])?);
            cursor = end;
        }
    }
    Ok(messages)
}

fn ensure_strip_channel(channel: u8) -> Result<(), McuProtocolError> {
    if usize::from(channel) < MCU_CHANNEL_COUNT {
        Ok(())
    } else {
        Err(McuProtocolError::InvalidChannel {
            channel,
            max: (MCU_CHANNEL_COUNT - 1) as u8,
        })
    }
}

fn ensure_data_byte(byte: u8) -> Result<u8, McuProtocolError> {
    if byte <= 0x7F {
        Ok(byte)
    } else {
        Err(McuProtocolError::InvalidMidiDataByte(byte))
    }
}
