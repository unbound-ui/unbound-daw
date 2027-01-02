use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CUE_SCALE: u16 = 70;
const REC_CUE_MIN: u16 = 65;
const REC_CUE_MAX: u16 = 75;
const HARD_CUE_MIN: u16 = 50;
const HARD_CUE_MAX: u16 = 85;
const DEFAULT_OSSIA_SCALE: u16 = 75;
const HARD_OSSIA_MIN: u16 = 60;
const HARD_OSSIA_MAX: u16 = 85;
const BASE_NOTEHEAD_TENTHS: i32 = 12;
const BASE_STEM_TENTHS: i32 = 2;
const DEFAULT_STAFF_HEIGHT: i32 = 40;
const BP_FULL: u16 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreViewMode {
    FullScore,
    PartScore,
    CondensedScore,
    ConductorScore,
}

impl ScoreViewMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullScore => "总谱视图",
            Self::PartScore => "分谱视图",
            Self::CondensedScore => "缩谱视图",
            Self::ConductorScore => "指挥谱视图",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueVisibilityOverride {
    Auto,
    ForceShow,
    ForceHide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CuePlaybackPolicy {
    AlwaysMuted,
    AuditionOnly,
    PlayWhenSourceAbsent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueClefBehavior {
    UseTargetStaffClef,
    AdoptSourceClef,
    OctaveTransposedClef(i8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueLabelPosition {
    AboveStaffStart,
    BelowStaffStart,
    LeftMargin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaPlacement {
    Above,
    Below,
}

impl OssiaPlacement {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Above => "主谱表上方",
            Self::Below => "主谱表下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaBarlineAlignment {
    AlignBothEnds,
    AlignStartOnly,
    AlignEndOnly,
    FloatingLocal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OssiaConnectorStyle {
    Independent,
    DashedJoin,
    LocalBracket,
    LocalBrace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
    TrebleOctaveDown,
    TrebleOctaveUp,
}

impl ClefKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Percussion => "打击乐谱号",
            Self::TrebleOctaveDown => "低八度高音谱号",
            Self::TrebleOctaveUp => "高八度高音谱号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    CueScaleOutOfRecommendedRange,
    CueHiddenInFullScore,
    CueRestSplitApplied,
    CuePlaybackMuted,
    CuePlaybackAuditionEnabled,
    OssiaVerticalClearanceAdjusted,
    OssiaCollisionAvoided,
    OssiaOverlapUnresolved,
    OssiaSystemBreakContinuation,
    OssiaPageBreakContinuation,
    OssiaBarlineAlignmentMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueOssiaLayoutError {
    InvalidCueScalePercent(u16, u16, u16),
    EmptySourceInstrumentLabel(String),
    OverlappingMultiMeasureRests(String, u32, u32),
    NonMonotonicSystemBreaks(u32, u32),
    UnknownStaffId(String),
    InvalidConfig(String),
}

impl fmt::Display for CueOssiaLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCueScalePercent(v, lo, hi) => {
                write!(f, "提示小音符缩放比例 {}% 超出范围（{}%–{}%）", v, lo, hi)
            }
            Self::EmptySourceInstrumentLabel(id) => {
                write!(f, "提示小音符「{}」缺少源乐器标签标注", id)
            }
            Self::OverlappingMultiMeasureRests(id, a, b) => {
                write!(f, "谱表「{}」多小节休止重叠：第 {} 与第 {} 小节", id, a, b)
            }
            Self::NonMonotonicSystemBreaks(p, c) => {
                write!(f, "断行规则未递增：第 {} 小节后出现第 {} 小节", p, c)
            }
            Self::UnknownStaffId(id) => write!(f, "未登记的目标谱表标识「{}」", id),
            Self::InvalidConfig(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for CueOssiaLayoutError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueScaleSpec {
    pub scale_percent: u16,
    pub stem_thickness_percent: u16,
    pub beam_thickness_percent: u16,
    pub accidental_scale_percent: u16,
    pub clef_scale_percent: u16,
    pub label_font_scale_percent: u16,
}

impl CueScaleSpec {
    pub fn default_spec() -> Self {
        Self {
            scale_percent: DEFAULT_CUE_SCALE,
            stem_thickness_percent: 75,
            beam_thickness_percent: 72,
            accidental_scale_percent: 70,
            clef_scale_percent: 68,
            label_font_scale_percent: 85,
        }
    }

    pub fn recommended_bounds_percent() -> (u16, u16) {
        (REC_CUE_MIN, REC_CUE_MAX)
    }

    pub fn is_within_recommended_range(pct: u16) -> bool {
        (REC_CUE_MIN..=REC_CUE_MAX).contains(&pct)
    }

    pub fn validate_scale_percent(pct: u16) -> Result<(), CueOssiaLayoutError> {
        if (HARD_CUE_MIN..=HARD_CUE_MAX).contains(&pct) {
            Ok(())
        } else {
            Err(CueOssiaLayoutError::InvalidCueScalePercent(
                pct,
                HARD_CUE_MIN,
                HARD_CUE_MAX,
            ))
        }
    }

    pub fn validate(&self) -> Result<(), CueOssiaLayoutError> {
        for p in [
            self.scale_percent,
            self.stem_thickness_percent,
            self.beam_thickness_percent,
            self.accidental_scale_percent,
            self.clef_scale_percent,
            self.label_font_scale_percent,
        ] {
            Self::validate_scale_percent(p)?;
        }
        Ok(())
    }

    pub fn scaled_tenths(base: i32, pct: u16) -> i32 {
        ((i64::from(base) * i64::from(pct) + 50) / 100).max(1) as i32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueNoteRegion {
    pub cue_id: String,
    pub target_staff_id: String,
    pub source_instrument_label: String,
    pub resume_play_label: String,
    pub start_measure: u32,
    pub end_measure: u32,
    pub visibility_override: CueVisibilityOverride,
    pub playback_policy: CuePlaybackPolicy,
    pub clef_behavior: CueClefBehavior,
    pub source_clef: ClefKind,
    pub label_position: CueLabelPosition,
    pub source_track_present_in_mix: bool,
    pub scale_override_percent: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiMeasureRestSpan {
    pub staff_id: String,
    pub start_measure: u32,
    pub end_measure: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BeatPosition {
    pub measure: u32,
    pub beat_numerator: u16,
    pub beat_denominator: u16,
}

impl BeatPosition {
    pub fn measure_start(measure: u32) -> Self {
        Self {
            measure,
            beat_numerator: 0,
            beat_denominator: 1,
        }
    }

    pub fn measure_end(measure: u32) -> Self {
        Self {
            measure,
            beat_numerator: 1,
            beat_denominator: 1,
        }
    }

    pub fn offset_ratio_bp(self) -> u16 {
        if self.beat_denominator == 0 {
            return 0;
        }
        let num = u32::from(self.beat_numerator) * u32::from(BP_FULL);
        (num / u32::from(self.beat_denominator)).min(u32::from(BP_FULL)) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerticalEnvelope {
    pub top_protrusion_tenths: i32,
    pub bottom_protrusion_tenths: i32,
}

impl VerticalEnvelope {
    pub fn balanced(p: i32) -> Self {
        Self {
            top_protrusion_tenths: p,
            bottom_protrusion_tenths: p,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssiaStaffRegion {
    pub ossia_id: String,
    pub host_staff_id: String,
    pub label: String,
    pub placement: OssiaPlacement,
    pub start_position: BeatPosition,
    pub end_position: BeatPosition,
    pub barline_alignment: OssiaBarlineAlignment,
    pub connector_style: OssiaConnectorStyle,
    pub scale_percent: u16,
    pub clef: ClefKind,
    pub key_fifths: i8,
    pub show_initial_clef: bool,
    pub show_initial_key_signature: bool,
    pub show_initial_time_signature: bool,
    pub ossia_envelope: VerticalEnvelope,
    pub host_local_envelope: VerticalEnvelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemBreakRule {
    pub first_measure_of_new_system: u32,
    pub is_page_break: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffLayoutProfile {
    pub staff_id: String,
    pub instrument_name: String,
    pub base_clef: ClefKind,
    pub base_key_fifths: i8,
    pub staff_height_tenths: i32,
    pub adjacent_upper_clearance_tenths: i32,
    pub adjacent_lower_clearance_tenths: i32,
}

impl StaffLayoutProfile {
    pub fn standard(staff_id: &str, instrument_name: &str, base_clef: ClefKind) -> Self {
        Self {
            staff_id: staff_id.to_string(),
            instrument_name: instrument_name.to_string(),
            base_clef,
            base_key_fifths: 0,
            staff_height_tenths: DEFAULT_STAFF_HEIGHT,
            adjacent_upper_clearance_tenths: 90,
            adjacent_lower_clearance_tenths: 90,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutPolicyConfig {
    pub view_mode: ScoreViewMode,
    pub cue_scale: CueScaleSpec,
    pub auto_hide_cues_in_full_score: bool,
    pub auto_hide_cues_in_condensed_score: bool,
    pub auto_split_multi_measure_rests: bool,
    pub audition_mode_active: bool,
    pub min_ossia_host_gap_tenths: i32,
    pub min_adjacent_staff_gap_tenths: i32,
    pub max_avoidance_shift_tenths: i32,
    pub ossia_continuation_label_suffix: String,
    pub generate_continuation_clef_on_break: bool,
    pub generate_continuation_key_on_break: bool,
}

impl LayoutPolicyConfig {
    pub fn default_for_view(view_mode: ScoreViewMode) -> Self {
        Self {
            view_mode,
            cue_scale: CueScaleSpec::default_spec(),
            auto_hide_cues_in_full_score: true,
            auto_hide_cues_in_condensed_score: true,
            auto_split_multi_measure_rests: true,
            audition_mode_active: false,
            min_ossia_host_gap_tenths: 30,
            min_adjacent_staff_gap_tenths: 25,
            max_avoidance_shift_tenths: 120,
            ossia_continuation_label_suffix: "（续）".to_string(),
            generate_continuation_clef_on_break: true,
            generate_continuation_key_on_break: true,
        }
    }

    pub fn default_ossia_scale_percent() -> u16 {
        DEFAULT_OSSIA_SCALE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueOssiaLayoutInput {
    pub policy: LayoutPolicyConfig,
    pub staves: Vec<StaffLayoutProfile>,
    pub cue_regions: Vec<CueNoteRegion>,
    pub multi_measure_rests: Vec<MultiMeasureRestSpan>,
    pub ossia_regions: Vec<OssiaStaffRegion>,
    pub system_breaks: Vec<SystemBreakRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCueNoteLayout {
    pub cue_id: String,
    pub target_staff_id: String,
    pub visible: bool,
    pub effective_scale_percent: u16,
    pub scaled_notehead_width_tenths: i32,
    pub scaled_stem_thickness_tenths: i32,
    pub source_label_text: String,
    pub resume_label_text: String,
    pub label_position: CueLabelPosition,
    pub start_measure: u32,
    pub end_measure: u32,
    pub display_clef: Option<ClefKind>,
    pub playback_muted: bool,
    pub playback_reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RestFragmentKind {
    MultiMeasureRest,
    SingleMeasureRest,
    CueOccupiedSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRestFragment {
    pub staff_id: String,
    pub start_measure: u32,
    pub end_measure: u32,
    pub measure_count: u32,
    pub kind: RestFragmentKind,
    pub covering_cue_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssiaBarlineAnchor {
    pub align_left_barline: bool,
    pub align_right_barline: bool,
    pub start_beat_offset_ratio_bp: u16,
    pub end_beat_offset_ratio_bp: u16,
    pub connector_style: OssiaConnectorStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssiaContinuationHeader {
    pub is_continuation: bool,
    pub is_page_continuation: bool,
    pub continuation_clef: Option<ClefKind>,
    pub continuation_key_fifths: Option<i8>,
    pub show_time_signature: bool,
    pub rendered_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssiaVerticalCompensation {
    pub host_to_ossia_gap_tenths: i32,
    pub extra_system_height_tenths: i32,
    pub avoidance_shift_tenths: i32,
    pub remaining_adjacent_clearance_tenths: i32,
    pub collision_avoided: bool,
    pub overlap_unresolved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedOssiaSegment {
    pub ossia_id: String,
    pub host_staff_id: String,
    pub segment_index: usize,
    pub total_segments: usize,
    pub system_index: u32,
    pub page_index: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub placement: OssiaPlacement,
    pub scale_percent: u16,
    pub ossia_staff_height_tenths: i32,
    pub barline_anchor: OssiaBarlineAnchor,
    pub header: OssiaContinuationHeader,
    pub vertical: OssiaVerticalCompensation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub target_id: String,
    pub measure: u32,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueOssiaLayoutAuditReport {
    pub view_mode: ScoreViewMode,
    pub total_cue_regions: usize,
    pub visible_cue_regions: usize,
    pub hidden_cue_regions: usize,
    pub muted_cue_regions: usize,
    pub audible_cue_regions: usize,
    pub split_rest_fragments_total: usize,
    pub original_rest_spans_total: usize,
    pub total_ossia_regions: usize,
    pub total_ossia_segments: usize,
    pub system_break_continuations: usize,
    pub page_break_continuations: usize,
    pub total_vertical_compensation_tenths: i32,
    pub collision_avoided_count: usize,
    pub unresolved_overlap_count: usize,
    pub diagnostics: Vec<LayoutDiagnostic>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueOssiaLayoutPlan {
    pub cues: Vec<ResolvedCueNoteLayout>,
    pub rest_fragments: Vec<ResolvedRestFragment>,
    pub ossia_segments: Vec<ResolvedOssiaSegment>,
    pub audit: CueOssiaLayoutAuditReport,
}

pub fn plan_cue_and_ossia_layout(
    input: &CueOssiaLayoutInput,
) -> Result<CueOssiaLayoutPlan, CueOssiaLayoutError> {
    let staves = validate_input(input)?;
    let mut diags = Vec::new();
    let cues = resolve_cues(input, &staves, &mut diags);
    let rests = split_rests(input, &cues, &mut diags);
    let segs = resolve_ossia(input, &staves, &mut diags);
    let audit = build_audit(input, &cues, &rests, &segs, diags);
    Ok(CueOssiaLayoutPlan {
        cues,
        rest_fragments: rests,
        ossia_segments: segs,
        audit,
    })
}

pub fn format_audit_report_zh(r: &CueOssiaLayoutAuditReport) -> String {
    let mut out = vec![
        format!(
            "【提示小音符与替代声部小谱表排版审计报告】视图：{}",
            r.view_mode.label_zh()
        ),
        r.summary_zh.clone(),
        format!(
            "跨行延续 {} 次，跨页延续 {} 次，垂直补偿 {}，避让 {}，挤压 {}",
            r.system_break_continuations,
            r.page_break_continuations,
            r.total_vertical_compensation_tenths,
            r.collision_avoided_count,
            r.unresolved_overlap_count
        ),
    ];
    if !r.diagnostics.is_empty() {
        out.push(format!("诊断明细（共 {} 条）：", r.diagnostics.len()));
        for d in &r.diagnostics {
            out.push(format!(
                "[{}][第{}小节][{}] {}",
                d.severity.label_zh(),
                d.measure,
                d.target_id,
                d.message_zh
            ));
        }
    }
    out.join("\n")
}

fn d_push(
    ds: &mut Vec<LayoutDiagnostic>,
    sev: DiagnosticSeverity,
    c: DiagnosticCode,
    id: &str,
    m: u32,
    msg: String,
) {
    ds.push(LayoutDiagnostic {
        severity: sev,
        code: c,
        target_id: id.to_string(),
        measure: m,
        message_zh: msg,
    });
}

fn cfg_err(msg: String) -> CueOssiaLayoutError {
    CueOssiaLayoutError::InvalidConfig(msg)
}

fn validate_input(
    input: &CueOssiaLayoutInput,
) -> Result<BTreeMap<String, &StaffLayoutProfile>, CueOssiaLayoutError> {
    use CueOssiaLayoutError as E;
    let p = &input.policy;
    p.cue_scale.validate()?;
    if p.min_ossia_host_gap_tenths <= 0
        || p.min_adjacent_staff_gap_tenths <= 0
        || p.max_avoidance_shift_tenths <= 0
    {
        return Err(cfg_err("垂直间距与最大避让上限参数必须大于 0".to_string()));
    }

    let mut staves = BTreeMap::new();
    for s in &input.staves {
        if s.staff_height_tenths <= 0 || !(-7..=7).contains(&s.base_key_fifths) {
            return Err(cfg_err(format!(
                "谱表「{}」高度或调号五度圈非法",
                s.staff_id
            )));
        }
        if staves.insert(s.staff_id.clone(), s).is_some() {
            return Err(cfg_err(format!("谱表存在重复标识「{}」", s.staff_id)));
        }
    }

    let mut cue_ids = BTreeSet::new();
    for c in &input.cue_regions {
        if !cue_ids.insert(c.cue_id.clone()) {
            return Err(cfg_err(format!("提示小音符存在重复标识「{}」", c.cue_id)));
        }
        if !staves.contains_key(&c.target_staff_id) {
            return Err(E::UnknownStaffId(c.target_staff_id.clone()));
        }
        if c.source_instrument_label.trim().is_empty() {
            return Err(E::EmptySourceInstrumentLabel(c.cue_id.clone()));
        }
        if c.start_measure == 0 || c.start_measure > c.end_measure {
            return Err(cfg_err(format!("提示小音符「{}」小节范围非法", c.cue_id)));
        }
        if let Some(pct) = c.scale_override_percent {
            CueScaleSpec::validate_scale_percent(pct)?;
        }
    }

    let mut rests: BTreeMap<&str, Vec<(u32, u32)>> = BTreeMap::new();
    for r in &input.multi_measure_rests {
        if !staves.contains_key(&r.staff_id) {
            return Err(E::UnknownStaffId(r.staff_id.clone()));
        }
        if r.start_measure == 0 || r.start_measure > r.end_measure {
            return Err(cfg_err(format!("谱表「{}」休止区间非法", r.staff_id)));
        }
        rests
            .entry(r.staff_id.as_str())
            .or_default()
            .push((r.start_measure, r.end_measure));
    }
    for (sid, mut ranges) in rests {
        ranges.sort();
        for w in ranges.windows(2) {
            if w[0].1 >= w[1].0 {
                return Err(E::OverlappingMultiMeasureRests(
                    sid.to_string(),
                    w[0].1,
                    w[1].0,
                ));
            }
        }
    }

    let mut ossia_ids = BTreeSet::new();
    for o in &input.ossia_regions {
        if !ossia_ids.insert(o.ossia_id.clone()) {
            return Err(cfg_err(format!(
                "替代声部小谱表存在重复标识「{}」",
                o.ossia_id
            )));
        }
        if !staves.contains_key(&o.host_staff_id) {
            return Err(E::UnknownStaffId(o.host_staff_id.clone()));
        }
        if o.label.trim().is_empty()
            || !(HARD_OSSIA_MIN..=HARD_OSSIA_MAX).contains(&o.scale_percent)
            || !(-7..=7).contains(&o.key_fifths)
        {
            return Err(cfg_err(format!(
                "替代声部小谱表「{}」标签、缩放或调号非法",
                o.ossia_id
            )));
        }
        for bp in [o.start_position, o.end_position] {
            if bp.measure == 0
                || bp.beat_denominator == 0
                || bp.beat_numerator > bp.beat_denominator
            {
                return Err(cfg_err(format!(
                    "替代声部小谱表「{}」拍位分数非法",
                    o.ossia_id
                )));
            }
        }
        let same_m = o.start_position.measure == o.end_position.measure;
        if o.start_position.measure > o.end_position.measure
            || (same_m && o.start_position.offset_ratio_bp() >= o.end_position.offset_ratio_bp())
        {
            return Err(cfg_err(format!(
                "替代声部小谱表「{}」起止区间非法",
                o.ossia_id
            )));
        }
        let envs = [
            o.ossia_envelope.top_protrusion_tenths,
            o.ossia_envelope.bottom_protrusion_tenths,
            o.host_local_envelope.top_protrusion_tenths,
            o.host_local_envelope.bottom_protrusion_tenths,
        ];
        if envs.iter().any(|&v| v < 0) {
            return Err(cfg_err(format!(
                "替代声部小谱表「{}」包络突出量不能为负",
                o.ossia_id
            )));
        }
    }

    let mut prev = 0_u32;
    for b in &input.system_breaks {
        let m = b.first_measure_of_new_system;
        if m <= 1 {
            return Err(cfg_err(format!("断行小节号 {} 非法（须大于 1）", m)));
        }
        if prev != 0 && m <= prev {
            return Err(E::NonMonotonicSystemBreaks(prev, m));
        }
        prev = m;
    }
    Ok(staves)
}

fn resolve_cues(
    input: &CueOssiaLayoutInput,
    staves: &BTreeMap<String, &StaffLayoutProfile>,
    ds: &mut Vec<LayoutDiagnostic>,
) -> Vec<ResolvedCueNoteLayout> {
    use DiagnosticCode as DC;
    use DiagnosticSeverity as DS;
    let mut out = Vec::with_capacity(input.cue_regions.len());
    for c in &input.cue_regions {
        let sc = c
            .scale_override_percent
            .unwrap_or(input.policy.cue_scale.scale_percent);
        if !CueScaleSpec::is_within_recommended_range(sc) {
            let msg = format!(
                "提示小音符「{}」缩放 {}% 超出默认推荐区间（{}%–{}%）",
                c.cue_id, sc, REC_CUE_MIN, REC_CUE_MAX
            );
            d_push(
                ds,
                DS::Warning,
                DC::CueScaleOutOfRecommendedRange,
                &c.cue_id,
                c.start_measure,
                msg,
            );
        }
        let vis = match c.visibility_override {
            CueVisibilityOverride::ForceShow => true,
            CueVisibilityOverride::ForceHide => false,
            CueVisibilityOverride::Auto => match input.policy.view_mode {
                ScoreViewMode::PartScore => true,
                ScoreViewMode::FullScore | ScoreViewMode::ConductorScore => {
                    !input.policy.auto_hide_cues_in_full_score
                }
                ScoreViewMode::CondensedScore => !input.policy.auto_hide_cues_in_condensed_score,
            },
        };
        if !vis {
            let msg = format!(
                "提示小音符「{}」在{}下自动隐藏",
                c.cue_id,
                input.policy.view_mode.label_zh()
            );
            d_push(
                ds,
                DS::Info,
                DC::CueHiddenInFullScore,
                &c.cue_id,
                c.start_measure,
                msg,
            );
        }
        let base_c = staves
            .get(&c.target_staff_id)
            .map(|s| s.base_clef)
            .unwrap_or(ClefKind::Treble);
        let clef = match c.clef_behavior {
            CueClefBehavior::UseTargetStaffClef => None,
            CueClefBehavior::AdoptSourceClef => (c.source_clef != base_c).then_some(c.source_clef),
            CueClefBehavior::OctaveTransposedClef(s) if s < 0 => Some(ClefKind::TrebleOctaveDown),
            CueClefBehavior::OctaveTransposedClef(s) if s > 0 => Some(ClefKind::TrebleOctaveUp),
            CueClefBehavior::OctaveTransposedClef(_) => None,
        };
        let (muted, why) = match c.playback_policy {
            CuePlaybackPolicy::AlwaysMuted => (true, "默认静音以避免声部重复叠加"),
            CuePlaybackPolicy::AuditionOnly if input.policy.audition_mode_active => {
                (false, "试听模式已开启，允许临时回放")
            }
            CuePlaybackPolicy::AuditionOnly => (true, "未开启试听模式，保持回放静音"),
            CuePlaybackPolicy::PlayWhenSourceAbsent if c.source_track_present_in_mix => {
                (true, "源乐器已在混音中存在，保持静音")
            }
            CuePlaybackPolicy::PlayWhenSourceAbsent => (false, "源乐器缺席混音，允许替代发声"),
        };
        let code = if muted {
            DC::CuePlaybackMuted
        } else {
            DC::CuePlaybackAuditionEnabled
        };
        d_push(
            ds,
            DS::Info,
            code,
            &c.cue_id,
            c.start_measure,
            format!("提示小音符「{}」：{}", c.cue_id, why),
        );
        let resume = if c.resume_play_label.trim().is_empty() {
            "演奏".to_string()
        } else {
            c.resume_play_label.clone()
        };
        out.push(ResolvedCueNoteLayout {
            cue_id: c.cue_id.clone(),
            target_staff_id: c.target_staff_id.clone(),
            visible: vis,
            effective_scale_percent: sc,
            scaled_notehead_width_tenths: CueScaleSpec::scaled_tenths(BASE_NOTEHEAD_TENTHS, sc),
            scaled_stem_thickness_tenths: CueScaleSpec::scaled_tenths(
                BASE_STEM_TENTHS,
                input.policy.cue_scale.stem_thickness_percent,
            ),
            source_label_text: c.source_instrument_label.clone(),
            resume_label_text: resume,
            label_position: c.label_position,
            start_measure: c.start_measure,
            end_measure: c.end_measure,
            display_clef: clef,
            playback_muted: muted,
            playback_reason_zh: why.to_string(),
        });
    }
    out
}

fn split_rests(
    input: &CueOssiaLayoutInput,
    cues: &[ResolvedCueNoteLayout],
    ds: &mut Vec<LayoutDiagnostic>,
) -> Vec<ResolvedRestFragment> {
    let mut by_staff: BTreeMap<&str, Vec<&ResolvedCueNoteLayout>> = BTreeMap::new();
    for c in cues.iter().filter(|c| c.visible) {
        by_staff
            .entry(c.target_staff_id.as_str())
            .or_default()
            .push(c);
    }
    let mut out = Vec::new();
    for span in &input.multi_measure_rests {
        let mut owners: BTreeMap<u32, String> = BTreeMap::new();
        if input.policy.auto_split_multi_measure_rests
            && let Some(list) = by_staff.get(span.staff_id.as_str())
        {
            for c in list {
                for m in
                    span.start_measure.max(c.start_measure)..=span.end_measure.min(c.end_measure)
                {
                    owners.entry(m).or_insert_with(|| c.cue_id.clone());
                }
            }
        }
        if owners.is_empty() {
            out.push(make_frag(
                &span.staff_id,
                span.start_measure,
                span.end_measure,
                None,
            ));
            continue;
        }
        let (mut parts, mut cur) = (0_usize, span.start_measure);
        while cur <= span.end_measure {
            let owner = owners.get(&cur).cloned();
            let mut end = cur;
            while end < span.end_measure && owners.get(&(end + 1)).cloned() == owner {
                end += 1;
            }
            out.push(make_frag(&span.staff_id, cur, end, owner));
            parts += 1;
            cur = end + 1;
        }
        let msg = format!(
            "谱表「{}」第 {}–{} 小节休止拆分为 {} 段",
            span.staff_id, span.start_measure, span.end_measure, parts
        );
        d_push(
            ds,
            DiagnosticSeverity::Info,
            DiagnosticCode::CueRestSplitApplied,
            &span.staff_id,
            span.start_measure,
            msg,
        );
    }
    out
}

fn make_frag(sid: &str, s: u32, e: u32, cue: Option<String>) -> ResolvedRestFragment {
    let n = e - s + 1;
    let kind = if cue.is_some() {
        RestFragmentKind::CueOccupiedSpan
    } else if n == 1 {
        RestFragmentKind::SingleMeasureRest
    } else {
        RestFragmentKind::MultiMeasureRest
    };
    ResolvedRestFragment {
        staff_id: sid.to_string(),
        start_measure: s,
        end_measure: e,
        measure_count: n,
        kind,
        covering_cue_id: cue,
    }
}

fn resolve_ossia(
    input: &CueOssiaLayoutInput,
    staves: &BTreeMap<String, &StaffLayoutProfile>,
    ds: &mut Vec<LayoutDiagnostic>,
) -> Vec<ResolvedOssiaSegment> {
    use DiagnosticCode as DC;
    use DiagnosticSeverity as DS;
    let mut out = Vec::new();
    for o in &input.ossia_regions {
        let Some(host) = staves.get(&o.host_staff_id) else {
            continue;
        };
        let slices = slice_by_breaks(
            o.start_position.measure,
            o.end_position.measure,
            &input.system_breaks,
        );
        let total = slices.len();
        let ossia_h = CueScaleSpec::scaled_tenths(host.staff_height_tenths, o.scale_percent);
        let vert = compute_vertical(&input.policy, host, o, ossia_h, ds);
        let wl = matches!(
            o.barline_alignment,
            OssiaBarlineAlignment::AlignBothEnds | OssiaBarlineAlignment::AlignStartOnly
        );
        let wr = matches!(
            o.barline_alignment,
            OssiaBarlineAlignment::AlignBothEnds | OssiaBarlineAlignment::AlignEndOnly
        );
        if wl && o.start_position.offset_ratio_bp() != 0 {
            let msg = format!(
                "小谱表「{}」起始已吸附至第 {} 小节线",
                o.ossia_id, o.start_position.measure
            );
            d_push(
                ds,
                DS::Warning,
                DC::OssiaBarlineAlignmentMismatch,
                &o.ossia_id,
                o.start_position.measure,
                msg,
            );
        }
        if wr && o.end_position.offset_ratio_bp() != BP_FULL {
            let msg = format!(
                "小谱表「{}」结束已吸附至第 {} 小节末小节线",
                o.ossia_id, o.end_position.measure
            );
            d_push(
                ds,
                DS::Warning,
                DC::OssiaBarlineAlignmentMismatch,
                &o.ossia_id,
                o.end_position.measure,
                msg,
            );
        }
        for (idx, (sm, em, sys_i, page_i, by_page)) in slices.into_iter().enumerate() {
            let (first, last) = (idx == 0, idx + 1 == total);
            let anchor = OssiaBarlineAnchor {
                align_left_barline: !first || wl,
                align_right_barline: !last || wr,
                start_beat_offset_ratio_bp: if !first || wl {
                    0
                } else {
                    o.start_position.offset_ratio_bp()
                },
                end_beat_offset_ratio_bp: if !last || wr {
                    BP_FULL
                } else {
                    o.end_position.offset_ratio_bp()
                },
                connector_style: o.connector_style,
            };
            let header = if first {
                OssiaContinuationHeader {
                    is_continuation: false,
                    is_page_continuation: false,
                    continuation_clef: o.show_initial_clef.then_some(o.clef),
                    continuation_key_fifths: o.show_initial_key_signature.then_some(o.key_fifths),
                    show_time_signature: o.show_initial_time_signature,
                    rendered_label: o.label.clone(),
                }
            } else {
                let code = if by_page {
                    DC::OssiaPageBreakContinuation
                } else {
                    DC::OssiaSystemBreakContinuation
                };
                let msg = format!(
                    "小谱表「{}」第 {} 小节延续，已生成{}与调号（五度圈 {}）",
                    o.ossia_id,
                    sm,
                    o.clef.label_zh(),
                    o.key_fifths
                );
                d_push(ds, DS::Info, code, &o.ossia_id, sm, msg);
                OssiaContinuationHeader {
                    is_continuation: true,
                    is_page_continuation: by_page,
                    continuation_clef: input
                        .policy
                        .generate_continuation_clef_on_break
                        .then_some(o.clef),
                    continuation_key_fifths: input
                        .policy
                        .generate_continuation_key_on_break
                        .then_some(o.key_fifths),
                    show_time_signature: false,
                    rendered_label: format!(
                        "{}{}",
                        o.label, input.policy.ossia_continuation_label_suffix
                    ),
                }
            };
            out.push(ResolvedOssiaSegment {
                ossia_id: o.ossia_id.clone(),
                host_staff_id: o.host_staff_id.clone(),
                segment_index: idx,
                total_segments: total,
                system_index: sys_i,
                page_index: page_i,
                start_measure: sm,
                end_measure: em,
                placement: o.placement,
                scale_percent: o.scale_percent,
                ossia_staff_height_tenths: ossia_h,
                barline_anchor: anchor,
                header,
                vertical: vert.clone(),
            });
        }
    }
    out
}

fn slice_by_breaks(
    start: u32,
    end: u32,
    breaks: &[SystemBreakRule],
) -> Vec<(u32, u32, u32, u32, bool)> {
    let (mut slices, mut cur, mut sys, mut page, mut by_page) =
        (Vec::new(), start, 1_u32, 1_u32, false);
    for b in breaks {
        if b.first_measure_of_new_system <= start {
            sys += 1;
            if b.is_page_break {
                page += 1;
            }
        }
    }
    for b in breaks {
        if b.first_measure_of_new_system <= cur {
            continue;
        }
        if b.first_measure_of_new_system > end {
            break;
        }
        slices.push((cur, b.first_measure_of_new_system - 1, sys, page, by_page));
        cur = b.first_measure_of_new_system;
        sys += 1;
        by_page = b.is_page_break;
        if b.is_page_break {
            page += 1;
        }
    }
    slices.push((cur, end, sys, page, by_page));
    slices
}

fn compute_vertical(
    p: &LayoutPolicyConfig,
    host: &StaffLayoutProfile,
    o: &OssiaStaffRegion,
    oh: i32,
    ds: &mut Vec<LayoutDiagnostic>,
) -> OssiaVerticalCompensation {
    use DiagnosticCode as DC;
    use DiagnosticSeverity as DS;
    let (hf, of, oo, adj) = match o.placement {
        OssiaPlacement::Above => (
            o.host_local_envelope.top_protrusion_tenths,
            o.ossia_envelope.bottom_protrusion_tenths,
            o.ossia_envelope.top_protrusion_tenths,
            host.adjacent_upper_clearance_tenths,
        ),
        OssiaPlacement::Below => (
            o.host_local_envelope.bottom_protrusion_tenths,
            o.ossia_envelope.top_protrusion_tenths,
            o.ossia_envelope.bottom_protrusion_tenths,
            host.adjacent_lower_clearance_tenths,
        ),
    };
    let gap = p.min_ossia_host_gap_tenths + hf + of;
    let fp = gap + oh + oo;
    let def = (fp + p.min_adjacent_staff_gap_tenths) - adj;
    let (shift, extra_h, rem, avoided, unresolved) = if def <= 0 {
        (0, fp, adj - fp, false, false)
    } else if def <= p.max_avoidance_shift_tenths {
        (def, fp + def, p.min_adjacent_staff_gap_tenths, true, false)
    } else {
        let s = p.max_avoidance_shift_tenths;
        (s, fp + s, (adj + s) - fp, false, true)
    };
    let m = o.start_position.measure;
    d_push(
        ds,
        DS::Info,
        DC::OssiaVerticalClearanceAdjusted,
        &o.ossia_id,
        m,
        format!(
            "小谱表「{}」位于{}，间距 {} 补偿 {}",
            o.ossia_id,
            o.placement.label_zh(),
            gap,
            extra_h
        ),
    );
    if avoided {
        d_push(
            ds,
            DS::Warning,
            DC::OssiaCollisionAvoided,
            &o.ossia_id,
            m,
            format!(
                "小谱表「{}」触发防重叠避让，位移 {} 维持净距 {}",
                o.ossia_id, shift, rem
            ),
        );
    } else if unresolved {
        d_push(
            ds,
            DS::Error,
            DC::OssiaOverlapUnresolved,
            &o.ossia_id,
            m,
            format!(
                "小谱表「{}」触及最大避让上限 {}，剩余净距 {} 低于安全值 {}",
                o.ossia_id, p.max_avoidance_shift_tenths, rem, p.min_adjacent_staff_gap_tenths
            ),
        );
    }
    OssiaVerticalCompensation {
        host_to_ossia_gap_tenths: gap,
        extra_system_height_tenths: extra_h,
        avoidance_shift_tenths: shift,
        remaining_adjacent_clearance_tenths: rem,
        collision_avoided: avoided,
        overlap_unresolved: unresolved,
    }
}

fn build_audit(
    input: &CueOssiaLayoutInput,
    cues: &[ResolvedCueNoteLayout],
    rests: &[ResolvedRestFragment],
    segs: &[ResolvedOssiaSegment],
    diagnostics: Vec<LayoutDiagnostic>,
) -> CueOssiaLayoutAuditReport {
    let vis = cues.iter().filter(|c| c.visible).count();
    let hid = cues.len() - vis;
    let muted = cues.iter().filter(|c| c.playback_muted).count();
    let audible = cues.len() - muted;
    let sys_c = segs
        .iter()
        .filter(|s| s.header.is_continuation && !s.header.is_page_continuation)
        .count();
    let page_c = segs
        .iter()
        .filter(|s| s.header.is_continuation && s.header.is_page_continuation)
        .count();
    let total_comp: i32 = segs
        .iter()
        .map(|s| s.vertical.extra_system_height_tenths)
        .sum();
    let avoided = segs.iter().filter(|s| s.vertical.collision_avoided).count();
    let unresolved = segs
        .iter()
        .filter(|s| s.vertical.overlap_unresolved)
        .count();
    let summary_zh = format!(
        "{}排版审计：提示 {}（显 {} 隐 {} 静 {}），休止 {} 段，小谱表 {} 处 {} 段（跨行 {} 跨页 {}），补偿 {}，避让 {}，挤压 {}。",
        input.policy.view_mode.label_zh(),
        cues.len(),
        vis,
        hid,
        muted,
        rests.len(),
        input.ossia_regions.len(),
        segs.len(),
        sys_c,
        page_c,
        total_comp,
        avoided,
        unresolved
    );
    CueOssiaLayoutAuditReport {
        view_mode: input.policy.view_mode,
        total_cue_regions: cues.len(),
        visible_cue_regions: vis,
        hidden_cue_regions: hid,
        muted_cue_regions: muted,
        audible_cue_regions: audible,
        split_rest_fragments_total: rests.len(),
        original_rest_spans_total: input.multi_measure_rests.len(),
        total_ossia_regions: input.ossia_regions.len(),
        total_ossia_segments: segs.len(),
        system_break_continuations: sys_c,
        page_break_continuations: page_c,
        total_vertical_compensation_tenths: total_comp,
        collision_avoided_count: avoided,
        unresolved_overlap_count: unresolved,
        diagnostics,
        summary_zh,
    }
}

#[cfg(test)]
mod tests;
