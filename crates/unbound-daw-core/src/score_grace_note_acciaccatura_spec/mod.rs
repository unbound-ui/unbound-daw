use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_BPS: u32 = 10_000;
const MIN_MIDI_PITCH: u8 = 0;
const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GraceKind {
    Appoggiatura,
    Acciaccatura,
    DoubleGrace,
    MultiGraceRun,
}

impl GraceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Appoggiatura => "长倚音",
            Self::Acciaccatura => "碎音",
            Self::DoubleGrace => "复倚音",
            Self::MultiGraceRun => "多音经过倚音组",
        }
    }
}

impl fmt::Display for GraceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StealPolicy {
    BeforeBeatFromPrevious,
    OnBeatFromPrincipal,
    ProportionalClamp,
    FixedTickCap,
    PickupBarPrepend,
}

impl StealPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeforeBeatFromPrevious => "拍前借用前音时值",
            Self::OnBeatFromPrincipal => "拍上抢占主音时值",
            Self::ProportionalClamp => "按比例限幅抢占",
            Self::FixedTickCap => "固定滴答上限抢占",
            Self::PickupBarPrepend => "弱起小节前置借用",
        }
    }
}

impl fmt::Display for StealPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlashStyle {
    None,
    StemSlashUp,
    StemSlashDown,
    BeamGroupSlash,
}

impl SlashStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无斜线",
            Self::StemSlashUp => "上行符干斜线",
            Self::StemSlashDown => "下行符干斜线",
            Self::BeamGroupSlash => "连杠组首音斜线",
        }
    }
}

impl fmt::Display for SlashStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GraceSlurMode {
    Hidden,
    BelowNoteheads,
    AboveNoteheads,
    AutoOppositeStem,
}

impl GraceSlurMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hidden => "隐藏连线",
            Self::BelowNoteheads => "符头下方圆滑线",
            Self::AboveNoteheads => "符头上方圆滑线",
            Self::AutoOppositeStem => "符干反方向自动避让",
        }
    }
}

impl fmt::Display for GraceSlurMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GraceAccidentalPolicy {
    LocalOnly,
    CautionaryOnPrincipal,
    SuppressDuplicateInBar,
}

impl GraceAccidentalPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LocalOnly => "仅当前装饰音生效",
            Self::CautionaryOnPrincipal => "主音显示提示临时记号",
            Self::SuppressDuplicateInBar => "小节内抑制重复记号",
        }
    }
}

impl fmt::Display for GraceAccidentalPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarBoundaryRule {
    KeepWithinBar,
    CrossBarBeforeBarline,
    CrossBarAfterBarline,
}

impl BarBoundaryRule {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeepWithinBar => "限制在小节线内",
            Self::CrossBarBeforeBarline => "小节线前提前落音",
            Self::CrossBarAfterBarline => "小节线后拍上落音",
        }
    }
}

impl fmt::Display for BarBoundaryRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraceError {
    ZeroTempoOrPpq,
    InvalidPrincipalDuration {
        duration_ticks: u64,
    },
    EmptyGraceSequence {
        cluster_id: String,
    },
    InvalidMidiPitch {
        note_id: String,
        pitch: u8,
    },
    InvalidRatioBps {
        field: &'static str,
        value: u32,
    },
    InsufficientHostDuration {
        cluster_id: String,
        available_ticks: u64,
        required_ticks: u64,
    },
    BarBoundaryViolation {
        cluster_id: String,
        bar_start_tick: u64,
        bar_end_tick: u64,
    },
    DuplicateGraceId {
        note_id: String,
    },
    PolyphonicCollision {
        measure_index: u32,
        onset_tick: u64,
        voice_a: u8,
        voice_b: u8,
    },
    InvalidMaxStealCap,
    InvalidFontScale {
        grace_scale_bps: u32,
    },
    InvalidStaffSpacing,
}

impl GraceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroTempoOrPpq => String::from("速度或每四分音符滴答数必须大于零"),
            Self::InvalidPrincipalDuration { duration_ticks } => {
                format!("主音时值无效，当前为 {duration_ticks} 滴答")
            }
            Self::EmptyGraceSequence { cluster_id } => {
                format!("装饰音簇 {cluster_id} 不包含任何装饰音符")
            }
            Self::InvalidMidiPitch { note_id, pitch } => {
                format!("音符 {note_id} 的音高 {pitch} 超出有效范围")
            }
            Self::InvalidRatioBps { field, value } => {
                format!("参数 {field} 的万分比值 {value} 超出 0 到 10000 范围")
            }
            Self::InsufficientHostDuration {
                cluster_id,
                available_ticks,
                required_ticks,
            } => {
                format!(
                    "装饰音簇 {cluster_id} 可抢占时值不足，可用 {available_ticks} 滴答，至少需要 {required_ticks} 滴答"
                )
            }
            Self::BarBoundaryViolation {
                cluster_id,
                bar_start_tick,
                bar_end_tick,
            } => {
                format!("装饰音簇 {cluster_id} 越过小节边界 [{bar_start_tick}, {bar_end_tick})")
            }
            Self::DuplicateGraceId { note_id } => {
                format!("检测到重复的装饰音符标识 {note_id}")
            }
            Self::PolyphonicCollision {
                measure_index,
                onset_tick,
                voice_a,
                voice_b,
            } => {
                format!(
                    "第 {measure_index} 小节在 {onset_tick} 滴答处声部 {voice_a} 与声部 {voice_b} 发生装饰音重叠冲突"
                )
            }
            Self::InvalidMaxStealCap => String::from("固定滴答抢占上限必须大于零"),
            Self::InvalidFontScale { grace_scale_bps } => {
                format!("装饰音缩放万分比 {grace_scale_bps} 超出合理排版范围 3500 到 9000")
            }
            Self::InvalidStaffSpacing => String::from("谱表线距与横梁厚度必须为正有限数值"),
        }
    }
}

impl fmt::Display for GraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for GraceError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceNoteInput {
    pub id: String,
    pub kind: GraceKind,
    pub midi_pitch: u8,
    pub written_value_ticks: u64,
    pub velocity_scale_bps: u32,
    pub has_accidental: bool,
    pub is_slashed: bool,
    pub beam_group_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceClusterInput {
    pub cluster_id: String,
    pub measure_index: u32,
    pub bar_start_tick: u64,
    pub bar_end_tick: u64,
    pub principal_id: String,
    pub principal_onset_tick: u64,
    pub principal_duration_ticks: u64,
    pub principal_midi_pitch: u8,
    pub previous_note_end_tick: Option<u64>,
    pub previous_note_duration_ticks: Option<u64>,
    pub voice_index: u8,
    pub staff_index: u8,
    pub stem_up: bool,
    pub grace_notes: Vec<GraceNoteInput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceTimingConfig {
    pub ppq: u32,
    pub tempo_bpm: u32,
    pub steal_policy: StealPolicy,
    pub appoggiatura_ratio_bps: u32,
    pub acciaccatura_fixed_ticks: u64,
    pub max_steal_ratio_bps: u32,
    pub min_principal_remaining_ticks: u64,
    pub min_previous_remaining_ticks: u64,
    pub bar_boundary_rule: BarBoundaryRule,
    pub preserve_total_duration: bool,
}

impl Default for GraceTimingConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            tempo_bpm: 120,
            steal_policy: StealPolicy::BeforeBeatFromPrevious,
            appoggiatura_ratio_bps: 5_000,
            acciaccatura_fixed_ticks: 60,
            max_steal_ratio_bps: 5_000,
            min_principal_remaining_ticks: 30,
            min_previous_remaining_ticks: 30,
            bar_boundary_rule: BarBoundaryRule::KeepWithinBar,
            preserve_total_duration: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceEngravingConfig {
    pub base_staff_space_pt: f32,
    pub grace_scale_bps: u32,
    pub horizontal_spacing_ratio_bps: u32,
    pub principal_gap_pt: f32,
    pub slash_angle_deg: u16,
    pub slur_mode: GraceSlurMode,
    pub accidental_policy: GraceAccidentalPolicy,
    pub beam_thickness_pt: f32,
    pub beam_slope_limit_bps: u32,
}

impl Default for GraceEngravingConfig {
    fn default() -> Self {
        Self {
            base_staff_space_pt: 7.0,
            grace_scale_bps: 6_500,
            horizontal_spacing_ratio_bps: 8_500,
            principal_gap_pt: 5.5,
            slash_angle_deg: 42,
            slur_mode: GraceSlurMode::AutoOppositeStem,
            accidental_policy: GraceAccidentalPolicy::CautionaryOnPrincipal,
            beam_thickness_pt: 1.8,
            beam_slope_limit_bps: 2_500,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedGraceNote {
    pub id: String,
    pub kind: GraceKind,
    pub midi_pitch: u8,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub velocity_scale_bps: u32,
    pub slash_style: SlashStyle,
    pub offset_x_pt: f32,
    pub notehead_scale_ratio: f32,
    pub accidental_visible: bool,
    pub cautionary_on_principal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceLayoutMetrics {
    pub cluster_width_pt: f32,
    pub required_bar_advance_pt: f32,
    pub slash_length_pt: f32,
    pub beam_slope_bps: i32,
    pub slur_arch_height_pt: f32,
    pub beam_count: usize,
    pub collision_avoided: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedGraceCluster {
    pub cluster_id: String,
    pub measure_index: u32,
    pub voice_index: u8,
    pub staff_index: u8,
    pub principal_id: String,
    pub principal_new_onset_tick: u64,
    pub principal_new_duration_ticks: u64,
    pub previous_note_stolen_ticks: u64,
    pub principal_stolen_ticks: u64,
    pub total_stolen_ticks: u64,
    pub effective_policy: StealPolicy,
    pub effective_slur_mode: GraceSlurMode,
    pub resolved_graces: Vec<ResolvedGraceNote>,
    pub engraving: GraceLayoutMetrics,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GracePlanReport {
    pub clusters: Vec<ResolvedGraceCluster>,
    pub total_grace_notes: usize,
    pub total_stolen_ticks: u64,
    pub measure_counts: BTreeMap<u32, usize>,
    pub voice_conflict_count: usize,
    pub report_digest_fnv1a64: u64,
}

pub fn validate_timing_config(config: &GraceTimingConfig) -> Result<(), GraceError> {
    if config.ppq == 0 || config.tempo_bpm == 0 {
        return Err(GraceError::ZeroTempoOrPpq);
    }
    if config.appoggiatura_ratio_bps == 0 || config.appoggiatura_ratio_bps > MAX_BPS {
        return Err(GraceError::InvalidRatioBps {
            field: "长倚音抢占比例",
            value: config.appoggiatura_ratio_bps,
        });
    }
    if config.max_steal_ratio_bps == 0 || config.max_steal_ratio_bps > MAX_BPS {
        return Err(GraceError::InvalidRatioBps {
            field: "最大抢占比例",
            value: config.max_steal_ratio_bps,
        });
    }
    if config.steal_policy == StealPolicy::FixedTickCap && config.acciaccatura_fixed_ticks == 0 {
        return Err(GraceError::InvalidMaxStealCap);
    }
    Ok(())
}

pub fn validate_engraving_config(config: &GraceEngravingConfig) -> Result<(), GraceError> {
    if config.grace_scale_bps < 3_500 || config.grace_scale_bps > 9_000 {
        return Err(GraceError::InvalidFontScale {
            grace_scale_bps: config.grace_scale_bps,
        });
    }
    if config.horizontal_spacing_ratio_bps == 0 || config.horizontal_spacing_ratio_bps > MAX_BPS {
        return Err(GraceError::InvalidRatioBps {
            field: "横向间距比例",
            value: config.horizontal_spacing_ratio_bps,
        });
    }
    if config.beam_slope_limit_bps > MAX_BPS {
        return Err(GraceError::InvalidRatioBps {
            field: "横梁斜率上限",
            value: config.beam_slope_limit_bps,
        });
    }
    if !config.base_staff_space_pt.is_finite()
        || config.base_staff_space_pt <= 0.0
        || !config.principal_gap_pt.is_finite()
        || config.principal_gap_pt < 0.0
        || !config.beam_thickness_pt.is_finite()
        || config.beam_thickness_pt <= 0.0
    {
        return Err(GraceError::InvalidStaffSpacing);
    }
    Ok(())
}

pub fn fnv1a64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn allocate_ticks_even_remainder(total: u64, weights: &[u64]) -> Vec<u64> {
    let count = weights.len();
    if count == 0 {
        return Vec::new();
    }
    let normalized: Vec<u64> = weights
        .iter()
        .map(|w| if *w == 0 { 1 } else { *w })
        .collect();
    let weight_sum: u64 = normalized.iter().copied().sum();
    let mut shares = vec![0_u64; count];
    let mut remainders: Vec<(u64, usize)> = Vec::with_capacity(count);
    let mut allocated: u64 = 0;

    for (index, weight) in normalized.iter().enumerate() {
        let numerator = u128::from(total) * u128::from(*weight);
        let denom = u128::from(weight_sum);
        let base = (numerator / denom) as u64;
        let rem = (numerator % denom) as u64;
        shares[index] = base;
        allocated = allocated.saturating_add(base);
        remainders.push((rem, index));
    }

    let mut leftover = total.saturating_sub(allocated);
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut cursor = 0_usize;
    while leftover > 0 {
        let target_idx = remainders[cursor % count].1;
        shares[target_idx] = shares[target_idx].saturating_add(1);
        leftover = leftover.saturating_sub(1);
        cursor += 1;
    }
    shares
}

fn resolve_slash_style(note: &GraceNoteInput, stem_up: bool, count: usize) -> SlashStyle {
    if !note.is_slashed && note.kind != GraceKind::Acciaccatura {
        return SlashStyle::None;
    }
    if count > 1 && note.beam_group_id.is_some() {
        return SlashStyle::BeamGroupSlash;
    }
    if stem_up {
        SlashStyle::StemSlashUp
    } else {
        SlashStyle::StemSlashDown
    }
}

fn resolve_effective_slur_mode(mode: GraceSlurMode, stem_up: bool) -> GraceSlurMode {
    match mode {
        GraceSlurMode::AutoOppositeStem => {
            if stem_up {
                GraceSlurMode::BelowNoteheads
            } else {
                GraceSlurMode::AboveNoteheads
            }
        }
        other => other,
    }
}

fn compute_cluster_digest(cluster: &ResolvedGraceCluster) -> u64 {
    let mut buf = Vec::new();
    buf.extend_from_slice(cluster.cluster_id.as_bytes());
    buf.extend_from_slice(&cluster.measure_index.to_le_bytes());
    buf.extend_from_slice(&cluster.principal_new_onset_tick.to_le_bytes());
    buf.extend_from_slice(&cluster.principal_new_duration_ticks.to_le_bytes());
    buf.extend_from_slice(&cluster.previous_note_stolen_ticks.to_le_bytes());
    buf.extend_from_slice(&cluster.principal_stolen_ticks.to_le_bytes());
    for g in &cluster.resolved_graces {
        buf.extend_from_slice(g.id.as_bytes());
        buf.push(g.midi_pitch);
        buf.extend_from_slice(&g.onset_tick.to_le_bytes());
        buf.extend_from_slice(&g.duration_ticks.to_le_bytes());
    }
    fnv1a64_bytes(&buf)
}

fn pick_steal_amount(
    cluster: &GraceClusterInput,
    timing: &GraceTimingConfig,
) -> Result<(StealPolicy, u64, u64), GraceError> {
    let count = cluster.grace_notes.len() as u64;
    let first_is_appoggiatura = cluster
        .grace_notes
        .first()
        .is_some_and(|n| n.kind == GraceKind::Appoggiatura);
    let desired_fixed = timing.acciaccatura_fixed_ticks.saturating_mul(count);
    let max_from_principal = ((u128::from(cluster.principal_duration_ticks)
        * u128::from(timing.max_steal_ratio_bps))
        / u128::from(MAX_BPS)) as u64;
    let safe_principal_cap = cluster
        .principal_duration_ticks
        .saturating_sub(timing.min_principal_remaining_ticks)
        .min(max_from_principal);

    let effective_policy =
        if first_is_appoggiatura && timing.steal_policy == StealPolicy::BeforeBeatFromPrevious {
            StealPolicy::OnBeatFromPrincipal
        } else {
            timing.steal_policy
        };

    match effective_policy {
        StealPolicy::OnBeatFromPrincipal => {
            let ratio_ticks = ((u128::from(cluster.principal_duration_ticks)
                * u128::from(timing.appoggiatura_ratio_bps))
                / u128::from(MAX_BPS)) as u64;
            let target = if first_is_appoggiatura {
                ratio_ticks.min(safe_principal_cap)
            } else {
                desired_fixed.min(safe_principal_cap)
            };
            if target < count {
                return Err(GraceError::InsufficientHostDuration {
                    cluster_id: cluster.cluster_id.clone(),
                    available_ticks: safe_principal_cap,
                    required_ticks: count,
                });
            }
            Ok((effective_policy, 0, target))
        }
        StealPolicy::BeforeBeatFromPrevious => {
            let prev_available = cluster
                .previous_note_duration_ticks
                .unwrap_or(0)
                .saturating_sub(timing.min_previous_remaining_ticks);
            let bar_headroom = match timing.bar_boundary_rule {
                BarBoundaryRule::KeepWithinBar => cluster
                    .principal_onset_tick
                    .saturating_sub(cluster.bar_start_tick),
                BarBoundaryRule::CrossBarBeforeBarline | BarBoundaryRule::CrossBarAfterBarline => {
                    prev_available
                }
            };
            let usable_prev = prev_available.min(bar_headroom);
            if usable_prev >= count {
                let stolen_prev = desired_fixed.min(usable_prev);
                return Ok((effective_policy, stolen_prev, 0));
            }
            let fallback_principal = desired_fixed.min(safe_principal_cap);
            if fallback_principal < count {
                return Err(GraceError::InsufficientHostDuration {
                    cluster_id: cluster.cluster_id.clone(),
                    available_ticks: usable_prev.max(safe_principal_cap),
                    required_ticks: count,
                });
            }
            Ok((StealPolicy::OnBeatFromPrincipal, 0, fallback_principal))
        }
        StealPolicy::ProportionalClamp => {
            let ratio_ticks = ((u128::from(cluster.principal_duration_ticks)
                * u128::from(timing.appoggiatura_ratio_bps))
                / u128::from(MAX_BPS)) as u64;
            let clamped = ratio_ticks.min(safe_principal_cap);
            if clamped < count {
                return Err(GraceError::InsufficientHostDuration {
                    cluster_id: cluster.cluster_id.clone(),
                    available_ticks: safe_principal_cap,
                    required_ticks: count,
                });
            }
            Ok((effective_policy, 0, clamped))
        }
        StealPolicy::FixedTickCap => {
            let capped = desired_fixed.min(safe_principal_cap);
            if capped < count {
                return Err(GraceError::InsufficientHostDuration {
                    cluster_id: cluster.cluster_id.clone(),
                    available_ticks: safe_principal_cap,
                    required_ticks: count,
                });
            }
            Ok((effective_policy, 0, capped))
        }
        StealPolicy::PickupBarPrepend => {
            let available_headroom = cluster.principal_onset_tick;
            if available_headroom < count {
                return Err(GraceError::InsufficientHostDuration {
                    cluster_id: cluster.cluster_id.clone(),
                    available_ticks: available_headroom,
                    required_ticks: count,
                });
            }
            let stolen = desired_fixed.min(available_headroom);
            Ok((effective_policy, stolen, 0))
        }
    }
}

pub fn resolve_grace_cluster(
    cluster: &GraceClusterInput,
    timing: &GraceTimingConfig,
    engraving: &GraceEngravingConfig,
) -> Result<ResolvedGraceCluster, GraceError> {
    validate_timing_config(timing)?;
    validate_engraving_config(engraving)?;

    if cluster.principal_duration_ticks == 0 {
        return Err(GraceError::InvalidPrincipalDuration {
            duration_ticks: cluster.principal_duration_ticks,
        });
    }
    if cluster.grace_notes.is_empty() {
        return Err(GraceError::EmptyGraceSequence {
            cluster_id: cluster.cluster_id.clone(),
        });
    }
    if cluster.bar_end_tick <= cluster.bar_start_tick
        || cluster.principal_onset_tick < cluster.bar_start_tick
        || cluster.principal_onset_tick >= cluster.bar_end_tick
    {
        return Err(GraceError::BarBoundaryViolation {
            cluster_id: cluster.cluster_id.clone(),
            bar_start_tick: cluster.bar_start_tick,
            bar_end_tick: cluster.bar_end_tick,
        });
    }
    if cluster.principal_midi_pitch > MAX_MIDI_PITCH {
        return Err(GraceError::InvalidMidiPitch {
            note_id: cluster.principal_id.clone(),
            pitch: cluster.principal_midi_pitch,
        });
    }

    let mut seen_ids = BTreeSet::new();
    for note in &cluster.grace_notes {
        if note.midi_pitch > MAX_MIDI_PITCH {
            return Err(GraceError::InvalidMidiPitch {
                note_id: note.id.clone(),
                pitch: note.midi_pitch,
            });
        }
        if note.velocity_scale_bps > MAX_BPS {
            return Err(GraceError::InvalidRatioBps {
                field: "力度缩放比例",
                value: note.velocity_scale_bps,
            });
        }
        if !seen_ids.insert(note.id.as_str()) {
            return Err(GraceError::DuplicateGraceId {
                note_id: note.id.clone(),
            });
        }
    }

    let (effective_policy, stolen_prev, stolen_principal) = pick_steal_amount(cluster, timing)?;
    let total_stolen = stolen_prev.saturating_add(stolen_principal);
    let weights: Vec<u64> = cluster
        .grace_notes
        .iter()
        .map(|n| n.written_value_ticks)
        .collect();
    let durations = allocate_ticks_even_remainder(total_stolen, &weights);

    let grace_start_tick = if stolen_prev > 0 {
        cluster.principal_onset_tick.saturating_sub(stolen_prev)
    } else {
        cluster.principal_onset_tick
    };

    if timing.bar_boundary_rule == BarBoundaryRule::KeepWithinBar
        && grace_start_tick < cluster.bar_start_tick
    {
        return Err(GraceError::BarBoundaryViolation {
            cluster_id: cluster.cluster_id.clone(),
            bar_start_tick: cluster.bar_start_tick,
            bar_end_tick: cluster.bar_end_tick,
        });
    }

    let principal_new_onset_tick = cluster
        .principal_onset_tick
        .saturating_add(stolen_principal);
    let principal_new_duration_ticks = if timing.preserve_total_duration {
        cluster
            .principal_duration_ticks
            .saturating_sub(stolen_principal)
    } else {
        cluster.principal_duration_ticks
    };

    let scale_ratio = engraving.grace_scale_bps as f32 / MAX_BPS as f32;
    let step_pt = engraving.base_staff_space_pt
        * scale_ratio
        * (engraving.horizontal_spacing_ratio_bps as f32 / MAX_BPS as f32)
        * 1.45;
    let count = cluster.grace_notes.len();
    let cluster_width_pt = if count == 0 {
        0.0
    } else {
        (count.saturating_sub(1) as f32) * step_pt + engraving.base_staff_space_pt * scale_ratio
    };

    let mut seen_accidentals_in_bar = BTreeSet::new();
    let mut cursor_tick = grace_start_tick;
    let mut resolved_graces = Vec::with_capacity(count);
    let mut beam_groups = BTreeSet::new();

    for (idx, note) in cluster.grace_notes.iter().enumerate() {
        let dur = durations[idx];
        let accidental_visible = match engraving.accidental_policy {
            GraceAccidentalPolicy::LocalOnly => note.has_accidental,
            GraceAccidentalPolicy::CautionaryOnPrincipal => note.has_accidental,
            GraceAccidentalPolicy::SuppressDuplicateInBar => {
                if note.has_accidental {
                    seen_accidentals_in_bar.insert(note.midi_pitch)
                } else {
                    false
                }
            }
        };
        let cautionary_on_principal = engraving.accidental_policy
            == GraceAccidentalPolicy::CautionaryOnPrincipal
            && note.has_accidental
            && (i16::from(note.midi_pitch) - i16::from(cluster.principal_midi_pitch)).abs() <= 2;
        let slash_style = resolve_slash_style(note, cluster.stem_up, count);
        if let Some(group_id) = note.beam_group_id {
            beam_groups.insert(group_id);
        }
        let offset_x_pt = -(cluster_width_pt + engraving.principal_gap_pt) + (idx as f32) * step_pt;

        resolved_graces.push(ResolvedGraceNote {
            id: note.id.clone(),
            kind: note.kind,
            midi_pitch: note.midi_pitch,
            onset_tick: cursor_tick,
            duration_ticks: dur,
            velocity_scale_bps: note.velocity_scale_bps,
            slash_style,
            offset_x_pt,
            notehead_scale_ratio: scale_ratio,
            accidental_visible,
            cautionary_on_principal,
        });
        cursor_tick = cursor_tick.saturating_add(dur);
    }

    let first_pitch = cluster
        .grace_notes
        .first()
        .map_or(i32::from(MIN_MIDI_PITCH), |n| i32::from(n.midi_pitch));
    let last_pitch = cluster
        .grace_notes
        .last()
        .map_or(first_pitch, |n| i32::from(n.midi_pitch));
    let raw_slope_bps = if count > 1 {
        ((last_pitch - first_pitch) * 1_000) / (count as i32 - 1)
    } else {
        0
    };
    let slope_limit = engraving.beam_slope_limit_bps as i32;
    let clamped_slope_bps = raw_slope_bps.clamp(-slope_limit, slope_limit);
    let has_slash = resolved_graces
        .iter()
        .any(|g| g.slash_style != SlashStyle::None);
    let slash_length_pt = if has_slash {
        let angle_rad = f32::from(engraving.slash_angle_deg).to_radians();
        (engraving.base_staff_space_pt * scale_ratio * 1.8) / angle_rad.cos().max(0.25)
    } else {
        0.0
    };
    let slur_arch_height_pt = engraving.base_staff_space_pt * scale_ratio * 0.9;
    let effective_slur_mode = resolve_effective_slur_mode(engraving.slur_mode, cluster.stem_up);
    let collision_avoided = effective_slur_mode != GraceSlurMode::Hidden;

    let mut result = ResolvedGraceCluster {
        cluster_id: cluster.cluster_id.clone(),
        measure_index: cluster.measure_index,
        voice_index: cluster.voice_index,
        staff_index: cluster.staff_index,
        principal_id: cluster.principal_id.clone(),
        principal_new_onset_tick,
        principal_new_duration_ticks,
        previous_note_stolen_ticks: stolen_prev,
        principal_stolen_ticks: stolen_principal,
        total_stolen_ticks: total_stolen,
        effective_policy,
        effective_slur_mode,
        resolved_graces,
        engraving: GraceLayoutMetrics {
            cluster_width_pt,
            required_bar_advance_pt: cluster_width_pt + engraving.principal_gap_pt,
            slash_length_pt,
            beam_slope_bps: clamped_slope_bps,
            slur_arch_height_pt,
            beam_count: beam_groups.len(),
            collision_avoided,
        },
        digest_fnv1a64: 0,
    };
    result.digest_fnv1a64 = compute_cluster_digest(&result);
    Ok(result)
}

pub fn plan_grace_score(
    clusters: &[GraceClusterInput],
    timing: &GraceTimingConfig,
    engraving: &GraceEngravingConfig,
) -> Result<GracePlanReport, GraceError> {
    validate_timing_config(timing)?;
    validate_engraving_config(engraving)?;

    let mut resolved = Vec::with_capacity(clusters.len());
    let mut measure_counts: BTreeMap<u32, usize> = BTreeMap::new();
    let mut occupancy: BTreeMap<(u32, u8, u64), u8> = BTreeMap::new();
    let mut total_grace_notes = 0_usize;
    let mut total_stolen_ticks = 0_u64;
    let voice_conflict_count = 0_usize;

    for input in clusters {
        let item = resolve_grace_cluster(input, timing, engraving)?;
        for g in &item.resolved_graces {
            let key = (item.measure_index, item.staff_index, g.onset_tick);
            if let Some(existing_voice) = occupancy.insert(key, item.voice_index)
                && existing_voice != item.voice_index
            {
                return Err(GraceError::PolyphonicCollision {
                    measure_index: item.measure_index,
                    onset_tick: g.onset_tick,
                    voice_a: existing_voice,
                    voice_b: item.voice_index,
                });
            }
        }
        *measure_counts.entry(item.measure_index).or_insert(0) += item.resolved_graces.len();
        total_grace_notes += item.resolved_graces.len();
        total_stolen_ticks = total_stolen_ticks.saturating_add(item.total_stolen_ticks);
        resolved.push(item);
    }

    resolved.sort_by(|a, b| {
        a.measure_index
            .cmp(&b.measure_index)
            .then_with(|| a.principal_new_onset_tick.cmp(&b.principal_new_onset_tick))
            .then_with(|| a.voice_index.cmp(&b.voice_index))
            .then_with(|| a.cluster_id.cmp(&b.cluster_id))
    });

    let mut digest_bytes = Vec::new();
    digest_bytes.extend_from_slice(&(resolved.len() as u64).to_le_bytes());
    digest_bytes.extend_from_slice(&total_stolen_ticks.to_le_bytes());
    for item in &resolved {
        digest_bytes.extend_from_slice(&item.digest_fnv1a64.to_le_bytes());
    }

    Ok(GracePlanReport {
        clusters: resolved,
        total_grace_notes,
        total_stolen_ticks,
        measure_counts,
        voice_conflict_count,
        report_digest_fnv1a64: fnv1a64_bytes(&digest_bytes),
    })
}

#[cfg(test)]
mod tests;
