use unbound_daw_core::model::MidiClip;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::design_system::CanvasSemanticPalette;
use crate::views::piano_roll::is_black_key;
use crate::views::piano_roll_compose::copy::format_midi_note_name;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MIDI_PITCH_COUNT: usize = 128;
pub const MIDI_MAX_PITCH: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ComposeScaleKind {
    Chromatic,
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    PentatonicMajor,
    PentatonicMinor,
    Dorian,
    Mixolydian,
    Blues,
}

impl ComposeScaleKind {
    pub const ALL: [Self; 10] = [
        Self::Chromatic,
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::Dorian,
        Self::Mixolydian,
        Self::Blues,
    ];

    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Chromatic => Self::Major,
            Self::Major => Self::NaturalMinor,
            Self::NaturalMinor => Self::HarmonicMinor,
            Self::HarmonicMinor => Self::MelodicMinor,
            Self::MelodicMinor => Self::PentatonicMajor,
            Self::PentatonicMajor => Self::PentatonicMinor,
            Self::PentatonicMinor => Self::Dorian,
            Self::Dorian => Self::Mixolydian,
            Self::Mixolydian => Self::Blues,
            Self::Blues => Self::Chromatic,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            Self::Chromatic => Self::Blues,
            Self::Major => Self::Chromatic,
            Self::NaturalMinor => Self::Major,
            Self::HarmonicMinor => Self::NaturalMinor,
            Self::MelodicMinor => Self::HarmonicMinor,
            Self::PentatonicMajor => Self::MelodicMinor,
            Self::PentatonicMinor => Self::PentatonicMajor,
            Self::Dorian => Self::PentatonicMinor,
            Self::Mixolydian => Self::Dorian,
            Self::Blues => Self::Mixolydian,
        }
    }

    pub fn is_pitch_in_scale(self, root_pitch_class: u8, pitch: u8) -> bool {
        let rel = (pitch.min(MIDI_MAX_PITCH) + 12 - (root_pitch_class % 12)) % 12;
        self.intervals().contains(&rel)
    }

    pub fn is_root_pitch(self, root_pitch_class: u8, pitch: u8) -> bool {
        (pitch.min(MIDI_MAX_PITCH) % 12) == (root_pitch_class % 12)
    }

    pub fn snap_pitch(self, root_pitch_class: u8, pitch: u8) -> u8 {
        let clamped = pitch.min(MIDI_MAX_PITCH);
        if self.is_pitch_in_scale(root_pitch_class, clamped) {
            return clamped;
        }
        for delta in 1..=6_u8 {
            if let Some(down) = clamped.checked_sub(delta)
                && self.is_pitch_in_scale(root_pitch_class, down)
            {
                return down;
            }
            if let Some(up) = clamped.checked_add(delta)
                && up <= MIDI_MAX_PITCH
                && self.is_pitch_in_scale(root_pitch_class, up)
            {
                return up;
            }
        }
        clamped
    }

    pub fn collect_scale_pitches_asc(self, root_pitch_class: u8) -> Vec<u8> {
        let mut pitches = Vec::with_capacity(MIDI_PITCH_COUNT);
        for pitch in 0..=MIDI_MAX_PITCH {
            if self.is_pitch_in_scale(root_pitch_class, pitch) {
                pitches.push(pitch);
            }
        }
        pitches
    }

    pub fn transpose_by_scale_degrees(self, root_pitch_class: u8, pitch: u8, degrees: i16) -> u8 {
        let clamped = pitch.min(MIDI_MAX_PITCH);
        if degrees == 0 {
            return clamped;
        }
        let scale_pitches = self.collect_scale_pitches_asc(root_pitch_class);
        if scale_pitches.is_empty() {
            return clamped;
        }
        let snapped = self.snap_pitch(root_pitch_class, clamped);
        let idx = scale_pitches
            .binary_search(&snapped)
            .unwrap_or_else(|ins| ins.min(scale_pitches.len() - 1));
        let target_idx =
            (idx as isize + degrees as isize).clamp(0, (scale_pitches.len() - 1) as isize) as usize;
        scale_pitches[target_idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScaleSpec {
    pub root_pitch_class: u8,
    pub kind: ComposeScaleKind,
}

impl Default for ScaleSpec {
    fn default() -> Self {
        Self {
            root_pitch_class: 0,
            kind: ComposeScaleKind::Major,
        }
    }
}

impl ScaleSpec {
    pub const fn new(root_pitch_class: u8, kind: ComposeScaleKind) -> Self {
        Self {
            root_pitch_class: root_pitch_class % 12,
            kind,
        }
    }

    pub fn step_root(&mut self, delta: i8) {
        let shifted = (i16::from(self.root_pitch_class) + i16::from(delta)).rem_euclid(12);
        self.root_pitch_class = shifted as u8;
    }

    pub fn is_pitch_in_scale(self, pitch: u8) -> bool {
        self.kind.is_pitch_in_scale(self.root_pitch_class, pitch)
    }

    pub fn is_root_pitch(self, pitch: u8) -> bool {
        self.kind.is_root_pitch(self.root_pitch_class, pitch)
    }

    pub fn snap_pitch(self, pitch: u8) -> u8 {
        self.kind.snap_pitch(self.root_pitch_class, pitch)
    }

    pub fn transpose_by_degrees(self, pitch: u8, degrees: i16) -> u8 {
        self.kind
            .transpose_by_scale_degrees(self.root_pitch_class, pitch, degrees)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleFoldConfig {
    pub spec: ScaleSpec,
    pub highlight_enabled: bool,
    pub fold_enabled: bool,
    pub preserve_out_of_scale_notes: bool,
}

impl Default for ScaleFoldConfig {
    fn default() -> Self {
        Self {
            spec: ScaleSpec::default(),
            highlight_enabled: true,
            fold_enabled: false,
            preserve_out_of_scale_notes: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleFoldMap {
    spec: ScaleSpec,
    folded: bool,
    visible_pitches_desc: Vec<u8>,
    pitch_to_row: [Option<usize>; MIDI_PITCH_COUNT],
}

impl ScaleFoldMap {
    pub fn unfolded(spec: ScaleSpec) -> Self {
        let mut visible_pitches_desc = Vec::with_capacity(MIDI_PITCH_COUNT);
        let mut pitch_to_row = [None; MIDI_PITCH_COUNT];
        for (row, pitch) in (0..=MIDI_MAX_PITCH).rev().enumerate() {
            visible_pitches_desc.push(pitch);
            pitch_to_row[usize::from(pitch)] = Some(row);
        }
        Self {
            spec,
            folded: false,
            visible_pitches_desc,
            pitch_to_row,
        }
    }

    pub fn build(config: ScaleFoldConfig, existing_clip: Option<&MidiClip>) -> Self {
        if !config.fold_enabled {
            return Self::unfolded(config.spec);
        }

        let mut present_in_clip = [false; MIDI_PITCH_COUNT];
        if config.preserve_out_of_scale_notes
            && let Some(clip) = existing_clip
        {
            for note in clip.notes.values() {
                present_in_clip[usize::from(note.pitch.get().min(MIDI_MAX_PITCH))] = true;
            }
        }

        let mut visible_pitches_desc = Vec::with_capacity(MIDI_PITCH_COUNT);
        let mut pitch_to_row = [None; MIDI_PITCH_COUNT];
        for pitch in (0..=MIDI_MAX_PITCH).rev() {
            if config.spec.is_pitch_in_scale(pitch) || present_in_clip[usize::from(pitch)] {
                let row = visible_pitches_desc.len();
                visible_pitches_desc.push(pitch);
                pitch_to_row[usize::from(pitch)] = Some(row);
            }
        }

        if visible_pitches_desc.is_empty() {
            return Self::unfolded(config.spec);
        }

        Self {
            spec: config.spec,
            folded: true,
            visible_pitches_desc,
            pitch_to_row,
        }
    }

    pub const fn spec(&self) -> ScaleSpec {
        self.spec
    }

    pub const fn is_folded(&self) -> bool {
        self.folded
    }

    pub fn row_count(&self) -> usize {
        self.visible_pitches_desc.len()
    }

    pub fn visible_pitches(&self) -> &[u8] {
        &self.visible_pitches_desc
    }

    pub fn row_to_pitch(&self, row: usize) -> Option<u8> {
        self.visible_pitches_desc.get(row).copied()
    }

    pub fn pitch_to_row(&self, pitch: u8) -> Option<usize> {
        self.pitch_to_row.get(usize::from(pitch)).copied().flatten()
    }

    pub fn nearest_row_for_pitch(&self, pitch: u8) -> usize {
        let clamped = pitch.min(MIDI_MAX_PITCH);
        if let Some(exact) = self.pitch_to_row[usize::from(clamped)] {
            return exact;
        }
        let pos = self
            .visible_pitches_desc
            .partition_point(|&candidate| candidate > clamped);
        if pos == 0 {
            return 0;
        }
        if pos >= self.visible_pitches_desc.len() {
            return self.visible_pitches_desc.len() - 1;
        }
        let higher_pitch = self.visible_pitches_desc[pos - 1];
        let lower_pitch = self.visible_pitches_desc[pos];
        if clamped.abs_diff(lower_pitch) <= clamped.abs_diff(higher_pitch) {
            pos
        } else {
            pos - 1
        }
    }

    pub fn is_tonic_row(&self, row: usize) -> bool {
        self.row_to_pitch(row)
            .is_some_and(|pitch| self.spec.is_root_pitch(pitch))
    }

    pub fn is_in_scale_row(&self, row: usize) -> bool {
        self.row_to_pitch(row)
            .is_some_and(|pitch| self.spec.is_pitch_in_scale(pitch))
    }

    pub fn row_to_y(&self, row: usize, scroll_top_row: usize, row_height_px: f32) -> f32 {
        let h = row_height_px.max(6.0);
        (row as f32 - scroll_top_row as f32) * h
    }

    pub fn pitch_to_y(&self, pitch: u8, scroll_top_row: usize, row_height_px: f32) -> Option<f32> {
        let row = self.pitch_to_row(pitch)?;
        Some(self.row_to_y(row, scroll_top_row, row_height_px))
    }

    pub fn y_to_row(&self, y: f32, scroll_top_row: usize, row_height_px: f32) -> usize {
        let h = row_height_px.max(6.0);
        let delta = (y / h).floor() as isize;
        let max_row = self.row_count().saturating_sub(1) as isize;
        (scroll_top_row as isize + delta).clamp(0, max_row) as usize
    }

    pub fn y_to_pitch(&self, y: f32, scroll_top_row: usize, row_height_px: f32) -> u8 {
        let row = self.y_to_row(y, scroll_top_row, row_height_px);
        self.row_to_pitch(row).unwrap_or(60)
    }

    pub fn step_pitch_by_rows(&self, pitch: u8, delta_rows_up: i32) -> u8 {
        let base_row = self.nearest_row_for_pitch(pitch) as isize;
        let max_row = self.row_count().saturating_sub(1) as isize;
        let next_row = (base_row - delta_rows_up as isize).clamp(0, max_row) as usize;
        self.row_to_pitch(next_row)
            .unwrap_or(pitch.min(MIDI_MAX_PITCH))
    }

    pub fn visible_row_range(
        &self,
        scroll_top_row: usize,
        grid_height_px: f32,
        row_height_px: f32,
    ) -> (usize, usize) {
        let total = self.row_count();
        if total == 0 {
            return (0, 0);
        }
        let h = row_height_px.max(6.0);
        let first = scroll_top_row.min(total - 1);
        let span = (grid_height_px.max(1.0) / h).ceil() as usize + 1;
        let last = first.saturating_add(span).min(total - 1);
        (first, last)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleOverlayGeometry {
    pub canvas_width: f32,
    pub key_width: f32,
    pub grid_height: f32,
    pub row_height_px: f32,
    pub scroll_top_row: usize,
    pub is_dark: bool,
}

pub fn push_scale_highlight_and_fold_commands_for_theme(
    cmds: &mut Vec<Draw2dCommand>,
    map: &ScaleFoldMap,
    config: ScaleFoldConfig,
    geom: ScaleOverlayGeometry,
    theme_id: DawThemeId,
    max_primitives: usize,
) -> usize {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    push_scale_highlight_and_fold_commands_with_tokens(
        cmds,
        map,
        config,
        geom,
        tokens,
        max_primitives,
    )
}

pub fn push_scale_highlight_and_fold_commands_with_tokens(
    cmds: &mut Vec<Draw2dCommand>,
    map: &ScaleFoldMap,
    config: ScaleFoldConfig,
    geom: ScaleOverlayGeometry,
    tokens: &StudioThemeTokens,
    max_primitives: usize,
) -> usize {
    push_scale_highlight_and_fold_commands_inner(
        cmds,
        map,
        config,
        geom,
        Some(tokens),
        max_primitives,
    )
}

pub fn push_scale_highlight_and_fold_commands(
    cmds: &mut Vec<Draw2dCommand>,
    map: &ScaleFoldMap,
    config: ScaleFoldConfig,
    geom: ScaleOverlayGeometry,
    max_primitives: usize,
) -> usize {
    push_scale_highlight_and_fold_commands_inner(cmds, map, config, geom, None, max_primitives)
}

fn push_scale_highlight_and_fold_commands_inner(
    cmds: &mut Vec<Draw2dCommand>,
    map: &ScaleFoldMap,
    config: ScaleFoldConfig,
    geom: ScaleOverlayGeometry,
    tokens: Option<&StudioThemeTokens>,
    max_primitives: usize,
) -> usize {
    if map.row_count() == 0 || cmds.len() >= max_primitives {
        return 0;
    }

    let row_h = geom.row_height_px.max(6.0);
    let grid_x = geom.key_width;
    let grid_w = (geom.canvas_width - grid_x).max(20.0);
    let (first_row, last_row) = map.visible_row_range(geom.scroll_top_row, geom.grid_height, row_h);

    let (
        in_scale_fill,
        tonic_row_fill,
        preserved_out_fill,
        accent_soft_fill,
        sunken_fill,
        raised_fill,
        divider_color,
        primary_color,
        text_primary,
        text_secondary,
    ) = if let Some(t) = tokens {
        (
            t.accent.selection_border.with_alpha(28).to_draw2d(),
            t.accent.selection_border.with_alpha(52).to_draw2d(),
            t.status.warning.with_alpha(38).to_draw2d(),
            t.accent.soft.to_draw2d(),
            t.surface.canvas.to_draw2d(),
            t.surface.card.to_draw2d(),
            t.border.divider.to_draw2d(),
            t.accent.primary.to_draw2d(),
            t.text.primary.to_draw2d(),
            t.text.secondary.to_draw2d(),
        )
    } else {
        let palette = CanvasSemanticPalette::from_theme_kind(
            [ThemeKind::Light, ThemeKind::Dark][usize::from(geom.is_dark)],
        );
        (
            palette.selection_border.with_alpha(28).to_draw2d(),
            palette.selection_border.with_alpha(52).to_draw2d(),
            palette.status_warning.with_alpha(38).to_draw2d(),
            Draw2dColor::Token(Token::ACCENT_SOFT),
            Draw2dColor::Token(Token::SURFACE_SUNKEN),
            Draw2dColor::Token(Token::SURFACE_RAISED),
            Draw2dColor::Token(Token::DIVIDER),
            Draw2dColor::Token(Token::PRIMARY),
            Draw2dColor::Token(Token::TEXT_PRIMARY),
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        )
    };

    let mut rendered_rows = 0usize;
    for row in first_row..=last_row {
        if cmds.len().saturating_add(4) > max_primitives {
            break;
        }
        let Some(pitch) = map.row_to_pitch(row) else {
            continue;
        };
        let y = map.row_to_y(row, geom.scroll_top_row, row_h);
        if y + row_h < 0.0 || y > geom.grid_height {
            continue;
        }
        let clipped_y = y.max(0.0);
        let clipped_h = (y + row_h).min(geom.grid_height) - clipped_y;
        if clipped_h <= 0.5 {
            continue;
        }

        let black = is_black_key(pitch);
        let in_scale = config.spec.is_pitch_in_scale(pitch);
        let is_tonic = config.spec.is_root_pitch(pitch);

        let key_fill = if is_tonic && config.highlight_enabled {
            accent_soft_fill
        } else if black {
            sunken_fill
        } else {
            raised_fill
        };

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, clipped_y, (geom.key_width - 2.0).max(8.0), clipped_h),
            fill: key_fill,
            stroke: divider_color,
            stroke_width: 0.5,
            opacity: 1.0,
        });

        if is_tonic {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(1.0, clipped_y, 3.5, clipped_h),
                fill: primary_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            if clipped_h >= 10.0 && cmds.len() < max_primitives {
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        6.0,
                        clipped_y + 1.0,
                        (geom.key_width - 8.0).max(16.0),
                        clipped_h,
                    ),
                    format_midi_note_name(pitch),
                    9.5,
                    text_primary,
                ));
            }
        } else if pitch % 12 == 0 && clipped_h >= 10.0 && cmds.len() < max_primitives {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    6.0,
                    clipped_y + 1.0,
                    (geom.key_width - 8.0).max(16.0),
                    clipped_h,
                ),
                format_midi_note_name(pitch),
                9.0,
                text_secondary,
            ));
        }

        if cmds.len() < max_primitives {
            if config.highlight_enabled && is_tonic {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(grid_x, clipped_y, (grid_w - 1.0).max(1.0), clipped_h),
                    fill: tonic_row_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            } else if config.highlight_enabled && in_scale {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(grid_x, clipped_y, (grid_w - 1.0).max(1.0), clipped_h),
                    fill: in_scale_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            } else if map.is_folded() && !in_scale {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(grid_x, clipped_y, (grid_w - 1.0).max(1.0), clipped_h),
                    fill: preserved_out_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            } else if black {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(grid_x, clipped_y, (grid_w - 1.0).max(1.0), clipped_h),
                    fill: sunken_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.55,
                });
            }
        }

        if is_tonic && cmds.len() < max_primitives {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(grid_x, clipped_y + clipped_h),
                end: Vec2::new(geom.canvas_width - 1.0, clipped_y + clipped_h),
                color: primary_color,
                width: 1.0,
                opacity: 0.45,
            });
        }

        rendered_rows += 1;
    }

    rendered_rows
}
