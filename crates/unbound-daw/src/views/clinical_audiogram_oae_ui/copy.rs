pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "临床纯音测听与耳声发射诊断视图"),
    ("tab_audiogram", "双耳标准听力图"),
    ("tab_dpgram", "耳声发射频谱图"),
    ("label_left_ear", "左耳曲线"),
    ("label_right_ear", "右耳曲线"),
    ("label_air_conduction", "气导听阈"),
    ("label_bone_conduction", "骨导听阈"),
    ("label_masking_needed", "建议启用对侧掩蔽"),
    ("label_masking_standby", "对侧掩蔽待命"),
    ("label_calibration_ok", "声场校准有效"),
    ("label_calibration_warn", "声场校准已过期"),
    ("empty_audiogram", "当前暂无纯音测听阈值数据"),
    ("empty_dpgram", "当前暂无耳声发射信噪比数据"),
    ("axis_freq_title", "测试频率（赫兹）"),
    ("axis_hl_title", "听阈（分贝）"),
    ("axis_snr_title", "信噪比（分贝）"),
    ("legend_normal_zone", "正常听力区间"),
    ("legend_dp_pass", "达标线六分贝"),
    ("legend_dp_borderline", "复查线三分贝"),
    ("footer_points_label", "已绘阈值点数"),
    ("footer_oae_label", "耳声频点数"),
    ("footer_theme_label", "当前主题"),
    ("theme_dark", "深色演播室"),
    ("theme_light", "明亮演播室"),
    ("theme_warm", "暖色模拟"),
    ("theme_high_contrast", "高对比度"),
    ("label_case_prefix", "受检编号"),
    ("label_loss_default", "待评估"),
    ("label_status_pass", "通过"),
    ("label_status_borderline", "边缘复查"),
    ("label_status_refer", "转诊复测"),
    ("badge_masked", "已掩蔽"),
    ("badge_unmasked", "未掩蔽"),
];

pub fn copy_value(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    ""
}
