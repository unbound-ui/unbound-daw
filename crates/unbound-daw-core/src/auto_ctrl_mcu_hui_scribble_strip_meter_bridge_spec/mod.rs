use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

fn max_bank_strips() -> usize {
    32
}

fn default_bank_size() -> usize {
    8
}

fn mcu_row_width() -> usize {
    56
}

fn mcu_cell_width() -> usize {
    7
}

fn hui_cell_width() -> usize {
    4
}

fn mcu_meter_max_segment() -> u8 {
    12
}

fn mcu_overload_set() -> u8 {
    0x0E
}

fn mcu_overload_clear() -> u8 {
    0x0F
}

fn sysex_start() -> u8 {
    0xF0
}

fn sysex_end() -> u8 {
    0xF7
}

fn mackie_vendor_id() -> [u8; 3] {
    [0x00, 0x00, 0x66]
}

fn mcu_main_device_id() -> u8 {
    0x14
}

fn mcu_extender_device_id() -> u8 {
    0x15
}

fn hui_device_id() -> u8 {
    0x05
}

fn mcu_lcd_opcode() -> u8 {
    0x12
}

fn mcu_color_opcode() -> u8 {
    0x72
}

fn hui_scribble_opcode() -> u8 {
    0x10
}

fn hui_zone_prefix() -> u8 {
    0x00
}

fn mcu_meter_status() -> u8 {
    0xD0
}

fn hui_meter_status() -> u8 {
    0xA0
}

fn fnv1a_offset_basis() -> u64 {
    0xCBF2_9CE4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0100_0000_01B3
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScribbleBridgeError {
    InvalidBankSize { size: usize, max: usize },
    InvalidExtenderCount { count: usize, max: usize },
    StripIndexOutOfRange { index: usize, bank_size: usize },
    StripCountMismatch { expected: usize, actual: usize },
    InvalidDeviceId { device_id: u8 },
    InvalidRowOffset { offset: u8, max: u8 },
    InvalidColorCode { code: u8 },
    InvalidMeterSegment { segment: u8 },
    InvalidMeterDb { db_text: String },
    InvalidBudget { field: String, value: usize },
    MalformedSysEx { reason: String },
    InvalidMidiStatus { status: u8 },
    NonSevenBitByte { value: u8, position: usize },
    InvalidPayloadLength { expected: usize, actual: usize },
    DuplicateTrackId { track_id: u32 },
    UnknownTrackId { track_id: u32 },
    InvalidConfig { reason: String },
}

impl fmt::Display for ScribbleBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBankSize { size, max } => {
                write!(f, "通道组大小无效：当前为 {size}，允许范围为 1..={max}")
            }
            Self::InvalidExtenderCount { count, max } => {
                write!(f, "扩展单元数量无效：当前为 {count}，允许范围为 0..={max}")
            }
            Self::StripIndexOutOfRange { index, bank_size } => {
                write!(
                    f,
                    "字符条索引越界：索引 {index} 超出当前通道组容量 {bank_size}"
                )
            }
            Self::StripCountMismatch { expected, actual } => {
                write!(f, "字符条数量不匹配：预期 {expected}，实际收到 {actual}")
            }
            Self::InvalidDeviceId { device_id } => {
                write!(f, "控台设备编号无效：0x{device_id:02X}")
            }
            Self::InvalidRowOffset { offset, max } => {
                write!(f, "LCD 行偏移越界：当前为 {offset}，最大允许 {max}")
            }
            Self::InvalidColorCode { code } => {
                write!(f, "字符条颜色编码无效：{code}，仅支持 0..=7")
            }
            Self::InvalidMeterSegment { segment } => {
                write!(f, "电平表段位值无效：{segment}")
            }
            Self::InvalidMeterDb { db_text } => {
                write!(f, "电平分贝数值非法：{db_text}")
            }
            Self::InvalidBudget { field, value } => {
                write!(f, "调度预算参数非法：{field} = {value}")
            }
            Self::MalformedSysEx { reason } => {
                write!(f, "SysEx 报文格式错误：{reason}")
            }
            Self::InvalidMidiStatus { status } => {
                write!(f, "MIDI 状态字节无效：0x{status:02X}")
            }
            Self::NonSevenBitByte { value, position } => {
                write!(f, "报文第 {position} 字节超出 7 位安全范围：0x{value:02X}")
            }
            Self::InvalidPayloadLength { expected, actual } => {
                write!(
                    f,
                    "报文载荷长度不匹配：预期 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "检测到重复轨道编号：{track_id}")
            }
            Self::UnknownTrackId { track_id } => {
                write!(f, "未找到指定轨道编号：{track_id}")
            }
            Self::InvalidConfig { reason } => {
                write!(f, "协议桥接配置无效：{reason}")
            }
        }
    }
}

impl Error for ScribbleBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceProtocol {
    Mcu,
    McuXtender,
    Hui,
    McuRgbExt,
}

impl SurfaceProtocol {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mcu => "Mackie 控制通用协议 (MCU)",
            Self::McuXtender => "Mackie 扩展推子单元 (MCU XT)",
            Self::Hui => "Digidesign/Mackie HUI 协议",
            Self::McuRgbExt => "MCU 彩色字符条扩展协议",
        }
    }

    pub fn default_device_id(self) -> u8 {
        match self {
            Self::Mcu | Self::McuRgbExt => mcu_main_device_id(),
            Self::McuXtender => mcu_extender_device_id(),
            Self::Hui => hui_device_id(),
        }
    }

    pub fn cell_width(self) -> usize {
        match self {
            Self::Hui => hui_cell_width(),
            Self::Mcu | Self::McuXtender | Self::McuRgbExt => mcu_cell_width(),
        }
    }

    pub fn supports_color(self) -> bool {
        matches!(self, Self::McuRgbExt)
    }

    pub fn supports_dual_row(self) -> bool {
        !matches!(self, Self::Hui)
    }

    pub fn is_mcu_family(self) -> bool {
        matches!(self, Self::Mcu | Self::McuXtender | Self::McuRgbExt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StripColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
}

impl StripColor {
    pub fn to_code(self) -> u8 {
        match self {
            Self::Black => 0,
            Self::Red => 1,
            Self::Green => 2,
            Self::Yellow => 3,
            Self::Blue => 4,
            Self::Magenta => 5,
            Self::Cyan => 6,
            Self::White => 7,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, ScribbleBridgeError> {
        match code {
            0 => Ok(Self::Black),
            1 => Ok(Self::Red),
            2 => Ok(Self::Green),
            3 => Ok(Self::Yellow),
            4 => Ok(Self::Blue),
            5 => Ok(Self::Magenta),
            6 => Ok(Self::Cyan),
            7 => Ok(Self::White),
            _ => Err(ScribbleBridgeError::InvalidColorCode { code }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Black => "熄灭黑",
            Self::Red => "警示红",
            Self::Green => "信号绿",
            Self::Yellow => "琥珀黄",
            Self::Blue => "群组蓝",
            Self::Magenta => "总线品红",
            Self::Cyan => "效果青",
            Self::White => "标准白",
        }
    }

    pub fn from_track_role_hint(role_hint: &str) -> Self {
        let lower = role_hint.to_ascii_lowercase();
        if lower.contains("vox") || lower.contains("vocal") {
            Self::Yellow
        } else if lower.contains("drum") || lower.contains("kick") || lower.contains("snare") {
            Self::Red
        } else if lower.contains("bass") {
            Self::Magenta
        } else if lower.contains("gtr") || lower.contains("guitar") {
            Self::Green
        } else if lower.contains("key") || lower.contains("piano") || lower.contains("synth") {
            Self::Cyan
        } else if lower.contains("bus") || lower.contains("master") || lower.contains("vca") {
            Self::Blue
        } else {
            Self::White
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRowMode {
    TrackName,
    ParameterName,
    ParameterValue,
    PanReadout,
    SendLevel,
    DbReadout,
    AutomationBadge,
    Blank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationState {
    Off,
    Read,
    Touch,
    Latch,
    Write,
}

impl AutomationState {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Read => "RD",
            Self::Touch => "TR",
            Self::Latch => "LT",
            Self::Write => "WR",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Read => "读取",
            Self::Touch => "触碰",
            Self::Latch => "锁定",
            Self::Write => "写入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadLatchMode {
    AutoClear,
    ManualReset,
    TimedHoldFrames(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlSurfaceProfile {
    pub protocol: SurfaceProtocol,
    pub device_id: u8,
    pub bank_size: usize,
    pub extender_count: usize,
    pub meter_orientation: MeterOrientation,
    pub enable_color_sysex: bool,
    pub strip_gap_space: bool,
}

impl ControlSurfaceProfile {
    pub fn new(
        protocol: SurfaceProtocol,
        bank_size: usize,
        extender_count: usize,
    ) -> Result<Self, ScribbleBridgeError> {
        if bank_size == 0 || bank_size > max_bank_strips() {
            return Err(ScribbleBridgeError::InvalidBankSize {
                size: bank_size,
                max: max_bank_strips(),
            });
        }
        if extender_count > 3 {
            return Err(ScribbleBridgeError::InvalidExtenderCount {
                count: extender_count,
                max: 3,
            });
        }
        Ok(Self {
            protocol,
            device_id: protocol.default_device_id(),
            bank_size,
            extender_count,
            meter_orientation: MeterOrientation::Vertical,
            enable_color_sysex: protocol.supports_color(),
            strip_gap_space: protocol.is_mcu_family(),
        })
    }

    pub fn mcu_default() -> Self {
        Self {
            protocol: SurfaceProtocol::Mcu,
            device_id: mcu_main_device_id(),
            bank_size: default_bank_size(),
            extender_count: 0,
            meter_orientation: MeterOrientation::Vertical,
            enable_color_sysex: false,
            strip_gap_space: true,
        }
    }

    pub fn mcu_rgb_default() -> Self {
        Self {
            protocol: SurfaceProtocol::McuRgbExt,
            device_id: mcu_main_device_id(),
            bank_size: default_bank_size(),
            extender_count: 0,
            meter_orientation: MeterOrientation::Vertical,
            enable_color_sysex: true,
            strip_gap_space: true,
        }
    }

    pub fn hui_default() -> Self {
        Self {
            protocol: SurfaceProtocol::Hui,
            device_id: hui_device_id(),
            bank_size: default_bank_size(),
            extender_count: 0,
            meter_orientation: MeterOrientation::Vertical,
            enable_color_sysex: false,
            strip_gap_space: false,
        }
    }

    pub fn total_visible_strips(&self) -> usize {
        self.bank_size
            .saturating_mul(self.extender_count.saturating_add(1))
    }

    pub fn row_byte_width(&self) -> usize {
        let cell_w = self.protocol.cell_width();
        let raw = self.bank_size.saturating_mul(cell_w);
        if self.protocol.is_mcu_family() && self.bank_size == default_bank_size() {
            mcu_row_width()
        } else {
            raw
        }
    }

    pub fn with_device_id(mut self, device_id: u8) -> Result<Self, ScribbleBridgeError> {
        if device_id > 0x7F {
            return Err(ScribbleBridgeError::InvalidDeviceId { device_id });
        }
        self.device_id = device_id;
        Ok(self)
    }

    pub fn with_extenders(mut self, count: usize) -> Result<Self, ScribbleBridgeError> {
        if count > 3 {
            return Err(ScribbleBridgeError::InvalidExtenderCount { count, max: 3 });
        }
        self.extender_count = count;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripCell {
    pub upper: String,
    pub lower: String,
    pub color: StripColor,
    pub inverted: bool,
    pub selected: bool,
    pub upper_align: TextAlign,
    pub lower_align: TextAlign,
    pub revision: u64,
}

impl StripCell {
    pub fn blank() -> Self {
        Self {
            upper: String::new(),
            lower: String::new(),
            color: StripColor::Black,
            inverted: false,
            selected: false,
            upper_align: TextAlign::Left,
            lower_align: TextAlign::Center,
            revision: 0,
        }
    }

    pub fn new(upper: &str, lower: &str, color: StripColor) -> Self {
        Self {
            upper: upper.to_string(),
            lower: lower.to_string(),
            color,
            inverted: false,
            selected: false,
            upper_align: TextAlign::Left,
            lower_align: TextAlign::Center,
            revision: 1,
        }
    }

    pub fn with_selection(mut self, selected: bool, inverted: bool) -> Self {
        self.selected = selected;
        self.inverted = inverted;
        self
    }

    pub fn with_align(mut self, upper_align: TextAlign, lower_align: TextAlign) -> Self {
        self.upper_align = upper_align;
        self.lower_align = lower_align;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackChannelBinding {
    pub track_id: u32,
    pub name: String,
    pub param_name: String,
    pub param_value: String,
    pub db_readout: String,
    pub pan_readout: String,
    pub send_readout: String,
    pub color: StripColor,
    pub selected: bool,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub automation: AutomationState,
}

impl TrackChannelBinding {
    pub fn new(track_id: u32, name: &str) -> Self {
        let color = StripColor::from_track_role_hint(name);
        Self {
            track_id,
            name: name.to_string(),
            param_name: "VOL".to_string(),
            param_value: "0.0dB".to_string(),
            db_readout: "0.0dB".to_string(),
            pan_readout: "C".to_string(),
            send_readout: "-inf".to_string(),
            color,
            selected: false,
            muted: false,
            soloed: false,
            armed: false,
            automation: AutomationState::Read,
        }
    }
}

pub fn sanitize_ascii_printable(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii() {
            let code = ch as u8;
            if (0x20..=0x7E).contains(&code) {
                out.push(ch);
            } else if ch == '\t' || ch == '\n' || ch == '\r' {
                out.push(' ');
            } else {
                out.push('?');
            }
        } else {
            let mapped = fold_non_ascii_char(ch);
            out.push_str(mapped);
        }
    }
    out
}

fn fold_non_ascii_char(ch: char) -> &'static str {
    match ch {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => "O",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o",
        'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'Ñ' => "N",
        'ñ' => "n",
        'Ç' => "C",
        'ç' => "c",
        '–' | '—' | '−' => "-",
        '∞' => "inf",
        '°' => "d",
        '·' | '•' => ".",
        ' ' => " ",
        '人' | '声' => "V",
        '主' => "M",
        '鼓' => "D",
        '贝' | '斯' => "B",
        '吉' | '他' => "G",
        '键' | '盘' | '钢' | '琴' => "K",
        '合' | '成' => "S",
        '弦' | '乐' => "St",
        '混' | '响' => "Rv",
        '延' | '迟' => "Dl",
        '母' | '带' => "Ms",
        '总' | '线' => "Bs",
        _ => "?",
    }
}

fn is_ascii_vowel(ch: char) -> bool {
    matches!(
        ch,
        'a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U'
    )
}

pub fn abbreviate_label(input: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    let clean = sanitize_ascii_printable(input.trim());
    if clean.len() <= max_width {
        return clean;
    }

    let mut suffix_digits = String::new();
    let mut prefix_len = clean.len();
    for (idx, ch) in clean.char_indices().rev() {
        if ch.is_ascii_digit() {
            prefix_len = idx;
        } else {
            break;
        }
    }
    if prefix_len > 0 && prefix_len < clean.len() {
        suffix_digits.push_str(&clean[prefix_len..]);
    }

    let base = &clean[..prefix_len];
    let mut compacted = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch != ' ' && ch != '_' && ch != '-' && ch != '.' && ch != '/' {
            compacted.push(ch);
        }
    }
    if compacted.len().saturating_add(suffix_digits.len()) <= max_width {
        let mut combined = compacted;
        combined.push_str(&suffix_digits);
        return combined;
    }

    let mut devoweled = String::with_capacity(compacted.len());
    for (idx, ch) in compacted.chars().enumerate() {
        if idx == 0 || !is_ascii_vowel(ch) {
            devoweled.push(ch);
        }
    }

    let target_base = max_width.saturating_sub(suffix_digits.len());
    let mut final_out = String::with_capacity(max_width);
    if target_base == 0 {
        let skip = suffix_digits.len().saturating_sub(max_width);
        final_out.push_str(&suffix_digits[skip..]);
        return final_out;
    }

    for ch in devoweled.chars().take(target_base) {
        final_out.push(ch);
    }
    final_out.push_str(&suffix_digits);
    if final_out.len() > max_width {
        final_out.truncate(max_width);
    }
    final_out
}

pub fn format_cell_bytes(text: &str, width: usize, align: TextAlign, gap_space: bool) -> Vec<u8> {
    if width == 0 {
        return Vec::new();
    }
    let inner_width = if gap_space && width > 1 {
        width - 1
    } else {
        width
    };
    let fitted = abbreviate_label(text, inner_width);
    let bytes = fitted.as_bytes();
    let pad_total = inner_width.saturating_sub(bytes.len());
    let (left_pad, right_pad) = match align {
        TextAlign::Left => (0, pad_total),
        TextAlign::Right => (pad_total, 0),
        TextAlign::Center => {
            let left = pad_total / 2;
            (left, pad_total - left)
        }
    };
    let mut out = Vec::with_capacity(width);
    out.resize(left_pad, b' ');
    out.extend_from_slice(bytes);
    out.resize(out.len().saturating_add(right_pad), b' ');
    if out.len() < width {
        out.resize(width, b' ');
    }
    out.truncate(width);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScribbleBankFrame {
    pub protocol: SurfaceProtocol,
    pub upper_row: Vec<u8>,
    pub lower_row: Vec<u8>,
    pub colors: Vec<u8>,
    pub row_width: usize,
    pub cell_width: usize,
    pub revision: u64,
}

impl ScribbleBankFrame {
    pub fn empty(profile: &ControlSurfaceProfile, revision: u64) -> Self {
        let row_width = profile.row_byte_width();
        Self {
            protocol: profile.protocol,
            upper_row: vec![b' '; row_width],
            lower_row: vec![b' '; row_width],
            colors: vec![StripColor::Black.to_code(); profile.bank_size],
            row_width,
            cell_width: profile.protocol.cell_width(),
            revision,
        }
    }

    pub fn render_cells(
        profile: &ControlSurfaceProfile,
        cells: &[StripCell],
        revision: u64,
    ) -> Result<Self, ScribbleBridgeError> {
        if cells.len() != profile.bank_size {
            return Err(ScribbleBridgeError::StripCountMismatch {
                expected: profile.bank_size,
                actual: cells.len(),
            });
        }
        let mut frame = Self::empty(profile, revision);
        let cw = frame.cell_width;
        for (idx, cell) in cells.iter().enumerate() {
            let start = idx.saturating_mul(cw);
            let upper =
                format_cell_bytes(&cell.upper, cw, cell.upper_align, profile.strip_gap_space);
            let lower =
                format_cell_bytes(&cell.lower, cw, cell.lower_align, profile.strip_gap_space);
            for (offset, b) in upper.into_iter().enumerate() {
                if let Some(slot) = frame.upper_row.get_mut(start + offset) {
                    *slot = b;
                }
            }
            for (offset, b) in lower.into_iter().enumerate() {
                if let Some(slot) = frame.lower_row.get_mut(start + offset) {
                    *slot = b;
                }
            }
            if let Some(color_slot) = frame.colors.get_mut(idx) {
                *color_slot = cell.color.to_code();
            }
        }
        Ok(frame)
    }

    pub fn cell_upper_str(&self, index: usize) -> Result<String, ScribbleBridgeError> {
        let start = index.saturating_mul(self.cell_width);
        let end = start.saturating_add(self.cell_width);
        let Some(slice) = self.upper_row.get(start..end) else {
            return Err(ScribbleBridgeError::StripIndexOutOfRange {
                index,
                bank_size: self.colors.len(),
            });
        };
        Ok(String::from_utf8_lossy(slice).into_owned())
    }

    pub fn cell_lower_str(&self, index: usize) -> Result<String, ScribbleBridgeError> {
        let start = index.saturating_mul(self.cell_width);
        let end = start.saturating_add(self.cell_width);
        let Some(slice) = self.lower_row.get(start..end) else {
            return Err(ScribbleBridgeError::StripIndexOutOfRange {
                index,
                bank_size: self.colors.len(),
            });
        };
        Ok(String::from_utf8_lossy(slice).into_owned())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_offset_basis();
        for b in &self.upper_row {
            h ^= *b as u64;
            h = h.wrapping_mul(fnv1a_prime());
        }
        h ^= 0x1F;
        h = h.wrapping_mul(fnv1a_prime());
        for b in &self.lower_row {
            h ^= *b as u64;
            h = h.wrapping_mul(fnv1a_prime());
        }
        h ^= 0x2F;
        h = h.wrapping_mul(fnv1a_prime());
        for c in &self.colors {
            h ^= *c as u64;
            h = h.wrapping_mul(fnv1a_prime());
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowDiffSpan {
    pub row_index: u8,
    pub offset: u8,
    pub data: Vec<u8>,
}

pub fn compute_row_diff_spans(prev: &[u8], next: &[u8], row_index: u8) -> Vec<RowDiffSpan> {
    let mut spans = Vec::new();
    let len = prev.len().min(next.len());
    let mut idx = 0;
    while idx < len {
        if prev[idx] == next[idx] {
            idx += 1;
            continue;
        }
        let start = idx;
        while idx < len
            && (prev[idx] != next[idx] || (idx + 1 < len && prev[idx + 1] != next[idx + 1]))
        {
            if idx - start >= 24 {
                break;
            }
            idx += 1;
        }
        let end = idx.min(len);
        if end > start {
            spans.push(RowDiffSpan {
                row_index,
                offset: start.min(u8::MAX as usize) as u8,
                data: next[start..end].to_vec(),
            });
        }
    }
    spans
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiWireMessage {
    McuLcdWrite {
        device_id: u8,
        offset: u8,
        bytes: Vec<u8>,
    },
    McuColorWrite {
        device_id: u8,
        colors: Vec<u8>,
    },
    HuiScribbleWrite {
        zone: u8,
        bytes: [u8; 4],
    },
    McuMeterPressure {
        channel: u8,
        level: u8,
    },
    HuiMeterPolyPressure {
        channel: u8,
        is_right: bool,
        level: u8,
    },
}

impl MidiWireMessage {
    pub fn to_bytes(&self) -> Result<Vec<u8>, ScribbleBridgeError> {
        match self {
            Self::McuLcdWrite {
                device_id,
                offset,
                bytes,
            } => encode_mcu_lcd_sysex(*device_id, *offset, bytes),
            Self::McuColorWrite { device_id, colors } => encode_mcu_color_sysex(*device_id, colors),
            Self::HuiScribbleWrite { zone, bytes } => encode_hui_scribble_sysex(*zone, *bytes),
            Self::McuMeterPressure { channel, level } => {
                let pair = encode_mcu_meter_msg(*channel, *level)?;
                Ok(pair.to_vec())
            }
            Self::HuiMeterPolyPressure {
                channel,
                is_right,
                level,
            } => {
                let triple = encode_hui_meter_msg(*channel, *is_right, *level)?;
                Ok(triple.to_vec())
            }
        }
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::McuLcdWrite { bytes, .. } => 8usize.saturating_add(bytes.len()),
            Self::McuColorWrite { colors, .. } => 7usize.saturating_add(colors.len()),
            Self::HuiScribbleWrite { .. } => 13,
            Self::McuMeterPressure { .. } => 2,
            Self::HuiMeterPolyPressure { .. } => 3,
        }
    }
}

fn validate_seven_bit(data: &[u8]) -> Result<(), ScribbleBridgeError> {
    for (pos, b) in data.iter().enumerate() {
        if *b > 0x7F {
            return Err(ScribbleBridgeError::NonSevenBitByte {
                value: *b,
                position: pos,
            });
        }
    }
    Ok(())
}

pub fn encode_mcu_lcd_sysex(
    device_id: u8,
    offset: u8,
    text_bytes: &[u8],
) -> Result<Vec<u8>, ScribbleBridgeError> {
    if device_id > 0x7F {
        return Err(ScribbleBridgeError::InvalidDeviceId { device_id });
    }
    let max_offset = 111u8;
    if offset > max_offset {
        return Err(ScribbleBridgeError::InvalidRowOffset {
            offset,
            max: max_offset,
        });
    }
    let end_offset = (offset as usize).saturating_add(text_bytes.len());
    if end_offset > 112 {
        return Err(ScribbleBridgeError::InvalidPayloadLength {
            expected: 112usize.saturating_sub(offset as usize),
            actual: text_bytes.len(),
        });
    }
    validate_seven_bit(text_bytes)?;
    let vendor = mackie_vendor_id();
    let mut out = Vec::with_capacity(8 + text_bytes.len());
    out.push(sysex_start());
    out.extend_from_slice(&vendor);
    out.push(device_id);
    out.push(mcu_lcd_opcode());
    out.push(offset);
    out.extend_from_slice(text_bytes);
    out.push(sysex_end());
    Ok(out)
}

pub fn decode_mcu_lcd_sysex(raw: &[u8]) -> Result<(u8, u8, Vec<u8>), ScribbleBridgeError> {
    if raw.len() < 8 {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "MCU LCD SysEx 长度不足 8 字节".to_string(),
        });
    }
    if raw[0] != sysex_start() || raw[raw.len() - 1] != sysex_end() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "缺少标准 F0/F7 起止定界符".to_string(),
        });
    }
    if raw[1..4] != mackie_vendor_id() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "厂商标识与 Mackie (00 00 66) 不匹配".to_string(),
        });
    }
    if raw[5] != mcu_lcd_opcode() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "操作码不是 LCD 写入 (0x12)".to_string(),
        });
    }
    let device_id = raw[4];
    let offset = raw[6];
    let payload = &raw[7..raw.len() - 1];
    validate_seven_bit(payload)?;
    if (offset as usize).saturating_add(payload.len()) > 112 {
        return Err(ScribbleBridgeError::InvalidRowOffset { offset, max: 111 });
    }
    Ok((device_id, offset, payload.to_vec()))
}

pub fn encode_mcu_color_sysex(
    device_id: u8,
    colors: &[u8],
) -> Result<Vec<u8>, ScribbleBridgeError> {
    if device_id > 0x7F {
        return Err(ScribbleBridgeError::InvalidDeviceId { device_id });
    }
    if colors.is_empty() || colors.len() > max_bank_strips() {
        return Err(ScribbleBridgeError::InvalidPayloadLength {
            expected: default_bank_size(),
            actual: colors.len(),
        });
    }
    for c in colors {
        StripColor::from_code(*c)?;
    }
    let vendor = mackie_vendor_id();
    let mut out = Vec::with_capacity(7 + colors.len());
    out.push(sysex_start());
    out.extend_from_slice(&vendor);
    out.push(device_id);
    out.push(mcu_color_opcode());
    out.extend_from_slice(colors);
    out.push(sysex_end());
    Ok(out)
}

pub fn decode_mcu_color_sysex(raw: &[u8]) -> Result<(u8, Vec<StripColor>), ScribbleBridgeError> {
    if raw.len() < 8 {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "MCU 颜色扩展 SysEx 长度不足 8 字节".to_string(),
        });
    }
    if raw[0] != sysex_start() || raw[raw.len() - 1] != sysex_end() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "颜色报文缺少 F0/F7 起止定界符".to_string(),
        });
    }
    if raw[1..4] != mackie_vendor_id() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "厂商标识与 Mackie (00 00 66) 不匹配".to_string(),
        });
    }
    if raw[5] != mcu_color_opcode() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "操作码不是颜色设置 (0x72)".to_string(),
        });
    }
    let device_id = raw[4];
    let mut decoded = Vec::with_capacity(raw.len() - 7);
    for b in &raw[6..raw.len() - 1] {
        decoded.push(StripColor::from_code(*b)?);
    }
    Ok((device_id, decoded))
}

pub fn encode_hui_scribble_sysex(zone: u8, bytes: [u8; 4]) -> Result<Vec<u8>, ScribbleBridgeError> {
    if zone > 0x7F {
        return Err(ScribbleBridgeError::InvalidRowOffset {
            offset: zone,
            max: 0x7F,
        });
    }
    validate_seven_bit(&bytes)?;
    let vendor = mackie_vendor_id();
    let mut out = Vec::with_capacity(13);
    out.push(sysex_start());
    out.extend_from_slice(&vendor);
    out.push(hui_device_id());
    out.push(hui_zone_prefix());
    out.push(hui_scribble_opcode());
    out.push(zone);
    out.extend_from_slice(&bytes);
    out.push(sysex_end());
    Ok(out)
}

pub fn decode_hui_scribble_sysex(raw: &[u8]) -> Result<(u8, [u8; 4]), ScribbleBridgeError> {
    if raw.len() != 13 {
        return Err(ScribbleBridgeError::InvalidPayloadLength {
            expected: 13,
            actual: raw.len(),
        });
    }
    if raw[0] != sysex_start() || raw[12] != sysex_end() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "HUI 字符条报文缺少 F0/F7 定界符".to_string(),
        });
    }
    if raw[1..4] != mackie_vendor_id() || raw[4] != hui_device_id() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "HUI 设备头部不匹配".to_string(),
        });
    }
    if raw[5] != hui_zone_prefix() || raw[6] != hui_scribble_opcode() {
        return Err(ScribbleBridgeError::MalformedSysEx {
            reason: "HUI 字符条操作码不匹配".to_string(),
        });
    }
    let zone = raw[7];
    if zone > 0x7F {
        return Err(ScribbleBridgeError::InvalidRowOffset {
            offset: zone,
            max: 0x7F,
        });
    }
    let payload = [raw[8], raw[9], raw[10], raw[11]];
    validate_seven_bit(&payload)?;
    Ok((zone, payload))
}

pub fn encode_mcu_meter_msg(channel: u8, level: u8) -> Result<[u8; 2], ScribbleBridgeError> {
    if channel > 7 {
        return Err(ScribbleBridgeError::StripIndexOutOfRange {
            index: channel as usize,
            bank_size: 8,
        });
    }
    let is_valid = level <= mcu_meter_max_segment()
        || level == mcu_overload_set()
        || level == mcu_overload_clear();
    if !is_valid {
        return Err(ScribbleBridgeError::InvalidMeterSegment { segment: level });
    }
    let data = (channel << 4) | (level & 0x0F);
    Ok([mcu_meter_status(), data])
}

pub fn decode_mcu_meter_msg(raw: [u8; 2]) -> Result<(u8, u8), ScribbleBridgeError> {
    if raw[0] != mcu_meter_status() {
        return Err(ScribbleBridgeError::InvalidMidiStatus { status: raw[0] });
    }
    let channel = (raw[1] >> 4) & 0x07;
    let level = raw[1] & 0x0F;
    let is_valid = level <= mcu_meter_max_segment()
        || level == mcu_overload_set()
        || level == mcu_overload_clear();
    if !is_valid {
        return Err(ScribbleBridgeError::InvalidMeterSegment { segment: level });
    }
    Ok((channel, level))
}

pub fn encode_hui_meter_msg(
    channel: u8,
    is_right: bool,
    level: u8,
) -> Result<[u8; 3], ScribbleBridgeError> {
    if channel > 7 {
        return Err(ScribbleBridgeError::StripIndexOutOfRange {
            index: channel as usize,
            bank_size: 8,
        });
    }
    if level > mcu_meter_max_segment() {
        return Err(ScribbleBridgeError::InvalidMeterSegment { segment: level });
    }
    let val = if is_right { level | 0x10 } else { level };
    Ok([hui_meter_status(), channel, val])
}

pub fn decode_hui_meter_msg(raw: [u8; 3]) -> Result<(u8, bool, u8), ScribbleBridgeError> {
    if raw[0] != hui_meter_status() {
        return Err(ScribbleBridgeError::InvalidMidiStatus { status: raw[0] });
    }
    let channel = raw[1];
    if channel > 7 {
        return Err(ScribbleBridgeError::StripIndexOutOfRange {
            index: channel as usize,
            bank_size: 8,
        });
    }
    let is_right = (raw[2] & 0x10) != 0;
    let level = raw[2] & 0x0F;
    if level > mcu_meter_max_segment() {
        return Err(ScribbleBridgeError::InvalidMeterSegment { segment: level });
    }
    Ok((channel, is_right, level))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterBallisticsConfig {
    pub floor_db: f32,
    pub ceiling_db: f32,
    pub attack_db_per_sec: f32,
    pub decay_db_per_sec: f32,
    pub peak_hold_frames: u16,
    pub overload_db: f32,
    pub latch_mode: OverloadLatchMode,
    pub dual_stereo_hui: bool,
}

impl MeterBallisticsConfig {
    pub fn mcu_broadcast() -> Self {
        Self {
            floor_db: -60.0,
            ceiling_db: 0.0,
            attack_db_per_sec: 1200.0,
            decay_db_per_sec: 24.0,
            peak_hold_frames: 24,
            overload_db: -0.1,
            latch_mode: OverloadLatchMode::ManualReset,
            dual_stereo_hui: false,
        }
    }

    pub fn validate(&self) -> Result<(), ScribbleBridgeError> {
        if !self.floor_db.is_finite()
            || !self.ceiling_db.is_finite()
            || self.floor_db >= self.ceiling_db
        {
            return Err(ScribbleBridgeError::InvalidConfig {
                reason: "电平表底噪门限必须小于满度上限且为有限值".to_string(),
            });
        }
        if !self.attack_db_per_sec.is_finite() || self.attack_db_per_sec <= 0.0 {
            return Err(ScribbleBridgeError::InvalidConfig {
                reason: "起音速率必须为正有限值".to_string(),
            });
        }
        if !self.decay_db_per_sec.is_finite() || self.decay_db_per_sec <= 0.0 {
            return Err(ScribbleBridgeError::InvalidConfig {
                reason: "回落速率必须为正有限值".to_string(),
            });
        }
        if !self.overload_db.is_finite() || self.overload_db < self.floor_db {
            return Err(ScribbleBridgeError::InvalidConfig {
                reason: "过载指示阈值非法".to_string(),
            });
        }
        Ok(())
    }
}

pub fn db_to_meter_segment(
    db: f32,
    config: &MeterBallisticsConfig,
) -> Result<u8, ScribbleBridgeError> {
    if db.is_nan() || db.is_sign_negative() && db.is_infinite() {
        if db.is_nan() {
            return Err(ScribbleBridgeError::InvalidMeterDb {
                db_text: "NaN".to_string(),
            });
        }
        return Ok(0);
    }
    if db.is_infinite() {
        return Ok(mcu_meter_max_segment());
    }
    if db <= config.floor_db {
        return Ok(0);
    }
    if db >= config.ceiling_db {
        return Ok(mcu_meter_max_segment());
    }
    let span = config.ceiling_db - config.floor_db;
    let normalized = ((db - config.floor_db) / span).clamp(0.0, 1.0);
    let curved = normalized.powf(0.85);
    let seg = (curved * (mcu_meter_max_segment() as f32)).round() as u8;
    Ok(seg.min(mcu_meter_max_segment()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterChannelState {
    pub displayed_db: f32,
    pub peak_hold_db: f32,
    pub hold_remaining_frames: u16,
    pub overload_latched: bool,
    pub overload_hold_remaining: u16,
    pub last_sent_segment: u8,
    pub last_sent_overload: bool,
}

impl MeterChannelState {
    pub fn silent(floor_db: f32) -> Self {
        Self {
            displayed_db: floor_db,
            peak_hold_db: floor_db,
            hold_remaining_frames: 0,
            overload_latched: false,
            overload_hold_remaining: 0,
            last_sent_segment: 0,
            last_sent_overload: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBridgeEngine {
    pub config: MeterBallisticsConfig,
    left_states: Vec<MeterChannelState>,
    right_states: Vec<MeterChannelState>,
}

impl MeterBridgeEngine {
    pub fn new(
        bank_size: usize,
        config: MeterBallisticsConfig,
    ) -> Result<Self, ScribbleBridgeError> {
        if bank_size == 0 || bank_size > max_bank_strips() {
            return Err(ScribbleBridgeError::InvalidBankSize {
                size: bank_size,
                max: max_bank_strips(),
            });
        }
        config.validate()?;
        let left_states = vec![MeterChannelState::silent(config.floor_db); bank_size];
        let right_states = vec![MeterChannelState::silent(config.floor_db); bank_size];
        Ok(Self {
            config,
            left_states,
            right_states,
        })
    }

    pub fn channel_count(&self) -> usize {
        self.left_states.len()
    }

    pub fn clear_overloads(&mut self) {
        for state in &mut self.left_states {
            state.overload_latched = false;
            state.overload_hold_remaining = 0;
        }
        for state in &mut self.right_states {
            state.overload_latched = false;
            state.overload_hold_remaining = 0;
        }
    }

    pub fn reset_all(&mut self) {
        let floor = self.config.floor_db;
        for state in &mut self.left_states {
            *state = MeterChannelState::silent(floor);
        }
        for state in &mut self.right_states {
            *state = MeterChannelState::silent(floor);
        }
    }

    pub fn left_state(&self, index: usize) -> Result<MeterChannelState, ScribbleBridgeError> {
        self.left_states
            .get(index)
            .copied()
            .ok_or(ScribbleBridgeError::StripIndexOutOfRange {
                index,
                bank_size: self.left_states.len(),
            })
    }

    pub fn right_state(&self, index: usize) -> Result<MeterChannelState, ScribbleBridgeError> {
        self.right_states
            .get(index)
            .copied()
            .ok_or(ScribbleBridgeError::StripIndexOutOfRange {
                index,
                bank_size: self.right_states.len(),
            })
    }

    pub fn step_channel(
        &mut self,
        index: usize,
        input_left_db: f32,
        input_right_db: f32,
        dt_sec: f32,
    ) -> Result<(u8, u8, bool), ScribbleBridgeError> {
        if dt_sec < 0.0 || !dt_sec.is_finite() {
            return Err(ScribbleBridgeError::InvalidConfig {
                reason: "帧间隔时间必须为非负有限值".to_string(),
            });
        }
        if index >= self.left_states.len() {
            return Err(ScribbleBridgeError::StripIndexOutOfRange {
                index,
                bank_size: self.left_states.len(),
            });
        }
        let cfg = self.config;
        let (left_seg, left_ov) =
            step_single_meter(&mut self.left_states[index], input_left_db, dt_sec, &cfg)?;
        let (right_seg, right_ov) =
            step_single_meter(&mut self.right_states[index], input_right_db, dt_sec, &cfg)?;
        Ok((left_seg, right_seg, left_ov || right_ov))
    }

    pub fn collect_meter_messages(
        &mut self,
        protocol: SurfaceProtocol,
        force_full: bool,
    ) -> Vec<MidiWireMessage> {
        let mut msgs = Vec::new();
        let limit = self.left_states.len().min(8);
        for ch in 0..limit {
            let l_state = &mut self.left_states[ch];
            let l_seg = db_to_meter_segment(l_state.displayed_db, &self.config).unwrap_or(0);
            let l_ov = l_state.overload_latched;
            match protocol {
                SurfaceProtocol::Hui => {
                    if force_full || l_seg != l_state.last_sent_segment {
                        msgs.push(MidiWireMessage::HuiMeterPolyPressure {
                            channel: ch as u8,
                            is_right: false,
                            level: l_seg,
                        });
                        l_state.last_sent_segment = l_seg;
                    }
                    if self.config.dual_stereo_hui {
                        let r_state = &mut self.right_states[ch];
                        let r_seg =
                            db_to_meter_segment(r_state.displayed_db, &self.config).unwrap_or(0);
                        if force_full || r_seg != r_state.last_sent_segment {
                            msgs.push(MidiWireMessage::HuiMeterPolyPressure {
                                channel: ch as u8,
                                is_right: true,
                                level: r_seg,
                            });
                            r_state.last_sent_segment = r_seg;
                        }
                    }
                }
                SurfaceProtocol::Mcu | SurfaceProtocol::McuXtender | SurfaceProtocol::McuRgbExt => {
                    if force_full || l_ov != l_state.last_sent_overload {
                        let code = if l_ov {
                            mcu_overload_set()
                        } else {
                            mcu_overload_clear()
                        };
                        msgs.push(MidiWireMessage::McuMeterPressure {
                            channel: ch as u8,
                            level: code,
                        });
                        l_state.last_sent_overload = l_ov;
                    }
                    if force_full || l_seg != l_state.last_sent_segment {
                        msgs.push(MidiWireMessage::McuMeterPressure {
                            channel: ch as u8,
                            level: l_seg,
                        });
                        l_state.last_sent_segment = l_seg;
                    }
                }
            }
        }
        msgs
    }
}

fn step_single_meter(
    state: &mut MeterChannelState,
    raw_db: f32,
    dt_sec: f32,
    cfg: &MeterBallisticsConfig,
) -> Result<(u8, bool), ScribbleBridgeError> {
    if raw_db.is_nan() {
        return Err(ScribbleBridgeError::InvalidMeterDb {
            db_text: "NaN".to_string(),
        });
    }
    let clamped_input = raw_db.clamp(cfg.floor_db, cfg.ceiling_db + 12.0);
    if clamped_input > state.displayed_db {
        let step_up = cfg.attack_db_per_sec * dt_sec;
        state.displayed_db = (state.displayed_db + step_up).min(clamped_input);
    } else {
        let step_down = cfg.decay_db_per_sec * dt_sec;
        state.displayed_db = (state.displayed_db - step_down)
            .max(clamped_input)
            .max(cfg.floor_db);
    }

    if clamped_input >= state.peak_hold_db {
        state.peak_hold_db = clamped_input;
        state.hold_remaining_frames = cfg.peak_hold_frames;
    } else if state.hold_remaining_frames > 0 {
        state.hold_remaining_frames -= 1;
    } else {
        let peak_decay = cfg.decay_db_per_sec * 0.5 * dt_sec;
        state.peak_hold_db = (state.peak_hold_db - peak_decay).max(state.displayed_db);
    }

    if clamped_input >= cfg.overload_db {
        state.overload_latched = true;
        if let OverloadLatchMode::TimedHoldFrames(frames) = cfg.latch_mode {
            state.overload_hold_remaining = frames;
        }
    } else {
        match cfg.latch_mode {
            OverloadLatchMode::AutoClear => {
                state.overload_latched = false;
            }
            OverloadLatchMode::ManualReset => {}
            OverloadLatchMode::TimedHoldFrames(_) => {
                if state.overload_hold_remaining > 0 {
                    state.overload_hold_remaining -= 1;
                    if state.overload_hold_remaining == 0 {
                        state.overload_latched = false;
                    }
                }
            }
        }
    }

    let seg = db_to_meter_segment(state.displayed_db, cfg)?;
    Ok((seg, state.overload_latched))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeTickConfig {
    pub max_bytes_per_tick: usize,
    pub max_messages_per_tick: usize,
    pub prefer_lower_row_on_conflict: bool,
    pub emit_color_only_on_change: bool,
    pub upper_mode: DisplayRowMode,
    pub lower_mode: DisplayRowMode,
}

impl BridgeTickConfig {
    pub fn balanced() -> Self {
        Self {
            max_bytes_per_tick: 192,
            max_messages_per_tick: 16,
            prefer_lower_row_on_conflict: false,
            emit_color_only_on_change: true,
            upper_mode: DisplayRowMode::TrackName,
            lower_mode: DisplayRowMode::ParameterValue,
        }
    }

    pub fn validate(&self) -> Result<(), ScribbleBridgeError> {
        if self.max_bytes_per_tick < 16 {
            return Err(ScribbleBridgeError::InvalidBudget {
                field: "max_bytes_per_tick".to_string(),
                value: self.max_bytes_per_tick,
            });
        }
        if self.max_messages_per_tick == 0 {
            return Err(ScribbleBridgeError::InvalidBudget {
                field: "max_messages_per_tick".to_string(),
                value: self.max_messages_per_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickEmission {
    pub messages: Vec<MidiWireMessage>,
    pub bytes_used: usize,
    pub deferred_messages: usize,
    pub frame_fingerprint: u64,
    pub full_refresh_used: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeHealthReport {
    pub protocol_label: String,
    pub bank_size: usize,
    pub visible_strips: usize,
    pub bank_offset: usize,
    pub bound_tracks: usize,
    pub pending_queue_len: usize,
    pub total_ticks: u64,
    pub total_bytes_emitted: u64,
    pub total_messages_emitted: u64,
    pub latched_overloads: usize,
    pub dirty_strips: BTreeSet<usize>,
    pub last_fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct ScribbleMeterBridge {
    profile: ControlSurfaceProfile,
    tick_config: BridgeTickConfig,
    tracks: BTreeMap<u32, TrackChannelBinding>,
    ordered_track_ids: Vec<u32>,
    bank_offset: usize,
    last_frame: ScribbleBankFrame,
    meter_engine: MeterBridgeEngine,
    pending_queue: Vec<MidiWireMessage>,
    dirty_strips: BTreeSet<usize>,
    revision: u64,
    total_ticks: u64,
    total_bytes_emitted: u64,
    total_messages_emitted: u64,
}

impl ScribbleMeterBridge {
    pub fn new(
        profile: ControlSurfaceProfile,
        tick_config: BridgeTickConfig,
        meter_config: MeterBallisticsConfig,
    ) -> Result<Self, ScribbleBridgeError> {
        tick_config.validate()?;
        let last_frame = ScribbleBankFrame::empty(&profile, 0);
        let meter_engine = MeterBridgeEngine::new(profile.bank_size, meter_config)?;
        Ok(Self {
            profile,
            tick_config,
            tracks: BTreeMap::new(),
            ordered_track_ids: Vec::new(),
            bank_offset: 0,
            last_frame,
            meter_engine,
            pending_queue: Vec::new(),
            dirty_strips: BTreeSet::new(),
            revision: 0,
            total_ticks: 0,
            total_bytes_emitted: 0,
            total_messages_emitted: 0,
        })
    }

    pub fn profile(&self) -> &ControlSurfaceProfile {
        &self.profile
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn register_track(
        &mut self,
        binding: TrackChannelBinding,
    ) -> Result<(), ScribbleBridgeError> {
        if self.tracks.contains_key(&binding.track_id) {
            return Err(ScribbleBridgeError::DuplicateTrackId {
                track_id: binding.track_id,
            });
        }
        let id = binding.track_id;
        self.tracks.insert(id, binding);
        self.ordered_track_ids.push(id);
        self.mark_visible_strip_dirty_for_track(id);
        Ok(())
    }

    pub fn update_track_param(
        &mut self,
        track_id: u32,
        param_name: &str,
        param_value: &str,
    ) -> Result<(), ScribbleBridgeError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(ScribbleBridgeError::UnknownTrackId { track_id });
        };
        track.param_name = param_name.to_string();
        track.param_value = param_value.to_string();
        self.mark_visible_strip_dirty_for_track(track_id);
        Ok(())
    }

    pub fn update_track_automation(
        &mut self,
        track_id: u32,
        state: AutomationState,
    ) -> Result<(), ScribbleBridgeError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(ScribbleBridgeError::UnknownTrackId { track_id });
        };
        track.automation = state;
        self.mark_visible_strip_dirty_for_track(track_id);
        Ok(())
    }

    pub fn set_track_selected(
        &mut self,
        track_id: u32,
        selected: bool,
    ) -> Result<(), ScribbleBridgeError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(ScribbleBridgeError::UnknownTrackId { track_id });
        };
        track.selected = selected;
        self.mark_visible_strip_dirty_for_track(track_id);
        Ok(())
    }

    pub fn set_row_modes(&mut self, upper_mode: DisplayRowMode, lower_mode: DisplayRowMode) {
        self.tick_config.upper_mode = upper_mode;
        self.tick_config.lower_mode = lower_mode;
        for idx in 0..self.profile.bank_size {
            self.dirty_strips.insert(idx);
        }
    }

    pub fn scroll_bank_by(&mut self, delta: isize) {
        let max_offset = self
            .ordered_track_ids
            .len()
            .saturating_sub(self.profile.bank_size);
        let next = if delta >= 0 {
            self.bank_offset
                .saturating_add(delta as usize)
                .min(max_offset)
        } else {
            self.bank_offset.saturating_sub(delta.unsigned_abs())
        };
        if next != self.bank_offset {
            self.bank_offset = next;
            for idx in 0..self.profile.bank_size {
                self.dirty_strips.insert(idx);
            }
        }
    }

    pub fn shift_channel_by(&mut self, delta: isize) {
        self.scroll_bank_by(delta);
    }

    pub fn bank_page_next(&mut self) {
        self.scroll_bank_by(self.profile.bank_size as isize);
    }

    pub fn bank_page_prev(&mut self) {
        self.scroll_bank_by(-(self.profile.bank_size as isize));
    }

    pub fn step_meter_db(
        &mut self,
        strip_index: usize,
        left_db: f32,
        right_db: f32,
        dt_sec: f32,
    ) -> Result<(u8, u8, bool), ScribbleBridgeError> {
        self.meter_engine
            .step_channel(strip_index, left_db, right_db, dt_sec)
    }

    pub fn clear_meter_overloads(&mut self) {
        self.meter_engine.clear_overloads();
    }

    pub fn build_current_cells(&self) -> Vec<StripCell> {
        let mut cells = Vec::with_capacity(self.profile.bank_size);
        for strip in 0..self.profile.bank_size {
            let track_idx = self.bank_offset.saturating_add(strip);
            let Some(track_id) = self.ordered_track_ids.get(track_idx) else {
                cells.push(StripCell::blank());
                continue;
            };
            let Some(track) = self.tracks.get(track_id) else {
                cells.push(StripCell::blank());
                continue;
            };
            let upper = format_track_row(track, self.tick_config.upper_mode);
            let lower = format_track_row(track, self.tick_config.lower_mode);
            let cell = StripCell::new(&upper, &lower, track.color)
                .with_selection(track.selected, track.muted);
            cells.push(cell);
        }
        cells
    }

    pub fn enqueue_frame_diff(&mut self, force_full: bool) -> Result<u64, ScribbleBridgeError> {
        let cells = self.build_current_cells();
        self.revision = self.revision.saturating_add(1);
        let next_frame = ScribbleBankFrame::render_cells(&self.profile, &cells, self.revision)?;
        let fp = next_frame.fingerprint();

        if self.profile.protocol == SurfaceProtocol::Hui {
            let cw = self.profile.protocol.cell_width();
            for strip in 0..self.profile.bank_size {
                let start = strip.saturating_mul(cw);
                let end = start.saturating_add(cw);
                let changed = force_full
                    || self.last_frame.upper_row.get(start..end)
                        != next_frame.upper_row.get(start..end);
                if changed {
                    let mut buf = [b' '; 4];
                    if let Some(slice) = next_frame.upper_row.get(start..end) {
                        for (i, b) in slice.iter().take(4).enumerate() {
                            buf[i] = *b;
                        }
                    }
                    self.pending_queue.push(MidiWireMessage::HuiScribbleWrite {
                        zone: strip as u8,
                        bytes: buf,
                    });
                }
            }
        } else {
            let upper_spans = if force_full {
                vec![RowDiffSpan {
                    row_index: 0,
                    offset: 0,
                    data: next_frame.upper_row.clone(),
                }]
            } else {
                compute_row_diff_spans(&self.last_frame.upper_row, &next_frame.upper_row, 0)
            };
            let lower_spans = if force_full {
                vec![RowDiffSpan {
                    row_index: 1,
                    offset: 0,
                    data: next_frame.lower_row.clone(),
                }]
            } else {
                compute_row_diff_spans(&self.last_frame.lower_row, &next_frame.lower_row, 1)
            };

            let (first, second) = if self.tick_config.prefer_lower_row_on_conflict {
                (lower_spans, upper_spans)
            } else {
                (upper_spans, lower_spans)
            };
            for span in first.into_iter().chain(second.into_iter()) {
                let base_offset = if span.row_index == 0 {
                    span.offset
                } else {
                    span.offset.saturating_add(mcu_row_width() as u8)
                };
                self.pending_queue.push(MidiWireMessage::McuLcdWrite {
                    device_id: self.profile.device_id,
                    offset: base_offset,
                    bytes: span.data,
                });
            }

            let colors_changed = force_full
                || !self.tick_config.emit_color_only_on_change
                || self.last_frame.colors != next_frame.colors;
            if self.profile.enable_color_sysex && colors_changed {
                self.pending_queue.push(MidiWireMessage::McuColorWrite {
                    device_id: self.profile.device_id,
                    colors: next_frame.colors.clone(),
                });
            }
        }

        self.last_frame = next_frame;
        self.dirty_strips.clear();
        Ok(fp)
    }

    pub fn flush_tick(&mut self, force_full: bool) -> Result<TickEmission, ScribbleBridgeError> {
        let fp = self.enqueue_frame_diff(force_full)?;
        let meter_msgs = self
            .meter_engine
            .collect_meter_messages(self.profile.protocol, force_full);
        self.pending_queue.extend(meter_msgs);

        let mut emitted = Vec::new();
        let mut bytes_used = 0usize;
        let mut remaining = Vec::new();

        for msg in self.pending_queue.drain(..) {
            let len = msg.encoded_len();
            let fits_count = emitted.len() < self.tick_config.max_messages_per_tick;
            let fits_bytes = bytes_used.saturating_add(len) <= self.tick_config.max_bytes_per_tick;
            if fits_count && fits_bytes {
                bytes_used = bytes_used.saturating_add(len);
                emitted.push(msg);
            } else if emitted.is_empty() && fits_count {
                bytes_used = bytes_used.saturating_add(len);
                emitted.push(msg);
            } else {
                remaining.push(msg);
            }
        }

        let deferred = remaining.len();
        self.pending_queue = remaining;
        self.total_ticks = self.total_ticks.saturating_add(1);
        self.total_bytes_emitted = self.total_bytes_emitted.saturating_add(bytes_used as u64);
        self.total_messages_emitted = self
            .total_messages_emitted
            .saturating_add(emitted.len() as u64);

        Ok(TickEmission {
            messages: emitted,
            bytes_used,
            deferred_messages: deferred,
            frame_fingerprint: fp,
            full_refresh_used: force_full,
        })
    }

    pub fn health_report(&self) -> BridgeHealthReport {
        let mut latched = 0usize;
        for i in 0..self.meter_engine.channel_count() {
            if let Ok(st) = self.meter_engine.left_state(i)
                && st.overload_latched
            {
                latched += 1;
            }
        }
        BridgeHealthReport {
            protocol_label: self.profile.protocol.label_zh().to_string(),
            bank_size: self.profile.bank_size,
            visible_strips: self.profile.total_visible_strips(),
            bank_offset: self.bank_offset,
            bound_tracks: self.tracks.len(),
            pending_queue_len: self.pending_queue.len(),
            total_ticks: self.total_ticks,
            total_bytes_emitted: self.total_bytes_emitted,
            total_messages_emitted: self.total_messages_emitted,
            latched_overloads: latched,
            dirty_strips: self.dirty_strips.clone(),
            last_fingerprint: self.last_frame.fingerprint(),
        }
    }

    fn mark_visible_strip_dirty_for_track(&mut self, track_id: u32) {
        if let Some(pos) = self.ordered_track_ids.iter().position(|id| *id == track_id)
            && pos >= self.bank_offset
        {
            let strip = pos - self.bank_offset;
            if strip < self.profile.bank_size {
                self.dirty_strips.insert(strip);
            }
        }
    }
}

fn format_track_row(track: &TrackChannelBinding, mode: DisplayRowMode) -> String {
    match mode {
        DisplayRowMode::TrackName => track.name.clone(),
        DisplayRowMode::ParameterName => track.param_name.clone(),
        DisplayRowMode::ParameterValue => track.param_value.clone(),
        DisplayRowMode::PanReadout => track.pan_readout.clone(),
        DisplayRowMode::SendLevel => track.send_readout.clone(),
        DisplayRowMode::DbReadout => track.db_readout.clone(),
        DisplayRowMode::AutomationBadge => track.automation.badge().to_string(),
        DisplayRowMode::Blank => String::new(),
    }
}

pub fn build_default_mcu_bridge(
    track_names: &[&str],
) -> Result<ScribbleMeterBridge, ScribbleBridgeError> {
    let mut bridge = ScribbleMeterBridge::new(
        ControlSurfaceProfile::mcu_rgb_default(),
        BridgeTickConfig::balanced(),
        MeterBallisticsConfig::mcu_broadcast(),
    )?;
    for (idx, name) in track_names.iter().enumerate() {
        bridge.register_track(TrackChannelBinding::new((idx + 1) as u32, name))?;
    }
    Ok(bridge)
}

pub fn build_meter_snapshot_table(
    engine: &MeterBridgeEngine,
) -> Result<Vec<(usize, f32, u8, bool)>, ScribbleBridgeError> {
    let mut rows = Vec::with_capacity(engine.channel_count());
    for i in 0..engine.channel_count() {
        let st = engine.left_state(i)?;
        let seg = db_to_meter_segment(st.displayed_db, &engine.config)?;
        rows.push((i, st.displayed_db, seg, st.overload_latched));
    }
    Ok(rows)
}

pub fn format_bridge_summary_zh(report: &BridgeHealthReport) -> String {
    format!(
        "协议={} | 通道组={} | 可见条={} | 偏移={} | 已绑定={} | 队列={} | 过载={} | 已发={}B/{}条 | 指纹=0x{:016X}",
        report.protocol_label,
        report.bank_size,
        report.visible_strips,
        report.bank_offset,
        report.bound_tracks,
        report.pending_queue_len,
        report.latched_overloads,
        report.total_bytes_emitted,
        report.total_messages_emitted,
        report.last_fingerprint,
    )
}
