use crate::notation_layout::input_contract::{
    AccidentalKind, DurationKind, PartId, SpelledPitch, VoiceLane,
};
use crate::notation_layout::ir::{
    LayoutRect, PlacedAccidental, PlacedDot, PlacedLedgerLine, PlacedNotehead, StemDirection,
};
use crate::notation_layout::metrics::{
    ACCIDENTAL_COLUMN_STEP, ACCIDENTAL_HEIGHT, ACCIDENTAL_NOTE_GAP, ACCIDENTAL_WIDTH, DOT_OFFSET_X,
    DOT_RADIUS, DOT_STEP_X, LEDGER_LINE_THICKNESS, LEDGER_LINE_WIDTH, NOTEHEAD_HEIGHT,
    NOTEHEAD_WIDTH, SECOND_INTERVAL_OFFSET, STAFF_HEIGHT, VOICE_COLLISION_OFFSET,
    WHOLE_NOTEHEAD_WIDTH, diatonic_step, is_on_staff_line,
};

pub struct RawChordNote {
    pub note_id: u64,
    pub pitch: SpelledPitch,
    pub staff_y: f32,
}

pub fn notehead_width_for(duration: DurationKind) -> f32 {
    if matches!(duration, DurationKind::Whole) {
        WHOLE_NOTEHEAD_WIDTH
    } else {
        NOTEHEAD_WIDTH
    }
}

pub fn build_notehead_rect(cx: f32, cy: f32, duration: DurationKind) -> LayoutRect {
    let w = notehead_width_for(duration);
    LayoutRect::new(cx - w * 0.5, cy - NOTEHEAD_HEIGHT * 0.5, w, NOTEHEAD_HEIGHT)
}

pub fn displace_second_intervals(notes: &mut [RawChordNote], direction: StemDirection) -> Vec<f32> {
    notes.sort_by(|a, b| {
        diatonic_step(a.pitch)
            .cmp(&diatonic_step(b.pitch))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });

    let mut offsets = vec![0.0_f32; notes.len()];
    if notes.len() < 2 {
        return offsets;
    }

    match direction {
        StemDirection::Up => {
            let mut prev_displaced = false;
            for i in 1..notes.len() {
                let diff =
                    (diatonic_step(notes[i].pitch) - diatonic_step(notes[i - 1].pitch)).abs();
                if diff <= 1 && !prev_displaced {
                    offsets[i] = SECOND_INTERVAL_OFFSET;
                    prev_displaced = true;
                } else {
                    prev_displaced = false;
                }
            }
        }
        StemDirection::Down => {
            let mut prev_displaced = false;
            for i in (0..notes.len() - 1).rev() {
                let diff =
                    (diatonic_step(notes[i + 1].pitch) - diatonic_step(notes[i].pitch)).abs();
                if diff <= 1 && !prev_displaced {
                    offsets[i] = -SECOND_INTERVAL_OFFSET;
                    prev_displaced = true;
                } else {
                    prev_displaced = false;
                }
            }
        }
    }

    offsets
}

pub fn resolve_intra_voice_notehead_overlaps(noteheads: &mut [PlacedNotehead]) {
    let len = noteheads.len();
    for i in 0..len {
        for j in (i + 1)..len {
            if noteheads[i].staff_index != noteheads[j].staff_index
                || noteheads[i].voice != noteheads[j].voice
            {
                continue;
            }
            if noteheads[i].rect.intersects(noteheads[j].rect) {
                let required_shift = (noteheads[i].rect.right() - noteheads[j].rect.x) + 0.02;
                if required_shift > 0.0 {
                    noteheads[j].x += required_shift;
                    noteheads[j].rect.x += required_shift;
                }
            }
        }
    }
}

pub fn resolve_cross_voice_collisions(noteheads: &mut [PlacedNotehead]) {
    let mut voice1_rects: Vec<(u8, LayoutRect)> = Vec::new();
    for nh in noteheads.iter() {
        if nh.voice == VoiceLane::Voice1 {
            voice1_rects.push((nh.staff_index, nh.rect));
        }
    }

    for nh in noteheads.iter_mut() {
        if nh.voice != VoiceLane::Voice2 {
            continue;
        }
        let mut shifted = false;
        for &(s_idx, v1_rect) in &voice1_rects {
            if s_idx != nh.staff_index {
                continue;
            }
            if nh.rect.intersects(v1_rect) {
                let min_x = v1_rect.right() + (VOICE_COLLISION_OFFSET - NOTEHEAD_WIDTH).max(0.02);
                let delta = (min_x - nh.rect.x).max(VOICE_COLLISION_OFFSET * 0.25);
                nh.x += delta;
                nh.rect.x += delta;
                shifted = true;
            }
        }
        if shifted {
            for &(s_idx, v1_rect) in &voice1_rects {
                if s_idx == nh.staff_index && nh.rect.intersects(v1_rect) {
                    let delta = v1_rect.right() - nh.rect.x + 0.02;
                    nh.x += delta;
                    nh.rect.x += delta;
                }
            }
        }
    }
}

pub fn resolve_global_notehead_overlaps(noteheads: &mut [PlacedNotehead]) {
    let mut order: Vec<usize> = (0..noteheads.len()).collect();
    order.sort_by(|&a, &b| {
        noteheads[a]
            .staff_index
            .cmp(&noteheads[b].staff_index)
            .then_with(|| noteheads[a].x.total_cmp(&noteheads[b].x))
            .then_with(|| noteheads[a].y.total_cmp(&noteheads[b].y))
            .then_with(|| noteheads[a].note_id.cmp(&noteheads[b].note_id))
    });

    for idx_i in 0..order.len() {
        let i = order[idx_i];
        let mut placed = noteheads[i].rect;
        for &j in &order[..idx_i] {
            if noteheads[j].staff_index != noteheads[i].staff_index {
                continue;
            }
            if placed.intersects(noteheads[j].rect) {
                let shift = noteheads[j].rect.right() - placed.x + 0.02;
                noteheads[i].x += shift;
                noteheads[i].rect.x += shift;
                placed = noteheads[i].rect;
            }
        }
    }
}

pub struct AccidentalRequest {
    pub note_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub kind: AccidentalKind,
    pub note_x: f32,
    pub note_y: f32,
    pub note_left_edge: f32,
}

pub fn pack_accidentals(
    requests: &[AccidentalRequest],
    column_noteheads: &[LayoutRect],
) -> Vec<PlacedAccidental> {
    if requests.is_empty() {
        return Vec::new();
    }

    let mut ordered: Vec<&AccidentalRequest> = requests.iter().collect();
    ordered.sort_by(|a, b| {
        a.staff_index
            .cmp(&b.staff_index)
            .then_with(|| a.note_y.total_cmp(&b.note_y))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });

    let mut reordered: Vec<&AccidentalRequest> = Vec::with_capacity(ordered.len());
    let mut left = 0_usize;
    let mut right = ordered.len();
    let mut take_left = true;
    while left < right {
        if take_left {
            reordered.push(ordered[left]);
            left += 1;
        } else {
            right -= 1;
            reordered.push(ordered[right]);
        }
        take_left = !take_left;
    }

    let mut leftmost_note_edge = f32::INFINITY;
    for req in &reordered {
        if req.note_left_edge < leftmost_note_edge {
            leftmost_note_edge = req.note_left_edge;
        }
    }
    for rect in column_noteheads {
        if rect.x < leftmost_note_edge {
            leftmost_note_edge = rect.x;
        }
    }
    if !leftmost_note_edge.is_finite() {
        leftmost_note_edge = 0.0;
    }

    let mut placed: Vec<PlacedAccidental> = Vec::with_capacity(reordered.len());
    let mut col_intervals: Vec<Vec<(u8, f32, f32)>> = Vec::new();

    for req in reordered {
        let y_top = req.note_y - ACCIDENTAL_HEIGHT * 0.5;
        let y_bot = req.note_y + ACCIDENTAL_HEIGHT * 0.5;

        let mut assigned_col = 0_usize;
        loop {
            while col_intervals.len() <= assigned_col {
                col_intervals.push(Vec::new());
            }
            let x_right = leftmost_note_edge
                - ACCIDENTAL_NOTE_GAP
                - assigned_col as f32 * ACCIDENTAL_COLUMN_STEP;
            let candidate_rect = LayoutRect::new(
                x_right - ACCIDENTAL_WIDTH,
                y_top,
                ACCIDENTAL_WIDTH,
                ACCIDENTAL_HEIGHT,
            );

            let interval_conflict =
                col_intervals[assigned_col]
                    .iter()
                    .any(|&(s_idx, itop, ibot)| {
                        s_idx == req.staff_index && y_top < ibot && y_bot > itop
                    });
            let head_conflict = column_noteheads
                .iter()
                .any(|hr| candidate_rect.intersects(*hr));
            let acc_conflict = placed
                .iter()
                .any(|pa| pa.staff_index == req.staff_index && candidate_rect.intersects(pa.rect));

            if !interval_conflict && !head_conflict && !acc_conflict {
                col_intervals[assigned_col].push((req.staff_index, y_top, y_bot));
                placed.push(PlacedAccidental {
                    note_id: req.note_id,
                    part_id: req.part_id,
                    staff_index: req.staff_index,
                    voice: req.voice,
                    bar_index: req.bar_index,
                    kind: req.kind,
                    column: assigned_col as u8,
                    x: candidate_rect.center_x(),
                    y: req.note_y,
                    rect: candidate_rect,
                });
                break;
            }
            assigned_col += 1;
        }
    }

    placed.sort_by(|a, b| {
        a.staff_index
            .cmp(&b.staff_index)
            .then_with(|| a.column.cmp(&b.column))
            .then_with(|| a.y.total_cmp(&b.y))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
    placed
}

pub fn resolve_all_accidental_overlaps(
    accidentals: &mut [PlacedAccidental],
    noteheads: &[PlacedNotehead],
) {
    let mut order: Vec<usize> = (0..accidentals.len()).collect();
    order.sort_by(|&a, &b| {
        accidentals[a]
            .staff_index
            .cmp(&accidentals[b].staff_index)
            .then_with(|| accidentals[b].x.total_cmp(&accidentals[a].x))
            .then_with(|| accidentals[a].y.total_cmp(&accidentals[b].y))
            .then_with(|| accidentals[a].note_id.cmp(&accidentals[b].note_id))
    });

    for idx_i in 0..order.len() {
        let i = order[idx_i];
        loop {
            let cur_rect = accidentals[i].rect;
            let cur_staff = accidentals[i].staff_index;
            let mut hit_x_left: Option<f32> = None;

            for &j in &order[..idx_i] {
                if accidentals[j].staff_index == cur_staff
                    && cur_rect.intersects(accidentals[j].rect)
                {
                    let target_left = accidentals[j].rect.x;
                    hit_x_left = Some(hit_x_left.map_or(target_left, |prev| prev.min(target_left)));
                }
            }
            for nh in noteheads {
                if nh.staff_index == cur_staff && cur_rect.intersects(nh.rect) {
                    let target_left = nh.rect.x;
                    hit_x_left = Some(hit_x_left.map_or(target_left, |prev| prev.min(target_left)));
                }
            }

            if let Some(left_edge) = hit_x_left {
                let new_right = left_edge - 0.05;
                let new_x = new_right - cur_rect.w;
                accidentals[i].rect.x = new_x;
                accidentals[i].x = accidentals[i].rect.center_x();
            } else {
                break;
            }
        }
    }
}

pub fn generate_ledger_lines(
    part_id: PartId,
    staff_index: u8,
    bar_index: u32,
    staff_top_y: f32,
    note_x: f32,
    local_staff_y: f32,
) -> Vec<PlacedLedgerLine> {
    let mut lines = Vec::new();
    let half_w = LEDGER_LINE_WIDTH * 0.5;

    if local_staff_y <= -1.0 {
        let top_ledger = local_staff_y.ceil() as i32;
        let mut step = -1;
        while step >= top_ledger {
            lines.push(PlacedLedgerLine {
                part_id,
                staff_index,
                bar_index,
                x_start: note_x - half_w,
                x_end: note_x + half_w,
                y: staff_top_y + step as f32,
                thickness: LEDGER_LINE_THICKNESS,
            });
            step -= 1;
        }
    } else if local_staff_y >= STAFF_HEIGHT + 1.0 {
        let bot_ledger = local_staff_y.floor() as i32;
        let mut step = (STAFF_HEIGHT as i32) + 1;
        while step <= bot_ledger {
            lines.push(PlacedLedgerLine {
                part_id,
                staff_index,
                bar_index,
                x_start: note_x - half_w,
                x_end: note_x + half_w,
                y: staff_top_y + step as f32,
                thickness: LEDGER_LINE_THICKNESS,
            });
            step += 1;
        }
    }

    lines
}

pub fn generate_dots_for_notehead(
    note_id: u64,
    note_x: f32,
    staff_top_y: f32,
    local_staff_y: f32,
    dots: u8,
) -> Vec<PlacedDot> {
    if dots == 0 {
        return Vec::new();
    }
    let y_shift = if is_on_staff_line(local_staff_y) {
        -0.5
    } else {
        0.0
    };
    let dot_y = staff_top_y + local_staff_y + y_shift;
    let mut out = Vec::with_capacity(usize::from(dots.min(2)));
    for idx in 0..dots.min(2) {
        let dot_x = note_x + NOTEHEAD_WIDTH * 0.5 + DOT_OFFSET_X + f32::from(idx) * DOT_STEP_X;
        let rect = LayoutRect::new(
            dot_x - DOT_RADIUS,
            dot_y - DOT_RADIUS,
            DOT_RADIUS * 2.0,
            DOT_RADIUS * 2.0,
        );
        out.push(PlacedDot {
            note_id,
            dot_index: idx,
            x: dot_x,
            y: dot_y,
            radius: DOT_RADIUS,
            rect,
        });
    }
    out
}
