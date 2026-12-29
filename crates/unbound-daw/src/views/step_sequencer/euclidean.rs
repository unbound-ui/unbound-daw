use crate::views::step_sequencer::types::{MAX_STEP_COUNT, QuickFillPreset, StepCellView};

#[derive(Clone, Copy)]
struct BitSeq {
    bits: u64,
    len: u8,
}

impl BitSeq {
    const EMPTY: Self = Self { bits: 0, len: 0 };

    const fn single(bit: bool) -> Self {
        Self {
            bits: if bit { 1 } else { 0 },
            len: 1,
        }
    }

    const fn append(self, other: Self) -> Self {
        Self {
            bits: self.bits | (other.bits << self.len),
            len: self.len + other.len,
        }
    }

    const fn bit_at(self, idx: u8) -> bool {
        ((self.bits >> idx) & 1) != 0
    }
}

pub fn generate_euclidean_pattern(
    steps: usize,
    pulses: usize,
    rotation: usize,
    out: &mut [bool; MAX_STEP_COUNT],
) -> usize {
    for slot in out.iter_mut() {
        *slot = false;
    }

    let n = steps.min(MAX_STEP_COUNT);
    if n == 0 {
        return 0;
    }

    let k = pulses.min(n);
    if k == 0 {
        return n;
    }
    if k == n {
        for slot in out.iter_mut().take(n) {
            *slot = true;
        }
        return n;
    }

    let mut groups = [BitSeq::EMPTY; MAX_STEP_COUNT];
    for slot in groups.iter_mut().take(k) {
        *slot = BitSeq::single(true);
    }
    for slot in groups.iter_mut().take(n).skip(k) {
        *slot = BitSeq::single(false);
    }

    let mut head_count = k;
    let mut tail_count = n - k;

    while tail_count > 1 {
        let pair_count = head_count.min(tail_count);
        for i in 0..pair_count {
            let tail_idx = head_count + tail_count - 1 - i;
            groups[i] = groups[i].append(groups[tail_idx]);
        }

        if head_count > pair_count {
            let new_tail = head_count - pair_count;
            head_count = pair_count;
            tail_count = new_tail;
        } else {
            let remaining_tail = tail_count - pair_count;
            for i in 0..remaining_tail {
                groups[pair_count + i] = groups[head_count + i];
            }
            head_count = pair_count;
            tail_count = remaining_tail;
        }
    }

    let total_groups = head_count + tail_count;
    let mut unrotated = [false; MAX_STEP_COUNT];
    let mut cursor = 0_usize;
    for group in groups.iter().take(total_groups) {
        for bit_idx in 0..group.len {
            if cursor < n {
                unrotated[cursor] = group.bit_at(bit_idx);
                cursor += 1;
            }
        }
    }

    let rot = rotation % n;
    for (idx, &val) in unrotated.iter().enumerate().take(n) {
        let target = (idx + rot) % n;
        out[target] = val;
    }

    n
}

pub fn apply_quick_fill_mask(
    step_count: usize,
    preset: QuickFillPreset,
    current: &[bool; MAX_STEP_COUNT],
    out: &mut [bool; MAX_STEP_COUNT],
) -> usize {
    for slot in out.iter_mut() {
        *slot = false;
    }

    let n = step_count.min(MAX_STEP_COUNT);
    if n == 0 {
        return 0;
    }

    match preset {
        QuickFillPreset::Every2Steps => {
            for (idx, slot) in out.iter_mut().enumerate().take(n) {
                *slot = idx % 2 == 0;
            }
        }
        QuickFillPreset::FourOnFloor => {
            for (idx, slot) in out.iter_mut().enumerate().take(n) {
                *slot = idx % 4 == 0;
            }
        }
        QuickFillPreset::BackbeatSnare => {
            for (idx, slot) in out.iter_mut().enumerate().take(n) {
                *slot = idx % 8 == 4;
            }
        }
        QuickFillPreset::Clear => {}
        QuickFillPreset::Invert => {
            for idx in 0..n {
                out[idx] = !current[idx];
            }
        }
        QuickFillPreset::ShiftLeft => {
            for idx in 0..n {
                out[idx] = current[(idx + 1) % n];
            }
        }
        QuickFillPreset::ShiftRight => {
            for idx in 0..n {
                out[(idx + 1) % n] = current[idx];
            }
        }
    }

    n
}

pub fn extract_active_mask(
    cells: &[StepCellView; MAX_STEP_COUNT],
    step_count: usize,
    out: &mut [bool; MAX_STEP_COUNT],
) -> usize {
    for slot in out.iter_mut() {
        *slot = false;
    }
    let n = step_count.min(MAX_STEP_COUNT);
    for idx in 0..n {
        out[idx] = cells[idx].active;
    }
    n
}

pub fn apply_quick_fill_to_cells(
    cells: &mut [StepCellView; MAX_STEP_COUNT],
    step_count: usize,
    preset: QuickFillPreset,
) {
    let n = step_count.min(MAX_STEP_COUNT);
    if n == 0 {
        return;
    }

    match preset {
        QuickFillPreset::ShiftLeft => {
            if n > 1 {
                cells[..n].rotate_left(1);
            }
        }
        QuickFillPreset::ShiftRight => {
            if n > 1 {
                cells[..n].rotate_right(1);
            }
        }
        _ => {
            let mut current = [false; MAX_STEP_COUNT];
            let mut next = [false; MAX_STEP_COUNT];
            extract_active_mask(cells, n, &mut current);
            apply_quick_fill_mask(n, preset, &current, &mut next);
            for idx in 0..n {
                cells[idx].active = next[idx];
            }
        }
    }
}

pub fn apply_euclidean_to_cells(
    cells: &mut [StepCellView; MAX_STEP_COUNT],
    step_count: usize,
    steps: usize,
    pulses: usize,
    rotation: usize,
) -> usize {
    let n = step_count.min(MAX_STEP_COUNT);
    if n == 0 {
        return 0;
    }
    let effective_steps = steps.clamp(1, n);
    let mut pattern = [false; MAX_STEP_COUNT];
    let len = generate_euclidean_pattern(effective_steps, pulses, rotation, &mut pattern);
    for idx in 0..n {
        cells[idx].active = idx < len && pattern[idx];
    }
    len
}
