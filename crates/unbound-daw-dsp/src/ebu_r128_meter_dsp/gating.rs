use super::config::{
    ABSOLUTE_GATE_LUFS, BS1770_OFFSET_DB, INTEGRATED_RELATIVE_GATE_LU, LRA_RELATIVE_GATE_LU,
    SILENCE_FLOOR_LUFS,
};

const HIST_MIN_LUFS: f64 = -70.0;
const HIST_MAX_LUFS: f64 = 30.0;
const HIST_BINS_PER_LU: usize = 100;
const HIST_BIN_COUNT: usize = ((HIST_MAX_LUFS - HIST_MIN_LUFS) as usize) * HIST_BINS_PER_LU;

#[inline]
pub fn energy_to_lufs(energy: f64) -> f64 {
    if !energy.is_finite() || energy <= 1e-12 {
        SILENCE_FLOOR_LUFS
    } else {
        (BS1770_OFFSET_DB + 10.0 * energy.log10()).max(SILENCE_FLOOR_LUFS)
    }
}

#[inline]
pub fn lufs_to_energy(lufs: f64) -> f64 {
    if !lufs.is_finite() {
        0.0
    } else {
        10.0_f64.powf((lufs - BS1770_OFFSET_DB) / 10.0)
    }
}

#[inline]
fn lufs_to_hist_bin(lufs: f64) -> usize {
    let scaled = ((lufs - HIST_MIN_LUFS) * (HIST_BINS_PER_LU as f64)).floor();
    if scaled <= 0.0 {
        0
    } else {
        (scaled as usize).min(HIST_BIN_COUNT - 1)
    }
}

#[inline]
fn hist_bin_center_lufs(bin: usize) -> f64 {
    HIST_MIN_LUFS + ((bin as f64) + 0.5) / (HIST_BINS_PER_LU as f64)
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = p.clamp(0.0, 1.0) * ((sorted.len() - 1) as f64);
    let low = (pos.floor() as usize).min(sorted.len() - 1);
    let high = (low + 1).min(sorted.len() - 1);
    let frac = pos - (low as f64);
    sorted[low] + (sorted[high] - sorted[low]) * frac
}

#[derive(Debug, Clone)]
pub struct DualGateIntegrated {
    abs_gate_energy: f64,
    abs_energy_sum: f64,
    abs_block_count: u64,
    exact_energies: Vec<f64>,
    overflowed: bool,
    hist_counts: Vec<u32>,
    hist_energy_sums: Vec<f64>,
    cached_lufs: f64,
    cached_valid_blocks: u64,
}

impl DualGateIntegrated {
    pub fn new(max_exact_blocks: usize) -> Self {
        let cap = max_exact_blocks.max(1);
        Self {
            abs_gate_energy: lufs_to_energy(ABSOLUTE_GATE_LUFS),
            abs_energy_sum: 0.0,
            abs_block_count: 0,
            exact_energies: Vec::with_capacity(cap),
            overflowed: false,
            hist_counts: vec![0_u32; HIST_BIN_COUNT],
            hist_energy_sums: vec![0.0_f64; HIST_BIN_COUNT],
            cached_lufs: SILENCE_FLOOR_LUFS,
            cached_valid_blocks: 0,
        }
    }

    pub fn reset(&mut self) {
        self.abs_energy_sum = 0.0;
        self.abs_block_count = 0;
        self.exact_energies.clear();
        self.overflowed = false;
        self.hist_counts.fill(0);
        self.hist_energy_sums.fill(0.0);
        self.cached_lufs = SILENCE_FLOOR_LUFS;
        self.cached_valid_blocks = 0;
    }

    pub fn push_block_energy(&mut self, energy: f64) {
        if !energy.is_finite() || energy <= self.abs_gate_energy {
            return;
        }
        self.abs_energy_sum += energy;
        self.abs_block_count += 1;

        let lufs = energy_to_lufs(energy);
        let bin = lufs_to_hist_bin(lufs);
        self.hist_counts[bin] = self.hist_counts[bin].saturating_add(1);
        self.hist_energy_sums[bin] += energy;

        if !self.overflowed {
            if self.exact_energies.len() < self.exact_energies.capacity() {
                self.exact_energies.push(energy);
            } else {
                self.overflowed = true;
            }
        }

        self.recompute();
    }

    fn recompute(&mut self) {
        if self.abs_block_count == 0 {
            self.cached_lufs = SILENCE_FLOOR_LUFS;
            self.cached_valid_blocks = 0;
            return;
        }
        let mean_abs_energy = self.abs_energy_sum / (self.abs_block_count as f64);
        let rel_gate_lufs = energy_to_lufs(mean_abs_energy) + INTEGRATED_RELATIVE_GATE_LU;
        let rel_gate_energy = lufs_to_energy(rel_gate_lufs);

        if !self.overflowed {
            let mut sum = 0.0;
            let mut count = 0_u64;
            for &e in &self.exact_energies {
                if e > rel_gate_energy {
                    sum += e;
                    count += 1;
                }
            }
            if count > 0 {
                self.cached_lufs = energy_to_lufs(sum / (count as f64));
                self.cached_valid_blocks = count;
            } else {
                self.cached_lufs = SILENCE_FLOOR_LUFS;
                self.cached_valid_blocks = 0;
            }
        } else {
            let mut sum = 0.0;
            let mut count = 0_u64;
            for bin in 0..HIST_BIN_COUNT {
                let c = self.hist_counts[bin];
                if c > 0 && hist_bin_center_lufs(bin) > rel_gate_lufs {
                    sum += self.hist_energy_sums[bin];
                    count += u64::from(c);
                }
            }
            if count > 0 {
                self.cached_lufs = energy_to_lufs(sum / (count as f64));
                self.cached_valid_blocks = count;
            } else {
                self.cached_lufs = SILENCE_FLOOR_LUFS;
                self.cached_valid_blocks = 0;
            }
        }
    }

    pub const fn integrated_lufs(&self) -> f64 {
        self.cached_lufs
    }

    pub const fn valid_blocks(&self) -> u64 {
        self.cached_valid_blocks
    }
}

#[derive(Debug, Clone)]
pub struct EbuTech3342Lra {
    abs_gate_energy: f64,
    abs_energy_sum: f64,
    abs_block_count: u64,
    exact_energies: Vec<f64>,
    scratch_lufs: Vec<f64>,
    overflowed: bool,
    hist_counts: Vec<u32>,
    cached_lra_lu: f64,
    cached_valid_blocks: u64,
}

impl EbuTech3342Lra {
    pub fn new(max_exact_blocks: usize) -> Self {
        let cap = max_exact_blocks.max(1);
        Self {
            abs_gate_energy: lufs_to_energy(ABSOLUTE_GATE_LUFS),
            abs_energy_sum: 0.0,
            abs_block_count: 0,
            exact_energies: Vec::with_capacity(cap),
            scratch_lufs: Vec::with_capacity(cap),
            overflowed: false,
            hist_counts: vec![0_u32; HIST_BIN_COUNT],
            cached_lra_lu: 0.0,
            cached_valid_blocks: 0,
        }
    }

    pub fn reset(&mut self) {
        self.abs_energy_sum = 0.0;
        self.abs_block_count = 0;
        self.exact_energies.clear();
        self.scratch_lufs.clear();
        self.overflowed = false;
        self.hist_counts.fill(0);
        self.cached_lra_lu = 0.0;
        self.cached_valid_blocks = 0;
    }

    pub fn push_short_term_energy(&mut self, energy: f64) {
        if !energy.is_finite() || energy <= self.abs_gate_energy {
            return;
        }
        self.abs_energy_sum += energy;
        self.abs_block_count += 1;

        let lufs = energy_to_lufs(energy);
        let bin = lufs_to_hist_bin(lufs);
        self.hist_counts[bin] = self.hist_counts[bin].saturating_add(1);

        if !self.overflowed {
            if self.exact_energies.len() < self.exact_energies.capacity() {
                self.exact_energies.push(energy);
            } else {
                self.overflowed = true;
            }
        }

        self.recompute();
    }

    fn recompute(&mut self) {
        if self.abs_block_count == 0 {
            self.cached_lra_lu = 0.0;
            self.cached_valid_blocks = 0;
            return;
        }
        let mean_abs_energy = self.abs_energy_sum / (self.abs_block_count as f64);
        let rel_gate_lufs = energy_to_lufs(mean_abs_energy) + LRA_RELATIVE_GATE_LU;
        let rel_gate_energy = lufs_to_energy(rel_gate_lufs);

        if !self.overflowed {
            self.scratch_lufs.clear();
            for &e in &self.exact_energies {
                if e > rel_gate_energy && self.scratch_lufs.len() < self.scratch_lufs.capacity() {
                    self.scratch_lufs.push(energy_to_lufs(e));
                }
            }
            let count = self.scratch_lufs.len();
            self.cached_valid_blocks = count as u64;
            if count < 2 {
                self.cached_lra_lu = 0.0;
                return;
            }
            self.scratch_lufs.sort_unstable_by(|a, b| a.total_cmp(b));
            let p10 = percentile_sorted(&self.scratch_lufs, 0.10);
            let p95 = percentile_sorted(&self.scratch_lufs, 0.95);
            self.cached_lra_lu = (p95 - p10).max(0.0);
        } else {
            let mut total = 0_u64;
            for (bin, &count) in self.hist_counts.iter().enumerate() {
                if hist_bin_center_lufs(bin) > rel_gate_lufs {
                    total += u64::from(count);
                }
            }
            self.cached_valid_blocks = total;
            if total < 2 {
                self.cached_lra_lu = 0.0;
                return;
            }
            let target_p10 = ((total as f64) * 0.10).ceil().max(1.0) as u64;
            let target_p95 = ((total as f64) * 0.95).ceil().max(1.0) as u64;
            let mut cum = 0_u64;
            let mut p10 = HIST_MIN_LUFS;
            let mut p95 = HIST_MIN_LUFS;
            let mut found_p10 = false;
            for (bin, &count) in self.hist_counts.iter().enumerate() {
                let center = hist_bin_center_lufs(bin);
                if center <= rel_gate_lufs {
                    continue;
                }
                let c = u64::from(count);
                if c == 0 {
                    continue;
                }
                cum += c;
                if !found_p10 && cum >= target_p10 {
                    p10 = center;
                    found_p10 = true;
                }
                if cum >= target_p95 {
                    p95 = center;
                    break;
                }
            }
            self.cached_lra_lu = (p95 - p10).max(0.0);
        }
    }

    pub const fn lra_lu(&self) -> f64 {
        self.cached_lra_lu
    }

    pub const fn valid_blocks(&self) -> u64 {
        self.cached_valid_blocks
    }
}
