pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "大坝渗漏与微震声发射监测台"),
    ("tab_seepage", "渗漏水声频谱监测"),
    ("tab_ae_bvalue", "微震定位与斜率趋势"),
    ("metric_reservoir", "当前库水位"),
    ("metric_seepage_flow", "估算渗漏流量"),
    ("metric_b_value", "微震斜率值"),
    ("metric_shear_ratio", "剪切裂纹占比"),
    ("status_normal", "坝体监测平稳"),
    ("status_piping", "检出渗漏管涌特征"),
    ("status_ae_trigger", "检出微震破裂事件"),
    ("empty_telemetry", "当前暂无大坝渗漏与微震采集数据"),
    ("label_dam_name", "监测枢纽"),
    ("label_theme", "当前主题"),
    ("label_budget", "图元预算"),
    ("section_spectrum", "渗漏宽带水声能量谱"),
    ("section_topology", "坝体分区测点与管涌态势"),
    ("section_bvalue", "微震斜率演化与裂纹分型"),
    ("axis_freq_band", "归一化频带分布"),
    ("axis_energy", "能量幅值"),
    ("axis_epoch", "演化窗口"),
    ("legend_low", "低能"),
    ("legend_mid", "中能"),
    ("legend_warn", "警戒"),
    ("legend_peak", "管涌"),
    ("legend_threshold", "预警门限"),
    ("zone_gravity_core", "混凝土重力坝心"),
    ("zone_arch_abutment", "拱坝坝肩锚固区"),
    ("zone_spillway_apron", "溢洪道消力护坦"),
    ("zone_cutoff_wall", "坝基防渗帷幕墙"),
    ("zone_drainage_gallery", "基础排水观测廊"),
    ("crack_tensile", "张拉破裂主导"),
    ("crack_shear", "剪切滑移主导"),
    ("crack_mixed", "混合过渡模式"),
    ("crack_piping", "渗流管涌湍流"),
    ("unit_meter", "米"),
    ("unit_flow", "升每秒"),
    ("unit_percent", "百分比"),
    ("state_alert_on", "触发"),
    ("state_alert_off", "平稳"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
