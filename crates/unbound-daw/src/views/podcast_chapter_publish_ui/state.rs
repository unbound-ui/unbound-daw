use unbound_ui::math::{Rect, Vec2};

use crate::views::podcast_chapter_publish_ui::copy::{
    COPY_NEW_CHAPTER_PREFIX, COPY_NEW_CHAPTER_SUMMARY,
};

pub type Point = Vec2;

pub const PODCAST_DIALOGUE_MAX_PRIMITIVES: usize = 1300;
pub const PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES: usize = 1050;
pub const PODCAST_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const PODCAST_WORKBENCH_HARD_CAP: usize = 2400;

pub const MAX_VISIBLE_CHAPTER_ROWS: usize = 24;
pub const VOICE_MACRO_CHOICE_COUNT: usize = 3;
pub const VOICE_METER_CHANNEL_COUNT: usize = 4;
pub const PUBLISH_PLATFORM_COUNT: usize = 5;
pub const MAX_COMPLIANCE_ITEMS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum VoiceMacroChoice {
    #[default]
    ClearVoice,
    RadioWarmth,
    RoundtableBalance,
}

impl VoiceMacroChoice {
    pub const ALL: [Self; VOICE_MACRO_CHOICE_COUNT] =
        [Self::ClearVoice, Self::RadioWarmth, Self::RoundtableBalance];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::ClearVoice => 0,
            Self::RadioWarmth => 1,
            Self::RoundtableBalance => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PublishPlatformChoice {
    #[default]
    ApplePodcastsStereo,
    ApplePodcastsMono,
    AesTd1008Stereo,
    AesTd1008Mono,
    SpotifyPodcast,
}

impl PublishPlatformChoice {
    pub const ALL: [Self; PUBLISH_PLATFORM_COUNT] = [
        Self::ApplePodcastsStereo,
        Self::ApplePodcastsMono,
        Self::AesTd1008Stereo,
        Self::AesTd1008Mono,
        Self::SpotifyPodcast,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::ApplePodcastsStereo => 0,
            Self::ApplePodcastsMono => 1,
            Self::AesTd1008Stereo => 2,
            Self::AesTd1008Mono => 3,
            Self::SpotifyPodcast => 4,
        }
    }

    #[must_use]
    pub const fn target_lufs(self) -> f64 {
        match self {
            Self::ApplePodcastsStereo | Self::AesTd1008Stereo => -16.0,
            Self::ApplePodcastsMono | Self::AesTd1008Mono => -19.0,
            Self::SpotifyPodcast => -14.0,
        }
    }

    #[must_use]
    pub const fn target_true_peak_dbtp(self) -> f64 {
        -1.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PodcastPublishAction {
    SelectChapter { chapter_id: String },
    AddChapterAtPlayhead,
    DeleteChapter { chapter_id: String },
    MoveChapterOrder { chapter_id: String, delta: i8 },
    ApplyVoiceMacro { preset: VoiceMacroChoice },
    SelectDeliveryPlatform { platform: PublishPlatformChoice },
    TriggerPublishPackageExport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterRowVm {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub cover_index: Option<u16>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub show_in_toc: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceMacroMeterVm {
    pub plosive_gr_db: f64,
    pub denoise_gr_db: f64,
    pub de_esser_gr_db: f64,
    pub dugan_gr_db: f64,
}

impl Default for VoiceMacroMeterVm {
    fn default() -> Self {
        Self {
            plosive_gr_db: -3.2,
            denoise_gr_db: -9.5,
            de_esser_gr_db: -4.8,
            dugan_gr_db: -6.4,
        }
    }
}

impl VoiceMacroMeterVm {
    #[must_use]
    pub const fn values(self) -> [f64; VOICE_METER_CHANNEL_COUNT] {
        [
            self.plosive_gr_db,
            self.denoise_gr_db,
            self.de_esser_gr_db,
            self.dugan_gr_db,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceStatus {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformComplianceRowVm {
    pub id: String,
    pub label: String,
    pub measured_text: String,
    pub target_text: String,
    pub status: ComplianceStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PodcastChapterPublishState {
    pub chapters: Vec<ChapterRowVm>,
    pub selected_chapter_id: Option<String>,
    pub active_macro: VoiceMacroChoice,
    pub voice_meter: VoiceMacroMeterVm,
    pub selected_platform: PublishPlatformChoice,
    pub compliance_items: Vec<PlatformComplianceRowVm>,
    pub export_ready: bool,
}

impl Default for PodcastChapterPublishState {
    fn default() -> Self {
        Self::sample_studio_state()
    }
}

impl PodcastChapterPublishState {
    #[must_use]
    pub fn sample_studio_state() -> Self {
        let chapters = vec![
            ChapterRowVm {
                id: String::from("chap-01"),
                title: String::from("开场与本期主题"),
                summary: String::from("主持人与嘉宾自我介绍"),
                cover_index: Some(1),
                start_ms: 0,
                end_ms: 180_000,
                show_in_toc: true,
            },
            ChapterRowVm {
                id: String::from("chap-02"),
                title: String::from("核心议题深度讨论"),
                summary: String::from("围绕一线实践展开圆桌对谈"),
                cover_index: Some(2),
                start_ms: 180_000,
                end_ms: 960_000,
                show_in_toc: true,
            },
            ChapterRowVm {
                id: String::from("chap-03"),
                title: String::from("听众问答与收尾"),
                summary: String::from("精选评论回复与下期预告"),
                cover_index: Some(3),
                start_ms: 960_000,
                end_ms: 1_320_000,
                show_in_toc: true,
            },
        ];
        Self {
            chapters,
            selected_chapter_id: Some(String::from("chap-01")),
            active_macro: VoiceMacroChoice::ClearVoice,
            voice_meter: VoiceMacroMeterVm::default(),
            selected_platform: PublishPlatformChoice::ApplePodcastsStereo,
            compliance_items: default_compliance_items(PublishPlatformChoice::ApplePodcastsStereo),
            export_ready: true,
        }
    }

    #[must_use]
    pub fn full_load_sample() -> Self {
        let mut chapters = Vec::with_capacity(MAX_VISIBLE_CHAPTER_ROWS);
        for idx in 0..MAX_VISIBLE_CHAPTER_ROWS {
            let start_ms = (idx as u64) * 180_000;
            let end_ms = start_ms + 180_000;
            chapters.push(ChapterRowVm {
                id: format!("chap-{:02}", idx + 1),
                title: format!("第 {} 节讨论", idx + 1),
                summary: format!("本节核心观点与嘉宾摘要 {}", idx + 1),
                cover_index: Some((idx % 6 + 1) as u16),
                start_ms,
                end_ms,
                show_in_toc: true,
            });
        }
        Self {
            chapters,
            selected_chapter_id: Some(String::from("chap-01")),
            active_macro: VoiceMacroChoice::RoundtableBalance,
            voice_meter: VoiceMacroMeterVm {
                plosive_gr_db: -5.4,
                denoise_gr_db: -11.2,
                de_esser_gr_db: -6.8,
                dugan_gr_db: -10.6,
            },
            selected_platform: PublishPlatformChoice::ApplePodcastsStereo,
            compliance_items: default_compliance_items(PublishPlatformChoice::ApplePodcastsStereo),
            export_ready: true,
        }
    }
}

#[must_use]
pub fn default_compliance_items(platform: PublishPlatformChoice) -> Vec<PlatformComplianceRowVm> {
    let target_lufs = platform.target_lufs();
    let target_tp = platform.target_true_peak_dbtp();
    vec![
        PlatformComplianceRowVm {
            id: String::from("comp-lufs"),
            label: String::from("综合响度达标"),
            measured_text: format!("{target_lufs:.1} 响度单位"),
            target_text: format!("{target_lufs:.1} ± 1.0"),
            status: ComplianceStatus::Pass,
        },
        PlatformComplianceRowVm {
            id: String::from("comp-tp"),
            label: String::from("真实峰值安全"),
            measured_text: String::from("-1.2 峰值分贝"),
            target_text: format!("不高于 {target_tp:.1}"),
            status: ComplianceStatus::Pass,
        },
        PlatformComplianceRowVm {
            id: String::from("comp-chap"),
            label: String::from("章节时间轴连续"),
            measured_text: String::from("无重叠区间"),
            target_text: String::from("严格升序"),
            status: ComplianceStatus::Pass,
        },
        PlatformComplianceRowVm {
            id: String::from("comp-cover"),
            label: String::from("封面尺寸与索引"),
            measured_text: String::from("3000×3000"),
            target_text: String::from("正方形高清"),
            status: ComplianceStatus::Pass,
        },
        PlatformComplianceRowVm {
            id: String::from("comp-meta"),
            label: String::from("订阅与章节元数据"),
            measured_text: String::from("标题作者完整"),
            target_text: String::from("必填项齐全"),
            status: ComplianceStatus::Pass,
        },
    ]
}

pub fn apply_podcast_publish_action(
    state: &mut PodcastChapterPublishState,
    action: &PodcastPublishAction,
) -> bool {
    match action {
        PodcastPublishAction::SelectChapter { chapter_id } => {
            if state.chapters.iter().any(|c| &c.id == chapter_id) {
                state.selected_chapter_id = Some(chapter_id.clone());
                true
            } else {
                false
            }
        }
        PodcastPublishAction::AddChapterAtPlayhead => {
            let next_idx = state.chapters.len() + 1;
            let start_ms = state.chapters.last().map_or(0, |c| c.end_ms);
            let end_ms = start_ms.saturating_add(120_000);
            let id = format!("chap-{next_idx:02}");
            state.chapters.push(ChapterRowVm {
                id: id.clone(),
                title: format!("{COPY_NEW_CHAPTER_PREFIX} {next_idx}"),
                summary: String::from(COPY_NEW_CHAPTER_SUMMARY),
                cover_index: Some(1),
                start_ms,
                end_ms,
                show_in_toc: true,
            });
            state.selected_chapter_id = Some(id);
            true
        }
        PodcastPublishAction::DeleteChapter { chapter_id } => {
            if let Some(pos) = state.chapters.iter().position(|c| &c.id == chapter_id) {
                state.chapters.remove(pos);
                if state.selected_chapter_id.as_deref() == Some(chapter_id.as_str()) {
                    state.selected_chapter_id = state.chapters.first().map(|c| c.id.clone());
                }
                true
            } else {
                false
            }
        }
        PodcastPublishAction::MoveChapterOrder { chapter_id, delta } => {
            if *delta == 0 {
                return false;
            }
            let Some(pos) = state.chapters.iter().position(|c| &c.id == chapter_id) else {
                return false;
            };
            let target = if *delta < 0 {
                pos.checked_sub(delta.unsigned_abs() as usize)
            } else {
                let next = pos.saturating_add(*delta as usize);
                if next < state.chapters.len() {
                    Some(next)
                } else {
                    None
                }
            };
            let Some(target_idx) = target else {
                return false;
            };
            if target_idx == pos || target_idx >= state.chapters.len() {
                return false;
            }
            let item = state.chapters.remove(pos);
            state.chapters.insert(target_idx, item);
            true
        }
        PodcastPublishAction::ApplyVoiceMacro { preset } => {
            state.active_macro = *preset;
            true
        }
        PodcastPublishAction::SelectDeliveryPlatform { platform } => {
            state.selected_platform = *platform;
            state.compliance_items = default_compliance_items(*platform);
            state.export_ready = state
                .compliance_items
                .iter()
                .all(|item| item.status != ComplianceStatus::Fail);
            true
        }
        PodcastPublishAction::TriggerPublishPackageExport => state.export_ready,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PodcastPublishRenderReport {
    pub chapter_section_primitives: usize,
    pub voice_macro_section_primitives: usize,
    pub compliance_section_primitives: usize,
    pub total_primitives: usize,
    pub visible_chapter_count: usize,
    pub visible_compliance_count: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChapterRowRects {
    pub row_rect: Rect,
    pub cover_rect: Rect,
    pub title_rect: Rect,
    pub time_rect: Rect,
    pub move_up_rect: Rect,
    pub move_down_rect: Rect,
    pub delete_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PodcastPublishLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub title_rect: Rect,
    pub count_badge_rect: Rect,
    pub add_chapter_rect: Rect,
    pub chapters_panel_rect: Rect,
    pub chapters_header_rect: Rect,
    pub chapter_rows: Vec<ChapterRowRects>,
    pub macro_panel_rect: Rect,
    pub macro_header_rect: Rect,
    pub macro_button_rects: [Rect; VOICE_MACRO_CHOICE_COUNT],
    pub meter_row_rects: [Rect; VOICE_METER_CHANNEL_COUNT],
    pub compliance_panel_rect: Rect,
    pub compliance_header_rect: Rect,
    pub platform_button_rects: [Rect; PUBLISH_PLATFORM_COUNT],
    pub compliance_row_rects: Vec<Rect>,
    pub export_hint_rect: Rect,
    pub export_button_rect: Rect,
}

impl PodcastPublishLayout {
    #[must_use]
    pub fn compute(bounds: Rect, chapter_count: usize, compliance_count: usize) -> Self {
        let width = bounds.size.x.max(320.0);
        let height = bounds.size.y.max(480.0);
        let root_rect = Rect::new(bounds.origin.x, bounds.origin.y, width, height);

        let pad = 12.0;
        let gap = 10.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_y = root_rect.origin.y + pad;
        let inner_w = (width - pad * 2.0).max(296.0);
        let inner_h = (height - pad * 2.0).max(456.0);

        let header_h = 36.0;
        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);
        let add_w = 88.0;
        let badge_w = 68.0;
        let add_chapter_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - add_w - 6.0,
            header_rect.origin.y + 5.0,
            add_w,
            header_h - 10.0,
        );
        let count_badge_rect = Rect::new(
            add_chapter_rect.origin.x - badge_w - 8.0,
            header_rect.origin.y + 5.0,
            badge_w,
            header_h - 10.0,
        );
        let title_rect = Rect::new(
            header_rect.origin.x + 8.0,
            header_rect.origin.y + 4.0,
            (count_badge_rect.origin.x - header_rect.origin.x - 14.0).max(80.0),
            header_h - 8.0,
        );

        let body_y = inner_y + header_h + gap;
        let body_h = (inner_h - header_h - gap).max(360.0);

        let (chapters_panel_rect, macro_panel_rect, compliance_panel_rect) = if inner_w >= 880.0 {
            let left_w = ((inner_w - gap) * 0.54).floor();
            let right_w = (inner_w - gap - left_w).max(280.0);
            let right_x = inner_x + left_w + gap;
            let macro_h = ((body_h - gap) * 0.44).floor().max(168.0);
            let compliance_h = (body_h - gap - macro_h).max(180.0);
            (
                Rect::new(inner_x, body_y, left_w, body_h),
                Rect::new(right_x, body_y, right_w, macro_h),
                Rect::new(right_x, body_y + macro_h + gap, right_w, compliance_h),
            )
        } else {
            let macro_h = 166.0;
            let compliance_h = 228.0;
            let chapters_h = (body_h - macro_h - compliance_h - gap * 2.0).max(180.0);
            let macro_y = body_y + chapters_h + gap;
            let compliance_y = macro_y + macro_h + gap;
            (
                Rect::new(inner_x, body_y, inner_w, chapters_h),
                Rect::new(inner_x, macro_y, inner_w, macro_h),
                Rect::new(inner_x, compliance_y, inner_w, compliance_h),
            )
        };

        let section_pad = 8.0;
        let section_hdr_h = 22.0;

        let chapters_header_rect = Rect::new(
            chapters_panel_rect.origin.x + section_pad,
            chapters_panel_rect.origin.y + section_pad,
            (chapters_panel_rect.size.x - section_pad * 2.0).max(120.0),
            section_hdr_h,
        );

        let visible_chapters = chapter_count.min(MAX_VISIBLE_CHAPTER_ROWS);
        let list_y = chapters_header_rect.origin.y + section_hdr_h + 4.0;
        let list_h =
            (chapters_panel_rect.origin.y + chapters_panel_rect.size.y - section_pad - list_y)
                .max(24.0);
        let row_gap = 2.0;
        let slot_count = visible_chapters.max(1) as f32;
        let raw_row_h = (list_h - row_gap * (slot_count - 1.0)) / slot_count;
        let row_h = raw_row_h.clamp(14.0, 32.0);
        let list_w = chapters_header_rect.size.x;

        let mut chapter_rows = Vec::with_capacity(visible_chapters);
        for idx in 0..visible_chapters {
            let ry = list_y + (idx as f32) * (row_h + row_gap);
            let row_rect = Rect::new(chapters_header_rect.origin.x, ry, list_w, row_h);
            let btn_h = (row_h - 4.0).max(10.0);
            let btn_y = ry + (row_h - btn_h) * 0.5;
            let btn_w = 32.0;
            let btn_gap = 3.0;

            let delete_rect = Rect::new(
                row_rect.origin.x + row_rect.size.x - btn_w - 4.0,
                btn_y,
                btn_w,
                btn_h,
            );
            let move_down_rect =
                Rect::new(delete_rect.origin.x - btn_w - btn_gap, btn_y, btn_w, btn_h);
            let move_up_rect = Rect::new(
                move_down_rect.origin.x - btn_w - btn_gap,
                btn_y,
                btn_w,
                btn_h,
            );
            let time_w = 88.0;
            let time_rect = Rect::new(
                move_up_rect.origin.x - time_w - 6.0,
                ry + 1.0,
                time_w,
                (row_h - 2.0).max(10.0),
            );
            let cover_w = 34.0;
            let cover_rect = Rect::new(row_rect.origin.x + 4.0, btn_y, cover_w, btn_h);
            let title_x = cover_rect.origin.x + cover_w + 6.0;
            let title_w = (time_rect.origin.x - title_x - 4.0).max(40.0);
            let title_rect = Rect::new(title_x, ry + 1.0, title_w, (row_h - 2.0).max(10.0));

            chapter_rows.push(ChapterRowRects {
                row_rect,
                cover_rect,
                title_rect,
                time_rect,
                move_up_rect,
                move_down_rect,
                delete_rect,
            });
        }

        let macro_header_rect = Rect::new(
            macro_panel_rect.origin.x + section_pad,
            macro_panel_rect.origin.y + section_pad,
            (macro_panel_rect.size.x - section_pad * 2.0).max(120.0),
            section_hdr_h,
        );
        let macro_btn_y = macro_header_rect.origin.y + section_hdr_h + 6.0;
        let macro_btn_h = 44.0;
        let macro_btn_gap = 6.0;
        let macro_btn_w = ((macro_header_rect.size.x
            - macro_btn_gap * ((VOICE_MACRO_CHOICE_COUNT - 1) as f32))
            / (VOICE_MACRO_CHOICE_COUNT as f32))
            .max(60.0);
        let macro_button_rects = [
            Rect::new(
                macro_header_rect.origin.x,
                macro_btn_y,
                macro_btn_w,
                macro_btn_h,
            ),
            Rect::new(
                macro_header_rect.origin.x + macro_btn_w + macro_btn_gap,
                macro_btn_y,
                macro_btn_w,
                macro_btn_h,
            ),
            Rect::new(
                macro_header_rect.origin.x + (macro_btn_w + macro_btn_gap) * 2.0,
                macro_btn_y,
                macro_btn_w,
                macro_btn_h,
            ),
        ];

        let meters_y = macro_btn_y + macro_btn_h + 8.0;
        let meters_h =
            (macro_panel_rect.origin.y + macro_panel_rect.size.y - section_pad - meters_y)
                .max(56.0);
        let meter_gap = 4.0;
        let meter_row_h = ((meters_h - meter_gap * ((VOICE_METER_CHANNEL_COUNT - 1) as f32))
            / (VOICE_METER_CHANNEL_COUNT as f32))
            .max(12.0);
        let meter_row_rects = [
            Rect::new(
                macro_header_rect.origin.x,
                meters_y,
                macro_header_rect.size.x,
                meter_row_h,
            ),
            Rect::new(
                macro_header_rect.origin.x,
                meters_y + (meter_row_h + meter_gap),
                macro_header_rect.size.x,
                meter_row_h,
            ),
            Rect::new(
                macro_header_rect.origin.x,
                meters_y + (meter_row_h + meter_gap) * 2.0,
                macro_header_rect.size.x,
                meter_row_h,
            ),
            Rect::new(
                macro_header_rect.origin.x,
                meters_y + (meter_row_h + meter_gap) * 3.0,
                macro_header_rect.size.x,
                meter_row_h,
            ),
        ];

        let compliance_header_rect = Rect::new(
            compliance_panel_rect.origin.x + section_pad,
            compliance_panel_rect.origin.y + section_pad,
            (compliance_panel_rect.size.x - section_pad * 2.0).max(120.0),
            section_hdr_h,
        );
        let plat_y = compliance_header_rect.origin.y + section_hdr_h + 4.0;
        let plat_h = 24.0;
        let plat_gap = 4.0;
        let plat_w = ((compliance_header_rect.size.x
            - plat_gap * ((PUBLISH_PLATFORM_COUNT - 1) as f32))
            / (PUBLISH_PLATFORM_COUNT as f32))
            .max(44.0);
        let platform_button_rects = [
            Rect::new(compliance_header_rect.origin.x, plat_y, plat_w, plat_h),
            Rect::new(
                compliance_header_rect.origin.x + (plat_w + plat_gap),
                plat_y,
                plat_w,
                plat_h,
            ),
            Rect::new(
                compliance_header_rect.origin.x + (plat_w + plat_gap) * 2.0,
                plat_y,
                plat_w,
                plat_h,
            ),
            Rect::new(
                compliance_header_rect.origin.x + (plat_w + plat_gap) * 3.0,
                plat_y,
                plat_w,
                plat_h,
            ),
            Rect::new(
                compliance_header_rect.origin.x + (plat_w + plat_gap) * 4.0,
                plat_y,
                plat_w,
                plat_h,
            ),
        ];

        let footer_h = 30.0;
        let footer_y =
            compliance_panel_rect.origin.y + compliance_panel_rect.size.y - section_pad - footer_h;
        let export_btn_w = 112.0;
        let export_button_rect = Rect::new(
            compliance_header_rect.origin.x + compliance_header_rect.size.x - export_btn_w,
            footer_y,
            export_btn_w,
            footer_h,
        );
        let export_hint_rect = Rect::new(
            compliance_header_rect.origin.x,
            footer_y + 4.0,
            (export_button_rect.origin.x - compliance_header_rect.origin.x - 8.0).max(60.0),
            footer_h - 8.0,
        );

        let visible_compliance = compliance_count.min(MAX_COMPLIANCE_ITEMS);
        let comp_list_y = plat_y + plat_h + 6.0;
        let comp_list_h = (footer_y - 6.0 - comp_list_y).max(24.0);
        let comp_gap = 3.0;
        let comp_slots = visible_compliance.max(1) as f32;
        let comp_row_h =
            ((comp_list_h - comp_gap * (comp_slots - 1.0)) / comp_slots).clamp(16.0, 28.0);
        let mut compliance_row_rects = Vec::with_capacity(visible_compliance);
        for idx in 0..visible_compliance {
            let cy = comp_list_y + (idx as f32) * (comp_row_h + comp_gap);
            compliance_row_rects.push(Rect::new(
                compliance_header_rect.origin.x,
                cy,
                compliance_header_rect.size.x,
                comp_row_h,
            ));
        }

        Self {
            root_rect,
            header_rect,
            title_rect,
            count_badge_rect,
            add_chapter_rect,
            chapters_panel_rect,
            chapters_header_rect,
            chapter_rows,
            macro_panel_rect,
            macro_header_rect,
            macro_button_rects,
            meter_row_rects,
            compliance_panel_rect,
            compliance_header_rect,
            platform_button_rects,
            compliance_row_rects,
            export_hint_rect,
            export_button_rect,
        }
    }
}
