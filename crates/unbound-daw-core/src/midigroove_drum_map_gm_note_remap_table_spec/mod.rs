use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_VALUE: u8 = 127;
const MIN_GAMMA: f64 = 0.2;
const MAX_GAMMA: f64 = 5.0;
const MIN_SCALE: f64 = 0.0;
const MAX_SCALE: f64 = 4.0;
const MIN_OFFSET: i16 = -127;
const MAX_OFFSET: i16 = 127;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumMapStandard {
    GeneralMidi,
    Bfd,
    SuperiorDrummer,
    AddictiveDrums,
    Custom,
}

impl DrumMapStandard {
    pub fn code(self) -> &'static str {
        match self {
            Self::GeneralMidi => "gm",
            Self::Bfd => "bfd",
            Self::SuperiorDrummer => "superior",
            Self::AddictiveDrums => "addictive",
            Self::Custom => "custom",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::GeneralMidi => "通用 MIDI 鼓组",
            Self::Bfd => "BFD 鼓组",
            Self::SuperiorDrummer => "Superior Drummer 鼓组",
            Self::AddictiveDrums => "Addictive Drums 鼓组",
            Self::Custom => "自定义鼓组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumCategory {
    Kick,
    Snare,
    HiHat,
    Tom,
    Cymbal,
    Percussion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumPiece {
    Kick,
    KickAlt,
    Snare,
    SnareRimshot,
    SnareSideStick,
    SnareAlt,
    HiHatClosed,
    HiHatPedal,
    HiHatHalfOpen,
    HiHatOpen,
    TomFloorLow,
    TomLow,
    TomMidLow,
    TomMid,
    TomMidHigh,
    TomHigh,
    Crash1,
    Crash2,
    Ride1,
    RideBell,
    RideEdge,
    China,
    Splash,
    Clap,
    Cowbell,
    Tambourine,
    Shaker,
}

impl DrumPiece {
    pub fn all() -> &'static [DrumPiece] {
        &[
            Self::Kick,
            Self::KickAlt,
            Self::Snare,
            Self::SnareRimshot,
            Self::SnareSideStick,
            Self::SnareAlt,
            Self::HiHatClosed,
            Self::HiHatPedal,
            Self::HiHatHalfOpen,
            Self::HiHatOpen,
            Self::TomFloorLow,
            Self::TomLow,
            Self::TomMidLow,
            Self::TomMid,
            Self::TomMidHigh,
            Self::TomHigh,
            Self::Crash1,
            Self::Crash2,
            Self::Ride1,
            Self::RideBell,
            Self::RideEdge,
            Self::China,
            Self::Splash,
            Self::Clap,
            Self::Cowbell,
            Self::Tambourine,
            Self::Shaker,
        ]
    }

    pub fn category(self) -> DrumCategory {
        match self {
            Self::Kick | Self::KickAlt => DrumCategory::Kick,
            Self::Snare | Self::SnareRimshot | Self::SnareSideStick | Self::SnareAlt => {
                DrumCategory::Snare
            }
            Self::HiHatClosed | Self::HiHatPedal | Self::HiHatHalfOpen | Self::HiHatOpen => {
                DrumCategory::HiHat
            }
            Self::TomFloorLow
            | Self::TomLow
            | Self::TomMidLow
            | Self::TomMid
            | Self::TomMidHigh
            | Self::TomHigh => DrumCategory::Tom,
            Self::Crash1
            | Self::Crash2
            | Self::Ride1
            | Self::RideBell
            | Self::RideEdge
            | Self::China
            | Self::Splash => DrumCategory::Cymbal,
            Self::Clap | Self::Cowbell | Self::Tambourine | Self::Shaker => {
                DrumCategory::Percussion
            }
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::KickAlt => "副底鼓",
            Self::Snare => "军鼓",
            Self::SnareRimshot => "军鼓边击",
            Self::SnareSideStick => "军鼓鼓棒轻击",
            Self::SnareAlt => "副军鼓",
            Self::HiHatClosed => "闭踩镲",
            Self::HiHatPedal => "踩镲踏板",
            Self::HiHatHalfOpen => "半开踩镲",
            Self::HiHatOpen => "开踩镲",
            Self::TomFloorLow => "低地鼓",
            Self::TomLow => "低通鼓",
            Self::TomMidLow => "中低通鼓",
            Self::TomMid => "中通鼓",
            Self::TomMidHigh => "中高通鼓",
            Self::TomHigh => "高通鼓",
            Self::Crash1 => "主吊镲",
            Self::Crash2 => "副吊镲",
            Self::Ride1 => "叮叮镲",
            Self::RideBell => "叮叮镲帽",
            Self::RideEdge => "叮叮镲边",
            Self::China => "中国镲",
            Self::Splash => "水花镲",
            Self::Clap => "拍手",
            Self::Cowbell => "牛铃",
            Self::Tambourine => "铃鼓",
            Self::Shaker => "沙锤",
        }
    }

    pub fn is_hihat_group(self) -> bool {
        self.category() == DrumCategory::HiHat
    }

    pub fn default_choke_group(self) -> Option<u8> {
        if self.is_hihat_group() { Some(1) } else { None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityCurveKind {
    Linear,
    Soft,
    Hard,
    SCurve,
    Fixed { value: u8 },
    CustomGamma { gamma: f64 },
    PiecewiseLinear { points: Vec<(u8, u8)> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveConfig {
    pub kind: VelocityCurveKind,
    pub input_min: u8,
    pub input_max: u8,
    pub output_min: u8,
    pub output_max: u8,
    pub scale: f64,
    pub offset: i16,
    pub preserve_zero: bool,
}

impl Default for VelocityCurveConfig {
    fn default() -> Self {
        Self {
            kind: VelocityCurveKind::Linear,
            input_min: 1,
            input_max: MAX_MIDI_VALUE,
            output_min: 1,
            output_max: MAX_MIDI_VALUE,
            scale: 1.0,
            offset: 0,
            preserve_zero: true,
        }
    }
}

impl VelocityCurveConfig {
    pub fn linear() -> Self {
        Self::default()
    }

    pub fn with_kind(kind: VelocityCurveKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.input_min > MAX_MIDI_VALUE || self.input_max > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidVelocityRange {
                min: self.input_min,
                max: self.input_max,
            });
        }
        if self.input_min > self.input_max {
            return Err(DrumMapError::InvalidVelocityRange {
                min: self.input_min,
                max: self.input_max,
            });
        }
        if self.output_min > MAX_MIDI_VALUE || self.output_max > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidVelocityRange {
                min: self.output_min,
                max: self.output_max,
            });
        }
        if self.output_min > self.output_max {
            return Err(DrumMapError::InvalidVelocityRange {
                min: self.output_min,
                max: self.output_max,
            });
        }
        if !self.scale.is_finite() || self.scale < MIN_SCALE || self.scale > MAX_SCALE {
            return Err(DrumMapError::InvalidScale { scale: self.scale });
        }
        if self.offset < MIN_OFFSET || self.offset > MAX_OFFSET {
            return Err(DrumMapError::InvalidOffset {
                offset: self.offset,
            });
        }
        match &self.kind {
            VelocityCurveKind::Fixed { value } => {
                if *value > MAX_MIDI_VALUE {
                    return Err(DrumMapError::InvalidMidiNote {
                        field: "固定力度值",
                        note: *value,
                    });
                }
            }
            VelocityCurveKind::CustomGamma { gamma } => {
                if !gamma.is_finite() || *gamma < MIN_GAMMA || *gamma > MAX_GAMMA {
                    return Err(DrumMapError::InvalidGamma { gamma: *gamma });
                }
            }
            VelocityCurveKind::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return Err(DrumMapError::InvalidPiecewisePoints {
                        reason: "分段线性力度曲线至少需要 2 个控制点",
                    });
                }
                let mut prev_x: Option<u8> = None;
                for &(x, y) in points {
                    if x > MAX_MIDI_VALUE || y > MAX_MIDI_VALUE {
                        return Err(DrumMapError::InvalidPiecewisePoints {
                            reason: "分段线性力度曲线控制点超出 0..=127 范围",
                        });
                    }
                    if let Some(px) = prev_x
                        && x <= px
                    {
                        return Err(DrumMapError::InvalidPiecewisePoints {
                            reason: "分段线性力度曲线输入坐标必须严格递增",
                        });
                    }
                    prev_x = Some(x);
                }
            }
            VelocityCurveKind::Linear
            | VelocityCurveKind::Soft
            | VelocityCurveKind::Hard
            | VelocityCurveKind::SCurve => {}
        }
        Ok(())
    }

    pub fn apply(&self, velocity: u8) -> Result<u8, DrumMapError> {
        self.validate()?;
        if velocity > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidMidiNote {
                field: "输入力度",
                note: velocity,
            });
        }
        if velocity == 0 && self.preserve_zero {
            return Ok(0);
        }
        let clamped_in = velocity.clamp(self.input_min, self.input_max);
        let span_in = f64::from(self.input_max.saturating_sub(self.input_min));
        let normalized = if span_in <= f64::EPSILON {
            1.0
        } else {
            f64::from(clamped_in.saturating_sub(self.input_min)) / span_in
        };

        let shaped = match &self.kind {
            VelocityCurveKind::Linear => normalized,
            VelocityCurveKind::Soft => normalized.powf(0.65),
            VelocityCurveKind::Hard => normalized.powf(1.65),
            VelocityCurveKind::SCurve => normalized * normalized * (3.0 - 2.0 * normalized),
            VelocityCurveKind::Fixed { value } => {
                let raw = (f64::from(*value) * self.scale + f64::from(self.offset)).round();
                return Ok(raw.clamp(f64::from(self.output_min), f64::from(self.output_max)) as u8);
            }
            VelocityCurveKind::CustomGamma { gamma } => normalized.powf(*gamma),
            VelocityCurveKind::PiecewiseLinear { points } => {
                let y = eval_piecewise_linear(points, clamped_in);
                let raw = (y * self.scale + f64::from(self.offset)).round();
                return Ok(raw.clamp(f64::from(self.output_min), f64::from(self.output_max)) as u8);
            }
        };

        let span_out = f64::from(self.output_max.saturating_sub(self.output_min));
        let base_out = f64::from(self.output_min) + shaped * span_out;
        let final_out = (base_out * self.scale + f64::from(self.offset)).round();
        let clamped_out = final_out.clamp(f64::from(self.output_min), f64::from(self.output_max));
        Ok(clamped_out as u8)
    }
}

fn eval_piecewise_linear(points: &[(u8, u8)], x: u8) -> f64 {
    let Some(&(first_x, first_y)) = points.first() else {
        return f64::from(x);
    };
    if x <= first_x {
        return f64::from(first_y);
    }
    let Some(&(last_x, last_y)) = points.last() else {
        return f64::from(x);
    };
    if x >= last_x {
        return f64::from(last_y);
    }
    for pair in points.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x >= x0 && x <= x1 {
            let dx = f64::from(x1.saturating_sub(x0));
            if dx <= f64::EPSILON {
                return f64::from(y0);
            }
            let t = f64::from(x.saturating_sub(x0)) / dx;
            return f64::from(y0) + (f64::from(y1) - f64::from(y0)) * t;
        }
    }
    f64::from(last_y)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedFallbackPolicy {
    Drop,
    PassThrough,
    ClampToNearestPiece,
    RouteToDefaultNote { note: u8 },
    RouteToPiece { piece: DrumPiece },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumNoteEntry {
    pub source_note: u8,
    pub target_note: u8,
    pub piece: DrumPiece,
    pub velocity_curve: Option<VelocityCurveConfig>,
    pub choke_group: Option<u8>,
    pub gain_db: f64,
    pub articulation_tag: String,
}

impl DrumNoteEntry {
    pub fn simple(source_note: u8, target_note: u8, piece: DrumPiece) -> Self {
        Self {
            source_note,
            target_note,
            piece,
            velocity_curve: None,
            choke_group: piece.default_choke_group(),
            gain_db: 0.0,
            articulation_tag: String::from("标准"),
        }
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.source_note > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidMidiNote {
                field: "源音高",
                note: self.source_note,
            });
        }
        if self.target_note > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidMidiNote {
                field: "目标音高",
                note: self.target_note,
            });
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(DrumMapError::InvalidGainDb {
                gain_db: self.gain_db,
            });
        }
        if let Some(curve) = &self.velocity_curve {
            curve.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumNoteEvent {
    pub tick: u64,
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemapResolution {
    Direct,
    FallbackPassThrough,
    FallbackNearest { matched_source: u8 },
    FallbackDefaultNote,
    FallbackPiece { piece: DrumPiece },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemappedDrumEvent {
    pub event: DrumNoteEvent,
    pub piece: Option<DrumPiece>,
    pub resolution: RemapResolution,
    pub choke_group: Option<u8>,
    pub gain_db: f64,
    pub original_note: u8,
    pub original_velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemapOutcome {
    Mapped(RemappedDrumEvent),
    Dropped { source_note: u8, tick: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemapBatchReport {
    pub mapped_events: Vec<RemappedDrumEvent>,
    pub mapped_count: usize,
    pub fallback_count: usize,
    pub dropped_count: usize,
    pub per_piece_counts: BTreeMap<DrumPiece, usize>,
    pub unmapped_source_notes: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageReport {
    pub entry_count: usize,
    pub unique_target_notes: usize,
    pub covered_pieces: BTreeSet<DrumPiece>,
    pub missing_pieces: BTreeSet<DrumPiece>,
    pub duplicate_targets: BTreeMap<u8, Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeEvent {
    pub tick: u64,
    pub choke_group: u8,
    pub choked_note: u8,
    pub triggering_note: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumMapError {
    InvalidMidiNote {
        field: &'static str,
        note: u8,
    },
    InvalidVelocityRange {
        min: u8,
        max: u8,
    },
    InvalidGamma {
        gamma: f64,
    },
    InvalidScale {
        scale: f64,
    },
    InvalidOffset {
        offset: i16,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidPiecewisePoints {
        reason: &'static str,
    },
    DuplicateMapping {
        source_note: u8,
    },
    MissingCanonicalPiece {
        standard: DrumMapStandard,
        piece: DrumPiece,
    },
    InvalidFallbackNote {
        note: u8,
    },
    EmptyMap,
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { field, note } => {
                write!(f, "{field}超出有效 MIDI 范围 0..=127：{note}")
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "力度范围无效：最小值为 {min}，最大值为 {max}")
            }
            Self::InvalidGamma { gamma } => {
                write!(
                    f,
                    "力度曲线伽马值超出范围 {MIN_GAMMA}..={MAX_GAMMA}：{gamma}"
                )
            }
            Self::InvalidScale { scale } => {
                write!(f, "力度缩放系数超出范围 {MIN_SCALE}..={MAX_SCALE}：{scale}")
            }
            Self::InvalidOffset { offset } => {
                write!(
                    f,
                    "力度偏移值超出范围 {MIN_OFFSET}..={MAX_OFFSET}：{offset}"
                )
            }
            Self::InvalidGainDb { gain_db } => {
                write!(
                    f,
                    "音符增益超出范围 {MIN_GAIN_DB}..={MAX_GAIN_DB} dB：{gain_db}"
                )
            }
            Self::InvalidPiecewisePoints { reason } => {
                write!(f, "力度曲线参数无效：{reason}")
            }
            Self::DuplicateMapping { source_note } => {
                write!(f, "存在重复的源音高映射：{source_note}")
            }
            Self::MissingCanonicalPiece { standard, piece } => {
                write!(
                    f,
                    "鼓组标准 {} 缺少鼓件映射：{}",
                    standard.display_name(),
                    piece.display_name()
                )
            }
            Self::InvalidFallbackNote { note } => {
                write!(f, "回退目标音高超出有效 MIDI 范围 0..=127：{note}")
            }
            Self::EmptyMap => {
                write!(f, "鼓组映射表不能为空")
            }
        }
    }
}

impl Error for DrumMapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumMapTable {
    pub name: String,
    pub source_standard: DrumMapStandard,
    pub target_standard: DrumMapStandard,
    pub entries: BTreeMap<u8, DrumNoteEntry>,
    pub piece_to_target: BTreeMap<DrumPiece, u8>,
    pub default_velocity_curve: VelocityCurveConfig,
    pub fallback_policy: UnmappedFallbackPolicy,
}

impl DrumMapTable {
    pub fn new(
        name: impl Into<String>,
        source_standard: DrumMapStandard,
        target_standard: DrumMapStandard,
    ) -> Self {
        Self {
            name: name.into(),
            source_standard,
            target_standard,
            entries: BTreeMap::new(),
            piece_to_target: BTreeMap::new(),
            default_velocity_curve: VelocityCurveConfig::linear(),
            fallback_policy: UnmappedFallbackPolicy::PassThrough,
        }
    }

    pub fn insert_entry(&mut self, entry: DrumNoteEntry) -> Result<(), DrumMapError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.source_note) {
            return Err(DrumMapError::DuplicateMapping {
                source_note: entry.source_note,
            });
        }
        self.piece_to_target
            .entry(entry.piece)
            .or_insert(entry.target_note);
        self.entries.insert(entry.source_note, entry);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.entries.is_empty() {
            return Err(DrumMapError::EmptyMap);
        }
        self.default_velocity_curve.validate()?;
        if let UnmappedFallbackPolicy::RouteToDefaultNote { note } = self.fallback_policy
            && note > MAX_MIDI_VALUE
        {
            return Err(DrumMapError::InvalidFallbackNote { note });
        }
        for (&key, entry) in &self.entries {
            entry.validate()?;
            if key != entry.source_note {
                return Err(DrumMapError::DuplicateMapping { source_note: key });
            }
        }
        Ok(())
    }

    pub fn remap_event(&self, event: DrumNoteEvent) -> Result<RemapOutcome, DrumMapError> {
        if event.note > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidMidiNote {
                field: "事件音高",
                note: event.note,
            });
        }
        if event.velocity > MAX_MIDI_VALUE {
            return Err(DrumMapError::InvalidMidiNote {
                field: "事件力度",
                note: event.velocity,
            });
        }

        if let Some(entry) = self.entries.get(&event.note) {
            let curve = entry
                .velocity_curve
                .as_ref()
                .unwrap_or(&self.default_velocity_curve);
            let mapped_velocity = curve.apply(event.velocity)?;
            let mut next_event = event;
            next_event.note = entry.target_note;
            next_event.velocity = mapped_velocity;
            return Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                event: next_event,
                piece: Some(entry.piece),
                resolution: RemapResolution::Direct,
                choke_group: entry.choke_group,
                gain_db: entry.gain_db,
                original_note: event.note,
                original_velocity: event.velocity,
            }));
        }

        match self.fallback_policy {
            UnmappedFallbackPolicy::Drop => Ok(RemapOutcome::Dropped {
                source_note: event.note,
                tick: event.tick,
            }),
            UnmappedFallbackPolicy::PassThrough => {
                let mapped_velocity = self.default_velocity_curve.apply(event.velocity)?;
                let mut next_event = event;
                next_event.velocity = mapped_velocity;
                Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                    event: next_event,
                    piece: None,
                    resolution: RemapResolution::FallbackPassThrough,
                    choke_group: None,
                    gain_db: 0.0,
                    original_note: event.note,
                    original_velocity: event.velocity,
                }))
            }
            UnmappedFallbackPolicy::ClampToNearestPiece => {
                let Some(nearest) = find_nearest_entry(&self.entries, event.note) else {
                    return Err(DrumMapError::EmptyMap);
                };
                let curve = nearest
                    .velocity_curve
                    .as_ref()
                    .unwrap_or(&self.default_velocity_curve);
                let mapped_velocity = curve.apply(event.velocity)?;
                let mut next_event = event;
                next_event.note = nearest.target_note;
                next_event.velocity = mapped_velocity;
                Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                    event: next_event,
                    piece: Some(nearest.piece),
                    resolution: RemapResolution::FallbackNearest {
                        matched_source: nearest.source_note,
                    },
                    choke_group: nearest.choke_group,
                    gain_db: nearest.gain_db,
                    original_note: event.note,
                    original_velocity: event.velocity,
                }))
            }
            UnmappedFallbackPolicy::RouteToDefaultNote { note } => {
                if note > MAX_MIDI_VALUE {
                    return Err(DrumMapError::InvalidFallbackNote { note });
                }
                let mapped_velocity = self.default_velocity_curve.apply(event.velocity)?;
                let mut next_event = event;
                next_event.note = note;
                next_event.velocity = mapped_velocity;
                Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                    event: next_event,
                    piece: None,
                    resolution: RemapResolution::FallbackDefaultNote,
                    choke_group: None,
                    gain_db: 0.0,
                    original_note: event.note,
                    original_velocity: event.velocity,
                }))
            }
            UnmappedFallbackPolicy::RouteToPiece { piece } => {
                let mapped_velocity = self.default_velocity_curve.apply(event.velocity)?;
                let mut next_event = event;
                next_event.velocity = mapped_velocity;
                if let Some(&target_note) = self.piece_to_target.get(&piece) {
                    next_event.note = target_note;
                    Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                        event: next_event,
                        piece: Some(piece),
                        resolution: RemapResolution::FallbackPiece { piece },
                        choke_group: piece.default_choke_group(),
                        gain_db: 0.0,
                        original_note: event.note,
                        original_velocity: event.velocity,
                    }))
                } else {
                    Ok(RemapOutcome::Mapped(RemappedDrumEvent {
                        event: next_event,
                        piece: None,
                        resolution: RemapResolution::FallbackPassThrough,
                        choke_group: None,
                        gain_db: 0.0,
                        original_note: event.note,
                        original_velocity: event.velocity,
                    }))
                }
            }
        }
    }

    pub fn remap_batch(&self, events: &[DrumNoteEvent]) -> Result<RemapBatchReport, DrumMapError> {
        self.validate()?;
        let mut mapped_events = Vec::with_capacity(events.len());
        let mut mapped_count = 0usize;
        let mut fallback_count = 0usize;
        let mut dropped_count = 0usize;
        let mut per_piece_counts: BTreeMap<DrumPiece, usize> = BTreeMap::new();
        let mut unmapped_source_notes = BTreeSet::new();

        for &event in events {
            match self.remap_event(event)? {
                RemapOutcome::Mapped(remapped) => {
                    if remapped.resolution == RemapResolution::Direct {
                        mapped_count += 1;
                    } else {
                        fallback_count += 1;
                        unmapped_source_notes.insert(remapped.original_note);
                    }
                    if let Some(piece) = remapped.piece {
                        *per_piece_counts.entry(piece).or_insert(0) += 1;
                    }
                    mapped_events.push(remapped);
                }
                RemapOutcome::Dropped { source_note, .. } => {
                    dropped_count += 1;
                    unmapped_source_notes.insert(source_note);
                }
            }
        }

        Ok(RemapBatchReport {
            mapped_events,
            mapped_count,
            fallback_count,
            dropped_count,
            per_piece_counts,
            unmapped_source_notes,
        })
    }

    pub fn invert(&self) -> Result<Self, DrumMapError> {
        self.validate()?;
        let mut inverted = Self::new(
            format!("{}（反向）", self.name),
            self.target_standard,
            self.source_standard,
        );
        inverted.default_velocity_curve = self.default_velocity_curve.clone();
        inverted.fallback_policy = self.fallback_policy;

        for entry in self.entries.values() {
            if inverted.entries.contains_key(&entry.target_note) {
                continue;
            }
            let rev = DrumNoteEntry {
                source_note: entry.target_note,
                target_note: entry.source_note,
                piece: entry.piece,
                velocity_curve: None,
                choke_group: entry.choke_group,
                gain_db: -entry.gain_db,
                articulation_tag: entry.articulation_tag.clone(),
            };
            inverted.insert_entry(rev)?;
        }
        Ok(inverted)
    }

    pub fn compose(&self, next: &Self) -> Result<Self, DrumMapError> {
        self.validate()?;
        next.validate()?;
        let mut composed = Self::new(
            format!("{} -> {}", self.name, next.name),
            self.source_standard,
            next.target_standard,
        );
        composed.default_velocity_curve = self.default_velocity_curve.clone();
        composed.fallback_policy = next.fallback_policy;

        for entry in self.entries.values() {
            let (final_target, final_piece, final_choke, extra_gain, tag) =
                if let Some(next_entry) = next.entries.get(&entry.target_note) {
                    (
                        next_entry.target_note,
                        next_entry.piece,
                        next_entry.choke_group.or(entry.choke_group),
                        next_entry.gain_db,
                        next_entry.articulation_tag.clone(),
                    )
                } else {
                    (
                        entry.target_note,
                        entry.piece,
                        entry.choke_group,
                        0.0,
                        entry.articulation_tag.clone(),
                    )
                };
            let combined_gain = (entry.gain_db + extra_gain).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
            let combined = DrumNoteEntry {
                source_note: entry.source_note,
                target_note: final_target,
                piece: final_piece,
                velocity_curve: entry.velocity_curve.clone(),
                choke_group: final_choke,
                gain_db: combined_gain,
                articulation_tag: tag,
            };
            composed.insert_entry(combined)?;
        }
        Ok(composed)
    }

    pub fn coverage_report(&self) -> CoverageReport {
        let mut covered_pieces = BTreeSet::new();
        let mut target_to_sources: BTreeMap<u8, Vec<u8>> = BTreeMap::new();

        for entry in self.entries.values() {
            covered_pieces.insert(entry.piece);
            target_to_sources
                .entry(entry.target_note)
                .or_default()
                .push(entry.source_note);
        }

        let mut missing_pieces = BTreeSet::new();
        for &piece in DrumPiece::all() {
            if !covered_pieces.contains(&piece) {
                missing_pieces.insert(piece);
            }
        }

        let mut duplicate_targets = BTreeMap::new();
        for (target, sources) in &target_to_sources {
            if sources.len() > 1 {
                duplicate_targets.insert(*target, sources.clone());
            }
        }

        CoverageReport {
            entry_count: self.entries.len(),
            unique_target_notes: target_to_sources.len(),
            covered_pieces,
            missing_pieces,
            duplicate_targets,
        }
    }

    pub fn detect_choke_events(&self, events: &[RemappedDrumEvent]) -> Vec<ChokeEvent> {
        let mut active_by_group: BTreeMap<u8, (u8, u64)> = BTreeMap::new();
        let mut sorted: Vec<&RemappedDrumEvent> = events.iter().collect();
        sorted.sort_by_key(|ev| (ev.event.tick, ev.event.note));

        let mut chokes = Vec::new();
        for item in sorted {
            let Some(group) = item.choke_group else {
                continue;
            };
            if item.event.velocity == 0 {
                continue;
            }
            if let Some(&(prev_note, prev_end_tick)) = active_by_group.get(&group)
                && item.event.tick < prev_end_tick
                && prev_note != item.event.note
            {
                chokes.push(ChokeEvent {
                    tick: item.event.tick,
                    choke_group: group,
                    choked_note: prev_note,
                    triggering_note: item.event.note,
                });
            }
            let end_tick = item.event.tick.saturating_add(item.event.duration_ticks);
            active_by_group.insert(group, (item.event.note, end_tick));
        }
        chokes
    }
}

fn find_nearest_entry(entries: &BTreeMap<u8, DrumNoteEntry>, note: u8) -> Option<&DrumNoteEntry> {
    let mut best: Option<(u8, &DrumNoteEntry)> = None;
    for (&source, entry) in entries {
        let dist = source.abs_diff(note);
        match best {
            None => best = Some((dist, entry)),
            Some((best_dist, best_entry)) => {
                if dist < best_dist || (dist == best_dist && source < best_entry.source_note) {
                    best = Some((dist, entry));
                }
            }
        }
    }
    best.map(|(_, entry)| entry)
}

pub fn canonical_notes(standard: DrumMapStandard) -> BTreeMap<DrumPiece, u8> {
    let mut map = BTreeMap::new();
    match standard {
        DrumMapStandard::GeneralMidi | DrumMapStandard::Custom => {
            map.insert(DrumPiece::KickAlt, 35);
            map.insert(DrumPiece::Kick, 36);
            map.insert(DrumPiece::SnareSideStick, 37);
            map.insert(DrumPiece::Snare, 38);
            map.insert(DrumPiece::Clap, 39);
            map.insert(DrumPiece::SnareRimshot, 40);
            map.insert(DrumPiece::TomFloorLow, 41);
            map.insert(DrumPiece::HiHatClosed, 42);
            map.insert(DrumPiece::TomLow, 43);
            map.insert(DrumPiece::HiHatPedal, 44);
            map.insert(DrumPiece::TomMidLow, 45);
            map.insert(DrumPiece::HiHatOpen, 46);
            map.insert(DrumPiece::TomMid, 47);
            map.insert(DrumPiece::TomMidHigh, 48);
            map.insert(DrumPiece::Crash1, 49);
            map.insert(DrumPiece::TomHigh, 50);
            map.insert(DrumPiece::Ride1, 51);
            map.insert(DrumPiece::China, 52);
            map.insert(DrumPiece::RideBell, 53);
            map.insert(DrumPiece::Tambourine, 54);
            map.insert(DrumPiece::Splash, 55);
            map.insert(DrumPiece::Cowbell, 56);
            map.insert(DrumPiece::Crash2, 57);
            map.insert(DrumPiece::RideEdge, 59);
            map.insert(DrumPiece::HiHatHalfOpen, 62);
            map.insert(DrumPiece::SnareAlt, 61);
            map.insert(DrumPiece::Shaker, 70);
        }
        DrumMapStandard::Bfd => {
            map.insert(DrumPiece::Kick, 24);
            map.insert(DrumPiece::KickAlt, 25);
            map.insert(DrumPiece::SnareSideStick, 26);
            map.insert(DrumPiece::Snare, 27);
            map.insert(DrumPiece::SnareRimshot, 28);
            map.insert(DrumPiece::SnareAlt, 29);
            map.insert(DrumPiece::HiHatClosed, 30);
            map.insert(DrumPiece::HiHatPedal, 31);
            map.insert(DrumPiece::HiHatHalfOpen, 32);
            map.insert(DrumPiece::HiHatOpen, 33);
            map.insert(DrumPiece::TomFloorLow, 36);
            map.insert(DrumPiece::TomLow, 38);
            map.insert(DrumPiece::TomMidLow, 40);
            map.insert(DrumPiece::TomMid, 41);
            map.insert(DrumPiece::TomMidHigh, 43);
            map.insert(DrumPiece::TomHigh, 45);
            map.insert(DrumPiece::Crash1, 49);
            map.insert(DrumPiece::Crash2, 57);
            map.insert(DrumPiece::Ride1, 51);
            map.insert(DrumPiece::RideBell, 53);
            map.insert(DrumPiece::RideEdge, 59);
            map.insert(DrumPiece::China, 52);
            map.insert(DrumPiece::Splash, 55);
            map.insert(DrumPiece::Clap, 60);
            map.insert(DrumPiece::Cowbell, 62);
            map.insert(DrumPiece::Tambourine, 63);
            map.insert(DrumPiece::Shaker, 64);
        }
        DrumMapStandard::SuperiorDrummer => {
            map.insert(DrumPiece::Kick, 36);
            map.insert(DrumPiece::KickAlt, 35);
            map.insert(DrumPiece::SnareSideStick, 37);
            map.insert(DrumPiece::Snare, 38);
            map.insert(DrumPiece::SnareRimshot, 40);
            map.insert(DrumPiece::SnareAlt, 39);
            map.insert(DrumPiece::HiHatClosed, 22);
            map.insert(DrumPiece::HiHatPedal, 21);
            map.insert(DrumPiece::HiHatHalfOpen, 24);
            map.insert(DrumPiece::HiHatOpen, 26);
            map.insert(DrumPiece::TomFloorLow, 41);
            map.insert(DrumPiece::TomLow, 43);
            map.insert(DrumPiece::TomMidLow, 45);
            map.insert(DrumPiece::TomMid, 47);
            map.insert(DrumPiece::TomMidHigh, 48);
            map.insert(DrumPiece::TomHigh, 50);
            map.insert(DrumPiece::Crash1, 49);
            map.insert(DrumPiece::Crash2, 57);
            map.insert(DrumPiece::Ride1, 51);
            map.insert(DrumPiece::RideBell, 53);
            map.insert(DrumPiece::RideEdge, 59);
            map.insert(DrumPiece::China, 52);
            map.insert(DrumPiece::Splash, 55);
            map.insert(DrumPiece::Clap, 75);
            map.insert(DrumPiece::Cowbell, 76);
            map.insert(DrumPiece::Tambourine, 77);
            map.insert(DrumPiece::Shaker, 78);
        }
        DrumMapStandard::AddictiveDrums => {
            map.insert(DrumPiece::Kick, 36);
            map.insert(DrumPiece::KickAlt, 35);
            map.insert(DrumPiece::SnareSideStick, 42);
            map.insert(DrumPiece::Snare, 38);
            map.insert(DrumPiece::SnareRimshot, 37);
            map.insert(DrumPiece::SnareAlt, 40);
            map.insert(DrumPiece::HiHatClosed, 49);
            map.insert(DrumPiece::HiHatPedal, 48);
            map.insert(DrumPiece::HiHatHalfOpen, 52);
            map.insert(DrumPiece::HiHatOpen, 55);
            map.insert(DrumPiece::TomFloorLow, 65);
            map.insert(DrumPiece::TomLow, 67);
            map.insert(DrumPiece::TomMidLow, 69);
            map.insert(DrumPiece::TomMid, 71);
            map.insert(DrumPiece::TomMidHigh, 72);
            map.insert(DrumPiece::TomHigh, 74);
            map.insert(DrumPiece::Crash1, 77);
            map.insert(DrumPiece::Crash2, 79);
            map.insert(DrumPiece::Ride1, 60);
            map.insert(DrumPiece::RideBell, 61);
            map.insert(DrumPiece::RideEdge, 62);
            map.insert(DrumPiece::China, 81);
            map.insert(DrumPiece::Splash, 80);
            map.insert(DrumPiece::Clap, 47);
            map.insert(DrumPiece::Cowbell, 73);
            map.insert(DrumPiece::Tambourine, 75);
            map.insert(DrumPiece::Shaker, 76);
        }
    }
    map
}

pub fn build_standard_remap_table(
    source: DrumMapStandard,
    target: DrumMapStandard,
) -> Result<DrumMapTable, DrumMapError> {
    let source_notes = canonical_notes(source);
    let target_notes = canonical_notes(target);
    let name = format!("{} -> {}", source.display_name(), target.display_name());
    let mut table = DrumMapTable::new(name, source, target);

    for &piece in DrumPiece::all() {
        let Some(&src_note) = source_notes.get(&piece) else {
            return Err(DrumMapError::MissingCanonicalPiece {
                standard: source,
                piece,
            });
        };
        let Some(&dst_note) = target_notes.get(&piece) else {
            return Err(DrumMapError::MissingCanonicalPiece {
                standard: target,
                piece,
            });
        };
        let entry = DrumNoteEntry::simple(src_note, dst_note, piece);
        table.insert_entry(entry)?;
    }
    table.validate()?;
    Ok(table)
}

#[cfg(test)]
mod tests;
