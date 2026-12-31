use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const SCORE_PPQ: u64 = 960;
pub const MIN_ZOOM_SCALE: f32 = 0.6;
pub const MAX_ZOOM_SCALE: f32 = 2.5;
pub const DEFAULT_GRAND_STAFF_SPLIT_PITCH: u8 = 60;
pub const DEFAULT_HYSTERESIS_SEMITONES: u8 = 3;
pub const NOTATION_STUDIO_EXTENSION_KEY: &str = "notation_studio_v1";
pub const MAX_PAGINATION_CACHE_ENTRIES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreViewMode {
    StaffOnly,
    JianpuOnly,
    DualSync,
}

impl ScoreViewMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StaffOnly => "纯五线谱",
            Self::JianpuOnly => "纯简谱",
            Self::DualSync => "五线谱与简谱双视图",
        }
    }

    pub const fn shows_staff(self) -> bool {
        matches!(self, Self::StaffOnly | Self::DualSync)
    }

    pub const fn shows_jianpu(self) -> bool {
        matches!(self, Self::JianpuOnly | Self::DualSync)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JianpuDoMode {
    MovableDo,
    FixedDo,
}

impl JianpuDoMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MovableDo => "首调唱名法",
            Self::FixedDo => "固定调唱名法",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreScaleMode {
    Major,
    Minor,
}

impl ScoreScaleMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreJianpuBridgeError {
    InvalidMidiPitch(u8),
    InvalidKeyFifths(i8),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidMeasureCount(usize),
    InvalidMeasuresPerPage(usize),
    InvalidTransposition(i8),
}

impl fmt::Display for ScoreJianpuBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiPitch(pitch) => write!(f, "音高编号超出有效范围：{pitch}"),
            Self::InvalidKeyFifths(fifths) => write!(f, "调号升降号数量超出范围：{fifths}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号设置无效：{numerator}/{denominator}"),
            Self::InvalidMeasureCount(count) => write!(f, "小节数量无效：{count}"),
            Self::InvalidMeasuresPerPage(count) => write!(f, "每页小节数无效：{count}"),
            Self::InvalidTransposition(semitones) => write!(f, "移调半音数超出范围：{semitones}"),
        }
    }
}

impl Error for ScoreJianpuBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScoreKeySignature {
    pub fifths: i8,
    pub mode: ScoreScaleMode,
}

impl ScoreKeySignature {
    pub fn new(fifths: i8, mode: ScoreScaleMode) -> Result<Self, ScoreJianpuBridgeError> {
        if !(-7..=7).contains(&fifths) {
            return Err(ScoreJianpuBridgeError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub const fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: ScoreScaleMode::Major,
        }
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let major_pc = (i16::from(self.fifths) * 7).rem_euclid(12);
        match self.mode {
            ScoreScaleMode::Major => major_pc as u8,
            ScoreScaleMode::Minor => (major_pc + 9).rem_euclid(12) as u8,
        }
    }

    pub fn tonic_name_zh(self) -> &'static str {
        match (self.mode, self.fifths) {
            (ScoreScaleMode::Major, -7) => "降C",
            (ScoreScaleMode::Major, -6) => "降G",
            (ScoreScaleMode::Major, -5) => "降D",
            (ScoreScaleMode::Major, -4) => "降A",
            (ScoreScaleMode::Major, -3) => "降E",
            (ScoreScaleMode::Major, -2) => "降B",
            (ScoreScaleMode::Major, -1) => "F",
            (ScoreScaleMode::Major, 0) => "C",
            (ScoreScaleMode::Major, 1) => "G",
            (ScoreScaleMode::Major, 2) => "D",
            (ScoreScaleMode::Major, 3) => "A",
            (ScoreScaleMode::Major, 4) => "E",
            (ScoreScaleMode::Major, 5) => "B",
            (ScoreScaleMode::Major, 6) => "升F",
            (ScoreScaleMode::Major, 7) => "升C",
            (ScoreScaleMode::Minor, -7) => "降a",
            (ScoreScaleMode::Minor, -6) => "降e",
            (ScoreScaleMode::Minor, -5) => "降b",
            (ScoreScaleMode::Minor, -4) => "f",
            (ScoreScaleMode::Minor, -3) => "c",
            (ScoreScaleMode::Minor, -2) => "g",
            (ScoreScaleMode::Minor, -1) => "d",
            (ScoreScaleMode::Minor, 0) => "a",
            (ScoreScaleMode::Minor, 1) => "e",
            (ScoreScaleMode::Minor, 2) => "b",
            (ScoreScaleMode::Minor, 3) => "升f",
            (ScoreScaleMode::Minor, 4) => "升c",
            (ScoreScaleMode::Minor, 5) => "升g",
            (ScoreScaleMode::Minor, 6) => "升d",
            (ScoreScaleMode::Minor, 7) => "升a",
            _ => "C",
        }
    }

    pub fn label_zh(self) -> String {
        format!("{}{}", self.tonic_name_zh(), self.mode.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScoreTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl ScoreTimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, ScoreJianpuBridgeError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(ScoreJianpuBridgeError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub const fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub const fn ticks_per_beat(self) -> u64 {
        (SCORE_PPQ * 4) / (self.denominator as u64)
    }

    pub const fn ticks_per_measure(self) -> u64 {
        self.ticks_per_beat() * (self.numerator as u64)
    }

    pub fn label_zh(self) -> String {
        format!("{}/{}拍", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TranspositionProfile {
    ConcertC,
    Bb,
    Eb,
    F,
    Custom { semitones: i8, key_fifths_delta: i8 },
}

impl TranspositionProfile {
    pub fn custom(semitones: i8) -> Result<Self, ScoreJianpuBridgeError> {
        if !(-24..=24).contains(&semitones) {
            return Err(ScoreJianpuBridgeError::InvalidTransposition(semitones));
        }
        let raw_delta = (i16::from(semitones) * 7).rem_euclid(12);
        let key_fifths_delta = if raw_delta > 6 {
            raw_delta - 12
        } else {
            raw_delta
        } as i8;
        Ok(Self::Custom {
            semitones,
            key_fifths_delta,
        })
    }

    pub const fn written_minus_sounding_semitones(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::Bb => 2,
            Self::Eb => 9,
            Self::F => 7,
            Self::Custom { semitones, .. } => semitones,
        }
    }

    pub const fn key_fifths_delta(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::Bb => 2,
            Self::Eb => 3,
            Self::F => 1,
            Self::Custom {
                key_fifths_delta, ..
            } => key_fifths_delta,
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::ConcertC => "C调实音".to_string(),
            Self::Bb => "降B调移调".to_string(),
            Self::Eb => "降E调移调".to_string(),
            Self::F => "F调移调".to_string(),
            Self::Custom { semitones, .. } => {
                if semitones > 0 {
                    format!("自定义升{semitones}半音")
                } else if semitones < 0 {
                    format!("自定义降{}半音", semitones.unsigned_abs())
                } else {
                    "自定义原调".to_string()
                }
            }
        }
    }

    pub fn sounding_to_written(self, sounding_midi: u8) -> Result<u8, ScoreJianpuBridgeError> {
        if sounding_midi > 127 {
            return Err(ScoreJianpuBridgeError::InvalidMidiPitch(sounding_midi));
        }
        let written = i16::from(sounding_midi) + i16::from(self.written_minus_sounding_semitones());
        if !(0..=127).contains(&written) {
            return Err(ScoreJianpuBridgeError::InvalidMidiPitch(sounding_midi));
        }
        Ok(written as u8)
    }

    pub fn written_to_sounding(self, written_midi: u8) -> Result<u8, ScoreJianpuBridgeError> {
        if written_midi > 127 {
            return Err(ScoreJianpuBridgeError::InvalidMidiPitch(written_midi));
        }
        let sounding = i16::from(written_midi) - i16::from(self.written_minus_sounding_semitones());
        if !(0..=127).contains(&sounding) {
            return Err(ScoreJianpuBridgeError::InvalidMidiPitch(written_midi));
        }
        Ok(sounding as u8)
    }

    pub fn transpose_key_signature(self, concert_key: ScoreKeySignature) -> ScoreKeySignature {
        let mut fifths = i16::from(concert_key.fifths) + i16::from(self.key_fifths_delta());
        while fifths > 7 {
            fifths -= 12;
        }
        while fifths < -7 {
            fifths += 12;
        }
        ScoreKeySignature {
            fifths: fifths as i8,
            mode: concert_key.mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreLayoutMode {
    Scroll,
    Page,
}

impl ScoreLayoutMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Scroll => "连续卷轴",
            Self::Page => "分页排版",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScorePageSize {
    A4,
    Letter,
}

impl ScorePageSize {
    pub const fn dimensions_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::Letter => (215.9, 279.4),
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::A4 => "标准A4",
            Self::Letter => "信纸规格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreTemplateKind {
    StaffOnly,
    JianpuOnly,
    DualStaffJianpu,
    LeadSheetWithChords,
}

impl ScoreTemplateKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StaffOnly => "五线谱模板",
            Self::JianpuOnly => "简谱模板",
            Self::DualStaffJianpu => "五线简谱对照模板",
            Self::LeadSheetWithChords => "和弦功能谱模板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreExportScope {
    FullScore,
    SinglePart(u32),
}

impl ScoreExportScope {
    pub fn label_zh(self) -> String {
        match self {
            Self::FullScore => "总谱".to_string(),
            Self::SinglePart(part_id) => format!("分谱{part_id}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JianpuPitchToken {
    pub numeral: u8,
    pub accidental_semitone: i8,
    pub octave_dots: i8,
}

impl JianpuPitchToken {
    pub fn format_zh(self) -> String {
        let prefix = match self.accidental_semitone {
            1 => "升",
            -1 => "降",
            _ => "",
        };
        let octave_text = if self.octave_dots > 0 {
            format!("（高{}八度）", self.octave_dots)
        } else if self.octave_dots < 0 {
            format!("（低{}八度）", self.octave_dots.unsigned_abs())
        } else {
            String::new()
        };
        format!("{prefix}{}{octave_text}", self.numeral)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PaginationCacheKey {
    pub view_mode: ScoreViewMode,
    pub layout_mode: ScoreLayoutMode,
    pub page_size: ScorePageSize,
    pub template_kind: ScoreTemplateKind,
    pub measure_count: usize,
    pub measures_per_page: usize,
    pub zoom_percent: u16,
    pub transposition_semitones: i8,
    pub key_fifths: i8,
    pub key_mode: ScoreScaleMode,
    pub time_num: u8,
    pub time_den: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePageRange {
    pub page_index: usize,
    pub start_measure: usize,
    pub end_measure: usize,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaginationCacheEntry {
    pub key: PaginationCacheKey,
    pub revision: u64,
    pub total_pages: usize,
    pub pages: Vec<ScorePageRange>,
    pub estimated_width_mm: f32,
    pub estimated_height_mm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaginationCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub entry_count: usize,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackCursorSnapshot {
    pub playhead_tick: u64,
    pub measure_index: usize,
    pub beat_in_measure: u32,
    pub sub_beat_tick: u64,
    pub current_page: usize,
    pub total_pages: usize,
    pub scroll_progress_norm: f32,
    pub should_turn_page: bool,
    pub follow_playhead: bool,
    pub view_mode: ScoreViewMode,
    pub status_label_zh: String,
}

pub struct ScoreJianpuBridge {
    view_mode: ScoreViewMode,
    jianpu_mode: JianpuDoMode,
    transposition: TranspositionProfile,
    concert_key: ScoreKeySignature,
    time_signature: ScoreTimeSignature,
    layout_mode: ScoreLayoutMode,
    page_size: ScorePageSize,
    template_kind: ScoreTemplateKind,
    export_scope: ScoreExportScope,
    zoom_scale: f32,
    follow_playhead: bool,
    measure_count: usize,
    measures_per_page: usize,
    playhead_tick: u64,
    last_cursor_page: usize,
    revision: u64,
    cache_hits: u64,
    cache_misses: u64,
    pagination_cache: BTreeMap<PaginationCacheKey, PaginationCacheEntry>,
}

impl Default for ScoreJianpuBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ScoreJianpuBridge {
    pub fn new() -> Self {
        Self {
            view_mode: ScoreViewMode::DualSync,
            jianpu_mode: JianpuDoMode::MovableDo,
            transposition: TranspositionProfile::ConcertC,
            concert_key: ScoreKeySignature::c_major(),
            time_signature: ScoreTimeSignature::common_time(),
            layout_mode: ScoreLayoutMode::Page,
            page_size: ScorePageSize::A4,
            template_kind: ScoreTemplateKind::DualStaffJianpu,
            export_scope: ScoreExportScope::FullScore,
            zoom_scale: 1.0,
            follow_playhead: true,
            measure_count: 16,
            measures_per_page: 4,
            playhead_tick: 0,
            last_cursor_page: 0,
            revision: 1,
            cache_hits: 0,
            cache_misses: 0,
            pagination_cache: BTreeMap::new(),
        }
    }

    pub const fn view_mode(&self) -> ScoreViewMode {
        self.view_mode
    }

    pub fn switch_view_mode(&mut self, mode: ScoreViewMode) {
        if self.view_mode != mode {
            self.view_mode = mode;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn jianpu_mode(&self) -> JianpuDoMode {
        self.jianpu_mode
    }

    pub fn set_jianpu_mode(&mut self, mode: JianpuDoMode) {
        self.jianpu_mode = mode;
    }

    pub const fn zoom_scale(&self) -> f32 {
        self.zoom_scale
    }

    pub fn set_zoom_scale(&mut self, scale: f32) {
        let sanitized = if scale.is_finite() {
            scale.clamp(MIN_ZOOM_SCALE, MAX_ZOOM_SCALE)
        } else {
            1.0
        };
        if (self.zoom_scale - sanitized).abs() > f32::EPSILON {
            self.zoom_scale = sanitized;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn follow_playhead(&self) -> bool {
        self.follow_playhead
    }

    pub fn set_follow_playhead(&mut self, follow: bool) {
        self.follow_playhead = follow;
    }

    pub const fn layout_mode(&self) -> ScoreLayoutMode {
        self.layout_mode
    }

    pub fn set_layout_mode(&mut self, mode: ScoreLayoutMode) {
        if self.layout_mode != mode {
            self.layout_mode = mode;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn page_size(&self) -> ScorePageSize {
        self.page_size
    }

    pub fn set_page_size(&mut self, size: ScorePageSize) {
        if self.page_size != size {
            self.page_size = size;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn template_kind(&self) -> ScoreTemplateKind {
        self.template_kind
    }

    pub fn set_template_kind(&mut self, kind: ScoreTemplateKind) {
        if self.template_kind != kind {
            self.template_kind = kind;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn export_scope(&self) -> ScoreExportScope {
        self.export_scope
    }

    pub fn set_export_scope(&mut self, scope: ScoreExportScope) {
        self.export_scope = scope;
    }

    pub const fn transposition(&self) -> TranspositionProfile {
        self.transposition
    }

    pub fn set_transposition(&mut self, profile: TranspositionProfile) {
        if self.transposition != profile {
            self.transposition = profile;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub const fn concert_key(&self) -> ScoreKeySignature {
        self.concert_key
    }

    pub fn set_concert_key(
        &mut self,
        key: ScoreKeySignature,
    ) -> Result<(), ScoreJianpuBridgeError> {
        let validated = ScoreKeySignature::new(key.fifths, key.mode)?;
        if self.concert_key != validated {
            self.concert_key = validated;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(())
    }

    pub fn written_key_signature(&self) -> ScoreKeySignature {
        self.transposition.transpose_key_signature(self.concert_key)
    }

    pub const fn time_signature(&self) -> ScoreTimeSignature {
        self.time_signature
    }

    pub fn set_time_signature(
        &mut self,
        time_signature: ScoreTimeSignature,
    ) -> Result<(), ScoreJianpuBridgeError> {
        let validated =
            ScoreTimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        if self.time_signature != validated {
            self.time_signature = validated;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(())
    }

    pub fn sounding_to_written(&self, sounding_midi: u8) -> Result<u8, ScoreJianpuBridgeError> {
        self.transposition.sounding_to_written(sounding_midi)
    }

    pub fn written_to_sounding(&self, written_midi: u8) -> Result<u8, ScoreJianpuBridgeError> {
        self.transposition.written_to_sounding(written_midi)
    }

    pub fn map_pitch_to_jianpu(
        &self,
        sounding_midi: u8,
    ) -> Result<JianpuPitchToken, ScoreJianpuBridgeError> {
        if sounding_midi > 127 {
            return Err(ScoreJianpuBridgeError::InvalidMidiPitch(sounding_midi));
        }
        let ref_key = match self.jianpu_mode {
            JianpuDoMode::MovableDo => self.concert_key,
            JianpuDoMode::FixedDo => ScoreKeySignature::c_major(),
        };
        let tonic_pc = i16::from(ref_key.tonic_pitch_class());
        let tonic_midi_ref = 60_i16 + tonic_pc;
        let rel = i16::from(sounding_midi) - tonic_midi_ref;
        let octave_dots = rel.div_euclid(12).clamp(-2, 2) as i8;
        let pc_in_key = rel.rem_euclid(12) as u8;
        let (numeral, accidental_semitone) = match ref_key.mode {
            ScoreScaleMode::Major => match pc_in_key {
                0 => (1, 0),
                1 => (1, 1),
                2 => (2, 0),
                3 => (2, 1),
                4 => (3, 0),
                5 => (4, 0),
                6 => (4, 1),
                7 => (5, 0),
                8 => (5, 1),
                9 => (6, 0),
                10 => (6, 1),
                _ => (7, 0),
            },
            ScoreScaleMode::Minor => match pc_in_key {
                0 => (6, 0),
                1 => (6, 1),
                2 => (7, 0),
                3 => (1, 0),
                4 => (1, 1),
                5 => (2, 0),
                6 => (2, 1),
                7 => (3, 0),
                8 => (4, 0),
                9 => (4, 1),
                10 => (5, 0),
                _ => (5, 1),
            },
        };
        let adjusted_octave = if matches!(ref_key.mode, ScoreScaleMode::Minor) && pc_in_key >= 3 {
            (octave_dots + 1).clamp(-2, 2)
        } else {
            octave_dots
        };
        Ok(JianpuPitchToken {
            numeral,
            accidental_semitone,
            octave_dots: adjusted_octave,
        })
    }

    pub const fn measure_count(&self) -> usize {
        self.measure_count
    }

    pub fn set_measure_count(&mut self, count: usize) -> Result<(), ScoreJianpuBridgeError> {
        if count == 0 || count > 4096 {
            return Err(ScoreJianpuBridgeError::InvalidMeasureCount(count));
        }
        if self.measure_count != count {
            self.measure_count = count;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(())
    }

    pub const fn measures_per_page(&self) -> usize {
        self.measures_per_page
    }

    pub fn set_measures_per_page(&mut self, count: usize) -> Result<(), ScoreJianpuBridgeError> {
        if count == 0 || count > 64 {
            return Err(ScoreJianpuBridgeError::InvalidMeasuresPerPage(count));
        }
        if self.measures_per_page != count {
            self.measures_per_page = count;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(())
    }

    pub fn current_cache_key(&self) -> PaginationCacheKey {
        let zoom_percent = (self.zoom_scale * 100.0).round().clamp(60.0, 250.0) as u16;
        PaginationCacheKey {
            view_mode: self.view_mode,
            layout_mode: self.layout_mode,
            page_size: self.page_size,
            template_kind: self.template_kind,
            measure_count: self.measure_count,
            measures_per_page: self.measures_per_page,
            zoom_percent,
            transposition_semitones: self.transposition.written_minus_sounding_semitones(),
            key_fifths: self.concert_key.fifths,
            key_mode: self.concert_key.mode,
            time_num: self.time_signature.numerator,
            time_den: self.time_signature.denominator,
        }
    }

    pub fn ensure_pagination_cached(&mut self) -> PaginationCacheEntry {
        let key = self.current_cache_key();
        if let Some(entry) = self.pagination_cache.get(&key) {
            self.cache_hits = self.cache_hits.saturating_add(1);
            return entry.clone();
        }
        self.cache_misses = self.cache_misses.saturating_add(1);
        let ticks_per_measure = self.time_signature.ticks_per_measure();
        let (base_w, base_h) = self.page_size.dimensions_mm();
        let zoom = self.zoom_scale;
        let pages = match self.layout_mode {
            ScoreLayoutMode::Scroll => {
                vec![ScorePageRange {
                    page_index: 0,
                    start_measure: 0,
                    end_measure: self.measure_count,
                    start_tick: 0,
                    end_tick: (self.measure_count as u64).saturating_mul(ticks_per_measure),
                }]
            }
            ScoreLayoutMode::Page => {
                let per_page = self.measures_per_page.max(1);
                let total_pages = self.measure_count.div_ceil(per_page);
                let mut built = Vec::with_capacity(total_pages);
                for page_index in 0..total_pages {
                    let start_measure = page_index.saturating_mul(per_page);
                    let end_measure = start_measure
                        .saturating_add(per_page)
                        .min(self.measure_count);
                    built.push(ScorePageRange {
                        page_index,
                        start_measure,
                        end_measure,
                        start_tick: (start_measure as u64).saturating_mul(ticks_per_measure),
                        end_tick: (end_measure as u64).saturating_mul(ticks_per_measure),
                    });
                }
                built
            }
        };
        let estimated_width_mm = match self.layout_mode {
            ScoreLayoutMode::Scroll => (self.measure_count as f32 * 52.0 * zoom).max(base_w),
            ScoreLayoutMode::Page => base_w * zoom,
        };
        let height_factor = match self.view_mode {
            ScoreViewMode::DualSync => 1.25,
            ScoreViewMode::StaffOnly | ScoreViewMode::JianpuOnly => 1.0,
        };
        let estimated_height_mm = base_h * zoom * height_factor;
        let entry = PaginationCacheEntry {
            key,
            revision: self.revision,
            total_pages: pages.len(),
            pages,
            estimated_width_mm,
            estimated_height_mm,
        };
        if self.pagination_cache.len() >= MAX_PAGINATION_CACHE_ENTRIES
            && let Some(first_key) = self.pagination_cache.keys().next().copied()
        {
            self.pagination_cache.remove(&first_key);
        }
        self.pagination_cache.insert(key, entry.clone());
        entry
    }

    pub fn invalidate_pagination_cache(&mut self) {
        self.pagination_cache.clear();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn cache_stats(&self) -> PaginationCacheStats {
        PaginationCacheStats {
            hits: self.cache_hits,
            misses: self.cache_misses,
            entry_count: self.pagination_cache.len(),
            revision: self.revision,
        }
    }

    pub fn update_playhead_tick(&mut self, tick: u64) -> PlaybackCursorSnapshot {
        self.playhead_tick = tick;
        self.playback_cursor_snapshot()
    }

    pub fn playback_cursor_snapshot(&mut self) -> PlaybackCursorSnapshot {
        let layout = self.ensure_pagination_cached();
        let ticks_per_measure = self.time_signature.ticks_per_measure().max(1);
        let ticks_per_beat = self.time_signature.ticks_per_beat().max(1);
        let total_ticks = (self.measure_count as u64)
            .saturating_mul(ticks_per_measure)
            .max(1);
        let clamped_tick = self.playhead_tick.min(total_ticks.saturating_sub(1));
        let measure_index = (clamped_tick / ticks_per_measure) as usize;
        let tick_in_measure = clamped_tick % ticks_per_measure;
        let beat_in_measure = (tick_in_measure / ticks_per_beat) as u32;
        let sub_beat_tick = tick_in_measure % ticks_per_beat;
        let current_page = layout
            .pages
            .iter()
            .position(|page| {
                measure_index >= page.start_measure && measure_index < page.end_measure
            })
            .unwrap_or(layout.total_pages.saturating_sub(1));
        let should_turn_page = self.follow_playhead && current_page != self.last_cursor_page;
        if self.follow_playhead {
            self.last_cursor_page = current_page;
        }
        let scroll_progress_norm = (self.playhead_tick as f32 / total_ticks as f32).clamp(0.0, 1.0);
        let status_label_zh = format!(
            "第{}小节第{}拍 · 第{}/{}页 · {}",
            measure_index + 1,
            beat_in_measure + 1,
            current_page + 1,
            layout.total_pages.max(1),
            self.view_mode.label_zh()
        );
        PlaybackCursorSnapshot {
            playhead_tick: self.playhead_tick,
            measure_index,
            beat_in_measure,
            sub_beat_tick,
            current_page,
            total_pages: layout.total_pages,
            scroll_progress_norm,
            should_turn_page,
            follow_playhead: self.follow_playhead,
            view_mode: self.view_mode,
            status_label_zh,
        }
    }

    pub fn sync_status_summary_zh(&self) -> String {
        let written_key = self.written_key_signature();
        format!(
            "{} · {} · 实音{} / 记谱{} · {} · {}",
            self.view_mode.label_zh(),
            self.jianpu_mode.label_zh(),
            self.concert_key.label_zh(),
            written_key.label_zh(),
            self.time_signature.label_zh(),
            self.transposition.label_zh()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_switching_updates_visibility_and_revision() {
        let mut bridge = ScoreJianpuBridge::new();
        let rev0 = bridge.cache_stats().revision;
        assert!(bridge.view_mode().shows_staff());
        assert!(bridge.view_mode().shows_jianpu());

        bridge.switch_view_mode(ScoreViewMode::StaffOnly);
        assert!(bridge.view_mode().shows_staff());
        assert!(!bridge.view_mode().shows_jianpu());
        assert_eq!(bridge.view_mode().label_zh(), "纯五线谱");
        assert!(bridge.cache_stats().revision > rev0);

        bridge.switch_view_mode(ScoreViewMode::JianpuOnly);
        assert!(!bridge.view_mode().shows_staff());
        assert!(bridge.view_mode().shows_jianpu());
        assert_eq!(bridge.view_mode().label_zh(), "纯简谱");
    }

    #[test]
    fn zoom_scale_sanitizes_non_finite_and_clamps() {
        let mut bridge = ScoreJianpuBridge::new();
        bridge.set_zoom_scale(f32::NAN);
        assert!((bridge.zoom_scale() - 1.0).abs() < f32::EPSILON);

        bridge.set_zoom_scale(0.1);
        assert!((bridge.zoom_scale() - MIN_ZOOM_SCALE).abs() < f32::EPSILON);

        bridge.set_zoom_scale(9.0);
        assert!((bridge.zoom_scale() - MAX_ZOOM_SCALE).abs() < f32::EPSILON);

        bridge.set_zoom_scale(f32::INFINITY);
        assert!((bridge.zoom_scale() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn transposition_round_trips_and_key_sync() {
        let mut bridge = ScoreJianpuBridge::new();
        bridge.set_transposition(TranspositionProfile::Bb);
        let written = bridge.sounding_to_written(60);
        assert_eq!(written, Ok(62));
        assert_eq!(bridge.written_to_sounding(62), Ok(60));
        assert_eq!(bridge.written_key_signature().fifths, 2);
        assert_eq!(bridge.written_key_signature().label_zh(), "D大调");

        bridge.set_transposition(TranspositionProfile::Eb);
        assert_eq!(bridge.sounding_to_written(60), Ok(69));
        assert_eq!(bridge.written_key_signature().fifths, 3);

        bridge.set_transposition(TranspositionProfile::F);
        assert_eq!(bridge.sounding_to_written(60), Ok(67));
        assert_eq!(bridge.written_key_signature().fifths, 1);
    }

    #[test]
    fn transposition_wraps_fifths_circle() {
        let key_res = ScoreKeySignature::new(6, ScoreScaleMode::Major);
        assert!(key_res.is_ok());
        if let Ok(key) = key_res {
            let transposed = TranspositionProfile::Bb.transpose_key_signature(key);
            assert_eq!(transposed.fifths, -4);
            assert_eq!(transposed.mode, ScoreScaleMode::Major);
        }
    }

    #[test]
    fn invalid_inputs_return_chinese_errors() {
        let mut bridge = ScoreJianpuBridge::new();
        assert_eq!(
            ScoreKeySignature::new(9, ScoreScaleMode::Major),
            Err(ScoreJianpuBridgeError::InvalidKeyFifths(9))
        );
        assert_eq!(
            ScoreTimeSignature::new(4, 3),
            Err(ScoreJianpuBridgeError::InvalidTimeSignature {
                numerator: 4,
                denominator: 3,
            })
        );
        assert_eq!(
            bridge.sounding_to_written(128),
            Err(ScoreJianpuBridgeError::InvalidMidiPitch(128))
        );
        assert_eq!(
            bridge.set_measure_count(0),
            Err(ScoreJianpuBridgeError::InvalidMeasureCount(0))
        );
        assert_eq!(
            bridge.set_measures_per_page(0),
            Err(ScoreJianpuBridgeError::InvalidMeasuresPerPage(0))
        );
        assert!(
            ScoreJianpuBridgeError::InvalidKeyFifths(9)
                .to_string()
                .contains("调号")
        );
    }

    #[test]
    fn jianpu_movable_do_and_fixed_do_mapping() {
        let mut bridge = ScoreJianpuBridge::new();
        let g_major = ScoreKeySignature::new(1, ScoreScaleMode::Major);
        assert!(g_major.is_ok());
        if let Ok(key) = g_major {
            assert_eq!(bridge.set_concert_key(key), Ok(()));
        }

        let movable = bridge.map_pitch_to_jianpu(67);
        assert_eq!(
            movable,
            Ok(JianpuPitchToken {
                numeral: 1,
                accidental_semitone: 0,
                octave_dots: 0,
            })
        );

        bridge.set_jianpu_mode(JianpuDoMode::FixedDo);
        let fixed = bridge.map_pitch_to_jianpu(67);
        assert_eq!(
            fixed,
            Ok(JianpuPitchToken {
                numeral: 5,
                accidental_semitone: 0,
                octave_dots: 0,
            })
        );
        if let Ok(tok) = fixed {
            assert_eq!(tok.format_zh(), "5");
        }
    }

    #[test]
    fn jianpu_minor_mode_and_octave_formatting() {
        let mut bridge = ScoreJianpuBridge::new();
        let a_minor = ScoreKeySignature::new(0, ScoreScaleMode::Minor);
        assert!(a_minor.is_ok());
        if let Ok(key) = a_minor {
            assert_eq!(bridge.set_concert_key(key), Ok(()));
        }
        let token = bridge.map_pitch_to_jianpu(69);
        assert_eq!(
            token,
            Ok(JianpuPitchToken {
                numeral: 6,
                accidental_semitone: 0,
                octave_dots: 0,
            })
        );
        let high_c = bridge.map_pitch_to_jianpu(72);
        assert_eq!(
            high_c,
            Ok(JianpuPitchToken {
                numeral: 1,
                accidental_semitone: 0,
                octave_dots: 1,
            })
        );
        if let Ok(tok) = high_c {
            assert_eq!(tok.format_zh(), "1（高1八度）");
        }
    }

    #[test]
    fn pagination_cache_hits_misses_and_invalidation() {
        let mut bridge = ScoreJianpuBridge::new();
        let first = bridge.ensure_pagination_cached();
        assert_eq!(first.total_pages, 4);
        assert_eq!(bridge.cache_stats().misses, 1);
        assert_eq!(bridge.cache_stats().hits, 0);

        let second = bridge.ensure_pagination_cached();
        assert_eq!(second, first);
        assert_eq!(bridge.cache_stats().hits, 1);

        bridge.set_page_size(ScorePageSize::Letter);
        let third = bridge.ensure_pagination_cached();
        assert_eq!(bridge.cache_stats().misses, 2);
        assert!((third.estimated_width_mm - 215.9).abs() < 0.01);

        bridge.invalidate_pagination_cache();
        assert_eq!(bridge.cache_stats().entry_count, 0);
    }

    #[test]
    fn scroll_layout_collapses_to_single_page() {
        let mut bridge = ScoreJianpuBridge::new();
        assert_eq!(bridge.set_measure_count(10), Ok(()));
        bridge.set_layout_mode(ScoreLayoutMode::Scroll);
        let entry = bridge.ensure_pagination_cached();
        assert_eq!(entry.total_pages, 1);
        assert_eq!(entry.pages[0].start_measure, 0);
        assert_eq!(entry.pages[0].end_measure, 10);
        assert_eq!(entry.pages[0].end_tick, 10 * 4 * SCORE_PPQ);
    }

    #[test]
    fn playback_cursor_tracks_measure_beat_and_page_turn() {
        let mut bridge = ScoreJianpuBridge::new();
        let snap0 = bridge.update_playhead_tick(0);
        assert_eq!(snap0.measure_index, 0);
        assert_eq!(snap0.beat_in_measure, 0);
        assert_eq!(snap0.current_page, 0);
        assert!(!snap0.should_turn_page);

        let page2_tick = 4 * 4 * SCORE_PPQ + SCORE_PPQ + 120;
        let snap1 = bridge.update_playhead_tick(page2_tick);
        assert_eq!(snap1.measure_index, 4);
        assert_eq!(snap1.beat_in_measure, 1);
        assert_eq!(snap1.sub_beat_tick, 120);
        assert_eq!(snap1.current_page, 1);
        assert!(snap1.should_turn_page);
        assert!(snap1.status_label_zh.contains("第5小节第2拍"));

        let snap2 = bridge.update_playhead_tick(page2_tick + 240);
        assert!(!snap2.should_turn_page);
    }

    #[test]
    fn playback_cursor_disables_page_turn_when_unfollowed() {
        let mut bridge = ScoreJianpuBridge::new();
        bridge.set_follow_playhead(false);
        let snap = bridge.update_playhead_tick(8 * 4 * SCORE_PPQ);
        assert_eq!(snap.current_page, 2);
        assert!(!snap.should_turn_page);
        assert!(!snap.follow_playhead);
        assert!(snap.scroll_progress_norm >= 0.49 && snap.scroll_progress_norm <= 0.51);
    }

    #[test]
    fn time_signature_and_summary_labels_are_chinese() {
        let mut bridge = ScoreJianpuBridge::new();
        let three_four = ScoreTimeSignature::new(3, 4);
        assert!(three_four.is_ok());
        if let Ok(ts) = three_four {
            assert_eq!(ts.ticks_per_measure(), 3 * SCORE_PPQ);
            assert_eq!(bridge.set_time_signature(ts), Ok(()));
        }
        bridge.set_template_kind(ScoreTemplateKind::LeadSheetWithChords);
        bridge.set_export_scope(ScoreExportScope::SinglePart(2));
        assert_eq!(bridge.template_kind().label_zh(), "和弦功能谱模板");
        assert_eq!(bridge.export_scope().label_zh(), "分谱2");
        let summary = bridge.sync_status_summary_zh();
        assert!(summary.contains("五线谱与简谱双视图"));
        assert!(summary.contains("首调唱名法"));
        assert!(summary.contains("3/4拍"));
    }
}
