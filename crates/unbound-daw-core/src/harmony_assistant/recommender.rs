use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::midi_fx::PitchClass;

use super::notation::format_roman_numeral;
use super::types::{
    CHORD_PAD_COUNT, ChordPadBank, ChordPadSlot, ChordQuality, HarmonicFunction, HarmonyChord,
    KeyMode, KeySignature, VoiceLeadingConfig,
};
use super::voice_leading::solve_voice_leading;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSuggestion {
    pub chord: HarmonyChord,
    pub function: HarmonicFunction,
    pub roman_numeral: String,
    pub zh_reason: String,
    pub voice_leading_cost: u32,
}

pub fn suggest_next_chords(
    key: KeySignature,
    prev_chord: Option<&HarmonyChord>,
    prev_voicing: Option<&[u8]>,
    vl_config: &VoiceLeadingConfig,
) -> Vec<ChordSuggestion> {
    let reference_voicing = match prev_voicing {
        Some(v) if !v.is_empty() => v.to_vec(),
        _ => prev_chord
            .map(|c| solve_voice_leading(&[], c, vl_config).voicing)
            .unwrap_or_default(),
    };

    let prev_degree = prev_chord.and_then(|c| degree_index_in_key(c.root, key));
    let mut dedup: BTreeMap<HarmonyChord, ChordSuggestion> = BTreeMap::new();

    for (chord, function, reason) in build_diatonic_candidates(key, prev_degree) {
        insert_candidate(
            &mut dedup,
            key,
            chord,
            function,
            reason,
            &reference_voicing,
            vl_config,
        );
    }

    for (chord, reason) in build_borrowed_candidates(key) {
        insert_candidate(
            &mut dedup,
            key,
            chord,
            HarmonicFunction::Borrowed,
            reason,
            &reference_voicing,
            vl_config,
        );
    }

    for (chord, reason) in build_secondary_dominant_candidates(key) {
        insert_candidate(
            &mut dedup,
            key,
            chord,
            HarmonicFunction::SecondaryDominant,
            reason,
            &reference_voicing,
            vl_config,
        );
    }

    let mut suggestions: Vec<ChordSuggestion> = dedup.into_values().collect();
    suggestions.sort_by(|a, b| {
        function_sort_rank(a.function, prev_degree)
            .cmp(&function_sort_rank(b.function, prev_degree))
            .then_with(|| a.voice_leading_cost.cmp(&b.voice_leading_cost))
            .then_with(|| a.chord.cmp(&b.chord))
    });
    suggestions
}

pub fn default_pad_bank_for_key(key: KeySignature) -> ChordPadBank {
    let specs = build_default_pad_specs(key);
    let slots = std::array::from_fn(|idx| {
        let (chord, function) = specs[idx].clone();
        ChordPadSlot::new(idx as u8, chord, function)
    });
    ChordPadBank { slots }
}

fn insert_candidate(
    dedup: &mut BTreeMap<HarmonyChord, ChordSuggestion>,
    key: KeySignature,
    chord: HarmonyChord,
    function: HarmonicFunction,
    zh_reason: &'static str,
    reference_voicing: &[u8],
    vl_config: &VoiceLeadingConfig,
) {
    if dedup.contains_key(&chord) {
        return;
    }
    let solved = solve_voice_leading(reference_voicing, &chord, vl_config);
    let roman_numeral = format_roman_numeral(&chord, key);
    dedup.insert(
        chord.clone(),
        ChordSuggestion {
            chord,
            function,
            roman_numeral,
            zh_reason: zh_reason.to_string(),
            voice_leading_cost: solved.total_semitone_distance,
        },
    );
}

fn degree_index_in_key(root: PitchClass, key: KeySignature) -> Option<usize> {
    let interval = (root.semitone() + 12 - key.tonic.semitone()) % 12;
    key.mode
        .scale_intervals()
        .iter()
        .position(|&step| step == interval)
}

fn degree_pc(key: KeySignature, semitone_offset: u8) -> PitchClass {
    PitchClass::from_semitone(key.tonic.semitone().wrapping_add(semitone_offset))
}

fn build_diatonic_candidates(
    key: KeySignature,
    prev_degree: Option<usize>,
) -> Vec<(HarmonyChord, HarmonicFunction, &'static str)> {
    let intervals = key.mode.scale_intervals();
    let qualities = diatonic_triad_qualities(key.mode);
    let seventh_qualities = diatonic_seventh_qualities(key.mode);
    let functions = [
        HarmonicFunction::Tonic,
        HarmonicFunction::Subdominant,
        HarmonicFunction::Tonic,
        HarmonicFunction::Subdominant,
        HarmonicFunction::Dominant,
        HarmonicFunction::Tonic,
        HarmonicFunction::Dominant,
    ];

    let mut list = Vec::with_capacity(14);
    for degree in 0..7 {
        let root = degree_pc(key, intervals[degree]);
        let function = functions[degree];
        let triad = HarmonyChord::new(root, qualities[degree]);
        let reason = diatonic_zh_reason(degree, prev_degree, false);
        list.push((triad, function, reason));

        if matches!(degree, 0 | 1 | 3 | 4 | 5) {
            let seventh = HarmonyChord::new(root, seventh_qualities[degree]);
            let seventh_reason = diatonic_zh_reason(degree, prev_degree, true);
            list.push((seventh, function, seventh_reason));
        }
    }
    list
}

fn build_borrowed_candidates(key: KeySignature) -> Vec<(HarmonyChord, &'static str)> {
    match key.mode {
        KeyMode::Major | KeyMode::Mixolydian => vec![
            (
                HarmonyChord::new(degree_pc(key, 5), ChordQuality::Minor),
                "来自平行小调的下属小和弦，带来柔和忧郁的色彩过渡",
            ),
            (
                HarmonyChord::new(degree_pc(key, 8), ChordQuality::Major),
                "来自平行小调的降六级借用和弦，增强宏大戏剧色彩",
            ),
            (
                HarmonyChord::new(degree_pc(key, 10), ChordQuality::Major),
                "降七级借用和弦，营造流畅明亮的流行律动感",
            ),
            (
                HarmonyChord::new(degree_pc(key, 3), ChordQuality::Major),
                "来自平行小调的降三级借用，拓展宽广的和声空间",
            ),
            (
                HarmonyChord::new(degree_pc(key, 2), ChordQuality::HalfDiminished7),
                "平行小调二级半减七和弦，适合抒情与爵士风格终止前奏",
            ),
        ],
        KeyMode::NaturalMinor | KeyMode::HarmonicMinor | KeyMode::Dorian => vec![
            (
                HarmonyChord::new(degree_pc(key, 5), ChordQuality::Major),
                "借用多利亚明亮大四级和弦，提升乐句开阔感",
            ),
            (
                HarmonyChord::new(degree_pc(key, 0), ChordQuality::Major),
                "借用平行大调主和弦收束，赋予温暖明亮的结束感",
            ),
            (
                HarmonyChord::new(degree_pc(key, 1), ChordQuality::Major),
                "降二级拿坡里色彩和弦，在进入属和弦前制造强烈张力",
            ),
            (
                HarmonyChord::new(degree_pc(key, 7), ChordQuality::Dominant7),
                "借用和声小调属七和弦，显著强化导音向主音的倾向性",
            ),
        ],
    }
}

fn build_secondary_dominant_candidates(key: KeySignature) -> Vec<(HarmonyChord, &'static str)> {
    match key.mode {
        KeyMode::Major => vec![
            (
                HarmonyChord::new(degree_pc(key, 2), ChordQuality::Dominant7),
                "指向属和弦的重属七和弦，显著提升段落推进力",
            ),
            (
                HarmonyChord::new(degree_pc(key, 4), ChordQuality::Dominant7),
                "指向六级小和弦的副属和弦，丰富流行与抒情段落转折",
            ),
            (
                HarmonyChord::new(degree_pc(key, 9), ChordQuality::Dominant7),
                "指向二级小和弦的副属和弦，自然引出经典二五一进行",
            ),
            (
                HarmonyChord::new(degree_pc(key, 0), ChordQuality::Dominant7),
                "指向下属和弦的副属七和弦，为副歌进入积蓄明亮推力",
            ),
        ],
        KeyMode::NaturalMinor | KeyMode::HarmonicMinor => vec![
            (
                HarmonyChord::new(degree_pc(key, 2), ChordQuality::Dominant7),
                "指向属和弦的重属七和弦，强化小调终止前的紧张度",
            ),
            (
                HarmonyChord::new(degree_pc(key, 10), ChordQuality::Dominant7),
                "指向关系大调三级和弦的副属过渡，带来明亮色彩转换",
            ),
            (
                HarmonyChord::new(degree_pc(key, 0), ChordQuality::Dominant7),
                "指向四级小和弦的副属七和弦，深化小调情绪推进",
            ),
        ],
        KeyMode::Dorian | KeyMode::Mixolydian => vec![
            (
                HarmonyChord::new(degree_pc(key, 2), ChordQuality::Dominant7),
                "指向五级和弦的副属七和弦，增强调式段落的律动牵引",
            ),
            (
                HarmonyChord::new(degree_pc(key, 9), ChordQuality::Dominant7),
                "指向二级和弦的副属七和弦，平滑衔接色彩和声变化",
            ),
        ],
    }
}

const fn diatonic_triad_qualities(mode: KeyMode) -> [ChordQuality; 7] {
    match mode {
        KeyMode::Major => [
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Minor,
            ChordQuality::Major,
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Diminished,
        ],
        KeyMode::NaturalMinor => [
            ChordQuality::Minor,
            ChordQuality::Diminished,
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Minor,
            ChordQuality::Major,
            ChordQuality::Major,
        ],
        KeyMode::HarmonicMinor => [
            ChordQuality::Minor,
            ChordQuality::Diminished,
            ChordQuality::Augmented,
            ChordQuality::Minor,
            ChordQuality::Major,
            ChordQuality::Major,
            ChordQuality::Diminished,
        ],
        KeyMode::Dorian => [
            ChordQuality::Minor,
            ChordQuality::Minor,
            ChordQuality::Major,
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Diminished,
            ChordQuality::Major,
        ],
        KeyMode::Mixolydian => [
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Diminished,
            ChordQuality::Major,
            ChordQuality::Minor,
            ChordQuality::Minor,
            ChordQuality::Major,
        ],
    }
}

const fn diatonic_seventh_qualities(mode: KeyMode) -> [ChordQuality; 7] {
    match mode {
        KeyMode::Major => [
            ChordQuality::Major7,
            ChordQuality::Minor7,
            ChordQuality::Minor7,
            ChordQuality::Major7,
            ChordQuality::Dominant7,
            ChordQuality::Minor7,
            ChordQuality::HalfDiminished7,
        ],
        KeyMode::NaturalMinor => [
            ChordQuality::Minor7,
            ChordQuality::HalfDiminished7,
            ChordQuality::Major7,
            ChordQuality::Minor7,
            ChordQuality::Minor7,
            ChordQuality::Major7,
            ChordQuality::Dominant7,
        ],
        KeyMode::HarmonicMinor => [
            ChordQuality::Minor7,
            ChordQuality::HalfDiminished7,
            ChordQuality::Augmented,
            ChordQuality::Minor7,
            ChordQuality::Dominant7,
            ChordQuality::Major7,
            ChordQuality::Diminished,
        ],
        KeyMode::Dorian => [
            ChordQuality::Minor7,
            ChordQuality::Minor7,
            ChordQuality::Major7,
            ChordQuality::Dominant7,
            ChordQuality::Minor7,
            ChordQuality::HalfDiminished7,
            ChordQuality::Major7,
        ],
        KeyMode::Mixolydian => [
            ChordQuality::Dominant7,
            ChordQuality::Minor7,
            ChordQuality::HalfDiminished7,
            ChordQuality::Major7,
            ChordQuality::Minor7,
            ChordQuality::Minor7,
            ChordQuality::Major7,
        ],
    }
}

const fn diatonic_zh_reason(
    degree: usize,
    prev_degree: Option<usize>,
    is_seventh: bool,
) -> &'static str {
    match (prev_degree, degree, is_seventh) {
        (Some(4 | 6), 0, false) => "属到主稳定解决，带来清晰的段落收束感",
        (Some(4 | 6), 0, true) => "属到主柔和解决并保留七音色彩，适合现代流行收尾",
        (Some(1 | 3), 4, false) => "从下属进入属功能，自然积蓄回归主和弦的张力",
        (Some(1 | 3), 4, true) => "接续属七和弦，构成经典的二五一核心推进",
        (Some(4), 5, _) => "阻碍终止转向六级和弦，延展乐句情绪层次",
        (_, 0, false) => "建立稳固的主调中心，适合作为乐句起点或收束",
        (_, 0, true) => "主七和弦兼具稳定感与通透现代色彩",
        (_, 1, false) => "二级下属过渡和弦，平滑承接主和弦并引向属功能",
        (_, 1, true) => "二级小七和弦流畅衔接属七和弦，织体细腻柔和",
        (_, 2, _) => "三级柔和中介和弦，适合作为主功能与下属功能的桥梁",
        (_, 3, false) => "四级下属和弦开阔明朗，推动和声向前展开",
        (_, 3, true) => "四级大七和弦温暖抒情，适合现代流行与城市律动",
        (_, 4, false) => "五级属和弦建立清晰张力，为回归主和弦做好铺垫",
        (_, 4, true) => "五级属七和弦具备强烈导向性，推动乐句精准解决",
        (_, 5, false) => "六级关系和弦带来细腻情感起伏，常用于抒情与流行进行",
        (_, 5, true) => "六级七和弦柔和深沉，自然延展段落氛围",
        _ => "七级导音和弦张力紧凑，适合作为回归主和弦前的短促过渡",
    }
}

const fn function_sort_rank(function: HarmonicFunction, prev_degree: Option<usize>) -> u8 {
    match (prev_degree, function) {
        (Some(4 | 6), HarmonicFunction::Tonic) => 0,
        (Some(4 | 6), HarmonicFunction::Subdominant) => 1,
        (Some(4 | 6), HarmonicFunction::Borrowed) => 2,
        (Some(4 | 6), HarmonicFunction::SecondaryDominant) => 3,
        (Some(4 | 6), HarmonicFunction::Dominant) => 4,
        (Some(1 | 3), HarmonicFunction::Dominant) => 0,
        (Some(1 | 3), HarmonicFunction::SecondaryDominant) => 1,
        (Some(1 | 3), HarmonicFunction::Tonic) => 2,
        (Some(1 | 3), HarmonicFunction::Subdominant) => 3,
        (Some(1 | 3), HarmonicFunction::Borrowed) => 4,
        (_, HarmonicFunction::Tonic) => 0,
        (_, HarmonicFunction::Subdominant) => 1,
        (_, HarmonicFunction::Dominant) => 2,
        (_, HarmonicFunction::Borrowed) => 3,
        (_, HarmonicFunction::SecondaryDominant) => 4,
    }
}

fn build_default_pad_specs(
    key: KeySignature,
) -> [(HarmonyChord, HarmonicFunction); CHORD_PAD_COUNT] {
    let intervals = key.mode.scale_intervals();
    let triads = diatonic_triad_qualities(key.mode);
    let sevenths = diatonic_seventh_qualities(key.mode);
    let borrowed = build_borrowed_candidates(key);
    let secondary = build_secondary_dominant_candidates(key);

    let b0 = borrowed
        .first()
        .map(|(c, _)| c.clone())
        .unwrap_or_else(|| HarmonyChord::new(degree_pc(key, 8), ChordQuality::Major));
    let b1 = borrowed
        .get(1)
        .map(|(c, _)| c.clone())
        .unwrap_or_else(|| HarmonyChord::new(degree_pc(key, 10), ChordQuality::Major));
    let b2 = borrowed
        .get(2)
        .map(|(c, _)| c.clone())
        .unwrap_or_else(|| HarmonyChord::new(degree_pc(key, 5), ChordQuality::Minor));
    let s0 = secondary
        .first()
        .map(|(c, _)| c.clone())
        .unwrap_or_else(|| HarmonyChord::new(degree_pc(key, 2), ChordQuality::Dominant7));

    [
        (
            HarmonyChord::new(degree_pc(key, intervals[0]), triads[0]),
            HarmonicFunction::Tonic,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[1]), triads[1]),
            HarmonicFunction::Subdominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[2]), triads[2]),
            HarmonicFunction::Tonic,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[3]), triads[3]),
            HarmonicFunction::Subdominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[4]), triads[4]),
            HarmonicFunction::Dominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[5]), triads[5]),
            HarmonicFunction::Tonic,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[6]), triads[6]),
            HarmonicFunction::Dominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[0]), sevenths[0]),
            HarmonicFunction::Tonic,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[1]), sevenths[1]),
            HarmonicFunction::Subdominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[3]), sevenths[3]),
            HarmonicFunction::Subdominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[4]), sevenths[4]),
            HarmonicFunction::Dominant,
        ),
        (
            HarmonyChord::new(degree_pc(key, intervals[5]), sevenths[5]),
            HarmonicFunction::Tonic,
        ),
        (b0, HarmonicFunction::Borrowed),
        (b1, HarmonicFunction::Borrowed),
        (b2, HarmonicFunction::Borrowed),
        (s0, HarmonicFunction::SecondaryDominant),
    ]
}
