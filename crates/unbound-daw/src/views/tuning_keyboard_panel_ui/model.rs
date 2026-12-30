use std::collections::BTreeMap;

pub const TUNING_CATEGORY_LABELS_ZH: [&str; 6] = [
    "全部",
    "中国传统律制",
    "平均律",
    "纯律与古典",
    "中东与东南亚",
    "自定义",
];

pub const REFERENCE_PITCH_PRESETS_HZ: [f64; 4] = [415.0, 432.0, 440.0, 442.0];

pub const ADAPTIVE_MODE_LABELS_ZH: [&str; 4] =
    ["关闭", "经典三和弦", "完整五限纯律", "七限自然纯律"];

pub const AUDITION_TIMBRE_LABELS_ZH: [&str; 4] = ["纯正弦", "和声风琴", "拨弦竖琴", "柔和电钢"];

pub const MIN_REFERENCE_HZ: f64 = 380.0;
pub const MAX_REFERENCE_HZ: f64 = 480.0;
pub const MAX_CUSTOM_STEPS: usize = 32;

pub const COPY_PANEL_TITLE: &str = "微分音律制与音阶编辑面板";
pub const COPY_PANEL_SUBTITLE: &str =
    "律制预设浏览、参考音高、动态纯律、Scala 交换与自定义步进编辑";
pub const COPY_ACC_PANEL_ROOT: &str = "微分音律制与音阶编辑工作台";
pub const COPY_SECTION_PRESETS: &str = "律制预设浏览器";
pub const COPY_SECTION_REFERENCE: &str = "参考音高与自适应纯律";
pub const COPY_SECTION_EXCHANGE: &str = "Scala 交换与 MTS / MPE 输出";
pub const COPY_SECTION_STEP_EDITOR: &str = "自定义音阶步进编辑器";
pub const COPY_LABEL_REFERENCE_A4: &str = "参考音高 A4";
pub const COPY_LABEL_ADAPTIVE_MODE: &str = "动态纯律模式";
pub const COPY_LABEL_ADAPTIVE_DEPTH: &str = "纯律牵引深度";
pub const COPY_LABEL_AUDITION_TIMBRE: &str = "试听音色";
pub const COPY_BTN_IMPORT_SCL: &str = "导入 .scl";
pub const COPY_BTN_EXPORT_SCL: &str = "导出 .scl";
pub const COPY_BTN_IMPORT_KBM: &str = "导入 .kbm";
pub const COPY_BTN_EXPORT_KBM: &str = "导出 .kbm";
pub const COPY_BTN_EXPORT_MTS: &str = "导出 MTS SysEx";
pub const COPY_BTN_ADD_STEP: &str = "新增音级";
pub const COPY_BTN_SORT_STEPS: &str = "按音高排序";
pub const COPY_BTN_RESET_PRESET: &str = "恢复预设";
pub const COPY_BTN_DELETE_STEP: &str = "删除";
pub const COPY_COL_DEGREE: &str = "音级";
pub const COPY_COL_INPUT: &str = "比值 / 音分输入";
pub const COPY_COL_CENTS: &str = "折算音分";
pub const COPY_COL_DEVIATION: &str = "12-TET 偏差";
pub const COPY_COL_TYPE: &str = "类型";
pub const COPY_TAG_RATIO: &str = "比值";
pub const COPY_TAG_CENTS: &str = "音分";
pub const COPY_STATUS_DEFAULT: &str =
    "已加载中国传统三分损益法十二律，可一键切换律制或导出 Scala 文件";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_PANEL_ROOT,
    COPY_SECTION_PRESETS,
    COPY_SECTION_REFERENCE,
    COPY_SECTION_EXCHANGE,
    COPY_SECTION_STEP_EDITOR,
    COPY_LABEL_REFERENCE_A4,
    COPY_LABEL_ADAPTIVE_MODE,
    COPY_LABEL_ADAPTIVE_DEPTH,
    COPY_LABEL_AUDITION_TIMBRE,
    COPY_BTN_IMPORT_SCL,
    COPY_BTN_EXPORT_SCL,
    COPY_BTN_IMPORT_KBM,
    COPY_BTN_EXPORT_KBM,
    COPY_BTN_EXPORT_MTS,
    COPY_BTN_ADD_STEP,
    COPY_BTN_SORT_STEPS,
    COPY_BTN_RESET_PRESET,
    COPY_BTN_DELETE_STEP,
    COPY_COL_DEGREE,
    COPY_COL_INPUT,
    COPY_COL_CENTS,
    COPY_COL_DEVIATION,
    COPY_COL_TYPE,
    COPY_TAG_RATIO,
    COPY_TAG_CENTS,
    COPY_STATUS_DEFAULT,
];

#[derive(Debug, Clone, PartialEq)]
pub struct TuningPresetListItem {
    pub id: String,
    pub name_zh: String,
    pub category_label_zh: String,
    pub degree_count: usize,
    pub max_deviation_cents: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleStepRow {
    pub degree_index: usize,
    pub label_zh: String,
    pub raw_input: String,
    pub resolved_cents: f64,
    pub deviation_12tet_cents: f64,
    pub is_ratio: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningKeyboardPanelState {
    pub active_category_index: usize,
    pub search_query: String,
    pub presets: Vec<TuningPresetListItem>,
    pub selected_reference_hz: f64,
    pub adaptive_mode_index: usize,
    pub adaptive_depth: f32,
    pub audition_timbre_index: usize,
    pub mpe_bend_range_semitones: u8,
    pub mpe_max_error_cents: f64,
    pub step_rows: Vec<ScaleStepRow>,
    pub selected_step_index: Option<usize>,
    pub status_banner_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TuningKeyboardPanelAction {
    SelectCategory(usize),
    SelectPreset(String),
    SetReferenceHz(f64),
    SetAdaptiveMode(usize),
    SetAdaptiveDepth(f32),
    SetAuditionTimbre(usize),
    RequestImportScl,
    RequestExportScl,
    RequestImportKbm,
    RequestExportKbm,
    RequestExportMtsSysex,
    AddScaleStep,
    RemoveScaleStep(usize),
    SelectScaleStep(usize),
    UpdateScaleStepInput { index: usize, value: String },
    SortScaleSteps,
    ResetToActivePreset,
}

#[must_use]
pub fn parse_pitch_step_input(raw: &str) -> Option<(f64, bool)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((num_str, den_str)) = trimmed.split_once('/') {
        let num: u64 = num_str.trim().parse().ok()?;
        let den: u64 = den_str.trim().parse().ok()?;
        if num == 0 || den == 0 {
            return None;
        }
        let ratio = (num as f64) / (den as f64);
        if !ratio.is_finite() || ratio <= 0.0 {
            return None;
        }
        let cents = 1200.0 * ratio.log2();
        if !cents.is_finite() || cents < 0.0 {
            return None;
        }
        return Some((cents, true));
    }
    let cents: f64 = trimmed.parse().ok()?;
    if !cents.is_finite() || cents < 0.0 {
        return None;
    }
    Some((cents, false))
}

#[must_use]
pub fn deviation_from_nearest_12tet_cents(cents: f64) -> f64 {
    if !cents.is_finite() {
        return 0.0;
    }
    let nearest_semitone = (cents / 100.0).round();
    cents - nearest_semitone * 100.0
}

#[must_use]
pub fn build_default_preset_catalog() -> Vec<TuningPresetListItem> {
    vec![
        TuningPresetListItem {
            id: "chinese_sanfen_sunyi".to_string(),
            name_zh: "中国传统三分损益法 · 十二律".to_string(),
            category_label_zh: "中国传统律制".to_string(),
            degree_count: 12,
            max_deviation_cents: 23.46,
            is_active: true,
        },
        TuningPresetListItem {
            id: "zhu_zaiyu_equal".to_string(),
            name_zh: "朱载堉新法密率 · 十二律吕".to_string(),
            category_label_zh: "中国传统律制".to_string(),
            degree_count: 12,
            max_deviation_cents: 0.0,
            is_active: false,
        },
        TuningPresetListItem {
            id: "chinese_pentatonic_pure".to_string(),
            name_zh: "中国传统纯律五声 · 宫商角徵羽".to_string(),
            category_label_zh: "中国传统律制".to_string(),
            degree_count: 5,
            max_deviation_cents: 13.69,
            is_active: false,
        },
        TuningPresetListItem {
            id: "twelve_tet".to_string(),
            name_zh: "十二平均律 12-TET".to_string(),
            category_label_zh: "平均律".to_string(),
            degree_count: 12,
            max_deviation_cents: 0.0,
            is_active: false,
        },
        TuningPresetListItem {
            id: "edo_19".to_string(),
            name_zh: "19 平均律 19-EDO".to_string(),
            category_label_zh: "平均律".to_string(),
            degree_count: 19,
            max_deviation_cents: 36.84,
            is_active: false,
        },
        TuningPresetListItem {
            id: "edo_24".to_string(),
            name_zh: "24 平均律 · 四分之一音 24-EDO".to_string(),
            category_label_zh: "平均律".to_string(),
            degree_count: 24,
            max_deviation_cents: 50.0,
            is_active: false,
        },
        TuningPresetListItem {
            id: "edo_31".to_string(),
            name_zh: "31 平均律 31-EDO".to_string(),
            category_label_zh: "平均律".to_string(),
            degree_count: 31,
            max_deviation_cents: 45.16,
            is_active: false,
        },
        TuningPresetListItem {
            id: "just_5_limit".to_string(),
            name_zh: "五限纯律大调".to_string(),
            category_label_zh: "纯律与古典".to_string(),
            degree_count: 12,
            max_deviation_cents: 15.64,
            is_active: false,
        },
        TuningPresetListItem {
            id: "pythagorean".to_string(),
            name_zh: "毕达哥拉斯五度相生律".to_string(),
            category_label_zh: "纯律与古典".to_string(),
            degree_count: 12,
            max_deviation_cents: 23.46,
            is_active: false,
        },
        TuningPresetListItem {
            id: "werckmeister_iii".to_string(),
            name_zh: "韦克迈斯特第三律".to_string(),
            category_label_zh: "纯律与古典".to_string(),
            degree_count: 12,
            max_deviation_cents: 11.73,
            is_active: false,
        },
        TuningPresetListItem {
            id: "arabic_maqam_rast".to_string(),
            name_zh: "阿拉伯木卡姆 · 拉斯特".to_string(),
            category_label_zh: "中东与东南亚".to_string(),
            degree_count: 7,
            max_deviation_cents: 50.0,
            is_active: false,
        },
        TuningPresetListItem {
            id: "gamelan_pelog".to_string(),
            name_zh: "印尼甘美兰 · 佩洛格七声".to_string(),
            category_label_zh: "中东与东南亚".to_string(),
            degree_count: 7,
            max_deviation_cents: 42.0,
            is_active: false,
        },
        TuningPresetListItem {
            id: "custom_scala_user".to_string(),
            name_zh: "自定义七声微分音阶".to_string(),
            category_label_zh: "自定义".to_string(),
            degree_count: 7,
            max_deviation_cents: 31.17,
            is_active: false,
        },
    ]
}

#[must_use]
pub fn build_sanfen_sunyi_steps() -> Vec<ScaleStepRow> {
    let entries: [(&str, &str); 12] = [
        ("大吕", "2187/2048"),
        ("太簇", "9/8"),
        ("夹钟", "19683/16384"),
        ("姑洗", "81/64"),
        ("仲吕", "177147/131072"),
        ("蕤宾", "729/512"),
        ("林钟", "3/2"),
        ("夷则", "6561/4096"),
        ("南吕", "27/16"),
        ("无射", "59049/32768"),
        ("应钟", "243/128"),
        ("清黄钟", "2/1"),
    ];
    build_step_rows_from_pairs(&entries)
}

#[must_use]
pub fn build_just_5_limit_steps() -> Vec<ScaleStepRow> {
    let entries: [(&str, &str); 12] = [
        ("小二度", "16/15"),
        ("大二度", "9/8"),
        ("小三度", "6/5"),
        ("大三度", "5/4"),
        ("纯四度", "4/3"),
        ("增四度", "45/32"),
        ("纯五度", "3/2"),
        ("小六度", "8/5"),
        ("大六度", "5/3"),
        ("小七度", "9/5"),
        ("大七度", "15/8"),
        ("纯八度", "2/1"),
    ];
    build_step_rows_from_pairs(&entries)
}

#[must_use]
pub fn build_equal_steps(divisions: usize) -> Vec<ScaleStepRow> {
    let count = divisions.clamp(1, MAX_CUSTOM_STEPS);
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let step_num = idx + 1;
        let cents = 1200.0 * (step_num as f64) / (count as f64);
        let raw_input = format!("{cents:.2}");
        rows.push(ScaleStepRow {
            degree_index: step_num,
            label_zh: format!("第 {step_num} 级"),
            raw_input,
            resolved_cents: cents,
            deviation_12tet_cents: deviation_from_nearest_12tet_cents(cents),
            is_ratio: false,
        });
    }
    rows
}

#[must_use]
fn build_step_rows_from_pairs(entries: &[(&str, &str)]) -> Vec<ScaleStepRow> {
    let mut rows = Vec::with_capacity(entries.len());
    for (idx, (label, raw)) in entries.iter().enumerate() {
        let (resolved_cents, is_ratio) = parse_pitch_step_input(raw).unwrap_or((0.0, false));
        rows.push(ScaleStepRow {
            degree_index: idx + 1,
            label_zh: (*label).to_string(),
            raw_input: (*raw).to_string(),
            resolved_cents,
            deviation_12tet_cents: deviation_from_nearest_12tet_cents(resolved_cents),
            is_ratio,
        });
    }
    rows
}

#[must_use]
pub fn steps_for_preset_id(preset_id: &str) -> Vec<ScaleStepRow> {
    match preset_id {
        "chinese_sanfen_sunyi" | "pythagorean" => build_sanfen_sunyi_steps(),
        "just_5_limit" => build_just_5_limit_steps(),
        "edo_19" => build_equal_steps(19),
        "edo_24" => build_equal_steps(24),
        "edo_31" => build_equal_steps(31),
        "chinese_pentatonic_pure" => build_step_rows_from_pairs(&[
            ("商", "9/8"),
            ("角", "5/4"),
            ("徵", "3/2"),
            ("羽", "5/3"),
            ("清宫", "2/1"),
        ]),
        "arabic_maqam_rast" => build_step_rows_from_pairs(&[
            ("二度", "204.00"),
            ("中立三度", "355.00"),
            ("纯四度", "498.04"),
            ("纯五度", "701.96"),
            ("大六度", "905.87"),
            ("中立七度", "1055.00"),
            ("纯八度", "1200.00"),
        ]),
        "gamelan_pelog" => build_step_rows_from_pairs(&[
            ("第一音", "120.00"),
            ("第二音", "270.00"),
            ("第三音", "540.00"),
            ("第四音", "670.00"),
            ("第五音", "785.00"),
            ("第六音", "945.00"),
            ("八度", "1200.00"),
        ]),
        "custom_scala_user" => build_step_rows_from_pairs(&[
            ("二级", "9/8"),
            ("三级", "5/4"),
            ("四级", "4/3"),
            ("五级", "3/2"),
            ("六级", "5/3"),
            ("自然七度", "7/4"),
            ("八度", "2/1"),
        ]),
        _ => build_equal_steps(12),
    }
}

impl Default for TuningKeyboardPanelState {
    fn default() -> Self {
        Self::full_load_sample()
    }
}

impl TuningKeyboardPanelState {
    #[must_use]
    pub fn full_load_sample() -> Self {
        Self {
            active_category_index: 0,
            search_query: String::new(),
            presets: build_default_preset_catalog(),
            selected_reference_hz: 440.0,
            adaptive_mode_index: 1,
            adaptive_depth: 0.72,
            audition_timbre_index: 2,
            mpe_bend_range_semitones: 48,
            mpe_max_error_cents: 0.006,
            step_rows: build_sanfen_sunyi_steps(),
            selected_step_index: Some(4),
            status_banner_zh: Some(COPY_STATUS_DEFAULT.to_string()),
        }
    }

    #[must_use]
    pub fn active_category_label(&self) -> &'static str {
        TUNING_CATEGORY_LABELS_ZH
            .get(self.active_category_index)
            .copied()
            .unwrap_or("全部")
    }

    #[must_use]
    pub fn filtered_presets(&self) -> Vec<&TuningPresetListItem> {
        let cat = self.active_category_label();
        let query_lower = self.search_query.trim().to_lowercase();
        self.presets
            .iter()
            .filter(|item| {
                let cat_ok = self.active_category_index == 0 || item.category_label_zh == cat;
                let query_ok = query_lower.is_empty()
                    || item.name_zh.to_lowercase().contains(&query_lower)
                    || item.category_label_zh.to_lowercase().contains(&query_lower);
                cat_ok && query_ok
            })
            .collect()
    }

    #[must_use]
    pub fn active_preset_id(&self) -> Option<&str> {
        self.presets
            .iter()
            .find(|item| item.is_active)
            .map(|item| item.id.as_str())
    }

    #[must_use]
    pub fn category_counts(&self) -> BTreeMap<usize, usize> {
        let mut counts = BTreeMap::new();
        counts.insert(0, self.presets.len());
        for (idx, label) in TUNING_CATEGORY_LABELS_ZH.iter().enumerate().skip(1) {
            let count = self
                .presets
                .iter()
                .filter(|item| item.category_label_zh == *label)
                .count();
            counts.insert(idx, count);
        }
        counts
    }

    pub fn apply_action(&mut self, action: &TuningKeyboardPanelAction) {
        match action {
            TuningKeyboardPanelAction::SelectCategory(idx) => {
                if *idx < TUNING_CATEGORY_LABELS_ZH.len() {
                    self.active_category_index = *idx;
                }
            }
            TuningKeyboardPanelAction::SelectPreset(preset_id) => {
                let mut matched_name: Option<String> = None;
                for item in &mut self.presets {
                    let is_match = item.id == *preset_id;
                    item.is_active = is_match;
                    if is_match {
                        matched_name = Some(item.name_zh.clone());
                    }
                }
                if let Some(name) = matched_name {
                    self.step_rows = steps_for_preset_id(preset_id);
                    self.selected_step_index = if self.step_rows.is_empty() {
                        None
                    } else {
                        Some(0)
                    };
                    self.status_banner_zh = Some(format!("已切换律制：{name}"));
                }
            }
            TuningKeyboardPanelAction::SetReferenceHz(hz) => {
                if hz.is_finite() {
                    let clamped = hz.clamp(MIN_REFERENCE_HZ, MAX_REFERENCE_HZ);
                    self.selected_reference_hz = (clamped * 10.0).round() / 10.0;
                    self.status_banner_zh = Some(format!(
                        "参考音高已更新为 A4 = {:.1} Hz",
                        self.selected_reference_hz
                    ));
                }
            }
            TuningKeyboardPanelAction::SetAdaptiveMode(idx) => {
                if *idx < ADAPTIVE_MODE_LABELS_ZH.len() {
                    self.adaptive_mode_index = *idx;
                    let mode_label = ADAPTIVE_MODE_LABELS_ZH[*idx];
                    self.status_banner_zh = Some(format!("动态纯律模式已切换为：{mode_label}"));
                }
            }
            TuningKeyboardPanelAction::SetAdaptiveDepth(depth) => {
                if depth.is_finite() {
                    self.adaptive_depth = depth.clamp(0.0, 1.0);
                }
            }
            TuningKeyboardPanelAction::SetAuditionTimbre(idx) => {
                if *idx < AUDITION_TIMBRE_LABELS_ZH.len() {
                    self.audition_timbre_index = *idx;
                    let timbre_label = AUDITION_TIMBRE_LABELS_ZH[*idx];
                    self.status_banner_zh = Some(format!("试听音色已切换为：{timbre_label}"));
                }
            }
            TuningKeyboardPanelAction::RequestImportScl => {
                self.status_banner_zh = Some("等待选择 Scala .scl 律制文件进行导入".to_string());
            }
            TuningKeyboardPanelAction::RequestExportScl => {
                self.status_banner_zh = Some("已准备导出当前自定义律制为 .scl 文件".to_string());
            }
            TuningKeyboardPanelAction::RequestImportKbm => {
                self.status_banner_zh =
                    Some("等待选择 Scala .kbm 键盘映射文件进行导入".to_string());
            }
            TuningKeyboardPanelAction::RequestExportKbm => {
                self.status_banner_zh = Some("已准备导出当前键盘映射为 .kbm 文件".to_string());
            }
            TuningKeyboardPanelAction::RequestExportMtsSysex => {
                self.status_banner_zh = Some("已生成 128 键 MTS SysEx 批量转储数据".to_string());
            }
            TuningKeyboardPanelAction::AddScaleStep => {
                if self.step_rows.len() < MAX_CUSTOM_STEPS {
                    let next_index = self.step_rows.len() + 1;
                    let prev_cents = self
                        .step_rows
                        .last()
                        .map(|r| r.resolved_cents)
                        .unwrap_or(0.0);
                    let new_cents = (prev_cents + 100.0).min(1200.0);
                    self.step_rows.push(ScaleStepRow {
                        degree_index: next_index,
                        label_zh: format!("自定义第 {next_index} 级"),
                        raw_input: format!("{new_cents:.2}"),
                        resolved_cents: new_cents,
                        deviation_12tet_cents: deviation_from_nearest_12tet_cents(new_cents),
                        is_ratio: false,
                    });
                    self.selected_step_index = Some(self.step_rows.len().saturating_sub(1));
                    self.status_banner_zh = Some(format!("已新增音级：第 {next_index} 级"));
                }
            }
            TuningKeyboardPanelAction::RemoveScaleStep(idx) => {
                if self.step_rows.len() > 1 && *idx < self.step_rows.len() {
                    self.step_rows.remove(*idx);
                    self.reindex_steps();
                    self.selected_step_index = Some((*idx).min(self.step_rows.len() - 1));
                    self.status_banner_zh = Some("已删除所选音阶步进条目".to_string());
                }
            }
            TuningKeyboardPanelAction::SelectScaleStep(idx) => {
                if *idx < self.step_rows.len() {
                    self.selected_step_index = Some(*idx);
                }
            }
            TuningKeyboardPanelAction::UpdateScaleStepInput { index, value } => {
                if let Some(row) = self.step_rows.get_mut(*index) {
                    if let Some((cents, is_ratio)) = parse_pitch_step_input(value) {
                        row.raw_input = value.trim().to_string();
                        row.resolved_cents = cents;
                        row.deviation_12tet_cents = deviation_from_nearest_12tet_cents(cents);
                        row.is_ratio = is_ratio;
                        self.status_banner_zh = Some(format!(
                            "已更新第 {} 级音高为 {:.2} 音分",
                            row.degree_index, cents
                        ));
                    } else {
                        self.status_banner_zh = Some(
                            "输入格式无效，请输入正有理数比值（如 5/4）或非负音分值".to_string(),
                        );
                    }
                }
            }
            TuningKeyboardPanelAction::SortScaleSteps => {
                self.step_rows.sort_by(|a, b| {
                    a.resolved_cents
                        .total_cmp(&b.resolved_cents)
                        .then_with(|| a.degree_index.cmp(&b.degree_index))
                });
                self.reindex_steps();
                self.status_banner_zh = Some("已按音高由低到高重新排序全部音级".to_string());
            }
            TuningKeyboardPanelAction::ResetToActivePreset => {
                let active_id = self
                    .active_preset_id()
                    .unwrap_or("chinese_sanfen_sunyi")
                    .to_string();
                self.step_rows = steps_for_preset_id(&active_id);
                self.selected_step_index = if self.step_rows.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.status_banner_zh = Some("已恢复当前选中律制的默认音阶步进".to_string());
            }
        }
    }

    fn reindex_steps(&mut self) {
        for (idx, row) in self.step_rows.iter_mut().enumerate() {
            row.degree_index = idx + 1;
        }
    }
}
