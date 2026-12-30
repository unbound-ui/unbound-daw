use std::collections::BTreeMap;

use super::error::ConvolutionReverbError;
use super::types::{
    AcousticRoomSpec, CONVOLUTION_REVERB_SCHEMA_VERSION, ConvolutionReverbPreset,
    ConvolutionReverbProjectState, EnvelopeNode, IrChannelTopology, IrSculptParams,
    ReverbSendModParams, SpacePresetKind, SurfaceAbsorption6Band,
};

fn build_decay_envelope(mid_val: f64, end_val: f64, curve: f64) -> Vec<EnvelopeNode> {
    vec![
        EnvelopeNode::new(0.0, 1.0, curve),
        EnvelopeNode::new(0.35, mid_val, curve),
        EnvelopeNode::new(1.0, end_val, 0.0),
    ]
}

fn build_filter_envelope(end_val: f64, curve: f64) -> Vec<EnvelopeNode> {
    vec![
        EnvelopeNode::new(0.0, 1.0, curve),
        EnvelopeNode::new(1.0, end_val, 0.0),
    ]
}

fn vienna_golden_hall_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "vienna_golden_hall".to_string(),
        name_zh: "维也纳金色音乐厅".to_string(),
        category_zh: "经典音乐厅".to_string(),
        description_zh: "鞋盒形交响乐厅堂，高频通透圆润、早期侧向反射丰满，适合管弦乐与独奏乐器。"
            .to_string(),
        kind: SpacePresetKind::ConcertHall,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 24.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 80.0,
            early_gain_db: 0.5,
            late_gain_db: 0.0,
            stereo_width_pct: 112.0,
            high_cut_hz: 15_500.0,
            low_cut_hz: 65.0,
            amp_envelope: build_decay_envelope(0.72, 0.05, 0.15),
            filter_envelope: build_filter_envelope(0.68, 0.1),
        },
        room: AcousticRoomSpec {
            length_m: 48.8,
            width_m: 19.1,
            height_m: 17.8,
            source_pos_m: [10.5, 9.55, 2.2],
            listener_pos_m: [26.0, 9.55, 1.6],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::audience_seating(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 84.0,
            seed: 0x5649_454E_4E41_0001,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.35,
            mod_depth_cents: 2.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 260.0,
            dry_wet_pct: 32.0,
        },
    }
}

fn amsterdam_concertgebouw_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "amsterdam_concertgebouw".to_string(),
        name_zh: "阿姆斯特丹皇家音乐厅".to_string(),
        category_zh: "经典音乐厅".to_string(),
        description_zh: "宽体音乐厅声场，低频包围感浓郁而温暖，晚期混响尾音丝滑绵长。".to_string(),
        kind: SpacePresetKind::ConcertHall,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 28.0,
            time_stretch_ratio: 1.05,
            reverse: false,
            early_late_split_ms: 88.0,
            early_gain_db: -0.5,
            late_gain_db: 1.0,
            stereo_width_pct: 120.0,
            high_cut_hz: 14_200.0,
            low_cut_hz: 55.0,
            amp_envelope: build_decay_envelope(0.76, 0.06, 0.12),
            filter_envelope: build_filter_envelope(0.62, 0.12),
        },
        room: AcousticRoomSpec {
            length_m: 44.0,
            width_m: 27.8,
            height_m: 17.1,
            source_pos_m: [9.5, 13.9, 2.0],
            listener_pos_m: [25.5, 13.9, 1.5],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::audience_seating(),
            ],
            air_absorption_scale: 1.05,
            diffusion_pct: 88.0,
            seed: 0x414D_5354_4552_0002,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.28,
            mod_depth_cents: 3.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -26.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 300.0,
            dry_wet_pct: 35.0,
        },
    }
}

fn boston_symphony_hall_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "boston_symphony_hall".to_string(),
        name_zh: "波士顿交响音乐厅".to_string(),
        category_zh: "经典音乐厅".to_string(),
        description_zh: "明晰度与丰满度高度均衡的大型交响厅，铜管与弦乐声部层次分明。".to_string(),
        kind: SpacePresetKind::ConcertHall,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 21.0,
            time_stretch_ratio: 0.96,
            reverse: false,
            early_late_split_ms: 75.0,
            early_gain_db: 1.0,
            late_gain_db: -0.5,
            stereo_width_pct: 108.0,
            high_cut_hz: 16_000.0,
            low_cut_hz: 70.0,
            amp_envelope: build_decay_envelope(0.68, 0.04, 0.18),
            filter_envelope: build_filter_envelope(0.72, 0.08),
        },
        room: AcousticRoomSpec {
            length_m: 45.7,
            width_m: 22.9,
            height_m: 18.6,
            source_pos_m: [10.0, 11.45, 2.1],
            listener_pos_m: [24.0, 11.45, 1.55],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::audience_seating(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 82.0,
            seed: 0x424F_5354_4F4E_0003,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.3,
            mod_depth_cents: 2.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 240.0,
            dry_wet_pct: 30.0,
        },
    }
}

fn berlin_chamber_hall_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "berlin_chamber_hall".to_string(),
        name_zh: "柏林室内乐厅".to_string(),
        category_zh: "室内乐与木构厅堂".to_string(),
        description_zh: "亲密自然的室内乐声场，早期反射清晰紧凑，凸显弦乐四重奏与钢琴细节。"
            .to_string(),
        kind: SpacePresetKind::ChamberRoom,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 14.0,
            time_stretch_ratio: 0.9,
            reverse: false,
            early_late_split_ms: 55.0,
            early_gain_db: 1.5,
            late_gain_db: -1.0,
            stereo_width_pct: 100.0,
            high_cut_hz: 16_500.0,
            low_cut_hz: 80.0,
            amp_envelope: build_decay_envelope(0.60, 0.03, 0.2),
            filter_envelope: build_filter_envelope(0.75, 0.05),
        },
        room: AcousticRoomSpec {
            length_m: 22.0,
            width_m: 14.5,
            height_m: 9.5,
            source_pos_m: [6.0, 7.25, 1.8],
            listener_pos_m: [13.5, 7.25, 1.4],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::stage_timber(),
                SurfaceAbsorption6Band::stage_timber(),
            ],
            air_absorption_scale: 0.95,
            diffusion_pct: 76.0,
            seed: 0x4245_524C_494E_0004,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.25,
            mod_depth_cents: 1.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -22.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 200.0,
            dry_wet_pct: 26.0,
        },
    }
}

fn chinese_ancient_stage_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "chinese_ancient_stage".to_string(),
        name_zh: "中国传统古戏台木构厅堂".to_string(),
        category_zh: "室内乐与木构厅堂".to_string(),
        description_zh:
            "传统榫卯藻井木构戏台声学特征，中频温润聚声，适合古筝、琵琶、二胡与民乐合奏。"
                .to_string(),
        kind: SpacePresetKind::ChamberRoom,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 16.0,
            time_stretch_ratio: 0.95,
            reverse: false,
            early_late_split_ms: 60.0,
            early_gain_db: 2.0,
            late_gain_db: -0.8,
            stereo_width_pct: 105.0,
            high_cut_hz: 13_800.0,
            low_cut_hz: 85.0,
            amp_envelope: build_decay_envelope(0.64, 0.04, 0.16),
            filter_envelope: build_filter_envelope(0.66, 0.14),
        },
        room: AcousticRoomSpec {
            length_m: 18.5,
            width_m: 13.0,
            height_m: 8.2,
            source_pos_m: [4.2, 6.5, 1.9],
            listener_pos_m: [11.8, 6.5, 1.45],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::stage_timber(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::stage_timber(),
                SurfaceAbsorption6Band::stone_vault(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 78.0,
            seed: 0x4755_5849_5441_0005,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.22,
            mod_depth_cents: 1.2,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 220.0,
            dry_wet_pct: 28.0,
        },
    }
}

fn jiangnan_garden_pavilion_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "jiangnan_garden_pavilion".to_string(),
        name_zh: "江南园林水榭花厅".to_string(),
        category_zh: "室内乐与木构厅堂".to_string(),
        description_zh: "通透雅致的江南花厅与青砖木格声场，反射轻灵不浑浊，适合笛箫与独奏人声。"
            .to_string(),
        kind: SpacePresetKind::ChamberRoom,
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams {
            pre_delay_ms: 11.0,
            time_stretch_ratio: 0.85,
            reverse: false,
            early_late_split_ms: 48.0,
            early_gain_db: 1.2,
            late_gain_db: -1.5,
            stereo_width_pct: 96.0,
            high_cut_hz: 14_800.0,
            low_cut_hz: 95.0,
            amp_envelope: build_decay_envelope(0.55, 0.03, 0.22),
            filter_envelope: build_filter_envelope(0.70, 0.1),
        },
        room: AcousticRoomSpec {
            length_m: 12.0,
            width_m: 9.0,
            height_m: 5.2,
            source_pos_m: [3.2, 4.5, 1.6],
            listener_pos_m: [7.8, 4.5, 1.4],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::glass(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::glass(),
                SurfaceAbsorption6Band::stage_timber(),
                SurfaceAbsorption6Band::concrete(),
            ],
            air_absorption_scale: 1.1,
            diffusion_pct: 68.0,
            seed: 0x4A49_414E_474E_0006,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.2,
            mod_depth_cents: 1.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 180.0,
            dry_wet_pct: 24.0,
        },
    }
}

fn notre_dame_cathedral_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "notre_dame_cathedral".to_string(),
        name_zh: "巴黎圣母院式大教堂".to_string(),
        category_zh: "教堂与宏大石砌空间".to_string(),
        description_zh:
            "高耸拱顶石砌大教堂，拥有超过四秒的庄严混响尾音，适合合唱团、管风琴与圣咏。".to_string(),
        kind: SpacePresetKind::Cathedral,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 48.0,
            time_stretch_ratio: 1.2,
            reverse: false,
            early_late_split_ms: 120.0,
            early_gain_db: -2.0,
            late_gain_db: 2.0,
            stereo_width_pct: 130.0,
            high_cut_hz: 11_500.0,
            low_cut_hz: 50.0,
            amp_envelope: build_decay_envelope(0.84, 0.08, 0.08),
            filter_envelope: build_filter_envelope(0.50, 0.2),
        },
        room: AcousticRoomSpec {
            length_m: 68.0,
            width_m: 28.0,
            height_m: 33.0,
            source_pos_m: [14.0, 14.0, 3.5],
            listener_pos_m: [42.0, 14.0, 1.7],
            listener_ear_spacing_m: 0.19,
            walls: [
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::concrete(),
            ],
            air_absorption_scale: 1.15,
            diffusion_pct: 92.0,
            seed: 0x4E4F_5452_4544_0007,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.18,
            mod_depth_cents: 4.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -28.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 420.0,
            dry_wet_pct: 42.0,
        },
    }
}

fn gothic_stone_abbey_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "gothic_stone_abbey".to_string(),
        name_zh: "哥特石砌修道院".to_string(),
        category_zh: "教堂与宏大石砌空间".to_string(),
        description_zh: "纵深狭长的中世纪修道院中殿，高频衰减自然柔和，带来深邃空灵的历史空间感。"
            .to_string(),
        kind: SpacePresetKind::Cathedral,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 38.0,
            time_stretch_ratio: 1.1,
            reverse: false,
            early_late_split_ms: 105.0,
            early_gain_db: -1.0,
            late_gain_db: 1.2,
            stereo_width_pct: 122.0,
            high_cut_hz: 10_800.0,
            low_cut_hz: 60.0,
            amp_envelope: build_decay_envelope(0.80, 0.07, 0.1),
            filter_envelope: build_filter_envelope(0.54, 0.18),
        },
        room: AcousticRoomSpec {
            length_m: 52.0,
            width_m: 18.0,
            height_m: 24.0,
            source_pos_m: [10.0, 9.0, 2.5],
            listener_pos_m: [32.0, 9.0, 1.6],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
            ],
            air_absorption_scale: 1.1,
            diffusion_pct: 89.0,
            seed: 0x4142_4245_5900_0008,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.22,
            mod_depth_cents: 3.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -26.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 380.0,
            dry_wet_pct: 38.0,
        },
    }
}

fn marble_memorial_rotunda_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "marble_memorial_rotunda".to_string(),
        name_zh: "大理石穹顶纪念堂".to_string(),
        category_zh: "教堂与宏大石砌空间".to_string(),
        description_zh: "明亮高反射的大理石穹顶空间，具备鲜明的高频空气感与宽阔立体声扩散。"
            .to_string(),
        kind: SpacePresetKind::Cathedral,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 34.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 95.0,
            early_gain_db: 0.5,
            late_gain_db: 0.8,
            stereo_width_pct: 126.0,
            high_cut_hz: 16_800.0,
            low_cut_hz: 75.0,
            amp_envelope: build_decay_envelope(0.78, 0.06, 0.12),
            filter_envelope: build_filter_envelope(0.74, 0.08),
        },
        room: AcousticRoomSpec {
            length_m: 34.0,
            width_m: 34.0,
            height_m: 26.0,
            source_pos_m: [11.0, 17.0, 2.0],
            listener_pos_m: [23.0, 17.0, 1.6],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::concrete(),
            ],
            air_absorption_scale: 0.9,
            diffusion_pct: 86.0,
            seed: 0x4D41_5242_4C45_0009,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.25,
            mod_depth_cents: 2.8,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 320.0,
            dry_wet_pct: 36.0,
        },
    }
}

fn wood_control_room_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "wood_control_room".to_string(),
        name_zh: "录音棚木质控制室".to_string(),
        category_zh: "录音棚与实录空间".to_string(),
        description_zh:
            "经过精密吸声与木质扩散处理的专业控制室，短促干净，适合为干声增加自然临场感。"
                .to_string(),
        kind: SpacePresetKind::StudioBooth,
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams {
            pre_delay_ms: 4.5,
            time_stretch_ratio: 0.75,
            reverse: false,
            early_late_split_ms: 28.0,
            early_gain_db: 2.5,
            late_gain_db: -4.0,
            stereo_width_pct: 92.0,
            high_cut_hz: 14_500.0,
            low_cut_hz: 90.0,
            amp_envelope: build_decay_envelope(0.42, 0.02, 0.35),
            filter_envelope: build_filter_envelope(0.72, 0.12),
        },
        room: AcousticRoomSpec {
            length_m: 7.8,
            width_m: 6.2,
            height_m: 3.6,
            source_pos_m: [2.2, 3.1, 1.4],
            listener_pos_m: [4.8, 3.1, 1.3],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::acoustic_foam(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::acoustic_foam(),
                SurfaceAbsorption6Band::carpet_floor(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 62.0,
            seed: 0x5354_5544_494F_000A,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.0,
            mod_depth_cents: 0.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -20.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 140.0,
            dry_wet_pct: 16.0,
        },
    }
}

fn vocal_isolation_booth_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "vocal_isolation_booth".to_string(),
        name_zh: "人声贴耳隔音间".to_string(),
        category_zh: "录音棚与实录空间".to_string(),
        description_zh: "极短混响时间的紧密贴耳人声空间，适合对白、播客与现代流行干声润色。"
            .to_string(),
        kind: SpacePresetKind::StudioBooth,
        topology: IrChannelTopology::Mono,
        sculpt: IrSculptParams {
            pre_delay_ms: 2.0,
            time_stretch_ratio: 0.6,
            reverse: false,
            early_late_split_ms: 18.0,
            early_gain_db: 1.5,
            late_gain_db: -8.0,
            stereo_width_pct: 60.0,
            high_cut_hz: 12_500.0,
            low_cut_hz: 110.0,
            amp_envelope: build_decay_envelope(0.30, 0.01, 0.45),
            filter_envelope: build_filter_envelope(0.64, 0.15),
        },
        room: AcousticRoomSpec {
            length_m: 3.2,
            width_m: 2.6,
            height_m: 2.7,
            source_pos_m: [1.1, 1.3, 1.55],
            listener_pos_m: [2.0, 1.3, 1.55],
            listener_ear_spacing_m: 0.17,
            walls: [
                SurfaceAbsorption6Band::acoustic_foam(),
                SurfaceAbsorption6Band::acoustic_foam(),
                SurfaceAbsorption6Band::velvet_curtain(),
                SurfaceAbsorption6Band::velvet_curtain(),
                SurfaceAbsorption6Band::acoustic_foam(),
                SurfaceAbsorption6Band::carpet_floor(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 48.0,
            seed: 0x564F_4341_4C42_000B,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.0,
            mod_depth_cents: 0.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -18.0,
            ducking_depth_db: 2.0,
            ducking_release_ms: 120.0,
            dry_wet_pct: 12.0,
        },
    }
}

fn live_drum_tracking_room_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "live_drum_tracking_room".to_string(),
        name_zh: "经典鼓组实录大厅".to_string(),
        category_zh: "录音棚与实录空间".to_string(),
        description_zh:
            "充满爆发力的中型实录拾音厅，中低频扎实有力，为军鼓与原声鼓组注入真实冲击力。"
                .to_string(),
        kind: SpacePresetKind::StudioBooth,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 8.0,
            time_stretch_ratio: 0.9,
            reverse: false,
            early_late_split_ms: 40.0,
            early_gain_db: 3.0,
            late_gain_db: 0.0,
            stereo_width_pct: 115.0,
            high_cut_hz: 15_000.0,
            low_cut_hz: 60.0,
            amp_envelope: build_decay_envelope(0.58, 0.02, 0.28),
            filter_envelope: build_filter_envelope(0.76, 0.08),
        },
        room: AcousticRoomSpec {
            length_m: 15.0,
            width_m: 11.5,
            height_m: 6.4,
            source_pos_m: [4.5, 5.75, 1.4],
            listener_pos_m: [10.2, 5.75, 1.8],
            listener_ear_spacing_m: 0.22,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::concrete(),
                SurfaceAbsorption6Band::stage_timber(),
                SurfaceAbsorption6Band::stage_timber(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 74.0,
            seed: 0x4452_554D_524D_000C,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.15,
            mod_depth_cents: 1.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -18.0,
            ducking_depth_db: 3.0,
            ducking_release_ms: 150.0,
            dry_wet_pct: 22.0,
        },
    }
}

fn emt140_classic_plate_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "emt140_classic_plate".to_string(),
        name_zh: "经典 EMT 140 钢板混响".to_string(),
        category_zh: "经典硬件板式与弹簧".to_string(),
        description_zh: "复刻传奇机械钢板混响的瞬间高密度起振与丝滑高频光泽，流行人声与军鼓首选。"
            .to_string(),
        kind: SpacePresetKind::VintagePlate,
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams {
            pre_delay_ms: 18.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 35.0,
            early_gain_db: 1.0,
            late_gain_db: 1.5,
            stereo_width_pct: 125.0,
            high_cut_hz: 16_000.0,
            low_cut_hz: 120.0,
            amp_envelope: build_decay_envelope(0.74, 0.04, 0.14),
            filter_envelope: build_filter_envelope(0.80, 0.06),
        },
        room: AcousticRoomSpec {
            length_m: 14.0,
            width_m: 10.0,
            height_m: 6.0,
            source_pos_m: [3.5, 5.0, 3.0],
            listener_pos_m: [10.5, 5.0, 3.0],
            listener_ear_spacing_m: 0.25,
            walls: [
                SurfaceAbsorption6Band::new([0.08, 0.07, 0.06, 0.05, 0.06, 0.08]),
                SurfaceAbsorption6Band::new([0.08, 0.07, 0.06, 0.05, 0.06, 0.08]),
                SurfaceAbsorption6Band::new([0.07, 0.06, 0.05, 0.05, 0.06, 0.09]),
                SurfaceAbsorption6Band::new([0.07, 0.06, 0.05, 0.05, 0.06, 0.09]),
                SurfaceAbsorption6Band::new([0.09, 0.08, 0.06, 0.05, 0.07, 0.10]),
                SurfaceAbsorption6Band::new([0.09, 0.08, 0.06, 0.05, 0.07, 0.10]),
            ],
            air_absorption_scale: 0.75,
            diffusion_pct: 96.0,
            seed: 0x454D_5431_3430_000D,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.65,
            mod_depth_cents: 4.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -22.0,
            ducking_depth_db: 2.5,
            ducking_release_ms: 190.0,
            dry_wet_pct: 28.0,
        },
    }
}

fn gold_foil_vocal_plate_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "gold_foil_vocal_plate".to_string(),
        name_zh: "金箔温润人声板式混响".to_string(),
        category_zh: "经典硬件板式与弹簧".to_string(),
        description_zh:
            "细腻丝滑的金箔板式混响，自带柔和人声闪避控制，让主唱贴面清晰又不失空气感。".to_string(),
        kind: SpacePresetKind::VintagePlate,
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams {
            pre_delay_ms: 32.0,
            time_stretch_ratio: 0.92,
            reverse: false,
            early_late_split_ms: 42.0,
            early_gain_db: 0.0,
            late_gain_db: 1.0,
            stereo_width_pct: 118.0,
            high_cut_hz: 13_500.0,
            low_cut_hz: 150.0,
            amp_envelope: build_decay_envelope(0.70, 0.04, 0.16),
            filter_envelope: build_filter_envelope(0.72, 0.1),
        },
        room: AcousticRoomSpec {
            length_m: 12.5,
            width_m: 9.2,
            height_m: 5.5,
            source_pos_m: [3.2, 4.6, 2.7],
            listener_pos_m: [9.3, 4.6, 2.7],
            listener_ear_spacing_m: 0.24,
            walls: [
                SurfaceAbsorption6Band::new([0.10, 0.08, 0.07, 0.06, 0.08, 0.12]),
                SurfaceAbsorption6Band::new([0.10, 0.08, 0.07, 0.06, 0.08, 0.12]),
                SurfaceAbsorption6Band::new([0.09, 0.08, 0.06, 0.06, 0.08, 0.12]),
                SurfaceAbsorption6Band::new([0.09, 0.08, 0.06, 0.06, 0.08, 0.12]),
                SurfaceAbsorption6Band::new([0.11, 0.09, 0.07, 0.07, 0.09, 0.14]),
                SurfaceAbsorption6Band::new([0.11, 0.09, 0.07, 0.07, 0.09, 0.14]),
            ],
            air_absorption_scale: 0.85,
            diffusion_pct: 94.0,
            seed: 0x474F_4C44_504C_000E,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.52,
            mod_depth_cents: 5.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -20.0,
            ducking_depth_db: 5.5,
            ducking_release_ms: 210.0,
            dry_wet_pct: 25.0,
        },
    }
}

fn vintage_guitar_spring_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "vintage_guitar_spring".to_string(),
        name_zh: "复古吉他音箱弹簧混响".to_string(),
        category_zh: "经典硬件板式与弹簧".to_string(),
        description_zh:
            "经典电子管吉他音箱内置金属弹簧混响，具备鲜明的瞬态弹跳感与复古冲浪摇滚韵味。"
                .to_string(),
        kind: SpacePresetKind::SpringTank,
        topology: IrChannelTopology::Mono,
        sculpt: IrSculptParams {
            pre_delay_ms: 6.0,
            time_stretch_ratio: 0.88,
            reverse: false,
            early_late_split_ms: 30.0,
            early_gain_db: 2.0,
            late_gain_db: 0.5,
            stereo_width_pct: 70.0,
            high_cut_hz: 7_800.0,
            low_cut_hz: 160.0,
            amp_envelope: build_decay_envelope(0.62, 0.03, 0.24),
            filter_envelope: build_filter_envelope(0.58, 0.18),
        },
        room: AcousticRoomSpec {
            length_m: 9.0,
            width_m: 5.0,
            height_m: 4.0,
            source_pos_m: [1.5, 2.5, 2.0],
            listener_pos_m: [7.5, 2.5, 2.0],
            listener_ear_spacing_m: 0.12,
            walls: [
                SurfaceAbsorption6Band::new([0.14, 0.10, 0.08, 0.09, 0.16, 0.28]),
                SurfaceAbsorption6Band::new([0.14, 0.10, 0.08, 0.09, 0.16, 0.28]),
                SurfaceAbsorption6Band::new([0.12, 0.09, 0.07, 0.08, 0.15, 0.26]),
                SurfaceAbsorption6Band::new([0.12, 0.09, 0.07, 0.08, 0.15, 0.26]),
                SurfaceAbsorption6Band::new([0.15, 0.11, 0.09, 0.10, 0.18, 0.30]),
                SurfaceAbsorption6Band::new([0.15, 0.11, 0.09, 0.10, 0.18, 0.30]),
            ],
            air_absorption_scale: 1.2,
            diffusion_pct: 54.0,
            seed: 0x5350_5249_4E47_000F,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 1.2,
            mod_depth_cents: 6.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -22.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 160.0,
            dry_wet_pct: 30.0,
        },
    }
}

fn dub_triple_spring_tank_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "dub_triple_spring_tank".to_string(),
        name_zh: "雷鬼三簧深沉混响箱".to_string(),
        category_zh: "经典硬件板式与弹簧".to_string(),
        description_zh:
            "三根长弹簧并行谐振的暗色弹簧箱，中低频共鸣丰沛，适合 Dub 军鼓、合成器与实验音色。"
                .to_string(),
        kind: SpacePresetKind::SpringTank,
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams {
            pre_delay_ms: 12.0,
            time_stretch_ratio: 1.15,
            reverse: false,
            early_late_split_ms: 45.0,
            early_gain_db: 1.5,
            late_gain_db: 2.0,
            stereo_width_pct: 105.0,
            high_cut_hz: 6_200.0,
            low_cut_hz: 130.0,
            amp_envelope: build_decay_envelope(0.72, 0.05, 0.18),
            filter_envelope: build_filter_envelope(0.48, 0.22),
        },
        room: AcousticRoomSpec {
            length_m: 11.0,
            width_m: 6.5,
            height_m: 4.5,
            source_pos_m: [1.8, 3.25, 2.2],
            listener_pos_m: [9.2, 3.25, 2.2],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::new([0.11, 0.08, 0.06, 0.08, 0.18, 0.34]),
                SurfaceAbsorption6Band::new([0.11, 0.08, 0.06, 0.08, 0.18, 0.34]),
                SurfaceAbsorption6Band::new([0.10, 0.07, 0.06, 0.08, 0.17, 0.32]),
                SurfaceAbsorption6Band::new([0.10, 0.07, 0.06, 0.08, 0.17, 0.32]),
                SurfaceAbsorption6Band::new([0.12, 0.09, 0.07, 0.09, 0.19, 0.35]),
                SurfaceAbsorption6Band::new([0.12, 0.09, 0.07, 0.09, 0.19, 0.35]),
            ],
            air_absorption_scale: 1.3,
            diffusion_pct: 60.0,
            seed: 0x4455_4253_5052_0010,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.95,
            mod_depth_cents: 8.5,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 1.5,
            ducking_release_ms: 240.0,
            dry_wet_pct: 36.0,
        },
    }
}

fn ethereal_shimmer_sanctuary_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "ethereal_shimmer_sanctuary".to_string(),
        name_zh: "空灵微光圣殿".to_string(),
        category_zh: "氛围创意与电影空间".to_string(),
        description_zh:
            "融合高八度微移频微光与缓慢调制尾音的宏大声场，适合氛围铺底、吉他音墙与配乐铺垫。"
                .to_string(),
        kind: SpacePresetKind::Cathedral,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 55.0,
            time_stretch_ratio: 1.45,
            reverse: false,
            early_late_split_ms: 140.0,
            early_gain_db: -3.5,
            late_gain_db: 3.0,
            stereo_width_pct: 145.0,
            high_cut_hz: 15_000.0,
            low_cut_hz: 100.0,
            amp_envelope: build_decay_envelope(0.88, 0.10, 0.05),
            filter_envelope: build_filter_envelope(0.78, 0.05),
        },
        room: AcousticRoomSpec {
            length_m: 62.0,
            width_m: 30.0,
            height_m: 28.0,
            source_pos_m: [14.0, 15.0, 3.0],
            listener_pos_m: [40.0, 15.0, 2.0],
            listener_ear_spacing_m: 0.22,
            walls: [
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::stone_vault(),
                SurfaceAbsorption6Band::concrete(),
            ],
            air_absorption_scale: 0.8,
            diffusion_pct: 96.0,
            seed: 0x5348_494D_4D45_0011,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.42,
            mod_depth_cents: 12.0,
            shimmer_mix_pct: 38.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 4.0,
            ducking_release_ms: 480.0,
            dry_wet_pct: 52.0,
        },
    }
}

fn cinema_scoring_stage_preset() -> ConvolutionReverbPreset {
    ConvolutionReverbPreset {
        id: "cinema_scoring_stage".to_string(),
        name_zh: "电影配乐大型交响录音棚".to_string(),
        category_zh: "氛围创意与电影空间".to_string(),
        description_zh:
            "好莱坞级电影配乐录棚空间，兼顾史诗级声场纵深与高瞬态清晰度，适合影视管弦与预告片混音。"
                .to_string(),
        kind: SpacePresetKind::ConcertHall,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams {
            pre_delay_ms: 19.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 68.0,
            early_gain_db: 1.2,
            late_gain_db: 0.4,
            stereo_width_pct: 118.0,
            high_cut_hz: 16_200.0,
            low_cut_hz: 58.0,
            amp_envelope: build_decay_envelope(0.68, 0.04, 0.16),
            filter_envelope: build_filter_envelope(0.70, 0.1),
        },
        room: AcousticRoomSpec {
            length_m: 32.0,
            width_m: 22.0,
            height_m: 12.5,
            source_pos_m: [8.5, 11.0, 2.0],
            listener_pos_m: [19.5, 11.0, 2.2],
            listener_ear_spacing_m: 0.20,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::velvet_curtain(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster(),
                SurfaceAbsorption6Band::stage_timber(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 85.0,
            seed: 0x5343_4F52_494E_0012,
        },
        modulation: ReverbSendModParams {
            mod_rate_hz: 0.26,
            mod_depth_cents: 2.2,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -25.0,
            ducking_depth_db: 1.5,
            ducking_release_ms: 260.0,
            dry_wet_pct: 29.0,
        },
    }
}

impl ConvolutionReverbProjectState {
    #[must_use]
    pub fn default_concert_hall() -> Self {
        let preset = vienna_golden_hall_preset();
        Self {
            schema_version: CONVOLUTION_REVERB_SCHEMA_VERSION,
            active_preset_id: preset.id,
            topology: preset.topology,
            sculpt: preset.sculpt,
            room: preset.room,
            modulation: preset.modulation,
            custom_presets: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn builtin_library() -> Vec<ConvolutionReverbPreset> {
        vec![
            vienna_golden_hall_preset(),
            amsterdam_concertgebouw_preset(),
            boston_symphony_hall_preset(),
            berlin_chamber_hall_preset(),
            chinese_ancient_stage_preset(),
            jiangnan_garden_pavilion_preset(),
            notre_dame_cathedral_preset(),
            gothic_stone_abbey_preset(),
            marble_memorial_rotunda_preset(),
            wood_control_room_preset(),
            vocal_isolation_booth_preset(),
            live_drum_tracking_room_preset(),
            emt140_classic_plate_preset(),
            gold_foil_vocal_plate_preset(),
            vintage_guitar_spring_preset(),
            dub_triple_spring_tank_preset(),
            ethereal_shimmer_sanctuary_preset(),
            cinema_scoring_stage_preset(),
        ]
    }

    pub fn apply_preset(&mut self, preset: &ConvolutionReverbPreset) {
        self.active_preset_id = preset.id.clone();
        self.topology = preset.topology;
        self.sculpt = preset.sculpt.clone();
        self.room = preset.room.clone();
        self.modulation = preset.modulation.clone();
    }

    pub fn apply_preset_by_id(&mut self, preset_id: &str) -> Result<(), ConvolutionReverbError> {
        if let Some(custom) = self.custom_presets.get(preset_id).cloned() {
            self.apply_preset(&custom);
            return Ok(());
        }
        if let Some(builtin) = Self::builtin_library()
            .into_iter()
            .find(|preset| preset.id == preset_id)
        {
            self.apply_preset(&builtin);
            return Ok(());
        }
        Err(ConvolutionReverbError::PresetNotFound {
            preset_id: preset_id.to_string(),
        })
    }
}
