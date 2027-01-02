use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoundfontFormat {
    Sf2,
    Sfz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoopMode {
    NoLoop,
    OneShot,
    LoopContinuous,
    LoopSustain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    GainCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionError {
    InvalidKeyRange(u8, u8),
    InvalidVelocityRange(u8, u8),
    InvalidRootKey(u8),
    InvalidCrossfadeRange(String),
    InvalidLoopPoints(String),
    InvalidSampleBounds(String),
    EmptyRegionName,
    EmptySamplePath,
    DuplicateRegionId(u32),
    InvalidGainDb(String),
    InvalidPan(String),
    InvalidTuneCents(i32),
    InvalidSampleRate(u32),
    InvalidRoundRobin(u8, u8),
    ParseError(String),
}

impl fmt::Display for RegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeyRange(low, high) => {
                write!(
                    f,
                    "键位范围无效：最低键 {low}，最高键 {high}（需满足 0..=127 且最低键不高于最高键）"
                )
            }
            Self::InvalidVelocityRange(low, high) => {
                write!(
                    f,
                    "力度范围无效：最低力度 {low}，最高力度 {high}（需满足 0..=127 且最低力度不高于最高力度）"
                )
            }
            Self::InvalidRootKey(key) => {
                write!(f, "根键编号无效：{key}（需位于 0..=127）")
            }
            Self::InvalidCrossfadeRange(detail) => {
                write!(f, "交叉淡变范围无效：{detail}")
            }
            Self::InvalidLoopPoints(detail) => {
                write!(f, "循环点配置无效：{detail}")
            }
            Self::InvalidSampleBounds(detail) => {
                write!(f, "采样边界无效：{detail}")
            }
            Self::EmptyRegionName => {
                write!(f, "采样区域名称不能为空")
            }
            Self::EmptySamplePath => {
                write!(f, "采样文件路径不能为空")
            }
            Self::DuplicateRegionId(id) => {
                write!(f, "采样区域标识重复：{id}")
            }
            Self::InvalidGainDb(detail) => {
                write!(f, "增益分贝值无效：{detail}")
            }
            Self::InvalidPan(detail) => {
                write!(f, "声像位置无效：{detail}")
            }
            Self::InvalidTuneCents(cents) => {
                write!(f, "音分微调超出允许范围：{cents}（需位于 -1200..=1200）")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate}（必须大于 0）")
            }
            Self::InvalidRoundRobin(pos, len) => {
                write!(f, "轮询序号配置无效：位置 {pos}，长度 {len}")
            }
            Self::ParseError(detail) => {
                write!(f, "采样区域指令解析失败：{detail}")
            }
        }
    }
}

impl Error for RegionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyRange {
    pub low: u8,
    pub high: u8,
}

impl KeyRange {
    pub fn new(low: u8, high: u8) -> Result<Self, RegionError> {
        if low > 127 || high > 127 || low > high {
            return Err(RegionError::InvalidKeyRange(low, high));
        }
        Ok(Self { low, high })
    }

    pub fn full() -> Self {
        Self { low: 0, high: 127 }
    }

    pub fn contains(&self, note: u8) -> bool {
        note >= self.low && note <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VelocityRange {
    pub low: u8,
    pub high: u8,
}

impl VelocityRange {
    pub fn new(low: u8, high: u8) -> Result<Self, RegionError> {
        if low > 127 || high > 127 || low > high {
            return Err(RegionError::InvalidVelocityRange(low, high));
        }
        Ok(Self { low, high })
    }

    pub fn full() -> Self {
        Self { low: 0, high: 127 }
    }

    pub fn contains(&self, velocity: u8) -> bool {
        velocity >= self.low && velocity <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSpan {
    pub fade_in_start: u8,
    pub fade_in_end: u8,
    pub fade_out_start: u8,
    pub fade_out_end: u8,
}

impl CrossfadeSpan {
    pub fn new(
        fade_in_start: u8,
        fade_in_end: u8,
        fade_out_start: u8,
        fade_out_end: u8,
    ) -> Result<Self, RegionError> {
        if fade_in_start > 127 || fade_in_end > 127 || fade_out_start > 127 || fade_out_end > 127 {
            return Err(RegionError::InvalidCrossfadeRange(String::from(
                "淡入或淡出端点必须位于 0..=127",
            )));
        }
        if fade_in_start > fade_in_end {
            return Err(RegionError::InvalidCrossfadeRange(String::from(
                "淡入起点不能大于淡入终点",
            )));
        }
        if fade_out_start > fade_out_end {
            return Err(RegionError::InvalidCrossfadeRange(String::from(
                "淡出起点不能大于淡出终点",
            )));
        }
        if fade_in_end > fade_out_start {
            return Err(RegionError::InvalidCrossfadeRange(String::from(
                "淡入终点不能大于淡出起点",
            )));
        }
        Ok(Self {
            fade_in_start,
            fade_in_end,
            fade_out_start,
            fade_out_end,
        })
    }

    pub fn weight(&self, value: u8, curve: CrossfadeCurve) -> f64 {
        if value < self.fade_in_start || value > self.fade_out_end {
            return 0.0;
        }
        let linear = if value < self.fade_in_end && self.fade_in_end > self.fade_in_start {
            let num = f64::from(value - self.fade_in_start);
            let den = f64::from(self.fade_in_end - self.fade_in_start);
            num / den
        } else if value > self.fade_out_start && self.fade_out_end > self.fade_out_start {
            let num = f64::from(self.fade_out_end - value);
            let den = f64::from(self.fade_out_end - self.fade_out_start);
            num / den
        } else {
            1.0
        };
        apply_curve(linear.clamp(0.0, 1.0), curve)
    }
}

fn apply_curve(linear: f64, curve: CrossfadeCurve) -> f64 {
    let x = linear.clamp(0.0, 1.0);
    match curve {
        CrossfadeCurve::Linear => x,
        CrossfadeCurve::EqualPower => (x * std::f64::consts::FRAC_PI_2).sin(),
        CrossfadeCurve::GainCurve => x * x,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopSpec {
    pub mode: LoopMode,
    pub start_frame: u64,
    pub end_frame: u64,
    pub crossfade_frames: u64,
    pub fine_tune_cents: i32,
}

impl LoopSpec {
    pub fn none() -> Self {
        Self {
            mode: LoopMode::NoLoop,
            start_frame: 0,
            end_frame: 0,
            crossfade_frames: 0,
            fine_tune_cents: 0,
        }
    }

    pub fn validate(&self, sample_frames: u64) -> Result<(), RegionError> {
        if sample_frames == 0 {
            return Err(RegionError::InvalidSampleBounds(String::from(
                "采样总帧数必须大于 0",
            )));
        }
        if !(-1200..=1200).contains(&self.fine_tune_cents) {
            return Err(RegionError::InvalidTuneCents(self.fine_tune_cents));
        }
        match self.mode {
            LoopMode::NoLoop | LoopMode::OneShot => Ok(()),
            LoopMode::LoopContinuous | LoopMode::LoopSustain => {
                if self.start_frame >= self.end_frame {
                    return Err(RegionError::InvalidLoopPoints(String::from(
                        "循环起点帧必须小于循环终点帧",
                    )));
                }
                if self.end_frame > sample_frames {
                    return Err(RegionError::InvalidLoopPoints(format!(
                        "循环终点帧 {} 超出采样总帧数 {}",
                        self.end_frame, sample_frames
                    )));
                }
                let loop_len = self.end_frame - self.start_frame;
                if self.crossfade_frames > loop_len / 2 {
                    return Err(RegionError::InvalidLoopPoints(String::from(
                        "循环交叉淡变帧数不能超过循环区间长度的一半",
                    )));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleRegion {
    pub id: u32,
    pub name: String,
    pub format: SoundfontFormat,
    pub sample_path: String,
    pub sample_frames: u64,
    pub sample_rate_hz: u32,
    pub root_key: u8,
    pub key_range: KeyRange,
    pub velocity_range: VelocityRange,
    pub key_crossfade: Option<CrossfadeSpan>,
    pub velocity_crossfade: Option<CrossfadeSpan>,
    pub crossfade_curve: CrossfadeCurve,
    pub loop_spec: LoopSpec,
    pub gain_db: f64,
    pub pan: f64,
    pub coarse_tune_semitones: i32,
    pub fine_tune_cents: i32,
    pub group_id: Option<u32>,
    pub exclusive_class: Option<u32>,
    pub round_robin_seq_length: u8,
    pub round_robin_seq_position: u8,
    pub tags: BTreeSet<String>,
}

impl SampleRegion {
    pub fn validate(&self) -> Result<(), RegionError> {
        if self.name.trim().is_empty() {
            return Err(RegionError::EmptyRegionName);
        }
        if self.sample_path.trim().is_empty() {
            return Err(RegionError::EmptySamplePath);
        }
        if self.sample_frames == 0 {
            return Err(RegionError::InvalidSampleBounds(String::from(
                "采样总帧数必须大于 0",
            )));
        }
        if self.sample_rate_hz == 0 {
            return Err(RegionError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.root_key > 127 {
            return Err(RegionError::InvalidRootKey(self.root_key));
        }
        KeyRange::new(self.key_range.low, self.key_range.high)?;
        VelocityRange::new(self.velocity_range.low, self.velocity_range.high)?;
        if let Some(span) = self.key_crossfade {
            CrossfadeSpan::new(
                span.fade_in_start,
                span.fade_in_end,
                span.fade_out_start,
                span.fade_out_end,
            )?;
            if span.fade_in_start < self.key_range.low || span.fade_out_end > self.key_range.high {
                return Err(RegionError::InvalidCrossfadeRange(String::from(
                    "键位交叉淡变区间必须位于区域键位范围内",
                )));
            }
        }
        if let Some(span) = self.velocity_crossfade {
            CrossfadeSpan::new(
                span.fade_in_start,
                span.fade_in_end,
                span.fade_out_start,
                span.fade_out_end,
            )?;
            if span.fade_in_start < self.velocity_range.low
                || span.fade_out_end > self.velocity_range.high
            {
                return Err(RegionError::InvalidCrossfadeRange(String::from(
                    "力度交叉淡变区间必须位于区域力度范围内",
                )));
            }
        }
        self.loop_spec.validate(self.sample_frames)?;
        if !self.gain_db.is_finite() || self.gain_db < -144.0 || self.gain_db > 24.0 {
            return Err(RegionError::InvalidGainDb(format!(
                "增益 {} 超出 -144.0..=24.0 dB 范围",
                self.gain_db
            )));
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(RegionError::InvalidPan(format!(
                "声像 {} 超出 -1.0..=1.0 范围",
                self.pan
            )));
        }
        if !(-1200..=1200).contains(&self.fine_tune_cents) {
            return Err(RegionError::InvalidTuneCents(self.fine_tune_cents));
        }
        if self.round_robin_seq_length > 0 {
            if self.round_robin_seq_position == 0
                || self.round_robin_seq_position > self.round_robin_seq_length
            {
                return Err(RegionError::InvalidRoundRobin(
                    self.round_robin_seq_position,
                    self.round_robin_seq_length,
                ));
            }
        } else if self.round_robin_seq_position != 0 {
            return Err(RegionError::InvalidRoundRobin(
                self.round_robin_seq_position,
                self.round_robin_seq_length,
            ));
        }
        Ok(())
    }

    pub fn key_weight(&self, note: u8) -> f64 {
        if !self.key_range.contains(note) {
            return 0.0;
        }
        match self.key_crossfade {
            Some(span) => span.weight(note, self.crossfade_curve),
            None => 1.0,
        }
    }

    pub fn velocity_weight(&self, velocity: u8) -> f64 {
        if !self.velocity_range.contains(velocity) {
            return 0.0;
        }
        match self.velocity_crossfade {
            Some(span) => span.weight(velocity, self.crossfade_curve),
            None => 1.0,
        }
    }

    pub fn matches_round_robin(&self, counter: u64) -> bool {
        if self.round_robin_seq_length == 0 {
            return true;
        }
        let len = u64::from(self.round_robin_seq_length);
        let slot = (counter % len) as u8 + 1;
        slot == self.round_robin_seq_position
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityLayerMatch {
    pub region_id: u32,
    pub key_weight: f64,
    pub velocity_weight: f64,
    pub combined_weight: f64,
    pub pitch_ratio: f64,
    pub gain_linear: f64,
    pub effective_loop_start: u64,
    pub effective_loop_end: u64,
}

#[derive(Debug, Clone, Default)]
pub struct RegionBank {
    regions: BTreeMap<u32, SampleRegion>,
}

impl RegionBank {
    pub fn new() -> Self {
        Self {
            regions: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, region: SampleRegion) -> Result<(), RegionError> {
        region.validate()?;
        if self.regions.contains_key(&region.id) {
            return Err(RegionError::DuplicateRegionId(region.id));
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&SampleRegion> {
        self.regions.get(&id)
    }

    pub fn remove(&mut self, id: u32) -> Option<SampleRegion> {
        self.regions.remove(&id)
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub fn resolve_note(
        &self,
        note: u8,
        velocity: u8,
        round_robin_counter: u64,
    ) -> Vec<VelocityLayerMatch> {
        if note > 127 || velocity > 127 {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for region in self.regions.values() {
            if !region.matches_round_robin(round_robin_counter) {
                continue;
            }
            let kw = region.key_weight(note);
            if kw <= 0.0 {
                continue;
            }
            let vw = region.velocity_weight(velocity);
            if vw <= 0.0 {
                continue;
            }
            let combined = kw * vw;
            let pitch = compute_pitch_ratio(
                note,
                region.root_key,
                region.coarse_tune_semitones,
                region.fine_tune_cents,
            );
            let gain_linear = db_to_linear(region.gain_db) * combined;
            let (eff_start, eff_end) = match region.loop_spec.mode {
                LoopMode::LoopContinuous | LoopMode::LoopSustain => {
                    (region.loop_spec.start_frame, region.loop_spec.end_frame)
                }
                LoopMode::NoLoop | LoopMode::OneShot => (0, region.sample_frames),
            };
            matches.push(VelocityLayerMatch {
                region_id: region.id,
                key_weight: kw,
                velocity_weight: vw,
                combined_weight: combined,
                pitch_ratio: pitch,
                gain_linear,
                effective_loop_start: eff_start,
                effective_loop_end: eff_end,
            });
        }
        matches
    }

    pub fn detect_velocity_gaps(&self, note: u8) -> Vec<VelocityRange> {
        if note > 127 {
            return Vec::new();
        }
        let mut covered = [false; 128];
        for region in self.regions.values() {
            if region.key_range.contains(note) {
                for v in region.velocity_range.low..=region.velocity_range.high {
                    covered[usize::from(v)] = true;
                }
            }
        }
        collect_gaps(&covered, 0, 127)
            .into_iter()
            .filter_map(|(lo, hi)| VelocityRange::new(lo, hi).ok())
            .collect()
    }

    pub fn detect_key_gaps(&self, low_key: u8, high_key: u8) -> Vec<KeyRange> {
        if low_key > 127 || high_key > 127 || low_key > high_key {
            return Vec::new();
        }
        let mut covered = [false; 128];
        for region in self.regions.values() {
            for k in region.key_range.low..=region.key_range.high {
                covered[usize::from(k)] = true;
            }
        }
        collect_gaps(&covered, low_key, high_key)
            .into_iter()
            .filter_map(|(lo, hi)| KeyRange::new(lo, hi).ok())
            .collect()
    }

    pub fn group_ids(&self) -> BTreeSet<u32> {
        let mut groups = BTreeSet::new();
        for region in self.regions.values() {
            if let Some(group) = region.group_id {
                groups.insert(group);
            }
        }
        groups
    }

    pub fn summary_by_format(&self) -> BTreeMap<SoundfontFormat, usize> {
        let mut counts = BTreeMap::new();
        for region in self.regions.values() {
            *counts.entry(region.format).or_insert(0) += 1;
        }
        counts
    }
}

fn collect_gaps(covered: &[bool; 128], start: u8, end: u8) -> Vec<(u8, u8)> {
    let mut gaps = Vec::new();
    let mut in_gap = false;
    let mut gap_start = 0u8;
    for idx in start..=end {
        if !covered[usize::from(idx)] {
            if !in_gap {
                in_gap = true;
                gap_start = idx;
            }
        } else if in_gap {
            gaps.push((gap_start, idx - 1));
            in_gap = false;
        }
    }
    if in_gap {
        gaps.push((gap_start, end));
    }
    gaps
}

pub fn compute_pitch_ratio(
    midi_note: u8,
    root_key: u8,
    coarse_semitones: i32,
    fine_cents: i32,
) -> f64 {
    let total_semitones = f64::from(i32::from(midi_note) - i32::from(root_key) + coarse_semitones)
        + f64::from(fine_cents) / 100.0;
    (total_semitones / 12.0).exp2()
}

pub fn db_to_linear(gain_db: f64) -> f64 {
    if gain_db <= -144.0 {
        return 0.0;
    }
    10.0_f64.powf(gain_db / 20.0)
}

pub fn advance_loop_position(
    current_frame: u64,
    advance_frames: u64,
    spec: &LoopSpec,
    sample_frames: u64,
    note_released: bool,
) -> Option<u64> {
    if sample_frames == 0 {
        return None;
    }
    let next = current_frame.saturating_add(advance_frames);
    let should_loop = match spec.mode {
        LoopMode::LoopContinuous => true,
        LoopMode::LoopSustain => !note_released,
        LoopMode::NoLoop | LoopMode::OneShot => false,
    };
    if should_loop && spec.start_frame < spec.end_frame && spec.end_frame <= sample_frames {
        if next < spec.end_frame {
            return Some(next);
        }
        let loop_len = spec.end_frame - spec.start_frame;
        let offset = (next - spec.start_frame) % loop_len;
        Some(spec.start_frame + offset)
    } else if next < sample_frames {
        Some(next)
    } else {
        None
    }
}

pub fn compute_crossfade_gain(
    position_in_sample: u64,
    spec: &LoopSpec,
    curve: CrossfadeCurve,
) -> f64 {
    if spec.crossfade_frames == 0 {
        return 1.0;
    }
    match spec.mode {
        LoopMode::NoLoop | LoopMode::OneShot => return 1.0,
        LoopMode::LoopContinuous | LoopMode::LoopSustain => {}
    }
    if position_in_sample < spec.start_frame || position_in_sample >= spec.end_frame {
        return 1.0;
    }
    let fade = spec.crossfade_frames;
    let tail_start = spec.end_frame.saturating_sub(fade);
    if position_in_sample >= tail_start {
        let remaining = spec.end_frame - position_in_sample;
        let ratio = (remaining as f64) / (fade as f64);
        apply_curve(ratio, curve)
    } else {
        1.0
    }
}

fn opt_or<T>(value: Option<T>, fallback: T) -> T {
    match value {
        Some(v) => v,
        None => fallback,
    }
}

fn parse_u8_opcode(
    opcodes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<u8>, RegionError> {
    match opcodes.get(key) {
        Some(raw) => raw
            .trim()
            .parse::<u8>()
            .map(Some)
            .map_err(|_| RegionError::ParseError(format!("指令 {key} 的整数值无法解析：{raw}"))),
        None => Ok(None),
    }
}

fn parse_u32_opcode(
    opcodes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<u32>, RegionError> {
    match opcodes.get(key) {
        Some(raw) => raw
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| RegionError::ParseError(format!("指令 {key} 的整数值无法解析：{raw}"))),
        None => Ok(None),
    }
}

fn parse_u64_opcode(
    opcodes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<u64>, RegionError> {
    match opcodes.get(key) {
        Some(raw) => raw
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| RegionError::ParseError(format!("指令 {key} 的帧数值无法解析：{raw}"))),
        None => Ok(None),
    }
}

fn parse_i32_opcode(
    opcodes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<i32>, RegionError> {
    match opcodes.get(key) {
        Some(raw) => raw.trim().parse::<i32>().map(Some).map_err(|_| {
            RegionError::ParseError(format!("指令 {key} 的有符号整数值无法解析：{raw}"))
        }),
        None => Ok(None),
    }
}

fn parse_f64_opcode(
    opcodes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Option<f64>, RegionError> {
    match opcodes.get(key) {
        Some(raw) => {
            raw.trim().parse::<f64>().map(Some).map_err(|_| {
                RegionError::ParseError(format!("指令 {key} 的浮点数值无法解析：{raw}"))
            })
        }
        None => Ok(None),
    }
}

pub fn parse_sfz_region(
    id: u32,
    format: SoundfontFormat,
    opcodes: &BTreeMap<String, String>,
) -> Result<SampleRegion, RegionError> {
    let sample_path = match opcodes.get("sample") {
        Some(s) => s.trim().to_string(),
        None => String::new(),
    };
    let name = match opcodes
        .get("name")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        Some(s) => s.to_string(),
        None => sample_path.clone(),
    };
    let sample_frames = opt_or(parse_u64_opcode(opcodes, "sample_frames")?, 44_100);
    let sample_rate_hz = opt_or(parse_u32_opcode(opcodes, "sample_rate")?, 44_100);

    let single_key = parse_u8_opcode(opcodes, "key")?;
    let lokey = opt_or(parse_u8_opcode(opcodes, "lokey")?.or(single_key), 0);
    let hikey = opt_or(parse_u8_opcode(opcodes, "hikey")?.or(single_key), 127);
    let root_key = opt_or(
        parse_u8_opcode(opcodes, "pitch_keycenter")?.or(single_key),
        60,
    );
    let key_range = KeyRange::new(lokey, hikey)?;

    let lovel = opt_or(parse_u8_opcode(opcodes, "lovel")?, 0);
    let hivel = opt_or(parse_u8_opcode(opcodes, "hivel")?, 127);
    let velocity_range = VelocityRange::new(lovel, hivel)?;

    let key_crossfade = match (
        parse_u8_opcode(opcodes, "xfin_lokey")?,
        parse_u8_opcode(opcodes, "xfin_hikey")?,
        parse_u8_opcode(opcodes, "xfout_lokey")?,
        parse_u8_opcode(opcodes, "xfout_hikey")?,
    ) {
        (None, None, None, None) => None,
        (in_lo, in_hi, out_lo, out_hi) => {
            let a = opt_or(in_lo, key_range.low);
            let b = opt_or(in_hi, a);
            let d = opt_or(out_hi, key_range.high);
            let c = opt_or(out_lo, d);
            Some(CrossfadeSpan::new(a, b, c, d)?)
        }
    };

    let velocity_crossfade = match (
        parse_u8_opcode(opcodes, "xfin_lovel")?,
        parse_u8_opcode(opcodes, "xfin_hivel")?,
        parse_u8_opcode(opcodes, "xfout_lovel")?,
        parse_u8_opcode(opcodes, "xfout_hivel")?,
    ) {
        (None, None, None, None) => None,
        (in_lo, in_hi, out_lo, out_hi) => {
            let a = opt_or(in_lo, velocity_range.low);
            let b = opt_or(in_hi, a);
            let d = opt_or(out_hi, velocity_range.high);
            let c = opt_or(out_lo, d);
            Some(CrossfadeSpan::new(a, b, c, d)?)
        }
    };

    let crossfade_curve = match opcodes.get("xf_velcurve").map(|s| s.trim()) {
        None | Some("power") => CrossfadeCurve::EqualPower,
        Some("linear") => CrossfadeCurve::Linear,
        Some("gain") => CrossfadeCurve::GainCurve,
        Some(other) => {
            return Err(RegionError::ParseError(format!(
                "不支持的交叉淡变曲线：{other}"
            )));
        }
    };

    let loop_mode = match opcodes.get("loop_mode").map(|s| s.trim()) {
        None | Some("no_loop") => LoopMode::NoLoop,
        Some("one_shot") => LoopMode::OneShot,
        Some("loop_continuous") => LoopMode::LoopContinuous,
        Some("loop_sustain") => LoopMode::LoopSustain,
        Some(other) => {
            return Err(RegionError::ParseError(format!(
                "不支持的循环模式：{other}"
            )));
        }
    };

    let loop_start = opt_or(parse_u64_opcode(opcodes, "loop_start")?, 0);
    let loop_end = opt_or(parse_u64_opcode(opcodes, "loop_end")?, 0);
    let loop_crossfade = opt_or(parse_u64_opcode(opcodes, "loop_crossfade")?, 0);
    let loop_spec = LoopSpec {
        mode: loop_mode,
        start_frame: loop_start,
        end_frame: loop_end,
        crossfade_frames: loop_crossfade,
        fine_tune_cents: 0,
    };

    let gain_db = opt_or(parse_f64_opcode(opcodes, "volume")?, 0.0);
    let pan = opt_or(parse_f64_opcode(opcodes, "pan")?, 0.0) / 100.0;
    let coarse_tune_semitones = opt_or(parse_i32_opcode(opcodes, "transpose")?, 0);
    let fine_tune_cents = opt_or(parse_i32_opcode(opcodes, "tune")?, 0);
    let group_id = parse_u32_opcode(opcodes, "group")?;
    let exclusive_class = parse_u32_opcode(opcodes, "off_by")?;
    let round_robin_seq_length = opt_or(parse_u8_opcode(opcodes, "seq_length")?, 0);
    let round_robin_seq_position = opt_or(parse_u8_opcode(opcodes, "seq_position")?, 0);

    let region = SampleRegion {
        id,
        name,
        format,
        sample_path,
        sample_frames,
        sample_rate_hz,
        root_key,
        key_range,
        velocity_range,
        key_crossfade,
        velocity_crossfade,
        crossfade_curve,
        loop_spec,
        gain_db,
        pan,
        coarse_tune_semitones,
        fine_tune_cents,
        group_id,
        exclusive_class,
        round_robin_seq_length,
        round_robin_seq_position,
        tags: BTreeSet::new(),
    };
    region.validate()?;
    Ok(region)
}

#[cfg(test)]
mod tests;
