use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::console_topology::{
    ConsoleCompMode, ConsoleEqBandMode, ConsoleEqTopology, ConsoleSignalOrder, ConsoleStripParams,
    ConsoleTopologyKind,
};
use super::state::{SuiteRoutingOrder, TrackAnalogSuiteSnapshot};
use super::tape_formula::{
    HumFrequencyHz, TapeCalibrationLevel, TapeEqStandard, TapeFormulaKind, TapeMachineParams,
    TapeSpeedIps,
};

pub const BUILTIN_PRESET_COUNT: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalogPresetCategory {
    Mastering,
    MixBus,
    Vocal,
    Drums,
    Instrument,
    Vintage,
}

impl AnalogPresetCategory {
    pub const ALL: [Self; 6] = [
        Self::Mastering,
        Self::MixBus,
        Self::Vocal,
        Self::Drums,
        Self::Instrument,
        Self::Vintage,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Mastering => "母带润色",
            Self::MixBus => "混音总线",
            Self::Vocal => "人声处理",
            Self::Drums => "鼓组塑形",
            Self::Instrument => "乐器染色",
            Self::Vintage => "复古氛围",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogSuitePreset {
    pub id: String,
    pub name_zh: String,
    pub category: AnalogPresetCategory,
    pub description_zh: String,
    pub tags_zh: BTreeSet<String>,
    pub snapshot: TrackAnalogSuiteSnapshot,
}

fn tag_set(tags: &[&str]) -> BTreeSet<String> {
    tags.iter().map(|tag| (*tag).to_string()).collect()
}

pub fn builtin_presets() -> Vec<AnalogSuitePreset> {
    vec![
        build_master_gp9_30ips_silk(),
        build_master_456_15ips_warm(),
        build_mixbus_british_glue(),
        build_mixbus_american_punch(),
        build_vocal_1073_silk_air(),
        build_vocal_fet_presence(),
        build_drums_api_smash(),
        build_drums_vintage_75ips(),
        build_bass_1073_sub_weight(),
        build_guitar_api_mid_bite(),
        build_synth_analog_sheen(),
        build_lofi_250_75ips_nostalgia(),
    ]
}

pub fn find_builtin_preset(preset_id: &str) -> Option<AnalogSuitePreset> {
    builtin_presets()
        .into_iter()
        .find(|preset| preset.id == preset_id)
}

pub fn presets_by_category(category: AnalogPresetCategory) -> Vec<AnalogSuitePreset> {
    builtin_presets()
        .into_iter()
        .filter(|preset| preset.category == category)
        .collect()
}

fn build_master_gp9_30ips_silk() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips30);
    tape.eq_standard = TapeEqStandard::Aes;
    tape.calibration = TapeCalibrationLevel::RefMinus18Dbfs;
    tape.input_drive_db = 1.5;
    tape.saturation_amount = 0.30;
    tape.head_bump_db = 0.4;
    tape.wow_amount = 0.04;
    tape.flutter_amount = 0.03;
    tape.hiss_level_db = -84.0;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::British4000);
    console.transformer_drive = 0.18;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 24.0;
    console.eq.low.freq_hz = 60.0;
    console.eq.low.gain_db = 0.6;
    console.eq.high.freq_hz = 14_000.0;
    console.eq.high.gain_db = 0.8;
    console.dynamics.threshold_db = -14.0;
    console.dynamics.ratio = 2.0;
    console.dynamics.attack_ms = 25.0;
    console.dynamics.release_ms = 180.0;
    console.dynamics.auto_release = true;
    console.dynamics.sidechain_hpf_hz = 95.0;

    AnalogSuitePreset {
        id: "master_gp9_30ips_silk".to_string(),
        name_zh: "母带高动态丝滑润色".to_string(),
        category: AnalogPresetCategory::Mastering,
        description_zh: "高速 30 IPS 宽频母带配方配合轻度英式总线粘合，保留瞬态同时增添细腻光泽"
            .to_string(),
        tags_zh: tag_set(&["母带", "宽频", "丝滑", "高动态"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("master_gp9_30ips_silk".to_string()),
            tape,
            console,
        },
    }
}

fn build_master_456_15ips_warm() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    tape.eq_standard = TapeEqStandard::Ccir;
    tape.calibration = TapeCalibrationLevel::RefMinus18Dbfs;
    tape.input_drive_db = 2.5;
    tape.saturation_amount = 0.48;
    tape.head_bump_db = 1.0;
    tape.wow_amount = 0.08;
    tape.flutter_amount = 0.05;
    tape.hiss_level_db = -76.0;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::Classic1073);
    console.transformer_drive = 0.35;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 22.0;
    console.eq.low.freq_hz = 60.0;
    console.eq.low.gain_db = 1.0;
    console.eq.high_mid.freq_hz = 3_200.0;
    console.eq.high_mid.gain_db = 0.5;
    console.eq.high.freq_hz = 12_000.0;
    console.eq.high.gain_db = 1.2;
    console.dynamics.mode = ConsoleCompMode::Optical;
    console.dynamics.threshold_db = -16.0;
    console.dynamics.ratio = 2.0;
    console.dynamics.mix = 0.65;

    AnalogSuitePreset {
        id: "master_456_15ips_warm".to_string(),
        name_zh: "经典 15 IPS 母带暖声".to_string(),
        category: AnalogPresetCategory::Mastering,
        description_zh: "15 IPS 黄金低频共振叠加经典 1073 变压器润色，为整曲注入模拟厚度"
            .to_string(),
        tags_zh: tag_set(&["母带", "暖声", "经典", "厚实"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("master_456_15ips_warm".to_string()),
            tape,
            console,
        },
    }
}

fn build_mixbus_british_glue() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    tape.eq_standard = TapeEqStandard::Nab;
    tape.input_drive_db = 2.0;
    tape.saturation_amount = 0.42;
    tape.head_bump_db = 0.8;
    tape.wow_amount = 0.06;
    tape.flutter_amount = 0.04;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::British4000);
    console.signal_order = ConsoleSignalOrder::PreFilterEqDyn;
    console.transformer_drive = 0.25;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 28.0;
    console.eq.low.freq_hz = 75.0;
    console.eq.low.gain_db = 1.2;
    console.eq.low_mid.freq_hz = 320.0;
    console.eq.low_mid.gain_db = -0.8;
    console.eq.high.freq_hz = 10_000.0;
    console.eq.high.gain_db = 1.0;
    console.dynamics.mode = ConsoleCompMode::Vca;
    console.dynamics.threshold_db = -15.0;
    console.dynamics.ratio = 4.0;
    console.dynamics.attack_ms = 10.0;
    console.dynamics.release_ms = 120.0;
    console.dynamics.auto_release = true;
    console.dynamics.sidechain_hpf_hz = 100.0;

    AnalogSuitePreset {
        id: "mixbus_british_glue".to_string(),
        name_zh: "英式控台总线粘合".to_string(),
        category: AnalogPresetCategory::MixBus,
        description_zh: "英式 4000 控台前馈 VCA 压限串联 456 磁带，让分轨自然融为整体".to_string(),
        tags_zh: tag_set(&["总线", "粘合", "英式", "现代"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("mixbus_british_glue".to_string()),
            tape,
            console,
        },
    }
}

fn build_mixbus_american_punch() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips15);
    tape.eq_standard = TapeEqStandard::Nab;
    tape.input_drive_db = 3.0;
    tape.saturation_amount = 0.50;
    tape.head_bump_db = 1.2;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::AmericanApi);
    console.eq_topology = ConsoleEqTopology::ProportionalQ;
    console.transformer_drive = 0.42;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 30.0;
    console.eq.low.freq_hz = 80.0;
    console.eq.low.gain_db = 1.5;
    console.eq.high_mid.freq_hz = 2_400.0;
    console.eq.high_mid.gain_db = 1.0;
    console.dynamics.mode = ConsoleCompMode::Vca;
    console.dynamics.threshold_db = -14.0;
    console.dynamics.ratio = 3.0;
    console.dynamics.attack_ms = 15.0;
    console.dynamics.release_ms = 160.0;
    console.dynamics.sidechain_hpf_hz = 110.0;

    AnalogSuitePreset {
        id: "mixbus_american_punch".to_string(),
        name_zh: "美式总线扎实冲击".to_string(),
        category: AnalogPresetCategory::MixBus,
        description_zh: "美式比例 Q 均衡与高动态 GP9 磁带组合，突出中低频冲击与整体张力"
            .to_string(),
        tags_zh: tag_set(&["总线", "冲击力", "美式", "摇滚"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("mixbus_american_punch".to_string()),
            tape,
            console,
        },
    }
}

fn build_vocal_1073_silk_air() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    tape.eq_standard = TapeEqStandard::Ccir;
    tape.input_drive_db = 1.5;
    tape.saturation_amount = 0.36;
    tape.head_bump_db = 0.2;
    tape.wow_amount = 0.05;
    tape.flutter_amount = 0.04;
    tape.hiss_level_db = -80.0;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::Classic1073);
    console.signal_order = ConsoleSignalOrder::PreFilterEqDyn;
    console.transformer_drive = 0.50;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 85.0;
    console.eq.low.freq_hz = 110.0;
    console.eq.low.gain_db = -1.0;
    console.eq.low_mid.freq_hz = 280.0;
    console.eq.low_mid.gain_db = -1.5;
    console.eq.high_mid.freq_hz = 3_200.0;
    console.eq.high_mid.gain_db = 2.0;
    console.eq.high.freq_hz = 12_000.0;
    console.eq.high.gain_db = 2.8;
    console.dynamics.mode = ConsoleCompMode::Optical;
    console.dynamics.threshold_db = -20.0;
    console.dynamics.ratio = 3.5;
    console.dynamics.attack_ms = 10.0;
    console.dynamics.release_ms = 550.0;
    console.dynamics.auto_release = true;
    console.dynamics.makeup_gain_db = 2.0;

    AnalogSuitePreset {
        id: "vocal_1073_silk_air".to_string(),
        name_zh: "人声丝绒空气感".to_string(),
        category: AnalogPresetCategory::Vocal,
        description_zh: "经典 1073 高频空气感提升搭配光电顺滑压限，让人声温暖通透且不刺耳"
            .to_string(),
        tags_zh: tag_set(&["人声", "空气感", "光电", "温暖"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("vocal_1073_silk_air".to_string()),
            tape,
            console,
        },
    }
}

fn build_vocal_fet_presence() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips30);
    tape.eq_standard = TapeEqStandard::Aes;
    tape.input_drive_db = 2.0;
    tape.saturation_amount = 0.32;
    tape.hiss_level_db = -84.0;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::AmericanApi);
    console.signal_order = ConsoleSignalOrder::PreFilterDynEq;
    console.transformer_drive = 0.38;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 100.0;
    console.eq.low_mid.freq_hz = 350.0;
    console.eq.low_mid.gain_db = -2.0;
    console.eq.high_mid.freq_hz = 4_200.0;
    console.eq.high_mid.gain_db = 2.5;
    console.eq.high.freq_hz = 10_000.0;
    console.eq.high.gain_db = 1.8;
    console.dynamics.mode = ConsoleCompMode::Fet;
    console.dynamics.threshold_db = -18.0;
    console.dynamics.ratio = 4.0;
    console.dynamics.attack_ms = 0.35;
    console.dynamics.release_ms = 140.0;
    console.dynamics.makeup_gain_db = 2.5;
    console.dynamics.mix = 0.85;

    AnalogSuitePreset {
        id: "vocal_fet_presence".to_string(),
        name_zh: "流行主唱贴耳聚焦".to_string(),
        category: AnalogPresetCategory::Vocal,
        description_zh: "压限前置的 FET 高速动态控制配合美式均衡，让流行主唱在密集编曲中稳居前台"
            .to_string(),
        tags_zh: tag_set(&["人声", "主唱", "贴耳", "流行"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("vocal_fet_presence".to_string()),
            tape,
            console,
        },
    }
}

fn build_drums_api_smash() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    tape.calibration = TapeCalibrationLevel::RefMinus14Dbfs;
    tape.input_drive_db = 4.5;
    tape.saturation_amount = 0.65;
    tape.head_bump_db = 2.0;
    tape.wow_amount = 0.05;
    tape.flutter_amount = 0.04;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::AmericanApi);
    console.transformer_drive = 0.55;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 32.0;
    console.eq.low.mode = ConsoleEqBandMode::Bell;
    console.eq.low.freq_hz = 65.0;
    console.eq.low.gain_db = 2.5;
    console.eq.low_mid.freq_hz = 420.0;
    console.eq.low_mid.gain_db = -2.2;
    console.eq.high_mid.freq_hz = 3_500.0;
    console.eq.high_mid.gain_db = 2.0;
    console.eq.high.freq_hz = 10_000.0;
    console.eq.high.gain_db = 1.8;
    console.dynamics.mode = ConsoleCompMode::Fet;
    console.dynamics.threshold_db = -22.0;
    console.dynamics.ratio = 8.0;
    console.dynamics.all_buttons_mode = true;
    console.dynamics.attack_ms = 0.8;
    console.dynamics.release_ms = 110.0;
    console.dynamics.makeup_gain_db = 4.0;
    console.dynamics.sidechain_hpf_hz = 120.0;
    console.dynamics.mix = 0.55;

    AnalogSuitePreset {
        id: "drums_api_smash".to_string(),
        name_zh: "鼓组总线紧致打击".to_string(),
        category: AnalogPresetCategory::Drums,
        description_zh: "美式比例 Q 塑形叠加 FET 全按并行压限与温热磁带饱和，爆发强劲鼓组冲击感"
            .to_string(),
        tags_zh: tag_set(&["鼓组", "并行压限", "冲击", "紧致"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("drums_api_smash".to_string()),
            tape,
            console,
        },
    }
}

fn build_drums_vintage_75ips() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type250, TapeSpeedIps::Ips7_5);
    tape.calibration = TapeCalibrationLevel::RefMinus14Dbfs;
    tape.input_drive_db = 5.0;
    tape.saturation_amount = 0.72;
    tape.head_bump_db = 2.6;
    tape.wow_amount = 0.18;
    tape.flutter_amount = 0.12;
    tape.hiss_level_db = -66.0;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::Classic1073);
    console.transformer_drive = 0.62;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 35.0;
    console.filters.lpf_enabled = true;
    console.filters.lpf_freq_hz = 13_500.0;
    console.eq.low.freq_hz = 60.0;
    console.eq.low.gain_db = 2.0;
    console.eq.high_mid.freq_hz = 1_600.0;
    console.eq.high_mid.gain_db = 1.5;
    console.dynamics.mode = ConsoleCompMode::Optical;
    console.dynamics.threshold_db = -18.0;
    console.dynamics.ratio = 4.0;
    console.dynamics.mix = 0.75;

    AnalogSuitePreset {
        id: "drums_vintage_75ips".to_string(),
        name_zh: "复古低速厚重鼓组".to_string(),
        category: AnalogPresetCategory::Drums,
        description_zh: "250 配方 7.5 IPS 低速磁带柔化尖锐镲片，赋予鼓组七十年代厚重肥美的低频质感"
            .to_string(),
        tags_zh: tag_set(&["鼓组", "复古", "低速磁带", "厚重"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("drums_vintage_75ips".to_string()),
            tape,
            console,
        },
    }
}

fn build_bass_1073_sub_weight() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    tape.input_drive_db = 3.5;
    tape.saturation_amount = 0.58;
    tape.head_bump_db = 2.4;
    tape.wow_amount = 0.04;
    tape.flutter_amount = 0.03;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::Classic1073);
    console.transformer_drive = 0.65;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 32.0;
    console.filters.lpf_enabled = true;
    console.filters.lpf_freq_hz = 7_500.0;
    console.eq.low.freq_hz = 60.0;
    console.eq.low.gain_db = 2.8;
    console.eq.low_mid.freq_hz = 240.0;
    console.eq.low_mid.gain_db = -1.5;
    console.eq.high_mid.freq_hz = 900.0;
    console.eq.high_mid.gain_db = 2.0;
    console.dynamics.mode = ConsoleCompMode::Optical;
    console.dynamics.threshold_db = -20.0;
    console.dynamics.ratio = 4.0;
    console.dynamics.makeup_gain_db = 2.0;

    AnalogSuitePreset {
        id: "bass_1073_sub_weight".to_string(),
        name_zh: "贝斯低频厚实托底".to_string(),
        category: AnalogPresetCategory::Instrument,
        description_zh: "利用 1073 变压器低频磁通谐波与 15 IPS 磁头共振，让贝斯稳固饱满且轮廓清晰"
            .to_string(),
        tags_zh: tag_set(&["贝斯", "低频", "谐波", "稳固"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("bass_1073_sub_weight".to_string()),
            tape,
            console,
        },
    }
}

fn build_guitar_api_mid_bite() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type250, TapeSpeedIps::Ips15);
    tape.input_drive_db = 3.0;
    tape.saturation_amount = 0.56;
    tape.bias_trim = 0.15;
    tape.head_bump_db = 0.6;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::AmericanApi);
    console.transformer_drive = 0.50;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 95.0;
    console.filters.lpf_enabled = true;
    console.filters.lpf_freq_hz = 9_500.0;
    console.eq.low_mid.freq_hz = 250.0;
    console.eq.low_mid.gain_db = -1.8;
    console.eq.high_mid.freq_hz = 2_200.0;
    console.eq.high_mid.gain_db = 3.0;
    console.eq.high.freq_hz = 6_000.0;
    console.eq.high.gain_db = 1.2;
    console.dynamics.mode = ConsoleCompMode::Fet;
    console.dynamics.threshold_db = -16.0;
    console.dynamics.ratio = 4.0;
    console.dynamics.attack_ms = 0.6;
    console.dynamics.release_ms = 180.0;

    AnalogSuitePreset {
        id: "guitar_api_mid_bite".to_string(),
        name_zh: "电吉他中频咬合力".to_string(),
        category: AnalogPresetCategory::Instrument,
        description_zh: "美式比例 Q 中频聚焦配合 250 磁带柔和削峰，保留电吉他颗粒感并消除高频毛刺"
            .to_string(),
        tags_zh: tag_set(&["吉他", "中频", "颗粒感", "摇滚"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("guitar_api_mid_bite".to_string()),
            tape,
            console,
        },
    }
}

fn build_synth_analog_sheen() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips15);
    tape.eq_standard = TapeEqStandard::Ccir;
    tape.input_drive_db = 2.0;
    tape.saturation_amount = 0.40;
    tape.wow_amount = 0.22;
    tape.flutter_amount = 0.14;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::British4000);
    console.transformer_drive = 0.28;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 45.0;
    console.eq.low.freq_hz = 100.0;
    console.eq.low.gain_db = 1.0;
    console.eq.high_mid.freq_hz = 3_800.0;
    console.eq.high_mid.gain_db = 1.2;
    console.eq.high.freq_hz = 12_000.0;
    console.eq.high.gain_db = 1.6;
    console.dynamics.mode = ConsoleCompMode::Vca;
    console.dynamics.threshold_db = -18.0;
    console.dynamics.ratio = 2.5;
    console.dynamics.mix = 0.70;

    AnalogSuitePreset {
        id: "synth_analog_sheen".to_string(),
        name_zh: "合成器模拟光泽".to_string(),
        category: AnalogPresetCategory::Instrument,
        description_zh: "适度走带抖晃与通透磁带谐波为现代合成器铺上自然流动的硬件声场光泽"
            .to_string(),
        tags_zh: tag_set(&["合成器", "光泽", "宽阔", "柔和"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::TapeThenConsole,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("synth_analog_sheen".to_string()),
            tape,
            console,
        },
    }
}

fn build_lofi_250_75ips_nostalgia() -> AnalogSuitePreset {
    let mut tape =
        TapeMachineParams::for_formula_and_speed(TapeFormulaKind::Type250, TapeSpeedIps::Ips7_5);
    tape.calibration = TapeCalibrationLevel::RefMinus12Dbfs;
    tape.input_drive_db = 6.5;
    tape.bias_trim = -0.25;
    tape.saturation_amount = 0.85;
    tape.head_bump_db = 3.2;
    tape.wow_amount = 0.58;
    tape.flutter_amount = 0.42;
    tape.noise_enabled = true;
    tape.hiss_level_db = -58.0;
    tape.hum_level_db = -74.0;
    tape.hum_freq = HumFrequencyHz::Hz50;

    let mut console = ConsoleStripParams::for_topology(ConsoleTopologyKind::Classic1073);
    console.transformer_drive = 0.75;
    console.filters.hpf_enabled = true;
    console.filters.hpf_freq_hz = 70.0;
    console.filters.lpf_enabled = true;
    console.filters.lpf_freq_hz = 6_800.0;
    console.eq.low.freq_hz = 90.0;
    console.eq.low.gain_db = 2.5;
    console.eq.high.freq_hz = 6_000.0;
    console.eq.high.gain_db = -2.5;
    console.dynamics.mode = ConsoleCompMode::Optical;
    console.dynamics.threshold_db = -22.0;
    console.dynamics.ratio = 4.5;
    console.dynamics.release_ms = 900.0;

    AnalogSuitePreset {
        id: "lofi_250_75ips_nostalgia".to_string(),
        name_zh: "怀旧低速磁带质感".to_string(),
        category: AnalogPresetCategory::Vintage,
        description_zh:
            "先磁带后控台的深度复古链，兼具浓郁 7.5 IPS 饱和、明显走带漂移与柔和磁带底噪"
                .to_string(),
        tags_zh: tag_set(&["复古", "低保真", "怀旧", "抖晃"]),
        snapshot: TrackAnalogSuiteSnapshot {
            suite_order: SuiteRoutingOrder::TapeThenConsole,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: Some("lofi_250_75ips_nostalgia".to_string()),
            tape,
            console,
        },
    }
}
