pub const LINE_ARRAY_COVERAGE_MAX_PRIMITIVES: usize = 1150;
pub const MAX_DISPLAY_CABINETS: usize = 24;
pub const MAX_DISPLAY_PROBES: usize = 64;
pub const MAX_DISPLAY_POLAR_BINS: usize = 72;
pub const MIN_SPLAY_DEG: f32 = 0.0;
pub const MAX_SPLAY_DEG: f32 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverageCabinetVm {
    pub index: u8,
    pub pos_x_m: f32,
    pub pos_z_m: f32,
    pub splay_deg: f32,
    pub cumulative_tilt_deg: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverageProbeVm {
    pub distance_x_m: f32,
    pub ear_z_m: f32,
    pub spl_1khz_db: f32,
    pub spl_8khz_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarBinVm {
    pub azimuth_deg: f32,
    pub spl_rel_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineArrayCoverageViewState {
    pub venue_name: String,
    pub trim_height_m: f32,
    pub total_weight_kg: f32,
    pub safety_factor: f32,
    pub load_compliant: bool,
    pub selected_cabinet: Option<u8>,
    pub front_to_back_ratio_db: f32,
    pub uniformity_std_dev_db: f32,
    pub cabinets: Vec<CoverageCabinetVm>,
    pub probes: Vec<CoverageProbeVm>,
    pub polar_bins: Vec<PolarBinVm>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineArrayCoverageAction {
    SelectCabinet { index: u8 },
    AdjustCabinetSplay { index: u8, delta_deg: f32 },
    TriggerAutoOptimizeSplay,
    CycleSubTopology,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineArrayCoverageRenderReport {
    pub primitive_count: usize,
    pub within_budget: bool,
}

#[must_use]
fn sanitize_f32(value: f32, fallback: f32, min_v: f32, max_v: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        fallback
    }
}

#[must_use]
pub fn synthesize_polar_bins_for_slot(slot: u8, count: usize) -> (Vec<PolarBinVm>, f32) {
    let n = count.clamp(1, MAX_DISPLAY_POLAR_BINS);
    let mut bins = Vec::with_capacity(n);
    let mode = slot % 3;
    let mut front_db = -60.0f32;
    let mut rear_db = -60.0f32;
    let mut i = 0usize;
    while i < n {
        let az = (i as f32) * (360.0 / n as f32);
        let rad = az.to_radians();
        let gain = match mode {
            0 => (0.5 + 0.5 * rad.cos()).max(0.05),
            1 => {
                let phase = 1.85 * (1.0 - rad.cos());
                let mag = ((4.0 * 0.5 * phase).sin() / (4.0 * (0.5 * phase).sin().max(0.001)))
                    .abs()
                    .clamp(0.06, 1.0);
                let front_bias = 0.65 + 0.35 * rad.cos();
                (mag * front_bias).max(0.06)
            }
            _ => (0.78 + 0.22 * rad.cos().abs()).max(0.25),
        };
        let spl_rel_db = (20.0 * gain.log10()).clamp(-36.0, 0.0);
        if az <= 15.0 || az >= 345.0 {
            if spl_rel_db > front_db {
                front_db = spl_rel_db;
            }
        }
        if (150.0..=210.0).contains(&az) {
            if spl_rel_db > rear_db {
                rear_db = spl_rel_db;
            }
        }
        bins.push(PolarBinVm {
            azimuth_deg: az,
            spl_rel_db,
        });
        i += 1;
    }
    let fbr = (front_db - rear_db).max(0.0);
    (bins, fbr)
}

impl LineArrayCoverageViewState {
    #[must_use]
    pub fn full_load_fixture() -> Self {
        let mut cabinets = Vec::with_capacity(MAX_DISPLAY_CABINETS);
        let mut cum_tilt = 2.0f32;
        let mut x = 0.0f32;
        let mut z = 12.0f32;
        let mut idx = 0usize;
        while idx < MAX_DISPLAY_CABINETS {
            let splay = if idx < 8 {
                1.0
            } else if idx < 16 {
                2.5
            } else {
                4.0
            };
            cum_tilt += splay;
            let tilt_rad = cum_tilt.to_radians();
            x += 0.34 * tilt_rad.sin();
            z -= 0.34 * tilt_rad.cos();
            cabinets.push(CoverageCabinetVm {
                index: idx as u8,
                pos_x_m: x,
                pos_z_m: z.max(1.5),
                splay_deg: splay,
                cumulative_tilt_deg: cum_tilt,
            });
            idx += 1;
        }

        let mut probes = Vec::with_capacity(MAX_DISPLAY_PROBES);
        let mut p = 0usize;
        while p < MAX_DISPLAY_PROBES {
            let dist = 4.0 + (p as f32) * (56.0 / (MAX_DISPLAY_PROBES - 1) as f32);
            let ear_z = if dist < 32.0 {
                1.4
            } else {
                1.4 + (dist - 32.0) * 0.14
            };
            let drop = 20.0 * (dist / 4.0).log10();
            let spl_1k = (108.0 - 0.42 * drop - 0.015 * dist).clamp(76.0, 112.0);
            let air_loss = 0.075 * dist;
            let spl_8k = (spl_1k - 2.0 - air_loss).clamp(64.0, 110.0);
            probes.push(CoverageProbeVm {
                distance_x_m: dist,
                ear_z_m: ear_z,
                spl_1khz_db: spl_1k,
                spl_8khz_db: spl_8k,
            });
            p += 1;
        }

        let (polar_bins, fbr) = synthesize_polar_bins_for_slot(0, MAX_DISPLAY_POLAR_BINS);
        let uniformity = compute_uniformity_std_dev(&probes);

        Self {
            venue_name: String::from("主体育馆扩声区"),
            trim_height_m: 12.0,
            total_weight_kg: 1248.0,
            safety_factor: 8.4,
            load_compliant: true,
            selected_cabinet: Some(0),
            front_to_back_ratio_db: fbr,
            uniformity_std_dev_db: uniformity,
            cabinets,
            probes,
            polar_bins,
        }
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let cab_len = self.cabinets.len().min(MAX_DISPLAY_CABINETS);
        let mut cabinets = Vec::with_capacity(cab_len);
        for c in self.cabinets.iter().take(cab_len) {
            cabinets.push(CoverageCabinetVm {
                index: c.index,
                pos_x_m: sanitize_f32(c.pos_x_m, 0.0, -20.0, 100.0),
                pos_z_m: sanitize_f32(c.pos_z_m, 6.0, 0.0, 50.0),
                splay_deg: sanitize_f32(c.splay_deg, 0.0, MIN_SPLAY_DEG, MAX_SPLAY_DEG),
                cumulative_tilt_deg: sanitize_f32(c.cumulative_tilt_deg, 0.0, -90.0, 180.0),
            });
        }

        let probe_len = self.probes.len().min(MAX_DISPLAY_PROBES);
        let mut probes = Vec::with_capacity(probe_len);
        for p in self.probes.iter().take(probe_len) {
            probes.push(CoverageProbeVm {
                distance_x_m: sanitize_f32(p.distance_x_m, 10.0, 0.0, 200.0),
                ear_z_m: sanitize_f32(p.ear_z_m, 1.4, 0.0, 40.0),
                spl_1khz_db: sanitize_f32(p.spl_1khz_db, 90.0, 40.0, 140.0),
                spl_8khz_db: sanitize_f32(p.spl_8khz_db, 82.0, 40.0, 140.0),
            });
        }

        let polar_len = self.polar_bins.len().min(MAX_DISPLAY_POLAR_BINS);
        let mut polar_bins = Vec::with_capacity(polar_len);
        for b in self.polar_bins.iter().take(polar_len) {
            let az = sanitize_f32(b.azimuth_deg, 0.0, -360.0, 720.0).rem_euclid(360.0);
            polar_bins.push(PolarBinVm {
                azimuth_deg: az,
                spl_rel_db: sanitize_f32(b.spl_rel_db, -18.0, -60.0, 12.0),
            });
        }

        Self {
            venue_name: self.venue_name.clone(),
            trim_height_m: sanitize_f32(self.trim_height_m, 10.0, 0.0, 60.0),
            total_weight_kg: sanitize_f32(self.total_weight_kg, 0.0, 0.0, 50_000.0),
            safety_factor: sanitize_f32(self.safety_factor, 1.0, 0.0, 50.0),
            load_compliant: self.load_compliant,
            selected_cabinet: self.selected_cabinet,
            front_to_back_ratio_db: sanitize_f32(self.front_to_back_ratio_db, 0.0, 0.0, 60.0),
            uniformity_std_dev_db: sanitize_f32(self.uniformity_std_dev_db, 0.0, 0.0, 40.0),
            cabinets,
            probes,
            polar_bins,
        }
    }

    #[must_use]
    pub fn detected_topology_slot(&self) -> u8 {
        if self.front_to_back_ratio_db >= 14.0 {
            0
        } else if self.front_to_back_ratio_db >= 8.0 {
            1
        } else {
            2
        }
    }

    pub fn apply_action(&mut self, action: LineArrayCoverageAction) {
        match action {
            LineArrayCoverageAction::SelectCabinet { index } => {
                if self.cabinets.iter().any(|c| c.index == index) {
                    self.selected_cabinet = Some(index);
                }
            }
            LineArrayCoverageAction::AdjustCabinetSplay { index, delta_deg } => {
                if !delta_deg.is_finite() {
                    return;
                }
                let mut changed = false;
                for cab in &mut self.cabinets {
                    if cab.index == index {
                        cab.splay_deg =
                            (cab.splay_deg + delta_deg).clamp(MIN_SPLAY_DEG, MAX_SPLAY_DEG);
                        changed = true;
                    }
                }
                if changed {
                    self.recompute_cabinet_poses();
                }
            }
            LineArrayCoverageAction::TriggerAutoOptimizeSplay => {
                let len = self.cabinets.len();
                if len == 0 {
                    return;
                }
                let mut idx = 0usize;
                while idx < len {
                    let t = idx as f32 / (len.max(2) - 1) as f32;
                    self.cabinets[idx].splay_deg = (0.75 + 4.25 * t * t).clamp(0.5, 10.0);
                    idx += 1;
                }
                self.recompute_cabinet_poses();
                self.uniformity_std_dev_db = compute_uniformity_std_dev(&self.probes) * 0.72;
            }
            LineArrayCoverageAction::CycleSubTopology => {
                let next_slot = (self.detected_topology_slot() + 1) % 3;
                let count = if self.polar_bins.is_empty() {
                    MAX_DISPLAY_POLAR_BINS
                } else {
                    self.polar_bins.len().min(MAX_DISPLAY_POLAR_BINS)
                };
                let (bins, fbr) = synthesize_polar_bins_for_slot(next_slot, count);
                self.polar_bins = bins;
                self.front_to_back_ratio_db = fbr;
            }
        }
    }

    fn recompute_cabinet_poses(&mut self) {
        let mut cum = 2.0f32;
        let mut x = 0.0f32;
        let mut z = self.trim_height_m.max(2.0);
        for cab in &mut self.cabinets {
            cum += cab.splay_deg;
            let rad = cum.to_radians();
            x += 0.34 * rad.sin();
            z -= 0.34 * rad.cos();
            cab.cumulative_tilt_deg = cum;
            cab.pos_x_m = x;
            cab.pos_z_m = z.max(1.5);
        }
    }
}

#[must_use]
pub fn compute_uniformity_std_dev(probes: &[CoverageProbeVm]) -> f32 {
    if probes.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    let mut count = 0usize;
    for p in probes {
        if p.spl_1khz_db.is_finite() {
            sum += p.spl_1khz_db;
            count += 1;
        }
    }
    if count == 0 {
        return 0.0;
    }
    let mean = sum / count as f32;
    let mut var = 0.0f32;
    for p in probes {
        if p.spl_1khz_db.is_finite() {
            let d = p.spl_1khz_db - mean;
            var += d * d;
        }
    }
    (var / count as f32).sqrt()
}
