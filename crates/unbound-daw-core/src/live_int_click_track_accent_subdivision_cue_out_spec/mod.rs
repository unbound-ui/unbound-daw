use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_BPM_CENTI: u32 = 2_000;
const MAX_BPM_CENTI: u32 = 30_000;
const MIN_METER_NUMERATOR: u8 = 1;
const MAX_METER_NUMERATOR: u8 = 32;
const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 4_096;
const MIN_GAIN_MDB: i32 = -96_000;
const MAX_GAIN_MDB: i32 = 18_000;
const MIN_IEM_CEILING_MDB: i32 = -36_000;
const MAX_IEM_CEILING_MDB: i32 = 0;
const MIN_PAN_PER_MILLE: i16 = -1_000;
const MAX_PAN_PER_MILLE: i16 = 1_000;
const MAX_LATENCY_COMP_SAMPLES: i32 = 96_000;
const MAX_CUE_BUSES: usize = 64;
const MAX_PHYSICAL_PAIRS: usize = 128;
const MAX_UNDO_DEPTH: usize = 64;
const MAX_AUDIT_ENTRIES: usize = 512;
const MAX_SCHEDULE_EVENTS: usize = 20_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClickSpecError {
    EmptyIdentifier {
        field: String,
    },
    IdentifierTooLong {
        field: String,
        length: usize,
        max_length: usize,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBpm {
        bpm_centi: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_frames: u32,
    },
    InvalidGainRange {
        gain_mdb: i32,
        min_mdb: i32,
        max_mdb: i32,
    },
    InvalidPan {
        pan_per_mille: i16,
    },
    InvalidLatencyCompensation {
        samples: i32,
    },
    InvalidFrequency {
        frequency_hz: u32,
    },
    InvalidDuration {
        duration_us: u32,
    },
    InvalidCutoffRange {
        high_pass_hz: u32,
        low_pass_hz: u32,
    },
    InvalidBarRange {
        start_bar: u32,
        end_bar: u32,
    },
    DuplicateIdentifier {
        kind: String,
        id: String,
    },
    EntityNotFound {
        kind: String,
        id: String,
    },
    PhysicalChannelOverlap {
        pair_id: String,
        left_channel: u16,
        right_channel: u16,
        existing_pair_id: String,
    },
    LimitExceeded {
        kind: String,
        limit: usize,
    },
    FohBleedBlocked {
        bus_id: String,
        pair_id: String,
        reason: String,
    },
    CueBusLocked {
        bus_id: String,
    },
    SafetyConfirmationRequired {
        bus_id: String,
    },
    EmptyTempoMap,
    InvalidTempoOrdering {
        bar: u32,
        beat: u16,
    },
    ScheduleLimitExceeded {
        max_events: usize,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    UndoStackEmpty,
    RedoStackEmpty,
    InvalidCountIn {
        beats: u8,
    },
    InvalidFadeSamples {
        fade_samples: u16,
        max_samples: u16,
    },
    InvalidVoiceLimit {
        max_voices: u16,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for ClickSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段“{field}”不能为空")
            }
            Self::IdentifierTooLong {
                field,
                length,
                max_length,
            } => {
                write!(
                    f,
                    "字段“{field}”长度 {length} 超过最大允许长度 {max_length}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效拍号 {numerator}/{denominator}：分子须在 1..=32，分母须为 2 的幂（1..=32）"
                )
            }
            Self::InvalidBpm { bpm_centi } => {
                write!(
                    f,
                    "无效速度 {bpm_centi}（百分之一拍/分），允许范围为 {MIN_BPM_CENTI}..={MAX_BPM_CENTI}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效采样率 {sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::InvalidBufferSize { buffer_frames } => {
                write!(
                    f,
                    "无效缓冲帧数 {buffer_frames}，允许范围为 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES}"
                )
            }
            Self::InvalidGainRange {
                gain_mdb,
                min_mdb,
                max_mdb,
            } => {
                write!(
                    f,
                    "增益值 {gain_mdb} 毫分贝超出允许范围 {min_mdb}..={max_mdb}"
                )
            }
            Self::InvalidPan { pan_per_mille } => {
                write!(
                    f,
                    "声像值 {pan_per_mille} 超出允许范围 {MIN_PAN_PER_MILLE}..={MAX_PAN_PER_MILLE}"
                )
            }
            Self::InvalidLatencyCompensation { samples } => {
                write!(
                    f,
                    "延迟补偿 {samples} 采样点超出允许范围 -{MAX_LATENCY_COMP_SAMPLES}..={MAX_LATENCY_COMP_SAMPLES}"
                )
            }
            Self::InvalidFrequency { frequency_hz } => {
                write!(f, "节拍音色基频 {frequency_hz} Hz 超出有效范围 60..=16000")
            }
            Self::InvalidDuration { duration_us } => {
                write!(
                    f,
                    "节拍音色衰减时长 {duration_us} 微秒超出有效范围 1000..=500000"
                )
            }
            Self::InvalidCutoffRange {
                high_pass_hz,
                low_pass_hz,
            } => {
                write!(
                    f,
                    "滤波截止频率区间无效：高通 {high_pass_hz} Hz 不得大于或等于低通 {low_pass_hz} Hz"
                )
            }
            Self::InvalidBarRange { start_bar, end_bar } => {
                write!(
                    f,
                    "小节区间无效：起始小节 {start_bar} 须大于等于 1 且小于等于结束小节 {end_bar}"
                )
            }
            Self::DuplicateIdentifier { kind, id } => {
                write!(f, "{kind}标识“{id}”已存在，禁止重复注册")
            }
            Self::EntityNotFound { kind, id } => {
                write!(f, "未找到{kind}“{id}”")
            }
            Self::PhysicalChannelOverlap {
                pair_id,
                left_channel,
                right_channel,
                existing_pair_id,
            } => {
                write!(
                    f,
                    "物理输出对“{pair_id}”的通道 ({left_channel}, {right_channel}) 与已存在的“{existing_pair_id}”冲突"
                )
            }
            Self::LimitExceeded { kind, limit } => {
                write!(f, "{kind}数量已达上限 {limit}")
            }
            Self::FohBleedBlocked {
                bus_id,
                pair_id,
                reason,
            } => {
                write!(
                    f,
                    "主扩声防泄漏拦截：返听母线“{bus_id}”尝试路由到物理输出“{pair_id}”被阻断（{reason}）"
                )
            }
            Self::CueBusLocked { bus_id } => {
                write!(f, "返听母线“{bus_id}”处于完全锁定状态，禁止修改")
            }
            Self::SafetyConfirmationRequired { bus_id } => {
                write!(
                    f,
                    "返听母线“{bus_id}”涉及主扩声旁路，必须提供双重安全确认口令"
                )
            }
            Self::EmptyTempoMap => {
                write!(f, "速度表不能为空，至少需要一个起始速度锚点")
            }
            Self::InvalidTempoOrdering { bar, beat } => {
                write!(
                    f,
                    "速度锚点位置（第 {bar} 小节第 {beat} 拍）未按时间严格递增"
                )
            }
            Self::ScheduleLimitExceeded { max_events } => {
                write!(f, "节拍调度事件数量超过单次计算上限 {max_events}")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
            Self::UndoStackEmpty => {
                write!(f, "撤销栈为空，无法回退")
            }
            Self::RedoStackEmpty => {
                write!(f, "重做栈为空，无法前进")
            }
            Self::InvalidCountIn { beats } => {
                write!(f, "预备拍固定拍数 {beats} 无效，允许范围为 1..=32")
            }
            Self::InvalidFadeSamples {
                fade_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "防爆音淡入淡出采样数 {fade_samples} 无效，允许范围为 1..={max_samples}"
                )
            }
            Self::InvalidVoiceLimit { max_voices } => {
                write!(f, "最大并发发声数 {max_voices} 无效，允许范围为 1..=64")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "规范不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for ClickSpecError {}

fn validate_id(field: &str, value: &str, max_length: usize) -> Result<(), ClickSpecError> {
    if value.trim().is_empty() {
        return Err(ClickSpecError::EmptyIdentifier {
            field: field.to_owned(),
        });
    }
    if value.len() > max_length {
        return Err(ClickSpecError::IdentifierTooLong {
            field: field.to_owned(),
            length: value.len(),
            max_length,
        });
    }
    Ok(())
}

fn validate_gain(gain_mdb: i32, min_mdb: i32, max_mdb: i32) -> Result<(), ClickSpecError> {
    if gain_mdb < min_mdb || gain_mdb > max_mdb {
        return Err(ClickSpecError::InvalidGainRange {
            gain_mdb,
            min_mdb,
            max_mdb,
        });
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_i32(hash: u64, value: i32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_str(hash: u64, value: &str) -> u64 {
    let h = fnv1a_update_u64(hash, value.len() as u64);
    fnv1a_update(h, value.as_bytes())
}

fn mdb_to_linear_f64(mdb: i32) -> f64 {
    let db = f64::from(mdb) / 1_000.0;
    10.0_f64.powf(db / 20.0)
}

fn linear_to_mdb_i32(linear: f64) -> i32 {
    if !linear.is_finite() || linear <= 1e-6 {
        return MIN_GAIN_MDB;
    }
    let db = 20.0 * linear.log10();
    let mdb = (db * 1_000.0).round() as i32;
    mdb.clamp(MIN_GAIN_MDB, MAX_GAIN_MDB)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, ClickSpecError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator < MIN_METER_NUMERATOR || numerator > MAX_METER_NUMERATOR || !valid_denominator
        {
            return Err(ClickSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn beats_per_bar(self) -> u16 {
        u16::from(self.numerator)
    }

    pub fn beat_quarter_ratio(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentLevel {
    Silent,
    Ghost,
    Normal,
    Secondary,
    Primary,
}

impl AccentLevel {
    pub fn default_gain_offset_mdb(self) -> i32 {
        match self {
            Self::Silent => MIN_GAIN_MDB,
            Self::Ghost => -14_000,
            Self::Normal => -6_000,
            Self::Secondary => -2_500,
            Self::Primary => 0,
        }
    }

    pub fn default_pitch_offset_cents(self) -> i16 {
        match self {
            Self::Silent => 0,
            Self::Ghost => -400,
            Self::Normal => 0,
            Self::Secondary => 300,
            Self::Primary => 700,
        }
    }

    pub fn default_velocity(self) -> u8 {
        match self {
            Self::Silent => 0,
            Self::Ghost => 32,
            Self::Normal => 78,
            Self::Secondary => 104,
            Self::Primary => 127,
        }
    }

    pub fn is_audible(self) -> bool {
        !matches!(self, Self::Silent)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Silent => 0,
            Self::Ghost => 1,
            Self::Normal => 2,
            Self::Secondary => 3,
            Self::Primary => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionMode {
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
    Quintuplet,
    Sextuplet,
    SwingEighth,
    CompoundDottedQuarter,
}

impl SubdivisionMode {
    pub fn ticks_per_beat(self) -> u16 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Triplet => 3,
            Self::Sixteenth => 4,
            Self::Quintuplet => 5,
            Self::Sextuplet => 6,
            Self::SwingEighth => 2,
            Self::CompoundDottedQuarter => 3,
        }
    }

    pub fn swing_ratio_bp(self) -> u16 {
        match self {
            Self::SwingEighth => 6_667,
            _ => 5_000,
        }
    }

    pub fn is_tuplet(self) -> bool {
        matches!(self, Self::Triplet | Self::Quintuplet | Self::Sextuplet)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Triplet => 2,
            Self::Sixteenth => 3,
            Self::Quintuplet => 4,
            Self::Sextuplet => 5,
            Self::SwingEighth => 6,
            Self::CompoundDottedQuarter => 7,
        }
    }

    pub fn relative_fraction_in_beat(self, index: u16) -> f64 {
        let ticks = self.ticks_per_beat();
        if ticks <= 1 || index == 0 {
            return 0.0;
        }
        if matches!(self, Self::SwingEighth) && index == 1 {
            return f64::from(self.swing_ratio_bp()) / 10_000.0;
        }
        f64::from(index) / f64::from(ticks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentPattern {
    signature: TimeSignature,
    beat_accents: BTreeMap<u16, AccentLevel>,
    subdivision_accent: AccentLevel,
    mute_subdivision_on_primary: bool,
}

impl AccentPattern {
    pub fn preset_for(signature: TimeSignature) -> Self {
        let mut beat_accents = BTreeMap::new();
        for beat in 1..=signature.beats_per_bar() {
            let level = if beat == 1 {
                AccentLevel::Primary
            } else if signature.is_compound() && (beat - 1) % 3 == 0 {
                AccentLevel::Secondary
            } else if signature.numerator() == 4 && beat == 3 {
                AccentLevel::Secondary
            } else if signature.numerator() == 5 && beat == 4 {
                AccentLevel::Secondary
            } else if signature.numerator() == 7 && (beat == 4 || beat == 6) {
                AccentLevel::Secondary
            } else {
                AccentLevel::Normal
            };
            beat_accents.insert(beat, level);
        }
        Self {
            signature,
            beat_accents,
            subdivision_accent: AccentLevel::Ghost,
            mute_subdivision_on_primary: false,
        }
    }

    pub fn set_beat_accent(&mut self, beat: u16, level: AccentLevel) -> Result<(), ClickSpecError> {
        if beat == 0 || beat > self.signature.beats_per_bar() {
            return Err(ClickSpecError::InvariantViolation {
                detail: format!(
                    "拍号 {}/{} 下拍位 {beat} 超出范围",
                    self.signature.numerator(),
                    self.signature.denominator()
                ),
            });
        }
        self.beat_accents.insert(beat, level);
        Ok(())
    }

    pub fn set_subdivision_accent(&mut self, level: AccentLevel) {
        self.subdivision_accent = level;
    }

    pub fn set_mute_subdivision_on_primary(&mut self, mute: bool) {
        self.mute_subdivision_on_primary = mute;
    }

    pub fn signature(&self) -> TimeSignature {
        self.signature
    }

    pub fn accent_for(&self, beat: u16, subdivision_index: u16) -> AccentLevel {
        let beat_level = self
            .beat_accents
            .get(&beat)
            .copied()
            .unwrap_or(AccentLevel::Normal);
        if subdivision_index == 0 {
            return beat_level;
        }
        if self.mute_subdivision_on_primary && beat_level == AccentLevel::Primary {
            return AccentLevel::Silent;
        }
        self.subdivision_accent
    }

    pub fn has_audible_downbeat(&self) -> bool {
        self.beat_accents
            .get(&1)
            .copied()
            .is_some_and(AccentLevel::is_audible)
    }

    pub fn beat_accents(&self) -> &BTreeMap<u16, AccentLevel> {
        &self.beat_accents
    }

    pub fn subdivision_accent(&self) -> AccentLevel {
        self.subdivision_accent
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update(
            hash,
            &[
                self.signature.numerator(),
                self.signature.denominator(),
                self.subdivision_accent.code(),
                u8::from(self.mute_subdivision_on_primary),
            ],
        );
        for (beat, level) in &self.beat_accents {
            hash = fnv1a_update(hash, &beat.to_le_bytes());
            hash = fnv1a_update(hash, &[level.code()]);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickSoundSource {
    SineWoodblock,
    FilteredNoiseTick,
    CowbellLive,
    HiHatChick,
    VoiceCount,
    CustomSampleRef { sample_id: String, gain_mdb: i32 },
}

impl ClickSoundSource {
    pub fn validate(&self) -> Result<(), ClickSpecError> {
        if let Self::CustomSampleRef {
            sample_id,
            gain_mdb,
        } = self
        {
            validate_id("采样标识", sample_id, 64)?;
            validate_gain(*gain_mdb, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        }
        Ok(())
    }

    pub fn hash_into(&self, hash: u64) -> u64 {
        match self {
            Self::SineWoodblock => fnv1a_update(hash, &[1]),
            Self::FilteredNoiseTick => fnv1a_update(hash, &[2]),
            Self::CowbellLive => fnv1a_update(hash, &[3]),
            Self::HiHatChick => fnv1a_update(hash, &[4]),
            Self::VoiceCount => fnv1a_update(hash, &[5]),
            Self::CustomSampleRef {
                sample_id,
                gain_mdb,
            } => {
                let h = fnv1a_update(hash, &[6]);
                let h = fnv1a_update_str(h, sample_id);
                fnv1a_update_i32(h, *gain_mdb)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickToneProfile {
    pub profile_id: String,
    pub label: String,
    pub source: ClickSoundSource,
    pub base_frequency_hz: u32,
    pub decay_us: u32,
    pub high_pass_hz: u32,
    pub low_pass_hz: u32,
    pub accent_pitch_offsets_cents: BTreeMap<AccentLevel, i16>,
    pub accent_gain_offsets_mdb: BTreeMap<AccentLevel, i32>,
}

impl ClickToneProfile {
    pub fn default_live_woodblock(profile_id: &str, label: &str) -> Result<Self, ClickSpecError> {
        let mut pitch_offsets = BTreeMap::new();
        pitch_offsets.insert(AccentLevel::Primary, 700);
        pitch_offsets.insert(AccentLevel::Secondary, 300);
        pitch_offsets.insert(AccentLevel::Normal, 0);
        pitch_offsets.insert(AccentLevel::Ghost, -400);

        let mut gain_offsets = BTreeMap::new();
        gain_offsets.insert(AccentLevel::Primary, 0);
        gain_offsets.insert(AccentLevel::Secondary, -2_500);
        gain_offsets.insert(AccentLevel::Normal, -6_000);
        gain_offsets.insert(AccentLevel::Ghost, -14_000);

        let profile = Self {
            profile_id: profile_id.to_owned(),
            label: label.to_owned(),
            source: ClickSoundSource::SineWoodblock,
            base_frequency_hz: 1_000,
            decay_us: 28_000,
            high_pass_hz: 180,
            low_pass_hz: 12_000,
            accent_pitch_offsets_cents: pitch_offsets,
            accent_gain_offsets_mdb: gain_offsets,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        validate_id("音色标识", &self.profile_id, 64)?;
        validate_id("音色名称", &self.label, 96)?;
        self.source.validate()?;
        if !(60..=16_000).contains(&self.base_frequency_hz) {
            return Err(ClickSpecError::InvalidFrequency {
                frequency_hz: self.base_frequency_hz,
            });
        }
        if !(1_000..=500_000).contains(&self.decay_us) {
            return Err(ClickSpecError::InvalidDuration {
                duration_us: self.decay_us,
            });
        }
        if self.high_pass_hz >= self.low_pass_hz {
            return Err(ClickSpecError::InvalidCutoffRange {
                high_pass_hz: self.high_pass_hz,
                low_pass_hz: self.low_pass_hz,
            });
        }
        for gain in self.accent_gain_offsets_mdb.values() {
            validate_gain(*gain, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        }
        Ok(())
    }

    pub fn resolved_frequency_hz(&self, accent: AccentLevel) -> u32 {
        let cents = self
            .accent_pitch_offsets_cents
            .get(&accent)
            .copied()
            .unwrap_or_else(|| accent.default_pitch_offset_cents());
        let ratio = 2.0_f64.powf(f64::from(cents) / 1_200.0);
        let freq = (f64::from(self.base_frequency_hz) * ratio).round();
        freq.clamp(60.0, 20_000.0) as u32
    }

    pub fn resolved_gain_mdb(&self, accent: AccentLevel) -> i32 {
        self.accent_gain_offsets_mdb
            .get(&accent)
            .copied()
            .unwrap_or_else(|| accent.default_gain_offset_mdb())
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.profile_id);
        hash = fnv1a_update_str(hash, &self.label);
        hash = self.source.hash_into(hash);
        hash = fnv1a_update(hash, &self.base_frequency_hz.to_le_bytes());
        hash = fnv1a_update(hash, &self.decay_us.to_le_bytes());
        hash = fnv1a_update(hash, &self.high_pass_hz.to_le_bytes());
        hash = fnv1a_update(hash, &self.low_pass_hz.to_le_bytes());
        for (level, cents) in &self.accent_pitch_offsets_cents {
            hash = fnv1a_update(hash, &[level.code()]);
            hash = fnv1a_update(hash, &cents.to_le_bytes());
        }
        for (level, gain) in &self.accent_gain_offsets_mdb {
            hash = fnv1a_update(hash, &[level.code()]);
            hash = fnv1a_update_i32(hash, *gain);
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TempoPoint {
    pub bar: u32,
    pub beat: u16,
    pub bpm_centi: u32,
    pub ramp_to_next: bool,
}

impl TempoPoint {
    pub fn new(
        bar: u32,
        beat: u16,
        bpm_centi: u32,
        ramp_to_next: bool,
    ) -> Result<Self, ClickSpecError> {
        if bar == 0 || beat == 0 {
            return Err(ClickSpecError::InvalidTempoOrdering { bar, beat });
        }
        if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&bpm_centi) {
            return Err(ClickSpecError::InvalidBpm { bpm_centi });
        }
        Ok(Self {
            bar,
            beat,
            bpm_centi,
            ramp_to_next,
        })
    }

    pub fn bpm_f64(self) -> f64 {
        f64::from(self.bpm_centi) / 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInMode {
    Disabled,
    OneBar,
    TwoBars,
    FixedBeats(u8),
    WaitForPickup,
}

impl CountInMode {
    pub fn validate(self) -> Result<(), ClickSpecError> {
        if let Self::FixedBeats(beats) = self
            && (beats == 0 || beats > 32)
        {
            return Err(ClickSpecError::InvalidCountIn { beats });
        }
        Ok(())
    }

    pub fn total_beats(self, signature: TimeSignature) -> u16 {
        match self {
            Self::Disabled | Self::WaitForPickup => 0,
            Self::OneBar => signature.beats_per_bar(),
            Self::TwoBars => signature.beats_per_bar().saturating_mul(2),
            Self::FixedBeats(beats) => u16::from(beats),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::OneBar => 1,
            Self::TwoBars => 2,
            Self::FixedBeats(_) => 3,
            Self::WaitForPickup => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInSpec {
    pub mode: CountInMode,
    pub mute_program_during_count_in: bool,
    pub cue_only_routing: bool,
    pub accent_override: Option<AccentLevel>,
}

impl CountInSpec {
    pub fn default_one_bar_cue_only() -> Self {
        Self {
            mode: CountInMode::OneBar,
            mute_program_during_count_in: true,
            cue_only_routing: true,
            accent_override: None,
        }
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        self.mode.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickScheduleEvent {
    pub sample_offset: u64,
    pub bar: u32,
    pub beat: u16,
    pub subdivision_index: u16,
    pub is_count_in: bool,
    pub accent: AccentLevel,
    pub velocity: u8,
    pub gain_mdb: i32,
    pub frequency_hz: u32,
    pub duration_samples: u32,
    pub cue_bus_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickTimelinePlanner {
    sample_rate_hz: u32,
    tempo_points: Vec<TempoPoint>,
    meter_changes: BTreeMap<u32, TimeSignature>,
}

impl ClickTimelinePlanner {
    pub fn new(
        sample_rate_hz: u32,
        initial_bpm_centi: u32,
        initial_signature: TimeSignature,
    ) -> Result<Self, ClickSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(ClickSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let anchor = TempoPoint::new(1, 1, initial_bpm_centi, false)?;
        let mut meter_changes = BTreeMap::new();
        meter_changes.insert(1, initial_signature);
        Ok(Self {
            sample_rate_hz,
            tempo_points: vec![anchor],
            meter_changes,
        })
    }

    pub fn add_tempo_point(&mut self, point: TempoPoint) -> Result<(), ClickSpecError> {
        let verified = TempoPoint::new(point.bar, point.beat, point.bpm_centi, point.ramp_to_next)?;
        if let Some(existing) = self
            .tempo_points
            .iter_mut()
            .find(|p| p.bar == verified.bar && p.beat == verified.beat)
        {
            *existing = verified;
            return Ok(());
        }
        if let Some(last) = self.tempo_points.last()
            && (verified.bar, verified.beat) <= (last.bar, last.beat)
        {
            return Err(ClickSpecError::InvalidTempoOrdering {
                bar: verified.bar,
                beat: verified.beat,
            });
        }
        self.tempo_points.push(verified);
        Ok(())
    }

    pub fn add_meter_change(
        &mut self,
        bar: u32,
        signature: TimeSignature,
    ) -> Result<(), ClickSpecError> {
        if bar == 0 {
            return Err(ClickSpecError::InvalidBarRange {
                start_bar: bar,
                end_bar: bar,
            });
        }
        self.meter_changes.insert(bar, signature);
        Ok(())
    }

    pub fn signature_at_bar(&self, bar: u32) -> TimeSignature {
        self.meter_changes
            .range(..=bar)
            .next_back()
            .map(|(_, sig)| *sig)
            .unwrap_or(TimeSignature {
                numerator: 4,
                denominator: 4,
            })
    }

    pub fn bpm_centi_at(&self, bar: u32, beat: u16) -> Result<u32, ClickSpecError> {
        if self.tempo_points.is_empty() {
            return Err(ClickSpecError::EmptyTempoMap);
        }
        let target = (bar, beat);
        let mut active_idx = 0usize;
        for (idx, point) in self.tempo_points.iter().enumerate() {
            if (point.bar, point.beat) <= target {
                active_idx = idx;
            } else {
                break;
            }
        }
        let current = self.tempo_points[active_idx];
        if current.ramp_to_next
            && let Some(next) = self.tempo_points.get(active_idx + 1)
            && next.bar >= current.bar
        {
            let cur_pos = self.linear_beat_index(current.bar, current.beat);
            let next_pos = self.linear_beat_index(next.bar, next.beat);
            let target_pos = self.linear_beat_index(bar, beat);
            if next_pos > cur_pos && target_pos >= cur_pos && target_pos <= next_pos {
                let ratio = (target_pos - cur_pos) as f64 / (next_pos - cur_pos) as f64;
                let bpm = f64::from(current.bpm_centi)
                    + (f64::from(next.bpm_centi) - f64::from(current.bpm_centi)) * ratio;
                return Ok((bpm.round() as u32).clamp(MIN_BPM_CENTI, MAX_BPM_CENTI));
            }
        }
        Ok(current.bpm_centi)
    }

    fn linear_beat_index(&self, bar: u32, beat: u16) -> u64 {
        let mut total = 0u64;
        for b in 1..bar {
            total = total.saturating_add(u64::from(self.signature_at_bar(b).beats_per_bar()));
        }
        total.saturating_add(u64::from(beat.saturating_sub(1)))
    }

    fn samples_for_beat(&self, bpm_centi: u32, signature: TimeSignature) -> f64 {
        let bpm = f64::from(bpm_centi) / 100.0;
        let quarter_sec = 60.0 / bpm;
        let beat_sec = quarter_sec * signature.beat_quarter_ratio();
        beat_sec * f64::from(self.sample_rate_hz)
    }

    pub fn plan_schedule(
        &self,
        start_bar: u32,
        end_bar: u32,
        subdivision: SubdivisionMode,
        pattern: &AccentPattern,
        tone: &ClickToneProfile,
        count_in: &CountInSpec,
        target_cue_buses: &BTreeSet<String>,
    ) -> Result<Vec<ClickScheduleEvent>, ClickSpecError> {
        if start_bar == 0 || start_bar > end_bar {
            return Err(ClickSpecError::InvalidBarRange { start_bar, end_bar });
        }
        count_in.validate()?;
        tone.validate()?;

        let mut events = Vec::new();
        let mut cursor_samples = 0.0_f64;
        let decay_samples =
            ((u64::from(tone.decay_us) * u64::from(self.sample_rate_hz)) / 1_000_000).max(1) as u32;

        let start_sig = self.signature_at_bar(start_bar);
        let start_bpm = self.bpm_centi_at(start_bar, 1)?;
        let count_in_beats = count_in.mode.total_beats(start_sig);
        if count_in_beats > 0 {
            let beat_samples = self.samples_for_beat(start_bpm, start_sig);
            let beats_per_bar = start_sig.beats_per_bar().max(1);
            for idx in 0..count_in_beats {
                let beat_in_bar = (idx % beats_per_bar) + 1;
                let accent = count_in
                    .accent_override
                    .unwrap_or_else(|| pattern.accent_for(beat_in_bar, 0));
                if accent.is_audible() {
                    if events.len() >= MAX_SCHEDULE_EVENTS {
                        return Err(ClickSpecError::ScheduleLimitExceeded {
                            max_events: MAX_SCHEDULE_EVENTS,
                        });
                    }
                    events.push(ClickScheduleEvent {
                        sample_offset: cursor_samples.round().max(0.0) as u64,
                        bar: 0,
                        beat: beat_in_bar,
                        subdivision_index: 0,
                        is_count_in: true,
                        accent,
                        velocity: accent.default_velocity(),
                        gain_mdb: tone.resolved_gain_mdb(accent),
                        frequency_hz: tone.resolved_frequency_hz(accent),
                        duration_samples: decay_samples,
                        cue_bus_ids: target_cue_buses.clone(),
                    });
                }
                cursor_samples += beat_samples;
            }
        }

        let ticks = subdivision.ticks_per_beat();
        for bar in start_bar..=end_bar {
            let sig = self.signature_at_bar(bar);
            let active_pattern = if sig == pattern.signature() {
                None
            } else {
                Some(AccentPattern::preset_for(sig))
            };
            let current_pattern = active_pattern.as_ref().unwrap_or(pattern);
            for beat in 1..=sig.beats_per_bar() {
                let bpm = self.bpm_centi_at(bar, beat)?;
                let beat_samples = self.samples_for_beat(bpm, sig);
                for sub_idx in 0..ticks {
                    let accent = current_pattern.accent_for(beat, sub_idx);
                    if !accent.is_audible() {
                        continue;
                    }
                    if events.len() >= MAX_SCHEDULE_EVENTS {
                        return Err(ClickSpecError::ScheduleLimitExceeded {
                            max_events: MAX_SCHEDULE_EVENTS,
                        });
                    }
                    let frac = subdivision.relative_fraction_in_beat(sub_idx);
                    let offset = (cursor_samples + beat_samples * frac).round().max(0.0) as u64;
                    events.push(ClickScheduleEvent {
                        sample_offset: offset,
                        bar,
                        beat,
                        subdivision_index: sub_idx,
                        is_count_in: false,
                        accent,
                        velocity: accent.default_velocity(),
                        gain_mdb: tone.resolved_gain_mdb(accent),
                        frequency_hz: tone.resolved_frequency_hz(accent),
                        duration_samples: decay_samples,
                        cue_bus_ids: target_cue_buses.clone(),
                    });
                }
                cursor_samples += beat_samples;
            }
        }

        Ok(events)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputRole {
    FrontOfHouse,
    StageMonitor,
    InEarMonitor,
    DrummerCue,
    ConductorCue,
    BandCue,
    BroadcastStem,
    BackupRedundant,
}

impl OutputRole {
    pub fn is_audience_facing(self) -> bool {
        matches!(self, Self::FrontOfHouse | Self::BroadcastStem)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FrontOfHouse => 0,
            Self::StageMonitor => 1,
            Self::InEarMonitor => 2,
            Self::DrummerCue => 3,
            Self::ConductorCue => 4,
            Self::BandCue => 5,
            Self::BroadcastStem => 6,
            Self::BackupRedundant => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalOutputPair {
    pub pair_id: String,
    pub label: String,
    pub left_channel: u16,
    pub right_channel: u16,
    pub role: OutputRole,
    pub is_mono_sum: bool,
    pub foh_guard_enabled: bool,
}

impl PhysicalOutputPair {
    pub fn new(
        pair_id: &str,
        label: &str,
        left_channel: u16,
        right_channel: u16,
        role: OutputRole,
        is_mono_sum: bool,
    ) -> Result<Self, ClickSpecError> {
        validate_id("物理输出对标识", pair_id, 64)?;
        validate_id("物理输出对名称", label, 96)?;
        if left_channel == 0 || right_channel == 0 {
            return Err(ClickSpecError::InvariantViolation {
                detail: "物理输出通道编号必须从 1 开始".to_owned(),
            });
        }
        Ok(Self {
            pair_id: pair_id.to_owned(),
            label: label.to_owned(),
            left_channel,
            right_channel,
            role,
            is_mono_sum,
            foh_guard_enabled: role.is_audience_facing(),
        })
    }

    pub fn overlaps_with(&self, other: &Self) -> bool {
        self.left_channel == other.left_channel
            || self.left_channel == other.right_channel
            || self.right_channel == other.left_channel
            || self.right_channel == other.right_channel
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.pair_id);
        hash = fnv1a_update_str(hash, &self.label);
        hash = fnv1a_update(hash, &self.left_channel.to_le_bytes());
        hash = fnv1a_update(hash, &self.right_channel.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &[
                self.role.code(),
                u8::from(self.is_mono_sum),
                u8::from(self.foh_guard_enabled),
            ],
        );
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueRouteSafetyLock {
    Unlocked,
    FohBleedBlocked,
    FullLocked,
}

impl CueRouteSafetyLock {
    pub fn code(self) -> u8 {
        match self {
            Self::Unlocked => 0,
            Self::FohBleedBlocked => 1,
            Self::FullLocked => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueBusConfig {
    pub bus_id: String,
    pub label: String,
    pub output_pair_id: String,
    pub role: OutputRole,
    pub safety_lock: CueRouteSafetyLock,
    pub enabled: bool,
    pub solo: bool,
    pub muted: bool,
    pub dim_active: bool,
    pub dim_attenuation_mdb: i32,
    pub trim_gain_mdb: i32,
    pub pan_per_mille: i16,
    pub mono_fold: bool,
    pub polarity_invert: bool,
    pub latency_compensation_samples: i32,
    pub ducking_threshold_mdb: Option<i32>,
    pub ducking_reduction_mdb: i32,
    pub subdivision_mask: BTreeSet<SubdivisionMode>,
    pub allow_voice_count: bool,
    pub allow_count_in: bool,
    pub peak_limit_mdb: i32,
}

impl CueBusConfig {
    pub fn new(
        bus_id: &str,
        label: &str,
        output_pair_id: &str,
        role: OutputRole,
    ) -> Result<Self, ClickSpecError> {
        validate_id("返听母线标识", bus_id, 64)?;
        validate_id("返听母线名称", label, 96)?;
        validate_id("物理输出对标识", output_pair_id, 64)?;
        let mut mask = BTreeSet::new();
        mask.insert(SubdivisionMode::Quarter);
        mask.insert(SubdivisionMode::Eighth);
        mask.insert(SubdivisionMode::Triplet);
        mask.insert(SubdivisionMode::Sixteenth);
        Ok(Self {
            bus_id: bus_id.to_owned(),
            label: label.to_owned(),
            output_pair_id: output_pair_id.to_owned(),
            role,
            safety_lock: CueRouteSafetyLock::FohBleedBlocked,
            enabled: true,
            solo: false,
            muted: false,
            dim_active: false,
            dim_attenuation_mdb: -12_000,
            trim_gain_mdb: 0,
            pan_per_mille: 0,
            mono_fold: false,
            polarity_invert: false,
            latency_compensation_samples: 0,
            ducking_threshold_mdb: None,
            ducking_reduction_mdb: -6_000,
            subdivision_mask: mask,
            allow_voice_count: true,
            allow_count_in: true,
            peak_limit_mdb: -3_000,
        })
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        validate_id("返听母线标识", &self.bus_id, 64)?;
        validate_id("返听母线名称", &self.label, 96)?;
        validate_id("物理输出对标识", &self.output_pair_id, 64)?;
        validate_gain(self.trim_gain_mdb, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        validate_gain(self.dim_attenuation_mdb, MIN_GAIN_MDB, 0)?;
        validate_gain(self.ducking_reduction_mdb, MIN_GAIN_MDB, 0)?;
        validate_gain(
            self.peak_limit_mdb,
            MIN_IEM_CEILING_MDB,
            MAX_IEM_CEILING_MDB,
        )?;
        if let Some(threshold) = self.ducking_threshold_mdb {
            validate_gain(threshold, MIN_GAIN_MDB, 0)?;
        }
        if self.pan_per_mille < MIN_PAN_PER_MILLE || self.pan_per_mille > MAX_PAN_PER_MILLE {
            return Err(ClickSpecError::InvalidPan {
                pan_per_mille: self.pan_per_mille,
            });
        }
        if self.latency_compensation_samples.abs() > MAX_LATENCY_COMP_SAMPLES {
            return Err(ClickSpecError::InvalidLatencyCompensation {
                samples: self.latency_compensation_samples,
            });
        }
        Ok(())
    }

    pub fn effective_gain_mdb(&self, has_any_solo: bool) -> i32 {
        if !self.enabled || self.muted || (has_any_solo && !self.solo) {
            return MIN_GAIN_MDB;
        }
        let dim = if self.dim_active {
            self.dim_attenuation_mdb
        } else {
            0
        };
        self.trim_gain_mdb
            .saturating_add(dim)
            .clamp(MIN_GAIN_MDB, MAX_GAIN_MDB)
    }

    pub fn pan_gains_f64(&self) -> (f64, f64) {
        if self.mono_fold {
            return (0.707_106_78, 0.707_106_78);
        }
        let norm = (f64::from(self.pan_per_mille) / 1_000.0).clamp(-1.0, 1.0);
        let angle = (norm + 1.0) * core::f64::consts::FRAC_PI_4;
        (angle.cos(), angle.sin())
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.bus_id);
        hash = fnv1a_update_str(hash, &self.label);
        hash = fnv1a_update_str(hash, &self.output_pair_id);
        hash = fnv1a_update(
            hash,
            &[
                self.role.code(),
                self.safety_lock.code(),
                u8::from(self.enabled),
                u8::from(self.solo),
                u8::from(self.muted),
                u8::from(self.dim_active),
                u8::from(self.mono_fold),
                u8::from(self.polarity_invert),
                u8::from(self.allow_voice_count),
                u8::from(self.allow_count_in),
            ],
        );
        hash = fnv1a_update_i32(hash, self.dim_attenuation_mdb);
        hash = fnv1a_update_i32(hash, self.trim_gain_mdb);
        hash = fnv1a_update(hash, &self.pan_per_mille.to_le_bytes());
        hash = fnv1a_update_i32(hash, self.latency_compensation_samples);
        hash = fnv1a_update_i32(hash, self.ducking_reduction_mdb);
        hash = fnv1a_update_i32(hash, self.peak_limit_mdb);
        if let Some(th) = self.ducking_threshold_mdb {
            hash = fnv1a_update(hash, &[1]);
            hash = fnv1a_update_i32(hash, th);
        } else {
            hash = fnv1a_update(hash, &[0]);
        }
        for mode in &self.subdivision_mask {
            hash = fnv1a_update(hash, &[mode.code()]);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueRoutingEdge {
    pub source_id: String,
    pub cue_bus_id: String,
    pub send_gain_mdb: i32,
    pub pre_fader: bool,
    pub enabled: bool,
}

impl CueRoutingEdge {
    pub fn key(&self) -> (String, String) {
        (self.source_id.clone(), self.cue_bus_id.clone())
    }

    pub fn validate(&self) -> Result<(), ClickSpecError> {
        validate_id("源标识", &self.source_id, 64)?;
        validate_id("返听母线标识", &self.cue_bus_id, 64)?;
        validate_gain(self.send_gain_mdb, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FohIsolationReport {
    pub is_clean: bool,
    pub offending_buses: Vec<String>,
    pub checked_bus_count: usize,
    pub active_cue_bus_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickRenderConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub max_active_voices: u16,
    pub limiter_ceiling_mdb: i32,
    pub anti_click_fade_samples: u16,
}

impl ClickRenderConfig {
    pub fn new(
        sample_rate_hz: u32,
        buffer_frames: u32,
        max_active_voices: u16,
        limiter_ceiling_mdb: i32,
        anti_click_fade_samples: u16,
    ) -> Result<Self, ClickSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(ClickSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_frames) {
            return Err(ClickSpecError::InvalidBufferSize { buffer_frames });
        }
        if max_active_voices == 0 || max_active_voices > 64 {
            return Err(ClickSpecError::InvalidVoiceLimit {
                max_voices: max_active_voices,
            });
        }
        validate_gain(
            limiter_ceiling_mdb,
            MIN_IEM_CEILING_MDB,
            MAX_IEM_CEILING_MDB,
        )?;
        let max_fade = (buffer_frames / 2).min(512) as u16;
        if anti_click_fade_samples == 0 || anti_click_fade_samples > max_fade {
            return Err(ClickSpecError::InvalidFadeSamples {
                fade_samples: anti_click_fade_samples,
                max_samples: max_fade,
            });
        }
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
            max_active_voices,
            limiter_ceiling_mdb,
            anti_click_fade_samples,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleBufferMetrics {
    pub frame_count: u64,
    pub peak_mdb: i32,
    pub rms_mdb: i32,
    pub clipped_samples: u64,
    pub limiter_engaged_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoRenderOutput {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub metrics: SampleBufferMetrics,
}

pub struct DeterministicClickSynth {
    config: ClickRenderConfig,
}

impl DeterministicClickSynth {
    pub fn new(config: ClickRenderConfig) -> Self {
        Self { config }
    }

    pub fn render_bus_stereo(
        &self,
        events: &[ClickScheduleEvent],
        bus: &CueBusConfig,
        total_frames: usize,
        has_any_solo: bool,
    ) -> StereoRenderOutput {
        let mut left = vec![0.0_f32; total_frames];
        let mut right = vec![0.0_f32; total_frames];
        let bus_gain_mdb = bus.effective_gain_mdb(has_any_solo);
        if bus_gain_mdb <= MIN_GAIN_MDB {
            return StereoRenderOutput {
                left,
                right,
                metrics: SampleBufferMetrics {
                    frame_count: total_frames as u64,
                    peak_mdb: MIN_GAIN_MDB,
                    rms_mdb: MIN_GAIN_MDB,
                    clipped_samples: 0,
                    limiter_engaged_frames: 0,
                },
            };
        }

        let bus_gain = mdb_to_linear_f64(bus_gain_mdb);
        let (pan_l, pan_r) = bus.pan_gains_f64();
        let polarity = if bus.polarity_invert {
            -1.0_f64
        } else {
            1.0_f64
        };
        let ceiling_mdb = bus.peak_limit_mdb.min(self.config.limiter_ceiling_mdb);
        let ceiling_linear = mdb_to_linear_f64(ceiling_mdb);
        let fade_len = usize::from(self.config.anti_click_fade_samples);
        let sr = f64::from(self.config.sample_rate_hz);

        for ev in events {
            if !ev.cue_bus_ids.contains(&bus.bus_id) || !ev.accent.is_audible() {
                continue;
            }
            if ev.is_count_in && !bus.allow_count_in {
                continue;
            }
            let base_start = ev.sample_offset as i64 + i64::from(bus.latency_compensation_samples);
            if base_start >= total_frames as i64 {
                continue;
            }
            let dur = ev.duration_samples as usize;
            let ev_gain = mdb_to_linear_f64(ev.gain_mdb) * bus_gain * polarity;
            let omega = core::f64::consts::TAU * f64::from(ev.frequency_hz) / sr;

            for i in 0..dur {
                let target_idx = base_start + i as i64;
                if target_idx < 0 || target_idx >= total_frames as i64 {
                    continue;
                }
                let t_norm = i as f64 / dur.max(1) as f64;
                let decay_env = (-5.5 * t_norm).exp();
                let fade_in = if i < fade_len {
                    i as f64 / fade_len.max(1) as f64
                } else {
                    1.0
                };
                let fade_out = if dur.saturating_sub(i) < fade_len {
                    dur.saturating_sub(i) as f64 / fade_len.max(1) as f64
                } else {
                    1.0
                };
                let sample = (omega * i as f64).sin() * decay_env * fade_in * fade_out * ev_gain;
                let idx = target_idx as usize;
                left[idx] += (sample * pan_l) as f32;
                right[idx] += (sample * pan_r) as f32;
            }
        }

        let mut peak = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut clipped = 0u64;
        let mut limiter_frames = 0u64;

        for idx in 0..total_frames {
            let mut l = f64::from(left[idx]);
            let mut r = f64::from(right[idx]);
            if bus.mono_fold {
                let mono = 0.5 * (l + r);
                l = mono;
                r = mono;
            }
            let frame_peak = l.abs().max(r.abs());
            if frame_peak > ceiling_linear && frame_peak > 0.0 {
                let scale = ceiling_linear / frame_peak;
                l *= scale;
                r *= scale;
                limiter_frames += 1;
            }
            if l.abs() > 1.0 {
                l = l.signum();
                clipped += 1;
            }
            if r.abs() > 1.0 {
                r = r.signum();
                clipped += 1;
            }
            let post_peak = l.abs().max(r.abs());
            if post_peak > peak {
                peak = post_peak;
            }
            sum_sq += 0.5 * (l * l + r * r);
            left[idx] = l as f32;
            right[idx] = r as f32;
        }

        let rms = if total_frames > 0 {
            (sum_sq / total_frames as f64).sqrt()
        } else {
            0.0
        };

        StereoRenderOutput {
            left,
            right,
            metrics: SampleBufferMetrics {
                frame_count: total_frames as u64,
                peak_mdb: linear_to_mdb_i32(peak),
                rms_mdb: linear_to_mdb_i32(rms),
                clipped_samples: clipped,
                limiter_engaged_frames: limiter_frames,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongClickPreset {
    pub song_id: String,
    pub title: String,
    pub bpm_centi: u32,
    pub signature: TimeSignature,
    pub subdivision: SubdivisionMode,
    pub accent_pattern: AccentPattern,
    pub count_in: CountInSpec,
    pub tone_profile_id: String,
    pub bus_send_overrides_mdb: BTreeMap<String, i32>,
}

impl SongClickPreset {
    pub fn validate(&self) -> Result<(), ClickSpecError> {
        validate_id("曲目标识", &self.song_id, 64)?;
        validate_id("曲目标题", &self.title, 128)?;
        if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&self.bpm_centi) {
            return Err(ClickSpecError::InvalidBpm {
                bpm_centi: self.bpm_centi,
            });
        }
        self.count_in.validate()?;
        validate_id("音色标识", &self.tone_profile_id, 64)?;
        for gain in self.bus_send_overrides_mdb.values() {
            validate_gain(*gain, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        }
        Ok(())
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.song_id);
        hash = fnv1a_update_str(hash, &self.title);
        hash = fnv1a_update(hash, &self.bpm_centi.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &[
                self.signature.numerator(),
                self.signature.denominator(),
                self.subdivision.code(),
                self.count_in.mode.code(),
                u8::from(self.count_in.mute_program_during_count_in),
                u8::from(self.count_in.cue_only_routing),
            ],
        );
        hash = self.accent_pattern.hash_into(hash);
        hash = fnv1a_update_str(hash, &self.tone_profile_id);
        for (bus_id, gain) in &self.bus_send_overrides_mdb {
            hash = fnv1a_update_str(hash, bus_id);
            hash = fnv1a_update_i32(hash, *gain);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickCueSnapshot {
    pub label: String,
    pub revision: u64,
    pub active_song_id: Option<String>,
    pub physical_pairs: BTreeMap<String, PhysicalOutputPair>,
    pub cue_buses: BTreeMap<String, CueBusConfig>,
    pub tone_profiles: BTreeMap<String, ClickToneProfile>,
    pub song_presets: BTreeMap<String, SongClickPreset>,
    pub routing_edges: BTreeMap<(String, String), CueRoutingEdge>,
    pub checksum: u64,
}

impl ClickCueSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_str(h, &self.label);
        h = fnv1a_update_u64(h, self.revision);
        if let Some(song_id) = &self.active_song_id {
            h = fnv1a_update(h, &[1]);
            h = fnv1a_update_str(h, song_id);
        } else {
            h = fnv1a_update(h, &[0]);
        }
        for (k, v) in &self.physical_pairs {
            h = fnv1a_update_str(h, k);
            h = v.hash_into(h);
        }
        for (k, v) in &self.cue_buses {
            h = fnv1a_update_str(h, k);
            h = v.hash_into(h);
        }
        for (k, v) in &self.tone_profiles {
            h = fnv1a_update_str(h, k);
            h = v.hash_into(h);
        }
        for (k, v) in &self.song_presets {
            h = fnv1a_update_str(h, k);
            h = v.hash_into(h);
        }
        for ((src, dst), edge) in &self.routing_edges {
            h = fnv1a_update_str(h, src);
            h = fnv1a_update_str(h, dst);
            h = fnv1a_update_i32(h, edge.send_gain_mdb);
            h = fnv1a_update(h, &[u8::from(edge.pre_fader), u8::from(edge.enabled)]);
        }
        h
    }

    pub fn verify_checksum(&self) -> Result<(), ClickSpecError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(ClickSpecError::SnapshotChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotDiffKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffEntry {
    pub scope: String,
    pub entity_id: String,
    pub kind: SnapshotDiffKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickCueSnapshotDiff {
    pub from_revision: u64,
    pub to_revision: u64,
    pub entries: Vec<SnapshotDiffEntry>,
}

impl ClickCueSnapshotDiff {
    pub fn between(before: &ClickCueSnapshot, after: &ClickCueSnapshot) -> Self {
        let mut entries = Vec::new();
        for (id, bus) in &after.cue_buses {
            match before.cue_buses.get(id) {
                None => entries.push(SnapshotDiffEntry {
                    scope: "返听母线".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Added,
                    detail: format!("新增母线“{}”并映射至“{}”", bus.label, bus.output_pair_id),
                }),
                Some(old) if old != bus => entries.push(SnapshotDiffEntry {
                    scope: "返听母线".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Modified,
                    detail: format!(
                        "增益 {} -> {} mdB，静音 {} -> {}，输出 {} -> {}",
                        old.trim_gain_mdb,
                        bus.trim_gain_mdb,
                        old.muted,
                        bus.muted,
                        old.output_pair_id,
                        bus.output_pair_id
                    ),
                }),
                Some(_) => {}
            }
        }
        for id in before.cue_buses.keys() {
            if !after.cue_buses.contains_key(id) {
                entries.push(SnapshotDiffEntry {
                    scope: "返听母线".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Removed,
                    detail: "移除返听母线".to_owned(),
                });
            }
        }

        for (id, preset) in &after.song_presets {
            match before.song_presets.get(id) {
                None => entries.push(SnapshotDiffEntry {
                    scope: "曲目预设".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Added,
                    detail: format!("新增曲目预设“{}”", preset.title),
                }),
                Some(old) if old != preset => entries.push(SnapshotDiffEntry {
                    scope: "曲目预设".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Modified,
                    detail: format!(
                        "速度 {} -> {} centi-BPM，拍号 {}/{} -> {}/{}",
                        old.bpm_centi,
                        preset.bpm_centi,
                        old.signature.numerator(),
                        old.signature.denominator(),
                        preset.signature.numerator(),
                        preset.signature.denominator()
                    ),
                }),
                Some(_) => {}
            }
        }
        for id in before.song_presets.keys() {
            if !after.song_presets.contains_key(id) {
                entries.push(SnapshotDiffEntry {
                    scope: "曲目预设".to_owned(),
                    entity_id: id.clone(),
                    kind: SnapshotDiffKind::Removed,
                    detail: "移除曲目预设".to_owned(),
                });
            }
        }

        if before.active_song_id != after.active_song_id {
            entries.push(SnapshotDiffEntry {
                scope: "激活曲目".to_owned(),
                entity_id: "active_song".to_owned(),
                kind: SnapshotDiffKind::Modified,
                detail: format!("{:?} -> {:?}", before.active_song_id, after.active_song_id),
            });
        }

        Self {
            from_revision: before.revision,
            to_revision: after.revision,
            entries,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditAction {
    RegisterOutputPair,
    RegisterToneProfile,
    AddCueBus,
    UpdateCueBusRoute,
    SetCueBusGain,
    SetCueBusMute,
    SetCueBusSafetyLock,
    FohBleedBlocked,
    FohOverrideGranted,
    RegisterSongPreset,
    ActivateSongPreset,
    SaveSnapshot,
    RestoreSnapshot,
    UndoApplied,
    RedoApplied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickAuditEntry {
    pub sequence: u64,
    pub action: AuditAction,
    pub target_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickDiagnosticSummary {
    pub revision: u64,
    pub physical_pair_count: usize,
    pub cue_bus_count: usize,
    pub active_cue_bus_count: usize,
    pub tone_profile_count: usize,
    pub song_preset_count: usize,
    pub routing_edge_count: usize,
    pub active_song_id: Option<String>,
    pub foh_isolated: bool,
    pub audit_entry_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub state_checksum: u64,
}

pub struct ClickCueEngine {
    revision: u64,
    next_audit_seq: u64,
    active_song_id: Option<String>,
    physical_pairs: BTreeMap<String, PhysicalOutputPair>,
    cue_buses: BTreeMap<String, CueBusConfig>,
    tone_profiles: BTreeMap<String, ClickToneProfile>,
    song_presets: BTreeMap<String, SongClickPreset>,
    routing_edges: BTreeMap<(String, String), CueRoutingEdge>,
    undo_stack: Vec<ClickCueSnapshot>,
    redo_stack: Vec<ClickCueSnapshot>,
    audit_log: Vec<ClickAuditEntry>,
    foh_override_token: String,
}

impl ClickCueEngine {
    pub fn new(foh_override_token: &str) -> Result<Self, ClickSpecError> {
        validate_id("主扩声安全确认口令", foh_override_token, 64)?;
        Ok(Self {
            revision: 0,
            next_audit_seq: 1,
            active_song_id: None,
            physical_pairs: BTreeMap::new(),
            cue_buses: BTreeMap::new(),
            tone_profiles: BTreeMap::new(),
            song_presets: BTreeMap::new(),
            routing_edges: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            audit_log: Vec::new(),
            foh_override_token: foh_override_token.to_owned(),
        })
    }

    fn record_audit(&mut self, action: AuditAction, target_id: &str, detail: String) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(ClickAuditEntry {
            sequence: seq,
            action,
            target_id: target_id.to_owned(),
            detail,
        });
    }

    fn push_undo_checkpoint(&mut self, label: &str) {
        let snap = self.capture_snapshot(label);
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    pub fn register_physical_pair(
        &mut self,
        pair: PhysicalOutputPair,
    ) -> Result<(), ClickSpecError> {
        if self.physical_pairs.len() >= MAX_PHYSICAL_PAIRS {
            return Err(ClickSpecError::LimitExceeded {
                kind: "物理输出对".to_owned(),
                limit: MAX_PHYSICAL_PAIRS,
            });
        }
        if self.physical_pairs.contains_key(&pair.pair_id) {
            return Err(ClickSpecError::DuplicateIdentifier {
                kind: "物理输出对".to_owned(),
                id: pair.pair_id,
            });
        }
        for existing in self.physical_pairs.values() {
            if pair.overlaps_with(existing) {
                return Err(ClickSpecError::PhysicalChannelOverlap {
                    pair_id: pair.pair_id,
                    left_channel: pair.left_channel,
                    right_channel: pair.right_channel,
                    existing_pair_id: existing.pair_id.clone(),
                });
            }
        }
        let pair_id = pair.pair_id.clone();
        self.push_undo_checkpoint("注册物理输出对");
        self.physical_pairs.insert(pair_id.clone(), pair);
        self.bump_revision();
        self.record_audit(
            AuditAction::RegisterOutputPair,
            &pair_id,
            "注册物理输出对成功".to_owned(),
        );
        Ok(())
    }

    pub fn register_tone_profile(
        &mut self,
        profile: ClickToneProfile,
    ) -> Result<(), ClickSpecError> {
        profile.validate()?;
        if self.tone_profiles.contains_key(&profile.profile_id) {
            return Err(ClickSpecError::DuplicateIdentifier {
                kind: "节拍音色".to_owned(),
                id: profile.profile_id,
            });
        }
        let profile_id = profile.profile_id.clone();
        self.push_undo_checkpoint("注册节拍音色");
        self.tone_profiles.insert(profile_id.clone(), profile);
        self.bump_revision();
        self.record_audit(
            AuditAction::RegisterToneProfile,
            &profile_id,
            "注册节拍音色成功".to_owned(),
        );
        Ok(())
    }

    pub fn add_cue_bus(
        &mut self,
        bus: CueBusConfig,
        override_token: Option<&str>,
    ) -> Result<(), ClickSpecError> {
        bus.validate()?;
        if self.cue_buses.len() >= MAX_CUE_BUSES {
            return Err(ClickSpecError::LimitExceeded {
                kind: "返听母线".to_owned(),
                limit: MAX_CUE_BUSES,
            });
        }
        if self.cue_buses.contains_key(&bus.bus_id) {
            return Err(ClickSpecError::DuplicateIdentifier {
                kind: "返听母线".to_owned(),
                id: bus.bus_id,
            });
        }
        let (pair_id, is_protected) = {
            let pair = self
                .physical_pairs
                .get(&bus.output_pair_id)
                .ok_or_else(|| ClickSpecError::EntityNotFound {
                    kind: "物理输出对".to_owned(),
                    id: bus.output_pair_id.clone(),
                })?;
            (
                pair.pair_id.clone(),
                pair.role.is_audience_facing() || pair.foh_guard_enabled,
            )
        };

        if is_protected {
            let confirmed = override_token.is_some_and(|tok| tok == self.foh_override_token);
            if !confirmed {
                self.record_audit(
                    AuditAction::FohBleedBlocked,
                    &bus.bus_id,
                    format!("阻断向观众向输出“{pair_id}”路由节拍器"),
                );
                return Err(ClickSpecError::FohBleedBlocked {
                    bus_id: bus.bus_id,
                    pair_id,
                    reason: "目标物理输出属于主扩声或播出干声，缺少有效双重确认口令".to_owned(),
                });
            }
            self.record_audit(
                AuditAction::FohOverrideGranted,
                &bus.bus_id,
                format!("已授权向受保护输出“{pair_id}”旁路路由节拍器"),
            );
        }

        let bus_id = bus.bus_id.clone();
        self.push_undo_checkpoint("新增返听母线");
        self.cue_buses.insert(bus_id.clone(), bus);
        self.bump_revision();
        self.record_audit(
            AuditAction::AddCueBus,
            &bus_id,
            "新增独立返听母线成功".to_owned(),
        );
        Ok(())
    }

    pub fn set_cue_bus_output_pair(
        &mut self,
        bus_id: &str,
        new_pair_id: &str,
        override_token: Option<&str>,
    ) -> Result<(), ClickSpecError> {
        let pair = self
            .physical_pairs
            .get(new_pair_id)
            .ok_or_else(|| ClickSpecError::EntityNotFound {
                kind: "物理输出对".to_owned(),
                id: new_pair_id.to_owned(),
            })?
            .clone();
        let existing_lock = self
            .cue_buses
            .get(bus_id)
            .ok_or_else(|| ClickSpecError::EntityNotFound {
                kind: "返听母线".to_owned(),
                id: bus_id.to_owned(),
            })?
            .safety_lock;

        if existing_lock == CueRouteSafetyLock::FullLocked {
            return Err(ClickSpecError::CueBusLocked {
                bus_id: bus_id.to_owned(),
            });
        }
        if pair.role.is_audience_facing() || pair.foh_guard_enabled {
            let confirmed = override_token.is_some_and(|tok| tok == self.foh_override_token);
            if !confirmed {
                self.record_audit(
                    AuditAction::FohBleedBlocked,
                    bus_id,
                    format!("阻断重路由至观众向输出“{}”", pair.pair_id),
                );
                return Err(ClickSpecError::FohBleedBlocked {
                    bus_id: bus_id.to_owned(),
                    pair_id: pair.pair_id,
                    reason: "未通过主扩声防泄漏安全确认".to_owned(),
                });
            }
            self.record_audit(
                AuditAction::FohOverrideGranted,
                bus_id,
                format!("已授权重路由至受保护输出“{}”", pair.pair_id),
            );
        }

        self.push_undo_checkpoint("修改返听母线输出对");
        if let Some(bus) = self.cue_buses.get_mut(bus_id) {
            bus.output_pair_id = new_pair_id.to_owned();
        }
        self.bump_revision();
        self.record_audit(
            AuditAction::UpdateCueBusRoute,
            bus_id,
            format!("输出切换至“{new_pair_id}”"),
        );
        Ok(())
    }

    pub fn set_cue_bus_gain(&mut self, bus_id: &str, gain_mdb: i32) -> Result<(), ClickSpecError> {
        validate_gain(gain_mdb, MIN_GAIN_MDB, MAX_GAIN_MDB)?;
        let existing_lock = self
            .cue_buses
            .get(bus_id)
            .ok_or_else(|| ClickSpecError::EntityNotFound {
                kind: "返听母线".to_owned(),
                id: bus_id.to_owned(),
            })?
            .safety_lock;
        if existing_lock == CueRouteSafetyLock::FullLocked {
            return Err(ClickSpecError::CueBusLocked {
                bus_id: bus_id.to_owned(),
            });
        }
        self.push_undo_checkpoint("调整返听母线增益");
        if let Some(bus) = self.cue_buses.get_mut(bus_id) {
            bus.trim_gain_mdb = gain_mdb;
        }
        self.bump_revision();
        self.record_audit(
            AuditAction::SetCueBusGain,
            bus_id,
            format!("母线增益设为 {gain_mdb} 毫分贝"),
        );
        Ok(())
    }

    pub fn set_cue_bus_muted(&mut self, bus_id: &str, muted: bool) -> Result<(), ClickSpecError> {
        if !self.cue_buses.contains_key(bus_id) {
            return Err(ClickSpecError::EntityNotFound {
                kind: "返听母线".to_owned(),
                id: bus_id.to_owned(),
            });
        }
        self.push_undo_checkpoint("切换返听母线静音");
        if let Some(bus) = self.cue_buses.get_mut(bus_id) {
            bus.muted = muted;
        }
        self.bump_revision();
        self.record_audit(
            AuditAction::SetCueBusMute,
            bus_id,
            format!("静音状态设为 {muted}"),
        );
        Ok(())
    }

    pub fn set_cue_bus_safety_lock(
        &mut self,
        bus_id: &str,
        lock: CueRouteSafetyLock,
        override_token: Option<&str>,
    ) -> Result<(), ClickSpecError> {
        let current = self
            .cue_buses
            .get(bus_id)
            .ok_or_else(|| ClickSpecError::EntityNotFound {
                kind: "返听母线".to_owned(),
                id: bus_id.to_owned(),
            })?
            .safety_lock;
        if current == CueRouteSafetyLock::FullLocked && lock != CueRouteSafetyLock::FullLocked {
            let confirmed = override_token.is_some_and(|tok| tok == self.foh_override_token);
            if !confirmed {
                return Err(ClickSpecError::SafetyConfirmationRequired {
                    bus_id: bus_id.to_owned(),
                });
            }
        }
        self.push_undo_checkpoint("更新返听母线安全锁");
        if let Some(bus) = self.cue_buses.get_mut(bus_id) {
            bus.safety_lock = lock;
        }
        self.bump_revision();
        self.record_audit(
            AuditAction::SetCueBusSafetyLock,
            bus_id,
            format!("安全锁切换为 {lock:?}"),
        );
        Ok(())
    }

    pub fn upsert_routing_edge(&mut self, edge: CueRoutingEdge) -> Result<(), ClickSpecError> {
        edge.validate()?;
        if !self.cue_buses.contains_key(&edge.cue_bus_id) {
            return Err(ClickSpecError::EntityNotFound {
                kind: "返听母线".to_owned(),
                id: edge.cue_bus_id,
            });
        }
        let key = edge.key();
        self.push_undo_checkpoint("更新返听路由边");
        let target = edge.cue_bus_id.clone();
        let detail = format!("源“{}”发送增益 {} mdB", edge.source_id, edge.send_gain_mdb);
        self.routing_edges.insert(key, edge);
        self.bump_revision();
        self.record_audit(AuditAction::UpdateCueBusRoute, &target, detail);
        Ok(())
    }

    pub fn register_song_preset(&mut self, preset: SongClickPreset) -> Result<(), ClickSpecError> {
        preset.validate()?;
        if !self.tone_profiles.contains_key(&preset.tone_profile_id) {
            return Err(ClickSpecError::EntityNotFound {
                kind: "节拍音色".to_owned(),
                id: preset.tone_profile_id,
            });
        }
        for bus_id in preset.bus_send_overrides_mdb.keys() {
            if !self.cue_buses.contains_key(bus_id) {
                return Err(ClickSpecError::EntityNotFound {
                    kind: "返听母线".to_owned(),
                    id: bus_id.clone(),
                });
            }
        }
        if self.song_presets.contains_key(&preset.song_id) {
            return Err(ClickSpecError::DuplicateIdentifier {
                kind: "曲目预设".to_owned(),
                id: preset.song_id,
            });
        }
        let song_id = preset.song_id.clone();
        self.push_undo_checkpoint("注册曲目节拍预设");
        self.song_presets.insert(song_id.clone(), preset);
        self.bump_revision();
        self.record_audit(
            AuditAction::RegisterSongPreset,
            &song_id,
            "注册曲目节拍预设成功".to_owned(),
        );
        Ok(())
    }

    pub fn activate_song_preset(&mut self, song_id: &str) -> Result<(), ClickSpecError> {
        let preset = self
            .song_presets
            .get(song_id)
            .ok_or_else(|| ClickSpecError::EntityNotFound {
                kind: "曲目预设".to_owned(),
                id: song_id.to_owned(),
            })?
            .clone();
        self.push_undo_checkpoint("切换演出曲目预设");
        for (bus_id, gain_mdb) in &preset.bus_send_overrides_mdb {
            if let Some(bus) = self.cue_buses.get_mut(bus_id)
                && bus.safety_lock != CueRouteSafetyLock::FullLocked
            {
                bus.trim_gain_mdb = *gain_mdb;
            }
        }
        self.active_song_id = Some(song_id.to_owned());
        self.bump_revision();
        self.record_audit(
            AuditAction::ActivateSongPreset,
            song_id,
            format!("已切换至曲目“{}”", preset.title),
        );
        Ok(())
    }

    pub fn inspect_foh_isolation(&self) -> FohIsolationReport {
        let mut offending = Vec::new();
        let mut active_count = 0usize;
        for bus in self.cue_buses.values() {
            if bus.enabled && !bus.muted {
                active_count += 1;
                if let Some(pair) = self.physical_pairs.get(&bus.output_pair_id)
                    && (pair.role.is_audience_facing() || pair.foh_guard_enabled)
                {
                    offending.push(bus.bus_id.clone());
                }
            }
        }
        FohIsolationReport {
            is_clean: offending.is_empty(),
            offending_buses: offending,
            checked_bus_count: self.cue_buses.len(),
            active_cue_bus_count: active_count,
        }
    }

    pub fn has_any_solo(&self) -> bool {
        self.cue_buses.values().any(|b| b.enabled && b.solo)
    }

    pub fn capture_snapshot(&self, label: &str) -> ClickCueSnapshot {
        let mut snapshot = ClickCueSnapshot {
            label: label.to_owned(),
            revision: self.revision,
            active_song_id: self.active_song_id.clone(),
            physical_pairs: self.physical_pairs.clone(),
            cue_buses: self.cue_buses.clone(),
            tone_profiles: self.tone_profiles.clone(),
            song_presets: self.song_presets.clone(),
            routing_edges: self.routing_edges.clone(),
            checksum: 0,
        };
        snapshot.checksum = snapshot.compute_checksum();
        snapshot
    }

    pub fn save_snapshot_audit(&mut self, label: &str) -> ClickCueSnapshot {
        let snapshot = self.capture_snapshot(label);
        self.record_audit(
            AuditAction::SaveSnapshot,
            label,
            format!("保存快照 0x{:016x}", snapshot.checksum),
        );
        snapshot
    }

    pub fn restore_snapshot(&mut self, snapshot: &ClickCueSnapshot) -> Result<(), ClickSpecError> {
        snapshot.verify_checksum()?;
        self.push_undo_checkpoint("恢复快照前状态");
        self.active_song_id = snapshot.active_song_id.clone();
        self.physical_pairs = snapshot.physical_pairs.clone();
        self.cue_buses = snapshot.cue_buses.clone();
        self.tone_profiles = snapshot.tone_profiles.clone();
        self.song_presets = snapshot.song_presets.clone();
        self.routing_edges = snapshot.routing_edges.clone();
        self.revision = snapshot.revision.max(self.revision.saturating_add(1));
        self.record_audit(
            AuditAction::RestoreSnapshot,
            &snapshot.label,
            format!("恢复快照 0x{:016x}", snapshot.checksum),
        );
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), ClickSpecError> {
        let previous = self
            .undo_stack
            .pop()
            .ok_or(ClickSpecError::UndoStackEmpty)?;
        let current = self.capture_snapshot("重做检查点");
        self.redo_stack.push(current);
        self.active_song_id = previous.active_song_id;
        self.physical_pairs = previous.physical_pairs;
        self.cue_buses = previous.cue_buses;
        self.tone_profiles = previous.tone_profiles;
        self.song_presets = previous.song_presets;
        self.routing_edges = previous.routing_edges;
        self.bump_revision();
        self.record_audit(
            AuditAction::UndoApplied,
            &previous.label,
            "执行撤销成功".to_owned(),
        );
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), ClickSpecError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(ClickSpecError::RedoStackEmpty)?;
        let current = self.capture_snapshot("撤销检查点");
        self.undo_stack.push(current);
        self.active_song_id = next.active_song_id;
        self.physical_pairs = next.physical_pairs;
        self.cue_buses = next.cue_buses;
        self.tone_profiles = next.tone_profiles;
        self.song_presets = next.song_presets;
        self.routing_edges = next.routing_edges;
        self.bump_revision();
        self.record_audit(
            AuditAction::RedoApplied,
            &next.label,
            "执行重做成功".to_owned(),
        );
        Ok(())
    }

    pub fn verify_invariants(&self) -> Result<(), ClickSpecError> {
        for bus in self.cue_buses.values() {
            bus.validate()?;
            if !self.physical_pairs.contains_key(&bus.output_pair_id) {
                return Err(ClickSpecError::InvariantViolation {
                    detail: format!(
                        "返听母线“{}”引用了不存在的物理输出对“{}”",
                        bus.bus_id, bus.output_pair_id
                    ),
                });
            }
        }
        for edge in self.routing_edges.values() {
            edge.validate()?;
            if !self.cue_buses.contains_key(&edge.cue_bus_id) {
                return Err(ClickSpecError::InvariantViolation {
                    detail: format!("路由边引用了不存在的返听母线“{}”", edge.cue_bus_id),
                });
            }
        }
        for preset in self.song_presets.values() {
            preset.validate()?;
            if !self.tone_profiles.contains_key(&preset.tone_profile_id) {
                return Err(ClickSpecError::InvariantViolation {
                    detail: format!(
                        "曲目预设“{}”引用了不存在的音色“{}”",
                        preset.song_id, preset.tone_profile_id
                    ),
                });
            }
        }
        if let Some(active) = &self.active_song_id
            && !self.song_presets.contains_key(active)
        {
            return Err(ClickSpecError::InvariantViolation {
                detail: format!("激活曲目“{active}”不存在于预设列表中"),
            });
        }
        Ok(())
    }

    pub fn diagnostic_summary(&self) -> ClickDiagnosticSummary {
        let foh = self.inspect_foh_isolation();
        let snap = self.capture_snapshot("诊断");
        ClickDiagnosticSummary {
            revision: self.revision,
            physical_pair_count: self.physical_pairs.len(),
            cue_bus_count: self.cue_buses.len(),
            active_cue_bus_count: foh.active_cue_bus_count,
            tone_profile_count: self.tone_profiles.len(),
            song_preset_count: self.song_presets.len(),
            routing_edge_count: self.routing_edges.len(),
            active_song_id: self.active_song_id.clone(),
            foh_isolated: foh.is_clean,
            audit_entry_count: self.audit_log.len(),
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            state_checksum: snap.checksum,
        }
    }

    pub fn cue_bus(&self, bus_id: &str) -> Option<&CueBusConfig> {
        self.cue_buses.get(bus_id)
    }

    pub fn audit_log(&self) -> &[ClickAuditEntry] {
        &self.audit_log
    }
}

#[cfg(test)]
mod tests;
