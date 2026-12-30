use crate::notation_layout::input_contract::{ChordSymbolEvent, LyricSyllable, PartId, VoiceLane};
use crate::notation_layout::ir::{LayoutRect, PlacedChordSymbol, PlacedLyric};
use crate::notation_layout::metrics::{
    CHORD_HEIGHT, CHORD_HORIZONTAL_GAP, CHORD_MIN_VERTICAL_GAP, CHORD_PREFERRED_VERTICAL_GAP,
    LYRIC_BASELINE_OFFSET, LYRIC_HEIGHT, LYRIC_MIN_GAP, estimate_text_width_sp,
};
use std::collections::BTreeMap;

pub fn place_lyrics_for_system(
    syllables: &[(&LyricSyllable, f32)],
    lowest_element_y: f32,
) -> Vec<PlacedLyric> {
    if syllables.is_empty() {
        return Vec::new();
    }

    let baseline_y = lowest_element_y + LYRIC_BASELINE_OFFSET;
    let mut by_voice: BTreeMap<(PartId, VoiceLane), Vec<(&LyricSyllable, f32)>> = BTreeMap::new();
    for &(syl, x) in syllables {
        by_voice
            .entry((syl.part_id, syl.voice))
            .or_default()
            .push((syl, x));
    }

    let mut placed = Vec::with_capacity(syllables.len());
    for (row_idx, items) in by_voice.values_mut().enumerate() {
        items.sort_by(|a, b| {
            a.0.bar_index
                .cmp(&b.0.bar_index)
                .then_with(|| a.0.onset_ticks.cmp(&b.0.onset_ticks))
                .then_with(|| a.0.id.cmp(&b.0.id))
        });

        let row_y = baseline_y + row_idx as f32 * (LYRIC_HEIGHT + 0.6);
        let mut prev_right = f32::NEG_INFINITY;

        for &(syl, anchor_x) in items.iter() {
            let text_w = estimate_text_width_sp(&syl.text, 0.62, 1.15)
                + if syl.hyphen_to_next { 0.55 } else { 0.0 }
                + if syl.extend_to_next { 0.85 } else { 0.0 };
            let width = text_w.max(0.8);
            let mut left_x = anchor_x - width * 0.5;
            if prev_right.is_finite() && left_x < prev_right + LYRIC_MIN_GAP {
                left_x = prev_right + LYRIC_MIN_GAP;
            }
            let rect = LayoutRect::new(left_x, row_y - LYRIC_HEIGHT * 0.8, width, LYRIC_HEIGHT);
            prev_right = rect.right();

            placed.push(PlacedLyric {
                lyric_id: syl.id,
                part_id: syl.part_id,
                voice: syl.voice,
                bar_index: syl.bar_index,
                text: syl.text.clone(),
                hyphen_to_next: syl.hyphen_to_next,
                extend_to_next: syl.extend_to_next,
                anchor_x,
                baseline_y: row_y,
                rect,
            });
        }
    }

    placed.sort_by(|a, b| {
        a.part_id
            .cmp(&b.part_id)
            .then_with(|| a.voice.cmp(&b.voice))
            .then_with(|| a.rect.x.total_cmp(&b.rect.x))
            .then_with(|| a.lyric_id.cmp(&b.lyric_id))
    });
    placed
}

pub fn place_chords_for_system(
    chords: &[(&ChordSymbolEvent, f32)],
    highest_element_y: f32,
) -> Vec<PlacedChordSymbol> {
    if chords.is_empty() {
        return Vec::new();
    }

    let clearance = CHORD_PREFERRED_VERTICAL_GAP.max(CHORD_MIN_VERTICAL_GAP);
    let chord_bottom_y = highest_element_y - clearance;
    let chord_top_y = chord_bottom_y - CHORD_HEIGHT;

    let mut ordered: Vec<(&ChordSymbolEvent, f32)> = chords.to_vec();
    ordered.sort_by(|a, b| {
        a.0.bar_index
            .cmp(&b.0.bar_index)
            .then_with(|| a.0.onset_ticks.cmp(&b.0.onset_ticks))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });

    let mut placed = Vec::with_capacity(ordered.len());
    let mut prev_right = f32::NEG_INFINITY;

    for (chord, anchor_x) in ordered {
        let width = estimate_text_width_sp(&chord.label, 0.72, 1.15).max(1.2);
        let mut left_x = anchor_x - width * 0.5;
        if prev_right.is_finite() && left_x < prev_right + CHORD_HORIZONTAL_GAP {
            left_x = prev_right + CHORD_HORIZONTAL_GAP;
        }
        let rect = LayoutRect::new(left_x, chord_top_y, width, CHORD_HEIGHT);
        prev_right = rect.right();

        placed.push(PlacedChordSymbol {
            chord_id: chord.id,
            bar_index: chord.bar_index,
            label: chord.label.clone(),
            anchor_x,
            baseline_y: chord_bottom_y - 0.25,
            rect,
        });
    }

    placed
}
