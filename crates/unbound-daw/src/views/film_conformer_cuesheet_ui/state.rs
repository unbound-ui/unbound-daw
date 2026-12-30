use std::collections::BTreeMap;

use unbound_daw_core::film_hitpoint_solver::{
    CueSheetDocument, CueSheetEntry, CueTimecode, CueUsageKind, HitPointImportance, HitPointMarker,
    MeterSignature, RightsShare, TempoConformCandidate, TempoConformRequest, export_cmx3600_edl,
    export_cue_sheet_csv, export_cue_sheet_markdown, solve_tempo_conform,
};

use crate::views::film_conformer_cuesheet_ui::copy::{
    COPY_CHECK_EXPORT, COPY_CHECK_RIGHTS, COPY_CHECK_SCHEMA, COPY_CHECK_TIMECODE, COPY_FMT_CSV,
    COPY_FMT_EDL, COPY_FMT_MD,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const FILM_TIMELINE_BUDGET_RESERVE: usize = 1350;
pub const FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES: usize = 1000;
pub const FILM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const MAX_CONFORMER_TABLE_PRIMITIVES: usize = 460;
pub const MAX_CUESHEET_PANEL_PRIMITIVES: usize = 460;
pub const MAX_VISIBLE_CANDIDATES: usize = 5;
pub const MAX_VISIBLE_CUES: usize = 6;
pub const MAX_PREVIEW_LINES: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportFormatKind {
    Cmx3600Edl,
    CueSheetCsv,
    CueSheetMarkdown,
}

impl ExportFormatKind {
    pub const ALL: [Self; 3] = [Self::Cmx3600Edl, Self::CueSheetCsv, Self::CueSheetMarkdown];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Cmx3600Edl => COPY_FMT_EDL,
            Self::CueSheetCsv => COPY_FMT_CSV,
            Self::CueSheetMarkdown => COPY_FMT_MD,
        }
    }

    #[must_use]
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Cmx3600Edl => "edl",
            Self::CueSheetCsv => "csv",
            Self::CueSheetMarkdown => "md",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceSeverity {
    Pass,
    Warn,
    Fail,
}

impl ComplianceSeverity {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Warn => 1,
            Self::Fail => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceCheckItem {
    pub label_zh: String,
    pub detail_zh: String,
    pub severity: ComplianceSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformerCandidateRowVm {
    pub rank: usize,
    pub bpm: f64,
    pub meter: MeterSignature,
    pub max_error_ms: f64,
    pub mean_error_ms: f64,
    pub downbeat_hits: usize,
    pub beat_hits: usize,
    pub total_hitpoints: usize,
    pub score_norm: f32,
    pub adopted: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSheetRowVm {
    pub cue_number: String,
    pub title: String,
    pub start_tc: String,
    pub end_tc: String,
    pub duration_tc: String,
    pub bpm: f64,
    pub meter_label: String,
    pub usage: CueUsageKind,
    pub composer: String,
    pub rights_owner: String,
    pub rights_total_percent: u16,
    pub compliant: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmConformerRenderStats {
    pub total_primitives: usize,
    pub conformer_table_primitives: usize,
    pub cuesheet_panel_primitives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmConformerPanelAction {
    SetTheme(DawThemeId),
    SelectCandidate(usize),
    AdoptCandidate(usize),
    SelectCueIndex(usize),
    SelectExportFormat(ExportFormatKind),
    ToggleDropFrame,
    TriggerExportPreview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilmConformerCuesheetState {
    pub theme_id: DawThemeId,
    pub production_title: String,
    pub episode_or_reel: String,
    pub frame_rate: f64,
    pub drop_frame: bool,
    pub hitpoint_count: usize,
    pub candidates: Vec<ConformerCandidateRowVm>,
    pub selected_candidate_index: Option<usize>,
    pub adopted_candidate_index: Option<usize>,
    pub cue_sheet_doc: CueSheetDocument,
    pub cue_rows: Vec<CueSheetRowVm>,
    pub selected_cue_index: Option<usize>,
    pub export_format: ExportFormatKind,
    pub export_preview_lines: Vec<String>,
    pub export_byte_len: usize,
    pub export_refresh_count: u32,
    pub compliance_items: Vec<ComplianceCheckItem>,
    pub overall_severity: ComplianceSeverity,
    pub total_music_tc: String,
}

fn candidate_mean_error_ms(cand: &TempoConformCandidate) -> f64 {
    if cand.alignments.is_empty() {
        return cand.weighted_rms_error_ms.abs();
    }
    let sum: f64 = cand.alignments.iter().map(|a| a.error_ms.abs()).sum();
    sum / (cand.alignments.len() as f64)
}

fn candidate_score_norm(cand: &TempoConformCandidate) -> f32 {
    if !cand.total_score.is_finite() || cand.total_score <= 0.0 {
        return 1.0;
    }
    let raw = 1.0 / (1.0 + cand.total_score * 3.0);
    (raw as f32).clamp(0.05, 1.0)
}

fn build_demo_hitpoints(frame_rate: f64) -> Vec<HitPointMarker> {
    let specs: [(&str, &str, f64, HitPointImportance, bool); 8] = [
        (
            "hp_01",
            "片头定格",
            0.000,
            HitPointImportance::Critical,
            true,
        ),
        ("hp_02", "镜头切入", 2.000, HitPointImportance::Major, true),
        (
            "hp_03",
            "主角登场",
            4.000,
            HitPointImportance::Critical,
            true,
        ),
        ("hp_04", "转场落点", 6.500, HitPointImportance::Minor, false),
        (
            "hp_05",
            "冲突爆发",
            8.000,
            HitPointImportance::Critical,
            true,
        ),
        (
            "hp_06",
            "慢镜回望",
            10.000,
            HitPointImportance::Major,
            false,
        ),
        (
            "hp_07",
            "高潮重音",
            12.000,
            HitPointImportance::Critical,
            true,
        ),
        ("hp_08", "尾声定音", 16.000, HitPointImportance::Major, true),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (id, title, sec, importance, force_downbeat) in specs {
        if let Ok(marker) =
            HitPointMarker::from_seconds(id, title, sec, frame_rate, importance, force_downbeat, "")
        {
            out.push(marker);
        }
    }
    out
}

fn build_demo_cue_sheet(frame_rate: f64, drop_frame: bool) -> CueSheetDocument {
    let mut metadata = BTreeMap::new();
    metadata.insert("导演".to_owned(), "陈明远".to_owned());
    metadata.insert("音乐总监".to_owned(), "林致远".to_owned());

    let meter_4_4 = MeterSignature {
        numerator: 4,
        denominator: 4,
    };
    let meter_3_4 = MeterSignature {
        numerator: 3,
        denominator: 4,
    };

    let entries = vec![
        CueSheetEntry {
            cue_number: "1M1".to_owned(),
            title: "晨雾序曲".to_owned(),
            start_frame: 86_400,
            end_frame: 88_128,
            bpm: 120.0,
            meter: meter_4_4,
            usage: CueUsageKind::MainTitle,
            composer: "林致远".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "林致远".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL01A".to_owned(),
            notes: "开场大提琴独奏".to_owned(),
        },
        CueSheetEntry {
            cue_number: "1M2".to_owned(),
            title: "旧城追逐".to_owned(),
            start_frame: 88_560,
            end_frame: 90_720,
            bpm: 126.5,
            meter: meter_4_4,
            usage: CueUsageKind::BackgroundInstrumental,
            composer: "林致远".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "林致远".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 60,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 40,
                },
            ],
            reel_name: "REEL01A".to_owned(),
            notes: "打击乐推进".to_owned(),
        },
        CueSheetEntry {
            cue_number: "1M3".to_owned(),
            title: "雨夜独白".to_owned(),
            start_frame: 91_200,
            end_frame: 93_120,
            bpm: 92.0,
            meter: meter_3_4,
            usage: CueUsageKind::BackgroundVocal,
            composer: "周清禾".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "周清禾".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL01B".to_owned(),
            notes: "女声吟唱铺底".to_owned(),
        },
        CueSheetEntry {
            cue_number: "1M4".to_owned(),
            title: "剧场琴声".to_owned(),
            start_frame: 93_600,
            end_frame: 95_280,
            bpm: 108.0,
            meter: meter_3_4,
            usage: CueUsageKind::VisualInstrumental,
            composer: "周清禾".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "周清禾".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL01B".to_owned(),
            notes: "画面内实景钢琴".to_owned(),
        },
        CueSheetEntry {
            cue_number: "1M5".to_owned(),
            title: "真相浮现".to_owned(),
            start_frame: 95_760,
            end_frame: 98_160,
            bpm: 118.0,
            meter: meter_4_4,
            usage: CueUsageKind::BackgroundInstrumental,
            composer: "林致远".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "林致远".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL02A".to_owned(),
            notes: "铜管高潮定格".to_owned(),
        },
        CueSheetEntry {
            cue_number: "1M6".to_owned(),
            title: "山海终章".to_owned(),
            start_frame: 98_640,
            end_frame: 101_520,
            bpm: 84.0,
            meter: meter_4_4,
            usage: CueUsageKind::EndTitle,
            composer: "林致远".to_owned(),
            publisher: "海潮影视音乐".to_owned(),
            rights_owner: "海潮影视版权".to_owned(),
            rights_shares: vec![
                RightsShare {
                    name: "林致远".to_owned(),
                    role: "作曲".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
                RightsShare {
                    name: "海潮影视音乐".to_owned(),
                    role: "出版".to_owned(),
                    pro_affiliation: "MCSC".to_owned(),
                    share_percent: 50,
                },
            ],
            reel_name: "REEL02B".to_owned(),
            notes: "片尾滚动字幕主题".to_owned(),
        },
    ];

    CueSheetDocument {
        production_title: "山海回响".to_owned(),
        episode_or_reel: "第一集 · 卷一".to_owned(),
        frame_rate,
        drop_frame,
        entries,
        metadata,
    }
}

fn build_cue_rows(doc: &CueSheetDocument) -> Vec<CueSheetRowVm> {
    let mut rows = Vec::with_capacity(doc.entries.len());
    for entry in doc.sorted_entries() {
        let rights_total_percent: u16 = entry
            .rights_shares
            .iter()
            .fold(0u16, |acc, s| acc.saturating_add(s.share_percent));
        let compliant = entry.validate().is_ok()
            && !entry.composer.trim().is_empty()
            && !entry.rights_owner.trim().is_empty()
            && (entry.rights_shares.is_empty() || rights_total_percent == 100);
        rows.push(CueSheetRowVm {
            cue_number: entry.cue_number.clone(),
            title: entry.title.clone(),
            start_tc: entry
                .start_timecode(doc.frame_rate, doc.drop_frame)
                .format_smpte(),
            end_tc: entry
                .end_timecode(doc.frame_rate, doc.drop_frame)
                .format_smpte(),
            duration_tc: entry
                .duration_timecode(doc.frame_rate, doc.drop_frame)
                .format_smpte(),
            bpm: entry.bpm,
            meter_label: entry.meter.display_label(),
            usage: entry.usage,
            composer: entry.composer.clone(),
            rights_owner: entry.rights_owner.clone(),
            rights_total_percent,
            compliant,
        });
    }
    rows
}

fn evaluate_compliance_and_preview(
    doc: &CueSheetDocument,
    format: ExportFormatKind,
) -> (
    Vec<ComplianceCheckItem>,
    ComplianceSeverity,
    Vec<String>,
    usize,
) {
    let mut items = Vec::with_capacity(4);

    let schema_check = match doc.validate() {
        Ok(()) => ComplianceCheckItem {
            label_zh: COPY_CHECK_SCHEMA.to_owned(),
            detail_zh: format!("{} 首曲目校验通过", doc.entries.len()),
            severity: ComplianceSeverity::Pass,
        },
        Err(_) => ComplianceCheckItem {
            label_zh: COPY_CHECK_SCHEMA.to_owned(),
            detail_zh: "存在编号重复或参数异常".to_owned(),
            severity: ComplianceSeverity::Fail,
        },
    };
    items.push(schema_check);

    let mut missing_rights_count = 0usize;
    let mut bad_share_count = 0usize;
    for entry in &doc.entries {
        if entry.composer.trim().is_empty() || entry.rights_owner.trim().is_empty() {
            missing_rights_count += 1;
        }
        if !entry.rights_shares.is_empty() {
            let total: u16 = entry
                .rights_shares
                .iter()
                .fold(0u16, |acc, s| acc.saturating_add(s.share_percent));
            if total != 100 {
                bad_share_count += 1;
            }
        }
    }
    let rights_check = if bad_share_count > 0 {
        ComplianceCheckItem {
            label_zh: COPY_CHECK_RIGHTS.to_owned(),
            detail_zh: format!("{bad_share_count} 条分成未达 100%"),
            severity: ComplianceSeverity::Fail,
        }
    } else if missing_rights_count > 0 {
        ComplianceCheckItem {
            label_zh: COPY_CHECK_RIGHTS.to_owned(),
            detail_zh: format!("{missing_rights_count} 条缺少版权归属"),
            severity: ComplianceSeverity::Warn,
        }
    } else {
        ComplianceCheckItem {
            label_zh: COPY_CHECK_RIGHTS.to_owned(),
            detail_zh: "全部曲目版权 100%".to_owned(),
            severity: ComplianceSeverity::Pass,
        }
    };
    items.push(rights_check);

    let sorted = doc.sorted_entries();
    let mut overlap_count = 0usize;
    for pair in sorted.windows(2) {
        if pair[0].end_frame > pair[1].start_frame {
            overlap_count += 1;
        }
    }
    let tc_check = if overlap_count > 0 {
        ComplianceCheckItem {
            label_zh: COPY_CHECK_TIMECODE.to_owned(),
            detail_zh: format!("检测到 {overlap_count} 处时间码重叠"),
            severity: ComplianceSeverity::Warn,
        }
    } else {
        ComplianceCheckItem {
            label_zh: COPY_CHECK_TIMECODE.to_owned(),
            detail_zh: "顺序递增无重叠".to_owned(),
            severity: ComplianceSeverity::Pass,
        }
    };
    items.push(tc_check);

    let export_result = match format {
        ExportFormatKind::Cmx3600Edl => export_cmx3600_edl(doc),
        ExportFormatKind::CueSheetCsv => export_cue_sheet_csv(doc),
        ExportFormatKind::CueSheetMarkdown => export_cue_sheet_markdown(doc),
    };

    let (export_check, preview_lines, byte_len) = match export_result {
        Ok(text) => {
            let bytes = text.len();
            let lines: Vec<String> = text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .take(MAX_PREVIEW_LINES)
                .map(|line| truncate_preview_line(line, 58))
                .collect();
            (
                ComplianceCheckItem {
                    label_zh: COPY_CHECK_EXPORT.to_owned(),
                    detail_zh: format!("已生成 {bytes} 字节"),
                    severity: ComplianceSeverity::Pass,
                },
                lines,
                bytes,
            )
        }
        Err(_) => (
            ComplianceCheckItem {
                label_zh: COPY_CHECK_EXPORT.to_owned(),
                detail_zh: "导出校验未通过".to_owned(),
                severity: ComplianceSeverity::Fail,
            },
            vec!["清单存在未修复项，暂无法生成标准导出内容".to_owned()],
            0,
        ),
    };
    items.push(export_check);

    let mut overall = ComplianceSeverity::Pass;
    for item in &items {
        if item.severity.code() > overall.code() {
            overall = item.severity;
        }
    }

    (items, overall, preview_lines, byte_len)
}

fn truncate_preview_line(line: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in line.chars().enumerate() {
        if idx >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

impl FilmConformerCuesheetState {
    #[must_use]
    pub fn from_solver_outputs(
        theme_id: DawThemeId,
        frame_rate: f64,
        drop_frame: bool,
        hitpoint_count: usize,
        solver_candidates: &[TempoConformCandidate],
        mut cue_sheet_doc: CueSheetDocument,
    ) -> Self {
        cue_sheet_doc.frame_rate = frame_rate;
        cue_sheet_doc.drop_frame = drop_frame;

        let mut candidates = Vec::with_capacity(MAX_VISIBLE_CANDIDATES);
        for (idx, cand) in solver_candidates
            .iter()
            .take(MAX_VISIBLE_CANDIDATES)
            .enumerate()
        {
            candidates.push(ConformerCandidateRowVm {
                rank: cand.rank.max(idx + 1),
                bpm: cand.bpm,
                meter: cand.meter,
                max_error_ms: cand.max_error_ms,
                mean_error_ms: candidate_mean_error_ms(cand),
                downbeat_hits: cand.downbeat_hits,
                beat_hits: cand.beat_hits,
                total_hitpoints: cand.total_hitpoints,
                score_norm: candidate_score_norm(cand),
                adopted: idx == 0,
                selected: idx == 0,
            });
        }

        let selected_candidate_index = if candidates.is_empty() { None } else { Some(0) };
        let adopted_candidate_index = if candidates.is_empty() { None } else { Some(0) };
        let cue_rows = build_cue_rows(&cue_sheet_doc);
        let selected_cue_index = if cue_rows.is_empty() { None } else { Some(0) };
        let export_format = ExportFormatKind::Cmx3600Edl;
        let (compliance_items, overall_severity, export_preview_lines, export_byte_len) =
            evaluate_compliance_and_preview(&cue_sheet_doc, export_format);
        let total_music_tc = CueTimecode::from_frame_index(
            cue_sheet_doc.total_music_frames(),
            cue_sheet_doc.frame_rate,
            cue_sheet_doc.drop_frame,
        )
        .format_smpte();

        Self {
            theme_id,
            production_title: cue_sheet_doc.production_title.clone(),
            episode_or_reel: cue_sheet_doc.episode_or_reel.clone(),
            frame_rate,
            drop_frame,
            hitpoint_count,
            candidates,
            selected_candidate_index,
            adopted_candidate_index,
            cue_sheet_doc,
            cue_rows,
            selected_cue_index,
            export_format,
            export_preview_lines,
            export_byte_len,
            export_refresh_count: 1,
            compliance_items,
            overall_severity,
            total_music_tc,
        }
    }

    #[must_use]
    pub fn default_demo(theme_id: DawThemeId) -> Self {
        let frame_rate = 24.0;
        let drop_frame = false;
        let hitpoints = build_demo_hitpoints(frame_rate);
        let hitpoint_count = hitpoints.len();
        let request = TempoConformRequest {
            hitpoints,
            frame_rate,
            anchor_seconds: 0.0,
            bpm_min: 76.0,
            bpm_max: 144.0,
            bpm_step: 1.0,
            candidate_meters: vec![
                MeterSignature {
                    numerator: 4,
                    denominator: 4,
                },
                MeterSignature {
                    numerator: 3,
                    denominator: 4,
                },
                MeterSignature {
                    numerator: 6,
                    denominator: 8,
                },
                MeterSignature {
                    numerator: 5,
                    denominator: 4,
                },
            ],
            downbeat_weight: 2.0,
            smoothness_weight: 0.12,
            reference_bpm: Some(120.0),
            hit_tolerance_ms: 22.0,
            top_k: MAX_VISIBLE_CANDIDATES,
        };
        let solved = solve_tempo_conform(&request).unwrap_or_default();
        let doc = build_demo_cue_sheet(frame_rate, drop_frame);
        Self::from_solver_outputs(
            theme_id,
            frame_rate,
            drop_frame,
            hitpoint_count,
            &solved,
            doc,
        )
    }

    #[must_use]
    pub fn adopted_candidate(&self) -> Option<&ConformerCandidateRowVm> {
        self.adopted_candidate_index
            .and_then(|idx| self.candidates.get(idx))
    }

    #[must_use]
    pub fn apply_action(&self, action: &FilmConformerPanelAction) -> Self {
        let mut next = self.clone();
        match action {
            FilmConformerPanelAction::SetTheme(theme_id) => {
                next.theme_id = *theme_id;
            }
            FilmConformerPanelAction::SelectCandidate(index) => {
                if *index < next.candidates.len() {
                    next.selected_candidate_index = Some(*index);
                    for (idx, cand) in next.candidates.iter_mut().enumerate() {
                        cand.selected = idx == *index;
                    }
                }
            }
            FilmConformerPanelAction::AdoptCandidate(index) => {
                if let Some(chosen) = next.candidates.get(*index).cloned() {
                    next.adopted_candidate_index = Some(*index);
                    next.selected_candidate_index = Some(*index);
                    for (idx, cand) in next.candidates.iter_mut().enumerate() {
                        cand.adopted = idx == *index;
                        cand.selected = idx == *index;
                    }
                    if let Some(cue_idx) = next.selected_cue_index
                        && let Some(entry) = next.cue_sheet_doc.entries.get_mut(cue_idx)
                    {
                        entry.bpm = chosen.bpm;
                        entry.meter = chosen.meter;
                    }
                    next.recompute_export_and_compliance();
                }
            }
            FilmConformerPanelAction::SelectCueIndex(index) => {
                if *index < next.cue_rows.len() {
                    next.selected_cue_index = Some(*index);
                }
            }
            FilmConformerPanelAction::SelectExportFormat(format) => {
                next.export_format = *format;
                next.recompute_export_and_compliance();
            }
            FilmConformerPanelAction::ToggleDropFrame => {
                next.drop_frame = !next.drop_frame;
                next.cue_sheet_doc.drop_frame = next.drop_frame;
                next.recompute_export_and_compliance();
            }
            FilmConformerPanelAction::TriggerExportPreview => {
                next.export_refresh_count = next.export_refresh_count.saturating_add(1);
                next.recompute_export_and_compliance();
            }
        }
        next
    }

    pub fn recompute_export_and_compliance(&mut self) {
        self.cue_rows = build_cue_rows(&self.cue_sheet_doc);
        let (items, overall, lines, bytes) =
            evaluate_compliance_and_preview(&self.cue_sheet_doc, self.export_format);
        self.compliance_items = items;
        self.overall_severity = overall;
        self.export_preview_lines = lines;
        self.export_byte_len = bytes;
        self.total_music_tc = CueTimecode::from_frame_index(
            self.cue_sheet_doc.total_music_frames(),
            self.cue_sheet_doc.frame_rate,
            self.cue_sheet_doc.drop_frame,
        )
        .format_smpte();
    }
}

impl Default for FilmConformerCuesheetState {
    fn default() -> Self {
        Self::default_demo(DawThemeId::Dark)
    }
}
