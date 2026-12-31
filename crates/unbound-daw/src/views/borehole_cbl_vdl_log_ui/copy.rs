pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "随钻声波测井与固井变密度成像仪"),
    ("tab_cbl_vdl", "固井变密度成像道"),
    ("tab_stc_slowness", "慢度时间相干热图"),
    ("metric_depth", "当前井深"),
    ("metric_dt_p", "纵波慢度"),
    ("metric_dt_s", "横波慢度"),
    ("metric_bond_index", "套管胶结指数"),
    ("metric_cbl_amp", "套管首波幅值"),
    ("metric_mud_snr", "泥浆脉冲信噪比"),
    ("badge_mwd_locked", "泥浆脉冲遥测已锁定"),
    ("badge_mwd_searching", "泥浆脉冲帧同步搜索中"),
    ("label_casing_wave", "套管首波带"),
    ("label_formation_wave", "地层波到达带"),
    ("empty_well_log", "当前暂无随钻声波与固井变密度测井数据"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_SLOWNESS: &str = "微秒每米";
pub const COPY_UNIT_MV: &str = "毫伏";
pub const COPY_UNIT_DB: &str = "分贝";

pub const COPY_TRACK_CBL_TITLE: &str = "深度索引首波与胶结指数道";
pub const COPY_TRACK_VDL_TITLE: &str = "固井变密度波列成像道";
pub const COPY_TRACK_STC_TITLE: &str = "慢度时间相干性与游标道";

pub const COPY_LEGEND_CBL_AMP: &str = "首波幅值";
pub const COPY_LEGEND_BOND_IDX: &str = "胶结指数";
pub const COPY_LEGEND_THRESHOLD: &str = "合格门限";
pub const COPY_LEGEND_WEAK: &str = "弱回波";
pub const COPY_LEGEND_STRONG: &str = "强回波";
pub const COPY_LEGEND_DT_P: &str = "纵波游标";
pub const COPY_LEGEND_DT_S: &str = "横波游标";

pub const COPY_FOOTER_WELL: &str = "当前井号";
pub const COPY_FOOTER_VDL: &str = "成像栅格";
pub const COPY_FOOTER_STATIONS: &str = "深度测点";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const COPY_EMPTY_CURVE: &str = "暂无深度曲线测点";
pub const COPY_EMPTY_STC: &str = "暂无慢度相干扫描数据";

pub const TIME_WINDOW_TICKS_ZH: [&str; 4] = ["200", "400", "600", "800"];
pub const SLOWNESS_TICKS_ZH: [&str; 4] = ["150", "280", "410", "540"];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
