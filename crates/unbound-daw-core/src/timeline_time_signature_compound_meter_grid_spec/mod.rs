use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_PPQN: u32 = 24;
const MAX_PPQN: u32 = 15360;
const MAX_NUMERATOR: u16 = 64;
const MAX_SUBDIVISION_DIVISOR: u16 = 64;
const MAX_MIDI_VALUE: u8 = 127;

pub type MeterResult<T> = core::result::Result<T, CompoundMeterGridError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompoundMeterGridError {
    InvalidPpqn(u32),
    InvalidNumerator(u16),
    InvalidDenominator(u16),
    EmptyBeatGrouping,
    ZeroBeatGroupLength(usize),
    GroupingSumMismatch(u16, u16),
    AccentPatternLengthMismatch(usize, usize),
    FirstAccentNotPrimary,
    InvalidPickupTicks(u64, u64),
    EmptyTimeSignatureTrack,
    FirstChangeNotAtBarOne(u32),
    NonMonotonicBarIndex(u32, u32),
    DuplicateBarIndex(u32),
    BarOutOfRange(u32),
    PickupNotConfigured,
    BeatOutOfRange(u32, u16, u16),
    SubTickOutOfRange(u32, u16, u64, u64),
    PickupPositionOutOfRange(u64, u64),
    InvalidRange(u64, u64),
    InvalidSubdivision(u16),
    InvalidMagneticThreshold(u64),
    InvalidMetronomeConfig(&'static str),
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for CompoundMeterGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn(v) => write!(
                f,
                "每四分音符刻度数无效：{v}（范围 {MIN_PPQN}..={MAX_PPQN}）"
            ),
            Self::InvalidNumerator(n) => write!(f, "拍号分子无效：{n}（范围 1..={MAX_NUMERATOR}）"),
            Self::InvalidDenominator(d) => write!(f, "拍号分母无效：{d}（仅支持 1/2/4/8/16/32）"),
            Self::EmptyBeatGrouping => write!(f, "拍子分组序列不能为空"),
            Self::ZeroBeatGroupLength(i) => write!(f, "第 {} 个拍子分组长度不能为 0", i + 1),
            Self::GroupingSumMismatch(n, s) => write!(f, "拍子分组总和 {s} 与拍号分子 {n} 不一致"),
            Self::AccentPatternLengthMismatch(r, a) => {
                write!(f, "重音序列长度 {a} 与拍号分子 {r} 不一致")
            }
            Self::FirstAccentNotPrimary => write!(f, "自定义重音序列的首拍必须为强拍"),
            Self::InvalidPickupTicks(p, b) => write!(
                f,
                "不完全小节长度 {p} 无效，须介于 1 至 {} 之间",
                b.saturating_sub(1)
            ),
            Self::EmptyTimeSignatureTrack => write!(f, "变拍号序列不能为空"),
            Self::FirstChangeNotAtBarOne(b) => {
                write!(f, "变拍号首项必须从第 1 小节开始，当前为第 {b} 小节")
            }
            Self::NonMonotonicBarIndex(p, c) => {
                write!(f, "变拍号起始小节号必须严格递增：{p} -> {c}")
            }
            Self::DuplicateBarIndex(b) => write!(f, "检测到重复的变拍号起始小节号：第 {b} 小节"),
            Self::BarOutOfRange(b) => write!(f, "小节号 {b} 超出有效范围"),
            Self::PickupNotConfigured => write!(f, "当前时间轴未配置不完全小节，无法定位第 0 小节"),
            Self::BeatOutOfRange(b, i, c) => write!(f, "第 {b} 小节拍索引 {i} 越界（共 {c} 拍）"),
            Self::SubTickOutOfRange(b, i, s, t) => {
                write!(f, "第 {b} 小节第 {i} 拍子刻度 {s} 越界（单拍 {t}）")
            }
            Self::PickupPositionOutOfRange(o, p) => {
                write!(f, "不完全小节偏移 {o} 超出有效长度 {p}")
            }
            Self::InvalidRange(s, e) => write!(f, "查询刻度区间无效：{s} > {e}"),
            Self::InvalidSubdivision(d) => write!(
                f,
                "网格细分除数无效：{d}（范围 1..={MAX_SUBDIVISION_DIVISOR}）"
            ),
            Self::InvalidMagneticThreshold(t) => write!(f, "磁性吸附阈值必须大于 0，当前为 {t}"),
            Self::InvalidMetronomeConfig(r) => write!(f, "节拍器配置无效：{r}"),
            Self::ArithmeticOverflow(c) => write!(f, "时间轴刻度运算溢出：{c}"),
        }
    }
}

impl std::error::Error for CompoundMeterGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentLevel {
    Weak,
    Secondary,
    Primary,
}

impl AccentLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Weak => "弱拍",
            Self::Secondary => "次强拍",
            Self::Primary => "强拍",
        }
    }

    pub fn default_tone(self) -> MetronomeTone {
        match self {
            Self::Primary => MetronomeTone::new(76, 120, 1000),
            Self::Secondary => MetronomeTone::new(77, 92, 760),
            Self::Weak => MetronomeTone::new(75, 64, 520),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterCategory {
    Simple,
    Compound,
    AdditiveMixed,
    CustomGrouped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatGroupingPreset {
    FiveEightTwoThree,
    FiveEightThreeTwo,
    SevenEightTwoTwoThree,
    SevenEightThreeTwoTwo,
    SevenEightTwoThreeTwo,
    ElevenEightThreeThreeThreeTwo,
    ElevenEightTwoTwoThreeTwoTwo,
    TwelveEightCompoundFour,
    SixEightCompoundTwo,
    FourFourStandard,
}

impl BeatGroupingPreset {
    pub fn meter_spec(self) -> (u16, u16, &'static [u16]) {
        match self {
            Self::FiveEightTwoThree => (5, 8, &[2, 3]),
            Self::FiveEightThreeTwo => (5, 8, &[3, 2]),
            Self::SevenEightTwoTwoThree => (7, 8, &[2, 2, 3]),
            Self::SevenEightThreeTwoTwo => (7, 8, &[3, 2, 2]),
            Self::SevenEightTwoThreeTwo => (7, 8, &[2, 3, 2]),
            Self::ElevenEightThreeThreeThreeTwo => (11, 8, &[3, 3, 3, 2]),
            Self::ElevenEightTwoTwoThreeTwoTwo => (11, 8, &[2, 2, 3, 2, 2]),
            Self::TwelveEightCompoundFour => (12, 8, &[3, 3, 3, 3]),
            Self::SixEightCompoundTwo => (6, 8, &[3, 3]),
            Self::FourFourStandard => (4, 4, &[2, 2]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatGrouping {
    groups: Vec<u16>,
    accents: Vec<AccentLevel>,
    group_starts: Vec<u16>,
    total_beats: u16,
    has_custom_accents: bool,
}

impl BeatGrouping {
    pub fn new(numerator: u16, groups: Vec<u16>) -> MeterResult<Self> {
        validate_numerator(numerator)?;
        if groups.is_empty() {
            return Err(CompoundMeterGridError::EmptyBeatGrouping);
        }
        let mut sum = 0_u16;
        let mut group_starts = Vec::with_capacity(groups.len());
        for (idx, &len) in groups.iter().enumerate() {
            if len == 0 {
                return Err(CompoundMeterGridError::ZeroBeatGroupLength(idx));
            }
            group_starts.push(sum);
            sum = sum.checked_add(len).ok_or(ovf("拍子分组总和"))?;
        }
        if sum != numerator {
            return Err(CompoundMeterGridError::GroupingSumMismatch(numerator, sum));
        }
        let accents = derive_default_accents(&groups, usize::from(numerator));
        Ok(Self {
            groups,
            accents,
            group_starts,
            total_beats: numerator,
            has_custom_accents: false,
        })
    }

    pub fn with_custom_accents(mut self, accents: Vec<AccentLevel>) -> MeterResult<Self> {
        let req = usize::from(self.total_beats);
        if accents.len() != req {
            return Err(CompoundMeterGridError::AccentPatternLengthMismatch(
                req,
                accents.len(),
            ));
        }
        if accents.first().copied() != Some(AccentLevel::Primary) {
            return Err(CompoundMeterGridError::FirstAccentNotPrimary);
        }
        self.accents = accents;
        self.has_custom_accents = true;
        Ok(self)
    }

    pub fn groups(&self) -> &[u16] {
        &self.groups
    }

    pub fn accents(&self) -> &[AccentLevel] {
        &self.accents
    }

    pub fn group_starts(&self) -> &[u16] {
        &self.group_starts
    }

    pub fn accent_at(&self, beat_index: u16) -> Option<AccentLevel> {
        self.accents.get(usize::from(beat_index)).copied()
    }

    pub fn locate_beat(&self, beat_index: u16) -> Option<(usize, u16)> {
        if beat_index >= self.total_beats {
            return None;
        }
        let mut cursor = 0_u16;
        for (group_idx, &len) in self.groups.iter().enumerate() {
            let next = cursor.saturating_add(len);
            if beat_index < next {
                return Some((group_idx, beat_index.saturating_sub(cursor)));
            }
            cursor = next;
        }
        None
    }

    pub fn format_notation(&self) -> String {
        self.groups
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundTimeSignature {
    numerator: u16,
    denominator: u16,
    grouping: BeatGrouping,
}

impl CompoundTimeSignature {
    pub fn new(numerator: u16, denominator: u16, groups: Vec<u16>) -> MeterResult<Self> {
        validate_numerator(numerator)?;
        validate_denominator(denominator)?;
        Ok(Self {
            numerator,
            denominator,
            grouping: BeatGrouping::new(numerator, groups)?,
        })
    }

    pub fn with_default_grouping(numerator: u16, denominator: u16) -> MeterResult<Self> {
        Self::new(
            numerator,
            denominator,
            default_groups_for_meter(numerator, denominator),
        )
    }

    pub fn from_preset(preset: BeatGroupingPreset) -> MeterResult<Self> {
        let (n, d, g) = preset.meter_spec();
        Self::new(n, d, g.to_vec())
    }

    pub fn with_custom_accents(mut self, accents: Vec<AccentLevel>) -> MeterResult<Self> {
        self.grouping = self.grouping.with_custom_accents(accents)?;
        Ok(self)
    }

    pub fn numerator(&self) -> u16 {
        self.numerator
    }

    pub fn denominator(&self) -> u16 {
        self.denominator
    }

    pub fn grouping(&self) -> &BeatGrouping {
        &self.grouping
    }

    pub fn accent_sequence(&self) -> &[AccentLevel] {
        self.grouping.accents()
    }

    pub fn category(&self) -> MeterCategory {
        if self.grouping.has_custom_accents {
            return MeterCategory::CustomGrouped;
        }
        let g = self.grouping.groups();
        let all_three = g.len() >= 2 && g.iter().all(|&x| x == 3);
        let all_eq = g
            .first()
            .copied()
            .is_some_and(|f| g.iter().all(|&x| x == f));
        if self.denominator >= 8 && all_three {
            MeterCategory::Compound
        } else if !all_eq {
            MeterCategory::AdditiveMixed
        } else if (self.denominator <= 4 && matches!(self.numerator, 2..=4))
            || (g.len() == 1 && self.numerator <= 4)
        {
            MeterCategory::Simple
        } else {
            MeterCategory::CustomGrouped
        }
    }

    pub fn unit_beat_ticks(&self, ppqn: u32) -> MeterResult<u64> {
        validate_ppqn(ppqn)?;
        let whole = mul_u64(u64::from(ppqn), 4, "全音符刻度")?;
        let d = u64::from(self.denominator);
        if whole % d != 0 {
            return Err(CompoundMeterGridError::InvalidPpqn(ppqn));
        }
        Ok(whole / d)
    }

    pub fn bar_ticks(&self, ppqn: u32) -> MeterResult<u64> {
        mul_u64(
            self.unit_beat_ticks(ppqn)?,
            u64::from(self.numerator),
            "小节总刻度",
        )
    }

    pub fn signature_label(&self) -> String {
        format!(
            "{}/{} [{}]",
            self.numerator,
            self.denominator,
            self.grouping.format_notation()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickupBarSpec {
    pub pickup_ticks: u64,
    pub aligned_to_bar_end: bool,
}

impl PickupBarSpec {
    pub fn from_unit_beats(
        beat_count: u16,
        first_sig: &CompoundTimeSignature,
        ppqn: u32,
        aligned_to_bar_end: bool,
    ) -> MeterResult<Self> {
        let ticks = mul_u64(
            first_sig.unit_beat_ticks(ppqn)?,
            u64::from(beat_count),
            "不完全小节长度",
        )?;
        let spec = Self {
            pickup_ticks: ticks,
            aligned_to_bar_end,
        };
        spec.validate_against(first_sig, ppqn)?;
        Ok(spec)
    }

    pub fn validate_against(
        &self,
        first_sig: &CompoundTimeSignature,
        ppqn: u32,
    ) -> MeterResult<()> {
        let bar_ticks = first_sig.bar_ticks(ppqn)?;
        if self.pickup_ticks == 0 || self.pickup_ticks >= bar_ticks {
            return Err(CompoundMeterGridError::InvalidPickupTicks(
                self.pickup_ticks,
                bar_ticks,
            ));
        }
        Ok(())
    }

    pub fn leading_silent_ticks(
        &self,
        first_sig: &CompoundTimeSignature,
        ppqn: u32,
    ) -> MeterResult<u64> {
        self.validate_against(first_sig, ppqn)?;
        Ok(if self.aligned_to_bar_end {
            first_sig.bar_ticks(ppqn)?.saturating_sub(self.pickup_ticks)
        } else {
            0
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub bar_number: u32,
    pub signature: CompoundTimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionKind {
    SameDenominator,
    DenominatorDoubled,
    DenominatorHalved,
    MetricModulation,
    GroupingRebarOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterTransitionSummary {
    pub at_bar: u32,
    pub from_signature: String,
    pub to_signature: String,
    pub kind: TransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuityReport {
    pub is_valid: bool,
    pub segment_count: usize,
    pub has_pickup: bool,
    pub transitions: Vec<MeterTransitionSummary>,
    pub errors: Vec<CompoundMeterGridError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMeterSegment {
    pub segment_index: usize,
    pub start_bar: u32,
    pub end_bar_exclusive: Option<u32>,
    pub start_tick: u64,
    pub end_tick_exclusive: Option<u64>,
    pub bar_ticks: u64,
    pub unit_beat_ticks: u64,
    pub signature: CompoundTimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat_index: u16,
    pub group_index: usize,
    pub beat_in_group: u16,
    pub sub_tick: u64,
    pub accent: AccentLevel,
    pub is_pickup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarlineAnchor {
    pub bar_number: u32,
    pub tick: u64,
    pub bar_ticks: u64,
    pub is_pickup: bool,
    pub is_signature_change: bool,
    pub signature: CompoundTimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridResolution {
    Bar,
    BeatGroup,
    MeterUnitBeat,
    SubdivideUnitBeat(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BasicSnapDirection {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapMode {
    Nearest,
    Floor,
    Ceil,
    Magnetic(u64),
    AccentFiltered(AccentLevel, BasicSnapDirection),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridLineKind {
    Barline,
    PickupBoundary,
    GroupStart,
    UnitBeat,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLine {
    pub tick: u64,
    pub bar: u32,
    pub beat_index: u16,
    pub group_index: usize,
    pub subdivision_index: u16,
    pub accent: AccentLevel,
    pub kind: GridLineKind,
    pub is_pickup: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapResult {
    pub original_tick: u64,
    pub snapped_tick: u64,
    pub delta_ticks: i64,
    pub did_snap: bool,
    pub matched_line: Option<GridLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetronomePulseMode {
    EveryUnitBeat,
    GroupHeadsOnly,
    UnitBeatWithSubdivision(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetronomeTone {
    pub midi_note: u8,
    pub velocity: u8,
    pub gain_permille: u16,
}

impl MetronomeTone {
    pub fn new(midi_note: u8, velocity: u8, gain_permille: u16) -> Self {
        Self {
            midi_note,
            velocity,
            gain_permille,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetronomeAccentProfile {
    pub primary: MetronomeTone,
    pub secondary: MetronomeTone,
    pub weak: MetronomeTone,
    pub subdivision: MetronomeTone,
    pub gate_ticks: u64,
    pub include_pickup: bool,
}

impl Default for MetronomeAccentProfile {
    fn default() -> Self {
        Self {
            primary: AccentLevel::Primary.default_tone(),
            secondary: AccentLevel::Secondary.default_tone(),
            weak: AccentLevel::Weak.default_tone(),
            subdivision: MetronomeTone::new(80, 42, 340),
            gate_ticks: 60,
            include_pickup: true,
        }
    }
}

impl MetronomeAccentProfile {
    pub fn validate(&self) -> MeterResult<()> {
        let tones = [self.primary, self.secondary, self.weak, self.subdivision];
        if tones.iter().any(|t| t.midi_note > MAX_MIDI_VALUE) {
            return Err(CompoundMeterGridError::InvalidMetronomeConfig(
                "节拍器音高不能超过 127",
            ));
        }
        if tones
            .iter()
            .any(|t| t.velocity == 0 || t.velocity > MAX_MIDI_VALUE)
        {
            return Err(CompoundMeterGridError::InvalidMetronomeConfig(
                "节拍器力度必须在 1 至 127 之间",
            ));
        }
        if self.gate_ticks == 0 {
            return Err(CompoundMeterGridError::InvalidMetronomeConfig(
                "脉冲门控时长必须大于 0",
            ));
        }
        if self.primary.gain_permille < self.secondary.gain_permille
            || self.secondary.gain_permille < self.weak.gain_permille
        {
            return Err(CompoundMeterGridError::InvalidMetronomeConfig(
                "重音增益必须满足强拍>=次强拍>=弱拍",
            ));
        }
        Ok(())
    }

    pub fn tone_for(&self, accent: AccentLevel, is_subdivision: bool) -> MetronomeTone {
        if is_subdivision {
            return self.subdivision;
        }
        match accent {
            AccentLevel::Primary => self.primary,
            AccentLevel::Secondary => self.secondary,
            AccentLevel::Weak => self.weak,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetronomePulse {
    pub tick: u64,
    pub bar: u32,
    pub beat_index: u16,
    pub group_index: usize,
    pub beat_in_group: u16,
    pub subdivision_index: u16,
    pub accent: AccentLevel,
    pub is_subdivision: bool,
    pub is_pickup: bool,
    pub tone: MetronomeTone,
    pub gate_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetronomePulseTable {
    pub start_tick: u64,
    pub end_tick: u64,
    pub pulses: Vec<MetronomePulse>,
    pub accent_counts: BTreeMap<AccentLevel, usize>,
    pub bar_pulse_counts: BTreeMap<u32, usize>,
}

impl MetronomePulseTable {
    pub fn pulses_in_bar(&self, bar: u32) -> Vec<MetronomePulse> {
        self.pulses
            .iter()
            .copied()
            .filter(|p| p.bar == bar)
            .collect()
    }

    pub fn primary_pulse_ticks(&self) -> Vec<u64> {
        self.pulses
            .iter()
            .filter(|p| !p.is_subdivision && p.accent == AccentLevel::Primary)
            .map(|p| p.tick)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundMeterTimeline {
    ppqn: u32,
    pickup: Option<PickupBarSpec>,
    segments: Vec<ResolvedMeterSegment>,
}

impl CompoundMeterTimeline {
    pub fn validate_continuity(
        ppqn: u32,
        changes: &[TimeSignatureChange],
        pickup: Option<PickupBarSpec>,
    ) -> ContinuityReport {
        let mut errors = Vec::new();
        let mut transitions = Vec::new();
        if let Err(err) = validate_ppqn(ppqn) {
            errors.push(err);
        }
        if changes.is_empty() {
            errors.push(CompoundMeterGridError::EmptyTimeSignatureTrack);
            return ContinuityReport {
                is_valid: false,
                segment_count: 0,
                has_pickup: pickup.is_some(),
                transitions,
                errors,
            };
        }
        if let Some(first) = changes.first() {
            if first.bar_number != 1 {
                errors.push(CompoundMeterGridError::FirstChangeNotAtBarOne(
                    first.bar_number,
                ));
            }
            if let Some(p) = pickup
                && let Err(err) = p.validate_against(&first.signature, ppqn)
            {
                errors.push(err);
            }
        }
        let mut seen = BTreeSet::new();
        let mut prev_bar: Option<u32> = None;
        let mut prev_sig: Option<&CompoundTimeSignature> = None;
        for c in changes {
            if let Err(err) = c.signature.bar_ticks(ppqn) {
                errors.push(err);
            }
            if !seen.insert(c.bar_number) {
                errors.push(CompoundMeterGridError::DuplicateBarIndex(c.bar_number));
            } else if let Some(pb) = prev_bar
                && c.bar_number <= pb
            {
                errors.push(CompoundMeterGridError::NonMonotonicBarIndex(
                    pb,
                    c.bar_number,
                ));
            }
            if let Some(ps) = prev_sig {
                transitions.push(MeterTransitionSummary {
                    at_bar: c.bar_number,
                    from_signature: ps.signature_label(),
                    to_signature: c.signature.signature_label(),
                    kind: classify_transition(ps, &c.signature),
                });
            }
            prev_bar = Some(c.bar_number);
            prev_sig = Some(&c.signature);
        }
        ContinuityReport {
            is_valid: errors.is_empty(),
            segment_count: changes.len(),
            has_pickup: pickup.is_some(),
            transitions,
            errors,
        }
    }

    pub fn new(
        ppqn: u32,
        changes: Vec<TimeSignatureChange>,
        pickup: Option<PickupBarSpec>,
    ) -> MeterResult<Self> {
        let rep = Self::validate_continuity(ppqn, &changes, pickup);
        if let Some(err) = rep.errors.into_iter().next() {
            return Err(err);
        }
        let mut segments = Vec::with_capacity(changes.len());
        let mut cursor = pickup.map_or(0, |p| p.pickup_ticks);
        for (idx, c) in changes.iter().enumerate() {
            let unit_beat_ticks = c.signature.unit_beat_ticks(ppqn)?;
            let bar_ticks = c.signature.bar_ticks(ppqn)?;
            let end_bar_exclusive = changes.get(idx + 1).map(|n| n.bar_number);
            let end_tick_exclusive = match end_bar_exclusive {
                Some(nb) => Some(add_u64(
                    cursor,
                    mul_u64(
                        u64::from(nb.saturating_sub(c.bar_number)),
                        bar_ticks,
                        "区段跨度",
                    )?,
                    "区段结束刻度",
                )?),
                None => None,
            };
            segments.push(ResolvedMeterSegment {
                segment_index: idx,
                start_bar: c.bar_number,
                end_bar_exclusive,
                start_tick: cursor,
                end_tick_exclusive,
                bar_ticks,
                unit_beat_ticks,
                signature: c.signature.clone(),
            });
            if let Some(end) = end_tick_exclusive {
                cursor = end;
            }
        }
        Ok(Self {
            ppqn,
            pickup,
            segments,
        })
    }

    pub fn single_meter(
        ppqn: u32,
        signature: CompoundTimeSignature,
        pickup: Option<PickupBarSpec>,
    ) -> MeterResult<Self> {
        Self::new(
            ppqn,
            vec![TimeSignatureChange {
                bar_number: 1,
                signature,
            }],
            pickup,
        )
    }

    pub fn pickup_ticks(&self) -> u64 {
        self.pickup.map_or(0, |p| p.pickup_ticks)
    }

    pub fn segments(&self) -> &[ResolvedMeterSegment] {
        &self.segments
    }

    pub fn segment_for_bar(&self, bar: u32) -> MeterResult<&ResolvedMeterSegment> {
        if bar == 0 {
            return self
                .pickup
                .map(|_| &self.segments[0])
                .ok_or(CompoundMeterGridError::PickupNotConfigured);
        }
        let pos = self.segments.partition_point(|s| s.start_bar <= bar);
        if pos == 0 {
            Err(CompoundMeterGridError::BarOutOfRange(bar))
        } else {
            Ok(&self.segments[pos - 1])
        }
    }

    pub fn segment_for_tick(&self, tick: u64) -> &ResolvedMeterSegment {
        if tick < self.pickup_ticks() {
            return &self.segments[0];
        }
        let pos = self.segments.partition_point(|s| s.start_tick <= tick);
        &self.segments[pos.saturating_sub(1)]
    }

    pub fn bar_start_tick(&self, bar: u32) -> MeterResult<u64> {
        if bar == 0 {
            return self
                .pickup
                .map(|_| 0)
                .ok_or(CompoundMeterGridError::PickupNotConfigured);
        }
        let seg = self.segment_for_bar(bar)?;
        let delta = mul_u64(
            u64::from(bar.saturating_sub(seg.start_bar)),
            seg.bar_ticks,
            "小节起始偏移",
        )?;
        add_u64(seg.start_tick, delta, "小节起始刻度")
    }

    pub fn bar_end_tick(&self, bar: u32) -> MeterResult<u64> {
        if bar == 0 {
            return self
                .pickup
                .map(|p| p.pickup_ticks)
                .ok_or(CompoundMeterGridError::PickupNotConfigured);
        }
        add_u64(
            self.bar_start_tick(bar)?,
            self.segment_for_bar(bar)?.bar_ticks,
            "小节结束刻度",
        )
    }

    pub fn bar_beat_to_tick(&self, bar: u32, beat_index: u16, sub_tick: u64) -> MeterResult<u64> {
        let seg = self.segment_for_bar(bar)?;
        let count = seg.signature.numerator();
        if beat_index >= count {
            return Err(CompoundMeterGridError::BeatOutOfRange(
                bar, beat_index, count,
            ));
        }
        if sub_tick >= seg.unit_beat_ticks {
            return Err(CompoundMeterGridError::SubTickOutOfRange(
                bar,
                beat_index,
                sub_tick,
                seg.unit_beat_ticks,
            ));
        }
        let v_tick = add_u64(
            mul_u64(u64::from(beat_index), seg.unit_beat_ticks, "拍刻度")?,
            sub_tick,
            "子刻度",
        )?;
        if bar == 0 {
            let p = self
                .pickup
                .ok_or(CompoundMeterGridError::PickupNotConfigured)?;
            let leading = p.leading_silent_ticks(&seg.signature, self.ppqn)?;
            let actual = v_tick.checked_sub(leading).ok_or(
                CompoundMeterGridError::PickupPositionOutOfRange(v_tick, p.pickup_ticks),
            )?;
            if actual >= p.pickup_ticks {
                return Err(CompoundMeterGridError::PickupPositionOutOfRange(
                    actual,
                    p.pickup_ticks,
                ));
            }
            return Ok(actual);
        }
        add_u64(self.bar_start_tick(bar)?, v_tick, "小节拍绝对刻度")
    }

    pub fn tick_to_bar_beat(&self, tick: u64) -> MeterResult<BarBeatTick> {
        let (bar, in_bar, seg, is_pickup) = if let Some(p) = self.pickup
            && tick < p.pickup_ticks
        {
            let seg = &self.segments[0];
            let leading = p.leading_silent_ticks(&seg.signature, self.ppqn)?;
            (
                0_u32,
                add_u64(tick, leading, "不完全小节虚拟刻度")?,
                seg,
                true,
            )
        } else {
            let seg = self.segment_for_tick(tick);
            let rel = tick.saturating_sub(seg.start_tick);
            let off = u32::try_from(rel / seg.bar_ticks).map_err(|_| ovf("小节偏移号"))?;
            let bar = seg.start_bar.checked_add(off).ok_or(ovf("绝对小节号"))?;
            (bar, rel % seg.bar_ticks, seg, false)
        };
        let beat_index = u16::try_from(in_bar / seg.unit_beat_ticks).map_err(|_| ovf("拍索引"))?;
        let sub_tick = in_bar % seg.unit_beat_ticks;
        let (group_index, beat_in_group) = seg.signature.grouping().locate_beat(beat_index).ok_or(
            CompoundMeterGridError::BeatOutOfRange(bar, beat_index, seg.signature.numerator()),
        )?;
        let accent = seg
            .signature
            .grouping()
            .accent_at(beat_index)
            .map_or(AccentLevel::Weak, |l| l);
        Ok(BarBeatTick {
            bar,
            beat_index,
            group_index,
            beat_in_group,
            sub_tick,
            accent,
            is_pickup,
        })
    }

    pub fn barline_ticks_in_range(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> MeterResult<Vec<BarlineAnchor>> {
        validate_range(start_tick, end_tick)?;
        let mut anchors = Vec::new();
        if start_tick == end_tick {
            return Ok(anchors);
        }
        if let Some(p) = self.pickup
            && start_tick == 0
        {
            anchors.push(BarlineAnchor {
                bar_number: 0,
                tick: 0,
                bar_ticks: p.pickup_ticks,
                is_pickup: true,
                is_signature_change: false,
                signature: self.segments[0].signature.clone(),
            });
        }
        for seg in &self.segments {
            if seg.start_tick >= end_tick {
                break;
            }
            if seg.end_tick_exclusive.is_some_and(|e| e <= start_tick) {
                continue;
            }
            let rel = start_tick
                .max(seg.start_tick)
                .saturating_sub(seg.start_tick);
            let mut off = if rel == 0 {
                0
            } else {
                rel.div_ceil(seg.bar_ticks)
            };
            loop {
                let tick = add_u64(
                    seg.start_tick,
                    mul_u64(off, seg.bar_ticks, "小节线步进")?,
                    "小节线刻度",
                )?;
                if tick >= end_tick || seg.end_tick_exclusive.is_some_and(|e| tick >= e) {
                    break;
                }
                let bar_number = seg
                    .start_bar
                    .checked_add(u32::try_from(off).map_err(|_| ovf("小节号"))?)
                    .ok_or(ovf("累加小节号"))?;
                anchors.push(BarlineAnchor {
                    bar_number,
                    tick,
                    bar_ticks: seg.bar_ticks,
                    is_pickup: false,
                    is_signature_change: bar_number == seg.start_bar,
                    signature: seg.signature.clone(),
                });
                off = add_u64(off, 1, "递增小节计数")?;
            }
        }
        Ok(anchors)
    }

    pub fn generate_grid_lines(
        &self,
        start_tick: u64,
        end_tick: u64,
        res: GridResolution,
    ) -> MeterResult<Vec<GridLine>> {
        validate_range(start_tick, end_tick)?;
        if let GridResolution::SubdivideUnitBeat(d) = res {
            validate_subdivision(d)?;
        }
        if start_tick == end_tick {
            return Ok(Vec::new());
        }
        let mut lines = BTreeMap::new();
        let mut bar = self.tick_to_bar_beat(start_tick)?.bar;
        let last_bar = self.tick_to_bar_beat(end_tick.saturating_sub(1))?.bar;
        loop {
            self.collect_bar_grid_lines(bar, start_tick, end_tick, res, &mut lines)?;
            if bar >= last_bar {
                break;
            }
            bar = bar.checked_add(1).ok_or(ovf("推进网格小节号"))?;
        }
        Ok(lines.into_values().collect())
    }

    pub fn snap_tick(
        &self,
        tick: u64,
        res: GridResolution,
        mode: SnapMode,
    ) -> MeterResult<SnapResult> {
        if let GridResolution::SubdivideUnitBeat(d) = res {
            validate_subdivision(d)?;
        }
        if let SnapMode::Magnetic(0) = mode {
            return Err(CompoundMeterGridError::InvalidMagneticThreshold(0));
        }
        let pos = self.tick_to_bar_beat(tick)?;
        let seg = self.segment_for_bar(pos.bar)?;
        let start = if pos.bar <= 1 {
            0
        } else {
            self.bar_start_tick(pos.bar.saturating_sub(1))?
        };
        let end = self
            .bar_end_tick(pos.bar.saturating_add(1))
            .map_or_else(
                |_| tick.saturating_add(seg.bar_ticks.saturating_mul(2)),
                |v| v,
            )
            .saturating_add(1);
        let mut cands = self.generate_grid_lines(start, end, res)?;
        if let SnapMode::AccentFiltered(min_a, _) = mode {
            cands.retain(|l| l.kind != GridLineKind::Subdivision && l.accent >= min_a);
        }
        let dir = match mode {
            SnapMode::Nearest | SnapMode::Magnetic(_) => BasicSnapDirection::Nearest,
            SnapMode::Floor => BasicSnapDirection::Floor,
            SnapMode::Ceil => BasicSnapDirection::Ceil,
            SnapMode::AccentFiltered(_, d) => d,
        };
        let no_snap = SnapResult {
            original_tick: tick,
            snapped_tick: tick,
            delta_ticks: 0,
            did_snap: false,
            matched_line: None,
        };
        match (mode, select_grid_candidate(&cands, tick, dir)) {
            (SnapMode::Magnetic(max_d), Some(l)) if tick.abs_diff(l.tick) > max_d => Ok(no_snap),
            (_, Some(l)) => Ok(SnapResult {
                original_tick: tick,
                snapped_tick: l.tick,
                delta_ticks: signed_tick_delta(tick, l.tick)?,
                did_snap: true,
                matched_line: Some(l),
            }),
            (_, None) => Ok(no_snap),
        }
    }

    pub fn build_metronome_pulse_table(
        &self,
        start_tick: u64,
        end_tick: u64,
        mode: MetronomePulseMode,
        profile: &MetronomeAccentProfile,
    ) -> MeterResult<MetronomePulseTable> {
        validate_range(start_tick, end_tick)?;
        profile.validate()?;
        let res = match mode {
            MetronomePulseMode::EveryUnitBeat => GridResolution::MeterUnitBeat,
            MetronomePulseMode::GroupHeadsOnly => GridResolution::BeatGroup,
            MetronomePulseMode::UnitBeatWithSubdivision(d) => {
                validate_subdivision(d)?;
                GridResolution::SubdivideUnitBeat(d)
            }
        };
        let lines = self.generate_grid_lines(start_tick, end_tick, res)?;
        let mut pulses = Vec::with_capacity(lines.len());
        let mut accent_counts = BTreeMap::new();
        let mut bar_pulse_counts = BTreeMap::new();
        for l in lines {
            if l.is_pickup && !profile.include_pickup {
                continue;
            }
            let is_sub = l.kind == GridLineKind::Subdivision;
            let seg = self.segment_for_bar(l.bar)?;
            let (grp, in_grp) = seg
                .signature
                .grouping()
                .locate_beat(l.beat_index)
                .map_or((l.group_index, 0), |v| v);
            let pulse = MetronomePulse {
                tick: l.tick,
                bar: l.bar,
                beat_index: l.beat_index,
                group_index: grp,
                beat_in_group: in_grp,
                subdivision_index: l.subdivision_index,
                accent: l.accent,
                is_subdivision: is_sub,
                is_pickup: l.is_pickup,
                tone: profile.tone_for(l.accent, is_sub),
                gate_ticks: profile.gate_ticks.min(seg.unit_beat_ticks.max(1)),
            };
            *accent_counts.entry(pulse.accent).or_insert(0) += 1;
            *bar_pulse_counts.entry(pulse.bar).or_insert(0) += 1;
            pulses.push(pulse);
        }
        Ok(MetronomePulseTable {
            start_tick,
            end_tick,
            pulses,
            accent_counts,
            bar_pulse_counts,
        })
    }

    fn collect_bar_grid_lines(
        &self,
        bar: u32,
        r_start: u64,
        r_end: u64,
        res: GridResolution,
        out: &mut BTreeMap<u64, GridLine>,
    ) -> MeterResult<()> {
        let seg = self.segment_for_bar(bar)?;
        let is_pickup = bar == 0;
        let (b_start, b_end, leading) = if is_pickup {
            let p = self
                .pickup
                .ok_or(CompoundMeterGridError::PickupNotConfigured)?;
            (
                0_u64,
                p.pickup_ticks,
                p.leading_silent_ticks(&seg.signature, self.ppqn)?,
            )
        } else {
            let s = self.bar_start_tick(bar)?;
            (s, add_u64(s, seg.bar_ticks, "小节结束刻度")?, 0_u64)
        };
        let mut emit = |tick: u64,
                        beat_index: u16,
                        group_index: usize,
                        sub: u16,
                        accent: AccentLevel,
                        kind: GridLineKind| {
            if tick >= r_start && tick < r_end && tick >= b_start && tick < b_end {
                let replace = out
                    .get(&tick)
                    .is_none_or(|e| grid_kind_priority(kind) > grid_kind_priority(e.kind));
                if replace {
                    out.insert(
                        tick,
                        GridLine {
                            tick,
                            bar,
                            beat_index,
                            group_index,
                            subdivision_index: sub,
                            accent,
                            kind,
                            is_pickup,
                        },
                    );
                }
            }
        };
        if is_pickup {
            let p0 = self.tick_to_bar_beat(0)?;
            emit(
                0,
                p0.beat_index,
                p0.group_index,
                0,
                p0.accent,
                GridLineKind::PickupBoundary,
            );
        } else {
            let a0 = seg
                .signature
                .grouping()
                .accent_at(0)
                .map_or(AccentLevel::Primary, |l| l);
            emit(b_start, 0, 0, 0, a0, GridLineKind::Barline);
        }
        let g = seg.signature.grouping();
        match res {
            GridResolution::BeatGroup => {
                for (gi, &bs) in g.group_starts().iter().enumerate() {
                    let v = mul_u64(u64::from(bs), seg.unit_beat_ticks, "拍组偏移")?;
                    if let Some(t) = map_virtual_to_actual_tick(b_start, v, leading, is_pickup)? {
                        let acc = g.accent_at(bs).map_or(AccentLevel::Secondary, |l| l);
                        emit(t, bs, gi, 0, acc, beat_line_kind(is_pickup, bs, 0));
                    }
                }
            }
            GridResolution::MeterUnitBeat | GridResolution::SubdivideUnitBeat(_) => {
                let div = match res {
                    GridResolution::SubdivideUnitBeat(d) => d,
                    _ => 1,
                };
                for bi in 0..seg.signature.numerator() {
                    let bv = mul_u64(u64::from(bi), seg.unit_beat_ticks, "单位拍偏移")?;
                    let (gi, ig) = g.locate_beat(bi).map_or((0, 0), |v| v);
                    let ba = g.accent_at(bi).map_or(AccentLevel::Weak, |l| l);
                    for si in 0..div {
                        let v = add_u64(
                            bv,
                            seg.unit_beat_ticks.saturating_mul(u64::from(si)) / u64::from(div),
                            "细分偏移",
                        )?;
                        if let Some(t) = map_virtual_to_actual_tick(b_start, v, leading, is_pickup)?
                        {
                            let (acc, kind) = if si == 0 {
                                (ba, beat_line_kind(is_pickup, bi, ig))
                            } else {
                                (AccentLevel::Weak, GridLineKind::Subdivision)
                            };
                            emit(t, bi, gi, si, acc, kind);
                        }
                    }
                }
            }
            GridResolution::Bar => {}
        }
        Ok(())
    }
}

fn ovf(ctx: &'static str) -> CompoundMeterGridError {
    CompoundMeterGridError::ArithmeticOverflow(ctx)
}

fn add_u64(a: u64, b: u64, ctx: &'static str) -> MeterResult<u64> {
    a.checked_add(b).ok_or(ovf(ctx))
}

fn mul_u64(a: u64, b: u64, ctx: &'static str) -> MeterResult<u64> {
    a.checked_mul(b).ok_or(ovf(ctx))
}

fn validate_ppqn(ppqn: u32) -> MeterResult<()> {
    if (MIN_PPQN..=MAX_PPQN).contains(&ppqn) {
        Ok(())
    } else {
        Err(CompoundMeterGridError::InvalidPpqn(ppqn))
    }
}

fn validate_numerator(n: u16) -> MeterResult<()> {
    if (1..=MAX_NUMERATOR).contains(&n) {
        Ok(())
    } else {
        Err(CompoundMeterGridError::InvalidNumerator(n))
    }
}

fn validate_denominator(d: u16) -> MeterResult<()> {
    match d {
        1 | 2 | 4 | 8 | 16 | 32 => Ok(()),
        _ => Err(CompoundMeterGridError::InvalidDenominator(d)),
    }
}

fn validate_range(s: u64, e: u64) -> MeterResult<()> {
    if s > e {
        Err(CompoundMeterGridError::InvalidRange(s, e))
    } else {
        Ok(())
    }
}

fn validate_subdivision(d: u16) -> MeterResult<()> {
    if (1..=MAX_SUBDIVISION_DIVISOR).contains(&d) {
        Ok(())
    } else {
        Err(CompoundMeterGridError::InvalidSubdivision(d))
    }
}

fn derive_default_accents(groups: &[u16], total_beats: usize) -> Vec<AccentLevel> {
    let mut out = Vec::with_capacity(total_beats);
    for (gi, &len) in groups.iter().enumerate() {
        for off in 0..len {
            out.push(match (gi, off) {
                (0, 0) => AccentLevel::Primary,
                (_, 0) => AccentLevel::Secondary,
                _ => AccentLevel::Weak,
            });
        }
    }
    out
}

fn default_groups_for_meter(n: u16, d: u16) -> Vec<u16> {
    if d >= 8 && n >= 6 && n.is_multiple_of(3) {
        return vec![3; usize::from(n / 3)];
    }
    match (n, d) {
        (5, 8 | 4 | 16) => vec![2, 3],
        (7, 8 | 4 | 16) => vec![2, 2, 3],
        (11, 8 | 16) => vec![3, 3, 3, 2],
        (4, _) => vec![2, 2],
        (1..=3, _) => vec![n],
        _ => {
            let (mut rem, mut out) = (n, Vec::new());
            while rem > 4 {
                out.push(3);
                rem = rem.saturating_sub(3);
            }
            if rem == 4 {
                out.extend_from_slice(&[2, 2]);
            } else if rem > 0 {
                out.push(rem);
            }
            out
        }
    }
}

fn classify_transition(from: &CompoundTimeSignature, to: &CompoundTimeSignature) -> TransitionKind {
    if from.numerator() == to.numerator() && from.denominator() == to.denominator() {
        TransitionKind::GroupingRebarOnly
    } else if from.denominator() == to.denominator() {
        TransitionKind::SameDenominator
    } else if u32::from(to.denominator()) == u32::from(from.denominator()).saturating_mul(2) {
        TransitionKind::DenominatorDoubled
    } else if u32::from(from.denominator()) == u32::from(to.denominator()).saturating_mul(2) {
        TransitionKind::DenominatorHalved
    } else {
        TransitionKind::MetricModulation
    }
}

fn beat_line_kind(is_pickup: bool, beat_idx: u16, beat_in_group: u16) -> GridLineKind {
    if !is_pickup && beat_idx == 0 {
        GridLineKind::Barline
    } else if beat_in_group == 0 {
        GridLineKind::GroupStart
    } else {
        GridLineKind::UnitBeat
    }
}

fn grid_kind_priority(kind: GridLineKind) -> u8 {
    match kind {
        GridLineKind::Barline | GridLineKind::PickupBoundary => 4,
        GridLineKind::GroupStart => 3,
        GridLineKind::UnitBeat => 2,
        GridLineKind::Subdivision => 1,
    }
}

fn map_virtual_to_actual_tick(
    bar_start: u64,
    v_off: u64,
    leading: u64,
    is_pickup: bool,
) -> MeterResult<Option<u64>> {
    if is_pickup {
        return Ok(v_off.checked_sub(leading));
    }
    Ok(Some(add_u64(bar_start, v_off, "映射绝对刻度")?))
}

fn select_grid_candidate(
    cands: &[GridLine],
    tick: u64,
    dir: BasicSnapDirection,
) -> Option<GridLine> {
    if cands.is_empty() {
        return None;
    }
    let idx = cands.partition_point(|l| l.tick < tick);
    let exact = cands.get(idx).copied().filter(|l| l.tick == tick);
    match dir {
        BasicSnapDirection::Ceil => cands.get(idx).copied().or_else(|| cands.last().copied()),
        BasicSnapDirection::Floor => exact.or_else(|| {
            idx.checked_sub(1)
                .and_then(|i| cands.get(i).copied())
                .or_else(|| cands.first().copied())
        }),
        BasicSnapDirection::Nearest => exact.or_else(|| {
            match (
                idx.checked_sub(1).and_then(|i| cands.get(i).copied()),
                cands.get(idx).copied(),
            ) {
                (Some(p), Some(n)) => Some(
                    if tick.saturating_sub(p.tick) <= n.tick.saturating_sub(tick) {
                        p
                    } else {
                        n
                    },
                ),
                (Some(p), None) => Some(p),
                (None, Some(n)) => Some(n),
                (None, None) => None,
            }
        }),
    }
}

fn signed_tick_delta(from: u64, to: u64) -> MeterResult<i64> {
    if to >= from {
        i64::try_from(to.saturating_sub(from)).map_err(|_| ovf("正向偏移"))
    } else {
        i64::try_from(from.saturating_sub(to))
            .map_err(|_| ovf("负向偏移"))?
            .checked_neg()
            .ok_or(ovf("取反偏移"))
    }
}

#[cfg(test)]
mod tests;
