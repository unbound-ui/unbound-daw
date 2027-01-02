use core::cmp::Reverse;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MICROS_PER_SECOND: u64 = 1_000_000;
const MICROS_PER_MILLI: u64 = 1_000;
const MICROS_PER_MINUTE: u64 = 60_000_000;
const MICROS_PER_HOUR: u64 = 3_600_000_000;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_BPM_MILLI: u32 = 120_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotePadError {
    EmptyNoteTitle,
    DuplicateNoteId(u64),
    NoteNotFound(u64),
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidTempoBpm(u32),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidBarNumber(u32),
    InvalidBeatNumber { bar: u32, beat: u32, max_beats: u32 },
    InvalidTickNumber { tick: u32, ppq: u32 },
    InvalidTimecodeComponent(String),
    InvalidRangeOrder { start_micros: u64, end_micros: u64 },
    InvalidRippleOperation(String),
    EmptyReferenceId(String),
    QueryLimitZero,
}

impl fmt::Display for NotePadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteTitle => write!(f, "记事本条目标题不能为空"),
            Self::DuplicateNoteId(id) => write!(f, "记事本条目编号重复：{}", id),
            Self::NoteNotFound(id) => write!(f, "未找到指定编号的记事本条目：{}", id),
            Self::InvalidPpq(ppq) => write!(f, "无效的四分音符脉冲精度：{}", ppq),
            Self::InvalidSampleRate(sr) => write!(f, "无效的工程采样率：{}", sr),
            Self::InvalidTempoBpm(bpm) => write!(f, "无效的曲速毫拍值：{}", bpm),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号配置：{}/{}", numerator, denominator),
            Self::InvalidBarNumber(bar) => write!(f, "小节号必须大于零，当前为：{}", bar),
            Self::InvalidBeatNumber {
                bar,
                beat,
                max_beats,
            } => write!(
                f,
                "第 {} 小节的拍号 {} 超出有效范围（1..={}）",
                bar, beat, max_beats
            ),
            Self::InvalidTickNumber { tick, ppq } => {
                write!(f, "脉冲偏移 {} 超出每拍上限 {}", tick, ppq)
            }
            Self::InvalidTimecodeComponent(detail) => write!(f, "时间码语法错误：{}", detail),
            Self::InvalidRangeOrder {
                start_micros,
                end_micros,
            } => write!(
                f,
                "时间区间起止顺序无效：起点 {} 微秒晚于终点 {} 微秒",
                start_micros, end_micros
            ),
            Self::InvalidRippleOperation(detail) => write!(f, "波纹编辑参数无效：{}", detail),
            Self::EmptyReferenceId(kind) => write!(f, "引用标识不能为空，类型：{}", kind),
            Self::QueryLimitZero => write!(f, "检索结果数量上限必须大于零"),
        }
    }
}

impl std::error::Error for NotePadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
}

impl TextSpan {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.start >= self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
    Fps60,
}

impl FrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn frame_duration_micros(self) -> u64 {
        match self {
            Self::Fps24 => 41_667,
            Self::Fps25 => 40_000,
            Self::Fps2997Drop => 33_367,
            Self::Fps30 => 33_333,
            Self::Fps60 => 16_667,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub millis: u16,
    pub frames: Option<u8>,
    pub has_hours_field: bool,
}

impl Timecode {
    pub fn to_micros(self, frame_rate: FrameRate) -> u64 {
        let base = u64::from(self.hours)
            .saturating_mul(MICROS_PER_HOUR)
            .saturating_add(u64::from(self.minutes).saturating_mul(MICROS_PER_MINUTE))
            .saturating_add(u64::from(self.seconds).saturating_mul(MICROS_PER_SECOND));
        match self.frames {
            Some(fr) => {
                let frame_us = u64::from(fr).saturating_mul(frame_rate.frame_duration_micros());
                base.saturating_add(frame_us)
            }
            None => base.saturating_add(u64::from(self.millis).saturating_mul(MICROS_PER_MILLI)),
        }
    }

    pub fn from_micros(
        micros: u64,
        frame_rate: FrameRate,
        use_frames: bool,
        force_hours: bool,
        include_millis: bool,
    ) -> Self {
        let total_secs = micros / MICROS_PER_SECOND;
        let rem_micros = micros % MICROS_PER_SECOND;
        let hours = (total_secs / 3600) as u32;
        let minutes = ((total_secs % 3600) / 60) as u8;
        let seconds = (total_secs % 60) as u8;
        let has_hours_field = force_hours || hours > 0 || use_frames;
        if use_frames {
            let max_fr = frame_rate.nominal_fps().saturating_sub(1);
            let mut fr = (rem_micros / frame_rate.frame_duration_micros()) as u32;
            if fr > max_fr {
                fr = max_fr;
            }
            if frame_rate.is_drop_frame() && seconds == 0 && (minutes % 10 != 0) && fr < 2 {
                fr = 2;
            }
            Self {
                hours,
                minutes,
                seconds,
                millis: 0,
                frames: Some(fr as u8),
                has_hours_field: true,
            }
        } else {
            let millis = if include_millis || rem_micros >= MICROS_PER_MILLI {
                (rem_micros / MICROS_PER_MILLI) as u16
            } else {
                0
            };
            Self {
                hours,
                minutes,
                seconds,
                millis,
                frames: None,
                has_hours_field,
            }
        }
    }

    pub fn format_canonical(self, include_millis_when_zero: bool) -> String {
        match self.frames {
            Some(fr) => format!(
                "{:02}:{:02}:{:02}:{:02}",
                self.hours, self.minutes, self.seconds, fr
            ),
            None => {
                let show_ms = include_millis_when_zero || self.millis > 0;
                if self.has_hours_field || self.hours > 0 {
                    if show_ms {
                        format!(
                            "{:02}:{:02}:{:02}.{:03}",
                            self.hours, self.minutes, self.seconds, self.millis
                        )
                    } else {
                        format!("{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds)
                    }
                } else if show_ms {
                    format!("{:02}:{:02}.{:03}", self.minutes, self.seconds, self.millis)
                } else {
                    format!("{:02}:{:02}", self.minutes, self.seconds)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat: u32,
    pub tick: u32,
    pub has_tick_field: bool,
    pub has_at_prefix: bool,
}

impl BarBeatTick {
    pub fn format_canonical(self) -> String {
        let prefix = if self.has_at_prefix { "@" } else { "" };
        if self.has_tick_field || self.tick > 0 {
            format!("{}{}.{}.{:03}", prefix, self.bar, self.beat, self.tick)
        } else {
            format!("{}{}.{}", prefix, self.bar, self.beat)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoSegment {
    pub start_bar: u32,
    pub bpm_milli: u32,
    pub numerator: u8,
    pub denominator: u8,
}

impl TempoSegment {
    pub fn validate(&self) -> Result<(), NotePadError> {
        if self.start_bar == 0 {
            return Err(NotePadError::InvalidBarNumber(0));
        }
        if self.bpm_milli < 10_000 || self.bpm_milli > 999_000 {
            return Err(NotePadError::InvalidTempoBpm(self.bpm_milli));
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || !valid_denom {
            return Err(NotePadError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> u64 {
        u64::from(ppq).saturating_mul(4) / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq)
            .saturating_mul(u64::from(self.numerator))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClock {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub frame_rate: FrameRate,
    segments: BTreeMap<u32, TempoSegment>,
}

impl TimelineClock {
    pub fn new(
        ppq: u32,
        sample_rate_hz: u32,
        frame_rate: FrameRate,
        initial_bpm_milli: u32,
        numerator: u8,
        denominator: u8,
    ) -> Result<Self, NotePadError> {
        if ppq == 0 {
            return Err(NotePadError::InvalidPpq(ppq));
        }
        if sample_rate_hz == 0 {
            return Err(NotePadError::InvalidSampleRate(sample_rate_hz));
        }
        let seg = TempoSegment {
            start_bar: 1,
            bpm_milli: initial_bpm_milli,
            numerator,
            denominator,
        };
        seg.validate()?;
        let mut segments = BTreeMap::new();
        segments.insert(1, seg);
        Ok(Self {
            ppq,
            sample_rate_hz,
            frame_rate,
            segments,
        })
    }

    pub fn standard_default() -> Self {
        let mut segments = BTreeMap::new();
        segments.insert(
            1,
            TempoSegment {
                start_bar: 1,
                bpm_milli: DEFAULT_BPM_MILLI,
                numerator: 4,
                denominator: 4,
            },
        );
        Self {
            ppq: DEFAULT_PPQ,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            frame_rate: FrameRate::Fps30,
            segments,
        }
    }

    pub fn add_tempo_change(&mut self, segment: TempoSegment) -> Result<(), NotePadError> {
        segment.validate()?;
        self.segments.insert(segment.start_bar, segment);
        Ok(())
    }

    pub fn segments(&self) -> Vec<TempoSegment> {
        self.segments.values().copied().collect()
    }

    pub fn segment_for_bar(&self, bar: u32) -> Result<TempoSegment, NotePadError> {
        if bar == 0 {
            return Err(NotePadError::InvalidBarNumber(0));
        }
        let mut active = None;
        for (&start_bar, &seg) in &self.segments {
            if start_bar <= bar {
                active = Some(seg);
            } else {
                break;
            }
        }
        match active {
            Some(seg) => Ok(seg),
            None => Err(NotePadError::InvalidBarNumber(bar)),
        }
    }

    pub fn bbt_to_ticks(&self, bbt: BarBeatTick) -> Result<u64, NotePadError> {
        if bbt.bar == 0 {
            return Err(NotePadError::InvalidBarNumber(0));
        }
        let target_seg = self.segment_for_bar(bbt.bar)?;
        let max_beats = u32::from(target_seg.numerator);
        if bbt.beat == 0 || bbt.beat > max_beats {
            return Err(NotePadError::InvalidBeatNumber {
                bar: bbt.bar,
                beat: bbt.beat,
                max_beats,
            });
        }
        let beat_ticks = target_seg.ticks_per_beat(self.ppq) as u32;
        if bbt.tick >= beat_ticks {
            return Err(NotePadError::InvalidTickNumber {
                tick: bbt.tick,
                ppq: beat_ticks,
            });
        }
        let seg_list: Vec<TempoSegment> = self.segments.values().copied().collect();
        let mut total_ticks: u64 = 0;
        for (idx, seg) in seg_list.iter().enumerate() {
            if seg.start_bar >= bbt.bar {
                break;
            }
            let next_bar = match seg_list.get(idx + 1) {
                Some(next) if next.start_bar < bbt.bar => next.start_bar,
                _ => bbt.bar,
            };
            let bars_in_seg = u64::from(next_bar.saturating_sub(seg.start_bar));
            total_ticks =
                total_ticks.saturating_add(bars_in_seg.saturating_mul(seg.ticks_per_bar(self.ppq)));
        }
        let beat_offset = u64::from(bbt.beat.saturating_sub(1))
            .saturating_mul(target_seg.ticks_per_beat(self.ppq));
        Ok(total_ticks
            .saturating_add(beat_offset)
            .saturating_add(u64::from(bbt.tick)))
    }

    pub fn ticks_to_bbt(
        &self,
        ticks: u64,
        has_tick_field: bool,
        has_at_prefix: bool,
    ) -> BarBeatTick {
        let seg_list: Vec<TempoSegment> = self.segments.values().copied().collect();
        let mut remaining = ticks;
        let mut current_bar: u32 = 1;
        let mut active_seg = match seg_list.first() {
            Some(s) => *s,
            None => TempoSegment {
                start_bar: 1,
                bpm_milli: DEFAULT_BPM_MILLI,
                numerator: 4,
                denominator: 4,
            },
        };
        for (idx, seg) in seg_list.iter().enumerate() {
            active_seg = *seg;
            current_bar = seg.start_bar;
            if let Some(next) = seg_list.get(idx + 1) {
                let bars_span = u64::from(next.start_bar.saturating_sub(seg.start_bar));
                let span_ticks = bars_span.saturating_mul(seg.ticks_per_bar(self.ppq));
                if remaining >= span_ticks {
                    remaining = remaining.saturating_sub(span_ticks);
                    continue;
                }
            }
            break;
        }
        let tpb_bar = active_seg.ticks_per_bar(self.ppq).max(1);
        let tpb_beat = active_seg.ticks_per_beat(self.ppq).max(1);
        let extra_bars = (remaining / tpb_bar) as u32;
        let rem_bar = remaining % tpb_bar;
        let beat = (rem_bar / tpb_beat) as u32 + 1;
        let tick = (rem_bar % tpb_beat) as u32;
        BarBeatTick {
            bar: current_bar.saturating_add(extra_bars),
            beat,
            tick,
            has_tick_field,
            has_at_prefix,
        }
    }

    pub fn ticks_to_micros(&self, ticks: u64) -> u64 {
        let seg_list: Vec<TempoSegment> = self.segments.values().copied().collect();
        let mut remaining = ticks;
        let mut total_micros: u128 = 0;
        let ppq_u128 = u128::from(self.ppq.max(1));
        for (idx, seg) in seg_list.iter().enumerate() {
            let span_ticks = match seg_list.get(idx + 1) {
                Some(next) => {
                    let bars = u64::from(next.start_bar.saturating_sub(seg.start_bar));
                    bars.saturating_mul(seg.ticks_per_bar(self.ppq))
                }
                None => remaining,
            };
            let take = remaining.min(span_ticks);
            let num = u128::from(take).saturating_mul(60_000_000_000u128);
            let den = u128::from(seg.bpm_milli.max(1)).saturating_mul(ppq_u128);
            total_micros = total_micros.saturating_add((num + den / 2) / den);
            remaining = remaining.saturating_sub(take);
            if remaining == 0 {
                break;
            }
        }
        if total_micros > u128::from(u64::MAX) {
            u64::MAX
        } else {
            total_micros as u64
        }
    }

    pub fn micros_to_ticks(&self, micros: u64) -> u64 {
        let seg_list: Vec<TempoSegment> = self.segments.values().copied().collect();
        let mut remaining_us = u128::from(micros);
        let mut total_ticks: u64 = 0;
        let ppq_u128 = u128::from(self.ppq.max(1));
        for (idx, seg) in seg_list.iter().enumerate() {
            let bpm_u128 = u128::from(seg.bpm_milli.max(1));
            if let Some(next) = seg_list.get(idx + 1) {
                let bars = u64::from(next.start_bar.saturating_sub(seg.start_bar));
                let span_ticks = bars.saturating_mul(seg.ticks_per_bar(self.ppq));
                let seg_us = (u128::from(span_ticks).saturating_mul(60_000_000_000u128)
                    + (bpm_u128 * ppq_u128) / 2)
                    / (bpm_u128 * ppq_u128);
                if remaining_us >= seg_us {
                    remaining_us = remaining_us.saturating_sub(seg_us);
                    total_ticks = total_ticks.saturating_add(span_ticks);
                    continue;
                }
            }
            let num = remaining_us
                .saturating_mul(bpm_u128)
                .saturating_mul(ppq_u128);
            let den = 60_000_000_000u128;
            let extra_ticks = ((num + den / 2) / den) as u64;
            total_ticks = total_ticks.saturating_add(extra_ticks);
            break;
        }
        total_ticks
    }

    pub fn micros_to_samples(&self, micros: u64) -> u64 {
        let num = u128::from(micros).saturating_mul(u128::from(self.sample_rate_hz));
        ((num + 500_000) / 1_000_000) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityRefKind {
    Track,
    Marker,
    Region,
}

impl EntityRefKind {
    pub fn prefix_label(&self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Marker => "marker",
            Self::Region => "region",
        }
    }

    pub fn zh_label(&self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::Marker => "标记",
            Self::Region => "区域",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityRefKey {
    pub kind: EntityRefKind,
    pub id: String,
}

impl EntityRefKey {
    pub fn new(kind: EntityRefKind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorStatus {
    Valid,
    OrphanedByRipple,
    ClampedAtCut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HyperlinkTarget {
    TimecodePoint {
        timecode: Timecode,
        micros: u64,
        include_millis: bool,
        status: AnchorStatus,
    },
    TimecodeRange {
        start: Timecode,
        end: Timecode,
        start_micros: u64,
        end_micros: u64,
        include_millis: bool,
        status: AnchorStatus,
    },
    MusicalPoint {
        bbt: BarBeatTick,
        ticks: u64,
        micros: u64,
        status: AnchorStatus,
    },
    MusicalRange {
        start: BarBeatTick,
        end: BarBeatTick,
        start_ticks: u64,
        end_ticks: u64,
        start_micros: u64,
        end_micros: u64,
        status: AnchorStatus,
    },
    EntityRef {
        kind: EntityRefKind,
        id: String,
        sigil: char,
    },
}

impl HyperlinkTarget {
    pub fn primary_micros(&self) -> Option<u64> {
        match self {
            Self::TimecodePoint { micros, .. } => Some(*micros),
            Self::TimecodeRange { start_micros, .. } => Some(*start_micros),
            Self::MusicalPoint { micros, .. } => Some(*micros),
            Self::MusicalRange { start_micros, .. } => Some(*start_micros),
            Self::EntityRef { .. } => None,
        }
    }

    pub fn end_micros(&self) -> Option<u64> {
        match self {
            Self::TimecodePoint { micros, .. } => Some(*micros),
            Self::TimecodeRange { end_micros, .. } => Some(*end_micros),
            Self::MusicalPoint { micros, .. } => Some(*micros),
            Self::MusicalRange { end_micros, .. } => Some(*end_micros),
            Self::EntityRef { .. } => None,
        }
    }

    pub fn status(&self) -> AnchorStatus {
        match self {
            Self::TimecodePoint { status, .. }
            | Self::TimecodeRange { status, .. }
            | Self::MusicalPoint { status, .. }
            | Self::MusicalRange { status, .. } => *status,
            Self::EntityRef { .. } => AnchorStatus::Valid,
        }
    }

    pub fn format_canonical(&self) -> String {
        match self {
            Self::TimecodePoint {
                timecode,
                include_millis,
                ..
            } => timecode.format_canonical(*include_millis),
            Self::TimecodeRange {
                start,
                end,
                include_millis,
                ..
            } => format!(
                "{}-{}",
                start.format_canonical(*include_millis),
                end.format_canonical(*include_millis)
            ),
            Self::MusicalPoint { bbt, .. } => bbt.format_canonical(),
            Self::MusicalRange { start, end, .. } => {
                format!("{}-{}", start.format_canonical(), end.format_canonical())
            }
            Self::EntityRef { kind, id, sigil } => {
                format!("{}{}:{}", sigil, kind.prefix_label(), id)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHyperlink {
    pub span: TextSpan,
    pub raw_text: String,
    pub target: HyperlinkTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseDiagnostic {
    pub span: TextSpan,
    pub raw_text: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseOutput {
    pub links: Vec<ParsedHyperlink>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

fn is_token_delimiter(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ',' | ';'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '"'
                | '\''
                | '，'
                | '。'
                | '；'
                | '！'
                | '？'
                | '（'
                | '）'
                | '【'
                | '】'
                | '、'
        )
}

fn trim_trailing_sentence_punct(s: &str) -> &str {
    s.trim_end_matches(|c: char| matches!(c, '.' | ':' | '!' | '?' | ';'))
}

fn parse_u32_exact(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

fn parse_single_timecode(raw: &str, frame_rate: FrameRate) -> Result<(Timecode, bool), String> {
    let (main_part, millis_opt) = match raw.split_once('.') {
        Some((left, right)) => {
            if right.is_empty() || right.len() > 3 || !right.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("时间码毫秒部分无效：{}", raw));
            }
            let raw_val = match right.parse::<u16>() {
                Ok(v) => v,
                Err(_) => return Err(format!("时间码毫秒数值溢出：{}", raw)),
            };
            let scaled = match right.len() {
                1 => raw_val * 100,
                2 => raw_val * 10,
                _ => raw_val,
            };
            (left, Some(scaled))
        }
        None => (raw, None),
    };

    let parts: Vec<&str> = main_part.split(':').collect();
    match parts.len() {
        2 => {
            let minutes = match parse_u32_exact(parts[0]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码分钟数超出 0..59 范围：{}", raw)),
            };
            let seconds = match parse_u32_exact(parts[1]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码秒数超出 0..59 范围：{}", raw)),
            };
            Ok((
                Timecode {
                    hours: 0,
                    minutes,
                    seconds,
                    millis: millis_opt.map_or(0, |v| v),
                    frames: None,
                    has_hours_field: false,
                },
                millis_opt.is_some(),
            ))
        }
        3 => {
            let hours = match parse_u32_exact(parts[0]) {
                Some(v) if v <= 99 => v,
                _ => return Err(format!("时间码小时数超出 0..99 范围：{}", raw)),
            };
            let minutes = match parse_u32_exact(parts[1]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码分钟数超出 0..59 范围：{}", raw)),
            };
            let seconds = match parse_u32_exact(parts[2]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码秒数超出 0..59 范围：{}", raw)),
            };
            Ok((
                Timecode {
                    hours,
                    minutes,
                    seconds,
                    millis: millis_opt.map_or(0, |v| v),
                    frames: None,
                    has_hours_field: true,
                },
                millis_opt.is_some(),
            ))
        }
        4 => {
            if millis_opt.is_some() {
                return Err(format!("SMPTE 帧时间码不可同时包含小数毫秒：{}", raw));
            }
            let hours = match parse_u32_exact(parts[0]) {
                Some(v) if v <= 99 => v,
                _ => return Err(format!("时间码小时数超出 0..99 范围：{}", raw)),
            };
            let minutes = match parse_u32_exact(parts[1]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码分钟数超出 0..59 范围：{}", raw)),
            };
            let seconds = match parse_u32_exact(parts[2]) {
                Some(v) if v < 60 => v as u8,
                _ => return Err(format!("时间码秒数超出 0..59 范围：{}", raw)),
            };
            let max_fps = frame_rate.nominal_fps();
            let frames = match parse_u32_exact(parts[3]) {
                Some(v) if v < max_fps => v as u8,
                _ => {
                    return Err(format!(
                        "帧号超出当前帧率上限（0..{}）：{}",
                        max_fps.saturating_sub(1),
                        raw
                    ));
                }
            };
            if frame_rate.is_drop_frame() && seconds == 0 && (minutes % 10 != 0) && frames < 2 {
                return Err(format!(
                    "29.97 丢帧时间码在非整十分钟的 00 秒不允许 00/01 帧：{}",
                    raw
                ));
            }
            Ok((
                Timecode {
                    hours,
                    minutes,
                    seconds,
                    millis: 0,
                    frames: Some(frames),
                    has_hours_field: true,
                },
                false,
            ))
        }
        _ => Err(format!("无法识别的时间码分段结构：{}", raw)),
    }
}

fn looks_like_timecode_candidate(s: &str) -> bool {
    let colon_count = s.bytes().filter(|&b| b == b':').count();
    if !(1..=3).contains(&colon_count) {
        return false;
    }
    s.bytes()
        .all(|b| b.is_ascii_digit() || b == b':' || b == b'.')
}

fn parse_single_bbt(raw: &str, clock: &TimelineClock) -> Result<(BarBeatTick, u64), String> {
    let (has_at_prefix, body) = match raw.strip_prefix('@') {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    let parts: Vec<&str> = body.split('.').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return Err(format!("小节拍格式无效：{}", raw));
    }
    if parts.len() == 2 && !has_at_prefix {
        return Err(format!("无前缀两段小节拍必须以 @ 开头：{}", raw));
    }
    let bar = match parse_u32_exact(parts[0]) {
        Some(v) if v > 0 => v,
        _ => return Err(format!("小节号必须为正整数：{}", raw)),
    };
    let beat = match parse_u32_exact(parts[1]) {
        Some(v) if v > 0 => v,
        _ => return Err(format!("拍号必须为正整数：{}", raw)),
    };
    let (tick, has_tick_field) = if parts.len() == 3 {
        match parse_u32_exact(parts[2]) {
            Some(v) => (v, true),
            None => return Err(format!("脉冲偏移必须为非负整数：{}", raw)),
        }
    } else {
        (0, false)
    };
    let bbt = BarBeatTick {
        bar,
        beat,
        tick,
        has_tick_field,
        has_at_prefix,
    };
    match clock.bbt_to_ticks(bbt) {
        Ok(ticks) => Ok((bbt, ticks)),
        Err(err) => Err(err.to_string()),
    }
}

fn looks_like_bbt_candidate(s: &str) -> bool {
    let (has_at, body) = match s.strip_prefix('@') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let dot_count = body.bytes().filter(|&b| b == b'.').count();
    if dot_count == 0 || dot_count > 2 {
        return false;
    }
    if dot_count == 1 && !has_at {
        return false;
    }
    body.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

fn parse_entity_ref_token(raw: &str) -> Option<Result<HyperlinkTarget, String>> {
    let first = raw.chars().next()?;
    if first != '#' && first != '@' {
        return None;
    }
    let rest = &raw[first.len_utf8()..];
    let (prefix, id) = rest.split_once(':')?;
    let kind = match prefix {
        "track" => EntityRefKind::Track,
        "marker" => EntityRefKind::Marker,
        "region" => EntityRefKind::Region,
        _ => return None,
    };
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Some(Err(format!(
            "{}引用标识格式无效，仅允许字母、数字、下划线或连字符：{}",
            kind.zh_label(),
            raw
        )));
    }
    Some(Ok(HyperlinkTarget::EntityRef {
        kind,
        id: id.to_string(),
        sigil: first,
    }))
}

pub fn parse_note_hyperlinks(text: &str, clock: &TimelineClock) -> ParseOutput {
    let mut links = Vec::new();
    let mut diagnostics = Vec::new();

    let mut token_start: Option<usize> = None;
    let mut spans = Vec::new();
    for (idx, ch) in text.char_indices() {
        if is_token_delimiter(ch) {
            if let Some(start) = token_start.take() {
                spans.push((start, idx));
            }
        } else if token_start.is_none() {
            token_start = Some(idx);
        }
    }
    if let Some(start) = token_start {
        spans.push((start, text.len()));
    }

    for (raw_start, raw_end) in spans {
        let slice = &text[raw_start..raw_end];
        let trimmed = trim_trailing_sentence_punct(slice);
        if trimmed.is_empty() {
            continue;
        }
        let span = TextSpan::new(raw_start, raw_start + trimmed.len());

        if let Some(res) = parse_entity_ref_token(trimmed) {
            match res {
                Ok(target) => links.push(ParsedHyperlink {
                    span,
                    raw_text: trimmed.to_string(),
                    target,
                }),
                Err(message) => diagnostics.push(ParseDiagnostic {
                    span,
                    raw_text: trimmed.to_string(),
                    message,
                }),
            }
            continue;
        }

        if let Some((left, right)) = trimmed.split_once('-') {
            if looks_like_timecode_candidate(left) && looks_like_timecode_candidate(right) {
                match (
                    parse_single_timecode(left, clock.frame_rate),
                    parse_single_timecode(right, clock.frame_rate),
                ) {
                    (Ok((start_tc, ms_l)), Ok((end_tc, ms_r))) => {
                        let start_us = start_tc.to_micros(clock.frame_rate);
                        let end_us = end_tc.to_micros(clock.frame_rate);
                        if end_us < start_us {
                            diagnostics.push(ParseDiagnostic {
                                span,
                                raw_text: trimmed.to_string(),
                                message: format!(
                                    "时间码区间终点早于起点：{}（{} < {}）",
                                    trimmed, end_us, start_us
                                ),
                            });
                        } else {
                            links.push(ParsedHyperlink {
                                span,
                                raw_text: trimmed.to_string(),
                                target: HyperlinkTarget::TimecodeRange {
                                    start: start_tc,
                                    end: end_tc,
                                    start_micros: start_us,
                                    end_micros: end_us,
                                    include_millis: ms_l || ms_r,
                                    status: AnchorStatus::Valid,
                                },
                            });
                        }
                    }
                    (Err(msg), _) | (_, Err(msg)) => diagnostics.push(ParseDiagnostic {
                        span,
                        raw_text: trimmed.to_string(),
                        message: msg,
                    }),
                }
                continue;
            }
            if looks_like_bbt_candidate(left) && looks_like_bbt_candidate(right) {
                match (
                    parse_single_bbt(left, clock),
                    parse_single_bbt(right, clock),
                ) {
                    (Ok((start_bbt, start_ticks)), Ok((end_bbt, end_ticks))) => {
                        if end_ticks < start_ticks {
                            diagnostics.push(ParseDiagnostic {
                                span,
                                raw_text: trimmed.to_string(),
                                message: format!("小节拍区间终点早于起点：{}", trimmed),
                            });
                        } else {
                            let start_micros = clock.ticks_to_micros(start_ticks);
                            let end_micros = clock.ticks_to_micros(end_ticks);
                            links.push(ParsedHyperlink {
                                span,
                                raw_text: trimmed.to_string(),
                                target: HyperlinkTarget::MusicalRange {
                                    start: start_bbt,
                                    end: end_bbt,
                                    start_ticks,
                                    end_ticks,
                                    start_micros,
                                    end_micros,
                                    status: AnchorStatus::Valid,
                                },
                            });
                        }
                    }
                    (Err(msg), _) | (_, Err(msg)) => diagnostics.push(ParseDiagnostic {
                        span,
                        raw_text: trimmed.to_string(),
                        message: msg,
                    }),
                }
                continue;
            }
        }

        if looks_like_timecode_candidate(trimmed) {
            match parse_single_timecode(trimmed, clock.frame_rate) {
                Ok((timecode, include_millis)) => {
                    let micros = timecode.to_micros(clock.frame_rate);
                    links.push(ParsedHyperlink {
                        span,
                        raw_text: trimmed.to_string(),
                        target: HyperlinkTarget::TimecodePoint {
                            timecode,
                            micros,
                            include_millis,
                            status: AnchorStatus::Valid,
                        },
                    });
                }
                Err(message) => diagnostics.push(ParseDiagnostic {
                    span,
                    raw_text: trimmed.to_string(),
                    message,
                }),
            }
            continue;
        }

        if looks_like_bbt_candidate(trimmed) {
            match parse_single_bbt(trimmed, clock) {
                Ok((bbt, ticks)) => {
                    let micros = clock.ticks_to_micros(ticks);
                    links.push(ParsedHyperlink {
                        span,
                        raw_text: trimmed.to_string(),
                        target: HyperlinkTarget::MusicalPoint {
                            bbt,
                            ticks,
                            micros,
                            status: AnchorStatus::Valid,
                        },
                    });
                }
                Err(message) => diagnostics.push(ParseDiagnostic {
                    span,
                    raw_text: trimmed.to_string(),
                    message,
                }),
            }
        }
    }

    ParseOutput { links, diagnostics }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorBinding {
    GlobalTimeline,
    TrackScoped(String),
    MarkerBound {
        marker_id: String,
        recorded_micros: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionNote {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub tags: BTreeSet<String>,
    pub binding: AnchorBinding,
    pub links: Vec<ParsedHyperlink>,
    pub parse_diagnostics: Vec<ParseDiagnostic>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleScope {
    AllTracks,
    SelectedTracks(BTreeSet<String>),
}

impl RippleScope {
    fn applies_to_note(&self, note: &SessionNote) -> bool {
        match self {
            Self::AllTracks => true,
            Self::SelectedTracks(selected) => match &note.binding {
                AnchorBinding::TrackScoped(track_id) => selected.contains(track_id),
                AnchorBinding::GlobalTimeline => note.links.iter().any(|link| match &link.target {
                    HyperlinkTarget::EntityRef {
                        kind: EntityRefKind::Track,
                        id,
                        ..
                    } => selected.contains(id),
                    _ => false,
                }),
                AnchorBinding::MarkerBound { .. } => false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeletedRangePolicy {
    MarkOrphaned,
    ClampToCutPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditOp {
    InsertTime {
        at_micros: u64,
        delta_micros: u64,
        scope: RippleScope,
    },
    DeleteRange {
        start_micros: u64,
        end_micros: u64,
        scope: RippleScope,
        policy: DeletedRangePolicy,
    },
    MoveRange {
        src_start_micros: u64,
        src_end_micros: u64,
        dst_start_micros: u64,
        scope: RippleScope,
    },
    InsertMusicalTicks {
        at_tick: u64,
        delta_ticks: u64,
        scope: RippleScope,
    },
    DeleteMusicalTicks {
        start_tick: u64,
        end_tick: u64,
        scope: RippleScope,
        policy: DeletedRangePolicy,
    },
}

impl RippleEditOp {
    pub fn validate(&self) -> Result<(), NotePadError> {
        match self {
            Self::InsertTime { delta_micros, .. } => {
                if *delta_micros == 0 {
                    return Err(NotePadError::InvalidRippleOperation(
                        "插入波纹的偏移时长不能为零".to_string(),
                    ));
                }
            }
            Self::DeleteRange {
                start_micros,
                end_micros,
                ..
            } => {
                if end_micros <= start_micros {
                    return Err(NotePadError::InvalidRangeOrder {
                        start_micros: *start_micros,
                        end_micros: *end_micros,
                    });
                }
            }
            Self::MoveRange {
                src_start_micros,
                src_end_micros,
                ..
            } => {
                if src_end_micros <= src_start_micros {
                    return Err(NotePadError::InvalidRangeOrder {
                        start_micros: *src_start_micros,
                        end_micros: *src_end_micros,
                    });
                }
            }
            Self::InsertMusicalTicks { delta_ticks, .. } => {
                if *delta_ticks == 0 {
                    return Err(NotePadError::InvalidRippleOperation(
                        "插入小节拍波纹的脉冲数不能为零".to_string(),
                    ));
                }
            }
            Self::DeleteMusicalTicks {
                start_tick,
                end_tick,
                ..
            } => {
                if end_tick <= start_tick {
                    return Err(NotePadError::InvalidRippleOperation(
                        "删除小节拍波纹的结束脉冲必须大于起始脉冲".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }

    fn scope(&self) -> &RippleScope {
        match self {
            Self::InsertTime { scope, .. }
            | Self::DeleteRange { scope, .. }
            | Self::MoveRange { scope, .. }
            | Self::InsertMusicalTicks { scope, .. }
            | Self::DeleteMusicalTicks { scope, .. } => scope,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanReplacement {
    pub note_id: u64,
    pub old_span: TextSpan,
    pub old_text: String,
    pub new_text: String,
    pub status: AnchorStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleUpdateReport {
    pub affected_notes: BTreeSet<u64>,
    pub shifted_anchors: usize,
    pub orphaned_anchors: usize,
    pub clamped_anchors: usize,
    pub replacements: Vec<SpanReplacement>,
}

fn shift_scalar_for_insert(pos: u64, at: u64, delta: u64) -> (u64, bool) {
    if pos >= at {
        (pos.saturating_add(delta), true)
    } else {
        (pos, false)
    }
}

fn shift_scalar_for_delete(
    pos: u64,
    start: u64,
    end: u64,
    policy: DeletedRangePolicy,
) -> (u64, AnchorStatus, bool) {
    let span = end.saturating_sub(start);
    if pos < start {
        (pos, AnchorStatus::Valid, false)
    } else if pos >= end {
        (pos.saturating_sub(span), AnchorStatus::Valid, true)
    } else {
        match policy {
            DeletedRangePolicy::MarkOrphaned => (pos, AnchorStatus::OrphanedByRipple, true),
            DeletedRangePolicy::ClampToCutPoint => (start, AnchorStatus::ClampedAtCut, true),
        }
    }
}

fn shift_scalar_for_move(pos: u64, src_start: u64, src_end: u64, dst_start: u64) -> (u64, bool) {
    let len = src_end.saturating_sub(src_start);
    if pos >= src_start && pos < src_end {
        let offset = pos.saturating_sub(src_start);
        let new_pos = dst_start.saturating_add(offset);
        (new_pos, new_pos != pos)
    } else if dst_start > src_start {
        if pos >= src_end && pos < dst_start.saturating_add(len) {
            (pos.saturating_sub(len), true)
        } else {
            (pos, false)
        }
    } else if dst_start < src_start {
        if pos >= dst_start && pos < src_start {
            (pos.saturating_add(len), true)
        } else {
            (pos, false)
        }
    } else {
        (pos, false)
    }
}

fn apply_ripple_to_target(
    target: &HyperlinkTarget,
    op: &RippleEditOp,
    clock: &TimelineClock,
) -> Option<HyperlinkTarget> {
    match (target, op) {
        (
            HyperlinkTarget::TimecodePoint {
                timecode,
                micros,
                include_millis,
                status,
            },
            RippleEditOp::InsertTime {
                at_micros,
                delta_micros,
                ..
            },
        ) => {
            let (new_us, changed) = shift_scalar_for_insert(*micros, *at_micros, *delta_micros);
            if !changed {
                return None;
            }
            let new_tc = Timecode::from_micros(
                new_us,
                clock.frame_rate,
                timecode.frames.is_some(),
                timecode.has_hours_field,
                *include_millis,
            );
            Some(HyperlinkTarget::TimecodePoint {
                timecode: new_tc,
                micros: new_us,
                include_millis: *include_millis,
                status: *status,
            })
        }
        (
            HyperlinkTarget::TimecodePoint {
                timecode,
                micros,
                include_millis,
                ..
            },
            RippleEditOp::DeleteRange {
                start_micros,
                end_micros,
                policy,
                ..
            },
        ) => {
            let (new_us, new_status, changed) =
                shift_scalar_for_delete(*micros, *start_micros, *end_micros, *policy);
            if !changed {
                return None;
            }
            let new_tc = Timecode::from_micros(
                new_us,
                clock.frame_rate,
                timecode.frames.is_some(),
                timecode.has_hours_field,
                *include_millis,
            );
            Some(HyperlinkTarget::TimecodePoint {
                timecode: new_tc,
                micros: new_us,
                include_millis: *include_millis,
                status: new_status,
            })
        }
        (
            HyperlinkTarget::TimecodePoint {
                timecode,
                micros,
                include_millis,
                status,
            },
            RippleEditOp::MoveRange {
                src_start_micros,
                src_end_micros,
                dst_start_micros,
                ..
            },
        ) => {
            let (new_us, changed) = shift_scalar_for_move(
                *micros,
                *src_start_micros,
                *src_end_micros,
                *dst_start_micros,
            );
            if !changed {
                return None;
            }
            let new_tc = Timecode::from_micros(
                new_us,
                clock.frame_rate,
                timecode.frames.is_some(),
                timecode.has_hours_field,
                *include_millis,
            );
            Some(HyperlinkTarget::TimecodePoint {
                timecode: new_tc,
                micros: new_us,
                include_millis: *include_millis,
                status: *status,
            })
        }
        (
            HyperlinkTarget::TimecodeRange {
                start,
                end,
                start_micros,
                end_micros,
                include_millis,
                status,
            },
            RippleEditOp::InsertTime {
                at_micros,
                delta_micros,
                ..
            },
        ) => {
            let (ns, cs) = shift_scalar_for_insert(*start_micros, *at_micros, *delta_micros);
            let (ne, ce) = shift_scalar_for_insert(*end_micros, *at_micros, *delta_micros);
            if !cs && !ce {
                return None;
            }
            Some(HyperlinkTarget::TimecodeRange {
                start: Timecode::from_micros(
                    ns,
                    clock.frame_rate,
                    start.frames.is_some(),
                    start.has_hours_field,
                    *include_millis,
                ),
                end: Timecode::from_micros(
                    ne,
                    clock.frame_rate,
                    end.frames.is_some(),
                    end.has_hours_field,
                    *include_millis,
                ),
                start_micros: ns,
                end_micros: ne,
                include_millis: *include_millis,
                status: *status,
            })
        }
        (
            HyperlinkTarget::TimecodeRange {
                start,
                end,
                start_micros,
                end_micros,
                include_millis,
                ..
            },
            RippleEditOp::DeleteRange {
                start_micros: del_start,
                end_micros: del_end,
                policy,
                ..
            },
        ) => {
            let (ns, st_s, cs) =
                shift_scalar_for_delete(*start_micros, *del_start, *del_end, *policy);
            let (ne, st_e, ce) =
                shift_scalar_for_delete(*end_micros, *del_start, *del_end, *policy);
            if !cs && !ce {
                return None;
            }
            let combined_status = if st_s == AnchorStatus::OrphanedByRipple
                && st_e == AnchorStatus::OrphanedByRipple
            {
                AnchorStatus::OrphanedByRipple
            } else if st_s != AnchorStatus::Valid || st_e != AnchorStatus::Valid {
                match policy {
                    DeletedRangePolicy::MarkOrphaned => AnchorStatus::OrphanedByRipple,
                    DeletedRangePolicy::ClampToCutPoint => AnchorStatus::ClampedAtCut,
                }
            } else {
                AnchorStatus::Valid
            };
            let final_end = ne.max(ns);
            Some(HyperlinkTarget::TimecodeRange {
                start: Timecode::from_micros(
                    ns,
                    clock.frame_rate,
                    start.frames.is_some(),
                    start.has_hours_field,
                    *include_millis,
                ),
                end: Timecode::from_micros(
                    final_end,
                    clock.frame_rate,
                    end.frames.is_some(),
                    end.has_hours_field,
                    *include_millis,
                ),
                start_micros: ns,
                end_micros: final_end,
                include_millis: *include_millis,
                status: combined_status,
            })
        }
        (
            HyperlinkTarget::TimecodeRange {
                start,
                end,
                start_micros,
                end_micros,
                include_millis,
                status,
            },
            RippleEditOp::MoveRange {
                src_start_micros,
                src_end_micros,
                dst_start_micros,
                ..
            },
        ) => {
            let (ns, cs) = shift_scalar_for_move(
                *start_micros,
                *src_start_micros,
                *src_end_micros,
                *dst_start_micros,
            );
            let (ne, ce) = shift_scalar_for_move(
                *end_micros,
                *src_start_micros,
                *src_end_micros,
                *dst_start_micros,
            );
            if !cs && !ce {
                return None;
            }
            let (fs, fe) = if ns <= ne { (ns, ne) } else { (ne, ns) };
            Some(HyperlinkTarget::TimecodeRange {
                start: Timecode::from_micros(
                    fs,
                    clock.frame_rate,
                    start.frames.is_some(),
                    start.has_hours_field,
                    *include_millis,
                ),
                end: Timecode::from_micros(
                    fe,
                    clock.frame_rate,
                    end.frames.is_some(),
                    end.has_hours_field,
                    *include_millis,
                ),
                start_micros: fs,
                end_micros: fe,
                include_millis: *include_millis,
                status: *status,
            })
        }
        (
            HyperlinkTarget::MusicalPoint {
                bbt, ticks, status, ..
            },
            RippleEditOp::InsertMusicalTicks {
                at_tick,
                delta_ticks,
                ..
            },
        ) => {
            let (new_ticks, changed) = shift_scalar_for_insert(*ticks, *at_tick, *delta_ticks);
            if !changed {
                return None;
            }
            let new_bbt = clock.ticks_to_bbt(new_ticks, bbt.has_tick_field, bbt.has_at_prefix);
            let new_us = clock.ticks_to_micros(new_ticks);
            Some(HyperlinkTarget::MusicalPoint {
                bbt: new_bbt,
                ticks: new_ticks,
                micros: new_us,
                status: *status,
            })
        }
        (
            HyperlinkTarget::MusicalPoint { bbt, ticks, .. },
            RippleEditOp::DeleteMusicalTicks {
                start_tick,
                end_tick,
                policy,
                ..
            },
        ) => {
            let (new_ticks, new_status, changed) =
                shift_scalar_for_delete(*ticks, *start_tick, *end_tick, *policy);
            if !changed {
                return None;
            }
            let new_bbt = clock.ticks_to_bbt(new_ticks, bbt.has_tick_field, bbt.has_at_prefix);
            let new_us = clock.ticks_to_micros(new_ticks);
            Some(HyperlinkTarget::MusicalPoint {
                bbt: new_bbt,
                ticks: new_ticks,
                micros: new_us,
                status: new_status,
            })
        }
        (
            HyperlinkTarget::MusicalPoint {
                bbt,
                micros,
                status,
                ..
            },
            RippleEditOp::InsertTime {
                at_micros,
                delta_micros,
                ..
            },
        ) => {
            let (new_us, changed) = shift_scalar_for_insert(*micros, *at_micros, *delta_micros);
            if !changed {
                return None;
            }
            let new_ticks = clock.micros_to_ticks(new_us);
            let new_bbt = clock.ticks_to_bbt(new_ticks, bbt.has_tick_field, bbt.has_at_prefix);
            Some(HyperlinkTarget::MusicalPoint {
                bbt: new_bbt,
                ticks: new_ticks,
                micros: new_us,
                status: *status,
            })
        }
        (
            HyperlinkTarget::MusicalPoint { bbt, micros, .. },
            RippleEditOp::DeleteRange {
                start_micros,
                end_micros,
                policy,
                ..
            },
        ) => {
            let (new_us, new_status, changed) =
                shift_scalar_for_delete(*micros, *start_micros, *end_micros, *policy);
            if !changed {
                return None;
            }
            let new_ticks = clock.micros_to_ticks(new_us);
            let new_bbt = clock.ticks_to_bbt(new_ticks, bbt.has_tick_field, bbt.has_at_prefix);
            Some(HyperlinkTarget::MusicalPoint {
                bbt: new_bbt,
                ticks: new_ticks,
                micros: new_us,
                status: new_status,
            })
        }
        (
            HyperlinkTarget::MusicalRange {
                start,
                end,
                start_ticks,
                end_ticks,
                status,
                ..
            },
            RippleEditOp::InsertMusicalTicks {
                at_tick,
                delta_ticks,
                ..
            },
        ) => {
            let (ns, cs) = shift_scalar_for_insert(*start_ticks, *at_tick, *delta_ticks);
            let (ne, ce) = shift_scalar_for_insert(*end_ticks, *at_tick, *delta_ticks);
            if !cs && !ce {
                return None;
            }
            Some(HyperlinkTarget::MusicalRange {
                start: clock.ticks_to_bbt(ns, start.has_tick_field, start.has_at_prefix),
                end: clock.ticks_to_bbt(ne, end.has_tick_field, end.has_at_prefix),
                start_ticks: ns,
                end_ticks: ne,
                start_micros: clock.ticks_to_micros(ns),
                end_micros: clock.ticks_to_micros(ne),
                status: *status,
            })
        }
        (
            HyperlinkTarget::MusicalRange {
                start,
                end,
                start_ticks,
                end_ticks,
                ..
            },
            RippleEditOp::DeleteMusicalTicks {
                start_tick,
                end_tick,
                policy,
                ..
            },
        ) => {
            let (ns, st_s, cs) =
                shift_scalar_for_delete(*start_ticks, *start_tick, *end_tick, *policy);
            let (ne, st_e, ce) =
                shift_scalar_for_delete(*end_ticks, *start_tick, *end_tick, *policy);
            if !cs && !ce {
                return None;
            }
            let combined_status = if st_s != AnchorStatus::Valid || st_e != AnchorStatus::Valid {
                match policy {
                    DeletedRangePolicy::MarkOrphaned => AnchorStatus::OrphanedByRipple,
                    DeletedRangePolicy::ClampToCutPoint => AnchorStatus::ClampedAtCut,
                }
            } else {
                AnchorStatus::Valid
            };
            let fe = ne.max(ns);
            Some(HyperlinkTarget::MusicalRange {
                start: clock.ticks_to_bbt(ns, start.has_tick_field, start.has_at_prefix),
                end: clock.ticks_to_bbt(fe, end.has_tick_field, end.has_at_prefix),
                start_ticks: ns,
                end_ticks: fe,
                start_micros: clock.ticks_to_micros(ns),
                end_micros: clock.ticks_to_micros(fe),
                status: combined_status,
            })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMeta {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerMeta {
    pub id: String,
    pub label: String,
    pub position_micros: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionMeta {
    pub id: String,
    pub track_id: String,
    pub start_micros: u64,
    pub end_micros: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTopology {
    pub session_duration_micros: u64,
    pub tracks: BTreeMap<String, TrackMeta>,
    pub markers: BTreeMap<String, MarkerMeta>,
    pub regions: BTreeMap<String, RegionMeta>,
    pub renamed_aliases: BTreeMap<EntityRefKey, String>,
}

impl SessionTopology {
    pub fn new(session_duration_micros: u64) -> Self {
        Self {
            session_duration_micros,
            tracks: BTreeMap::new(),
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            renamed_aliases: BTreeMap::new(),
        }
    }

    pub fn register_track(&mut self, id: impl Into<String>, display_name: impl Into<String>) {
        let key = id.into();
        self.tracks.insert(
            key.clone(),
            TrackMeta {
                id: key,
                display_name: display_name.into(),
            },
        );
    }

    pub fn register_marker(
        &mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        position_micros: u64,
    ) {
        let key = id.into();
        self.markers.insert(
            key.clone(),
            MarkerMeta {
                id: key,
                label: label.into(),
                position_micros,
            },
        );
    }

    pub fn register_region(
        &mut self,
        id: impl Into<String>,
        track_id: impl Into<String>,
        start_micros: u64,
        end_micros: u64,
    ) -> Result<(), NotePadError> {
        if end_micros < start_micros {
            return Err(NotePadError::InvalidRangeOrder {
                start_micros,
                end_micros,
            });
        }
        let key = id.into();
        self.regions.insert(
            key.clone(),
            RegionMeta {
                id: key,
                track_id: track_id.into(),
                start_micros,
                end_micros,
            },
        );
        Ok(())
    }

    pub fn record_rename(
        &mut self,
        kind: EntityRefKind,
        old_id: impl Into<String>,
        new_id: impl Into<String>,
    ) {
        self.renamed_aliases
            .insert(EntityRefKey::new(kind, old_id), new_id.into());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DanglingIssueKind {
    MissingTrack {
        track_id: String,
    },
    MissingMarker {
        marker_id: String,
    },
    MissingRegion {
        region_id: String,
    },
    OutOfBoundsTimestamp {
        anchor_micros: u64,
        session_duration_micros: u64,
    },
    OrphanedByRipple {
        anchor_micros: u64,
    },
    MarkerPositionDrift {
        marker_id: String,
        recorded_micros: u64,
        current_marker_micros: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanglingIssue {
    pub note_id: u64,
    pub span: Option<TextSpan>,
    pub kind: DanglingIssueKind,
    pub suggested_replacement_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanglingReferenceReport {
    pub issues: Vec<DanglingIssue>,
    pub affected_notes: BTreeSet<u64>,
}

impl DanglingReferenceReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkReport {
    pub relinked_references: usize,
    pub relinked_bindings: usize,
    pub affected_notes: BTreeSet<u64>,
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TokenOccurrence {
    term: String,
    span: TextSpan,
}

fn tokenize_text(text: &str) -> Vec<TokenOccurrence> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (byte_pos, ch) = chars[i];
        if ch.is_ascii_alphanumeric() || ch == '_' {
            let start = byte_pos;
            let mut end = byte_pos + ch.len_utf8();
            let mut j = i + 1;
            while j < chars.len() {
                let (b, c) = chars[j];
                if c.is_ascii_alphanumeric() || c == '_' {
                    end = b + c.len_utf8();
                    j += 1;
                } else {
                    break;
                }
            }
            let word = text[start..end].to_ascii_lowercase();
            out.push(TokenOccurrence {
                term: word,
                span: TextSpan::new(start, end),
            });
            i = j;
        } else if is_cjk_char(ch) {
            let mut run = Vec::new();
            let mut j = i;
            while j < chars.len() && is_cjk_char(chars[j].1) {
                run.push(chars[j]);
                j += 1;
            }
            for &(b, c) in &run {
                let mut buf = String::new();
                buf.push(c);
                out.push(TokenOccurrence {
                    term: buf,
                    span: TextSpan::new(b, b + c.len_utf8()),
                });
            }
            for win in run.windows(2) {
                let (b0, c0) = win[0];
                let (b1, c1) = win[1];
                let mut buf = String::new();
                buf.push(c0);
                buf.push(c1);
                out.push(TokenOccurrence {
                    term: buf,
                    span: TextSpan::new(b0, b1 + c1.len_utf8()),
                });
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PostingEntry {
    title_freq: u32,
    body_freq: u32,
    first_body_span: Option<TextSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NoteIndexRecord {
    terms: BTreeSet<String>,
    tracks: BTreeSet<String>,
    markers: BTreeSet<String>,
    regions: BTreeSet<String>,
    tags: BTreeSet<String>,
    anchor_micros: BTreeSet<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct NotePadSearchIndex {
    postings: BTreeMap<String, BTreeMap<u64, PostingEntry>>,
    track_index: BTreeMap<String, BTreeSet<u64>>,
    marker_index: BTreeMap<String, BTreeSet<u64>>,
    region_index: BTreeMap<String, BTreeSet<u64>>,
    tag_index: BTreeMap<String, BTreeSet<u64>>,
    time_index: BTreeMap<u64, BTreeSet<u64>>,
    doc_records: BTreeMap<u64, NoteIndexRecord>,
}

impl NotePadSearchIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn document_count(&self) -> usize {
        self.doc_records.len()
    }

    pub fn vocabulary_size(&self) -> usize {
        self.postings.len()
    }

    pub fn remove_note(&mut self, note_id: u64) {
        let Some(rec) = self.doc_records.remove(&note_id) else {
            return;
        };
        for term in rec.terms {
            if let Some(map) = self.postings.get_mut(&term) {
                map.remove(&note_id);
                if map.is_empty() {
                    self.postings.remove(&term);
                }
            }
        }
        for track in rec.tracks {
            if let Some(set) = self.track_index.get_mut(&track) {
                set.remove(&note_id);
                if set.is_empty() {
                    self.track_index.remove(&track);
                }
            }
        }
        for marker in rec.markers {
            if let Some(set) = self.marker_index.get_mut(&marker) {
                set.remove(&note_id);
                if set.is_empty() {
                    self.marker_index.remove(&marker);
                }
            }
        }
        for region in rec.regions {
            if let Some(set) = self.region_index.get_mut(&region) {
                set.remove(&note_id);
                if set.is_empty() {
                    self.region_index.remove(&region);
                }
            }
        }
        for tag in rec.tags {
            if let Some(set) = self.tag_index.get_mut(&tag) {
                set.remove(&note_id);
                if set.is_empty() {
                    self.tag_index.remove(&tag);
                }
            }
        }
        for ts in rec.anchor_micros {
            if let Some(set) = self.time_index.get_mut(&ts) {
                set.remove(&note_id);
                if set.is_empty() {
                    self.time_index.remove(&ts);
                }
            }
        }
    }

    pub fn upsert_note(&mut self, note: &SessionNote) {
        self.remove_note(note.id);

        let mut terms = BTreeSet::new();
        for tok in tokenize_text(&note.title) {
            terms.insert(tok.term.clone());
            let doc_map = self.postings.entry(tok.term).or_default();
            let entry = doc_map.entry(note.id).or_insert(PostingEntry {
                title_freq: 0,
                body_freq: 0,
                first_body_span: None,
            });
            entry.title_freq = entry.title_freq.saturating_add(1);
        }

        for tok in tokenize_text(&note.body) {
            terms.insert(tok.term.clone());
            let doc_map = self.postings.entry(tok.term).or_default();
            let entry = doc_map.entry(note.id).or_insert(PostingEntry {
                title_freq: 0,
                body_freq: 0,
                first_body_span: None,
            });
            entry.body_freq = entry.body_freq.saturating_add(1);
            if entry.first_body_span.is_none() {
                entry.first_body_span = Some(tok.span);
            }
        }

        let mut tracks = BTreeSet::new();
        let mut markers = BTreeSet::new();
        let mut regions = BTreeSet::new();
        let mut anchor_micros = BTreeSet::new();

        match &note.binding {
            AnchorBinding::GlobalTimeline => {}
            AnchorBinding::TrackScoped(tid) => {
                tracks.insert(tid.clone());
            }
            AnchorBinding::MarkerBound {
                marker_id,
                recorded_micros,
            } => {
                markers.insert(marker_id.clone());
                anchor_micros.insert(*recorded_micros);
            }
        }

        for link in &note.links {
            match &link.target {
                HyperlinkTarget::EntityRef { kind, id, .. } => match kind {
                    EntityRefKind::Track => {
                        tracks.insert(id.clone());
                    }
                    EntityRefKind::Marker => {
                        markers.insert(id.clone());
                    }
                    EntityRefKind::Region => {
                        regions.insert(id.clone());
                    }
                },
                other => {
                    if let Some(us) = other.primary_micros() {
                        anchor_micros.insert(us);
                    }
                }
            }
        }

        for tid in &tracks {
            self.track_index
                .entry(tid.clone())
                .or_default()
                .insert(note.id);
        }
        for mid in &markers {
            self.marker_index
                .entry(mid.clone())
                .or_default()
                .insert(note.id);
        }
        for rid in &regions {
            self.region_index
                .entry(rid.clone())
                .or_default()
                .insert(note.id);
        }
        let mut tags = BTreeSet::new();
        for tag in &note.tags {
            let norm = tag.to_ascii_lowercase();
            tags.insert(norm.clone());
            self.tag_index.entry(norm).or_default().insert(note.id);
        }
        for &us in &anchor_micros {
            self.time_index.entry(us).or_default().insert(note.id);
        }

        self.doc_records.insert(
            note.id,
            NoteIndexRecord {
                terms,
                tracks,
                markers,
                regions,
                tags,
                anchor_micros,
            },
        );
    }

    pub fn notes_in_time_range(&self, start_micros: u64, end_micros: u64) -> BTreeSet<u64> {
        let mut result = BTreeSet::new();
        if end_micros < start_micros {
            return result;
        }
        for (_, note_ids) in self.time_index.range(start_micros..=end_micros) {
            for &nid in note_ids {
                result.insert(nid);
            }
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    AllTerms,
    AnyTerm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: Option<String>,
    pub match_mode: MatchMode,
    pub track_filter: Option<String>,
    pub marker_filter: Option<String>,
    pub region_filter: Option<String>,
    pub tag_filter: Option<String>,
    pub time_range_micros: Option<(u64, u64)>,
    pub limit: usize,
}

impl SearchQuery {
    pub fn text_all(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            match_mode: MatchMode::AllTerms,
            track_filter: None,
            marker_filter: None,
            region_filter: None,
            tag_filter: None,
            time_range_micros: None,
            limit: 50,
        }
    }

    pub fn empty_filter() -> Self {
        Self {
            text: None,
            match_mode: MatchMode::AllTerms,
            track_filter: None,
            marker_filter: None,
            region_filter: None,
            tag_filter: None,
            time_range_micros: None,
            limit: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub note_id: u64,
    pub score_millis: u64,
    pub matched_terms: BTreeSet<String>,
    pub snippet: String,
}

fn extract_utf8_snippet(body: &str, center_span: Option<TextSpan>, max_chars: usize) -> String {
    if body.chars().count() <= max_chars {
        return body.to_string();
    }
    let anchor_byte = match center_span {
        Some(sp) if sp.start <= body.len() => sp.start,
        _ => 0,
    };
    let char_offsets: Vec<usize> = body.char_indices().map(|(b, _)| b).collect();
    let total_chars = char_offsets.len();
    let center_idx = match char_offsets.binary_search(&anchor_byte) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    let half = max_chars / 2;
    let start_idx = center_idx.saturating_sub(half);
    let end_idx = (start_idx + max_chars).min(total_chars);
    let adjusted_start = end_idx.saturating_sub(max_chars);
    let start_byte = char_offsets[adjusted_start];
    let end_byte = if end_idx < total_chars {
        char_offsets[end_idx]
    } else {
        body.len()
    };
    body[start_byte..end_byte].to_string()
}

pub struct SessionNotePad {
    clock: TimelineClock,
    notes: BTreeMap<u64, SessionNote>,
    index: NotePadSearchIndex,
}

impl SessionNotePad {
    pub fn new(clock: TimelineClock) -> Self {
        Self {
            clock,
            notes: BTreeMap::new(),
            index: NotePadSearchIndex::new(),
        }
    }

    pub fn clock(&self) -> &TimelineClock {
        &self.clock
    }

    pub fn clock_mut(&mut self) -> &mut TimelineClock {
        &mut self.clock
    }

    pub fn index(&self) -> &NotePadSearchIndex {
        &self.index
    }

    pub fn note(&self, id: u64) -> Option<&SessionNote> {
        self.notes.get(&id)
    }

    pub fn note_count(&self) -> usize {
        self.notes.len()
    }

    pub fn add_note(
        &mut self,
        id: u64,
        title: impl Into<String>,
        body: impl Into<String>,
        tags: BTreeSet<String>,
        binding: AnchorBinding,
    ) -> Result<&SessionNote, NotePadError> {
        if self.notes.contains_key(&id) {
            return Err(NotePadError::DuplicateNoteId(id));
        }
        let title_str = title.into();
        if title_str.trim().is_empty() {
            return Err(NotePadError::EmptyNoteTitle);
        }
        let body_str = body.into();
        let parsed = parse_note_hyperlinks(&body_str, &self.clock);
        let note = SessionNote {
            id,
            title: title_str,
            body: body_str,
            tags,
            binding,
            links: parsed.links,
            parse_diagnostics: parsed.diagnostics,
            revision: 1,
        };
        self.index.upsert_note(&note);
        self.notes.insert(id, note);
        match self.notes.get(&id) {
            Some(n) => Ok(n),
            None => Err(NotePadError::NoteNotFound(id)),
        }
    }

    pub fn update_note_body(
        &mut self,
        id: u64,
        new_body: impl Into<String>,
    ) -> Result<&SessionNote, NotePadError> {
        let parsed_body = new_body.into();
        let parsed = parse_note_hyperlinks(&parsed_body, &self.clock);
        let Some(note) = self.notes.get_mut(&id) else {
            return Err(NotePadError::NoteNotFound(id));
        };
        note.body = parsed_body;
        note.links = parsed.links;
        note.parse_diagnostics = parsed.diagnostics;
        note.revision = note.revision.saturating_add(1);
        let cloned = note.clone();
        self.index.upsert_note(&cloned);
        match self.notes.get(&id) {
            Some(n) => Ok(n),
            None => Err(NotePadError::NoteNotFound(id)),
        }
    }

    pub fn remove_note(&mut self, id: u64) -> Result<SessionNote, NotePadError> {
        let Some(removed) = self.notes.remove(&id) else {
            return Err(NotePadError::NoteNotFound(id));
        };
        self.index.remove_note(id);
        Ok(removed)
    }

    pub fn apply_ripple_edit(
        &mut self,
        op: &RippleEditOp,
    ) -> Result<RippleUpdateReport, NotePadError> {
        op.validate()?;
        let mut affected_notes = BTreeSet::new();
        let mut shifted_anchors = 0usize;
        let mut orphaned_anchors = 0usize;
        let mut clamped_anchors = 0usize;
        let mut replacements = Vec::new();

        let note_ids: Vec<u64> = self.notes.keys().copied().collect();
        for nid in note_ids {
            let Some(note) = self.notes.get_mut(&nid) else {
                continue;
            };
            if !op.scope().applies_to_note(note) {
                continue;
            }
            let mut note_edits: Vec<(usize, TextSpan, String, HyperlinkTarget)> = Vec::new();
            for (link_idx, link) in note.links.iter().enumerate() {
                if let Some(new_target) = apply_ripple_to_target(&link.target, op, &self.clock) {
                    let new_text = new_target.format_canonical();
                    note_edits.push((link_idx, link.span, new_text, new_target));
                }
            }
            if note_edits.is_empty() {
                continue;
            }
            affected_notes.insert(nid);

            note_edits.sort_by(|a, b| b.1.start.cmp(&a.1.start));
            let mut new_body = note.body.clone();
            let mut preserved_statuses: BTreeMap<usize, AnchorStatus> = BTreeMap::new();
            for (link_idx, old_span, new_text, new_target) in note_edits {
                let old_text = note.links[link_idx].raw_text.clone();
                let st = new_target.status();
                match st {
                    AnchorStatus::Valid => shifted_anchors += 1,
                    AnchorStatus::OrphanedByRipple => orphaned_anchors += 1,
                    AnchorStatus::ClampedAtCut => clamped_anchors += 1,
                }
                if old_span.end <= new_body.len()
                    && new_body.is_char_boundary(old_span.start)
                    && new_body.is_char_boundary(old_span.end)
                {
                    new_body.replace_range(old_span.start..old_span.end, &new_text);
                }
                preserved_statuses.insert(link_idx, st);
                replacements.push(SpanReplacement {
                    note_id: nid,
                    old_span,
                    old_text,
                    new_text,
                    status: st,
                });
            }

            let reparsed = parse_note_hyperlinks(&new_body, &self.clock);
            let mut updated_links = reparsed.links;
            for (idx, link) in updated_links.iter_mut().enumerate() {
                if let Some(&st) = preserved_statuses.get(&idx) {
                    match &mut link.target {
                        HyperlinkTarget::TimecodePoint { status, .. }
                        | HyperlinkTarget::TimecodeRange { status, .. }
                        | HyperlinkTarget::MusicalPoint { status, .. }
                        | HyperlinkTarget::MusicalRange { status, .. } => {
                            *status = st;
                        }
                        HyperlinkTarget::EntityRef { .. } => {}
                    }
                }
            }
            note.body = new_body;
            note.links = updated_links;
            note.parse_diagnostics = reparsed.diagnostics;
            note.revision = note.revision.saturating_add(1);
            let cloned = note.clone();
            self.index.upsert_note(&cloned);
        }

        Ok(RippleUpdateReport {
            affected_notes,
            shifted_anchors,
            orphaned_anchors,
            clamped_anchors,
            replacements,
        })
    }

    pub fn detect_dangling_references(
        &self,
        topology: &SessionTopology,
    ) -> DanglingReferenceReport {
        let mut issues = Vec::new();
        let mut affected_notes = BTreeSet::new();

        for (&nid, note) in &self.notes {
            match &note.binding {
                AnchorBinding::GlobalTimeline => {}
                AnchorBinding::TrackScoped(track_id) => {
                    if !topology.tracks.contains_key(track_id) {
                        let suggestion = topology
                            .renamed_aliases
                            .get(&EntityRefKey::new(EntityRefKind::Track, track_id.clone()))
                            .cloned();
                        affected_notes.insert(nid);
                        issues.push(DanglingIssue {
                            note_id: nid,
                            span: None,
                            kind: DanglingIssueKind::MissingTrack {
                                track_id: track_id.clone(),
                            },
                            suggested_replacement_id: suggestion,
                            message: format!("条目绑定的轨道不存在：{}", track_id),
                        });
                    }
                }
                AnchorBinding::MarkerBound {
                    marker_id,
                    recorded_micros,
                } => match topology.markers.get(marker_id) {
                    None => {
                        let suggestion = topology
                            .renamed_aliases
                            .get(&EntityRefKey::new(EntityRefKind::Marker, marker_id.clone()))
                            .cloned();
                        affected_notes.insert(nid);
                        issues.push(DanglingIssue {
                            note_id: nid,
                            span: None,
                            kind: DanglingIssueKind::MissingMarker {
                                marker_id: marker_id.clone(),
                            },
                            suggested_replacement_id: suggestion,
                            message: format!("条目绑定的标记不存在：{}", marker_id),
                        });
                    }
                    Some(meta) => {
                        if meta.position_micros != *recorded_micros {
                            affected_notes.insert(nid);
                            issues.push(DanglingIssue {
                                note_id: nid,
                                span: None,
                                kind: DanglingIssueKind::MarkerPositionDrift {
                                    marker_id: marker_id.clone(),
                                    recorded_micros: *recorded_micros,
                                    current_marker_micros: meta.position_micros,
                                },
                                suggested_replacement_id: None,
                                message: format!(
                                    "标记 {} 位置已漂移（原 {} 微秒，现 {} 微秒）",
                                    marker_id, recorded_micros, meta.position_micros
                                ),
                            });
                        }
                    }
                },
            }

            for link in &note.links {
                match &link.target {
                    HyperlinkTarget::EntityRef { kind, id, .. } => {
                        let exists = match kind {
                            EntityRefKind::Track => topology.tracks.contains_key(id),
                            EntityRefKind::Marker => topology.markers.contains_key(id),
                            EntityRefKind::Region => topology.regions.contains_key(id),
                        };
                        if !exists {
                            let suggestion = topology
                                .renamed_aliases
                                .get(&EntityRefKey::new(kind.clone(), id.clone()))
                                .cloned();
                            let issue_kind = match kind {
                                EntityRefKind::Track => DanglingIssueKind::MissingTrack {
                                    track_id: id.clone(),
                                },
                                EntityRefKind::Marker => DanglingIssueKind::MissingMarker {
                                    marker_id: id.clone(),
                                },
                                EntityRefKind::Region => DanglingIssueKind::MissingRegion {
                                    region_id: id.clone(),
                                },
                            };
                            affected_notes.insert(nid);
                            issues.push(DanglingIssue {
                                note_id: nid,
                                span: Some(link.span),
                                kind: issue_kind,
                                suggested_replacement_id: suggestion,
                                message: format!("正文中引用的{}不存在：{}", kind.zh_label(), id),
                            });
                        }
                    }
                    other => {
                        if other.status() == AnchorStatus::OrphanedByRipple {
                            let anchor_us = other.primary_micros().map_or(0, |v| v);
                            affected_notes.insert(nid);
                            issues.push(DanglingIssue {
                                note_id: nid,
                                span: Some(link.span),
                                kind: DanglingIssueKind::OrphanedByRipple {
                                    anchor_micros: anchor_us,
                                },
                                suggested_replacement_id: None,
                                message: format!(
                                    "时间戳锚点落入波纹删除区间已悬空：{}",
                                    link.raw_text
                                ),
                            });
                        } else if let Some(end_us) = other.end_micros()
                            && end_us > topology.session_duration_micros
                        {
                            affected_notes.insert(nid);
                            issues.push(DanglingIssue {
                                note_id: nid,
                                span: Some(link.span),
                                kind: DanglingIssueKind::OutOfBoundsTimestamp {
                                    anchor_micros: end_us,
                                    session_duration_micros: topology.session_duration_micros,
                                },
                                suggested_replacement_id: None,
                                message: format!(
                                    "时间戳锚点 {} 超出工程总时长（{} > {} 微秒）",
                                    link.raw_text, end_us, topology.session_duration_micros
                                ),
                            });
                        }
                    }
                }
            }
        }

        DanglingReferenceReport {
            issues,
            affected_notes,
        }
    }

    pub fn auto_relink_renamed(&mut self, topology: &SessionTopology) -> RelinkReport {
        let mut relinked_references = 0usize;
        let mut relinked_bindings = 0usize;
        let mut affected_notes = BTreeSet::new();

        let note_ids: Vec<u64> = self.notes.keys().copied().collect();
        for nid in note_ids {
            let Some(note) = self.notes.get_mut(&nid) else {
                continue;
            };
            let mut changed = false;

            match &mut note.binding {
                AnchorBinding::TrackScoped(track_id) => {
                    if !topology.tracks.contains_key(track_id)
                        && let Some(new_id) = topology
                            .renamed_aliases
                            .get(&EntityRefKey::new(EntityRefKind::Track, track_id.clone()))
                        && topology.tracks.contains_key(new_id)
                    {
                        *track_id = new_id.clone();
                        relinked_bindings += 1;
                        changed = true;
                    }
                }
                AnchorBinding::MarkerBound {
                    marker_id,
                    recorded_micros,
                } => {
                    if !topology.markers.contains_key(marker_id)
                        && let Some(new_id) = topology
                            .renamed_aliases
                            .get(&EntityRefKey::new(EntityRefKind::Marker, marker_id.clone()))
                        && let Some(meta) = topology.markers.get(new_id)
                    {
                        *marker_id = new_id.clone();
                        *recorded_micros = meta.position_micros;
                        relinked_bindings += 1;
                        changed = true;
                    }
                }
                AnchorBinding::GlobalTimeline => {}
            }

            let mut edits: Vec<(TextSpan, String)> = Vec::new();
            for link in &note.links {
                if let HyperlinkTarget::EntityRef { kind, id, sigil } = &link.target {
                    let exists = match kind {
                        EntityRefKind::Track => topology.tracks.contains_key(id),
                        EntityRefKind::Marker => topology.markers.contains_key(id),
                        EntityRefKind::Region => topology.regions.contains_key(id),
                    };
                    if !exists
                        && let Some(new_id) = topology
                            .renamed_aliases
                            .get(&EntityRefKey::new(kind.clone(), id.clone()))
                    {
                        let target_exists = match kind {
                            EntityRefKind::Track => topology.tracks.contains_key(new_id),
                            EntityRefKind::Marker => topology.markers.contains_key(new_id),
                            EntityRefKind::Region => topology.regions.contains_key(new_id),
                        };
                        if target_exists {
                            let replacement =
                                format!("{}{}:{}", sigil, kind.prefix_label(), new_id);
                            edits.push((link.span, replacement));
                        }
                    }
                }
            }

            if !edits.is_empty() {
                edits.sort_by(|a, b| b.0.start.cmp(&a.0.start));
                let mut new_body = note.body.clone();
                for (span, replacement) in edits {
                    if span.end <= new_body.len()
                        && new_body.is_char_boundary(span.start)
                        && new_body.is_char_boundary(span.end)
                    {
                        new_body.replace_range(span.start..span.end, &replacement);
                        relinked_references += 1;
                        changed = true;
                    }
                }
                note.body = new_body;
                let reparsed = parse_note_hyperlinks(&note.body, &self.clock);
                note.links = reparsed.links;
                note.parse_diagnostics = reparsed.diagnostics;
            }

            if changed {
                note.revision = note.revision.saturating_add(1);
                affected_notes.insert(nid);
                let cloned = note.clone();
                self.index.upsert_note(&cloned);
            }
        }

        RelinkReport {
            relinked_references,
            relinked_bindings,
            affected_notes,
        }
    }

    pub fn sync_marker_bindings(&mut self, topology: &SessionTopology) -> usize {
        let mut synced = 0usize;
        let note_ids: Vec<u64> = self.notes.keys().copied().collect();
        for nid in note_ids {
            let Some(note) = self.notes.get_mut(&nid) else {
                continue;
            };
            if let AnchorBinding::MarkerBound {
                marker_id,
                recorded_micros,
            } = &mut note.binding
                && let Some(meta) = topology.markers.get(marker_id)
                && *recorded_micros != meta.position_micros
            {
                *recorded_micros = meta.position_micros;
                note.revision = note.revision.saturating_add(1);
                synced += 1;
                let cloned = note.clone();
                self.index.upsert_note(&cloned);
            }
        }
        synced
    }

    pub fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, NotePadError> {
        if query.limit == 0 {
            return Err(NotePadError::QueryLimitZero);
        }
        if let Some((start_us, end_us)) = query.time_range_micros
            && end_us < start_us
        {
            return Err(NotePadError::InvalidRangeOrder {
                start_micros: start_us,
                end_micros: end_us,
            });
        }

        let mut candidates: BTreeSet<u64> = self.notes.keys().copied().collect();

        if let Some(track) = &query.track_filter {
            match self.index.track_index.get(track) {
                Some(set) => candidates = candidates.intersection(set).copied().collect(),
                None => return Ok(Vec::new()),
            }
        }
        if let Some(marker) = &query.marker_filter {
            match self.index.marker_index.get(marker) {
                Some(set) => candidates = candidates.intersection(set).copied().collect(),
                None => return Ok(Vec::new()),
            }
        }
        if let Some(region) = &query.region_filter {
            match self.index.region_index.get(region) {
                Some(set) => candidates = candidates.intersection(set).copied().collect(),
                None => return Ok(Vec::new()),
            }
        }
        if let Some(tag) = &query.tag_filter {
            let norm = tag.to_ascii_lowercase();
            match self.index.tag_index.get(&norm) {
                Some(set) => candidates = candidates.intersection(set).copied().collect(),
                None => return Ok(Vec::new()),
            }
        }
        if let Some((start_us, end_us)) = query.time_range_micros {
            let in_range = self.index.notes_in_time_range(start_us, end_us);
            candidates = candidates.intersection(&in_range).copied().collect();
        }

        let query_terms: Vec<String> = match &query.text {
            Some(text) => {
                let mut unique = BTreeSet::new();
                for tok in tokenize_text(text) {
                    unique.insert(tok.term);
                }
                unique.into_iter().collect()
            }
            None => Vec::new(),
        };

        let total_docs = self.index.document_count().max(1) as u64;
        let mut hits = Vec::new();

        for nid in candidates {
            let Some(note) = self.notes.get(&nid) else {
                continue;
            };
            if query_terms.is_empty() {
                hits.push(SearchHit {
                    note_id: nid,
                    score_millis: 1_000,
                    matched_terms: BTreeSet::new(),
                    snippet: extract_utf8_snippet(&note.body, None, 64),
                });
                continue;
            }

            let mut matched_terms = BTreeSet::new();
            let mut score_millis: u64 = 0;
            let mut first_span: Option<TextSpan> = None;

            for term in &query_terms {
                if let Some(postings) = self.index.postings.get(term)
                    && let Some(entry) = postings.get(&nid)
                {
                    matched_terms.insert(term.clone());
                    let df = postings.len().max(1) as u64;
                    let idf_weight = 1_000 + (total_docs.saturating_mul(1_000) / df);
                    let tf_weight = u64::from(entry.title_freq)
                        .saturating_mul(3)
                        .saturating_add(u64::from(entry.body_freq));
                    score_millis =
                        score_millis.saturating_add(tf_weight.saturating_mul(idf_weight));
                    if first_span.is_none() {
                        first_span = entry.first_body_span;
                    }
                }
            }

            let passes = match query.match_mode {
                MatchMode::AllTerms => matched_terms.len() == query_terms.len(),
                MatchMode::AnyTerm => !matched_terms.is_empty(),
            };
            if !passes {
                continue;
            }

            if let Some(raw_q) = &query.text {
                let trimmed_q = raw_q.trim().to_ascii_lowercase();
                if !trimmed_q.is_empty()
                    && (note.title.to_ascii_lowercase().contains(&trimmed_q)
                        || note.body.to_ascii_lowercase().contains(&trimmed_q))
                {
                    score_millis = score_millis.saturating_add(2_500);
                }
            }

            hits.push(SearchHit {
                note_id: nid,
                score_millis,
                matched_terms,
                snippet: extract_utf8_snippet(&note.body, first_span, 64),
            });
        }

        hits.sort_by_key(|h| (Reverse(h.score_millis), h.note_id));
        hits.truncate(query.limit);
        Ok(hits)
    }
}

#[cfg(test)]
mod tests;
