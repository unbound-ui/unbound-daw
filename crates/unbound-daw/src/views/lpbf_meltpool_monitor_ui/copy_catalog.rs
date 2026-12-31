pub struct LpbfMonitorCopyCatalog {
    pub panel_title: &'static str,
    pub panel_subtitle: &'static str,
    pub section_meltpool_status: &'static str,
    pub section_dual_channel_bands: &'static str,
    pub section_spatter_recoater: &'static str,
    pub regime_conduction: &'static str,
    pub regime_transition: &'static str,
    pub regime_keyhole_risk: &'static str,
    pub regime_lof_risk: &'static str,
    pub regime_balling: &'static str,
    pub recoater_clear: &'static str,
    pub recoater_shortage: &'static str,
    pub recoater_warp_brush: &'static str,
    pub recoater_collision: &'static str,
    pub label_airborne_band: &'static str,
    pub label_substrate_band: &'static str,
    pub label_keyhole_ratio: &'static str,
    pub label_spatter_rate: &'static str,
    pub label_porosity_prob: &'static str,
    pub label_current_layer: &'static str,
    pub action_pause_build: &'static str,
    pub action_reset_peak: &'static str,
}

impl LpbfMonitorCopyCatalog {
    #[must_use]
    pub const fn all_entries(&self) -> [(&'static str, &'static str); 22] {
        [
            ("panel_title", self.panel_title),
            ("panel_subtitle", self.panel_subtitle),
            ("section_meltpool_status", self.section_meltpool_status),
            (
                "section_dual_channel_bands",
                self.section_dual_channel_bands,
            ),
            ("section_spatter_recoater", self.section_spatter_recoater),
            ("regime_conduction", self.regime_conduction),
            ("regime_transition", self.regime_transition),
            ("regime_keyhole_risk", self.regime_keyhole_risk),
            ("regime_lof_risk", self.regime_lof_risk),
            ("regime_balling", self.regime_balling),
            ("recoater_clear", self.recoater_clear),
            ("recoater_shortage", self.recoater_shortage),
            ("recoater_warp_brush", self.recoater_warp_brush),
            ("recoater_collision", self.recoater_collision),
            ("label_airborne_band", self.label_airborne_band),
            ("label_substrate_band", self.label_substrate_band),
            ("label_keyhole_ratio", self.label_keyhole_ratio),
            ("label_spatter_rate", self.label_spatter_rate),
            ("label_porosity_prob", self.label_porosity_prob),
            ("label_current_layer", self.label_current_layer),
            ("action_pause_build", self.action_pause_build),
            ("action_reset_peak", self.action_reset_peak),
        ]
    }
}

pub const UI_COPY_CATALOG: LpbfMonitorCopyCatalog = LpbfMonitorCopyCatalog {
    panel_title: "金属激光增材熔池声学监测台",
    panel_subtitle: "空传超声与基板声发射双通道实时解算",
    section_meltpool_status: "熔池状态与工艺窗口",
    section_dual_channel_bands: "四频带声学能量分布",
    section_spatter_recoater: "飞溅羽流与刮刀碰擦告警",
    regime_conduction: "热导稳态",
    regime_transition: "过渡最优",
    regime_keyhole_risk: "匙孔气孔预警",
    regime_lof_risk: "未熔合预警",
    regime_balling: "球化失稳",
    recoater_clear: "刮刀通道正常",
    recoater_shortage: "供粉不足拖曳",
    recoater_warp_brush: "零件翘曲轻擦",
    recoater_collision: "刮刀严重碰撞",
    label_airborne_band: "空传超声通道",
    label_substrate_band: "基板声发射通道",
    label_keyhole_ratio: "匙孔频带比值",
    label_spatter_rate: "飞溅爆发频次",
    label_porosity_prob: "气孔生成概率",
    label_current_layer: "当前成形层号",
    action_pause_build: "触发层间暂停",
    action_reset_peak: "重置峰值保持",
};

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";
pub const COPY_SECTION_DUAL_METERS: &str = "双通道实时声学电平";
pub const COPY_SECTION_SCAN_HEATMAP: &str = "当前层三十二道扫描热区";
pub const COPY_SPATTER_DENSITY_LABEL: &str = "飞溅爆发密度趋势";
pub const COPY_RECOATER_LANE_LABEL: &str = "铺粉刮刀行程间隙监测";
pub const COPY_BAND_LABELS: [&str; 4] = ["低频扰动", "热导特征", "过渡特征", "匙孔高频"];
pub const COPY_LEGEND_LOW: &str = "低热稳态";
pub const COPY_LEGEND_MID: &str = "过渡区间";
pub const COPY_LEGEND_HIGH: &str = "匙孔风险";
pub const COPY_THRESHOLD_LABEL: &str = "匙孔告警阈值";
pub const COPY_UNIT_HZ: &str = "次/秒";
pub const COPY_UNIT_LAYER_PREFIX: &str = "第";
pub const COPY_UNIT_LAYER_SUFFIX: &str = "层";
pub const COPY_BUDGET_COMPLIANT: &str = "图元预算合规";
pub const COPY_PAUSE_ACTIVE_HINT: &str = "已置位暂停请求";
pub const COPY_RESET_ACTIVE_HINT: &str = "峰值保持已重置";
pub const COPY_FOOTER_NOTE: &str = "被动声学与主题令牌驱动渲染，支持多主题与自适应视口";

#[must_use]
pub fn format_layer_index(layer_index: u32) -> String {
    format!("{COPY_UNIT_LAYER_PREFIX} {layer_index} {COPY_UNIT_LAYER_SUFFIX}")
}

#[must_use]
pub fn format_ratio_value(value: f32) -> String {
    let safe = if value.is_finite() {
        value.clamp(0.0, 9.99)
    } else {
        0.0
    };
    format!("{safe:.2}")
}

#[must_use]
pub fn format_spatter_rate(rate_hz: f32) -> String {
    let safe = if rate_hz.is_finite() {
        rate_hz.clamp(0.0, 999.9)
    } else {
        0.0
    };
    format!("{safe:.1} {COPY_UNIT_HZ}")
}

#[must_use]
pub fn format_percent(prob: f32) -> String {
    let safe = if prob.is_finite() {
        prob.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.1}%", safe * 100.0)
}
