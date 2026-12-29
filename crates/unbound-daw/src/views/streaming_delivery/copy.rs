pub const COPY_WIZARD_TITLE: &str = "商业成品导出与流媒体交付向导";
pub const COPY_WIZARD_SUBTITLE: &str =
    "内置平台响度预设、四倍过采样真峰值限幅、三角抖动与分轨合规证书";

pub const COPY_SECTION_PRESET: &str = "流媒体平台响度预设";
pub const COPY_SECTION_FORMAT: &str = "音频封装格式与位深";
pub const COPY_SECTION_PROCESSING: &str = "母带限幅与量化抖动";
pub const COPY_SECTION_STEMS: &str = "分轨范围与轨道清单";
pub const COPY_SECTION_PROGRESS: &str = "导出进度与状态";
pub const COPY_SECTION_CERTIFICATE: &str = "响度合规证书实时预览";

pub const COPY_PRESET_STREAMING_STD: &str = "主流流媒体均衡";
pub const COPY_PRESET_HIRES_STREAMING: &str = "高保真音乐平台";
pub const COPY_PRESET_CLUB_LOUD: &str = "舞曲俱乐部高响度";
pub const COPY_PRESET_CUSTOM: &str = "自定义响度目标";

pub const COPY_FMT_WAV_16: &str = "无损脉冲十六位";
pub const COPY_FMT_WAV_24: &str = "无损脉冲二十四位";
pub const COPY_FMT_WAV_32F: &str = "浮点母带三十二位";
pub const COPY_FMT_FLAC_16: &str = "无损压缩十六位";
pub const COPY_FMT_FLAC_24: &str = "无损压缩二十四位";
pub const COPY_FMT_OGG_VORBIS: &str = "开源高音质流媒体";
pub const COPY_FMT_MP3: &str = "通用有损流媒体";

pub const COPY_DITHER_OFF: &str = "关闭抖动";
pub const COPY_DITHER_TPDF: &str = "三角分布抖动";
pub const COPY_DITHER_SHAPED: &str = "三角抖动配噪声整形";

pub const COPY_LIMITER_ON: &str = "四倍过采样真峰值限幅：开启";
pub const COPY_LIMITER_OFF: &str = "四倍过采样真峰值限幅：关闭";

pub const COPY_SCOPE_MASTER_ONLY: &str = "仅导出立体声母带";
pub const COPY_SCOPE_SELECTED_STEMS: &str = "仅导出所选分轨";
pub const COPY_SCOPE_ALL_STEMS_MASTER: &str = "一键全量分轨与母带";

pub const COPY_BTN_START_EXPORT: &str = "开始商业交付导出";
pub const COPY_BTN_CANCEL_EXPORT: &str = "取消当前导出";
pub const COPY_BTN_SELECT_ALL_STEMS: &str = "全选分轨";
pub const COPY_BTN_TARGET_DOWN: &str = "降低目标响度";
pub const COPY_BTN_TARGET_UP: &str = "提高目标响度";
pub const COPY_BTN_CEILING_DOWN: &str = "降低峰值上限";
pub const COPY_BTN_CEILING_UP: &str = "提高峰值上限";

pub const COPY_STAGE_IDLE: &str = "等待启动交付";
pub const COPY_STAGE_RUNNING: &str = "正在渲染与校验";
pub const COPY_STAGE_COMPLETED: &str = "商业交付已完成";
pub const COPY_STAGE_FAILED: &str = "导出失败已安全回滚";

pub const COPY_BADGE_COMPLIANT: &str = "合规通过";
pub const COPY_BADGE_EXCEEDED: &str = "超出标准";
pub const COPY_CERT_EMPTY: &str = "尚未生成合规证书，完成一次交付导出后在此展示完整指标与校验摘要";

pub const COPY_STATUS_READY: &str = "流媒体交付向导已就绪";
pub const COPY_STATUS_EMPTY_STEMS: &str = "请至少勾选一条分轨后再开始导出";
pub const COPY_STATUS_INVALID_CEILING: &str = "真峰值上限必须在负四十八至零分贝之间";
pub const COPY_STATUS_INVALID_TARGET: &str = "目标响度必须在负七十至负零点一响度单位之间";
pub const COPY_STATUS_EXPORT_STARTED: &str = "已启动商业交付渲染与分轨打包";
pub const COPY_STATUS_EXPORT_CANCELLED: &str = "已取消本次导出任务";

pub const COPY_ACC_WIZARD_PANEL: &str = "商业成品导出与流媒体交付向导面板";
pub const COPY_ACC_PROGRESS_CANVAS: &str = "商业交付导出进度条";
pub const COPY_ACC_CERTIFICATE_PANEL: &str = "响度合规证书预览面板";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WIZARD_TITLE,
    COPY_WIZARD_SUBTITLE,
    COPY_SECTION_PRESET,
    COPY_SECTION_FORMAT,
    COPY_SECTION_PROCESSING,
    COPY_SECTION_STEMS,
    COPY_SECTION_PROGRESS,
    COPY_SECTION_CERTIFICATE,
    COPY_PRESET_STREAMING_STD,
    COPY_PRESET_HIRES_STREAMING,
    COPY_PRESET_CLUB_LOUD,
    COPY_PRESET_CUSTOM,
    COPY_FMT_WAV_16,
    COPY_FMT_WAV_24,
    COPY_FMT_WAV_32F,
    COPY_FMT_FLAC_16,
    COPY_FMT_FLAC_24,
    COPY_FMT_OGG_VORBIS,
    COPY_FMT_MP3,
    COPY_DITHER_OFF,
    COPY_DITHER_TPDF,
    COPY_DITHER_SHAPED,
    COPY_LIMITER_ON,
    COPY_LIMITER_OFF,
    COPY_SCOPE_MASTER_ONLY,
    COPY_SCOPE_SELECTED_STEMS,
    COPY_SCOPE_ALL_STEMS_MASTER,
    COPY_BTN_START_EXPORT,
    COPY_BTN_CANCEL_EXPORT,
    COPY_BTN_SELECT_ALL_STEMS,
    COPY_BTN_TARGET_DOWN,
    COPY_BTN_TARGET_UP,
    COPY_BTN_CEILING_DOWN,
    COPY_BTN_CEILING_UP,
    COPY_STAGE_IDLE,
    COPY_STAGE_RUNNING,
    COPY_STAGE_COMPLETED,
    COPY_STAGE_FAILED,
    COPY_BADGE_COMPLIANT,
    COPY_BADGE_EXCEEDED,
    COPY_CERT_EMPTY,
    COPY_STATUS_READY,
    COPY_STATUS_EMPTY_STEMS,
    COPY_STATUS_INVALID_CEILING,
    COPY_STATUS_INVALID_TARGET,
    COPY_STATUS_EXPORT_STARTED,
    COPY_STATUS_EXPORT_CANCELLED,
    COPY_ACC_WIZARD_PANEL,
    COPY_ACC_PROGRESS_CANVAS,
    COPY_ACC_CERTIFICATE_PANEL,
];

pub fn format_target_badge(target_lufs: f64, ceiling_dbtp: f64) -> String {
    format!("目标响度 {target_lufs:.1} 响度单位 / 真峰值上限 {ceiling_dbtp:.1} 分贝")
}

pub fn format_progress_caption(percent: f32, current_label: &str) -> String {
    format!(
        "当前进度 {:.0}%：{current_label}",
        percent.clamp(0.0, 100.0)
    )
}

pub fn format_certificate_metrics(
    integrated_lufs: f64,
    short_term_max_lufs: f64,
    loudness_range_lu: f64,
    true_peak_dbtp: f64,
) -> String {
    format!(
        "积分响度 {integrated_lufs:.1} / 短时最大 {short_term_max_lufs:.1} / 动态范围 {loudness_range_lu:.1} / 真峰值 {true_peak_dbtp:.2} 分贝"
    )
}

pub fn format_badge_detail(
    platform_label: &str,
    loudness_delta_lu: f64,
    true_peak_margin_db: f64,
    compliant: bool,
) -> String {
    let verdict = if compliant {
        COPY_BADGE_COMPLIANT
    } else {
        COPY_BADGE_EXCEEDED
    };
    format!(
        "{platform_label}：{verdict}（响度偏差 {loudness_delta_lu:+.1}，峰值余量 {true_peak_margin_db:+.1} 分贝）"
    )
}

pub fn format_file_checksum_line(
    file_name: &str,
    kind_label: &str,
    post_lufs: f64,
    post_true_peak_dbtp: f64,
    sha256_prefix: &str,
) -> String {
    format!(
        "{kind_label}：{file_name} | 响度 {post_lufs:.1} | 真峰值 {post_true_peak_dbtp:.2} 分贝 | 校验指纹 {sha256_prefix}"
    )
}

pub fn format_stem_item_label(track_name: &str, selected: bool) -> String {
    if selected {
        format!("已选：{track_name}")
    } else {
        format!("未选：{track_name}")
    }
}
