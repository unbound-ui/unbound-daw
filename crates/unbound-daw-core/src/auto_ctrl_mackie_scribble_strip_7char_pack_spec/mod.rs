use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_CHANNEL_COUNT: usize = 8;
const CELL_WIDTH: usize = 7;
const ROW_COUNT: usize = 2;
const ROW_BYTES: usize = MAX_CHANNEL_COUNT * CELL_WIDTH;
const FULL_DISPLAY_BYTES: usize = ROW_COUNT * ROW_BYTES;
const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const MACKIE_MANUF_0: u8 = 0x00;
const MACKIE_MANUF_1: u8 = 0x00;
const MACKIE_MANUF_2: u8 = 0x66;
const SYSEX_LCD_CMD: u8 = 0x12;
const SYSEX_OVERHEAD_BYTES: usize = 8;
const MIDI_BYTES_PER_SEC: f64 = 3125.0;
const FULL_REFRESH_WIRE_BYTES: usize = SYSEX_OVERHEAD_BYTES + FULL_DISPLAY_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScribblePackError {
    InvalidChannelIndex {
        index: usize,
        count: usize,
    },
    InvalidRowIndex {
        row: usize,
    },
    InvalidOffset {
        offset: usize,
        max_offset: usize,
    },
    InvalidDeviceId {
        id: u8,
    },
    EmptySysExFrame,
    InvalidSysExBoundary,
    InvalidSysExHeader,
    InvalidDataByte {
        byte: u8,
    },
    PayloadOverflow {
        offset: usize,
        len: usize,
        capacity: usize,
    },
    BandwidthBudgetExceeded {
        required_bytes: usize,
        budget_bytes: usize,
    },
    NonAsciiControlChar {
        ch: char,
    },
    CustomAbbrevTooLong {
        key: String,
        value: String,
        max_len: usize,
    },
    EmptyCustomKey,
    DuplicateChannelUpdate {
        channel: usize,
        row: usize,
    },
    InvalidAlignWidth {
        width: usize,
    },
}

impl fmt::Display for ScribblePackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelIndex { index, count } => {
                write!(f, "通道索引越界：索引 {index}，允许范围 0..{count}")
            }
            Self::InvalidRowIndex { row } => {
                write!(
                    f,
                    "涂鸦条行索引非法：行 {row}，仅支持 0（顶行）或 1（底行）"
                )
            }
            Self::InvalidOffset { offset, max_offset } => {
                write!(f, "显示缓冲区偏移越界：偏移 {offset}，上限 {max_offset}")
            }
            Self::InvalidDeviceId { id } => {
                write!(
                    f,
                    "无效的控台设备标识：0x{id:02X}，必须为 7 位 MIDI 数据字节"
                )
            }
            Self::EmptySysExFrame => write!(f, "SysEx 帧为空，无法解码"),
            Self::InvalidSysExBoundary => {
                write!(f, "SysEx 帧边界字节非法，必须以 0xF0 开头并以 0xF7 结尾")
            }
            Self::InvalidSysExHeader => {
                write!(f, "SysEx 协议头非法，厂商码须为 00 00 66 且命令字须为 0x12")
            }
            Self::InvalidDataByte { byte } => {
                write!(f, "检测到非法 MIDI 数据字节：0x{byte:02X}，最高位必须为 0")
            }
            Self::PayloadOverflow {
                offset,
                len,
                capacity,
            } => {
                write!(
                    f,
                    "SysEx 载荷超出屏幕容量：偏移 {offset} + 长度 {len} > 容量 {capacity}"
                )
            }
            Self::BandwidthBudgetExceeded {
                required_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "差量刷新超出带宽预算：需要 {required_bytes} 字节，预算 {budget_bytes} 字节"
                )
            }
            Self::NonAsciiControlChar { ch } => {
                write!(f, "标签包含非法控制字符：U+{:04X}", *ch as u32)
            }
            Self::CustomAbbrevTooLong {
                key,
                value,
                max_len,
            } => {
                write!(
                    f,
                    "自定义缩写超出长度上限：键 '{key}' 的值 '{value}' 超过 {max_len} 个字符"
                )
            }
            Self::EmptyCustomKey => write!(f, "自定义缩写字典的键不能为空"),
            Self::DuplicateChannelUpdate { channel, row } => {
                write!(f, "批量更新中存在重复目标：通道 {channel} 行 {row}")
            }
            Self::InvalidAlignWidth { width } => {
                write!(f, "对齐宽度非法：{width}，必须在 1..={CELL_WIDTH} 范围内")
            }
        }
    }
}

impl std::error::Error for ScribblePackError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum McuDeviceId {
    LogicControl,
    MackieControl,
    MackieExtender,
    Custom(u8),
}

impl McuDeviceId {
    pub fn to_byte(self) -> Result<u8, ScribblePackError> {
        let byte = match self {
            Self::LogicControl => 0x10,
            Self::MackieControl => 0x14,
            Self::MackieExtender => 0x15,
            Self::Custom(id) => id,
        };
        if byte > 0x7F {
            return Err(ScribblePackError::InvalidDeviceId { id: byte });
        }
        Ok(byte)
    }

    pub fn from_byte(byte: u8) -> Result<Self, ScribblePackError> {
        if byte > 0x7F {
            return Err(ScribblePackError::InvalidDeviceId { id: byte });
        }
        Ok(match byte {
            0x10 => Self::LogicControl,
            0x14 => Self::MackieControl,
            0x15 => Self::MackieExtender,
            other => Self::Custom(other),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripRow {
    Top,
    Bottom,
}

impl StripRow {
    pub fn index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::Bottom => 1,
        }
    }

    pub fn from_index(row: usize) -> Result<Self, ScribblePackError> {
        match row {
            0 => Ok(Self::Top),
            1 => Ok(Self::Bottom),
            other => Err(ScribblePackError::InvalidRowIndex { row: other }),
        }
    }

    pub fn offset_base(self) -> usize {
        self.index() * ROW_BYTES
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbbrevStrategy {
    Exact,
    Dictionary,
    VowelStripped,
    DigitPreserved,
    HardTruncated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbbrevPolicy {
    pub width: usize,
    pub align: TextAlign,
    pub preserve_trailing_digits: bool,
    pub custom_dict: BTreeMap<String, String>,
}

impl Default for AbbrevPolicy {
    fn default() -> Self {
        Self {
            width: CELL_WIDTH,
            align: TextAlign::Left,
            preserve_trailing_digits: true,
            custom_dict: BTreeMap::new(),
        }
    }
}

impl AbbrevPolicy {
    pub fn new(align: TextAlign) -> Self {
        Self {
            align,
            ..Self::default()
        }
    }

    pub fn register_custom(&mut self, key: &str, value: &str) -> Result<(), ScribblePackError> {
        let normalized_key = key.trim().to_ascii_lowercase();
        if normalized_key.is_empty() {
            return Err(ScribblePackError::EmptyCustomKey);
        }
        let cleaned_val = sanitize_printable_ascii(value.trim())?;
        if cleaned_val.len() > self.width {
            return Err(ScribblePackError::CustomAbbrevTooLong {
                key: normalized_key,
                value: cleaned_val,
                max_len: self.width,
            });
        }
        self.custom_dict.insert(normalized_key, cleaned_val);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ScribblePackError> {
        if self.width == 0 || self.width > CELL_WIDTH {
            return Err(ScribblePackError::InvalidAlignWidth { width: self.width });
        }
        for (k, v) in &self.custom_dict {
            if k.trim().is_empty() {
                return Err(ScribblePackError::EmptyCustomKey);
            }
            if v.len() > self.width {
                return Err(ScribblePackError::CustomAbbrevTooLong {
                    key: k.clone(),
                    value: v.clone(),
                    max_len: self.width,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedLabel {
    pub text: String,
    pub raw_bytes: [u8; CELL_WIDTH],
    pub strategy: AbbrevStrategy,
    pub original_len: usize,
    pub truncated: bool,
}

impl PackedLabel {
    pub fn as_bytes(&self) -> &[u8; CELL_WIDTH] {
        &self.raw_bytes
    }

    pub fn trimmed(&self) -> &str {
        self.text.trim()
    }
}

pub fn builtin_audio_dictionary() -> BTreeMap<String, String> {
    let entries: &[(&str, &str)] = &[
        ("acoustic", "Ac"),
        ("ambient", "Amb"),
        ("aux", "Aux"),
        ("backing", "Bkg"),
        ("bass", "Bs"),
        ("brass", "Brs"),
        ("channel", "Ch"),
        ("chorus", "Cho"),
        ("compressor", "Cmp"),
        ("cymbal", "Cym"),
        ("delay", "Dly"),
        ("distortion", "Dst"),
        ("drums", "Drm"),
        ("drum", "Drm"),
        ("electric", "El"),
        ("equalizer", "EQ"),
        ("filter", "Flt"),
        ("flanger", "Flg"),
        ("guitar", "Gtr"),
        ("hihat", "HH"),
        ("keyboard", "Key"),
        ("keys", "Key"),
        ("kick", "Kck"),
        ("lead", "Ld"),
        ("limiter", "Lim"),
        ("master", "Mst"),
        ("monitor", "Mon"),
        ("mono", "Mo"),
        ("overhead", "OH"),
        ("parallel", "Par"),
        ("percussion", "Prc"),
        ("phaser", "Phs"),
        ("piano", "Pno"),
        ("return", "Ret"),
        ("reverb", "Rev"),
        ("saturation", "Sat"),
        ("send", "Snd"),
        ("sidechain", "SC"),
        ("snare", "Snr"),
        ("stereo", "St"),
        ("strings", "Str"),
        ("submix", "Sub"),
        ("synth", "Syn"),
        ("vocals", "Vox"),
        ("vocal", "Vox"),
    ];
    let mut dict = BTreeMap::new();
    for (k, v) in entries {
        dict.insert((*k).to_string(), (*v).to_string());
    }
    dict
}

fn sanitize_printable_ascii(input: &str) -> Result<String, ScribblePackError> {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_control() {
            if ch == '\t' || ch == '\n' || ch == '\r' {
                out.push(' ');
                continue;
            }
            return Err(ScribblePackError::NonAsciiControlChar { ch });
        }
        if (' '..='~').contains(&ch) {
            out.push(ch);
        } else {
            out.push('?');
        }
    }
    Ok(collapse_whitespace(&out))
}

fn collapse_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    for ch in input.chars() {
        if ch == ' ' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

fn is_vowel(ch: char) -> bool {
    matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}

fn strip_internal_vowels(token: &str) -> String {
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(token.len());
    out.push(first);
    for ch in chars {
        if ch.is_ascii_digit() || !is_vowel(ch) {
            out.push(ch);
        }
    }
    out
}

fn split_trailing_digits(input: &str) -> (&str, &str) {
    let bytes = input.as_bytes();
    let mut split = bytes.len();
    while split > 0 && bytes[split - 1].is_ascii_digit() {
        split -= 1;
    }
    (&input[..split], &input[split..])
}

fn align_to_cell(text: &str, width: usize, align: TextAlign) -> (String, [u8; CELL_WIDTH]) {
    let clipped: String = text.chars().take(width).collect();
    let len = clipped.len();
    let pad_total = width.saturating_sub(len);
    let left_pad = match align {
        TextAlign::Left => 0,
        TextAlign::Center => pad_total / 2,
        TextAlign::Right => pad_total,
    };
    let right_pad = CELL_WIDTH.saturating_sub(left_pad + len);

    let mut cell = [b' '; CELL_WIDTH];
    for (idx, byte) in clipped.bytes().enumerate() {
        if left_pad + idx < CELL_WIDTH {
            cell[left_pad + idx] = byte;
        }
    }

    let mut padded = String::with_capacity(CELL_WIDTH);
    for _ in 0..left_pad {
        padded.push(' ');
    }
    padded.push_str(&clipped);
    for _ in 0..right_pad {
        padded.push(' ');
    }
    (padded, cell)
}

#[derive(Debug, Clone)]
pub struct AbbrevEngine {
    policy: AbbrevPolicy,
    builtin_dict: BTreeMap<String, String>,
}

impl Default for AbbrevEngine {
    fn default() -> Self {
        Self {
            policy: AbbrevPolicy::default(),
            builtin_dict: builtin_audio_dictionary(),
        }
    }
}

impl AbbrevEngine {
    pub fn new(policy: AbbrevPolicy) -> Result<Self, ScribblePackError> {
        policy.validate()?;
        Ok(Self {
            policy,
            builtin_dict: builtin_audio_dictionary(),
        })
    }

    pub fn policy(&self) -> &AbbrevPolicy {
        &self.policy
    }

    fn lookup_token(&self, token: &str) -> Option<String> {
        let lower = token.to_ascii_lowercase();
        if let Some(val) = self.policy.custom_dict.get(&lower) {
            return Some(val.clone());
        }
        self.builtin_dict.get(&lower).cloned()
    }

    fn rewrite_tokens_with_dict(&self, input: &str) -> (String, bool) {
        let mut changed = false;
        let mut parts = Vec::new();
        for token in input.split(' ') {
            if token.is_empty() {
                continue;
            }
            if let Some(mapped) = self.lookup_token(token) {
                parts.push(mapped);
                changed = true;
            } else {
                parts.push(token.to_string());
            }
        }
        (parts.join(" "), changed)
    }

    fn compact_vowels(&self, input: &str) -> String {
        let mut parts = Vec::new();
        for token in input.split(' ') {
            if token.is_empty() {
                continue;
            }
            parts.push(strip_internal_vowels(token));
        }
        parts.join("")
    }

    pub fn pack_text(&self, input: &str) -> Result<PackedLabel, ScribblePackError> {
        self.policy.validate()?;
        let sanitized = sanitize_printable_ascii(input)?;
        let original_len = sanitized.len();
        let width = self.policy.width;

        if sanitized.len() <= width {
            let (text, raw_bytes) = align_to_cell(&sanitized, width, self.policy.align);
            return Ok(PackedLabel {
                text,
                raw_bytes,
                strategy: AbbrevStrategy::Exact,
                original_len,
                truncated: false,
            });
        }

        let (dict_text, dict_changed) = self.rewrite_tokens_with_dict(&sanitized);
        if dict_changed && dict_text.len() <= width {
            let (text, raw_bytes) = align_to_cell(&dict_text, width, self.policy.align);
            return Ok(PackedLabel {
                text,
                raw_bytes,
                strategy: AbbrevStrategy::Dictionary,
                original_len,
                truncated: false,
            });
        }

        let no_space_dict: String = dict_text.chars().filter(|c| *c != ' ').collect();
        if dict_changed && no_space_dict.len() <= width {
            let (text, raw_bytes) = align_to_cell(&no_space_dict, width, self.policy.align);
            return Ok(PackedLabel {
                text,
                raw_bytes,
                strategy: AbbrevStrategy::Dictionary,
                original_len,
                truncated: false,
            });
        }

        let vowelless = self.compact_vowels(&dict_text);
        if vowelless.len() <= width {
            let (text, raw_bytes) = align_to_cell(&vowelless, width, self.policy.align);
            return Ok(PackedLabel {
                text,
                raw_bytes,
                strategy: AbbrevStrategy::VowelStripped,
                original_len,
                truncated: false,
            });
        }

        if self.policy.preserve_trailing_digits {
            let (head, digits) = split_trailing_digits(&vowelless);
            if !digits.is_empty() && digits.len() < width {
                let keep_head = width - digits.len();
                let mut combined = String::with_capacity(width);
                for ch in head.chars().take(keep_head) {
                    combined.push(ch);
                }
                combined.push_str(digits);
                let (text, raw_bytes) = align_to_cell(&combined, width, self.policy.align);
                return Ok(PackedLabel {
                    text,
                    raw_bytes,
                    strategy: AbbrevStrategy::DigitPreserved,
                    original_len,
                    truncated: true,
                });
            }
        }

        let hard: String = vowelless.chars().take(width).collect();
        let (text, raw_bytes) = align_to_cell(&hard, width, self.policy.align);
        Ok(PackedLabel {
            text,
            raw_bytes,
            strategy: AbbrevStrategy::HardTruncated,
            original_len,
            truncated: true,
        })
    }

    pub fn pack_db_value(&self, db: f32) -> Result<PackedLabel, ScribblePackError> {
        let formatted = if !db.is_finite() || db <= -90.0 {
            "-inf".to_string()
        } else if db.abs() < 0.05 {
            "0.0dB".to_string()
        } else if db > 0.0 {
            format!("+{db:.1}dB")
        } else {
            format!("{db:.1}dB")
        };
        self.pack_text(&formatted)
    }

    pub fn pack_pan_value(&self, pan: f32) -> Result<PackedLabel, ScribblePackError> {
        let clamped = pan.clamp(-1.0, 1.0);
        let percent = (clamped.abs() * 100.0).round() as u32;
        let formatted = if percent == 0 {
            "C".to_string()
        } else if clamped < 0.0 {
            format!("L{percent}")
        } else {
            format!("R{percent}")
        };
        self.pack_text(&formatted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripCell {
    bytes: [u8; CELL_WIDTH],
}

impl Default for StripCell {
    fn default() -> Self {
        Self::blank()
    }
}

impl StripCell {
    pub fn blank() -> Self {
        Self {
            bytes: [b' '; CELL_WIDTH],
        }
    }

    pub fn from_bytes(bytes: [u8; CELL_WIDTH]) -> Result<Self, ScribblePackError> {
        for byte in bytes {
            if byte > 0x7F {
                return Err(ScribblePackError::InvalidDataByte { byte });
            }
        }
        Ok(Self { bytes })
    }

    pub fn from_label(label: &PackedLabel) -> Self {
        Self {
            bytes: label.raw_bytes,
        }
    }

    pub fn as_bytes(&self) -> &[u8; CELL_WIDTH] {
        &self.bytes
    }

    pub fn to_ascii_string(&self) -> String {
        let mut out = String::with_capacity(CELL_WIDTH);
        for byte in self.bytes {
            out.push(byte as char);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScribbleScreen {
    buffer: [u8; FULL_DISPLAY_BYTES],
}

impl Default for ScribbleScreen {
    fn default() -> Self {
        Self::new_blank()
    }
}

impl ScribbleScreen {
    pub fn new_blank() -> Self {
        Self {
            buffer: [b' '; FULL_DISPLAY_BYTES],
        }
    }

    pub fn channel_count(&self) -> usize {
        MAX_CHANNEL_COUNT
    }

    pub fn buffer_len(&self) -> usize {
        FULL_DISPLAY_BYTES
    }

    pub fn full_bytes(&self) -> &[u8; FULL_DISPLAY_BYTES] {
        &self.buffer
    }

    pub fn cell_offset(channel: usize, row: StripRow) -> Result<usize, ScribblePackError> {
        if channel >= MAX_CHANNEL_COUNT {
            return Err(ScribblePackError::InvalidChannelIndex {
                index: channel,
                count: MAX_CHANNEL_COUNT,
            });
        }
        Ok(row.offset_base() + channel * CELL_WIDTH)
    }

    pub fn get_cell(&self, channel: usize, row: StripRow) -> Result<StripCell, ScribblePackError> {
        let offset = Self::cell_offset(channel, row)?;
        let mut bytes = [b' '; CELL_WIDTH];
        bytes.copy_from_slice(&self.buffer[offset..offset + CELL_WIDTH]);
        Ok(StripCell { bytes })
    }

    pub fn set_cell(
        &mut self,
        channel: usize,
        row: StripRow,
        cell: StripCell,
    ) -> Result<(), ScribblePackError> {
        let offset = Self::cell_offset(channel, row)?;
        self.buffer[offset..offset + CELL_WIDTH].copy_from_slice(&cell.bytes);
        Ok(())
    }

    pub fn set_label(
        &mut self,
        channel: usize,
        row: StripRow,
        label: &PackedLabel,
    ) -> Result<(), ScribblePackError> {
        self.set_cell(channel, row, StripCell::from_label(label))
    }

    pub fn apply_batch_updates(
        &mut self,
        updates: &[(usize, StripRow, PackedLabel)],
    ) -> Result<usize, ScribblePackError> {
        let mut seen: BTreeSet<(usize, StripRow)> = BTreeSet::new();
        for (channel, row, _) in updates {
            let _ = Self::cell_offset(*channel, *row)?;
            if !seen.insert((*channel, *row)) {
                return Err(ScribblePackError::DuplicateChannelUpdate {
                    channel: *channel,
                    row: row.index(),
                });
            }
        }
        for (channel, row, label) in updates {
            self.set_label(*channel, *row, label)?;
        }
        Ok(updates.len())
    }

    pub fn row_bytes(&self, row: StripRow) -> [u8; ROW_BYTES] {
        let start = row.offset_base();
        let mut out = [b' '; ROW_BYTES];
        out.copy_from_slice(&self.buffer[start..start + ROW_BYTES]);
        out
    }

    pub fn dirty_cells_against(&self, previous: &Self) -> Vec<(usize, StripRow)> {
        let mut dirty = Vec::new();
        for row in [StripRow::Top, StripRow::Bottom] {
            for channel in 0..MAX_CHANNEL_COUNT {
                let offset = row.offset_base() + channel * CELL_WIDTH;
                if self.buffer[offset..offset + CELL_WIDTH]
                    != previous.buffer[offset..offset + CELL_WIDTH]
                {
                    dirty.push((channel, row));
                }
            }
        }
        dirty
    }

    pub fn write_slice(&mut self, offset: usize, data: &[u8]) -> Result<(), ScribblePackError> {
        if offset >= FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::InvalidOffset {
                offset,
                max_offset: FULL_DISPLAY_BYTES - 1,
            });
        }
        if offset + data.len() > FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::PayloadOverflow {
                offset,
                len: data.len(),
                capacity: FULL_DISPLAY_BYTES,
            });
        }
        for &byte in data {
            if byte > 0x7F {
                return Err(ScribblePackError::InvalidDataByte { byte });
            }
        }
        self.buffer[offset..offset + data.len()].copy_from_slice(data);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRun {
    pub offset: usize,
    pub data: Vec<u8>,
}

impl DiffRun {
    pub fn end(&self) -> usize {
        self.offset + self.data.len()
    }

    pub fn wire_size(&self) -> usize {
        SYSEX_OVERHEAD_BYTES + self.data.len()
    }

    pub fn touched_channel(&self) -> usize {
        (self.offset % ROW_BYTES) / CELL_WIDTH
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExFrame {
    pub device_id: McuDeviceId,
    pub offset: u8,
    pub payload: Vec<u8>,
}

impl SysExFrame {
    pub fn new(
        device_id: McuDeviceId,
        offset: usize,
        payload: Vec<u8>,
    ) -> Result<Self, ScribblePackError> {
        let _ = device_id.to_byte()?;
        if offset >= FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::InvalidOffset {
                offset,
                max_offset: FULL_DISPLAY_BYTES - 1,
            });
        }
        if offset + payload.len() > FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::PayloadOverflow {
                offset,
                len: payload.len(),
                capacity: FULL_DISPLAY_BYTES,
            });
        }
        for &byte in &payload {
            if byte > 0x7F {
                return Err(ScribblePackError::InvalidDataByte { byte });
            }
        }
        Ok(Self {
            device_id,
            offset: offset as u8,
            payload,
        })
    }

    pub fn wire_size(&self) -> usize {
        SYSEX_OVERHEAD_BYTES + self.payload.len()
    }

    pub fn encode(&self) -> Result<Vec<u8>, ScribblePackError> {
        let dev = self.device_id.to_byte()?;
        let offset = self.offset as usize;
        if offset >= FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::InvalidOffset {
                offset,
                max_offset: FULL_DISPLAY_BYTES - 1,
            });
        }
        if offset + self.payload.len() > FULL_DISPLAY_BYTES {
            return Err(ScribblePackError::PayloadOverflow {
                offset,
                len: self.payload.len(),
                capacity: FULL_DISPLAY_BYTES,
            });
        }
        let mut out = Vec::with_capacity(self.wire_size());
        out.push(SYSEX_START);
        out.push(MACKIE_MANUF_0);
        out.push(MACKIE_MANUF_1);
        out.push(MACKIE_MANUF_2);
        out.push(dev);
        out.push(SYSEX_LCD_CMD);
        out.push(self.offset);
        for &byte in &self.payload {
            if byte > 0x7F {
                return Err(ScribblePackError::InvalidDataByte { byte });
            }
            out.push(byte);
        }
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn decode(raw: &[u8]) -> Result<Self, ScribblePackError> {
        if raw.is_empty() {
            return Err(ScribblePackError::EmptySysExFrame);
        }
        if raw.len() < SYSEX_OVERHEAD_BYTES {
            return Err(ScribblePackError::InvalidSysExHeader);
        }
        if raw[0] != SYSEX_START || raw[raw.len() - 1] != SYSEX_END {
            return Err(ScribblePackError::InvalidSysExBoundary);
        }
        if raw[1] != MACKIE_MANUF_0
            || raw[2] != MACKIE_MANUF_1
            || raw[3] != MACKIE_MANUF_2
            || raw[5] != SYSEX_LCD_CMD
        {
            return Err(ScribblePackError::InvalidSysExHeader);
        }
        let device_id = McuDeviceId::from_byte(raw[4])?;
        let offset = raw[6] as usize;
        let payload = raw[7..raw.len() - 1].to_vec();
        Self::new(device_id, offset, payload)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaPlan {
    pub frames: Vec<SysExFrame>,
    pub deferred_runs: Vec<DiffRun>,
    pub total_wire_bytes: usize,
    pub changed_bytes: usize,
    pub changed_cells: usize,
    pub merged_gaps: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripPackReport {
    pub channel_count: usize,
    pub changed_cells: usize,
    pub changed_bytes: usize,
    pub frame_count: usize,
    pub total_wire_bytes: usize,
    pub full_refresh_wire_bytes: usize,
    pub bandwidth_saved_bytes: usize,
    pub bandwidth_saved_pct: f64,
    pub deferred_count: usize,
    pub estimated_ms: f64,
}

#[derive(Debug, Clone)]
pub struct DeltaPlanner {
    pub device_id: McuDeviceId,
    pub max_merge_gap: usize,
    pub priority_channels: BTreeSet<usize>,
}

impl Default for DeltaPlanner {
    fn default() -> Self {
        Self {
            device_id: McuDeviceId::MackieControl,
            max_merge_gap: SYSEX_OVERHEAD_BYTES,
            priority_channels: BTreeSet::new(),
        }
    }
}

impl DeltaPlanner {
    pub fn new(device_id: McuDeviceId) -> Self {
        Self {
            device_id,
            ..Self::default()
        }
    }

    pub fn extract_raw_runs(previous: &ScribbleScreen, next: &ScribbleScreen) -> Vec<DiffRun> {
        let mut runs = Vec::new();
        let mut idx = 0usize;
        while idx < FULL_DISPLAY_BYTES {
            if previous.buffer[idx] == next.buffer[idx] {
                idx += 1;
                continue;
            }
            let start = idx;
            while idx < FULL_DISPLAY_BYTES && previous.buffer[idx] != next.buffer[idx] {
                idx += 1;
            }
            runs.push(DiffRun {
                offset: start,
                data: next.buffer[start..idx].to_vec(),
            });
        }
        runs
    }

    pub fn coalesce_runs(
        &self,
        raw_runs: Vec<DiffRun>,
        target: &ScribbleScreen,
    ) -> (Vec<DiffRun>, usize) {
        if raw_runs.is_empty() {
            return (Vec::new(), 0);
        }
        let mut merged: Vec<DiffRun> = Vec::with_capacity(raw_runs.len());
        let mut merged_gaps = 0usize;
        for run in raw_runs {
            if let Some(last) = merged.last_mut() {
                let gap = run.offset.saturating_sub(last.end());
                if gap <= self.max_merge_gap {
                    last.data
                        .extend_from_slice(&target.buffer[last.end()..run.end()]);
                    merged_gaps += 1;
                    continue;
                }
            }
            merged.push(run);
        }
        (merged, merged_gaps)
    }

    pub fn plan_delta(
        &self,
        previous: &ScribbleScreen,
        next: &ScribbleScreen,
        budget_bytes: Option<usize>,
    ) -> Result<DeltaPlan, ScribblePackError> {
        let changed_cells = next.dirty_cells_against(previous).len();
        let raw_runs = Self::extract_raw_runs(previous, next);
        let changed_bytes: usize = raw_runs.iter().map(|r| r.data.len()).sum();
        let (mut runs, merged_gaps) = self.coalesce_runs(raw_runs, next);

        runs.sort_by_key(|run| {
            let is_prio = self.priority_channels.contains(&run.touched_channel());
            (!is_prio, run.offset)
        });

        let mut frames = Vec::new();
        let mut deferred_runs = Vec::new();
        let mut total_wire_bytes = 0usize;

        for run in runs {
            let wire = run.wire_size();
            if let Some(budget) = budget_bytes
                && total_wire_bytes + wire > budget
            {
                deferred_runs.push(run);
                continue;
            }
            let frame = SysExFrame::new(self.device_id, run.offset, run.data)?;
            total_wire_bytes += frame.wire_size();
            frames.push(frame);
        }

        if let Some(budget) = budget_bytes
            && frames.is_empty()
            && !deferred_runs.is_empty()
        {
            let required_bytes = deferred_runs
                .iter()
                .map(DiffRun::wire_size)
                .min()
                .unwrap_or(0);
            return Err(ScribblePackError::BandwidthBudgetExceeded {
                required_bytes,
                budget_bytes: budget,
            });
        }

        Ok(DeltaPlan {
            frames,
            deferred_runs,
            total_wire_bytes,
            changed_bytes,
            changed_cells,
            merged_gaps,
        })
    }

    pub fn plan_full_refresh(
        &self,
        screen: &ScribbleScreen,
    ) -> Result<SysExFrame, ScribblePackError> {
        SysExFrame::new(self.device_id, 0, screen.buffer.to_vec())
    }
}

pub fn apply_frames_to_screen(
    screen: &mut ScribbleScreen,
    frames: &[SysExFrame],
) -> Result<usize, ScribblePackError> {
    let mut written = 0usize;
    for frame in frames {
        screen.write_slice(frame.offset as usize, &frame.payload)?;
        written += frame.payload.len();
    }
    Ok(written)
}

pub fn estimate_transmission_ms(wire_bytes: usize) -> f64 {
    (wire_bytes as f64 / MIDI_BYTES_PER_SEC) * 1000.0
}

pub fn build_report(plan: &DeltaPlan) -> StripPackReport {
    let bandwidth_saved_bytes = FULL_REFRESH_WIRE_BYTES.saturating_sub(plan.total_wire_bytes);
    let bandwidth_saved_pct =
        (bandwidth_saved_bytes as f64 / FULL_REFRESH_WIRE_BYTES as f64) * 100.0;
    StripPackReport {
        channel_count: MAX_CHANNEL_COUNT,
        changed_cells: plan.changed_cells,
        changed_bytes: plan.changed_bytes,
        frame_count: plan.frames.len(),
        total_wire_bytes: plan.total_wire_bytes,
        full_refresh_wire_bytes: FULL_REFRESH_WIRE_BYTES,
        bandwidth_saved_bytes,
        bandwidth_saved_pct,
        deferred_count: plan.deferred_runs.len(),
        estimated_ms: estimate_transmission_ms(plan.total_wire_bytes),
    }
}

#[cfg(test)]
mod tests;
