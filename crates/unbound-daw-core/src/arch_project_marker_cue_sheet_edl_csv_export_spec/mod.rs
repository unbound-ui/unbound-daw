use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueExportError {
    InvalidInput(String),
    TimecodeOutOfRange(String),
    InvalidTimecodeFormat(String),
    InvalidMusicalConfig(String),
    CsvParseError { line: usize, detail: String },
    EdlParseError { line: usize, detail: String },
    RightsValidationFailed(Vec<RightsValidationIssue>),
    DuplicateIdentifier(String),
}

impl fmt::Display for CueExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "输入参数无效：{}", msg),
            Self::TimecodeOutOfRange(msg) => write!(f, "时间码超出范围：{}", msg),
            Self::InvalidTimecodeFormat(msg) => write!(f, "时间码格式错误：{}", msg),
            Self::InvalidMusicalConfig(msg) => write!(f, "音乐节拍配置无效：{}", msg),
            Self::CsvParseError { line, detail } => {
                write!(f, "CSV 解析失败（第 {} 行）：{}", line, detail)
            }
            Self::EdlParseError { line, detail } => {
                write!(f, "EDL 解析失败（第 {} 行）：{}", line, detail)
            }
            Self::RightsValidationFailed(issues) => {
                write!(f, "版权比例校验未通过，共 {} 项问题", issues.len())
            }
            Self::DuplicateIdentifier(msg) => write!(f, "标识符重复：{}", msg),
        }
    }
}

impl std::error::Error for CueExportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    PointMarker,
    RangeCue,
    Chapter,
    LoopRegion,
    SyncHit,
}

impl MarkerKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::PointMarker => "POINT",
            Self::RangeCue => "RANGE",
            Self::Chapter => "CHAPTER",
            Self::LoopRegion => "LOOP",
            Self::SyncHit => "SYNC",
        }
    }

    pub fn is_range(self) -> bool {
        matches!(self, Self::RangeCue | Self::Chapter | Self::LoopRegion)
    }

    pub fn parse_code(raw: &str) -> Result<Self, CueExportError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "POINT" => Ok(Self::PointMarker),
            "RANGE" => Ok(Self::RangeCue),
            "CHAPTER" => Ok(Self::Chapter),
            "LOOP" => Ok(Self::LoopRegion),
            "SYNC" => Ok(Self::SyncHit),
            other => Err(CueExportError::InvalidInput(format!(
                "不支持的标记类型代码：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueUsage {
    BackgroundInstrumental,
    BackgroundVocal,
    VisualInstrumental,
    VisualVocal,
    Theme,
    Logo,
    SoundEffect,
}

impl CueUsage {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::BackgroundInstrumental => "BI",
            Self::BackgroundVocal => "BV",
            Self::VisualInstrumental => "VI",
            Self::VisualVocal => "VV",
            Self::Theme => "MT",
            Self::Logo => "LT",
            Self::SoundEffect => "SFX",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, CueExportError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "BI" => Ok(Self::BackgroundInstrumental),
            "BV" => Ok(Self::BackgroundVocal),
            "VI" => Ok(Self::VisualInstrumental),
            "VV" => Ok(Self::VisualVocal),
            "MT" => Ok(Self::Theme),
            "LT" => Ok(Self::Logo),
            "SFX" => Ok(Self::SoundEffect),
            other => Err(CueExportError::InvalidInput(format!(
                "不支持的配乐用途代码：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RightsRole {
    Composer,
    Lyricist,
    Publisher,
    Arranger,
}

impl RightsRole {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Composer => "C",
            Self::Lyricist => "A",
            Self::Publisher => "P",
            Self::Arranger => "AR",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, CueExportError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "C" => Ok(Self::Composer),
            "A" => Ok(Self::Lyricist),
            "P" => Ok(Self::Publisher),
            "AR" => Ok(Self::Arranger),
            other => Err(CueExportError::InvalidInput(format!(
                "不支持的版权角色代码：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RightsShare {
    pub holder_name: String,
    pub ipi_number: String,
    pub pro_name: String,
    pub role: RightsRole,
    pub share_bps: u32,
}

impl RightsShare {
    pub fn validate(&self) -> Result<(), String> {
        if self.holder_name.trim().is_empty() {
            return Err("权利人姓名不能为空".to_string());
        }
        if self.pro_name.trim().is_empty() {
            return Err("集体管理组织名称不能为空".to_string());
        }
        if self.share_bps == 0 || self.share_bps > 10_000 {
            return Err(format!(
                "版权份额基点必须在 1 到 10000 之间，实际为 {}",
                self.share_bps
            ));
        }
        if self.holder_name.contains(':')
            || self.holder_name.contains(';')
            || self.holder_name.contains('|')
        {
            return Err("权利人姓名不能包含保留分隔符 ':'、';' 或 '|'".to_string());
        }
        if self.pro_name.contains(':') || self.pro_name.contains(';') || self.pro_name.contains('|')
        {
            return Err("集体管理组织名称不能包含保留分隔符 ':'、';' 或 '|'".to_string());
        }
        if self.ipi_number.contains(':')
            || self.ipi_number.contains(';')
            || self.ipi_number.contains('|')
        {
            return Err("IPI 编号不能包含保留分隔符 ':'、';' 或 '|'".to_string());
        }
        Ok(())
    }

    pub fn format_compact(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.holder_name.trim(),
            self.ipi_number.trim(),
            self.pro_name.trim(),
            self.role.as_code(),
            self.share_bps
        )
    }

    pub fn parse_compact(raw: &str) -> Result<Self, CueExportError> {
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.len() != 5 {
            return Err(CueExportError::InvalidInput(format!(
                "版权份额字段数量应为 5，实际为 {}：{}",
                parts.len(),
                raw
            )));
        }
        let role = RightsRole::parse_code(parts[3])?;
        let share_bps = parts[4].trim().parse::<u32>().map_err(|_| {
            CueExportError::InvalidInput(format!("版权份额基点无法解析为整数：{}", parts[4]))
        })?;
        let share = Self {
            holder_name: parts[0].trim().to_string(),
            ipi_number: parts[1].trim().to_string(),
            pro_name: parts[2].trim().to_string(),
            role,
            share_bps,
        };
        share.validate().map_err(CueExportError::InvalidInput)?;
        Ok(share)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97NonDrop,
    Fps29_97Drop,
    Fps30,
    Fps50,
    Fps59_94Drop,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97NonDrop | Self::Fps29_97Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Drop | Self::Fps59_94Drop)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps29_97Drop => 2,
            Self::Fps59_94Drop => 4,
            _ => 0,
        }
    }

    pub fn frames_to_ms(self, frames: u64) -> u64 {
        let (num, den): (u128, u128) = match self {
            Self::Fps23_976 => (1_001_000, 24_000),
            Self::Fps24 => (1_000, 24),
            Self::Fps25 => (1_000, 25),
            Self::Fps29_97NonDrop | Self::Fps29_97Drop => (1_001_000, 30_000),
            Self::Fps30 => (1_000, 30),
            Self::Fps50 => (1_000, 50),
            Self::Fps59_94Drop => (1_001_000, 60_000),
            Self::Fps60 => (1_000, 60),
        };
        let scaled = u128::from(frames)
            .saturating_mul(num)
            .saturating_add(den / 2);
        match u64::try_from(scaled / den) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps29_97NonDrop => "29.97NDF",
            Self::Fps29_97Drop => "29.97DF",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps59_94Drop => "59.94DF",
            Self::Fps60 => "60",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub fn frames_to_smpte(
    frame_index: u64,
    rate: SmpteFrameRate,
) -> Result<SmpteTimecode, CueExportError> {
    let fps = rate.nominal_fps();
    let adjusted = if rate.is_drop_frame() {
        let drop = rate.drop_frames_per_minute();
        let frames_per_min = fps * 60 - drop;
        let frames_per_10_min = fps * 600 - drop * 9;
        let d = frame_index / frames_per_10_min;
        let m = frame_index % frames_per_10_min;
        if m < drop {
            frame_index + drop * 9 * d
        } else {
            frame_index + drop * 9 * d + drop * ((m - drop) / frames_per_min)
        }
    } else {
        frame_index
    };

    let frames_per_hour = fps * 3600;
    let total_hours = adjusted / frames_per_hour;
    if total_hours > 23 {
        return Err(CueExportError::TimecodeOutOfRange(format!(
            "帧序号 {} 换算小时数为 {}，超出 00..23 范围",
            frame_index, total_hours
        )));
    }
    let rem_h = adjusted % frames_per_hour;
    let minutes = rem_h / (fps * 60);
    let rem_m = rem_h % (fps * 60);
    let seconds = rem_m / fps;
    let frames = rem_m % fps;

    Ok(SmpteTimecode {
        hours: total_hours as u8,
        minutes: minutes as u8,
        seconds: seconds as u8,
        frames: frames as u8,
        drop_frame: rate.is_drop_frame(),
    })
}

pub fn smpte_to_frames(tc: SmpteTimecode, rate: SmpteFrameRate) -> Result<u64, CueExportError> {
    let fps = rate.nominal_fps();
    if tc.hours > 23 {
        return Err(CueExportError::TimecodeOutOfRange(format!(
            "小时数 {} 超出 0..23 范围",
            tc.hours
        )));
    }
    if tc.minutes > 59 {
        return Err(CueExportError::TimecodeOutOfRange(format!(
            "分钟数 {} 超出 0..59 范围",
            tc.minutes
        )));
    }
    if tc.seconds > 59 {
        return Err(CueExportError::TimecodeOutOfRange(format!(
            "秒数 {} 超出 0..59 范围",
            tc.seconds
        )));
    }
    if u64::from(tc.frames) >= fps {
        return Err(CueExportError::TimecodeOutOfRange(format!(
            "帧号 {} 超出帧率 {} 的上限 {}",
            tc.frames,
            rate.as_code(),
            fps - 1
        )));
    }
    if rate.is_drop_frame() {
        let drop = rate.drop_frames_per_minute();
        if tc.seconds == 0 && tc.minutes % 10 != 0 && u64::from(tc.frames) < drop {
            return Err(CueExportError::TimecodeOutOfRange(format!(
                "丢帧时间码 {} 在非整十分钟的 00 秒处不允许出现帧号 {}",
                tc, tc.frames
            )));
        }
    }

    let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let raw_frames =
        (u64::from(tc.hours) * 3600 + u64::from(tc.minutes) * 60 + u64::from(tc.seconds)) * fps
            + u64::from(tc.frames);

    if rate.is_drop_frame() {
        let drop = rate.drop_frames_per_minute();
        let dropped_total = drop * (total_minutes - total_minutes / 10);
        raw_frames
            .checked_sub(dropped_total)
            .ok_or_else(|| CueExportError::TimecodeOutOfRange("丢帧计算发生下溢".to_string()))
    } else {
        Ok(raw_frames)
    }
}

pub fn parse_smpte(raw: &str, rate: SmpteFrameRate) -> Result<SmpteTimecode, CueExportError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 11 {
        return Err(CueExportError::InvalidTimecodeFormat(format!(
            "时间码长度应为 11 字符（HH:MM:SS:FF），实际为：{}",
            trimmed
        )));
    }
    if bytes[2] != b':' || bytes[5] != b':' || (bytes[8] != b':' && bytes[8] != b';') {
        return Err(CueExportError::InvalidTimecodeFormat(format!(
            "时间码分隔符无效：{}",
            trimmed
        )));
    }
    let drop_frame = bytes[8] == b';';
    if drop_frame != rate.is_drop_frame() {
        return Err(CueExportError::InvalidTimecodeFormat(format!(
            "时间码丢帧标志与帧率 {} 不一致：{}",
            rate.as_code(),
            trimmed
        )));
    }
    let hours = parse_two_digits(&trimmed[0..2], "小时")?;
    let minutes = parse_two_digits(&trimmed[3..5], "分钟")?;
    let seconds = parse_two_digits(&trimmed[6..8], "秒")?;
    let frames = parse_two_digits(&trimmed[9..11], "帧")?;
    let tc = SmpteTimecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame,
    };
    let _ = smpte_to_frames(tc, rate)?;
    Ok(tc)
}

fn parse_two_digits(s: &str, label: &str) -> Result<u8, CueExportError> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CueExportError::InvalidTimecodeFormat(format!(
            "{}字段包含非数字字符：{}",
            label, s
        )));
    }
    s.parse::<u8>().map_err(|_| {
        CueExportError::InvalidTimecodeFormat(format!("{}字段无法解析为整数：{}", label, s))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u32,
    pub denominator: u32,
}

impl TimeSignature {
    pub fn validate(self) -> Result<(), CueExportError> {
        if self.numerator == 0 || self.numerator > 64 {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "拍号分子必须在 1 到 64 之间，实际为 {}",
                self.numerator
            )));
        }
        if !matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "拍号分母必须为 2 的幂（1/2/4/8/16/32），实际为 {}",
                self.denominator
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalGrid {
    pub tempo_bpm_milli: u64,
    pub time_signature: TimeSignature,
    pub ppq: u32,
    pub frame_rate: SmpteFrameRate,
}

impl MusicalGrid {
    pub fn validate(self) -> Result<(), CueExportError> {
        if self.tempo_bpm_milli < 10_000 || self.tempo_bpm_milli > 400_000 {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "速度（毫 BPM）必须在 10000 到 400000 之间，实际为 {}",
                self.tempo_bpm_milli
            )));
        }
        if self.ppq == 0 || self.ppq > 96_000 {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "每四分音符 tick 数（PPQ）必须在 1 到 96000 之间，实际为 {}",
                self.ppq
            )));
        }
        self.time_signature.validate()
    }

    pub fn ticks_per_beat(self) -> u64 {
        u64::from(self.ppq) * 4 / u64::from(self.time_signature.denominator)
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * u64::from(self.time_signature.numerator)
    }

    pub fn frame_to_musical(self, frame_index: u64) -> Result<MusicalPosition, CueExportError> {
        self.validate()?;
        let ms = self.frame_rate.frames_to_ms(frame_index);
        let total_ticks = u128::from(ms)
            .saturating_mul(u128::from(self.tempo_bpm_milli))
            .saturating_mul(u128::from(self.ppq))
            .saturating_add(30_000_000)
            / 60_000_000;
        let tpb = u128::from(self.ticks_per_beat());
        let tpbar = u128::from(self.ticks_per_bar());
        if tpb == 0 || tpbar == 0 {
            return Err(CueExportError::InvalidMusicalConfig(
                "每拍或每小节 tick 数不能为 0".to_string(),
            ));
        }
        let bar_idx = total_ticks / tpbar;
        let rem_bar = total_ticks % tpbar;
        let beat_idx = rem_bar / tpb;
        let tick = rem_bar % tpb;
        let bar = u32::try_from(bar_idx + 1)
            .map_err(|_| CueExportError::TimecodeOutOfRange("小节号超出 u32 上限".to_string()))?;
        let beat = u32::try_from(beat_idx + 1)
            .map_err(|_| CueExportError::TimecodeOutOfRange("拍号超出 u32 上限".to_string()))?;
        let tick = u32::try_from(tick)
            .map_err(|_| CueExportError::TimecodeOutOfRange("tick 超出 u32 上限".to_string()))?;
        Ok(MusicalPosition { bar, beat, tick })
    }

    pub fn musical_to_frame(self, pos: MusicalPosition) -> Result<u64, CueExportError> {
        self.validate()?;
        if pos.bar == 0 || pos.beat == 0 || pos.beat > self.time_signature.numerator {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "小节节拍位置无效：{}",
                pos
            )));
        }
        let tpb = self.ticks_per_beat();
        if u64::from(pos.tick) >= tpb {
            return Err(CueExportError::InvalidMusicalConfig(format!(
                "tick 值 {} 超出每拍上限 {}",
                pos.tick,
                tpb - 1
            )));
        }
        let total_ticks = u128::from(pos.bar - 1) * u128::from(self.ticks_per_bar())
            + u128::from(pos.beat - 1) * u128::from(tpb)
            + u128::from(pos.tick);
        let denom_ms = u128::from(self.tempo_bpm_milli) * u128::from(self.ppq);
        let ms = (total_ticks * 60_000_000 + denom_ms / 2) / denom_ms;
        let (num, den): (u128, u128) = match self.frame_rate {
            SmpteFrameRate::Fps23_976 => (24_000, 1_001_000),
            SmpteFrameRate::Fps24 => (24, 1_000),
            SmpteFrameRate::Fps25 => (25, 1_000),
            SmpteFrameRate::Fps29_97NonDrop | SmpteFrameRate::Fps29_97Drop => (30_000, 1_001_000),
            SmpteFrameRate::Fps30 => (30, 1_000),
            SmpteFrameRate::Fps50 => (50, 1_000),
            SmpteFrameRate::Fps59_94Drop => (60_000, 1_001_000),
            SmpteFrameRate::Fps60 => (60, 1_000),
        };
        let frames = (ms * num + den / 2) / den;
        u64::try_from(frames).map_err(|_| {
            CueExportError::TimecodeOutOfRange("小节换算帧序号超出 u64 上限".to_string())
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick: u32,
}

impl fmt::Display for MusicalPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

pub fn parse_musical_position(raw: &str) -> Result<MusicalPosition, CueExportError> {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    if parts.len() != 3 {
        return Err(CueExportError::InvalidMusicalConfig(format!(
            "小节位置格式应为 小节.拍.tick，实际为：{}",
            raw
        )));
    }
    let bar = parts[0].parse::<u32>().map_err(|_| {
        CueExportError::InvalidMusicalConfig(format!("小节号无法解析为整数：{}", parts[0]))
    })?;
    let beat = parts[1].parse::<u32>().map_err(|_| {
        CueExportError::InvalidMusicalConfig(format!("拍号无法解析为整数：{}", parts[1]))
    })?;
    let tick = parts[2].parse::<u32>().map_err(|_| {
        CueExportError::InvalidMusicalConfig(format!("tick 无法解析为整数：{}", parts[2]))
    })?;
    if bar == 0 || beat == 0 {
        return Err(CueExportError::InvalidMusicalConfig(
            "小节号与拍号必须从 1 开始".to_string(),
        ));
    }
    Ok(MusicalPosition { bar, beat, tick })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualPosition {
    pub smpte: SmpteTimecode,
    pub musical: MusicalPosition,
    pub frame_index: u64,
    pub elapsed_ms: u64,
}

pub fn resolve_dual_position(
    frame_index: u64,
    grid: MusicalGrid,
) -> Result<DualPosition, CueExportError> {
    let smpte = frames_to_smpte(frame_index, grid.frame_rate)?;
    let musical = grid.frame_to_musical(frame_index)?;
    let elapsed_ms = grid.frame_rate.frames_to_ms(frame_index);
    Ok(DualPosition {
        smpte,
        musical,
        frame_index,
        elapsed_ms,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerCueEntry {
    pub cue_id: String,
    pub sequence_no: u32,
    pub title: String,
    pub kind: MarkerKind,
    pub usage: CueUsage,
    pub start_frame: u64,
    pub end_frame: u64,
    pub color_hex: String,
    pub track_name: String,
    pub reel_name: String,
    pub composer_note: String,
    pub isrc: String,
    pub catalog_code: String,
    pub rights_shares: Vec<RightsShare>,
    pub tags: BTreeSet<String>,
}

impl MarkerCueEntry {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn validate(&self) -> Result<(), CueExportError> {
        if self.cue_id.trim().is_empty() {
            return Err(CueExportError::InvalidInput(
                "提示条目 ID 不能为空".to_string(),
            ));
        }
        if self.title.trim().is_empty() {
            return Err(CueExportError::InvalidInput(format!(
                "提示条目 {} 的标题不能为空",
                self.cue_id
            )));
        }
        if self.sequence_no == 0 {
            return Err(CueExportError::InvalidInput(format!(
                "提示条目 {} 的序号必须大于 0",
                self.cue_id
            )));
        }
        if self.end_frame < self.start_frame {
            return Err(CueExportError::InvalidInput(format!(
                "提示条目 {} 结束帧 {} 早于起始帧 {}",
                self.cue_id, self.end_frame, self.start_frame
            )));
        }
        if matches!(self.kind, MarkerKind::PointMarker | MarkerKind::SyncHit)
            && self.end_frame != self.start_frame
        {
            return Err(CueExportError::InvalidInput(format!(
                "点标记或同步点 {} 的起止帧必须相等",
                self.cue_id
            )));
        }
        if self.kind.is_range() && self.end_frame == self.start_frame {
            return Err(CueExportError::InvalidInput(format!(
                "区间类标记 {} 的持续帧数必须大于 0",
                self.cue_id
            )));
        }
        if !is_valid_hex_color(&self.color_hex) {
            return Err(CueExportError::InvalidInput(format!(
                "提示条目 {} 的颜色值无效，应为 #RRGGBB：{}",
                self.cue_id, self.color_hex
            )));
        }
        if self.reel_name.trim().is_empty() {
            return Err(CueExportError::InvalidInput(format!(
                "提示条目 {} 的卷名不能为空",
                self.cue_id
            )));
        }
        for tag in &self.tags {
            if tag.trim().is_empty() || tag.contains(';') {
                return Err(CueExportError::InvalidInput(format!(
                    "提示条目 {} 包含非法标签：{}",
                    self.cue_id, tag
                )));
            }
        }
        Ok(())
    }
}

fn is_valid_hex_color(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RightsValidationIssue {
    pub cue_id: String,
    pub message: String,
}

pub fn validate_rights_shares(entries: &[MarkerCueEntry]) -> Vec<RightsValidationIssue> {
    let mut issues = Vec::new();
    for entry in entries {
        if entry.rights_shares.is_empty() {
            if entry.kind.is_range() {
                issues.push(RightsValidationIssue {
                    cue_id: entry.cue_id.clone(),
                    message: "区间提示条目缺少版权归属信息".to_string(),
                });
            }
            continue;
        }
        let mut total_bps: u32 = 0;
        let mut seen = BTreeSet::new();
        for share in &entry.rights_shares {
            if let Err(msg) = share.validate() {
                issues.push(RightsValidationIssue {
                    cue_id: entry.cue_id.clone(),
                    message: msg,
                });
                continue;
            }
            let key = (share.holder_name.trim().to_string(), share.role);
            if !seen.insert(key) {
                issues.push(RightsValidationIssue {
                    cue_id: entry.cue_id.clone(),
                    message: format!(
                        "权利人 {} 在角色 {} 上存在重复登记",
                        share.holder_name.trim(),
                        share.role.as_code()
                    ),
                });
            }
            total_bps = total_bps.saturating_add(share.share_bps);
        }
        if total_bps != 10_000 {
            issues.push(RightsValidationIssue {
                cue_id: entry.cue_id.clone(),
                message: format!(
                    "版权总份额必须等于 10000 基点（100.00%），实际为 {}",
                    total_bps
                ),
            });
        }
    }
    issues
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConflict {
    pub first_cue_id: String,
    pub second_cue_id: String,
    pub overlap_start_frame: u64,
    pub overlap_end_frame: u64,
    pub overlap_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetSummary {
    pub total_entries: usize,
    pub point_marker_count: usize,
    pub range_cue_count: usize,
    pub counts_by_kind: BTreeMap<String, usize>,
    pub counts_by_usage: BTreeMap<String, usize>,
    pub total_cue_frames: u64,
    pub total_cue_ms: u64,
    pub merged_coverage_frames: u64,
    pub merged_coverage_ms: u64,
    pub overlaps: Vec<OverlapConflict>,
    pub holder_weighted_ms_bps: BTreeMap<String, u128>,
    pub pro_weighted_ms_bps: BTreeMap<String, u128>,
    pub rights_issues: Vec<RightsValidationIssue>,
}

pub fn summarize_cue_sheet(
    entries: &[MarkerCueEntry],
    rate: SmpteFrameRate,
) -> Result<CueSheetSummary, CueExportError> {
    let mut seen_ids = BTreeSet::new();
    let mut seen_seq = BTreeSet::new();
    let mut counts_by_kind = BTreeMap::new();
    let mut counts_by_usage = BTreeMap::new();
    let mut point_marker_count = 0usize;
    let mut range_cue_count = 0usize;
    let mut total_cue_frames = 0u64;
    let mut total_cue_ms = 0u64;
    let mut intervals: Vec<(u64, u64, &str)> = Vec::new();
    let mut holder_weighted_ms_bps: BTreeMap<String, u128> = BTreeMap::new();
    let mut pro_weighted_ms_bps: BTreeMap<String, u128> = BTreeMap::new();

    for entry in entries {
        entry.validate()?;
        if !seen_ids.insert(entry.cue_id.as_str()) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目 ID 重复：{}",
                entry.cue_id
            )));
        }
        if !seen_seq.insert(entry.sequence_no) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目序号重复：{}",
                entry.sequence_no
            )));
        }
        *counts_by_kind
            .entry(entry.kind.as_code().to_string())
            .or_insert(0) += 1;
        *counts_by_usage
            .entry(entry.usage.as_code().to_string())
            .or_insert(0) += 1;

        let dur_frames = entry.duration_frames();
        let dur_ms = rate.frames_to_ms(dur_frames);
        total_cue_frames = total_cue_frames.saturating_add(dur_frames);
        total_cue_ms = total_cue_ms.saturating_add(dur_ms);

        if entry.kind.is_range() {
            range_cue_count += 1;
            intervals.push((entry.start_frame, entry.end_frame, entry.cue_id.as_str()));
        } else {
            point_marker_count += 1;
        }

        for share in &entry.rights_shares {
            let weight = u128::from(dur_ms).saturating_mul(u128::from(share.share_bps));
            *holder_weighted_ms_bps
                .entry(share.holder_name.trim().to_string())
                .or_insert(0) += weight;
            *pro_weighted_ms_bps
                .entry(share.pro_name.trim().to_string())
                .or_insert(0) += weight;
        }
    }

    intervals.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut overlaps = Vec::new();
    let mut merged_coverage_frames = 0u64;
    let mut cur_start = 0u64;
    let mut cur_end = 0u64;
    let mut cur_id = "";
    let mut has_active = false;

    for (start, end, id) in intervals {
        if !has_active {
            cur_start = start;
            cur_end = end;
            cur_id = id;
            has_active = true;
            continue;
        }
        if start < cur_end {
            let overlap_end = end.min(cur_end);
            let overlap_frames = overlap_end.saturating_sub(start);
            overlaps.push(OverlapConflict {
                first_cue_id: cur_id.to_string(),
                second_cue_id: id.to_string(),
                overlap_start_frame: start,
                overlap_end_frame: overlap_end,
                overlap_ms: rate.frames_to_ms(overlap_frames),
            });
            if end > cur_end {
                cur_end = end;
                cur_id = id;
            }
        } else {
            merged_coverage_frames =
                merged_coverage_frames.saturating_add(cur_end.saturating_sub(cur_start));
            cur_start = start;
            cur_end = end;
            cur_id = id;
        }
    }
    if has_active {
        merged_coverage_frames =
            merged_coverage_frames.saturating_add(cur_end.saturating_sub(cur_start));
    }

    let merged_coverage_ms = rate.frames_to_ms(merged_coverage_frames);
    let rights_issues = validate_rights_shares(entries);

    Ok(CueSheetSummary {
        total_entries: entries.len(),
        point_marker_count,
        range_cue_count,
        counts_by_kind,
        counts_by_usage,
        total_cue_frames,
        total_cue_ms,
        merged_coverage_frames,
        merged_coverage_ms,
        overlaps,
        holder_weighted_ms_bps,
        pro_weighted_ms_bps,
        rights_issues,
    })
}

pub fn escape_csv_field(field: &str) -> String {
    let needs_quotes = field
        .bytes()
        .any(|b| b == b',' || b == b'"' || b == b'\r' || b == b'\n');
    if !needs_quotes {
        return field.to_string();
    }
    let mut out = String::with_capacity(field.len() + 2);
    out.push('"');
    for ch in field.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

pub fn parse_rfc4180_csv(input: &str) -> Result<Vec<Vec<String>>, CueExportError> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut field_started_quoted = false;
    let mut chars = input.chars().peekable();
    let mut line = 1usize;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                if ch == '\n' {
                    line += 1;
                } else if ch == '\r' && chars.peek() != Some(&'\n') {
                    line += 1;
                }
                current_field.push(ch);
            }
            continue;
        }

        match ch {
            '"' => {
                if current_field.is_empty() && !field_started_quoted {
                    in_quotes = true;
                    field_started_quoted = true;
                } else {
                    return Err(CueExportError::CsvParseError {
                        line,
                        detail: "未转义的双引号出现在字段中间".to_string(),
                    });
                }
            }
            ',' => {
                current_row.push(std::mem::take(&mut current_field));
                field_started_quoted = false;
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                }
                current_row.push(std::mem::take(&mut current_field));
                rows.push(std::mem::take(&mut current_row));
                field_started_quoted = false;
                line += 1;
            }
            '\n' => {
                current_row.push(std::mem::take(&mut current_field));
                rows.push(std::mem::take(&mut current_row));
                field_started_quoted = false;
                line += 1;
            }
            other => {
                if field_started_quoted {
                    return Err(CueExportError::CsvParseError {
                        line,
                        detail: "闭合双引号后出现多余字符".to_string(),
                    });
                }
                current_field.push(other);
            }
        }
    }

    if in_quotes {
        return Err(CueExportError::CsvParseError {
            line,
            detail: "文件结束时存在未闭合的双引号".to_string(),
        });
    }

    if !current_field.is_empty() || !current_row.is_empty() || field_started_quoted {
        current_row.push(current_field);
        rows.push(current_row);
    }

    Ok(rows)
}

fn cue_csv_header() -> [&'static str; 18] {
    [
        "cue_id",
        "sequence_no",
        "title",
        "kind",
        "usage",
        "start_smpte",
        "end_smpte",
        "start_bar_beat_tick",
        "end_bar_beat_tick",
        "duration_ms",
        "color_hex",
        "track_name",
        "reel_name",
        "composer_note",
        "isrc",
        "catalog_code",
        "rights_shares",
        "tags",
    ]
}

pub fn serialize_cue_sheet_csv(
    entries: &[MarkerCueEntry],
    grid: MusicalGrid,
) -> Result<String, CueExportError> {
    grid.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut seen_seq = BTreeSet::new();
    let mut out = String::new();
    let header = cue_csv_header();
    out.push_str(&header.join(","));
    out.push_str("\r\n");

    for entry in entries {
        entry.validate()?;
        if !seen_ids.insert(entry.cue_id.as_str()) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目 ID 重复：{}",
                entry.cue_id
            )));
        }
        if !seen_seq.insert(entry.sequence_no) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目序号重复：{}",
                entry.sequence_no
            )));
        }
        let start_dual = resolve_dual_position(entry.start_frame, grid)?;
        let end_dual = resolve_dual_position(entry.end_frame, grid)?;
        let duration_ms = grid.frame_rate.frames_to_ms(entry.duration_frames());
        let rights_str = entry
            .rights_shares
            .iter()
            .map(RightsShare::format_compact)
            .collect::<Vec<_>>()
            .join(";");
        let tags_str = entry.tags.iter().cloned().collect::<Vec<_>>().join(";");

        let fields = [
            entry.cue_id.clone(),
            entry.sequence_no.to_string(),
            entry.title.clone(),
            entry.kind.as_code().to_string(),
            entry.usage.as_code().to_string(),
            start_dual.smpte.to_string(),
            end_dual.smpte.to_string(),
            start_dual.musical.to_string(),
            end_dual.musical.to_string(),
            duration_ms.to_string(),
            entry.color_hex.clone(),
            entry.track_name.clone(),
            entry.reel_name.clone(),
            entry.composer_note.clone(),
            entry.isrc.clone(),
            entry.catalog_code.clone(),
            rights_str,
            tags_str,
        ];
        let line = fields
            .iter()
            .map(|v| escape_csv_field(v))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push_str("\r\n");
    }

    Ok(out)
}

pub fn parse_cue_sheet_csv(
    csv_text: &str,
    grid: MusicalGrid,
) -> Result<Vec<MarkerCueEntry>, CueExportError> {
    grid.validate()?;
    let rows = parse_rfc4180_csv(csv_text)?;
    let Some(header_row) = rows.first() else {
        return Err(CueExportError::CsvParseError {
            line: 1,
            detail: "CSV 内容为空，缺少表头行".to_string(),
        });
    };
    let required_cols = cue_csv_header();
    if header_row.len() != required_cols.len()
        || header_row
            .iter()
            .zip(required_cols.iter())
            .any(|(got, exp)| got != exp)
    {
        return Err(CueExportError::CsvParseError {
            line: 1,
            detail: "CSV 表头与提示表导出规范不匹配".to_string(),
        });
    }

    let mut entries = Vec::with_capacity(rows.len().saturating_sub(1));
    let mut seen_ids = BTreeSet::new();
    let mut seen_seq = BTreeSet::new();

    for (idx, row) in rows.iter().enumerate().skip(1) {
        let line = idx + 1;
        if row.len() != required_cols.len() {
            return Err(CueExportError::CsvParseError {
                line,
                detail: format!("列数应为 {}，实际为 {}", required_cols.len(), row.len()),
            });
        }
        let sequence_no = row[1]
            .parse::<u32>()
            .map_err(|_| CueExportError::CsvParseError {
                line,
                detail: format!("序号无法解析为正整数：{}", row[1]),
            })?;
        let kind = MarkerKind::parse_code(&row[3])?;
        let usage = CueUsage::parse_code(&row[4])?;
        let start_tc = parse_smpte(&row[5], grid.frame_rate)?;
        let end_tc = parse_smpte(&row[6], grid.frame_rate)?;
        let _ = parse_musical_position(&row[7])?;
        let _ = parse_musical_position(&row[8])?;
        let start_frame = smpte_to_frames(start_tc, grid.frame_rate)?;
        let end_frame = smpte_to_frames(end_tc, grid.frame_rate)?;

        let rights_shares = if row[16].trim().is_empty() {
            Vec::new()
        } else {
            row[16]
                .split(';')
                .map(RightsShare::parse_compact)
                .collect::<Result<Vec<_>, _>>()?
        };
        let tags = if row[17].trim().is_empty() {
            BTreeSet::new()
        } else {
            row[17]
                .split(';')
                .map(|s| s.trim().to_string())
                .collect::<BTreeSet<_>>()
        };

        let entry = MarkerCueEntry {
            cue_id: row[0].clone(),
            sequence_no,
            title: row[2].clone(),
            kind,
            usage,
            start_frame,
            end_frame,
            color_hex: row[10].clone(),
            track_name: row[11].clone(),
            reel_name: row[12].clone(),
            composer_note: row[13].clone(),
            isrc: row[14].clone(),
            catalog_code: row[15].clone(),
            rights_shares,
            tags,
        };
        entry.validate()?;
        if !seen_ids.insert(entry.cue_id.clone()) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目 ID 重复：{}",
                entry.cue_id
            )));
        }
        if !seen_seq.insert(entry.sequence_no) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目序号重复：{}",
                entry.sequence_no
            )));
        }
        entries.push(entry);
    }

    Ok(entries)
}

pub fn serialize_edl(
    project_title: &str,
    entries: &[MarkerCueEntry],
    grid: MusicalGrid,
) -> Result<String, CueExportError> {
    if project_title.trim().is_empty() {
        return Err(CueExportError::InvalidInput(
            "EDL 工程标题不能为空".to_string(),
        ));
    }
    grid.validate()?;
    let mut out = String::new();
    out.push_str(&format!("TITLE: {}\r\n", project_title.trim()));
    if grid.frame_rate.is_drop_frame() {
        out.push_str("FCM: DROP FRAME\r\n");
    } else {
        out.push_str("FCM: NON-DROP FRAME\r\n");
    }
    out.push_str("\r\n");

    let mut seen_ids = BTreeSet::new();
    let mut seen_seq = BTreeSet::new();

    for entry in entries {
        entry.validate()?;
        if !seen_ids.insert(entry.cue_id.as_str()) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目 ID 重复：{}",
                entry.cue_id
            )));
        }
        if !seen_seq.insert(entry.sequence_no) {
            return Err(CueExportError::DuplicateIdentifier(format!(
                "提示条目序号重复：{}",
                entry.sequence_no
            )));
        }
        let start_dual = resolve_dual_position(entry.start_frame, grid)?;
        let end_dual = resolve_dual_position(entry.end_frame, grid)?;
        let src_in = frames_to_smpte(0, grid.frame_rate)?;
        let src_out = frames_to_smpte(entry.duration_frames(), grid.frame_rate)?;
        let reel = format!("{:<8}", entry.reel_name.trim());
        out.push_str(&format!(
            "{:03}  {} AA/V  C        {} {} {} {}\r\n",
            entry.sequence_no, reel, src_in, src_out, start_dual.smpte, end_dual.smpte
        ));
        out.push_str(&format!("* FROM CLIP NAME: {}\r\n", entry.title.trim()));
        out.push_str(&format!(
            "* CUE_META: {}|{}|{}|{}\r\n",
            entry.cue_id,
            entry.kind.as_code(),
            entry.usage.as_code(),
            entry.color_hex
        ));
        out.push_str(&format!(
            "* BAR_RANGE: {} -> {}\r\n",
            start_dual.musical, end_dual.musical
        ));
        if !entry.rights_shares.is_empty() {
            let rights_str = entry
                .rights_shares
                .iter()
                .map(RightsShare::format_compact)
                .collect::<Vec<_>>()
                .join(";");
            out.push_str(&format!("* RIGHTS: {}\r\n", rights_str));
        }
        out.push_str("\r\n");
    }

    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBundle {
    pub csv: String,
    pub edl: String,
    pub summary: CueSheetSummary,
}

pub fn export_project_cue_bundle(
    project_title: &str,
    entries: &[MarkerCueEntry],
    grid: MusicalGrid,
    strict_rights: bool,
) -> Result<ExportBundle, CueExportError> {
    let summary = summarize_cue_sheet(entries, grid.frame_rate)?;
    if strict_rights && !summary.rights_issues.is_empty() {
        return Err(CueExportError::RightsValidationFailed(
            summary.rights_issues,
        ));
    }
    let csv = serialize_cue_sheet_csv(entries, grid)?;
    let edl = serialize_edl(project_title, entries, grid)?;
    Ok(ExportBundle { csv, edl, summary })
}

#[cfg(test)]
mod tests;
