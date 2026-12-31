use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_TIMELINE_SLOTS: usize = 2048;
pub const MIN_VOICING_MIDI: u8 = 36;
pub const MAX_VOICING_MIDI: u8 = 96;
pub const LARGE_LEAP_THRESHOLD_SEMITONES: u8 = 7;

const PITCH_NAMES_ZH: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];

const MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HarmonyWorkbenchError {
    #[error("和弦槽位数量超出上限（最多 {max} 个）")]
    TooManySlots { max: usize },
    #[error("未找到目标和弦槽位（编号 {slot_id}）")]
    SlotNotFound { slot_id: u64 },
    #[error("槽位时值必须大于 0")]
    ZeroDuration,
    #[error("当前未处于试听对比状态")]
    NoActiveAudition,
    #[error("替换建议的目标槽位与当前时间轴不匹配")]
    TargetMismatch { slot_id: u64 },
    #[error("声部音高列表为空或超出有效范围")]
    InvalidVoicing,
    #[error("数据序列化失败：{0}")]
    SerializeFailed(String),
    #[error("数据反序列化失败：{0}")]
    DeserializeFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchKeyMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    Dorian,
    Mixolydian,
}

impl WorkbenchKeyMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::Dorian => "多利亚调式",
            Self::Mixolydian => "混合利底亚调式",
        }
    }

    #[must_use]
    pub const fn scale_intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedKeyReport {
    pub tonic_pc: u8,
    pub mode: WorkbenchKeyMode,
    pub label_zh: String,
    pub confidence_pct: u8,
    pub correlation_score: f64,
    pub summary_zh: String,
}

impl DetectedKeyReport {
    #[must_use]
    pub fn default_c_major() -> Self {
        Self {
            tonic_pc: 0,
            mode: WorkbenchKeyMode::Major,
            label_zh: "C 自然大调".to_string(),
            confidence_pct: 50,
            correlation_score: 0.0,
            summary_zh: "尚未检测到有效和声素材，默认使用 C 自然大调".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchChordQuality {
    Major,
    Minor,
    Augmented,
    Diminished,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Ninth,
}

impl WorkbenchChordQuality {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Augmented => "增三和弦",
            Self::Diminished => "减三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::Dominant7 => "属七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Ninth => "属九和弦",
        }
    }

    #[must_use]
    pub const fn symbol_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Augmented => "aug",
            Self::Diminished => "dim",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::Dominant7 => "7",
            Self::HalfDiminished7 => "m7b5",
            Self::Ninth => "9",
        }
    }

    #[must_use]
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Augmented => &[0, 4, 8],
            Self::Diminished => &[0, 3, 6],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Ninth => &[0, 4, 7, 10, 14],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkbenchHarmonicFunction {
    Tonic,
    Subdominant,
    Dominant,
    Borrowed,
    SecondaryDominant,
}

impl WorkbenchHarmonicFunction {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Tonic => "主功能",
            Self::Subdominant => "下属功能",
            Self::Dominant => "属功能",
            Self::Borrowed => "调式借用",
            Self::SecondaryDominant => "副属和弦",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WorkbenchChordSpec {
    pub root_pc: u8,
    pub quality: WorkbenchChordQuality,
    pub inversion: u8,
    pub slash_bass_pc: Option<u8>,
}

impl WorkbenchChordSpec {
    #[must_use]
    pub fn new(root_pc: u8, quality: WorkbenchChordQuality) -> Self {
        Self {
            root_pc: root_pc % 12,
            quality,
            inversion: 0,
            slash_bass_pc: None,
        }
    }

    pub fn canonicalize(&mut self) {
        self.root_pc %= 12;
        self.inversion = self.inversion.min(3);
        self.slash_bass_pc = self.slash_bass_pc.map(|pc| pc % 12);
    }

    #[must_use]
    pub fn pitch_classes(&self) -> Vec<u8> {
        let root = self.root_pc % 12;
        let mut set = BTreeSet::new();
        for &interval in self.quality.intervals() {
            set.insert((root + interval) % 12);
        }
        if let Some(bass) = self.slash_bass_pc {
            set.insert(bass % 12);
        }
        set.into_iter().collect()
    }

    #[must_use]
    pub fn symbol(&self) -> String {
        let root_name = PITCH_NAMES_ZH[usize::from(self.root_pc % 12)];
        let mut out = format!("{root_name}{}", self.quality.symbol_suffix());
        if let Some(bass) = self.slash_bass_pc {
            let bass_name = PITCH_NAMES_ZH[usize::from(bass % 12)];
            out.push('/');
            out.push_str(bass_name);
        }
        out
    }

    #[must_use]
    pub fn label_zh(&self) -> String {
        let root_name = PITCH_NAMES_ZH[usize::from(self.root_pc % 12)];
        match self.slash_bass_pc {
            Some(bass) => {
                let bass_name = PITCH_NAMES_ZH[usize::from(bass % 12)];
                format!(
                    "{root_name} {}（低音 {bass_name}）",
                    self.quality.label_zh()
                )
            }
            None => format!("{root_name} {}", self.quality.label_zh()),
        }
    }

    #[must_use]
    pub fn build_voicing(&self, base_octave_midi: u8) -> Vec<u8> {
        let root = self.root_pc % 12;
        let clamped_base =
            base_octave_midi.clamp(MIN_VOICING_MIDI, MAX_VOICING_MIDI.saturating_sub(24));
        let mut notes = Vec::with_capacity(self.quality.intervals().len());
        for (idx, &interval) in self.quality.intervals().iter().enumerate() {
            let bump = if idx < usize::from(self.inversion) {
                12u8
            } else {
                0u8
            };
            let midi = clamped_base
                .saturating_add(root)
                .saturating_add(interval)
                .saturating_add(bump)
                .clamp(MIN_VOICING_MIDI, MAX_VOICING_MIDI);
            notes.push(midi);
        }
        if let Some(bass_pc) = self.slash_bass_pc {
            let bass_note = clamped_base
                .saturating_sub(12)
                .saturating_add(bass_pc % 12)
                .clamp(MIN_VOICING_MIDI, MAX_VOICING_MIDI);
            notes.push(bass_note);
        }
        notes.sort_unstable();
        notes.dedup();
        notes
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressionSlot {
    pub slot_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub chord: WorkbenchChordSpec,
    pub voicing_midi: Vec<u8>,
    pub function: WorkbenchHarmonicFunction,
    pub confidence_pct: u8,
    pub label_zh: String,
}

impl ProgressionSlot {
    #[must_use]
    pub fn new(
        slot_id: u64,
        start_tick: u64,
        duration_ticks: u64,
        mut chord: WorkbenchChordSpec,
        function: WorkbenchHarmonicFunction,
        confidence_pct: u8,
    ) -> Self {
        chord.canonicalize();
        let voicing_midi = chord.build_voicing(48);
        let label_zh = chord.label_zh();
        Self {
            slot_id,
            start_tick,
            duration_ticks,
            chord,
            voicing_midi,
            function,
            confidence_pct: confidence_pct.min(100),
            label_zh,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceLeadingConflictKind {
    ParallelFifth,
    ParallelOctave,
    VoiceCrossing,
    LargeLeap,
    HiddenFifth,
}

impl VoiceLeadingConflictKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ParallelFifth => "平行五度",
            Self::ParallelOctave => "平行八度",
            Self::VoiceCrossing => "声部交叉",
            Self::LargeLeap => "大跳进行",
            Self::HiddenFifth => "隐伏五度",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingConflict {
    pub from_slot_id: u64,
    pub to_slot_id: u64,
    pub kind: VoiceLeadingConflictKind,
    pub lower_voice_index: usize,
    pub upper_voice_index: usize,
    pub semitone_distance: u32,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingConflictStats {
    pub parallel_fifths: u32,
    pub parallel_octaves: u32,
    pub voice_crossings: u32,
    pub large_leaps: u32,
    pub hidden_fifths: u32,
    pub total_conflicts: u32,
    pub total_semitone_distance: u32,
    pub common_tone_count: u32,
    pub smoothness_score: u8,
    pub by_kind_counts: BTreeMap<String, u32>,
    pub details: Vec<VoiceLeadingConflict>,
    pub summary_zh: String,
}

impl VoiceLeadingConflictStats {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            parallel_fifths: 0,
            parallel_octaves: 0,
            voice_crossings: 0,
            large_leaps: 0,
            hidden_fifths: 0,
            total_conflicts: 0,
            total_semitone_distance: 0,
            common_tone_count: 0,
            smoothness_score: 100,
            by_kind_counts: BTreeMap::new(),
            details: Vec::new(),
            summary_zh: "当前声部连接顺畅，未检测到冲突".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstitutionSuggestion {
    pub suggestion_id: u64,
    pub target_slot_id: u64,
    pub original_chord: WorkbenchChordSpec,
    pub candidate_chord: WorkbenchChordSpec,
    pub candidate_voicing: Vec<u8>,
    pub function: WorkbenchHarmonicFunction,
    pub reason_zh: String,
    pub conflict_delta: i32,
    pub semitone_cost_delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbAuditionSlot {
    OriginalA,
    CandidateB,
}

impl AbAuditionSlot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::OriginalA => "原版方案甲",
            Self::CandidateB => "替换方案乙",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstitutionAbState {
    pub active_slot: AbAuditionSlot,
    pub is_auditioning: bool,
    pub pending_suggestion: Option<SubstitutionSuggestion>,
    pub backup_slots: Option<Vec<ProgressionSlot>>,
    pub history_applied_count: u64,
    pub history_rollback_count: u64,
    pub last_message_zh: String,
}

impl Default for SubstitutionAbState {
    fn default() -> Self {
        Self {
            active_slot: AbAuditionSlot::OriginalA,
            is_auditioning: false,
            pending_suggestion: None,
            backup_slots: None,
            history_applied_count: 0,
            history_rollback_count: 0,
            last_message_zh: "当前处于原版方案甲，尚未开启替换试听".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressionTimelineSnapshot {
    pub revision: u64,
    pub key: DetectedKeyReport,
    pub slots: Vec<ProgressionSlot>,
    pub total_duration_ticks: u64,
    pub conflict_stats: VoiceLeadingConflictStats,
    pub ab_state: SubstitutionAbState,
    pub status_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyWorkbenchBridge {
    revision: u64,
    key: DetectedKeyReport,
    slots: Vec<ProgressionSlot>,
    ab_state: SubstitutionAbState,
    next_suggestion_id: u64,
}

impl Default for HarmonyWorkbenchBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl HarmonyWorkbenchBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            revision: 0,
            key: DetectedKeyReport::default_c_major(),
            slots: Vec::new(),
            ab_state: SubstitutionAbState::default(),
            next_suggestion_id: 1,
        }
    }

    pub fn from_slots(mut slots: Vec<ProgressionSlot>) -> Result<Self, HarmonyWorkbenchError> {
        if slots.len() > MAX_TIMELINE_SLOTS {
            return Err(HarmonyWorkbenchError::TooManySlots {
                max: MAX_TIMELINE_SLOTS,
            });
        }
        for slot in &mut slots {
            if slot.duration_ticks == 0 {
                return Err(HarmonyWorkbenchError::ZeroDuration);
            }
            slot.chord.canonicalize();
            if slot.voicing_midi.is_empty() {
                slot.voicing_midi = slot.chord.build_voicing(48);
            }
            if slot.label_zh.is_empty() {
                slot.label_zh = slot.chord.label_zh();
            }
        }
        slots.sort_by_key(|s| (s.start_tick, s.slot_id));
        let mut bridge = Self::new();
        bridge.slots = slots;
        bridge.revision = 1;
        bridge.detect_key();
        Ok(bridge)
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn slots(&self) -> &[ProgressionSlot] {
        &self.slots
    }

    #[must_use]
    pub fn current_key(&self) -> &DetectedKeyReport {
        &self.key
    }

    #[must_use]
    pub fn ab_state(&self) -> &SubstitutionAbState {
        &self.ab_state
    }

    pub fn upsert_slot(&mut self, mut slot: ProgressionSlot) -> Result<u64, HarmonyWorkbenchError> {
        if slot.duration_ticks == 0 {
            return Err(HarmonyWorkbenchError::ZeroDuration);
        }
        slot.chord.canonicalize();
        if slot.voicing_midi.is_empty() {
            slot.voicing_midi = slot.chord.build_voicing(48);
        }
        if slot.label_zh.is_empty() {
            slot.label_zh = slot.chord.label_zh();
        }
        let id = slot.slot_id;
        if let Some(pos) = self.slots.iter().position(|s| s.slot_id == id) {
            self.slots[pos] = slot;
        } else {
            if self.slots.len() >= MAX_TIMELINE_SLOTS {
                return Err(HarmonyWorkbenchError::TooManySlots {
                    max: MAX_TIMELINE_SLOTS,
                });
            }
            self.slots.push(slot);
        }
        self.slots.sort_by_key(|s| (s.start_tick, s.slot_id));
        self.revision = self.revision.saturating_add(1);
        self.detect_key();
        Ok(id)
    }

    pub fn remove_slot(&mut self, slot_id: u64) -> Result<bool, HarmonyWorkbenchError> {
        let before = self.slots.len();
        self.slots.retain(|s| s.slot_id != slot_id);
        let removed = self.slots.len() < before;
        if removed {
            self.revision = self.revision.saturating_add(1);
            self.detect_key();
        }
        Ok(removed)
    }

    pub fn detect_key(&mut self) -> DetectedKeyReport {
        let chroma = build_chroma_from_slots(&self.slots);
        self.detect_key_from_chroma(&chroma)
    }

    pub fn detect_key_from_chroma(&mut self, chroma: &[f64; 12]) -> DetectedKeyReport {
        let report = compute_key_report(chroma);
        self.key = report.clone();
        report
    }

    #[must_use]
    pub fn conflict_stats(&self) -> VoiceLeadingConflictStats {
        analyze_voice_leading_conflicts(&self.slots)
    }

    pub fn generate_substitutions(
        &mut self,
        target_slot_id: u64,
    ) -> Result<Vec<SubstitutionSuggestion>, HarmonyWorkbenchError> {
        let Some(pos) = self.slots.iter().position(|s| s.slot_id == target_slot_id) else {
            return Err(HarmonyWorkbenchError::SlotNotFound {
                slot_id: target_slot_id,
            });
        };
        let baseline = analyze_voice_leading_conflicts(&self.slots);
        let original = self.slots[pos].clone();
        let candidates = build_candidate_chords(&original.chord, self.key.tonic_pc);

        let mut suggestions = Vec::with_capacity(candidates.len());
        for (cand_chord, func, reason_zh) in candidates {
            let mut trial = self.slots.clone();
            let cand_voicing = cand_chord.build_voicing(48);
            trial[pos].chord = cand_chord.clone();
            trial[pos].voicing_midi = cand_voicing.clone();
            trial[pos].function = func;
            trial[pos].label_zh = cand_chord.label_zh();

            let trial_stats = analyze_voice_leading_conflicts(&trial);
            let conflict_delta =
                trial_stats.total_conflicts as i32 - baseline.total_conflicts as i32;
            let semitone_cost_delta = trial_stats.total_semitone_distance as i32
                - baseline.total_semitone_distance as i32;

            let id = self.next_suggestion_id;
            self.next_suggestion_id = self.next_suggestion_id.saturating_add(1);
            suggestions.push(SubstitutionSuggestion {
                suggestion_id: id,
                target_slot_id,
                original_chord: original.chord.clone(),
                candidate_chord: cand_chord,
                candidate_voicing: cand_voicing,
                function: func,
                reason_zh: reason_zh.to_string(),
                conflict_delta,
                semitone_cost_delta,
            });
        }

        suggestions.sort_by_key(|s| (s.conflict_delta, s.semitone_cost_delta, s.suggestion_id));
        Ok(suggestions)
    }

    pub fn begin_ab_audition(
        &mut self,
        suggestion: SubstitutionSuggestion,
    ) -> Result<AbAuditionSlot, HarmonyWorkbenchError> {
        if !self
            .slots
            .iter()
            .any(|s| s.slot_id == suggestion.target_slot_id)
        {
            return Err(HarmonyWorkbenchError::TargetMismatch {
                slot_id: suggestion.target_slot_id,
            });
        }
        if suggestion.candidate_voicing.is_empty() {
            return Err(HarmonyWorkbenchError::InvalidVoicing);
        }
        if self.ab_state.backup_slots.is_none() {
            self.ab_state.backup_slots = Some(self.slots.clone());
        }
        let target_label = suggestion.candidate_chord.label_zh();
        self.ab_state.pending_suggestion = Some(suggestion);
        self.ab_state.is_auditioning = true;
        self.ab_state.active_slot = AbAuditionSlot::CandidateB;
        self.apply_candidate_to_live_slots();
        self.ab_state.last_message_zh = format!("正在试听替换方案乙：{target_label}");
        self.revision = self.revision.saturating_add(1);
        Ok(self.ab_state.active_slot)
    }

    pub fn select_ab_slot(
        &mut self,
        slot: AbAuditionSlot,
    ) -> Result<AbAuditionSlot, HarmonyWorkbenchError> {
        if !self.ab_state.is_auditioning || self.ab_state.backup_slots.is_none() {
            return Err(HarmonyWorkbenchError::NoActiveAudition);
        }
        if self.ab_state.active_slot == slot {
            return Ok(slot);
        }
        match slot {
            AbAuditionSlot::OriginalA => {
                if let Some(backup) = &self.ab_state.backup_slots {
                    self.slots = backup.clone();
                }
                self.ab_state.active_slot = AbAuditionSlot::OriginalA;
                self.ab_state.last_message_zh = "已切换回原版方案甲进行对比".to_string();
            }
            AbAuditionSlot::CandidateB => {
                if let Some(backup) = &self.ab_state.backup_slots {
                    self.slots = backup.clone();
                }
                self.apply_candidate_to_live_slots();
                self.ab_state.active_slot = AbAuditionSlot::CandidateB;
                self.ab_state.last_message_zh = "已切换至替换方案乙进行对比".to_string();
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(self.ab_state.active_slot)
    }

    pub fn toggle_ab_audition(&mut self) -> Result<AbAuditionSlot, HarmonyWorkbenchError> {
        let next = match self.ab_state.active_slot {
            AbAuditionSlot::OriginalA => AbAuditionSlot::CandidateB,
            AbAuditionSlot::CandidateB => AbAuditionSlot::OriginalA,
        };
        self.select_ab_slot(next)
    }

    pub fn commit_ab_candidate(&mut self) -> Result<u64, HarmonyWorkbenchError> {
        if !self.ab_state.is_auditioning {
            return Err(HarmonyWorkbenchError::NoActiveAudition);
        }
        if self.ab_state.active_slot == AbAuditionSlot::OriginalA {
            if let Some(backup) = &self.ab_state.backup_slots {
                self.slots = backup.clone();
            }
            self.apply_candidate_to_live_slots();
        }
        let applied_label = self
            .ab_state
            .pending_suggestion
            .as_ref()
            .map(|s| s.candidate_chord.label_zh())
            .unwrap_or_else(|| "未知和弦".to_string());
        self.ab_state.pending_suggestion = None;
        self.ab_state.backup_slots = None;
        self.ab_state.is_auditioning = false;
        self.ab_state.active_slot = AbAuditionSlot::OriginalA;
        self.ab_state.history_applied_count = self.ab_state.history_applied_count.saturating_add(1);
        self.ab_state.last_message_zh = format!("已确认采用替换方案：{applied_label}");
        self.revision = self.revision.saturating_add(1);
        self.detect_key();
        Ok(self.revision)
    }

    pub fn rollback_ab_audition(&mut self) -> Result<u64, HarmonyWorkbenchError> {
        let Some(backup) = self.ab_state.backup_slots.take() else {
            return Err(HarmonyWorkbenchError::NoActiveAudition);
        };
        self.slots = backup;
        self.ab_state.pending_suggestion = None;
        self.ab_state.is_auditioning = false;
        self.ab_state.active_slot = AbAuditionSlot::OriginalA;
        self.ab_state.history_rollback_count =
            self.ab_state.history_rollback_count.saturating_add(1);
        self.ab_state.last_message_zh = "已回滚至试听前的原版和弦进行".to_string();
        self.revision = self.revision.saturating_add(1);
        self.detect_key();
        Ok(self.revision)
    }

    #[must_use]
    pub fn snapshot(&self) -> ProgressionTimelineSnapshot {
        let total_duration_ticks = self
            .slots
            .iter()
            .map(|s| s.start_tick.saturating_add(s.duration_ticks))
            .max()
            .unwrap_or(0);
        let conflict_stats = analyze_voice_leading_conflicts(&self.slots);
        let status_zh = if self.ab_state.is_auditioning {
            format!(
                "当前处于试听对比中（{}），共 {} 个和弦槽位",
                self.ab_state.active_slot.label_zh(),
                self.slots.len()
            )
        } else {
            format!(
                "调式：{}，共 {} 个和弦槽位，声部顺滑度 {} 分",
                self.key.label_zh,
                self.slots.len(),
                conflict_stats.smoothness_score
            )
        };
        ProgressionTimelineSnapshot {
            revision: self.revision,
            key: self.key.clone(),
            slots: self.slots.clone(),
            total_duration_ticks,
            conflict_stats,
            ab_state: self.ab_state.clone(),
            status_zh,
        }
    }

    pub fn export_json(&self) -> Result<String, HarmonyWorkbenchError> {
        serde_json::to_string_pretty(self)
            .map_err(|err| HarmonyWorkbenchError::SerializeFailed(err.to_string()))
    }

    pub fn import_json(raw: &str) -> Result<Self, HarmonyWorkbenchError> {
        let parsed: Self = serde_json::from_str(raw)
            .map_err(|err| HarmonyWorkbenchError::DeserializeFailed(err.to_string()))?;
        if parsed.slots.len() > MAX_TIMELINE_SLOTS {
            return Err(HarmonyWorkbenchError::TooManySlots {
                max: MAX_TIMELINE_SLOTS,
            });
        }
        Ok(parsed)
    }

    fn apply_candidate_to_live_slots(&mut self) {
        if let Some(suggestion) = &self.ab_state.pending_suggestion
            && let Some(pos) = self
                .slots
                .iter()
                .position(|s| s.slot_id == suggestion.target_slot_id)
        {
            self.slots[pos].chord = suggestion.candidate_chord.clone();
            self.slots[pos].voicing_midi = suggestion.candidate_voicing.clone();
            self.slots[pos].function = suggestion.function;
            self.slots[pos].label_zh = suggestion.candidate_chord.label_zh();
        }
    }
}

#[must_use]
pub fn build_chroma_from_slots(slots: &[ProgressionSlot]) -> [f64; 12] {
    let mut chroma = [0.0_f64; 12];
    for slot in slots {
        let weight = (slot.duration_ticks.max(1) as f64) * (f64::from(slot.confidence_pct) / 100.0);
        let weight = if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            1.0
        };
        let pcs = slot.chord.pitch_classes();
        for (idx, pc) in pcs.iter().enumerate() {
            let role_weight = if idx == 0 { 1.4 } else { 1.0 };
            chroma[usize::from(pc % 12)] += weight * role_weight;
        }
    }
    chroma
}

#[must_use]
pub fn compute_key_report(chroma: &[f64; 12]) -> DetectedKeyReport {
    let total_energy: f64 = chroma.iter().filter(|v| v.is_finite() && **v > 0.0).sum();
    if total_energy <= 1e-9 {
        return DetectedKeyReport::default_c_major();
    }

    let mut best_tonic = 0u8;
    let mut best_mode = WorkbenchKeyMode::Major;
    let mut best_corr = f64::NEG_INFINITY;
    let mut second_corr = f64::NEG_INFINITY;

    for tonic in 0u8..12u8 {
        for (mode, profile) in [
            (WorkbenchKeyMode::Major, &MAJOR_PROFILE),
            (WorkbenchKeyMode::NaturalMinor, &MINOR_PROFILE),
        ] {
            let corr = pearson_rotated(chroma, profile, usize::from(tonic));
            let safe_corr = if corr.is_finite() { corr } else { -1.0 };
            if safe_corr > best_corr {
                second_corr = best_corr;
                best_corr = safe_corr;
                best_tonic = tonic;
                best_mode = mode;
            } else if safe_corr > second_corr {
                second_corr = safe_corr;
            }
        }
    }

    let margin = (best_corr - second_corr.max(-1.0)).max(0.0);
    let confidence_f64 =
        (55.0 + best_corr.clamp(0.0, 1.0) * 30.0 + margin * 35.0).clamp(0.0, 100.0);
    let confidence_pct = confidence_f64.round() as u8;
    let tonic_name = PITCH_NAMES_ZH[usize::from(best_tonic)];
    let label_zh = format!("{tonic_name} {}", best_mode.label_zh());
    let summary_zh = format!("检测到调式为 {label_zh}，置信度 {confidence_pct}%");

    DetectedKeyReport {
        tonic_pc: best_tonic,
        mode: best_mode,
        label_zh,
        confidence_pct,
        correlation_score: best_corr.clamp(-1.0, 1.0),
        summary_zh,
    }
}

fn pearson_rotated(chroma: &[f64; 12], profile: &[f64; 12], tonic: usize) -> f64 {
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    for i in 0..12 {
        let x = chroma[(i + tonic) % 12];
        let safe_x = if x.is_finite() && x > 0.0 { x } else { 0.0 };
        sum_x += safe_x;
        sum_y += profile[i];
    }
    let mean_x = sum_x / 12.0;
    let mean_y = sum_y / 12.0;

    let mut num = 0.0_f64;
    let mut den_x = 0.0_f64;
    let mut den_y = 0.0_f64;
    for i in 0..12 {
        let x = chroma[(i + tonic) % 12];
        let safe_x = if x.is_finite() && x > 0.0 { x } else { 0.0 };
        let dx = safe_x - mean_x;
        let dy = profile[i] - mean_y;
        num += dx * dy;
        den_x += dx * dx;
        den_y += dy * dy;
    }
    let denom = (den_x * den_y).sqrt();
    if denom <= 1e-12 || !denom.is_finite() {
        return 0.0;
    }
    num / denom
}

#[must_use]
pub fn analyze_voice_leading_conflicts(slots: &[ProgressionSlot]) -> VoiceLeadingConflictStats {
    if slots.len() < 2 {
        return VoiceLeadingConflictStats::empty();
    }

    let mut parallel_fifths = 0u32;
    let mut parallel_octaves = 0u32;
    let mut voice_crossings = 0u32;
    let mut large_leaps = 0u32;
    let mut hidden_fifths = 0u32;
    let mut total_semitone_distance = 0u32;
    let mut common_tone_count = 0u32;
    let mut details = Vec::new();

    for pair in slots.windows(2) {
        let from_slot = &pair[0];
        let to_slot = &pair[1];
        let prev = &from_slot.voicing_midi;
        let curr = &to_slot.voicing_midi;
        let voice_count = prev.len().min(curr.len());

        for idx in 0..voice_count {
            let p = prev[idx];
            let c = curr[idx];
            let delta = i16::from(c) - i16::from(p);
            let abs_delta = delta.unsigned_abs() as u32;
            total_semitone_distance = total_semitone_distance.saturating_add(abs_delta);
            if p == c {
                common_tone_count = common_tone_count.saturating_add(1);
            } else if abs_delta > u32::from(LARGE_LEAP_THRESHOLD_SEMITONES) {
                large_leaps = large_leaps.saturating_add(1);
                details.push(VoiceLeadingConflict {
                    from_slot_id: from_slot.slot_id,
                    to_slot_id: to_slot.slot_id,
                    kind: VoiceLeadingConflictKind::LargeLeap,
                    lower_voice_index: idx,
                    upper_voice_index: idx,
                    semitone_distance: abs_delta,
                    detail_zh: format!("第 {} 声部跨越 {abs_delta} 个半音", idx + 1),
                });
            }
        }

        for lower in 0..voice_count {
            for upper in (lower + 1)..voice_count {
                let p_low = prev[lower];
                let p_up = prev[upper];
                let c_low = curr[lower];
                let c_up = curr[upper];

                if c_low > c_up {
                    voice_crossings = voice_crossings.saturating_add(1);
                    details.push(VoiceLeadingConflict {
                        from_slot_id: from_slot.slot_id,
                        to_slot_id: to_slot.slot_id,
                        kind: VoiceLeadingConflictKind::VoiceCrossing,
                        lower_voice_index: lower,
                        upper_voice_index: upper,
                        semitone_distance: u32::from(c_low.abs_diff(c_up)),
                        detail_zh: format!("第 {} 与第 {} 声部发生交叉", lower + 1, upper + 1),
                    });
                }

                let d_low = i16::from(c_low) - i16::from(p_low);
                let d_up = i16::from(c_up) - i16::from(p_up);
                let same_motion = (d_low > 0 && d_up > 0) || (d_low < 0 && d_up < 0);
                if !same_motion {
                    continue;
                }

                let prev_interval = p_up.abs_diff(p_low) % 12;
                let curr_interval = c_up.abs_diff(c_low) % 12;

                if prev_interval == 7 && curr_interval == 7 {
                    parallel_fifths = parallel_fifths.saturating_add(1);
                    details.push(VoiceLeadingConflict {
                        from_slot_id: from_slot.slot_id,
                        to_slot_id: to_slot.slot_id,
                        kind: VoiceLeadingConflictKind::ParallelFifth,
                        lower_voice_index: lower,
                        upper_voice_index: upper,
                        semitone_distance: u32::from(d_up.unsigned_abs()),
                        detail_zh: format!("第 {} 与第 {} 声部存在平行五度", lower + 1, upper + 1),
                    });
                } else if prev_interval == 0 && curr_interval == 0 {
                    parallel_octaves = parallel_octaves.saturating_add(1);
                    details.push(VoiceLeadingConflict {
                        from_slot_id: from_slot.slot_id,
                        to_slot_id: to_slot.slot_id,
                        kind: VoiceLeadingConflictKind::ParallelOctave,
                        lower_voice_index: lower,
                        upper_voice_index: upper,
                        semitone_distance: u32::from(d_up.unsigned_abs()),
                        detail_zh: format!("第 {} 与第 {} 声部存在平行八度", lower + 1, upper + 1),
                    });
                } else if curr_interval == 7 && d_up.unsigned_abs() > 2 {
                    hidden_fifths = hidden_fifths.saturating_add(1);
                    details.push(VoiceLeadingConflict {
                        from_slot_id: from_slot.slot_id,
                        to_slot_id: to_slot.slot_id,
                        kind: VoiceLeadingConflictKind::HiddenFifth,
                        lower_voice_index: lower,
                        upper_voice_index: upper,
                        semitone_distance: u32::from(d_up.unsigned_abs()),
                        detail_zh: format!("第 {} 与第 {} 声部出现隐伏五度", lower + 1, upper + 1),
                    });
                }
            }
        }
    }

    let total_conflicts = parallel_fifths
        .saturating_add(parallel_octaves)
        .saturating_add(voice_crossings)
        .saturating_add(large_leaps)
        .saturating_add(hidden_fifths);

    let mut by_kind_counts = BTreeMap::new();
    by_kind_counts.insert(
        VoiceLeadingConflictKind::ParallelFifth
            .label_zh()
            .to_string(),
        parallel_fifths,
    );
    by_kind_counts.insert(
        VoiceLeadingConflictKind::ParallelOctave
            .label_zh()
            .to_string(),
        parallel_octaves,
    );
    by_kind_counts.insert(
        VoiceLeadingConflictKind::VoiceCrossing
            .label_zh()
            .to_string(),
        voice_crossings,
    );
    by_kind_counts.insert(
        VoiceLeadingConflictKind::LargeLeap.label_zh().to_string(),
        large_leaps,
    );
    by_kind_counts.insert(
        VoiceLeadingConflictKind::HiddenFifth.label_zh().to_string(),
        hidden_fifths,
    );

    let penalty = parallel_fifths
        .saturating_mul(18)
        .saturating_add(parallel_octaves.saturating_mul(22))
        .saturating_add(voice_crossings.saturating_mul(15))
        .saturating_add(large_leaps.saturating_mul(8))
        .saturating_add(hidden_fifths.saturating_mul(6));
    let smoothness_score = 100u32.saturating_sub(penalty).min(100) as u8;

    let summary_zh = if total_conflicts == 0 {
        format!("未检测到声部冲突，共同音 {common_tone_count} 个，顺滑度 {smoothness_score} 分")
    } else {
        format!(
            "检测到 {total_conflicts} 处声部冲突（平行五度 {parallel_fifths} / 平行八度 {parallel_octaves} / 交叉 {voice_crossings} / 大跳 {large_leaps}），顺滑度 {smoothness_score} 分"
        )
    };

    VoiceLeadingConflictStats {
        parallel_fifths,
        parallel_octaves,
        voice_crossings,
        large_leaps,
        hidden_fifths,
        total_conflicts,
        total_semitone_distance,
        common_tone_count,
        smoothness_score,
        by_kind_counts,
        details,
        summary_zh,
    }
}

fn build_candidate_chords(
    original: &WorkbenchChordSpec,
    tonic_pc: u8,
) -> Vec<(WorkbenchChordSpec, WorkbenchHarmonicFunction, &'static str)> {
    let mut out = Vec::new();
    let root = original.root_pc % 12;

    let mut inv1 = original.clone();
    inv1.inversion = (original.inversion + 1) % 3;
    inv1.canonicalize();
    out.push((
        inv1,
        WorkbenchHarmonicFunction::Tonic,
        "改用转位以减少声部平行移动",
    ));

    let tritone_sub = WorkbenchChordSpec::new((root + 6) % 12, WorkbenchChordQuality::Dominant7);
    out.push((
        tritone_sub,
        WorkbenchHarmonicFunction::Borrowed,
        "三全音替代增强低音半音趋向",
    ));

    let rel_minor_root = (root + 9) % 12;
    let rel_minor = WorkbenchChordSpec::new(rel_minor_root, WorkbenchChordQuality::Minor7);
    out.push((
        rel_minor,
        WorkbenchHarmonicFunction::Tonic,
        "关系小七和弦提供柔和色彩替代",
    ));

    let sec_dom = WorkbenchChordSpec::new((tonic_pc + 7) % 12, WorkbenchChordQuality::Sus4);
    out.push((
        sec_dom,
        WorkbenchHarmonicFunction::Dominant,
        "属挂四和弦缓和声部解决张力",
    ));

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_c_major_progression() -> Vec<ProgressionSlot> {
        vec![
            ProgressionSlot::new(
                1,
                0,
                1920,
                WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major),
                WorkbenchHarmonicFunction::Tonic,
                95,
            ),
            ProgressionSlot::new(
                2,
                1920,
                1920,
                WorkbenchChordSpec::new(5, WorkbenchChordQuality::Major),
                WorkbenchHarmonicFunction::Subdominant,
                92,
            ),
            ProgressionSlot::new(
                3,
                3840,
                1920,
                WorkbenchChordSpec::new(7, WorkbenchChordQuality::Major),
                WorkbenchHarmonicFunction::Dominant,
                94,
            ),
            ProgressionSlot::new(
                4,
                5760,
                1920,
                WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major),
                WorkbenchHarmonicFunction::Tonic,
                96,
            ),
        ]
    }

    #[test]
    fn default_bridge_uses_c_major_and_empty_stats() {
        let bridge = HarmonyWorkbenchBridge::new();
        assert_eq!(bridge.revision(), 0);
        assert!(bridge.slots().is_empty());
        assert_eq!(bridge.current_key().tonic_pc, 0);
        assert_eq!(bridge.current_key().label_zh, "C 自然大调");
        let stats = bridge.conflict_stats();
        assert_eq!(stats.total_conflicts, 0);
        assert_eq!(stats.smoothness_score, 100);
    }

    #[test]
    fn key_detection_identifies_c_major_progression() {
        let bridge = HarmonyWorkbenchBridge::from_slots(sample_c_major_progression());
        assert!(bridge.is_ok());
        if let Ok(b) = bridge {
            assert_eq!(b.current_key().tonic_pc, 0);
            assert_eq!(b.current_key().mode, WorkbenchKeyMode::Major);
            assert!(b.current_key().confidence_pct >= 60);
            assert!(b.current_key().summary_zh.contains("C 自然大调"));
        }
    }

    #[test]
    fn key_detection_identifies_a_minor_chroma() {
        let mut bridge = HarmonyWorkbenchBridge::new();
        let mut chroma = [0.0_f64; 12];
        chroma[9] = 4.0;
        chroma[0] = 3.0;
        chroma[4] = 3.2;
        chroma[2] = 2.0;
        chroma[5] = 2.1;
        chroma[7] = 1.8;
        let report = bridge.detect_key_from_chroma(&chroma);
        assert_eq!(report.tonic_pc, 9);
        assert_eq!(report.mode, WorkbenchKeyMode::NaturalMinor);
        assert!(report.label_zh.contains("A 自然小调"));
    }

    #[test]
    fn chord_spec_symbol_and_chinese_label() {
        let mut chord = WorkbenchChordSpec::new(14, WorkbenchChordQuality::Minor7);
        chord.slash_bass_pc = Some(19);
        chord.canonicalize();
        assert_eq!(chord.root_pc, 2);
        assert_eq!(chord.slash_bass_pc, Some(7));
        assert_eq!(chord.symbol(), "Dm7/G");
        assert_eq!(chord.label_zh(), "D 小七和弦（低音 G）");
    }

    #[test]
    fn voice_leading_detects_parallel_fifths_and_octaves() {
        let mut s1 = ProgressionSlot::new(
            1,
            0,
            960,
            WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major),
            WorkbenchHarmonicFunction::Tonic,
            90,
        );
        s1.voicing_midi = vec![48, 55, 60];
        let mut s2 = ProgressionSlot::new(
            2,
            960,
            960,
            WorkbenchChordSpec::new(2, WorkbenchChordQuality::Minor),
            WorkbenchHarmonicFunction::Subdominant,
            90,
        );
        s2.voicing_midi = vec![50, 57, 62];
        let stats = analyze_voice_leading_conflicts(&[s1, s2]);
        assert!(stats.parallel_fifths >= 1);
        assert!(stats.parallel_octaves >= 1);
        assert!(stats.total_conflicts >= 2);
        assert!(stats.smoothness_score < 100);
        assert!(stats.summary_zh.contains("检测到"));
    }

    #[test]
    fn voice_leading_detects_voice_crossing_and_large_leap() {
        let mut s1 = ProgressionSlot::new(
            1,
            0,
            960,
            WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major),
            WorkbenchHarmonicFunction::Tonic,
            90,
        );
        s1.voicing_midi = vec![48, 55, 64];
        let mut s2 = ProgressionSlot::new(
            2,
            960,
            960,
            WorkbenchChordSpec::new(5, WorkbenchChordQuality::Major),
            WorkbenchHarmonicFunction::Subdominant,
            90,
        );
        s2.voicing_midi = vec![60, 52, 76];
        let stats = analyze_voice_leading_conflicts(&[s1, s2]);
        assert!(stats.voice_crossings >= 1);
        assert!(stats.large_leaps >= 2);
        assert!(!stats.details.is_empty());
    }

    #[test]
    fn upsert_and_remove_slot_updates_revision_and_validation() {
        let mut bridge = HarmonyWorkbenchBridge::new();
        let bad = ProgressionSlot::new(
            9,
            0,
            0,
            WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major),
            WorkbenchHarmonicFunction::Tonic,
            80,
        );
        assert!(matches!(
            bridge.upsert_slot(bad),
            Err(HarmonyWorkbenchError::ZeroDuration)
        ));

        let good = ProgressionSlot::new(
            10,
            0,
            960,
            WorkbenchChordSpec::new(0, WorkbenchChordQuality::Major7),
            WorkbenchHarmonicFunction::Tonic,
            90,
        );
        assert_eq!(bridge.upsert_slot(good), Ok(10));
        assert_eq!(bridge.revision(), 1);
        assert_eq!(bridge.slots().len(), 1);
        assert_eq!(bridge.remove_slot(10), Ok(true));
        assert!(bridge.slots().is_empty());
        assert_eq!(bridge.remove_slot(10), Ok(false));
    }

    #[test]
    fn generate_substitutions_returns_sorted_candidates() {
        let bridge_res = HarmonyWorkbenchBridge::from_slots(sample_c_major_progression());
        assert!(bridge_res.is_ok());
        if let Ok(mut bridge) = bridge_res {
            let missing = bridge.generate_substitutions(999);
            assert!(matches!(
                missing,
                Err(HarmonyWorkbenchError::SlotNotFound { slot_id: 999 })
            ));
            let res = bridge.generate_substitutions(3);
            assert!(res.is_ok());
            if let Ok(list) = res {
                assert!(list.len() >= 3);
                for pair in list.windows(2) {
                    assert!(
                        (pair[0].conflict_delta, pair[0].semitone_cost_delta)
                            <= (pair[1].conflict_delta, pair[1].semitone_cost_delta)
                    );
                }
            }
        }
    }

    #[test]
    fn ab_audition_toggle_and_rollback_restores_original_state() {
        let bridge_res = HarmonyWorkbenchBridge::from_slots(sample_c_major_progression());
        assert!(bridge_res.is_ok());
        if let Ok(mut bridge) = bridge_res {
            let original_chord = bridge.slots()[2].chord.clone();
            let suggestions = bridge.generate_substitutions(3).unwrap_or_default();
            assert!(!suggestions.is_empty());
            let picked = suggestions[0].clone();
            let cand_chord = picked.candidate_chord.clone();

            assert_eq!(
                bridge.begin_ab_audition(picked),
                Ok(AbAuditionSlot::CandidateB)
            );
            assert!(bridge.ab_state().is_auditioning);
            assert_eq!(bridge.slots()[2].chord, cand_chord);

            assert_eq!(bridge.toggle_ab_audition(), Ok(AbAuditionSlot::OriginalA));
            assert_eq!(bridge.slots()[2].chord, original_chord);

            assert_eq!(bridge.toggle_ab_audition(), Ok(AbAuditionSlot::CandidateB));
            assert_eq!(bridge.slots()[2].chord, cand_chord);

            assert!(bridge.rollback_ab_audition().is_ok());
            assert!(!bridge.ab_state().is_auditioning);
            assert_eq!(bridge.slots()[2].chord, original_chord);
            assert_eq!(bridge.ab_state().history_rollback_count, 1);
        }
    }

    #[test]
    fn ab_audition_commit_persists_candidate_even_from_slot_a() {
        let bridge_res = HarmonyWorkbenchBridge::from_slots(sample_c_major_progression());
        assert!(bridge_res.is_ok());
        if let Ok(mut bridge) = bridge_res {
            let suggestions = bridge.generate_substitutions(2).unwrap_or_default();
            assert!(!suggestions.is_empty());
            let picked = suggestions[0].clone();
            let cand_chord = picked.candidate_chord.clone();

            assert_eq!(
                bridge.begin_ab_audition(picked),
                Ok(AbAuditionSlot::CandidateB)
            );
            assert_eq!(
                bridge.select_ab_slot(AbAuditionSlot::OriginalA),
                Ok(AbAuditionSlot::OriginalA)
            );
            assert!(bridge.commit_ab_candidate().is_ok());
            assert!(!bridge.ab_state().is_auditioning);
            assert_eq!(bridge.slots()[1].chord, cand_chord);
            assert_eq!(bridge.ab_state().history_applied_count, 1);
        }
    }

    #[test]
    fn snapshot_and_json_round_trip_preserve_state() {
        let bridge_res = HarmonyWorkbenchBridge::from_slots(sample_c_major_progression());
        assert!(bridge_res.is_ok());
        if let Ok(bridge) = bridge_res {
            let snap = bridge.snapshot();
            assert_eq!(snap.slots.len(), 4);
            assert_eq!(snap.total_duration_ticks, 7680);
            assert!(snap.status_zh.contains("C 自然大调"));

            let encoded = bridge.export_json();
            assert!(encoded.is_ok());
            if let Ok(raw) = encoded {
                let decoded = HarmonyWorkbenchBridge::import_json(&raw);
                assert!(decoded.is_ok());
                if let Ok(restored) = decoded {
                    assert_eq!(restored.slots().len(), 4);
                    assert_eq!(restored.current_key().tonic_pc, 0);
                }
            }
        }
    }
}
