use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use unbound_daw_core::bus::{Actor, TransactionBus};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::sandbox::{
    CommitSelection, PlanSandboxManager, ProposalSlot, SandboxCommitRequest, SandboxError,
    SandboxSlot,
};
use unbound_daw_core::symbolic_accomp::{
    AccompRole, AccompanimentEnsemble, AccompanimentRequest, BassPattern, DrumVoice,
    EmptyProgressionPolicy, HarmonyTexture, MAX_PROGRESSION_BARS, PitchClass, ScaleMode,
    StagedVariantSummary, StyleTemplate, SymbolicAccompError, VariantProfile, bjorklund,
    emit_variants_to_sandbox, generate_variants, preset_for_style, steps_per_bar_for_signature,
};
use unbound_daw_core::timebase::{BeatUnit, TimeSignature};

pub const DEFAULT_ACCOMP_BARS: u16 = 4;
pub const DEFAULT_ACCOMP_SEED: u64 = 2026_0421;
pub const MAX_ACCOMP_VARIANTS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolicAccompBridgeError {
    InvalidBars(u16),
    InvalidMeter(String),
    InvalidVariantCount(usize),
    NoActiveSandbox,
    SlotNotStaged(ProposalSlot),
    EmptyRoleSelection,
    EmptyCommitLabel,
    CannotUndo,
    GenerationFailed(String),
    SandboxBlocked(String),
    GateWarningRequiresConfirmation(String),
    BusCommitFailed(String),
}

impl fmt::Display for SymbolicAccompBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBars(bars) => write!(
                f,
                "伴奏小节数必须在 1 至 {} 之间，当前为 {}",
                MAX_PROGRESSION_BARS, bars
            ),
            Self::InvalidMeter(detail) => write!(f, "无效的拍号设置：{}", detail),
            Self::InvalidVariantCount(count) => write!(
                f,
                "生成方案数量必须在 1 至 {} 之间，当前为 {}",
                MAX_ACCOMP_VARIANTS, count
            ),
            Self::NoActiveSandbox => f.write_str("尚未生成符号伴奏候选方案，无法执行沙盒操作"),
            Self::SlotNotStaged(slot) => {
                write!(
                    f,
                    "{}尚未暂存候选伴奏，无法切换或提交",
                    proposal_slot_label_zh(*slot)
                )
            }
            Self::EmptyRoleSelection => f.write_str("请至少勾选一个伴奏声部后再提交"),
            Self::EmptyCommitLabel => f.write_str("提交说明不能为空"),
            Self::CannotUndo => f.write_str("当前没有可撤销的伴奏提交记录"),
            Self::GenerationFailed(detail) => write!(f, "符号伴奏生成失败：{}", detail),
            Self::SandboxBlocked(detail) => write!(f, "沙盒门禁拦截：{}", detail),
            Self::GateWarningRequiresConfirmation(detail) => {
                write!(f, "声学门禁存在软告警，请确认后重试：{}", detail)
            }
            Self::BusCommitFailed(detail) => write!(f, "工程事务提交失败：{}", detail),
        }
    }
}

impl std::error::Error for SymbolicAccompBridgeError {}

impl From<SymbolicAccompError> for SymbolicAccompBridgeError {
    fn from(value: SymbolicAccompError) -> Self {
        Self::GenerationFailed(value.to_string())
    }
}

impl From<SandboxError> for SymbolicAccompBridgeError {
    fn from(value: SandboxError) -> Self {
        match value {
            SandboxError::GateWarningRequiresConfirmation { slot, .. } => {
                Self::GateWarningRequiresConfirmation(format!(
                    "{}的候选伴奏触发声学软告警，需开启确认开关后才能提交",
                    proposal_slot_label_zh(slot)
                ))
            }
            SandboxError::HardGateBlocked { slot, .. } => Self::SandboxBlocked(format!(
                "{}触发声学硬拦截，已锁定提交以保护听感与电平安全",
                proposal_slot_label_zh(slot)
            )),
            SandboxError::SlotNotOpen(slot) => Self::SlotNotStaged(slot),
            SandboxError::EmptyProposal(slot) => Self::SlotNotStaged(slot),
            SandboxError::EmptySelection => Self::EmptyRoleSelection,
            SandboxError::RebaseConflict(report) => Self::SandboxBlocked(format!(
                "工程版本已推进至第 {} 版，检测到 {} 处冲突，请重新生成提案",
                report.current_revision.get(),
                report.conflicts.len()
            )),
            other => Self::SandboxBlocked(other.to_string()),
        }
    }
}

#[must_use]
pub const fn tonic_label_zh(tonic: PitchClass) -> &'static str {
    match tonic.get() {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

#[must_use]
pub const fn scale_mode_label_zh(mode: ScaleMode) -> &'static str {
    match mode {
        ScaleMode::Ionian => "自然大调（伊奥尼亚）",
        ScaleMode::Dorian => "多利亚调式",
        ScaleMode::Phrygian => "弗里几亚调式",
        ScaleMode::Lydian => "利底亚调式",
        ScaleMode::Mixolydian => "混合利底亚调式",
        ScaleMode::Aeolian => "自然小调（爱奥尼亚）",
        ScaleMode::Locrian => "洛克里亚调式",
        ScaleMode::HarmonicMinor => "和声小调",
    }
}

#[must_use]
pub const fn style_label_zh(style: StyleTemplate) -> &'static str {
    match style {
        StyleTemplate::Pop => "流行",
        StyleTemplate::Rock => "摇滚",
        StyleTemplate::Jazz => "爵士",
        StyleTemplate::LoFi => "低保真氛围",
        StyleTemplate::Cinematic => "电影配乐",
        StyleTemplate::Edm => "电子舞曲",
        StyleTemplate::Funk => "放克律动",
        StyleTemplate::Trap => "陷阱说唱",
        StyleTemplate::OddMeter => "奇数拍实验",
    }
}

#[must_use]
pub const fn harmony_texture_label_zh(texture: HarmonyTexture) -> &'static str {
    match texture {
        HarmonyTexture::BlockChords => "柱式和弦",
        HarmonyTexture::ArpeggioUpDown => "上下行琶音",
        HarmonyTexture::CompingSyncopated => "切分节奏伴奏",
        HarmonyTexture::SustainedPad => "长音铺底",
    }
}

#[must_use]
pub const fn bass_pattern_label_zh(pattern: BassPattern) -> &'static str {
    match pattern {
        BassPattern::RootOctave => "根音八度",
        BassPattern::WalkingPassing => "行走经过音",
        BassPattern::SyncopatedFunk => "切分放克",
        BassPattern::SubPedal => "超低音持续",
    }
}

#[must_use]
pub const fn role_label_zh(role: AccompRole) -> &'static str {
    match role {
        AccompRole::Drums => "鼓组",
        AccompRole::Bass => "贝斯",
        AccompRole::Harmony => "和声",
        AccompRole::Arpeggio => "琶音层",
    }
}

#[must_use]
pub const fn drum_voice_label_zh(voice: DrumVoice) -> &'static str {
    match voice {
        DrumVoice::Kick => "底鼓",
        DrumVoice::Snare => "军鼓",
        DrumVoice::Clap => "拍手",
        DrumVoice::ClosedHat => "闭镲",
        DrumVoice::OpenHat => "开镲",
        DrumVoice::Percussion => "打击乐",
    }
}

#[must_use]
pub const fn slot_label_zh(slot: SandboxSlot) -> &'static str {
    match slot {
        SandboxSlot::Baseline => "原曲基线",
        SandboxSlot::ProposalA => "方案 A",
        SandboxSlot::ProposalB => "方案 B",
        SandboxSlot::ProposalC => "方案 C",
    }
}

#[must_use]
pub const fn proposal_slot_label_zh(slot: ProposalSlot) -> &'static str {
    match slot {
        ProposalSlot::ProposalA => "方案 A",
        ProposalSlot::ProposalB => "方案 B",
        ProposalSlot::ProposalC => "方案 C",
    }
}

#[must_use]
pub const fn variant_profile_label_zh(profile: VariantProfile) -> &'static str {
    match profile {
        VariantProfile::CleanGroove => "简洁律动",
        VariantProfile::SyncopatedAdvance => "切分进阶",
        VariantProfile::LushTexture => "饱满织体",
    }
}

#[must_use]
pub const fn density_delta_for_slot(slot: SandboxSlot) -> i8 {
    match slot {
        SandboxSlot::Baseline | SandboxSlot::ProposalA => 0,
        SandboxSlot::ProposalB => 1,
        SandboxSlot::ProposalC => 2,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccompPresetSelection {
    pub tonic: PitchClass,
    pub scale_mode: ScaleMode,
    pub style: StyleTemplate,
    pub harmony_texture: HarmonyTexture,
    pub bass_pattern: BassPattern,
    pub meter_numerator: u8,
    pub meter_beat_unit: BeatUnit,
    pub bars: u16,
    pub seed: u64,
    pub include_arpeggio_layer: bool,
    pub enable_phrase_fills: bool,
}

impl Default for AccompPresetSelection {
    fn default() -> Self {
        Self {
            tonic: PitchClass::C,
            scale_mode: ScaleMode::Ionian,
            style: StyleTemplate::Pop,
            harmony_texture: HarmonyTexture::BlockChords,
            bass_pattern: BassPattern::RootOctave,
            meter_numerator: 4,
            meter_beat_unit: BeatUnit::Quarter,
            bars: DEFAULT_ACCOMP_BARS,
            seed: DEFAULT_ACCOMP_SEED,
            include_arpeggio_layer: false,
            enable_phrase_fills: true,
        }
    }
}

impl AccompPresetSelection {
    pub fn validate(&self) -> Result<TimeSignature, SymbolicAccompBridgeError> {
        if self.bars == 0 || self.bars > MAX_PROGRESSION_BARS {
            return Err(SymbolicAccompBridgeError::InvalidBars(self.bars));
        }
        TimeSignature::new(self.meter_numerator, self.meter_beat_unit)
            .map_err(|err| SymbolicAccompBridgeError::InvalidMeter(err.to_string()))
    }

    pub fn to_request(&self) -> Result<AccompanimentRequest, SymbolicAccompBridgeError> {
        let time_signature = self.validate()?;
        Ok(AccompanimentRequest {
            tonic: self.tonic,
            scale_mode: self.scale_mode,
            time_signature,
            style: self.style,
            harmony_texture: self.harmony_texture,
            bass_pattern: self.bass_pattern,
            bars: self.bars,
            seed: self.seed,
            chord_progression: Vec::new(),
            empty_progression_policy: EmptyProgressionPolicy::AutoSynthesize,
            include_arpeggio_layer: self.include_arpeggio_layer,
            enable_phrase_fills: self.enable_phrase_fills,
        })
    }

    #[must_use]
    pub fn summary_zh(&self) -> String {
        format!(
            "{} {} · {} · {} · {} · {}/{} · {} 小节",
            tonic_label_zh(self.tonic),
            scale_mode_label_zh(self.scale_mode),
            style_label_zh(self.style),
            harmony_texture_label_zh(self.harmony_texture),
            bass_pattern_label_zh(self.bass_pattern),
            self.meter_numerator,
            self.meter_beat_unit.denominator(),
            self.bars
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanLayerSnapshot {
    pub voice: DrumVoice,
    pub label_zh: &'static str,
    pub pulses: usize,
    pub steps: usize,
    pub rotation: usize,
    pub steps_mask: Vec<bool>,
    pub active_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPatternSnapshot {
    pub style: StyleTemplate,
    pub style_label_zh: &'static str,
    pub steps_per_bar: usize,
    pub swing_percent: u8,
    pub ghost_probability_pct: u8,
    pub base_velocity: u8,
    pub density_delta: i8,
    pub layers: Vec<EuclideanLayerSnapshot>,
}

impl EuclideanPatternSnapshot {
    #[must_use]
    pub fn total_hits_per_bar(&self) -> usize {
        self.layers.iter().map(|layer| layer.active_count).sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccompVariantSnapshot {
    pub slot: ProposalSlot,
    pub slot_label_zh: &'static str,
    pub profile: VariantProfile,
    pub profile_label_zh: &'static str,
    pub drum_track_id: TrackId,
    pub bass_track_id: TrackId,
    pub harmony_track_id: TrackId,
    pub in_scale_ratio: f64,
    pub kick_bass_alignment_ratio: f64,
    pub avg_voice_leading_semitones: f64,
    pub parallel_violations: usize,
    pub event_counts_by_role: BTreeMap<AccompRole, usize>,
    pub drum_events: usize,
    pub bass_events: usize,
    pub harmony_events: usize,
    pub arpeggio_events: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccompCommitOutcome {
    pub slot: ProposalSlot,
    pub committed_roles: BTreeSet<AccompRole>,
    pub partial: bool,
    pub applied_hunk_count: usize,
    pub total_hunk_count: usize,
    pub rebased: bool,
    pub gate_warning_acknowledged: bool,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SymbolicAccompBridgeSnapshot {
    pub selection: AccompPresetSelection,
    pub selection_summary_zh: String,
    pub active_slot: SandboxSlot,
    pub active_slot_label_zh: &'static str,
    pub euclidean: EuclideanPatternSnapshot,
    pub variants: Vec<AccompVariantSnapshot>,
    pub selected_roles: BTreeSet<AccompRole>,
    pub can_undo: bool,
    pub status_summary_zh: String,
}

#[derive(Debug)]
pub struct SymbolicAccompBridge {
    selection: AccompPresetSelection,
    sandbox: Option<PlanSandboxManager>,
    staged_variants: Vec<StagedVariantSummary>,
    cached_ensembles: Vec<AccompanimentEnsemble>,
    selected_roles: BTreeSet<AccompRole>,
    last_status_zh: String,
}

impl Default for SymbolicAccompBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolicAccompBridge {
    #[must_use]
    pub fn new() -> Self {
        let mut selected_roles = BTreeSet::new();
        selected_roles.insert(AccompRole::Drums);
        selected_roles.insert(AccompRole::Bass);
        selected_roles.insert(AccompRole::Harmony);
        Self {
            selection: AccompPresetSelection::default(),
            sandbox: None,
            staged_variants: Vec::new(),
            cached_ensembles: Vec::new(),
            selected_roles,
            last_status_zh: "就绪：请选择调式、风格与织体并生成伴奏方案".to_owned(),
        }
    }

    #[must_use]
    pub fn selection(&self) -> &AccompPresetSelection {
        &self.selection
    }

    pub fn set_tonic(&mut self, tonic: PitchClass) {
        self.selection.tonic = tonic;
        self.last_status_zh = format!("已切换主音为 {}", tonic_label_zh(tonic));
    }

    pub fn set_scale_mode(&mut self, mode: ScaleMode) {
        self.selection.scale_mode = mode;
        self.last_status_zh = format!("已切换调式为 {}", scale_mode_label_zh(mode));
    }

    pub fn set_style(&mut self, style: StyleTemplate) {
        self.selection.style = style;
        self.last_status_zh = format!("已切换律动风格为 {}", style_label_zh(style));
    }

    pub fn set_harmony_texture(&mut self, texture: HarmonyTexture) {
        self.selection.harmony_texture = texture;
        self.last_status_zh = format!("已切换和声织体为 {}", harmony_texture_label_zh(texture));
    }

    pub fn set_bass_pattern(&mut self, pattern: BassPattern) {
        self.selection.bass_pattern = pattern;
        self.last_status_zh = format!("已切换贝斯律动为 {}", bass_pattern_label_zh(pattern));
    }

    pub fn set_bars(&mut self, bars: u16) -> Result<(), SymbolicAccompBridgeError> {
        if bars == 0 || bars > MAX_PROGRESSION_BARS {
            return Err(SymbolicAccompBridgeError::InvalidBars(bars));
        }
        self.selection.bars = bars;
        self.last_status_zh = format!("已设置伴奏长度为 {} 小节", bars);
        Ok(())
    }

    pub fn set_meter(
        &mut self,
        numerator: u8,
        beat_unit: BeatUnit,
    ) -> Result<(), SymbolicAccompBridgeError> {
        let _ts = TimeSignature::new(numerator, beat_unit)
            .map_err(|err| SymbolicAccompBridgeError::InvalidMeter(err.to_string()))?;
        self.selection.meter_numerator = numerator;
        self.selection.meter_beat_unit = beat_unit;
        self.last_status_zh = format!("已切换拍号为 {}/{}", numerator, beat_unit.denominator());
        Ok(())
    }

    pub fn set_seed(&mut self, seed: u64) {
        self.selection.seed = seed;
        self.last_status_zh = format!("已更新随机种子为 {}", seed);
    }

    pub fn set_include_arpeggio_layer(&mut self, enabled: bool) {
        self.selection.include_arpeggio_layer = enabled;
        self.last_status_zh = if enabled {
            "已启用额外琶音织体层".to_owned()
        } else {
            "已关闭额外琶音织体层".to_owned()
        };
    }

    pub fn set_enable_phrase_fills(&mut self, enabled: bool) {
        self.selection.enable_phrase_fills = enabled;
        self.last_status_zh = if enabled {
            "已启用乐句末尾加花".to_owned()
        } else {
            "已关闭乐句末尾加花".to_owned()
        };
    }

    pub fn apply_preset_selection(
        &mut self,
        selection: AccompPresetSelection,
    ) -> Result<(), SymbolicAccompBridgeError> {
        let _ts = selection.validate()?;
        self.selection = selection;
        self.last_status_zh = format!("已应用预设：{}", self.selection.summary_zh());
        Ok(())
    }

    pub fn euclidean_snapshot(
        &self,
        density_delta: i8,
    ) -> Result<EuclideanPatternSnapshot, SymbolicAccompBridgeError> {
        let ts = self.selection.validate()?;
        let steps = steps_per_bar_for_signature(ts);
        let spec = preset_for_style(self.selection.style, steps);
        let adjust = |base: usize| -> usize {
            let shifted = (base as isize) + isize::from(density_delta);
            shifted.clamp(1, steps as isize) as usize
        };

        let snare_voice = if matches!(
            self.selection.style,
            StyleTemplate::Edm | StyleTemplate::Trap
        ) {
            DrumVoice::Clap
        } else {
            DrumVoice::Snare
        };

        let raw_layers = [
            (
                DrumVoice::Kick,
                adjust(spec.kick_pulses),
                spec.kick_rotation,
            ),
            (
                snare_voice,
                spec.snare_pulses.clamp(1, steps),
                spec.snare_rotation,
            ),
            (
                DrumVoice::ClosedHat,
                adjust(spec.hat_pulses),
                spec.hat_rotation,
            ),
            (
                DrumVoice::Percussion,
                adjust(spec.perc_pulses),
                spec.perc_rotation,
            ),
        ];

        let mut layers = Vec::with_capacity(raw_layers.len());
        for (voice, pulses, rotation) in raw_layers {
            let steps_mask = bjorklund(pulses, steps, rotation)?;
            let active_count = steps_mask.iter().filter(|&&hit| hit).count();
            layers.push(EuclideanLayerSnapshot {
                voice,
                label_zh: drum_voice_label_zh(voice),
                pulses,
                steps,
                rotation,
                steps_mask,
                active_count,
            });
        }

        Ok(EuclideanPatternSnapshot {
            style: self.selection.style,
            style_label_zh: style_label_zh(self.selection.style),
            steps_per_bar: steps,
            swing_percent: spec.swing_percent,
            ghost_probability_pct: spec.ghost_probability_pct,
            base_velocity: spec.base_velocity,
            density_delta,
            layers,
        })
    }

    pub fn euclidean_snapshot_for_slot(
        &self,
        slot: SandboxSlot,
    ) -> Result<EuclideanPatternSnapshot, SymbolicAccompBridgeError> {
        self.euclidean_snapshot(density_delta_for_slot(slot))
    }

    pub fn stage_variants(
        &mut self,
        bus: &TransactionBus,
        config: &SandboxEmitConfig,
        registry: &dyn NodeRegistry,
        variant_count: usize,
    ) -> Result<Vec<AccompVariantSnapshot>, SymbolicAccompBridgeError> {
        if variant_count == 0 || variant_count > MAX_ACCOMP_VARIANTS {
            return Err(SymbolicAccompBridgeError::InvalidVariantCount(
                variant_count,
            ));
        }

        let request = self.selection.to_request()?;
        let ensembles = generate_variants(&request, variant_count)?;
        let mut manager = PlanSandboxManager::from_bus(bus);
        let summaries = emit_variants_to_sandbox(&mut manager, &ensembles, config, registry)?;

        if let Some(first) = summaries.first() {
            let _ = manager.select_active_slot(first.slot.as_sandbox_slot());
        }

        self.sandbox = Some(manager);
        self.staged_variants = summaries;
        self.cached_ensembles = ensembles;

        let snapshots = self.build_variant_snapshots();
        self.last_status_zh = format!(
            "已生成 {} 套符号伴奏候选方案，当前预览：{}",
            snapshots.len(),
            slot_label_zh(self.active_slot())
        );
        Ok(snapshots)
    }

    pub fn switch_preview_slot(
        &mut self,
        slot: SandboxSlot,
    ) -> Result<(), SymbolicAccompBridgeError> {
        let manager = self
            .sandbox
            .as_mut()
            .ok_or(SymbolicAccompBridgeError::NoActiveSandbox)?;
        manager.select_active_slot(slot)?;
        self.last_status_zh = format!("已切换预览槽位至{}", slot_label_zh(slot));
        Ok(())
    }

    #[must_use]
    pub fn active_slot(&self) -> SandboxSlot {
        self.sandbox
            .as_ref()
            .map(PlanSandboxManager::active_slot)
            .unwrap_or(SandboxSlot::Baseline)
    }

    pub fn active_preview_snapshot(&self) -> Result<Arc<Project>, SymbolicAccompBridgeError> {
        let manager = self
            .sandbox
            .as_ref()
            .ok_or(SymbolicAccompBridgeError::NoActiveSandbox)?;
        Ok(manager.active_snapshot())
    }

    pub fn toggle_role_selection(&mut self, role: AccompRole) -> bool {
        if self.selected_roles.contains(&role) {
            self.selected_roles.remove(&role);
            self.last_status_zh = format!("已取消勾选{}声部", role_label_zh(role));
            false
        } else {
            self.selected_roles.insert(role);
            self.last_status_zh = format!("已勾选{}声部", role_label_zh(role));
            true
        }
    }

    pub fn set_selected_roles(&mut self, roles: BTreeSet<AccompRole>) {
        self.selected_roles = roles;
        self.last_status_zh = format!("已更新待提交声部，共 {} 项", self.selected_roles.len());
    }

    #[must_use]
    pub fn selected_roles(&self) -> &BTreeSet<AccompRole> {
        &self.selected_roles
    }

    pub fn commit_single_role(
        &mut self,
        bus: &mut TransactionBus,
        slot: ProposalSlot,
        role: AccompRole,
        actor: Actor,
        label_zh: &str,
        allow_gate_warning: bool,
        registry: &dyn NodeRegistry,
    ) -> Result<AccompCommitOutcome, SymbolicAccompBridgeError> {
        let mut roles = BTreeSet::new();
        roles.insert(role);
        self.commit_roles_internal(
            bus,
            slot,
            &roles,
            actor,
            label_zh,
            allow_gate_warning,
            registry,
        )
    }

    pub fn commit_selected_roles(
        &mut self,
        bus: &mut TransactionBus,
        slot: ProposalSlot,
        actor: Actor,
        label_zh: &str,
        allow_gate_warning: bool,
        registry: &dyn NodeRegistry,
    ) -> Result<AccompCommitOutcome, SymbolicAccompBridgeError> {
        let roles = self.selected_roles.clone();
        self.commit_roles_internal(
            bus,
            slot,
            &roles,
            actor,
            label_zh,
            allow_gate_warning,
            registry,
        )
    }

    fn commit_roles_internal(
        &mut self,
        bus: &mut TransactionBus,
        slot: ProposalSlot,
        roles: &BTreeSet<AccompRole>,
        actor: Actor,
        label_zh: &str,
        allow_gate_warning: bool,
        registry: &dyn NodeRegistry,
    ) -> Result<AccompCommitOutcome, SymbolicAccompBridgeError> {
        if roles.is_empty() {
            return Err(SymbolicAccompBridgeError::EmptyRoleSelection);
        }
        let trimmed_label = label_zh.trim();
        if trimmed_label.is_empty() {
            return Err(SymbolicAccompBridgeError::EmptyCommitLabel);
        }
        let summary = self
            .staged_variants
            .iter()
            .find(|item| item.slot == slot)
            .ok_or(SymbolicAccompBridgeError::SlotNotStaged(slot))?
            .clone();

        let mut selected_track_ids = BTreeSet::new();
        for role in roles {
            match role {
                AccompRole::Drums => {
                    selected_track_ids.insert(summary.drum_track_id);
                }
                AccompRole::Bass => {
                    selected_track_ids.insert(summary.bass_track_id);
                }
                AccompRole::Harmony | AccompRole::Arpeggio => {
                    selected_track_ids.insert(summary.harmony_track_id);
                }
            }
        }

        let tx_id = bus
            .snapshot()
            .id_allocator
            .clone()
            .allocate_transaction()
            .map_err(|err| SymbolicAccompBridgeError::BusCommitFailed(err.to_string()))?;

        let label = NonEmptyString::new(trimmed_label)
            .map_err(|_| SymbolicAccompBridgeError::EmptyCommitLabel)?;

        let manager = self
            .sandbox
            .as_mut()
            .ok_or(SymbolicAccompBridgeError::NoActiveSandbox)?;

        let outcome = manager.commit_proposal(
            bus,
            SandboxCommitRequest {
                slot,
                transaction_id: tx_id,
                actor,
                label,
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::new(),
                    selected_track_ids,
                },
                allow_gate_warning,
                gate_verdict_override: None,
            },
            registry,
        )?;

        let role_names: Vec<&'static str> = roles.iter().map(|r| role_label_zh(*r)).collect();
        let status_summary_zh = format!(
            "已从{}提交声部（{}），共写入 {} 个变更块",
            proposal_slot_label_zh(slot),
            role_names.join("、"),
            outcome.applied_hunk_ids.len()
        );
        self.last_status_zh = status_summary_zh.clone();

        Ok(AccompCommitOutcome {
            slot,
            committed_roles: roles.clone(),
            partial: outcome.partial,
            applied_hunk_count: outcome.applied_hunk_ids.len(),
            total_hunk_count: outcome.total_hunk_count,
            rebased: outcome.rebased,
            gate_warning_acknowledged: outcome.gate_warning_acknowledged,
            status_summary_zh,
        })
    }

    pub fn undo_last_commit(
        &mut self,
        bus: &mut TransactionBus,
    ) -> Result<String, SymbolicAccompBridgeError> {
        if !bus.can_undo() {
            return Err(SymbolicAccompBridgeError::CannotUndo);
        }
        let outcome = bus
            .undo()
            .map_err(|err| SymbolicAccompBridgeError::BusCommitFailed(err.to_string()))?;
        let message = format!(
            "已撤销最近一次提交，工程回到第 {} 版",
            outcome.revision.get()
        );
        self.last_status_zh = message.clone();
        Ok(message)
    }

    pub fn discard_all_proposals(&mut self) {
        if let Some(manager) = self.sandbox.as_mut() {
            manager.discard_all();
        }
        self.sandbox = None;
        self.staged_variants.clear();
        self.cached_ensembles.clear();
        self.last_status_zh = "已丢弃全部候选伴奏方案，恢复原曲基线".to_owned();
    }

    pub fn snapshot(
        &self,
        bus: &TransactionBus,
    ) -> Result<SymbolicAccompBridgeSnapshot, SymbolicAccompBridgeError> {
        let active_slot = self.active_slot();
        let euclidean = self.euclidean_snapshot_for_slot(active_slot)?;
        Ok(SymbolicAccompBridgeSnapshot {
            selection: self.selection.clone(),
            selection_summary_zh: self.selection.summary_zh(),
            active_slot,
            active_slot_label_zh: slot_label_zh(active_slot),
            euclidean,
            variants: self.build_variant_snapshots(),
            selected_roles: self.selected_roles.clone(),
            can_undo: bus.can_undo(),
            status_summary_zh: self.last_status_zh.clone(),
        })
    }

    fn build_variant_snapshots(&self) -> Vec<AccompVariantSnapshot> {
        let mut out = Vec::with_capacity(self.staged_variants.len());
        for (summary, ensemble) in self
            .staged_variants
            .iter()
            .zip(self.cached_ensembles.iter())
        {
            let arpeggio_events = ensemble
                .arpeggio
                .as_ref()
                .map(|stream| stream.events.len())
                .unwrap_or(0);
            out.push(AccompVariantSnapshot {
                slot: summary.slot,
                slot_label_zh: proposal_slot_label_zh(summary.slot),
                profile: ensemble.profile,
                profile_label_zh: variant_profile_label_zh(ensemble.profile),
                drum_track_id: summary.drum_track_id,
                bass_track_id: summary.bass_track_id,
                harmony_track_id: summary.harmony_track_id,
                in_scale_ratio: ensemble.quality.in_scale_ratio,
                kick_bass_alignment_ratio: ensemble.quality.kick_bass_alignment_ratio,
                avg_voice_leading_semitones: ensemble
                    .quality
                    .voice_leading
                    .average_semitone_movement,
                parallel_violations: ensemble
                    .quality
                    .voice_leading
                    .parallel_fifth_or_octave_violations,
                event_counts_by_role: ensemble.quality.event_counts_by_role.clone(),
                drum_events: ensemble.drums.events.len(),
                bass_events: ensemble.bass.events.len(),
                harmony_events: ensemble.harmony.events.len(),
                arpeggio_events,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::acoustic::{
        AcousticGateProfile, AcousticGateVerdict, GateFinding, GateFindingSeverity,
        GateVerdictStatus,
    };
    use unbound_daw_core::bus::HistoryConfig;
    use unbound_daw_core::patch::{NodeKindId, NodeSpec, StaticNodeRegistry};
    use unbound_daw_core::persistence::encode_json;
    use unbound_daw_core::timebase::{BpmMilli, Tick, Timebase};

    fn make_test_registry() -> Result<(StaticNodeRegistry, NodeKindId), String> {
        let kind = NodeKindId::new("inst.test_synth").map_err(|e| e.to_string())?;
        let mut registry = StaticNodeRegistry::new();
        registry.register(NodeSpec {
            kind: kind.clone(),
            display_name: NonEmptyString::new("测试合成器").map_err(|e| e.to_string())?,
            ports: Vec::new(),
            params: Vec::new(),
        });
        Ok((registry, kind))
    }

    fn make_test_bus() -> Result<TransactionBus, String> {
        let timebase = Timebase::new(
            48_000,
            BpmMilli::new(120_000).map_err(|e| e.to_string())?,
            TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let project = Project::new("符号伴奏测试工程", timebase).map_err(|e| e.to_string())?;
        Ok(TransactionBus::new(project, HistoryConfig::default()))
    }

    fn make_emit_config(kind: &NodeKindId) -> Result<SandboxEmitConfig, String> {
        Ok(SandboxEmitConfig {
            actor: Actor::Assistant,
            tool_name: NonEmptyString::new("symbolic_accomp_bridge").map_err(|e| e.to_string())?,
            clip_start_tick: Tick::new(0),
            drum_node_kind: kind.clone(),
            bass_node_kind: kind.clone(),
            harmony_node_kind: kind.clone(),
        })
    }

    #[test]
    fn preset_selection_defaults_and_chinese_labels() {
        let bridge = SymbolicAccompBridge::new();
        let sel = bridge.selection();
        assert_eq!(sel.tonic, PitchClass::C);
        assert_eq!(sel.scale_mode, ScaleMode::Ionian);
        assert_eq!(sel.style, StyleTemplate::Pop);
        assert_eq!(sel.harmony_texture, HarmonyTexture::BlockChords);
        assert_eq!(sel.bass_pattern, BassPattern::RootOctave);
        assert_eq!(sel.bars, DEFAULT_ACCOMP_BARS);
        assert_eq!(scale_mode_label_zh(ScaleMode::Dorian), "多利亚调式");
        assert_eq!(style_label_zh(StyleTemplate::LoFi), "低保真氛围");
        assert_eq!(
            harmony_texture_label_zh(HarmonyTexture::CompingSyncopated),
            "切分节奏伴奏"
        );
        assert_eq!(
            bass_pattern_label_zh(BassPattern::SyncopatedFunk),
            "切分放克"
        );
        assert_eq!(role_label_zh(AccompRole::Drums), "鼓组");
        assert!(sel.summary_zh().contains("流行"));
        assert!(sel.summary_zh().contains("柱式和弦"));
    }

    #[test]
    fn preset_selection_validation_rejects_invalid_bars_and_meter() {
        let mut bridge = SymbolicAccompBridge::new();
        assert_eq!(
            bridge.set_bars(0),
            Err(SymbolicAccompBridgeError::InvalidBars(0))
        );
        assert_eq!(
            bridge.set_bars(MAX_PROGRESSION_BARS + 1),
            Err(SymbolicAccompBridgeError::InvalidBars(
                MAX_PROGRESSION_BARS + 1
            ))
        );
        assert!(bridge.set_bars(8).is_ok());
        assert!(bridge.set_meter(0, BeatUnit::Quarter).is_err());
        assert!(bridge.set_meter(7, BeatUnit::Eighth).is_ok());
        assert_eq!(bridge.selection().meter_numerator, 7);
    }

    #[test]
    fn euclidean_snapshot_classic_pop_and_odd_meter_deterministic() -> Result<(), String> {
        let mut bridge = SymbolicAccompBridge::new();
        let snap1 = bridge.euclidean_snapshot(0).map_err(|e| e.to_string())?;
        let snap2 = bridge.euclidean_snapshot(0).map_err(|e| e.to_string())?;
        assert_eq!(snap1, snap2);
        assert_eq!(snap1.steps_per_bar, 16);
        assert_eq!(snap1.layers.len(), 4);
        assert_eq!(snap1.layers[0].label_zh, "底鼓");
        assert_eq!(snap1.layers[0].active_count, snap1.layers[0].pulses);

        bridge
            .set_meter(7, BeatUnit::Eighth)
            .map_err(|e| e.to_string())?;
        bridge.set_style(StyleTemplate::OddMeter);
        let odd = bridge.euclidean_snapshot(0).map_err(|e| e.to_string())?;
        assert_eq!(odd.steps_per_bar, 14);
        assert_eq!(odd.style_label_zh, "奇数拍实验");
        assert!(odd.total_hits_per_bar() > 0);
        Ok(())
    }

    #[test]
    fn euclidean_snapshot_applies_density_delta_per_slot() -> Result<(), String> {
        let bridge = SymbolicAccompBridge::new();
        let a = bridge
            .euclidean_snapshot_for_slot(SandboxSlot::ProposalA)
            .map_err(|e| e.to_string())?;
        let b = bridge
            .euclidean_snapshot_for_slot(SandboxSlot::ProposalB)
            .map_err(|e| e.to_string())?;
        let c = bridge
            .euclidean_snapshot_for_slot(SandboxSlot::ProposalC)
            .map_err(|e| e.to_string())?;
        assert_eq!(a.density_delta, 0);
        assert_eq!(b.density_delta, 1);
        assert_eq!(c.density_delta, 2);
        assert!(b.total_hits_per_bar() >= a.total_hits_per_bar());
        assert!(c.total_hits_per_bar() >= b.total_hits_per_bar());
        Ok(())
    }

    #[test]
    fn stage_three_variants_and_switch_preview_slots() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;
        let mut bridge = SymbolicAccompBridge::new();
        bridge.set_style(StyleTemplate::Funk);
        bridge.set_scale_mode(ScaleMode::Dorian);
        bridge.set_harmony_texture(HarmonyTexture::CompingSyncopated);
        bridge.set_bass_pattern(BassPattern::SyncopatedFunk);
        bridge.set_include_arpeggio_layer(true);

        let variants = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 3)
            .map_err(|e| e.to_string())?;
        assert_eq!(variants.len(), 3);
        assert_eq!(variants[0].slot, ProposalSlot::ProposalA);
        assert_eq!(variants[1].slot, ProposalSlot::ProposalB);
        assert_eq!(variants[2].slot, ProposalSlot::ProposalC);
        assert_eq!(variants[0].profile_label_zh, "简洁律动");
        assert_eq!(variants[1].profile_label_zh, "切分进阶");
        assert_eq!(variants[2].profile_label_zh, "饱满织体");
        assert_eq!(variants[0].parallel_violations, 0);
        assert!(variants[0].drum_events > 0);
        assert!(variants[0].bass_events > 0);
        assert!(variants[0].harmony_events > 0);

        bridge
            .switch_preview_slot(SandboxSlot::ProposalB)
            .map_err(|e| e.to_string())?;
        assert_eq!(bridge.active_slot(), SandboxSlot::ProposalB);
        let preview_b = bridge
            .active_preview_snapshot()
            .map_err(|e| e.to_string())?;
        assert!(preview_b.tracks.contains_key(&variants[1].drum_track_id));

        bridge
            .switch_preview_slot(SandboxSlot::Baseline)
            .map_err(|e| e.to_string())?;
        let preview_base = bridge
            .active_preview_snapshot()
            .map_err(|e| e.to_string())?;
        assert!(preview_base.tracks.is_empty());
        Ok(())
    }

    #[test]
    fn stage_variants_rejects_invalid_count() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;
        let mut bridge = SymbolicAccompBridge::new();
        assert_eq!(
            bridge.stage_variants(&bus, &emit_cfg, &registry, 0),
            Err(SymbolicAccompBridgeError::InvalidVariantCount(0))
        );
        assert_eq!(
            bridge.stage_variants(&bus, &emit_cfg, &registry, 4),
            Err(SymbolicAccompBridgeError::InvalidVariantCount(4))
        );
        Ok(())
    }

    #[test]
    fn commit_single_role_drums_only_and_undo_restores_baseline() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let mut bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;
        let baseline_rev = bus.revision();
        let baseline_json = encode_json(&*bus.snapshot()).map_err(|e| e.to_string())?;

        let mut bridge = SymbolicAccompBridge::new();
        let variants = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 2)
            .map_err(|e| e.to_string())?;
        let v0 = &variants[0];

        let outcome = bridge
            .commit_single_role(
                &mut bus,
                ProposalSlot::ProposalA,
                AccompRole::Drums,
                Actor::Assistant,
                "仅提交鼓组声部",
                false,
                &registry,
            )
            .map_err(|e| e.to_string())?;
        assert!(outcome.partial);
        assert!(outcome.committed_roles.contains(&AccompRole::Drums));
        assert!(outcome.status_summary_zh.contains("鼓组"));

        let after_commit = bus.snapshot();
        assert!(after_commit.tracks.contains_key(&v0.drum_track_id));
        assert!(!after_commit.tracks.contains_key(&v0.bass_track_id));
        assert!(!after_commit.tracks.contains_key(&v0.harmony_track_id));

        let undo_msg = bridge
            .undo_last_commit(&mut bus)
            .map_err(|e| e.to_string())?;
        assert!(undo_msg.contains("已撤销"));
        let mut restored = (*bus.snapshot()).clone();
        restored.revision = baseline_rev;
        let restored_json = encode_json(&restored).map_err(|e| e.to_string())?;
        assert_eq!(restored_json, baseline_json);
        Ok(())
    }

    #[test]
    fn commit_selected_roles_drums_and_bass_keeps_harmony_out() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let mut bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;

        let mut bridge = SymbolicAccompBridge::new();
        let variants = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 3)
            .map_err(|e| e.to_string())?;
        let v2 = &variants[2];

        let removed = !bridge.toggle_role_selection(AccompRole::Harmony);
        assert!(removed);
        assert!(!bridge.selected_roles().contains(&AccompRole::Harmony));

        let outcome = bridge
            .commit_selected_roles(
                &mut bus,
                ProposalSlot::ProposalC,
                Actor::Assistant,
                "提交鼓组与贝斯",
                false,
                &registry,
            )
            .map_err(|e| e.to_string())?;
        assert!(outcome.partial);
        assert!(outcome.applied_hunk_count < outcome.total_hunk_count);

        let after_commit = bus.snapshot();
        assert!(after_commit.tracks.contains_key(&v2.drum_track_id));
        assert!(after_commit.tracks.contains_key(&v2.bass_track_id));
        assert!(!after_commit.tracks.contains_key(&v2.harmony_track_id));
        Ok(())
    }

    #[test]
    fn commit_rejects_empty_role_selection_and_unstaged_slot() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let mut bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;

        let mut bridge = SymbolicAccompBridge::new();
        assert_eq!(
            bridge.undo_last_commit(&mut bus),
            Err(SymbolicAccompBridgeError::CannotUndo)
        );
        assert_eq!(
            bridge.switch_preview_slot(SandboxSlot::ProposalA),
            Err(SymbolicAccompBridgeError::NoActiveSandbox)
        );

        let _ = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 1)
            .map_err(|e| e.to_string())?;
        assert_eq!(
            bridge.commit_single_role(
                &mut bus,
                ProposalSlot::ProposalB,
                AccompRole::Bass,
                Actor::Assistant,
                "尝试提交未暂存方案",
                false,
                &registry,
            ),
            Err(SymbolicAccompBridgeError::SlotNotStaged(
                ProposalSlot::ProposalB
            ))
        );

        bridge.set_selected_roles(BTreeSet::new());
        assert_eq!(
            bridge.commit_selected_roles(
                &mut bus,
                ProposalSlot::ProposalA,
                Actor::Assistant,
                "空声部提交",
                false,
                &registry,
            ),
            Err(SymbolicAccompBridgeError::EmptyRoleSelection)
        );
        Ok(())
    }

    #[test]
    fn gate_warning_blocks_without_ack_and_commits_with_ack() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let mut bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;

        let mut bridge = SymbolicAccompBridge::new();
        let _ = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 1)
            .map_err(|e| e.to_string())?;

        if let Some(manager) = bridge.sandbox.as_mut() {
            manager
                .set_slot_gate_verdict(
                    ProposalSlot::ProposalA,
                    Some(AcousticGateVerdict {
                        status: GateVerdictStatus::Warning,
                        profile: AcousticGateProfile::Custom,
                        findings: vec![GateFinding {
                            code: "loudness_soft_warn".to_owned(),
                            severity: GateFindingSeverity::Warning,
                            metric: "integrated_lufs".to_owned(),
                            actual: -11.2,
                            limit: -14.0,
                            message: "综合响度略高于推荐范围".to_owned(),
                        }],
                    }),
                )
                .map_err(|e| e.to_string())?;
        }

        let blocked = bridge.commit_single_role(
            &mut bus,
            ProposalSlot::ProposalA,
            AccompRole::Drums,
            Actor::Assistant,
            "未确认软告警提交",
            false,
            &registry,
        );
        assert!(matches!(
            blocked,
            Err(SymbolicAccompBridgeError::GateWarningRequiresConfirmation(
                _
            ))
        ));

        let committed = bridge
            .commit_single_role(
                &mut bus,
                ProposalSlot::ProposalA,
                AccompRole::Drums,
                Actor::Assistant,
                "已确认软告警提交",
                true,
                &registry,
            )
            .map_err(|e| e.to_string())?;
        assert!(committed.gate_warning_acknowledged);
        Ok(())
    }

    #[test]
    fn discard_all_proposals_clears_sandbox_and_resets_to_baseline() -> Result<(), String> {
        let (registry, kind) = make_test_registry()?;
        let bus = make_test_bus()?;
        let emit_cfg = make_emit_config(&kind)?;

        let mut bridge = SymbolicAccompBridge::new();
        let _ = bridge
            .stage_variants(&bus, &emit_cfg, &registry, 3)
            .map_err(|e| e.to_string())?;
        let before = bridge.snapshot(&bus).map_err(|e| e.to_string())?;
        assert_eq!(before.variants.len(), 3);

        bridge.discard_all_proposals();
        let after = bridge.snapshot(&bus).map_err(|e| e.to_string())?;
        assert_eq!(after.active_slot, SandboxSlot::Baseline);
        assert!(after.variants.is_empty());
        assert!(after.status_summary_zh.contains("已丢弃"));
        Ok(())
    }

    #[test]
    fn source_hygiene_guard_for_symbolic_accomp_bridge() {
        let src = include_str!("symbolic_accomp_bridge.rs");
        let slash_slash = ["/", "/"].concat();
        let block_open = ["/", "*"].concat();
        let block_close = ["*", "/"].concat();
        let banned_unsafe = ["un", "safe"].concat();
        let banned_extern = ["ex", "tern"].concat();
        let banned_hashmap = ["Hash", "Map"].concat();
        let banned_hashset = ["Hash", "Set"].concat();
        let banned_unwrap = [".un", "wrap("].concat();
        let banned_expect = [".ex", "pect("].concat();
        let banned_panic = ["pan", "ic!("].concat();
        let banned_todo = ["to", "do!("].concat();
        let banned_unimpl = ["unimple", "mented!("].concat();

        assert!(!src.contains(&slash_slash));
        assert!(!src.contains(&block_open));
        assert!(!src.contains(&block_close));
        assert!(!src.contains(&banned_unsafe));
        assert!(!src.contains(&banned_extern));
        assert!(!src.contains(&banned_hashmap));
        assert!(!src.contains(&banned_hashset));
        assert!(!src.contains(&banned_unwrap));
        assert!(!src.contains(&banned_expect));
        assert!(!src.contains(&banned_panic));
        assert!(!src.contains(&banned_todo));
        assert!(!src.contains(&banned_unimpl));
    }
}
