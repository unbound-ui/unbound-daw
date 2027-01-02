use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PartExtractionLayoutError {
    EmptyScoreTitle,
    EmptyPartIdentifier,
    MissingSourceStaff(String, u32),
    EmptyMeasureStream(u32),
    InvalidMeasureOrder(u32, u32, u32),
    MeasureSpanMismatch(String, usize, usize, u32),
    InvalidParameter(String, String),
    UnfeasibleLayout(String, usize),
}

fn bad_param(s: &str, r: &str) -> PartExtractionLayoutError {
    PartExtractionLayoutError::InvalidParameter(s.into(), r.into())
}

fn no_layout(s: &str, n: usize) -> PartExtractionLayoutError {
    PartExtractionLayoutError::UnfeasibleLayout(s.into(), n)
}

fn fin_in(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && (lo..=hi).contains(&v)
}

fn fin_ge(v: f64, lo: f64) -> bool {
    v.is_finite() && v >= lo
}

fn flag(cond: bool, weight: f64) -> f64 {
    if cond { weight } else { 0.0 }
}

fn is_section_barline(k: BarlineKind) -> bool {
    use BarlineKind as B;
    matches!(k, B::Double | B::Final | B::RepeatEnd | B::RepeatBoth)
}

impl fmt::Display for PartExtractionLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScoreTitle => write!(f, "总谱标题不能为空"),
            Self::EmptyPartIdentifier => write!(f, "分谱标识与名称不能为空"),
            Self::MissingSourceStaff(p, s) => write!(f, "分谱 {} 引用的源谱表 {} 不存在", p, s),
            Self::EmptyMeasureStream(s) => write!(f, "谱表 {} 的小节序列为空", s),
            Self::InvalidMeasureOrder(s, p, c) => {
                write!(f, "谱表 {} 小节号未递增：前 {}，后 {}", s, p, c)
            }
            Self::MeasureSpanMismatch(p, e, a, s) => {
                write!(
                    f,
                    "分谱 {} 合并谱表 {} 小节数不匹配：期望 {}，实际 {}",
                    p, s, e, a
                )
            }
            Self::InvalidParameter(sec, r) => write!(f, "{}参数非法：{}", sec, r),
            Self::UnfeasibleLayout(st, n) => write!(f, "{}阶段无法为 {} 个单元求得可行方案", st, n),
        }
    }
}

impl std::error::Error for PartExtractionLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentFamily {
    Strings,
    Woodwinds,
    Brass,
    Percussion,
    Keyboard,
    Vocal,
    Plucked,
    Continuo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Treble8vb,
    Treble8va,
    PercussionNeutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FiguredBassRetentionPolicy {
    Exclude,
    ContinuoOnly,
    PreserveAll,
    PreserveWithRealizationCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DivisiMode {
    Unison,
    DivisiA2,
    DivisiA3,
    GliAltri,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    Single,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultirestBreakReason {
    None,
    RehearsalMark,
    DoubleBarline,
    RepeatBoundary,
    KeySignatureChange,
    TimeSignatureChange,
    TempoChange,
    FermataOnRest,
    DivisiTransition,
    FiguredBassPresence,
    SpanCapacityCap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultirestGlyphStyle {
    ModernHBar,
    ClassicalChurchRest,
    HybridThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PageSide {
    VersoLeft,
    RectoRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TurnWindowQuality {
    SpreadNoTurn,
    IdealMultirestTurn,
    ComfortableRestTurn,
    MarginalRestTurn,
    ForcedMidPlayTurn,
    EndOfScore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoltiSubitoFlag {
    None,
    QuickTurnAdvisory,
    VoltiSubitoUrgent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionSpec {
    pub semitones: i8,
    pub diatonic_steps: i8,
    pub key_fifths_delta: i8,
    pub prefer_enharmonic_flats: bool,
}

impl TranspositionSpec {
    fn of(s: i8, d: i8, k: i8) -> Self {
        Self {
            semitones: s,
            diatonic_steps: d,
            key_fifths_delta: k,
            prefer_enharmonic_flats: false,
        }
    }
    pub fn concert_pitch() -> Self {
        Self::of(0, 0, 0)
    }
    pub fn b_flat_instrument() -> Self {
        Self::of(2, 1, 2)
    }
    pub fn f_horn() -> Self {
        Self::of(7, 4, 1)
    }
    pub fn e_flat_alto_sax() -> Self {
        Self::of(9, 5, 3)
    }

    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        if self.semitones.abs() > 24
            || self.diatonic_steps.abs() > 14
            || self.key_fifths_delta.abs() > 7
        {
            return Err(bad_param("移调规范", "半音、音级或调号偏移越界"));
        }
        Ok(())
    }

    pub fn transpose_key_fifths(&self, sounding_fifths: i8) -> i8 {
        let mut r = i16::from(sounding_fifths) + i16::from(self.key_fifths_delta);
        while r > 7 {
            r -= 12;
        }
        while r < -7 {
            r += 12;
        }
        match (r, self.prefer_enharmonic_flats) {
            (7, true) => -5,
            (-7, false) => 5,
            (6, true) => -6,
            _ => r as i8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassToken {
    pub beat_offset_ticks: u32,
    pub intervals: Vec<u8>,
    pub accidentals_code: String,
    pub continuation_line: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MeasureMarkers {
    pub rehearsal_mark: Option<String>,
    pub has_fermata: bool,
    pub has_tempo_change: bool,
    pub has_key_change: bool,
    pub has_time_change: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureContent {
    pub measure_number: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_fifths: i8,
    pub tempo_bpm: f64,
    pub barline_start: BarlineKind,
    pub barline_end: BarlineKind,
    pub markers: MeasureMarkers,
    pub active_note_count: u16,
    pub trailing_rest_beats: f64,
    pub leading_rest_beats: f64,
    pub divisi_voice_count: u8,
    pub figured_bass_tokens: Vec<FiguredBassToken>,
    pub musical_complexity: f64,
}

impl MeasureContent {
    pub fn rest_measure(n: u32, num: u8, den: u8, key_fifths: i8, tempo_bpm: f64) -> Self {
        let beats = f64::from(num);
        Self {
            measure_number: n,
            time_sig_num: num,
            time_sig_den: den,
            key_fifths,
            tempo_bpm,
            barline_start: BarlineKind::Single,
            barline_end: BarlineKind::Single,
            markers: MeasureMarkers::default(),
            active_note_count: 0,
            trailing_rest_beats: beats,
            leading_rest_beats: beats,
            divisi_voice_count: 1,
            figured_bass_tokens: Vec::new(),
            musical_complexity: 0.0,
        }
    }

    pub fn active_measure(
        n: u32,
        num: u8,
        den: u8,
        key: i8,
        bpm: f64,
        notes: u16,
        cplx: f64,
    ) -> Self {
        let mut m = Self::rest_measure(n, num, den, key, bpm);
        m.active_note_count = notes;
        m.trailing_rest_beats = 0.0;
        m.leading_rest_beats = 0.0;
        m.musical_complexity = cplx;
        m
    }

    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        let ok = self.time_sig_num > 0
            && matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32)
            && self.key_fifths.abs() <= 7
            && fin_in(self.tempo_bpm, 16.0, 420.0)
            && fin_ge(self.trailing_rest_beats, 0.0)
            && fin_ge(self.leading_rest_beats, 0.0)
            && fin_ge(self.musical_complexity, 0.0);
        if !ok {
            return Err(bad_param(
                &format!("第 {} 小节", self.measure_number),
                "拍号、调号、速度或休止指标非法",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FullScoreInput {
    pub score_title: String,
    pub movement_index: u16,
    pub default_tempo_bpm: f64,
    pub staff_names: BTreeMap<u32, String>,
    pub measures_by_staff: BTreeMap<u32, Vec<MeasureContent>>,
}

impl FullScoreInput {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        if self.score_title.trim().is_empty() {
            return Err(PartExtractionLayoutError::EmptyScoreTitle);
        }
        if !fin_in(self.default_tempo_bpm, 16.0, 420.0) {
            return Err(bad_param("总谱速度", "默认速度须在 16 至 420 拍每分钟之间"));
        }
        for (&sid, ms) in &self.measures_by_staff {
            if ms.is_empty() {
                return Err(PartExtractionLayoutError::EmptyMeasureStream(sid));
            }
            let mut prev = None;
            for m in ms {
                m.validate()?;
                if let Some(p) = prev
                    && m.measure_number <= p
                {
                    return Err(PartExtractionLayoutError::InvalidMeasureOrder(
                        sid,
                        p,
                        m.measure_number,
                    ));
                }
                prev = Some(m.measure_number);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartExtractionRule {
    pub part_id: String,
    pub display_name: String,
    pub family: InstrumentFamily,
    pub source_staves: Vec<u32>,
    pub target_clef: ClefKind,
    pub transposition: TranspositionSpec,
    pub allow_divisi_split: bool,
    pub divisi_split_threshold: u8,
    pub figured_bass_policy: FiguredBassRetentionPolicy,
    pub include_tempo_markings: bool,
    pub include_rehearsal_marks: bool,
}

impl PartExtractionRule {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        if self.part_id.trim().is_empty() || self.display_name.trim().is_empty() {
            return Err(PartExtractionLayoutError::EmptyPartIdentifier);
        }
        if self.source_staves.is_empty() {
            return Err(bad_param("分谱提取规则", "源谱表列表不能为空"));
        }
        self.transposition.validate()?;
        if !(2..=6).contains(&self.divisi_split_threshold) {
            return Err(bad_param("分奏拆分", "阈值必须在 2 至 6 之间"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedPartMeasure {
    pub measure_number: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub written_key_fifths: i8,
    pub tempo_bpm: f64,
    pub barline_start: BarlineKind,
    pub barline_end: BarlineKind,
    pub markers: MeasureMarkers,
    pub active_note_count: u16,
    pub divisi_mode: DivisiMode,
    pub requires_split_staff: bool,
    pub needs_realization_cue: bool,
    pub retained_figured_bass: Vec<FiguredBassToken>,
    pub musical_complexity: f64,
    pub duration_ms: f64,
    pub trailing_rest_ms: f64,
    pub leading_rest_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedPartSummary {
    pub part_id: String,
    pub display_name: String,
    pub total_measures: usize,
    pub active_measures: usize,
    pub rest_measures: usize,
    pub divisi_split_measures: usize,
    pub retained_figured_bass_measures: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedPartData {
    pub rule: PartExtractionRule,
    pub measures: Vec<ExtractedPartMeasure>,
    pub summary: ExtractedPartSummary,
}

fn merge_barlines(a: BarlineKind, b: BarlineKind) -> BarlineKind {
    use BarlineKind as B;
    let rank = |k| match k {
        B::Single => 0u8,
        B::Double => 1,
        B::RepeatStart | B::RepeatEnd => 2,
        B::RepeatBoth => 3,
        B::Final => 4,
    };
    match (a, b) {
        (B::RepeatStart, B::RepeatEnd) | (B::RepeatEnd, B::RepeatStart) => B::RepeatBoth,
        _ if rank(b) > rank(a) => b,
        _ => a,
    }
}

pub fn extract_part_measures(
    score: &FullScoreInput,
    rule: &PartExtractionRule,
) -> Result<ExtractedPartData, PartExtractionLayoutError> {
    score.validate()?;
    rule.validate()?;

    use PartExtractionLayoutError as E;
    let mut slices = Vec::with_capacity(rule.source_staves.len());
    for &sid in &rule.source_staves {
        let Some(ms) = score.measures_by_staff.get(&sid) else {
            return Err(E::MissingSourceStaff(rule.part_id.clone(), sid));
        };
        slices.push((sid, ms.as_slice()));
    }
    let expected = slices[0].1.len();
    for &(sid, sl) in &slices[1..] {
        if sl.len() != expected {
            return Err(E::MeasureSpanMismatch(
                rule.part_id.clone(),
                expected,
                sl.len(),
                sid,
            ));
        }
    }

    use FiguredBassRetentionPolicy as P;
    use InstrumentFamily as F;
    let (keep_fb, fb_cue) = match rule.figured_bass_policy {
        P::Exclude => (false, false),
        P::ContinuoOnly => (
            matches!(rule.family, F::Continuo | F::Keyboard | F::Plucked),
            false,
        ),
        P::PreserveAll => (true, false),
        P::PreserveWithRealizationCue => (true, true),
    };

    let mut extracted = Vec::with_capacity(expected);
    let (mut active_n, mut rest_n, mut split_n, mut fb_n) = (0, 0, 0, 0);
    let mut prev_key = None::<i8>;

    for idx in 0..expected {
        let pri = &slices[0].1[idx];
        let (mut notes, mut max_div) = (0u16, 0u8);
        let (mut bs, mut be) = (pri.barline_start, pri.barline_end);
        let mut mk = MeasureMarkers::default();
        let (mut trail, mut lead) = (pri.trailing_rest_beats, pri.leading_rest_beats);
        let (mut cplx, mut fb) = (0.0f64, Vec::new());

        for &(_, sl) in &slices {
            let m = &sl[idx];
            notes = notes.saturating_add(m.active_note_count);
            max_div = max_div.max(m.divisi_voice_count);
            bs = merge_barlines(bs, m.barline_start);
            be = merge_barlines(be, m.barline_end);
            if rule.include_rehearsal_marks && mk.rehearsal_mark.is_none() {
                mk.rehearsal_mark = m.markers.rehearsal_mark.clone();
            }
            mk.has_fermata |= m.markers.has_fermata;
            mk.has_tempo_change |= rule.include_tempo_markings && m.markers.has_tempo_change;
            mk.has_key_change |= m.markers.has_key_change;
            mk.has_time_change |= m.markers.has_time_change;
            trail = trail.min(m.trailing_rest_beats);
            lead = lead.min(m.leading_rest_beats);
            cplx += m.musical_complexity;
            if keep_fb {
                fb.extend(m.figured_bass_tokens.iter().cloned());
            }
        }
        if slices.len() > 1 {
            max_div = max_div.max(slices.len().min(255) as u8);
            cplx *= 1.0 + 0.15 * ((slices.len() - 1) as f64);
        }

        let wkey = rule.transposition.transpose_key_fifths(pri.key_fifths);
        if prev_key.is_some_and(|p| p != wkey) {
            mk.has_key_change = true;
        }
        prev_key = Some(wkey);

        let divisi_mode = match max_div {
            0..=1 => DivisiMode::Unison,
            2 => DivisiMode::DivisiA2,
            3 => DivisiMode::DivisiA3,
            _ => DivisiMode::GliAltri,
        };
        let split = rule.allow_divisi_split && max_div >= rule.divisi_split_threshold;
        split_n += usize::from(split);
        active_n += usize::from(notes > 0);
        rest_n += usize::from(notes == 0);
        fb_n += usize::from(!fb.is_empty());

        let cap = f64::from(pri.time_sig_num);
        let mpb = (4.0 / f64::from(pri.time_sig_den)) * (60_000.0 / pri.tempo_bpm);
        let dur = cap * mpb;
        let rms = |b: f64| {
            if notes == 0 {
                dur
            } else {
                b.clamp(0.0, cap) * mpb
            }
        };

        extracted.push(ExtractedPartMeasure {
            measure_number: pri.measure_number,
            time_sig_num: pri.time_sig_num,
            time_sig_den: pri.time_sig_den,
            written_key_fifths: wkey,
            tempo_bpm: pri.tempo_bpm,
            barline_start: bs,
            barline_end: be,
            markers: mk,
            active_note_count: notes,
            divisi_mode,
            requires_split_staff: split,
            needs_realization_cue: fb_cue && !fb.is_empty(),
            retained_figured_bass: fb,
            musical_complexity: cplx,
            duration_ms: dur,
            trailing_rest_ms: rms(trail),
            leading_rest_ms: rms(lead),
        });
    }

    Ok(ExtractedPartData {
        rule: rule.clone(),
        measures: extracted,
        summary: ExtractedPartSummary {
            part_id: rule.part_id.clone(),
            display_name: rule.display_name.clone(),
            total_measures: expected,
            active_measures: active_n,
            rest_measures: rest_n,
            divisi_split_measures: split_n,
            retained_figured_bass_measures: fb_n,
        },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultirestConfig {
    pub enabled: bool,
    pub min_rest_bars: usize,
    pub max_rest_bars_per_span: usize,
    pub break_at_structural_boundaries: bool,
    pub break_at_meter_key_tempo: bool,
    pub break_at_figured_bass: bool,
    pub glyph_style: MultirestGlyphStyle,
    pub church_rest_max_bars: usize,
    pub base_hbar_width_sp: f64,
    pub per_bar_log_width_sp: f64,
    pub max_hbar_width_sp: f64,
    pub show_bar_range_label: bool,
}

impl Default for MultirestConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_rest_bars: 2,
            max_rest_bars_per_span: 32,
            break_at_structural_boundaries: true,
            break_at_meter_key_tempo: true,
            break_at_figured_bass: true,
            glyph_style: MultirestGlyphStyle::ModernHBar,
            church_rest_max_bars: 8,
            base_hbar_width_sp: 10.0,
            per_bar_log_width_sp: 3.5,
            max_hbar_width_sp: 26.0,
            show_bar_range_label: true,
        }
    }
}

impl MultirestConfig {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        let ok = self.min_rest_bars >= 2
            && self.max_rest_bars_per_span >= self.min_rest_bars
            && self.base_hbar_width_sp.is_finite()
            && self.base_hbar_width_sp > 0.0
            && fin_ge(self.per_bar_log_width_sp, 0.0)
            && fin_ge(self.max_hbar_width_sp, self.base_hbar_width_sp);
        if !ok {
            return Err(bad_param("多小节休止", "小节阈值或横杠宽度参数非法"));
        }
        Ok(())
    }

    pub fn compute_hbar_width_sp(&self, bar_count: usize) -> f64 {
        let extra = ((bar_count.max(1) as f64).ln()) * self.per_bar_log_width_sp;
        (self.base_hbar_width_sp + extra).min(self.max_hbar_width_sp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChurchRestBreakdown {
    pub longa_four_bar_count: usize,
    pub breve_two_bar_count: usize,
    pub whole_one_bar_count: usize,
}

pub fn decompose_church_rest(bar_count: usize) -> ChurchRestBreakdown {
    let r = bar_count % 4;
    ChurchRestBreakdown {
        longa_four_bar_count: bar_count / 4,
        breve_two_bar_count: r / 2,
        whole_one_bar_count: r % 2,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutUnitKind {
    SingleMeasure {
        requires_split_staff: bool,
        figured_bass_count: usize,
    },
    MultirestBlock {
        glyph_style: MultirestGlyphStyle,
        church_breakdown: Option<ChurchRestBreakdown>,
        bar_range_label: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutUnit {
    pub start_measure: u32,
    pub end_measure: u32,
    pub measure_count: usize,
    pub kind: LayoutUnitKind,
    pub nominal_width_sp: f64,
    pub rehearsal_mark: Option<String>,
    pub total_duration_ms: f64,
    pub trailing_rest_ms: f64,
    pub leading_rest_ms: f64,
    pub is_full_rest: bool,
    pub barline_end: BarlineKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueConfig {
    pub enabled: bool,
    pub trigger_min_rest_bars: usize,
    pub cue_lead_in_bars: usize,
    pub min_source_notes_per_bar: u16,
}

impl Default for CueConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            trigger_min_rest_bars: 8,
            cue_lead_in_bars: 2,
            min_source_notes_per_bar: 2,
        }
    }
}

impl CueConfig {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        if self.enabled
            && (self.trigger_min_rest_bars < 4
                || self.cue_lead_in_bars == 0
                || self.cue_lead_in_bars >= self.trigger_min_rest_bars)
        {
            return Err(bad_param(
                "提示声部",
                "触发休止小节数不得小于 4 且引导小节数须合法",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueInjectionPlan {
    pub start_measure: u32,
    pub end_measure: u32,
    pub source_staff_id: u32,
    pub source_staff_name: String,
    pub preceding_rest_bars: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultirestLayoutResult {
    pub units: Vec<LayoutUnit>,
    pub multirest_block_count: usize,
    pub collapsed_measure_count: usize,
    pub break_reason_histogram: BTreeMap<MultirestBreakReason, usize>,
    pub cue_plans: Vec<CueInjectionPlan>,
}

fn cannot_enter_mr(
    m: &ExtractedPartMeasure,
    cfg: &MultirestConfig,
) -> Option<MultirestBreakReason> {
    use MultirestBreakReason as R;
    if m.active_note_count > 0 {
        Some(R::None)
    } else if cfg.break_at_structural_boundaries && m.markers.has_fermata {
        Some(R::FermataOnRest)
    } else if cfg.break_at_figured_bass && !m.retained_figured_bass.is_empty() {
        Some(R::FiguredBassPresence)
    } else {
        None
    }
}

fn boundary_breaks_mr(
    p: &ExtractedPartMeasure,
    c: &ExtractedPartMeasure,
    cfg: &MultirestConfig,
) -> MultirestBreakReason {
    use BarlineKind as B;
    use MultirestBreakReason as R;
    if cfg.break_at_structural_boundaries {
        let rep = matches!(p.barline_end, B::RepeatEnd | B::RepeatBoth)
            || matches!(c.barline_start, B::RepeatStart | B::RepeatBoth);
        if c.markers.rehearsal_mark.is_some() {
            return R::RehearsalMark;
        }
        if rep {
            return R::RepeatBoundary;
        }
        if matches!(p.barline_end, B::Double | B::Final) {
            return R::DoubleBarline;
        }
        if c.divisi_mode != p.divisi_mode {
            return R::DivisiTransition;
        }
    }
    if cfg.break_at_meter_key_tempo {
        let meter = c.markers.has_time_change
            || (c.time_sig_num, c.time_sig_den) != (p.time_sig_num, p.time_sig_den);
        if meter {
            return R::TimeSignatureChange;
        }
        if c.markers.has_key_change || c.written_key_fifths != p.written_key_fifths {
            return R::KeySignatureChange;
        }
        if c.markers.has_tempo_change || (c.tempo_bpm - p.tempo_bpm).abs() > 0.01 {
            return R::TempoChange;
        }
    }
    R::None
}

fn make_single_unit(m: &ExtractedPartMeasure) -> LayoutUnit {
    let base = if m.active_note_count == 0 {
        7.5
    } else {
        8.5 + f64::from(m.active_note_count).sqrt() * 2.2 + m.musical_complexity * 1.8
    };
    let fb_n = m.retained_figured_bass.len();
    let extras = flag(m.markers.has_key_change, 2.5)
        + flag(m.markers.has_time_change, 2.0)
        + flag(fb_n > 0, 1.5 + (fb_n as f64) * 0.4)
        + flag(m.requires_split_staff, 1.8);
    LayoutUnit {
        start_measure: m.measure_number,
        end_measure: m.measure_number,
        measure_count: 1,
        kind: LayoutUnitKind::SingleMeasure {
            requires_split_staff: m.requires_split_staff,
            figured_bass_count: fb_n,
        },
        nominal_width_sp: (base + extras).clamp(6.5, 42.0),
        rehearsal_mark: m.markers.rehearsal_mark.clone(),
        total_duration_ms: m.duration_ms,
        trailing_rest_ms: m.trailing_rest_ms,
        leading_rest_ms: m.leading_rest_ms,
        is_full_rest: m.active_note_count == 0,
        barline_end: m.barline_end,
    }
}

fn make_multirest_unit(sl: &[ExtractedPartMeasure], cfg: &MultirestConfig) -> LayoutUnit {
    use MultirestGlyphStyle as G;
    let (first, last, n) = (&sl[0], &sl[sl.len() - 1], sl.len());
    let style = match cfg.glyph_style {
        G::HybridThreshold if n <= cfg.church_rest_max_bars => G::ClassicalChurchRest,
        G::HybridThreshold => G::ModernHBar,
        other => other,
    };
    let dur: f64 = sl.iter().map(|m| m.duration_ms).sum();
    LayoutUnit {
        start_measure: first.measure_number,
        end_measure: last.measure_number,
        measure_count: n,
        kind: LayoutUnitKind::MultirestBlock {
            glyph_style: style,
            church_breakdown: (style == G::ClassicalChurchRest).then(|| decompose_church_rest(n)),
            bar_range_label: cfg
                .show_bar_range_label
                .then(|| format!("{}-{}", first.measure_number, last.measure_number)),
        },
        nominal_width_sp: cfg.compute_hbar_width_sp(n),
        rehearsal_mark: first.markers.rehearsal_mark.clone(),
        total_duration_ms: dur,
        trailing_rest_ms: dur,
        leading_rest_ms: dur,
        is_full_rest: true,
        barline_end: last.barline_end,
    }
}

fn find_best_cue(
    score: &FullScoreInput,
    excl: &BTreeSet<u32>,
    s: usize,
    e: usize,
    min_per_bar: u16,
) -> Option<(u32, String, u32)> {
    let min_tot = u32::from(min_per_bar) * (e.saturating_sub(s) as u32);
    let mut best: Option<(u32, String, u32)> = None;
    for (&sid, ms) in &score.measures_by_staff {
        if excl.contains(&sid) || e > ms.len() || s >= e {
            continue;
        }
        let tot: u32 = ms[s..e]
            .iter()
            .map(|m| u32::from(m.active_note_count))
            .sum();
        if tot >= min_tot && best.as_ref().is_none_or(|(_, _, n)| tot > *n) {
            let name = score
                .staff_names
                .get(&sid)
                .map_or_else(|| format!("声部 {}", sid), String::clone);
            best = Some((sid, name, tot));
        }
    }
    best
}

pub fn build_multirest_layout(
    part: &ExtractedPartData,
    score_for_cues: Option<&FullScoreInput>,
    cfg: &MultirestConfig,
    cue_cfg: &CueConfig,
) -> Result<MultirestLayoutResult, PartExtractionLayoutError> {
    use MultirestBreakReason as R;
    cfg.validate()?;
    cue_cfg.validate()?;

    let ms = &part.measures;
    let (mut units, mut hist, mut cues) = (Vec::new(), BTreeMap::new(), Vec::new());
    let (mut blocks, mut collapsed) = (0usize, 0usize);
    let excl: BTreeSet<u32> = part.rule.source_staves.iter().copied().collect();
    let rec = |h: &mut BTreeMap<R, usize>, r: R| {
        if r != R::None {
            *h.entry(r).or_insert(0) += 1;
        }
    };

    if !cfg.enabled {
        units.extend(ms.iter().map(make_single_unit));
        return Ok(MultirestLayoutResult {
            units,
            multirest_block_count: 0,
            collapsed_measure_count: 0,
            break_reason_histogram: hist,
            cue_plans: cues,
        });
    }

    let mut i = 0;
    while i < ms.len() {
        if let Some(r) = cannot_enter_mr(&ms[i], cfg) {
            rec(&mut hist, r);
            units.push(make_single_unit(&ms[i]));
            i += 1;
            continue;
        }
        let rs = i;
        let rb = if rs > 0 {
            boundary_breaks_mr(&ms[rs - 1], &ms[rs], cfg)
        } else {
            R::None
        };
        rec(&mut hist, rb);

        let (mut re, mut ra) = (rs + 1, R::None);
        while re < ms.len() {
            if let Some(r) = cannot_enter_mr(&ms[re], cfg) {
                ra = r;
                break;
            }
            let r = boundary_breaks_mr(&ms[re - 1], &ms[re], cfg);
            if r != R::None {
                ra = r;
                break;
            }
            re += 1;
        }
        rec(&mut hist, ra);

        let (mut eff_end, mut planned) = (re, None);
        if cue_cfg.enabled
            && (re - rs) >= cue_cfg.trigger_min_rest_bars
            && re < ms.len()
            && ms[re].active_note_count > 0
            && let Some(sc) = score_for_cues
        {
            let cs = re - cue_cfg.cue_lead_in_bars;
            if let Some((sid, sname, _)) =
                find_best_cue(sc, &excl, cs, re, cue_cfg.min_source_notes_per_bar)
            {
                eff_end = cs;
                planned = Some(CueInjectionPlan {
                    start_measure: ms[cs].measure_number,
                    end_measure: ms[re - 1].measure_number,
                    source_staff_id: sid,
                    source_staff_name: sname,
                    preceding_rest_bars: cs - rs,
                });
            }
        }

        let mut cur = rs;
        while cur < eff_end {
            let rem = eff_end - cur;
            if rem < cfg.min_rest_bars {
                units.extend(ms[cur..eff_end].iter().map(make_single_unit));
                break;
            }
            let clen = if rem <= cfg.max_rest_bars_per_span {
                rem
            } else if rem - cfg.max_rest_bars_per_span < cfg.min_rest_bars {
                rem / 2
            } else {
                cfg.max_rest_bars_per_span
            };
            let cend = cur + clen;
            if cend < eff_end {
                rec(&mut hist, R::SpanCapacityCap);
            }
            units.push(make_multirest_unit(&ms[cur..cend], cfg));
            blocks += 1;
            collapsed += clen;
            cur = cend;
        }
        if let Some(cue) = planned {
            units.extend(ms[eff_end..re].iter().map(make_single_unit));
            cues.push(cue);
        }
        i = re;
    }

    Ok(MultirestLayoutResult {
        units,
        multirest_block_count: blocks,
        collapsed_measure_count: collapsed,
        break_reason_histogram: hist,
        cue_plans: cues,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemLayoutConfig {
    pub usable_system_width_sp: f64,
    pub first_system_indent_sp: f64,
    pub min_fill_ratio: f64,
    pub max_compression_ratio: f64,
    pub max_stretch_ratio: f64,
    pub max_units_per_system: usize,
}

impl Default for SystemLayoutConfig {
    fn default() -> Self {
        Self {
            usable_system_width_sp: 120.0,
            first_system_indent_sp: 12.0,
            min_fill_ratio: 0.62,
            max_compression_ratio: 0.78,
            max_stretch_ratio: 1.55,
            max_units_per_system: 12,
        }
    }
}

impl SystemLayoutConfig {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        let ok = fin_ge(self.usable_system_width_sp, 30.0)
            && fin_ge(self.first_system_indent_sp, 0.0)
            && self.first_system_indent_sp < self.usable_system_width_sp * 0.5
            && fin_in(self.min_fill_ratio, 0.1, 1.0)
            && fin_in(self.max_compression_ratio, 0.3, 1.0)
            && fin_ge(self.max_stretch_ratio, 1.0)
            && self.max_units_per_system > 0;
        if !ok {
            return Err(bad_param("谱行布局", "宽度、缩进、缩放比或单元数上限非法"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemLine {
    pub start_measure: u32,
    pub end_measure: u32,
    pub fill_ratio: f64,
    pub estimated_height_sp: f64,
    pub trailing_rest_ms: f64,
    pub leading_rest_ms: f64,
    pub ends_with_multirest: bool,
    pub ends_with_double_bar: bool,
}

fn system_line_cost(
    units: &[LayoutUnit],
    s: usize,
    e: usize,
    first: bool,
    last: bool,
    cfg: &SystemLayoutConfig,
) -> Option<f64> {
    if e <= s || e - s > cfg.max_units_per_system {
        return None;
    }
    let tw = cfg.usable_system_width_sp - flag(first, cfg.first_system_indent_sp);
    let (mut nom, mut min_w, mut max_w) = (0.0, 0.0, 0.0);
    for u in &units[s..e] {
        let is_mr = matches!(u.kind, LayoutUnitKind::MultirestBlock { .. });
        let w = u.nominal_width_sp;
        nom += w;
        min_w += if is_mr {
            (w * 0.85).max(8.0)
        } else {
            (w * 0.78).max(5.5)
        };
        max_w += w * if is_mr { 1.65 } else { 1.45 };
    }
    let comp = tw / nom.max(1.0);
    if e - s > 1 && (min_w > tw || comp < cfg.max_compression_ratio) {
        return None;
    }
    let fill = nom / tw;
    let mut cost = if last {
        if fill < 0.35 {
            18.0 + (0.35 - fill).powi(2) * 60.0
        } else if fill > 1.0 {
            (fill - 1.0).powi(2) * 120.0
        } else {
            (1.0 - fill) * 4.0
        }
    } else {
        let stretch_pen = 45.0 + (comp - cfg.max_stretch_ratio).powi(2) * 90.0;
        let under_pen = 30.0 + (cfg.min_fill_ratio - fill).powi(2) * 110.0;
        (1.0 - fill).powi(2) * 28.0
            + flag(comp > cfg.max_stretch_ratio && max_w < tw, stretch_pen)
            + flag(fill < cfg.min_fill_ratio, under_pen)
    };
    let lu = &units[e - 1];
    cost -= flag(units[s].rehearsal_mark.is_some(), 3.5)
        + flag(is_section_barline(lu.barline_end), 2.5)
        + flag(!last && lu.is_full_rest, 1.2);
    Some(cost.max(0.1))
}

fn edge_rest_ms<'a>(iter: impl Iterator<Item = &'a LayoutUnit>, trailing: bool) -> f64 {
    let mut acc = 0.0;
    for u in iter {
        if !u.is_full_rest {
            return acc
                + if trailing {
                    u.trailing_rest_ms
                } else {
                    u.leading_rest_ms
                };
        }
        acc += u.total_duration_ms;
    }
    acc
}

pub fn solve_system_breaks(
    units: &[LayoutUnit],
    cfg: &SystemLayoutConfig,
) -> Result<Vec<SystemLine>, PartExtractionLayoutError> {
    cfg.validate()?;
    let n = units.len();
    if n == 0 {
        return Err(no_layout("谱行折行", 0));
    }
    let (mut dp, mut prev) = (vec![f64::INFINITY; n + 1], vec![usize::MAX; n + 1]);
    dp[0] = 0.0;
    for e in 1..=n {
        for s in e.saturating_sub(cfg.max_units_per_system)..e {
            if dp[s].is_finite()
                && let Some(step) = system_line_cost(units, s, e, s == 0, e == n, cfg)
                && dp[s] + step < dp[e]
            {
                dp[e] = dp[s] + step;
                prev[e] = s;
            }
        }
    }
    if !dp[n].is_finite() {
        return Err(no_layout("谱行折行", n));
    }
    let (mut spans, mut cur) = (Vec::new(), n);
    while cur > 0 {
        let s = prev[cur];
        if s == usize::MAX || s >= cur {
            return Err(no_layout("谱行折行", n));
        }
        spans.push((s, cur));
        cur = s;
    }
    spans.reverse();

    Ok(spans.iter().enumerate().map(|(i, &(s, e))| {
        let sl = &units[s..e];
        let tw = cfg.usable_system_width_sp - flag(i == 0, cfg.first_system_indent_sp);
        let div = sl.iter().any(|u| matches!(u.kind, LayoutUnitKind::SingleMeasure { requires_split_staff: true, .. }));
        let fb = sl.iter().any(|u| matches!(u.kind, LayoutUnitKind::SingleMeasure { figured_bass_count, .. } if figured_bass_count > 0));
        let lu = &sl[sl.len() - 1];
        SystemLine {
            start_measure: sl[0].start_measure,
            end_measure: lu.end_measure,
            fill_ratio: sl.iter().map(|u| u.nominal_width_sp).sum::<f64>() / tw,
            estimated_height_sp: 9.0 + flag(div, 8.5) + flag(fb, 3.0) + flag(sl[0].rehearsal_mark.is_some(), 1.5),
            trailing_rest_ms: edge_rest_ms(sl.iter().rev(), true),
            leading_rest_ms: edge_rest_ms(sl.iter(), false),
            ends_with_multirest: matches!(lu.kind, LayoutUnitKind::MultirestBlock { .. }),
            ends_with_double_bar: is_section_barline(lu.barline_end),
        }
    }).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageTurnConfig {
    pub first_page_side: PageSide,
    pub usable_page_height_sp: f64,
    pub first_page_header_height_sp: f64,
    pub system_gap_sp: f64,
    pub min_systems_per_page: usize,
    pub max_systems_per_page: usize,
    pub ideal_turn_window_ms: f64,
    pub min_comfortable_turn_ms: f64,
    pub marginal_turn_window_ms: f64,
}

impl Default for PageTurnConfig {
    fn default() -> Self {
        Self {
            first_page_side: PageSide::RectoRight,
            usable_page_height_sp: 138.0,
            first_page_header_height_sp: 22.0,
            system_gap_sp: 4.5,
            min_systems_per_page: 4,
            max_systems_per_page: 10,
            ideal_turn_window_ms: 3200.0,
            min_comfortable_turn_ms: 1800.0,
            marginal_turn_window_ms: 850.0,
        }
    }
}

impl PageTurnConfig {
    pub fn validate(&self) -> Result<(), PartExtractionLayoutError> {
        let ok = fin_ge(self.usable_page_height_sp, 30.0)
            && fin_ge(self.first_page_header_height_sp, 0.0)
            && self.first_page_header_height_sp < self.usable_page_height_sp * 0.6
            && fin_ge(self.system_gap_sp, 0.0)
            && self.min_systems_per_page > 0
            && self.max_systems_per_page >= self.min_systems_per_page
            && self.marginal_turn_window_ms.is_finite()
            && self.marginal_turn_window_ms > 0.0
            && fin_ge(self.min_comfortable_turn_ms, self.marginal_turn_window_ms)
            && fin_ge(self.ideal_turn_window_ms, self.min_comfortable_turn_ms);
        if !ok {
            return Err(bad_param(
                "翻页分页",
                "页面尺寸、谱行上限或翻页时间窗口阈值非法",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PagePlan {
    pub page_number: usize,
    pub side: PageSide,
    pub system_count: usize,
    pub start_measure: u32,
    pub end_measure: u32,
    pub vertical_fill_ratio: f64,
    pub turn_gap_ms: f64,
    pub turn_quality: TurnWindowQuality,
    pub volti_subito: VoltiSubitoFlag,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnOptimizationReport {
    pub pages: Vec<PagePlan>,
    pub total_recto_turns: usize,
    pub ideal_turns: usize,
    pub comfortable_turns: usize,
    pub marginal_turns: usize,
    pub forced_mid_play_turns: usize,
    pub average_recto_gap_ms: f64,
}

pub fn evaluate_turn_window(
    gap_ms: f64,
    mr: bool,
    cfg: &PageTurnConfig,
) -> (TurnWindowQuality, VoltiSubitoFlag) {
    use TurnWindowQuality as Q;
    use VoltiSubitoFlag as V;
    if (mr && gap_ms >= cfg.min_comfortable_turn_ms) || gap_ms >= cfg.ideal_turn_window_ms {
        (Q::IdealMultirestTurn, V::None)
    } else if gap_ms >= cfg.min_comfortable_turn_ms {
        (Q::ComfortableRestTurn, V::None)
    } else if gap_ms >= cfg.marginal_turn_window_ms {
        (Q::MarginalRestTurn, V::QuickTurnAdvisory)
    } else {
        (Q::ForcedMidPlayTurn, V::VoltiSubitoUrgent)
    }
}

fn page_h(systems: &[SystemLine], s: usize, e: usize, gap: f64) -> f64 {
    let n = e.saturating_sub(s);
    if n == 0 {
        0.0
    } else {
        systems[s..e]
            .iter()
            .map(|x| x.estimated_height_sp)
            .sum::<f64>()
            + gap * ((n - 1) as f64)
    }
}

pub fn optimize_page_turns(
    systems: &[SystemLine],
    cfg: &PageTurnConfig,
) -> Result<TurnOptimizationReport, PartExtractionLayoutError> {
    use TurnWindowQuality as Q;
    use VoltiSubitoFlag as V;
    cfg.validate()?;
    let m = systems.len();
    if m == 0 {
        return Err(no_layout("翻页分页", 0));
    }

    let gaps: Vec<f64> = (0..m)
        .map(|i| {
            systems[i].trailing_rest_ms + systems.get(i + 1).map_or(0.0, |x| x.leading_rest_ms)
        })
        .collect();
    let avail =
        |first: bool| cfg.usable_page_height_sp - flag(first, cfg.first_page_header_height_sp);
    let (mut dp, mut prev) = (
        vec![[f64::INFINITY; 2]; m + 1],
        vec![[(usize::MAX, 0usize); 2]; m + 1],
    );
    dp[0][usize::from(cfg.first_page_side == PageSide::RectoRight)] = 0.0;

    for s in 0..m {
        let ah = avail(s == 0);
        for p in 0..2 {
            if !dp[s][p].is_finite() {
                continue;
            }
            for e in (s + 1)..=(s + cfg.max_systems_per_page).min(m) {
                let (cnt, last) = (e - s, e == m);
                let uh = page_h(systems, s, e, cfg.system_gap_sp);
                if cnt > 1 && uh > ah * 1.02 {
                    break;
                }
                if !last
                    && cnt < cfg.min_systems_per_page
                    && m >= cfg.min_systems_per_page
                    && (m - e) >= cfg.min_systems_per_page
                {
                    continue;
                }
                let fill = (uh / ah.max(1.0)).clamp(0.0, 1.2);
                let mut sc = if last {
                    if cnt == 1 && m > 2 {
                        40.0
                    } else if fill < 0.35 {
                        (0.35 - fill) * 33.0
                    } else {
                        0.0
                    }
                } else {
                    (0.84 - fill).powi(2) * 22.0
                        + ((cfg.min_systems_per_page.saturating_sub(cnt)) as f64) * 14.0
                };
                if !last {
                    let ls = &systems[e - 1];
                    if p == 1 {
                        let g = gaps[e - 1];
                        let pen = match evaluate_turn_window(g, ls.ends_with_multirest, cfg).0 {
                            Q::IdealMultirestTurn => -9.0 - flag(ls.ends_with_multirest, 9.0),
                            Q::ComfortableRestTurn => 2.0,
                            Q::MarginalRestTurn => 35.0,
                            Q::ForcedMidPlayTurn => {
                                let r = (1.0 - (g / cfg.marginal_turn_window_ms).clamp(0.0, 1.0))
                                    .max(0.0);
                                120.0 * (0.7 + 0.3 * r)
                            }
                            Q::SpreadNoTurn | Q::EndOfScore => 0.0,
                        };
                        sc += pen - flag(ls.ends_with_double_bar, 4.0);
                    } else {
                        sc -= flag(ls.ends_with_double_bar, 1.5);
                    }
                }
                let (np, tot) = (1 - p, dp[s][p] + sc + 10.0);
                if tot < dp[e][np] {
                    dp[e][np] = tot;
                    prev[e][np] = (s, p);
                }
            }
        }
    }

    let best_p = usize::from(dp[m][1] < dp[m][0]);
    if !dp[m][best_p].is_finite() {
        return Err(no_layout("翻页分页", m));
    }
    let (mut spans, mut cur, mut cp) = (Vec::new(), m, best_p);
    while cur > 0 {
        let (ps, pp) = prev[cur][cp];
        if ps == usize::MAX || ps >= cur {
            return Err(no_layout("翻页分页", m));
        }
        spans.push((ps, cur, pp));
        cur = ps;
        cp = pp;
    }
    spans.reverse();

    let mut pages = Vec::with_capacity(spans.len());
    let (mut recto, mut ideal, mut comf, mut marg, mut forced, mut gsum) = (0, 0, 0, 0, 0, 0.0);

    for (idx, &(s, e, sp)) in spans.iter().enumerate() {
        let side = if sp == 1 {
            PageSide::RectoRight
        } else {
            PageSide::VersoLeft
        };
        let gap = gaps[e - 1];
        let (tq, vs) = if idx + 1 == spans.len() {
            (Q::EndOfScore, V::None)
        } else if side == PageSide::VersoLeft {
            (Q::SpreadNoTurn, V::None)
        } else {
            recto += 1;
            gsum += gap;
            let (q, v) = evaluate_turn_window(gap, systems[e - 1].ends_with_multirest, cfg);
            match q {
                Q::IdealMultirestTurn => ideal += 1,
                Q::ComfortableRestTurn => comf += 1,
                Q::MarginalRestTurn => marg += 1,
                Q::ForcedMidPlayTurn => forced += 1,
                Q::SpreadNoTurn | Q::EndOfScore => {}
            }
            (q, v)
        };
        let vfill = page_h(systems, s, e, cfg.system_gap_sp) / avail(idx == 0).max(1.0);
        pages.push(PagePlan {
            page_number: idx + 1,
            side,
            system_count: e - s,
            start_measure: systems[s].start_measure,
            end_measure: systems[e - 1].end_measure,
            vertical_fill_ratio: vfill,
            turn_gap_ms: gap,
            turn_quality: tq,
            volti_subito: vs,
        });
    }

    Ok(TurnOptimizationReport {
        pages,
        total_recto_turns: recto,
        ideal_turns: ideal,
        comfortable_turns: comf,
        marginal_turns: marg,
        forced_mid_play_turns: forced,
        average_recto_gap_ms: if recto > 0 {
            gsum / (recto as f64)
        } else {
            0.0
        },
    })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartLayoutPipelineConfig {
    pub multirest: MultirestConfig,
    pub cue: CueConfig,
    pub system: SystemLayoutConfig,
    pub page_turn: PageTurnConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutAuditMetrics {
    pub total_measures: usize,
    pub total_layout_units: usize,
    pub multirest_compression_ratio: f64,
    pub total_systems: usize,
    pub total_pages: usize,
    pub safe_turn_ratio: f64,
    pub overall_readability_score: f64,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartLayoutArtifact {
    pub extracted: ExtractedPartData,
    pub multirest: MultirestLayoutResult,
    pub systems: Vec<SystemLine>,
    pub pagination: TurnOptimizationReport,
    pub audit: LayoutAuditMetrics,
}

impl PartLayoutArtifact {
    pub fn summary_headline(&self) -> String {
        format!(
            "分谱 {}（{}）：{} 小节 -> {} 单元，{} 行，{} 页，评分 {:.1}",
            self.extracted.summary.part_id,
            self.extracted.summary.display_name,
            self.audit.total_measures,
            self.audit.total_layout_units,
            self.audit.total_systems,
            self.audit.total_pages,
            self.audit.overall_readability_score
        )
    }
}

pub fn audit_part_layout(
    ext: &ExtractedPartData,
    mr: &MultirestLayoutResult,
    sys: &[SystemLine],
    pg: &TurnOptimizationReport,
) -> LayoutAuditMetrics {
    let (tm, tu) = (ext.summary.total_measures, mr.units.len());
    let (ts, tp) = (sys.len(), pg.pages.len());
    let avg = |s: f64, n: usize, e: f64| if n > 0 { s / (n as f64) } else { e };
    let sys_fill = avg(sys.iter().map(|s| s.fill_ratio).sum(), ts, 0.0);
    let pg_fill = avg(
        pg.pages.iter().map(|p| p.vertical_fill_ratio).sum(),
        tp,
        0.0,
    );
    let safe_n = (pg.ideal_turns + pg.comfortable_turns) as f64;
    let safe = avg(safe_n, pg.total_recto_turns, 1.0);
    let orphan = tp > 1 && pg.pages.last().is_some_and(|p| p.system_count == 1);

    let mut warnings_zh = Vec::new();
    let forced = pg.forced_mid_play_turns;
    if forced > 0 {
        warnings_zh.push(format!(
            "存在 {} 处无空隙强制翻页，建议调整页边距或插入急翻提示",
            forced
        ));
    }
    if pg.marginal_turns > 0 {
        warnings_zh.push(format!(
            "存在 {} 处紧迫翻页窗口，建议核对相邻休止拍数",
            pg.marginal_turns
        ));
    }
    if orphan {
        warnings_zh.push("末页仅包含 1 个孤立谱行，建议微调缩进以回流页数".into());
    }
    let div_n = ext.summary.divisi_split_measures;
    if div_n > 0 {
        warnings_zh.push(format!("检测到 {} 个小节触发分奏双谱表拆分", div_n));
    }
    let score = 100.0
        - (forced as f64) * 16.0
        - (pg.marginal_turns as f64) * 5.0
        - (1.0 - sys_fill).abs() * 18.0
        - (0.82 - pg_fill).abs() * 15.0
        - flag(orphan, 8.0);
    let mr_ratio = if tm > 0 {
        1.0 - (tu as f64 / tm as f64)
    } else {
        0.0
    };

    LayoutAuditMetrics {
        total_measures: tm,
        total_layout_units: tu,
        multirest_compression_ratio: mr_ratio,
        total_systems: ts,
        total_pages: tp,
        safe_turn_ratio: safe,
        overall_readability_score: score.clamp(0.0, 100.0),
        warnings_zh,
    }
}

pub fn compile_part_layout_spec(
    score: &FullScoreInput,
    rule: &PartExtractionRule,
    cfg: &PartLayoutPipelineConfig,
) -> Result<PartLayoutArtifact, PartExtractionLayoutError> {
    let extracted = extract_part_measures(score, rule)?;
    let multirest = build_multirest_layout(&extracted, Some(score), &cfg.multirest, &cfg.cue)?;
    let systems = solve_system_breaks(&multirest.units, &cfg.system)?;
    let pagination = optimize_page_turns(&systems, &cfg.page_turn)?;
    let audit = audit_part_layout(&extracted, &multirest, &systems, &pagination);
    Ok(PartLayoutArtifact {
        extracted,
        multirest,
        systems,
        pagination,
        audit,
    })
}

pub fn compile_all_parts_layout_specs(
    score: &FullScoreInput,
    rules: &[PartExtractionRule],
    cfg: &PartLayoutPipelineConfig,
) -> Result<BTreeMap<String, PartLayoutArtifact>, PartExtractionLayoutError> {
    score.validate()?;
    let mut results = BTreeMap::new();
    for rule in rules {
        results.insert(
            rule.part_id.clone(),
            compile_part_layout_spec(score, rule, cfg)?,
        );
    }
    Ok(results)
}

#[cfg(test)]
mod tests;
