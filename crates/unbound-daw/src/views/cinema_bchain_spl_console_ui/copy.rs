pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "影院基准声压与超低音校准控制台"),
    ("layout_label", "影厅扬声器制式"),
    ("ref_screen_label", "银幕主声道基准"),
    ("ref_surround_label", "环绕阵列基准"),
    ("ref_lfe_label", "超低音带内增益"),
    ("noise_gen_label", "测试粉红噪声激励"),
    ("haas_delay_label", "环绕延时对齐"),
    ("seat_spread_label", "多座位声压均匀度"),
    ("badge_pass", "验收合格"),
    ("badge_fail", "声压越界"),
    ("action_next_channel_noise", "轮询下一声道噪声"),
    ("action_stop_noise", "停止全部测试噪声"),
    ("action_export_cert", "导出影厅验收报告"),
];

pub const COPY_TRIM_LABEL: &str = "电平微调";
pub const COPY_MEASURED_LABEL: &str = "实测声压";
pub const COPY_TARGET_LABEL: &str = "目标声压";
pub const COPY_NOISE_ON: &str = "噪声开启";
pub const COPY_NOISE_OFF: &str = "噪声关闭";
pub const COPY_NOISE_IDLE: &str = "当前静默";
pub const COPY_CHANNEL_OK: &str = "合格";
pub const COPY_CHANNEL_WARN: &str = "越界";
pub const COPY_LFE_BADGE: &str = "低频通道";
pub const COPY_EMPTY_STRIPS: &str = "暂无已配置的影院校准声道";
pub const COPY_REF_SCREEN_VALUE: &str = "85.0 分贝（计权）";
pub const COPY_REF_SURROUND_VALUE: &str = "82.0 分贝（计权）";
pub const COPY_UNIT_DB_OFFSET: &str = "分贝";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_DBC: &str = "分贝计权";

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
