pub const COPY_PANEL_TITLE: &str = "锂电储能热失控声发射监测台";
pub const COPY_TAB_RACK_MAP: &str = "电池簇风险矩阵";
pub const COPY_TAB_BOILING_SPECTRUM: &str = "沸腾与泄压声谱";
pub const COPY_METRIC_RISK_SCORE: &str = "综合热失控风险";
pub const COPY_METRIC_BOILING_RATIO: &str = "高频沸腾能量比";
pub const COPY_METRIC_VENT_CREST: &str = "防爆阀冲击波峰";
pub const COPY_METRIC_LEAD_TIME: &str = "预计预警提前量";

pub const COPY_STAGE_NOMINAL: &str = "运行平稳";
pub const COPY_STAGE_SWELLING: &str = "壳体膨胀前兆";
pub const COPY_STAGE_BOILING: &str = "电解液沸腾预警";
pub const COPY_STAGE_VENTING: &str = "防爆阀泄压告警";
pub const COPY_STAGE_PROPAGATING: &str = "热蔓延危急";

pub const COPY_BADGE_VALVE_OPEN: &str = "检出防爆阀爆裂泄压";
pub const COPY_BADGE_STEADY: &str = "声学背景稳定";
pub const COPY_EMPTY_TELEMETRY: &str = "当前暂无储能电池簇声发射数据";

pub const COPY_CHEM_LFP_PRISMATIC: &str = "磷酸铁锂方形电芯";
pub const COPY_CHEM_NCM_POUCH: &str = "三元软包电芯";
pub const COPY_CHEM_NCM_CYLINDRICAL: &str = "三元圆柱电芯";
pub const COPY_CHEM_SODIUM_ION: &str = "钠离子储能电芯";

pub const COPY_SUBTITLE: &str = "壳体膨胀应力声发射、电解液沸腾超声与防爆阀泄压在线监测";
pub const COPY_DEFAULT_STATION_NAME: &str = "一号集装箱储能电池舱";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const COPY_LEGEND_NOMINAL: &str = "平稳正常";
pub const COPY_LEGEND_SWELLING: &str = "膨胀前兆";
pub const COPY_LEGEND_BOILING: &str = "沸腾预警";
pub const COPY_LEGEND_VENTING: &str = "泄压危急";

pub const COPY_RACK_MATRIX_SUBTITLE: &str = "电池簇热失控声学风险热力分布";
pub const COPY_TREND_STRIP_TITLE: &str = "声发射均方根与沸腾能量演化曲线";
pub const COPY_BOILING_THRESHOLD_LABEL: &str = "沸腾告警门限";
pub const COPY_SPECTRUM_SUBTITLE: &str = "电解液沸腾高频嘶鸣与安全阀泄压宽带冲击频谱";
pub const COPY_VENT_THRESHOLD_LABEL: &str = "防爆阀冲击警戒线";

pub const COPY_BAND_SWELLING_LOW: &str = "壳体膨胀低频段";
pub const COPY_BAND_SEPARATOR_MID: &str = "隔膜微裂中频段";
pub const COPY_BAND_BOILING_HIGH: &str = "电解液沸腾高频";
pub const COPY_BAND_VALVE_WIDE: &str = "防爆阀泄压宽带";

pub const COPY_STAGE_TIMELINE_TITLE: &str = "四阶段热失控演化追踪";
pub const COPY_THERMAL_SUMMARY_TITLE: &str = "最高风险簇热学与声学摘要";
pub const COPY_FOOTER_HINT: &str =
    "锂电储能舱声发射前兆与防爆阀泄压实时监测，配色由主题令牌统一驱动";
pub const COPY_BUDGET_OK: &str = "图元预算合规";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("tab_rack_map", COPY_TAB_RACK_MAP),
    ("tab_boiling_spectrum", COPY_TAB_BOILING_SPECTRUM),
    ("metric_risk_score", COPY_METRIC_RISK_SCORE),
    ("metric_boiling_ratio", COPY_METRIC_BOILING_RATIO),
    ("metric_vent_crest", COPY_METRIC_VENT_CREST),
    ("metric_lead_time", COPY_METRIC_LEAD_TIME),
    ("stage_nominal", COPY_STAGE_NOMINAL),
    ("stage_swelling", COPY_STAGE_SWELLING),
    ("stage_boiling", COPY_STAGE_BOILING),
    ("stage_venting", COPY_STAGE_VENTING),
    ("stage_propagating", COPY_STAGE_PROPAGATING),
    ("badge_valve_open", COPY_BADGE_VALVE_OPEN),
    ("badge_steady", COPY_BADGE_STEADY),
    ("empty_telemetry", COPY_EMPTY_TELEMETRY),
];

#[must_use]
pub fn format_risk_score_pct(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{clamped:.1}%")
}

#[must_use]
pub fn format_boiling_ratio(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 99.99)
    } else {
        0.0
    };
    format!("{clamped:.2} 倍")
}

#[must_use]
pub fn format_vent_crest(crest: f32) -> String {
    let clamped = if crest.is_finite() {
        crest.clamp(0.0, 99.9)
    } else {
        0.0
    };
    format!("{clamped:.1} 倍")
}

#[must_use]
pub fn format_lead_time_sec(seconds: u32) -> String {
    let clamped = seconds.min(86_400);
    format!("{clamped} 秒")
}

#[must_use]
pub fn format_kurtosis_caption(kurtosis: f32) -> String {
    let clamped = if kurtosis.is_finite() {
        kurtosis.clamp(0.0, 999.9)
    } else {
        0.0
    };
    format!("峭度 {clamped:.1}")
}

#[must_use]
pub fn format_rack_count(count: usize) -> String {
    format!("在网簇 {count} 组")
}

#[must_use]
pub fn format_valve_pop_count(count: u16) -> String {
    format!("爆阀脉冲 {count} 次")
}

#[must_use]
pub fn format_rack_cell_id(rack_id: u16) -> String {
    format!("簇 {rack_id:02}")
}

#[must_use]
pub fn format_highest_risk_rack(rack_id: u16) -> String {
    format!("最高风险簇 {rack_id:02} 号")
}

#[must_use]
pub fn format_thermal_summary(rack_id: u16, peak_temp_c: f32, temp_rise_c_per_min: f32) -> String {
    let temp = if peak_temp_c.is_finite() {
        peak_temp_c.clamp(-40.0, 999.9)
    } else {
        0.0
    };
    let rate = if temp_rise_c_per_min.is_finite() {
        temp_rise_c_per_min.clamp(-99.9, 999.9)
    } else {
        0.0
    };
    format!("焦点簇 {rack_id:02} 号 · 峰值温度 {temp:.1} 摄氏度 · 温升速率 {rate:.2} 度每分")
}
