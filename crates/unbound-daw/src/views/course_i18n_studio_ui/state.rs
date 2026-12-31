use std::collections::BTreeMap;

use crate::views::studio_theme::ssot::DawThemeId;

pub const COURSE_I18N_STUDIO_MAX_PRIMITIVES: usize = 950;
pub const TEMPLATE_HUB_BUDGET_REFERENCE_PRIMITIVES: usize = 1150;
pub const EDUHUB_COMBINED_BUDGET_LIMIT: usize = 2400;
pub const MAX_VISIBLE_ROWS: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    #[default]
    Course,
    Terminology,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum LocaleTag {
    #[default]
    ZhCn,
    ZhTw,
    EnUs,
    JaJp,
    DeDe,
}

impl LocaleTag {
    pub const ALL: [Self; 5] = [Self::ZhCn, Self::ZhTw, Self::EnUs, Self::JaJp, Self::DeDe];

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::ZhTw => "zh-TW",
            Self::EnUs => "en-US",
            Self::JaJp => "ja-JP",
            Self::DeDe => "de-DE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TermDomain {
    Transport,
    Mixer,
    Automation,
    Midi,
    Synthesis,
    SpatialAudio,
    Mastering,
    Education,
}

impl TermDomain {
    pub const ALL: [Self; 8] = [
        Self::Transport,
        Self::Mixer,
        Self::Automation,
        Self::Midi,
        Self::Synthesis,
        Self::SpatialAudio,
        Self::Mastering,
        Self::Education,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssertionStatus {
    Passed,
    Failed,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseAssertion {
    pub id: String,
    pub label_zh: String,
    pub status: AssertionStatus,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseLesson {
    pub id: String,
    pub title_zh: String,
    pub instruction_zh: String,
    pub hint_zh: String,
    pub assertions: Vec<CourseAssertion>,
    pub max_points: u32,
}

impl CourseLesson {
    #[must_use]
    pub fn passed_count(&self) -> usize {
        self.assertions
            .iter()
            .filter(|a| a.status == AssertionStatus::Passed)
            .count()
    }

    #[must_use]
    pub fn earned_points(&self) -> u32 {
        let total = self.assertions.len();
        if total == 0 {
            return 0;
        }
        let passed = self.passed_count();
        let numer = u64::from(self.max_points).saturating_mul(passed as u64);
        let denom = total as u64;
        (numer / denom) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermIssueKind {
    None,
    MissingKey,
    PlaceholderMismatch,
    ForbiddenVariant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermEntry {
    pub key: String,
    pub domain: TermDomain,
    pub source_zh: String,
    pub translations: BTreeMap<LocaleTag, String>,
    pub forbidden_variants: BTreeMap<LocaleTag, Vec<String>>,
}

impl TermEntry {
    #[must_use]
    pub fn translation_for(&self, locale: LocaleTag) -> Option<&str> {
        self.translations.get(&locale).map(String::as_str)
    }

    #[must_use]
    pub fn detect_issue(&self, locale: LocaleTag) -> TermIssueKind {
        let Some(target) = self.translations.get(&locale) else {
            return TermIssueKind::MissingKey;
        };
        if target.trim().is_empty() {
            return TermIssueKind::MissingKey;
        }
        let source_tokens = extract_placeholders(&self.source_zh);
        let target_tokens = extract_placeholders(target);
        if source_tokens != target_tokens {
            return TermIssueKind::PlaceholderMismatch;
        }
        if let Some(banned) = self.forbidden_variants.get(&locale)
            && banned.iter().any(|word| target.contains(word.as_str()))
        {
            return TermIssueKind::ForbiddenVariant;
        }
        TermIssueKind::None
    }
}

fn extract_placeholders(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' {
            let mut token = String::new();
            let mut closed = false;
            for inner in chars.by_ref() {
                if inner == '}' {
                    closed = true;
                    break;
                }
                token.push(inner);
            }
            if closed && !token.is_empty() {
                tokens.push(token);
            }
        }
    }
    tokens.sort();
    tokens
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourseI18nStudioAction {
    None,
    SwitchTab(StudioTab),
    SelectLesson(usize),
    ToggleHint,
    ToggleAssertion(usize),
    SwitchLocale(LocaleTag),
    FilterDomain(Option<TermDomain>),
    SelectTerm(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseI18nStudioState {
    pub theme_id: DawThemeId,
    pub active_tab: StudioTab,
    pub lessons: Vec<CourseLesson>,
    pub active_lesson_idx: usize,
    pub hint_expanded: bool,
    pub course_scroll_offset: usize,
    pub active_locale: LocaleTag,
    pub active_domain: Option<TermDomain>,
    pub terms: Vec<TermEntry>,
    pub selected_term_idx: usize,
    pub term_scroll_offset: usize,
    pub preview_param_value: String,
}

impl Default for CourseI18nStudioState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl CourseI18nStudioState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            active_tab: StudioTab::Course,
            lessons: build_factory_lessons(),
            active_lesson_idx: 0,
            hint_expanded: false,
            course_scroll_offset: 0,
            active_locale: LocaleTag::EnUs,
            active_domain: None,
            terms: build_factory_terms(),
            selected_term_idx: 0,
            term_scroll_offset: 0,
            preview_param_value: "120 BPM".to_string(),
        }
    }

    #[must_use]
    pub fn active_lesson(&self) -> Option<&CourseLesson> {
        self.lessons.get(self.active_lesson_idx)
    }

    #[must_use]
    pub fn total_earned_points(&self) -> u32 {
        self.lessons.iter().fold(0_u32, |acc, lesson| {
            acc.saturating_add(lesson.earned_points())
        })
    }

    #[must_use]
    pub fn total_max_points(&self) -> u32 {
        self.lessons
            .iter()
            .fold(0_u32, |acc, lesson| acc.saturating_add(lesson.max_points))
    }

    #[must_use]
    pub fn filtered_term_indices(&self) -> Vec<usize> {
        self.terms
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                self.active_domain
                    .is_none_or(|domain| entry.domain == domain)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    #[must_use]
    pub fn coverage_bps(&self, locale: LocaleTag) -> u16 {
        let total = self.terms.len();
        if total == 0 {
            return 10_000;
        }
        let valid = self
            .terms
            .iter()
            .filter(|entry| {
                entry
                    .translation_for(locale)
                    .is_some_and(|text| !text.trim().is_empty())
            })
            .count();
        let bps = (valid as u64).saturating_mul(10_000) / (total as u64);
        bps.min(10_000) as u16
    }

    #[must_use]
    pub fn issue_counts(&self, locale: LocaleTag) -> (usize, usize, usize) {
        let mut missing = 0_usize;
        let mut mismatch = 0_usize;
        let mut forbidden = 0_usize;
        for entry in &self.terms {
            match entry.detect_issue(locale) {
                TermIssueKind::None => {}
                TermIssueKind::MissingKey => missing += 1,
                TermIssueKind::PlaceholderMismatch => mismatch += 1,
                TermIssueKind::ForbiddenVariant => forbidden += 1,
            }
        }
        (missing, mismatch, forbidden)
    }

    #[must_use]
    pub fn interpolate_preview(&self) -> Option<String> {
        let entry = self.terms.get(self.selected_term_idx)?;
        let template = entry
            .translation_for(self.active_locale)
            .unwrap_or(entry.source_zh.as_str());
        let replaced = template
            .replace("{value}", &self.preview_param_value)
            .replace("{tempo}", &self.preview_param_value)
            .replace("{name}", "主唱轨道")
            .replace("{count}", "4")
            .replace("{level}", "-6.0 dB");
        Some(replaced)
    }

    pub fn apply_action(&mut self, action: CourseI18nStudioAction) {
        match action {
            CourseI18nStudioAction::None => {}
            CourseI18nStudioAction::SwitchTab(tab) => {
                self.active_tab = tab;
            }
            CourseI18nStudioAction::SelectLesson(idx) => {
                if idx < self.lessons.len() {
                    self.active_lesson_idx = idx;
                    self.course_scroll_offset = 0;
                    self.hint_expanded = false;
                }
            }
            CourseI18nStudioAction::ToggleHint => {
                self.hint_expanded = !self.hint_expanded;
            }
            CourseI18nStudioAction::ToggleAssertion(idx) => {
                if let Some(lesson) = self.lessons.get_mut(self.active_lesson_idx)
                    && let Some(assertion) = lesson.assertions.get_mut(idx)
                {
                    assertion.status = match assertion.status {
                        AssertionStatus::Pending => AssertionStatus::Passed,
                        AssertionStatus::Passed => AssertionStatus::Failed,
                        AssertionStatus::Failed => AssertionStatus::Passed,
                    };
                }
            }
            CourseI18nStudioAction::SwitchLocale(locale) => {
                self.active_locale = locale;
            }
            CourseI18nStudioAction::FilterDomain(domain) => {
                self.active_domain = domain;
                self.term_scroll_offset = 0;
                if let Some(first_idx) = self.filtered_term_indices().first().copied() {
                    self.selected_term_idx = first_idx;
                }
            }
            CourseI18nStudioAction::SelectTerm(idx) => {
                if idx < self.terms.len() {
                    self.selected_term_idx = idx;
                }
            }
        }
    }
}

#[must_use]
pub fn build_factory_lessons() -> Vec<CourseLesson> {
    vec![
        CourseLesson {
            id: "lesson-01-transport".to_string(),
            title_zh: "第一关：节拍对齐与循环录制".to_string(),
            instruction_zh: "开启节拍器并将循环区间设定为第 1 至第 5 小节，完成 4 小节节奏试录。"
                .to_string(),
            hint_zh: "使用顶部走带栏开启节拍器，在标尺拖选 1.1 到 5.1 即可激活循环录制区间。"
                .to_string(),
            max_points: 100,
            assertions: vec![
                CourseAssertion {
                    id: "a1".to_string(),
                    label_zh: "节拍器开关已启用".to_string(),
                    status: AssertionStatus::Passed,
                    detail_zh: "预备拍设为 1 小节".to_string(),
                },
                CourseAssertion {
                    id: "a2".to_string(),
                    label_zh: "工程速度匹配目标速度".to_string(),
                    status: AssertionStatus::Passed,
                    detail_zh: "当前速度 120.0 拍/分".to_string(),
                },
                CourseAssertion {
                    id: "a3".to_string(),
                    label_zh: "循环区间覆盖 4 个完整小节".to_string(),
                    status: AssertionStatus::Failed,
                    detail_zh: "检测到当前终点为第 3 小节".to_string(),
                },
                CourseAssertion {
                    id: "a4".to_string(),
                    label_zh: "鼓轨预备录音处于就绪状态".to_string(),
                    status: AssertionStatus::Pending,
                    detail_zh: "等待选中轨道并启用输入监听".to_string(),
                },
            ],
        },
        CourseLesson {
            id: "lesson-02-mixer".to_string(),
            title_zh: "第二关：平衡混音与总线余量".to_string(),
            instruction_zh: "调节各分轨推子使主总线峰值控制在安全余量内，并创建人声编组总线。"
                .to_string(),
            hint_zh: "先将底鼓与贝斯对齐至基准电平，再逐轨拉升主唱与和声保持动态层次。".to_string(),
            max_points: 120,
            assertions: vec![
                CourseAssertion {
                    id: "b1".to_string(),
                    label_zh: "主总线峰值低于 -3.0 分贝".to_string(),
                    status: AssertionStatus::Passed,
                    detail_zh: "当前峰值 -4.2 分贝".to_string(),
                },
                CourseAssertion {
                    id: "b2".to_string(),
                    label_zh: "人声分轨已路由至编组总线".to_string(),
                    status: AssertionStatus::Pending,
                    detail_zh: "仍有 1 条和声轨直连主输出".to_string(),
                },
                CourseAssertion {
                    id: "b3".to_string(),
                    label_zh: "高通滤波切除低频浑浊".to_string(),
                    status: AssertionStatus::Passed,
                    detail_zh: "截止频率已设为 85 赫兹".to_string(),
                },
            ],
        },
        CourseLesson {
            id: "lesson-03-automation".to_string(),
            title_zh: "第三关：自动化包络与情绪推进".to_string(),
            instruction_zh: "在副歌进入前 2 小节绘制滤波截止频率上扬包络，增强段落张力。"
                .to_string(),
            hint_zh: "切换自动化写入模式为平滑曲线，并在副歌首拍添加关键帧锁定目标数值。"
                .to_string(),
            max_points: 100,
            assertions: vec![
                CourseAssertion {
                    id: "c1".to_string(),
                    label_zh: "自动化包络至少包含 3 个控制点".to_string(),
                    status: AssertionStatus::Pending,
                    detail_zh: "当前仅检测到起点 1 个控制点".to_string(),
                },
                CourseAssertion {
                    id: "c2".to_string(),
                    label_zh: "副歌首拍恢复原始电平".to_string(),
                    status: AssertionStatus::Pending,
                    detail_zh: "等待校验段落衔接数值".to_string(),
                },
            ],
        },
    ]
}

fn make_term(
    key: &str,
    domain: TermDomain,
    source_zh: &str,
    translations: &[(LocaleTag, &str)],
    forbidden: &[(LocaleTag, &[&str])],
) -> TermEntry {
    let mut map = BTreeMap::new();
    for (locale, text) in translations {
        map.insert(*locale, (*text).to_string());
    }
    let mut banned = BTreeMap::new();
    for (locale, words) in forbidden {
        banned.insert(
            *locale,
            words.iter().map(|word| (*word).to_string()).collect(),
        );
    }
    TermEntry {
        key: key.to_string(),
        domain,
        source_zh: source_zh.to_string(),
        translations: map,
        forbidden_variants: banned,
    }
}

#[must_use]
pub fn build_factory_terms() -> Vec<TermEntry> {
    vec![
        make_term(
            "transport.tempo_badge",
            TermDomain::Transport,
            "当前速度 {tempo}",
            &[
                (LocaleTag::ZhCn, "当前速度 {tempo}"),
                (LocaleTag::ZhTw, "目前速度 {tempo}"),
                (LocaleTag::EnUs, "Tempo {tempo}"),
                (LocaleTag::JaJp, "テンポ {tempo}"),
                (LocaleTag::DeDe, "Tempo {tempo}"),
            ],
            &[],
        ),
        make_term(
            "transport.loop_count",
            TermDomain::Transport,
            "循环区间 {count} 小节",
            &[
                (LocaleTag::ZhCn, "循环区间 {count} 小节"),
                (LocaleTag::ZhTw, "循環區間 {count} 小節"),
                (LocaleTag::EnUs, "Loop Range Bars"),
                (LocaleTag::JaJp, "ループ範囲 {count} 小節"),
                (LocaleTag::DeDe, "Schleife {count} Takte"),
            ],
            &[],
        ),
        make_term(
            "mixer.track_level",
            TermDomain::Mixer,
            "{name} 电平 {level}",
            &[
                (LocaleTag::ZhCn, "{name} 电平 {level}"),
                (LocaleTag::ZhTw, "{name} 電平 {level}"),
                (LocaleTag::EnUs, "{name} Level {level}"),
                (LocaleTag::JaJp, "{name} レベル {level}"),
                (LocaleTag::DeDe, "{name} Pegel {level}"),
            ],
            &[(LocaleTag::EnUs, &["Volume Level"])],
        ),
        make_term(
            "mixer.bus_send",
            TermDomain::Mixer,
            "总线发送量 {value}",
            &[
                (LocaleTag::ZhCn, "总线发送量 {value}"),
                (LocaleTag::ZhTw, "匯流排傳送量 {value}"),
                (LocaleTag::EnUs, "Bus Volume Level {value}"),
                (LocaleTag::JaJp, "バスセンド量 {value}"),
            ],
            &[(LocaleTag::EnUs, &["Volume Level"])],
        ),
        make_term(
            "automation.curve_mode",
            TermDomain::Automation,
            "平滑曲线写入",
            &[
                (LocaleTag::ZhCn, "平滑曲线写入"),
                (LocaleTag::ZhTw, "平滑曲線寫入"),
                (LocaleTag::EnUs, "Smooth Curve Write"),
                (LocaleTag::JaJp, "スムーズカーブ書込"),
                (LocaleTag::DeDe, "Glatte Kurve"),
            ],
            &[],
        ),
        make_term(
            "midi.quantize_grid",
            TermDomain::Midi,
            "音符量化网格 {value}",
            &[
                (LocaleTag::ZhCn, "音符量化网格 {value}"),
                (LocaleTag::ZhTw, "音符量化格線 {value}"),
                (LocaleTag::EnUs, "Note Quantize Grid {value}"),
                (LocaleTag::JaJp, "クオンタイズグリッド {value}"),
                (LocaleTag::DeDe, "Quantisierungsraster {value}"),
            ],
            &[],
        ),
        make_term(
            "synth.osc_morph",
            TermDomain::Synthesis,
            "波表形变比例 {value}",
            &[
                (LocaleTag::ZhCn, "波表形变比例 {value}"),
                (LocaleTag::ZhTw, "波表變形比例 {value}"),
                (LocaleTag::EnUs, "Wavetable Morph {value}"),
                (LocaleTag::DeDe, "Wavetable-Morphing {value}"),
            ],
            &[],
        ),
        make_term(
            "spatial.dome_elevation",
            TermDomain::SpatialAudio,
            "声像仰角 {value}",
            &[
                (LocaleTag::ZhCn, "声像仰角 {value}"),
                (LocaleTag::ZhTw, "聲像仰角 {value}"),
                (LocaleTag::EnUs, "Elevation Angle {value}"),
                (LocaleTag::JaJp, "仰角 {value}"),
                (LocaleTag::DeDe, "Höhenwinkel {value}"),
            ],
            &[],
        ),
        make_term(
            "mastering.true_peak",
            TermDomain::Mastering,
            "真实峰值上限 {level}",
            &[
                (LocaleTag::ZhCn, "真实峰值上限 {level}"),
                (LocaleTag::ZhTw, "真實峰值上限 {level}"),
                (LocaleTag::EnUs, "True Peak Ceiling {level}"),
                (LocaleTag::JaJp, "トゥルーピーク上限 {level}"),
                (LocaleTag::DeDe, "True-Peak-Grenze {level}"),
            ],
            &[],
        ),
        make_term(
            "education.hint_toggle",
            TermDomain::Education,
            "展开通关提示",
            &[
                (LocaleTag::ZhCn, "展开通关提示"),
                (LocaleTag::ZhTw, "展開通關提示"),
                (LocaleTag::EnUs, "Show Lesson Hint"),
                (LocaleTag::JaJp, "ヒントを表示"),
                (LocaleTag::DeDe, "Hinweis anzeigen"),
            ],
            &[],
        ),
    ]
}
