use unbound_daw_audio::hardware_prefs::OverloadRiskLevel;

pub const COPY_HW_TITLE: &str = "硬件音频与 MIDI 偏好设置中心";
pub const COPY_HW_SUBTITLE: &str = "管理音频输入输出设备、采样率与缓冲延迟、MIDI 端口及校准测试音";
pub const COPY_HW_THEME_DARK: &str = "深色主题";
pub const COPY_HW_THEME_LIGHT: &str = "浅色主题";
pub const COPY_HW_BTN_REFRESH: &str = "重新扫描设备";
pub const COPY_HW_BTN_SAVE: &str = "保存设置";
pub const COPY_HW_BTN_RESET: &str = "恢复默认";
pub const COPY_HW_SECTION_AUDIO: &str = "音频驱动与设备路由";
pub const COPY_HW_LABEL_OUTPUT: &str = "音频输出设备";
pub const COPY_HW_LABEL_INPUT: &str = "音频输入设备";
pub const COPY_HW_INPUT_DISABLED: &str = "禁用音频输入";
pub const COPY_HW_BADGE_ACTIVE: &str = "当前使用";
pub const COPY_HW_BADGE_SWITCH: &str = "切换";
pub const COPY_HW_BADGE_DEFAULT: &str = "系统默认";
pub const COPY_HW_BADGE_VIRTUAL: &str = "虚拟环回";
pub const COPY_HW_BADGE_HARDWARE: &str = "硬件驱动";
pub const COPY_HW_SECTION_CLOCK: &str = "采样率、缓冲帧数与实时延迟";
pub const COPY_HW_LABEL_SAMPLE_RATE: &str = "采样率";
pub const COPY_HW_LABEL_BUFFER_SIZE: &str = "缓冲大小";
pub const COPY_HW_LATENCY_BAR_LABEL: &str = "音频处理余量与延迟分布";
pub const COPY_HW_RISK_LOW: &str = "余量充足";
pub const COPY_HW_RISK_ELEVATED: &str = "低延迟负载提示";
pub const COPY_HW_RISK_HIGH: &str = "高过载风险";
pub const COPY_HW_SECTION_MIDI: &str = "MIDI 输入端口与实时活动";
pub const COPY_HW_MIDI_EMPTY: &str = "未检测到可用 MIDI 输入端口";
pub const COPY_HW_MIDI_ENABLED: &str = "已启用";
pub const COPY_HW_MIDI_DISABLED: &str = "已停用";
pub const COPY_HW_MIDI_ACTIVE: &str = "信号活跃";
pub const COPY_HW_MIDI_IDLE: &str = "等待信号";
pub const COPY_HW_SECTION_TONE: &str = "校准测试音与输出验证";
pub const COPY_HW_TONE_DESC: &str = "发送 440 Hz / -12 dB 标准正弦测试音以核验监听通路";
pub const COPY_HW_BTN_TRIGGER_TONE: &str = "发送校准测试音";
pub const COPY_HW_TONE_IDLE: &str = "尚未触发测试音";
pub const COPY_HW_TONE_METER_LABEL: &str = "测试音输出电平表";
pub const COPY_HW_STATUS_READY: &str = "硬件音频与 MIDI 设置已就绪";
pub const COPY_HW_STATUS_REFRESHED: &str = "已完成设备与 MIDI 端口刷新";
pub const COPY_HW_STATUS_SAVED: &str = "偏好设置已原子保存至本地";
pub const COPY_HW_STATUS_RESET: &str = "已恢复默认硬件音频与 MIDI 配置";
pub const COPY_HW_STATUS_TONE_DONE: &str = "校准测试音已发送，输出通路正常";
pub const COPY_HW_ROLLBACK_PREFIX: &str = "设备切换失败，已自动回滚至上一可用设备并保持走带状态";
pub const COPY_HW_RECOVERY_NOTICE: &str = "检测到异常或缺失配置文件，已安全恢复默认配置";
pub const COPY_HW_A11Y_ROOT: &str = "硬件音频与 MIDI 偏好设置面板";
pub const COPY_HW_A11Y_LATENCY_CANVAS: &str = "实时延迟与过载保护进度条";
pub const COPY_HW_A11Y_TONE_METER: &str = "校准测试音输出电平条";
pub const COPY_HW_A11Y_NAV_HINT: &str = "键盘导航：使用制表键切换焦点，回车或空格执行操作";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HW_TITLE,
    COPY_HW_SUBTITLE,
    COPY_HW_THEME_DARK,
    COPY_HW_THEME_LIGHT,
    COPY_HW_BTN_REFRESH,
    COPY_HW_BTN_SAVE,
    COPY_HW_BTN_RESET,
    COPY_HW_SECTION_AUDIO,
    COPY_HW_LABEL_OUTPUT,
    COPY_HW_LABEL_INPUT,
    COPY_HW_INPUT_DISABLED,
    COPY_HW_BADGE_ACTIVE,
    COPY_HW_BADGE_SWITCH,
    COPY_HW_BADGE_DEFAULT,
    COPY_HW_BADGE_VIRTUAL,
    COPY_HW_BADGE_HARDWARE,
    COPY_HW_SECTION_CLOCK,
    COPY_HW_LABEL_SAMPLE_RATE,
    COPY_HW_LABEL_BUFFER_SIZE,
    COPY_HW_LATENCY_BAR_LABEL,
    COPY_HW_RISK_LOW,
    COPY_HW_RISK_ELEVATED,
    COPY_HW_RISK_HIGH,
    COPY_HW_SECTION_MIDI,
    COPY_HW_MIDI_EMPTY,
    COPY_HW_MIDI_ENABLED,
    COPY_HW_MIDI_DISABLED,
    COPY_HW_MIDI_ACTIVE,
    COPY_HW_MIDI_IDLE,
    COPY_HW_SECTION_TONE,
    COPY_HW_TONE_DESC,
    COPY_HW_BTN_TRIGGER_TONE,
    COPY_HW_TONE_IDLE,
    COPY_HW_TONE_METER_LABEL,
    COPY_HW_STATUS_READY,
    COPY_HW_STATUS_REFRESHED,
    COPY_HW_STATUS_SAVED,
    COPY_HW_STATUS_RESET,
    COPY_HW_STATUS_TONE_DONE,
    COPY_HW_ROLLBACK_PREFIX,
    COPY_HW_RECOVERY_NOTICE,
    COPY_HW_A11Y_ROOT,
    COPY_HW_A11Y_LATENCY_CANVAS,
    COPY_HW_A11Y_TONE_METER,
    COPY_HW_A11Y_NAV_HINT,
];

pub fn overload_risk_label(level: OverloadRiskLevel) -> &'static str {
    match level {
        OverloadRiskLevel::Low => COPY_HW_RISK_LOW,
        OverloadRiskLevel::Elevated => COPY_HW_RISK_ELEVATED,
        OverloadRiskLevel::High => COPY_HW_RISK_HIGH,
    }
}

pub fn format_latency_summary(input_ms: f64, output_ms: f64, round_trip_ms: f64) -> String {
    format!(
        "输入延迟 {input_ms:.2} 毫秒 · 输出延迟 {output_ms:.2} 毫秒 · 往返总延迟 {round_trip_ms:.2} 毫秒"
    )
}

pub fn format_tone_measurement_summary(freq_hz: f64, peak_dbfs: f64, non_silent: bool) -> String {
    let verdict = if non_silent {
        "非静音通过"
    } else {
        "静音告警"
    };
    format!("实测频率 {freq_hz:.1} Hz · 峰值电平 {peak_dbfs:.1} dB · {verdict}")
}

pub fn format_midi_message_count(count: u64) -> String {
    format!("已接收 {count} 条消息")
}
