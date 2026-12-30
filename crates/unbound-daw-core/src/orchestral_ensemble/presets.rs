use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::catalog::{InstrumentFamily, find_instrument_spec};
use super::layout::{SeatingLayoutStyle, default_stage_position};
use super::state::SectionSlot;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrchestralTemplatePreset {
    pub preset_id: String,
    pub name_zh: String,
    pub description_zh: String,
    pub layout_style: SeatingLayoutStyle,
    pub sections: Vec<SectionSlot>,
}

impl OrchestralTemplatePreset {
    pub fn total_players(&self) -> u32 {
        self.sections
            .iter()
            .map(|slot| u32::from(slot.players))
            .sum()
    }

    pub fn players_by_family(&self) -> BTreeMap<InstrumentFamily, u32> {
        let mut counts = BTreeMap::new();
        for slot in &self.sections {
            *counts.entry(slot.family).or_insert(0) += u32::from(slot.players);
        }
        counts
    }
}

fn slot_from_catalog(
    section_id: &str,
    instrument_id: &str,
    players: u8,
    desks: u8,
    layout: SeatingLayoutStyle,
) -> SectionSlot {
    let (label_zh, family) = match find_instrument_spec(instrument_id) {
        Some(spec) => (spec.display_name_zh.clone(), spec.family),
        None => (instrument_id.to_owned(), InstrumentFamily::Strings),
    };
    let (stage_x_meters, stage_y_meters) = default_stage_position(instrument_id, layout);
    SectionSlot {
        section_id: section_id.to_owned(),
        instrument_id: instrument_id.to_owned(),
        label_zh,
        family,
        players,
        desks,
        stage_x_meters,
        stage_y_meters,
        bound_track_id: None,
    }
}

fn classical_double_winds_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::American;
    OrchestralTemplatePreset {
        preset_id: "classical_double_winds".to_owned(),
        name_zh: "古典双管交响编制".to_owned(),
        description_zh: "古典时期均衡交响编制，包含标准弦乐五部、双管木管、圆号与小号及定音鼓。"
            .to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_violin_1", "violin_1", 10, 5, layout),
            slot_from_catalog("sec_violin_2", "violin_2", 8, 4, layout),
            slot_from_catalog("sec_viola", "viola", 6, 3, layout),
            slot_from_catalog("sec_cello", "cello", 6, 3, layout),
            slot_from_catalog("sec_contrabass", "contrabass", 4, 2, layout),
            slot_from_catalog("sec_flute", "flute", 2, 2, layout),
            slot_from_catalog("sec_oboe", "oboe", 2, 2, layout),
            slot_from_catalog("sec_clarinet_bb", "clarinet_bb", 2, 2, layout),
            slot_from_catalog("sec_bassoon", "bassoon", 2, 2, layout),
            slot_from_catalog("sec_french_horn_f", "french_horn_f", 2, 2, layout),
            slot_from_catalog("sec_trumpet_bb", "trumpet_bb", 2, 2, layout),
            slot_from_catalog("sec_timpani", "timpani", 1, 1, layout),
        ],
    }
}

fn romantic_triple_winds_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::American;
    OrchestralTemplatePreset {
        preset_id: "romantic_triple_winds".to_owned(),
        name_zh: "浪漫派三管大交响编制".to_owned(),
        description_zh:
            "浪漫派大型音乐厅编制，配备扩编弦乐、三管木管色彩声部、完整铜管与交响打击乐。"
                .to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_violin_1", "violin_1", 14, 7, layout),
            slot_from_catalog("sec_violin_2", "violin_2", 12, 6, layout),
            slot_from_catalog("sec_viola", "viola", 10, 5, layout),
            slot_from_catalog("sec_cello", "cello", 8, 4, layout),
            slot_from_catalog("sec_contrabass", "contrabass", 6, 3, layout),
            slot_from_catalog("sec_harp", "harp", 1, 1, layout),
            slot_from_catalog("sec_piccolo", "piccolo", 1, 1, layout),
            slot_from_catalog("sec_flute", "flute", 2, 2, layout),
            slot_from_catalog("sec_oboe", "oboe", 2, 2, layout),
            slot_from_catalog("sec_english_horn", "english_horn", 1, 1, layout),
            slot_from_catalog("sec_clarinet_bb", "clarinet_bb", 2, 2, layout),
            slot_from_catalog("sec_bass_clarinet", "bass_clarinet", 1, 1, layout),
            slot_from_catalog("sec_bassoon", "bassoon", 2, 2, layout),
            slot_from_catalog("sec_contrabassoon", "contrabassoon", 1, 1, layout),
            slot_from_catalog("sec_french_horn_f", "french_horn_f", 4, 4, layout),
            slot_from_catalog("sec_trumpet_bb", "trumpet_bb", 3, 3, layout),
            slot_from_catalog("sec_tenor_trombone", "tenor_trombone", 2, 2, layout),
            slot_from_catalog("sec_bass_trombone", "bass_trombone", 1, 1, layout),
            slot_from_catalog("sec_tuba", "tuba", 1, 1, layout),
            slot_from_catalog("sec_timpani", "timpani", 1, 1, layout),
            slot_from_catalog("sec_gran_cassa", "gran_cassa", 1, 1, layout),
            slot_from_catalog("sec_snare_drum", "snare_drum", 1, 1, layout),
            slot_from_catalog("sec_cymbals", "cymbals", 1, 1, layout),
        ],
    }
}

fn hollywood_epic_scoring_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::American;
    OrchestralTemplatePreset {
        preset_id: "hollywood_epic_scoring".to_owned(),
        name_zh: "好莱坞史诗影视管弦编制".to_owned(),
        description_zh:
            "电影配乐大编制阵容，强化大弦乐群、六圆号重型铜管与完整史诗打击乐及竖琴钢片琴。"
                .to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_violin_1", "violin_1", 16, 8, layout),
            slot_from_catalog("sec_violin_2", "violin_2", 14, 7, layout),
            slot_from_catalog("sec_viola", "viola", 12, 6, layout),
            slot_from_catalog("sec_cello", "cello", 10, 5, layout),
            slot_from_catalog("sec_contrabass", "contrabass", 8, 4, layout),
            slot_from_catalog("sec_harp", "harp", 2, 2, layout),
            slot_from_catalog("sec_piccolo", "piccolo", 1, 1, layout),
            slot_from_catalog("sec_flute", "flute", 3, 3, layout),
            slot_from_catalog("sec_oboe", "oboe", 2, 2, layout),
            slot_from_catalog("sec_english_horn", "english_horn", 1, 1, layout),
            slot_from_catalog("sec_clarinet_bb", "clarinet_bb", 3, 3, layout),
            slot_from_catalog("sec_bass_clarinet", "bass_clarinet", 1, 1, layout),
            slot_from_catalog("sec_bassoon", "bassoon", 2, 2, layout),
            slot_from_catalog("sec_contrabassoon", "contrabassoon", 1, 1, layout),
            slot_from_catalog("sec_french_horn_f", "french_horn_f", 6, 6, layout),
            slot_from_catalog("sec_trumpet_bb", "trumpet_bb", 4, 4, layout),
            slot_from_catalog("sec_tenor_trombone", "tenor_trombone", 3, 3, layout),
            slot_from_catalog("sec_bass_trombone", "bass_trombone", 1, 1, layout),
            slot_from_catalog("sec_tuba", "tuba", 2, 2, layout),
            slot_from_catalog("sec_timpani", "timpani", 1, 1, layout),
            slot_from_catalog("sec_gran_cassa", "gran_cassa", 1, 1, layout),
            slot_from_catalog("sec_snare_drum", "snare_drum", 1, 1, layout),
            slot_from_catalog("sec_cymbals", "cymbals", 1, 1, layout),
            slot_from_catalog("sec_tam_tam", "tam_tam", 1, 1, layout),
            slot_from_catalog("sec_tubular_bells", "tubular_bells", 1, 1, layout),
            slot_from_catalog("sec_celesta", "celesta", 1, 1, layout),
        ],
    }
}

fn chamber_strings_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::German;
    OrchestralTemplatePreset {
        preset_id: "chamber_strings".to_owned(),
        name_zh: "室内乐弦乐团编制".to_owned(),
        description_zh:
            "精致透明的室内乐弦乐编制，搭配双簧管与巴松独奏声部，适合巴洛克与室内作品。".to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_violin_1", "violin_1", 6, 3, layout),
            slot_from_catalog("sec_violin_2", "violin_2", 5, 3, layout),
            slot_from_catalog("sec_viola", "viola", 4, 2, layout),
            slot_from_catalog("sec_cello", "cello", 4, 2, layout),
            slot_from_catalog("sec_contrabass", "contrabass", 2, 1, layout),
            slot_from_catalog("sec_oboe", "oboe", 1, 1, layout),
            slot_from_catalog("sec_bassoon", "bassoon", 1, 1, layout),
        ],
    }
}

fn modern_epic_brass_percussion_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::American;
    OrchestralTemplatePreset {
        preset_id: "modern_epic_brass_percussion".to_owned(),
        name_zh: "现代铜管与打击乐史诗合奏".to_owned(),
        description_zh: "高张力预告片与现代交响铜管打击乐合奏，突出低频冲击力与齐奏厚度。"
            .to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_french_horn_f", "french_horn_f", 6, 6, layout),
            slot_from_catalog("sec_trumpet_bb", "trumpet_bb", 4, 4, layout),
            slot_from_catalog("sec_tenor_trombone", "tenor_trombone", 3, 3, layout),
            slot_from_catalog("sec_bass_trombone", "bass_trombone", 1, 1, layout),
            slot_from_catalog("sec_tuba", "tuba", 2, 2, layout),
            slot_from_catalog("sec_timpani", "timpani", 2, 2, layout),
            slot_from_catalog("sec_gran_cassa", "gran_cassa", 2, 2, layout),
            slot_from_catalog("sec_snare_drum", "snare_drum", 2, 2, layout),
            slot_from_catalog("sec_cymbals", "cymbals", 2, 2, layout),
            slot_from_catalog("sec_tam_tam", "tam_tam", 2, 2, layout),
            slot_from_catalog("sec_tubular_bells", "tubular_bells", 1, 1, layout),
        ],
    }
}

fn woodwind_quintet_chamber_preset() -> OrchestralTemplatePreset {
    let layout = SeatingLayoutStyle::German;
    OrchestralTemplatePreset {
        preset_id: "woodwind_quintet_chamber".to_owned(),
        name_zh: "木管五重奏与轻型室内管弦".to_owned(),
        description_zh:
            "以经典木管五重奏为核心，辅以轻盈弦乐伴奏群，兼顾色彩细腻度与室内厅堂质感。".to_owned(),
        layout_style: layout,
        sections: vec![
            slot_from_catalog("sec_flute", "flute", 1, 1, layout),
            slot_from_catalog("sec_oboe", "oboe", 1, 1, layout),
            slot_from_catalog("sec_clarinet_bb", "clarinet_bb", 1, 1, layout),
            slot_from_catalog("sec_bassoon", "bassoon", 1, 1, layout),
            slot_from_catalog("sec_french_horn_f", "french_horn_f", 1, 1, layout),
            slot_from_catalog("sec_violin_1", "violin_1", 6, 3, layout),
            slot_from_catalog("sec_violin_2", "violin_2", 4, 2, layout),
            slot_from_catalog("sec_viola", "viola", 4, 2, layout),
            slot_from_catalog("sec_cello", "cello", 3, 2, layout),
            slot_from_catalog("sec_contrabass", "contrabass", 2, 1, layout),
        ],
    }
}

pub fn builtin_orchestral_presets() -> Vec<OrchestralTemplatePreset> {
    vec![
        classical_double_winds_preset(),
        romantic_triple_winds_preset(),
        hollywood_epic_scoring_preset(),
        chamber_strings_preset(),
        modern_epic_brass_percussion_preset(),
        woodwind_quintet_chamber_preset(),
    ]
}

pub fn find_orchestral_preset(preset_id: &str) -> Option<OrchestralTemplatePreset> {
    builtin_orchestral_presets()
        .into_iter()
        .find(|preset| preset.preset_id == preset_id)
}
