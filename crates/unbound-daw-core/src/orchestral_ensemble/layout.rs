use serde::{Deserialize, Serialize};

use super::state::{OrchestralEnsembleError, OrchestralEnsembleState};

pub const STAGE_X_MIN_METERS: f32 = -10.0;
pub const STAGE_X_MAX_METERS: f32 = 10.0;
pub const STAGE_Y_MIN_METERS: f32 = 0.0;
pub const STAGE_Y_MAX_METERS: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SeatingLayoutStyle {
    American,
    German,
}

impl SeatingLayoutStyle {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::American => "美式摆位",
            Self::German => "德式摆位",
        }
    }
}

pub fn clamp_stage_position(
    section_id: &str,
    stage_x_meters: f32,
    stage_y_meters: f32,
) -> Result<(f32, f32), OrchestralEnsembleError> {
    if !stage_x_meters.is_finite() || !stage_y_meters.is_finite() {
        return Err(OrchestralEnsembleError::NonFiniteStageCoordinate {
            section_id: section_id.to_owned(),
        });
    }
    Ok((
        stage_x_meters.clamp(STAGE_X_MIN_METERS, STAGE_X_MAX_METERS),
        stage_y_meters.clamp(STAGE_Y_MIN_METERS, STAGE_Y_MAX_METERS),
    ))
}

pub fn default_stage_position(instrument_id: &str, style: SeatingLayoutStyle) -> (f32, f32) {
    let (x, y): (f32, f32) = match (instrument_id, style) {
        ("violin_1", _) => (-5.6, 2.0),
        ("violin_2", SeatingLayoutStyle::American) => (-3.8, 4.2),
        ("violin_2", SeatingLayoutStyle::German) => (3.8, 4.2),
        ("viola", SeatingLayoutStyle::American) => (0.8, 4.6),
        ("viola", SeatingLayoutStyle::German) => (1.2, 4.8),
        ("cello", SeatingLayoutStyle::American) => (3.8, 4.2),
        ("cello", SeatingLayoutStyle::German) => (-3.8, 4.2),
        ("contrabass", SeatingLayoutStyle::American) => (6.8, 5.8),
        ("contrabass", SeatingLayoutStyle::German) => (-6.8, 5.8),
        ("harp", SeatingLayoutStyle::American) => (-7.8, 5.6),
        ("harp", SeatingLayoutStyle::German) => (7.8, 5.6),
        ("piccolo", _) => (-2.8, 6.8),
        ("flute", _) => (-1.4, 6.8),
        ("oboe", _) => (1.4, 6.8),
        ("english_horn", _) => (2.8, 6.8),
        ("clarinet_bb", _) => (-2.2, 8.2),
        ("bass_clarinet", _) => (-3.6, 8.4),
        ("bassoon", _) => (2.2, 8.2),
        ("contrabassoon", _) => (3.6, 8.4),
        ("french_horn_f", SeatingLayoutStyle::American) => (-5.2, 9.6),
        ("french_horn_f", SeatingLayoutStyle::German) => (5.2, 9.6),
        ("trumpet_bb", _) => (-1.2, 10.2),
        ("tenor_trombone", _) => (2.4, 10.2),
        ("bass_trombone", _) => (4.2, 10.4),
        ("tuba", _) => (6.0, 10.6),
        ("timpani", _) => (0.0, 12.2),
        ("gran_cassa", _) => (-4.4, 12.6),
        ("snare_drum", _) => (-2.2, 12.4),
        ("cymbals", _) => (2.4, 12.4),
        ("tam_tam", _) => (4.6, 12.8),
        ("tubular_bells", _) => (6.8, 12.6),
        ("celesta", _) => (-6.8, 11.4),
        _ => (0.0, 7.0),
    };
    (
        x.clamp(STAGE_X_MIN_METERS, STAGE_X_MAX_METERS),
        y.clamp(STAGE_Y_MIN_METERS, STAGE_Y_MAX_METERS),
    )
}

pub fn apply_seating_layout(state: &mut OrchestralEnsembleState, style: SeatingLayoutStyle) {
    state.layout_style = style;
    for section in &mut state.sections {
        let (x, y) = default_stage_position(&section.instrument_id, style);
        section.stage_x_meters = x;
        section.stage_y_meters = y;
    }
}
