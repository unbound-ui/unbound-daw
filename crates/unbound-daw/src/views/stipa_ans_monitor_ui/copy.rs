pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "语音清晰度与环境噪声自适应监测台"),
    ("sti_score_label", "综合语音清晰度指数"),
    ("cis_score_label", "通用清晰度标度"),
    ("grade_label", "清晰度评级"),
    ("ambient_noise_label", "实时环境本底噪声"),
    ("ans_boost_label", "自适应增益补偿量"),
    ("ans_frozen_badge", "播报期间增益已冻结"),
    ("ans_tracking_badge", "环境噪声实时跟踪中"),
    ("badge_pass", "清晰度验收合格"),
    ("badge_fail", "清晰度低于限值"),
    ("action_toggle_test_signal", "启停清晰度测试激励"),
    ("action_toggle_ans", "启停环境噪声补偿"),
    ("action_export_cert", "导出清晰度验收报告"),
];

pub const COPY_PANEL_TITLE: &str = "语音清晰度与环境噪声自适应监测台";
pub const COPY_STI_SCORE_LABEL: &str = "综合语音清晰度指数";
pub const COPY_CIS_SCORE_LABEL: &str = "通用清晰度标度";
pub const COPY_GRADE_LABEL: &str = "清晰度评级";
pub const COPY_AMBIENT_NOISE_LABEL: &str = "实时环境本底噪声";
pub const COPY_ANS_BOOST_LABEL: &str = "自适应增益补偿量";
pub const COPY_ANS_FROZEN_BADGE: &str = "播报期间增益已冻结";
pub const COPY_ANS_TRACKING_BADGE: &str = "环境噪声实时跟踪中";
pub const COPY_ANS_DISABLED_BADGE: &str = "自适应补偿已停用";
pub const COPY_BADGE_PASS: &str = "清晰度验收合格";
pub const COPY_BADGE_FAIL: &str = "清晰度低于限值";
pub const COPY_ACTION_TOGGLE_TEST_SIGNAL: &str = "启停清晰度测试激励";
pub const COPY_ACTION_TOGGLE_ANS: &str = "启停环境噪声补偿";
pub const COPY_ACTION_EXPORT_CERT: &str = "导出清晰度验收报告";
pub const COPY_MTF_CHART_TITLE: &str = "七倍频程双调制频点调制传递函数";
pub const COPY_MTF_LOW_LEGEND: &str = "低频调制";
pub const COPY_MTF_HIGH_LEGEND: &str = "高频调制";
pub const COPY_MTF_TI_LEGEND: &str = "传递指数";
pub const COPY_EMPTY_BANDS: &str = "暂无倍频程测量数据";

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
