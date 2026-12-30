pub const MAX_TUNING_WHEEL_PRIMITIVES: usize = 1300;
pub const DEFAULT_PERIOD_CENTS: f64 = 1200.0;

pub const COPY_HEADER_TITLE: &str = "1200 音分调律圆环";
pub const COPY_HEADER_SUBTITLE: &str =
    "点击音级节点试听，对比相对十二平均律的音分偏差与动态纯律牵引";
pub const COPY_CHART_TITLE: &str = "相对十二平均律偏差";
pub const COPY_CHART_UNIT: &str = "单位：音分（零轴为十二平均律）";
pub const COPY_TOGGLE_GHOST_TICKS: &str = "标准刻度";
pub const COPY_TOGGLE_PULL_OVERLAY: &str = "纯律牵引";
pub const COPY_LEGEND_ACTIVE: &str = "当前发声";
pub const COPY_LEGEND_POSITIVE: &str = "偏高";
pub const COPY_LEGEND_NEGATIVE: &str = "偏低";
pub const COPY_LEGEND_PULL: &str = "动态牵引";
pub const COPY_EMPTY_DEGREES: &str = "当前律制暂无音级数据";
pub const COPY_HINT_FOOTER: &str =
    "点击圆环节点即时试听 · 点击右侧偏差条选中音级 · 连线颜色反映和弦纯度与拍频";
pub const COPY_PURITY_HIGH: &str = "纯净";
pub const COPY_PURITY_FAIR: &str = "轻微拍频";
pub const COPY_PURITY_TENSE: &str = "明显拍频";
pub const COPY_NO_CHORD: &str = "单音或静默";
pub const COPY_ACC_ROOT: &str = "1200 音分调律圆环与律制偏差柱状图面板";
pub const COPY_ACC_CANVAS: &str = "调律圆环与相对十二平均律偏差柱状图画布";

pub const TWELVE_TET_NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub const fn ui_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

pub const KEY_TUNING_WHEEL_ROOT: u64 = ui_key("daw_tuning_wheel_root");
pub const KEY_TUNING_WHEEL_HEADER: u64 = ui_key("daw_tuning_wheel_header");
pub const KEY_TUNING_WHEEL_CANVAS: u64 = ui_key("daw_tuning_wheel_canvas");
pub const KEY_TUNING_WHEEL_TOGGLE_GHOST: u64 = ui_key("daw_tuning_wheel_toggle_ghost");
pub const KEY_TUNING_WHEEL_TOGGLE_PULL: u64 = ui_key("daw_tuning_wheel_toggle_pull");

#[derive(Debug, Clone, PartialEq)]
pub struct TuningWheelDegreeNode {
    pub degree_index: usize,
    pub label_zh: String,
    pub cents_in_period: f64,
    pub deviation_12tet_cents: f64,
    pub adaptive_pull_cents: f32,
    pub is_active: bool,
    pub is_root: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordPurityLink {
    pub from_degree: usize,
    pub to_degree: usize,
    pub beat_freq_hz: f32,
    pub purity_score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningWheelViewState {
    pub scale_name_zh: String,
    pub reference_a4_hz: f64,
    pub period_cents: f64,
    pub degrees: Vec<TuningWheelDegreeNode>,
    pub chord_links: Vec<ChordPurityLink>,
    pub hovered_degree: Option<usize>,
    pub selected_degree: Option<usize>,
    pub show_12tet_ghost_ticks: bool,
    pub show_adaptive_pull_overlay: bool,
    pub mean_purity_score: f32,
    pub max_beat_freq_hz: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TuningWheelAction {
    SelectDegree(usize),
    AuditionDegree(usize),
    ReleaseAuditionDegree(usize),
    Toggle12TetGhostTicks,
    ToggleAdaptivePullOverlay,
}

impl Default for TuningWheelViewState {
    fn default() -> Self {
        Self::sample_just_intonation()
    }
}

impl TuningWheelViewState {
    pub fn sample_just_intonation() -> Self {
        let defs: [(&str, f64, f64, f32, bool, bool); 12] = [
            ("宫 C", 0.0, 0.0, 0.0, true, true),
            ("C#", 111.73, 11.73, 0.0, false, false),
            ("商 D", 203.91, 3.91, 0.0, false, false),
            ("D#", 315.64, 15.64, 0.0, false, false),
            ("角 E", 386.31, -13.69, -2.4, true, false),
            ("F", 498.04, -1.96, 0.0, false, false),
            ("变徵 F#", 590.22, -9.78, 0.0, false, false),
            ("徵 G", 701.96, 1.96, 0.8, true, false),
            ("G#", 813.69, 13.69, 0.0, false, false),
            ("羽 A", 884.36, -15.64, 0.0, false, false),
            ("A#", 996.09, -3.91, -18.0, true, false),
            ("变宫 B", 1088.27, -11.73, 0.0, false, false),
        ];
        let mut degrees = Vec::with_capacity(defs.len());
        for (idx, (label, cents, dev, pull, active, root)) in defs.into_iter().enumerate() {
            degrees.push(TuningWheelDegreeNode {
                degree_index: idx,
                label_zh: label.to_string(),
                cents_in_period: cents,
                deviation_12tet_cents: dev,
                adaptive_pull_cents: pull,
                is_active: active,
                is_root: root,
            });
        }
        let chord_links = vec![
            ChordPurityLink {
                from_degree: 0,
                to_degree: 4,
                beat_freq_hz: 0.2,
                purity_score: 0.96,
            },
            ChordPurityLink {
                from_degree: 0,
                to_degree: 7,
                beat_freq_hz: 0.1,
                purity_score: 0.99,
            },
            ChordPurityLink {
                from_degree: 4,
                to_degree: 7,
                beat_freq_hz: 0.3,
                purity_score: 0.93,
            },
            ChordPurityLink {
                from_degree: 0,
                to_degree: 10,
                beat_freq_hz: 2.8,
                purity_score: 0.68,
            },
            ChordPurityLink {
                from_degree: 4,
                to_degree: 10,
                beat_freq_hz: 5.4,
                purity_score: 0.42,
            },
            ChordPurityLink {
                from_degree: 7,
                to_degree: 10,
                beat_freq_hz: 1.9,
                purity_score: 0.74,
            },
        ];
        Self {
            scale_name_zh: "纯律十二音".to_string(),
            reference_a4_hz: 440.0,
            period_cents: DEFAULT_PERIOD_CENTS,
            degrees,
            chord_links,
            hovered_degree: Some(4),
            selected_degree: Some(4),
            show_12tet_ghost_ticks: true,
            show_adaptive_pull_overlay: true,
            mean_purity_score: 0.79,
            max_beat_freq_hz: 5.4,
        }
    }

    pub fn sample_edo31_full_load() -> Self {
        let count = 31usize;
        let step = DEFAULT_PERIOD_CENTS / count as f64;
        let active_indices = [0usize, 8, 10, 18, 25, 29];
        let mut degrees = Vec::with_capacity(count);
        for idx in 0..count {
            let cents = idx as f64 * step;
            let nearest_12tet = (cents / 100.0).round() * 100.0;
            let deviation = cents - nearest_12tet;
            let is_root = idx == 0;
            let is_active = active_indices.contains(&idx);
            let pull = if is_active && !is_root {
                match idx {
                    8 => 6.4_f32,
                    10 => -0.8_f32,
                    18 => 1.2_f32,
                    25 => -10.5_f32,
                    29 => 4.1_f32,
                    _ => 0.0_f32,
                }
            } else {
                0.0_f32
            };
            degrees.push(TuningWheelDegreeNode {
                degree_index: idx,
                label_zh: format!("级{:02}", idx + 1),
                cents_in_period: cents,
                deviation_12tet_cents: deviation,
                adaptive_pull_cents: pull,
                is_active,
                is_root,
            });
        }
        let mut chord_links = Vec::with_capacity(15);
        for i in 0..active_indices.len() {
            for j in (i + 1)..active_indices.len() {
                let pair_idx = chord_links.len();
                let beat = match pair_idx % 5 {
                    0 => 0.2_f32,
                    1 => 0.8_f32,
                    2 => 2.1_f32,
                    3 => 4.6_f32,
                    _ => 7.2_f32,
                };
                let purity = (1.0_f32 - beat / 10.0_f32).clamp(0.18, 0.99);
                chord_links.push(ChordPurityLink {
                    from_degree: active_indices[i],
                    to_degree: active_indices[j],
                    beat_freq_hz: beat,
                    purity_score: purity,
                });
            }
        }
        Self {
            scale_name_zh: "31 平均律（满载试听）".to_string(),
            reference_a4_hz: 440.0,
            period_cents: DEFAULT_PERIOD_CENTS,
            degrees,
            chord_links,
            hovered_degree: Some(10),
            selected_degree: Some(10),
            show_12tet_ghost_ticks: true,
            show_adaptive_pull_overlay: true,
            mean_purity_score: 0.70,
            max_beat_freq_hz: 7.2,
        }
    }

    pub fn sanitized_period_cents(&self) -> f64 {
        if self.period_cents.is_finite() && self.period_cents > 1.0 {
            self.period_cents
        } else {
            DEFAULT_PERIOD_CENTS
        }
    }

    pub fn max_abs_deviation_cents(&self) -> f64 {
        let mut max_abs = 20.0_f64;
        for node in &self.degrees {
            let dev = if node.deviation_12tet_cents.is_finite() {
                node.deviation_12tet_cents.abs()
            } else {
                0.0
            };
            if dev > max_abs {
                max_abs = dev;
            }
            if self.show_adaptive_pull_overlay && node.adaptive_pull_cents.is_finite() {
                let pulled =
                    (node.deviation_12tet_cents + f64::from(node.adaptive_pull_cents)).abs();
                if pulled > max_abs {
                    max_abs = pulled;
                }
            }
        }
        (max_abs / 10.0).ceil() * 10.0
    }

    pub fn degree_by_index(&self, degree_index: usize) -> Option<&TuningWheelDegreeNode> {
        self.degrees
            .iter()
            .find(|node| node.degree_index == degree_index)
    }

    pub fn purity_label_zh(&self) -> &'static str {
        if self.chord_links.is_empty() {
            COPY_NO_CHORD
        } else if self.mean_purity_score >= 0.80 {
            COPY_PURITY_HIGH
        } else if self.mean_purity_score >= 0.55 {
            COPY_PURITY_FAIR
        } else {
            COPY_PURITY_TENSE
        }
    }

    pub fn apply_action(&mut self, action: TuningWheelAction) -> bool {
        match action {
            TuningWheelAction::SelectDegree(idx) => {
                if self.degree_by_index(idx).is_some() {
                    self.selected_degree = Some(idx);
                    true
                } else {
                    false
                }
            }
            TuningWheelAction::AuditionDegree(idx) => {
                if let Some(node) = self
                    .degrees
                    .iter_mut()
                    .find(|item| item.degree_index == idx)
                {
                    node.is_active = true;
                    self.selected_degree = Some(idx);
                    self.hovered_degree = Some(idx);
                    true
                } else {
                    false
                }
            }
            TuningWheelAction::ReleaseAuditionDegree(idx) => {
                if let Some(node) = self
                    .degrees
                    .iter_mut()
                    .find(|item| item.degree_index == idx)
                {
                    node.is_active = false;
                    true
                } else {
                    false
                }
            }
            TuningWheelAction::Toggle12TetGhostTicks => {
                self.show_12tet_ghost_ticks = !self.show_12tet_ghost_ticks;
                true
            }
            TuningWheelAction::ToggleAdaptivePullOverlay => {
                self.show_adaptive_pull_overlay = !self.show_adaptive_pull_overlay;
                true
            }
        }
    }
}
