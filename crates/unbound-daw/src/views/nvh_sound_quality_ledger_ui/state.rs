pub const NVH_SQ_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const W4_NVH_CAMPBELL_MAX_DRAW_COMMANDS: usize = 1150;
pub const AUTONVH_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_VISIBLE_SQ_ROWS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqLedgerFilter {
    All,
    PassedOnly,
    FailedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SqLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl SqLedgerViewport {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SqLedgerRowVm {
    pub run_id: u64,
    pub condition_label_zh: String,
    pub loudness_sone: f32,
    pub sharpness_acum: f32,
    pub tonal_prominence_db: f32,
    pub grade_label_zh: String,
    pub exceeded: bool,
}

impl SqLedgerRowVm {
    pub fn matches_filter(&self, filter: SqLedgerFilter) -> bool {
        match filter {
            SqLedgerFilter::All => true,
            SqLedgerFilter::PassedOnly => !self.exceeded,
            SqLedgerFilter::FailedOnly => self.exceeded,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NvhSoundQualityLedgerViewState {
    pub campaign_code: String,
    pub filter: SqLedgerFilter,
    pub selected_run_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<SqLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SqLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl NvhSoundQualityLedgerViewState {
    pub fn filtered_rows(&self) -> Vec<&SqLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter))
            .collect()
    }

    pub fn exceeded_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter) && row.exceeded)
            .count()
    }

    pub fn average_loudness_sone(&self) -> f32 {
        let mut sum = 0.0_f32;
        let mut count = 0usize;
        for row in self.filtered_rows() {
            if row.loudness_sone.is_finite() && row.loudness_sone >= 0.0 {
                sum += row.loudness_sone;
                count += 1;
            }
        }
        if count == 0 { 0.0 } else { sum / count as f32 }
    }

    pub fn peak_sharpness_acum(&self) -> f32 {
        let mut peak = 0.0_f32;
        for row in self.filtered_rows() {
            if row.sharpness_acum.is_finite() && row.sharpness_acum > peak {
                peak = row.sharpness_acum;
            }
        }
        peak
    }

    pub fn sample_demo_state() -> Self {
        Self {
            campaign_code: String::from("EV-NVH-2026-Q4-01"),
            filter: SqLedgerFilter::All,
            selected_run_id: Some(302),
            checksum_hex: String::from("0xcbf29ce484222325"),
            rows: vec![
                SqLedgerRowVm {
                    run_id: 301,
                    condition_label_zh: String::from("全油门加速三千至八千转"),
                    loudness_sone: 14.20,
                    sharpness_acum: 1.48,
                    tonal_prominence_db: 5.10,
                    grade_label_zh: String::from("优良"),
                    exceeded: false,
                },
                SqLedgerRowVm {
                    run_id: 302,
                    condition_label_zh: String::from("全油门加速八千至一万四千转"),
                    loudness_sone: 18.65,
                    sharpness_acum: 1.92,
                    tonal_prominence_db: 7.40,
                    grade_label_zh: String::from("合格"),
                    exceeded: false,
                },
                SqLedgerRowVm {
                    run_id: 303,
                    condition_label_zh: String::from("能量回收滑行一万四千至四千转"),
                    loudness_sone: 15.80,
                    sharpness_acum: 1.65,
                    tonal_prominence_db: 6.20,
                    grade_label_zh: String::from("优良"),
                    exceeded: false,
                },
                SqLedgerRowVm {
                    run_id: 304,
                    condition_label_zh: String::from("急加速松油瞬态冲击工况"),
                    loudness_sone: 23.40,
                    sharpness_acum: 2.38,
                    tonal_prominence_db: 11.80,
                    grade_label_zh: String::from("边缘预警"),
                    exceeded: true,
                },
                SqLedgerRowVm {
                    run_id: 305,
                    condition_label_zh: String::from("高速定速巡航九千转"),
                    loudness_sone: 12.90,
                    sharpness_acum: 1.34,
                    tonal_prominence_db: 4.30,
                    grade_label_zh: String::from("优良"),
                    exceeded: false,
                },
                SqLedgerRowVm {
                    run_id: 306,
                    condition_label_zh: String::from("低温台架冷启动全负荷扫频"),
                    loudness_sone: 25.10,
                    sharpness_acum: 2.61,
                    tonal_prominence_db: 14.20,
                    grade_label_zh: String::from("不合格"),
                    exceeded: true,
                },
                SqLedgerRowVm {
                    run_id: 307,
                    condition_label_zh: String::from("市区中低速缓加速五千转"),
                    loudness_sone: 11.45,
                    sharpness_acum: 1.21,
                    tonal_prominence_db: 3.85,
                    grade_label_zh: String::from("优良"),
                    exceeded: false,
                },
                SqLedgerRowVm {
                    run_id: 308,
                    condition_label_zh: String::from("爬坡高扭矩持续负载扫频"),
                    loudness_sone: 19.30,
                    sharpness_acum: 1.88,
                    tonal_prominence_db: 6.95,
                    grade_label_zh: String::from("合格"),
                    exceeded: false,
                },
            ],
        }
    }
}
