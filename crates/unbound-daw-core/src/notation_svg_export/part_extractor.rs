use crate::notation_layout::input_contract::{
    BarlineStyle, NotationDocument, NotationEventKind, NotationMeasure, PartId, ScorePart,
};
use crate::notation_svg_export::{ExportScope, SvgExportError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiMeasureRestRun {
    pub start_bar: u32,
    pub end_bar: u32,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPart {
    pub document: NotationDocument,
    pub part_label: String,
    pub rest_runs: BTreeMap<u32, MultiMeasureRestRun>,
    pub consolidated_groups: usize,
    pub consolidated_bars: u32,
}

fn is_full_measure_rest(measure: &NotationMeasure) -> bool {
    if measure.voices.is_empty() {
        return true;
    }
    measure
        .voices
        .values()
        .flat_map(|events| events.iter())
        .all(|ev| matches!(ev.kind, NotationEventKind::Rest))
}

fn can_continue_run(prev: &NotationMeasure, curr: &NotationMeasure) -> bool {
    prev.barline_right == BarlineStyle::Single
        && curr.barline_left == BarlineStyle::Single
        && prev.time_signature == curr.time_signature
        && prev.key_signature == curr.key_signature
        && curr.tempo_bpm_milli.is_none()
        && is_full_measure_rest(curr)
}

fn consolidate_part_rests(
    part: &ScorePart,
) -> (
    Vec<NotationMeasure>,
    BTreeMap<u32, MultiMeasureRestRun>,
    usize,
    u32,
) {
    let mut output = Vec::new();
    let mut rest_runs = BTreeMap::new();
    let mut consolidated_groups = 0usize;
    let mut consolidated_bars = 0u32;

    let measures = &part.measures;
    let mut i = 0usize;
    while i < measures.len() {
        let first = &measures[i];
        if !is_full_measure_rest(first) {
            output.push(first.clone());
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < measures.len() && can_continue_run(&measures[j - 1], &measures[j]) {
            j += 1;
        }
        let run_len = (j - i) as u32;
        if run_len >= 2 {
            let mut folded = first.clone();
            folded.barline_right = measures[j - 1].barline_right;
            let run = MultiMeasureRestRun {
                start_bar: first.bar_index,
                end_bar: measures[j - 1].bar_index,
                count: run_len,
            };
            rest_runs.insert(first.bar_index, run);
            consolidated_groups += 1;
            consolidated_bars += run_len;
            output.push(folded);
        } else {
            output.push(first.clone());
        }
        i = j;
    }

    (output, rest_runs, consolidated_groups, consolidated_bars)
}

pub fn extract_scope(
    doc: &NotationDocument,
    scope: ExportScope,
    consolidate_multi_rests: bool,
) -> Result<ExtractedPart, SvgExportError> {
    if doc.parts.is_empty() {
        return Err(SvgExportError::EmptyDocument);
    }

    match scope {
        ExportScope::FullScore => Ok(ExtractedPart {
            document: doc.clone(),
            part_label: "总谱".to_string(),
            rest_runs: BTreeMap::new(),
            consolidated_groups: 0,
            consolidated_bars: 0,
        }),
        ExportScope::SinglePart(part_id) => {
            extract_single_part(doc, part_id, consolidate_multi_rests)
        }
    }
}

fn extract_single_part(
    doc: &NotationDocument,
    part_id: PartId,
    consolidate_multi_rests: bool,
) -> Result<ExtractedPart, SvgExportError> {
    let Some(source_part) = doc.parts.get(&part_id) else {
        return Err(SvgExportError::PartNotFound(part_id));
    };

    let (measures, rest_runs, consolidated_groups, consolidated_bars) = if consolidate_multi_rests {
        consolidate_part_rests(source_part)
    } else {
        (source_part.measures.clone(), BTreeMap::new(), 0, 0)
    };

    let part_label = source_part.name.clone();
    let mut parts = BTreeMap::new();
    parts.insert(
        part_id,
        ScorePart {
            id: source_part.id,
            name: source_part.name.clone(),
            clef_policy: source_part.clef_policy,
            measures,
        },
    );
    let lyrics = doc
        .lyrics
        .iter()
        .filter(|((pid, _, _), _)| *pid == part_id)
        .map(|(k, v)| (*k, v.clone()))
        .collect();

    Ok(ExtractedPart {
        document: NotationDocument {
            schema_version: doc.schema_version,
            title: doc.title.clone(),
            composer: doc.composer.clone(),
            lyricist: doc.lyricist.clone(),
            ppq: doc.ppq,
            parts,
            chord_symbols: doc.chord_symbols.clone(),
            lyrics,
        },
        part_label,
        rest_runs,
        consolidated_groups,
        consolidated_bars,
    })
}
