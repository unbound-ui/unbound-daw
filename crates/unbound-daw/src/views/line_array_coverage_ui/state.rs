use std::f32::consts::PI;

use unbound_ui::math::Rect;

pub const LINE_ARRAY_COVERAGE_MAX_PRIMITIVES: usize = 1150;
pub const MAX_COVERAGE_CABINETS: usize = 24;
pub const MAX_COVERAGE_PROBES: usize = 64;
pub const POLAR_BIN_COUNT: usize = 72;

pub const MIN_SPLAY_DEG: f32 = 0.0;
pub const MAX_SPLAY_DEG: f32 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubTopologyPreset {
    EndFire,
    Cardioid,
    ElectronicArc,
}

impl SubTopologyPreset {
    pub const ALL: [Self; 3] = [Self::EndFire, Self::Cardioid, Self::ElectronicArc];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::EndFire => Self::Cardioid,
            Self::Cardioid => Self::ElectronicArc,
            Self::ElectronicArc => Self::EndFire,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::EndFire => "端射阵列",
            Self::Cardioid => "心形阵列",
            Self::ElectronicArc => "电子弧形延时",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspensionPreset {
    SinglePoint,
    DualPoint,
    GroundStack,
}

impl SuspensionPreset {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SinglePoint => "单点吊挂",
            Self::DualPoint => "双点前后吊挂",
            Self::GroundStack => "地面堆叠",
        }
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverageLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub rigging_card_rect: Rect,
    pub rigging_plot_rect: Rect,
    pub splay_strip_rect: Rect,
    pub load_bar_rect: Rect,
    pub polar_card_rect: Rect,
    pub polar_plot_rect: Rect,
    pub auto_optimize_btn_rect: Rect,
    pub topology_btn_rect: Rect,
}

impl CoverageLayoutMetrics {
    #[must_use]
    pub fn compute(root: Rect) -> Self {
        let pad = 12.0;
        let gap = 12.0;
        let header_h = 46.0;
        let inner_w = (root.size.x - pad * 2.0).max(0.0);
        let inner_h = (root.size.y - pad * 2.0 - header_h - gap).max(0.0);

        let header_rect = Rect::new(root.origin.x + pad, root.origin.y + pad, inner_w, header_h);
        let content_y = header_rect.origin.y + header_h + gap;

        let polar_w = (inner_w * 0.36).clamp(220.0, 420.0).min(inner_w * 0.48);
        let rigging_w = (inner_w - polar_w - gap).max(0.0);

        let rigging_card_rect = Rect::new(root.origin.x + pad, content_y, rigging_w, inner_h);
        let polar_card_rect = Rect::new(
            rigging_card_rect.origin.x + rigging_w + gap,
            content_y,
            polar_w,
            inner_h,
        );

        let card_pad = 12.0;
        let card_hdr = 28.0;
        let splay_h = (inner_h * 0.19).clamp(48.0, 86.0);
        let load_h = 28.0;
        let section_gap = 8.0;

        let rigging_plot_h =
            (inner_h - card_hdr - card_pad - splay_h - load_h - section_gap * 2.0).max(40.0);
        let rigging_plot_rect = Rect::new(
            rigging_card_rect.origin.x + card_pad,
            rigging_card_rect.origin.y + card_hdr,
            (rigging_w - card_pad * 2.0).max(0.0),
            rigging_plot_h,
        );
        let splay_strip_rect = Rect::new(
            rigging_plot_rect.origin.x,
            rigging_plot_rect.origin.y + rigging_plot_h + section_gap,
            rigging_plot_rect.size.x,
            splay_h,
        );
        let load_bar_rect = Rect::new(
            rigging_plot_rect.origin.x,
            splay_strip_rect.origin.y + splay_h + section_gap,
            rigging_plot_rect.size.x,
            load_h,
        );

        let polar_plot_rect = Rect::new(
            polar_card_rect.origin.x + card_pad,
            polar_card_rect.origin.y + card_hdr,
            (polar_w - card_pad * 2.0).max(0.0),
            (inner_h - card_hdr - card_pad - 30.0).max(40.0),
        );

        let btn_w = 104.0;
        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let topology_btn_rect = Rect::new(
            (header_rect.origin.x + header_rect.size.x - btn_w - 10.0).max(header_rect.origin.x),
            btn_y,
            btn_w,
            btn_h,
        );
        let auto_optimize_btn_rect = Rect::new(
            (topology_btn_rect.origin.x - btn_w - 8.0).max(header_rect.origin.x),
            btn_y,
            btn_w,
            btn_h,
        );

        Self {
            root_rect: root,
            header_rect,
            rigging_card_rect,
            rigging_plot_rect,
            splay_strip_rect,
            load_bar_rect,
            polar_card_rect,
            polar_plot_rect,
            auto_optimize_btn_rect,
            topology_btn_rect,
        }
    }
}

impl LineArrayCoverageViewState {
    #[must_use]
    pub fn sample_full_load() -> Self {
        let mut cabinets = Vec::with_capacity(MAX_COVERAGE_CABINETS);
        let mut cum_tilt = 2.0_f32;
        let mut cur_z = 11.5_f32;
        for i in 0..MAX_COVERAGE_CABINETS {
            let frac = (i as f32) / ((MAX_COVERAGE_CABINETS - 1) as f32);
            let splay = 0.5 + frac * 6.5;
            let rad = cum_tilt.to_radians();
            let pos_x = (1.0 - rad.cos()) * 0.42 * (i as f32) * 0.25;
            cabinets.push(CoverageCabinetVm {
                index: i as u8,
                pos_x_m: pos_x,
                pos_z_m: cur_z,
                splay_deg: splay,
                cumulative_tilt_deg: cum_tilt,
            });
            cum_tilt += splay * 0.55;
            cur_z -= 0.36;
        }

        let mut probes = Vec::with_capacity(MAX_COVERAGE_PROBES);
        for i in 0..MAX_COVERAGE_PROBES {
            let frac = (i as f32) / ((MAX_COVERAGE_PROBES - 1) as f32);
            let dist = 4.0 + frac * 56.0;
            let ear_z = 1.65 + (frac - 0.35).max(0.0) * 6.2;
            let atten = (dist / 4.0).log2() * 3.1;
            let ripple = (frac * PI * 4.0).sin() * 1.1;
            let spl_1k = 109.5 - atten + ripple;
            let air_loss_8k = dist * 0.14;
            let spl_8k = spl_1k - air_loss_8k;
            probes.push(CoverageProbeVm {
                distance_x_m: dist,
                ear_z_m: ear_z,
                spl_1khz_db: spl_1k,
                spl_8khz_db: spl_8k,
            });
        }

        let polar_bins = build_polar_pattern(SubTopologyPreset::Cardioid);

        Self {
            venue_name: String::from("主剧场千人演艺厅"),
            trim_height_m: 12.2,
            total_weight_kg: 1680.0,
            safety_factor: 7.4,
            load_compliant: true,
            selected_cabinet: Some(0),
            front_to_back_ratio_db: 15.8,
            uniformity_std_dev_db: 2.35,
            cabinets,
            probes,
            polar_bins,
        }
    }

    pub fn apply_action(&mut self, action: LineArrayCoverageAction) {
        match action {
            LineArrayCoverageAction::SelectCabinet { index } => {
                if (index as usize) < self.cabinets.len() {
                    self.selected_cabinet = Some(index);
                }
            }
            LineArrayCoverageAction::AdjustCabinetSplay { index, delta_deg } => {
                if !delta_deg.is_finite() {
                    return;
                }
                if let Some(cab) = self.cabinets.iter_mut().find(|item| item.index == index) {
                    cab.splay_deg = (cab.splay_deg + delta_deg).clamp(MIN_SPLAY_DEG, MAX_SPLAY_DEG);
                }
                self.recompute_cumulative_tilts();
            }
            LineArrayCoverageAction::TriggerAutoOptimizeSplay => {
                let count = self.cabinets.len();
                if count > 0 {
                    let denom = (count.saturating_sub(1)).max(1) as f32;
                    for (idx, cab) in self.cabinets.iter_mut().enumerate() {
                        let frac = (idx as f32) / denom;
                        cab.splay_deg =
                            (0.5 + frac * frac * 7.5).clamp(MIN_SPLAY_DEG, MAX_SPLAY_DEG);
                    }
                    self.recompute_cumulative_tilts();
                    self.uniformity_std_dev_db = (self.uniformity_std_dev_db * 0.72).max(1.1);
                }
            }
            LineArrayCoverageAction::CycleSubTopology => {
                let next_fbr = if self.front_to_back_ratio_db >= 14.5 {
                    self.polar_bins = build_polar_pattern(SubTopologyPreset::ElectronicArc);
                    4.2
                } else if self.front_to_back_ratio_db >= 8.0 {
                    self.polar_bins = build_polar_pattern(SubTopologyPreset::Cardioid);
                    15.8
                } else {
                    self.polar_bins = build_polar_pattern(SubTopologyPreset::EndFire);
                    13.4
                };
                self.front_to_back_ratio_db = next_fbr;
            }
        }
    }

    pub fn recompute_cumulative_tilts(&mut self) {
        let mut cum = 2.0_f32;
        for cab in &mut self.cabinets {
            cab.cumulative_tilt_deg = cum;
            if cab.splay_deg.is_finite() {
                cum += cab.splay_deg.clamp(MIN_SPLAY_DEG, MAX_SPLAY_DEG) * 0.55;
            }
        }
    }

    #[must_use]
    pub fn active_topology_preset(&self) -> SubTopologyPreset {
        if self.front_to_back_ratio_db >= 14.5 {
            SubTopologyPreset::Cardioid
        } else if self.front_to_back_ratio_db >= 8.0 {
            SubTopologyPreset::EndFire
        } else {
            SubTopologyPreset::ElectronicArc
        }
    }
}

#[must_use]
pub fn build_polar_pattern(preset: SubTopologyPreset) -> Vec<PolarBinVm> {
    let mut bins = Vec::with_capacity(POLAR_BIN_COUNT);
    for i in 0..POLAR_BIN_COUNT {
        let az_deg = (i as f32) * (360.0 / (POLAR_BIN_COUNT as f32));
        let rad = az_deg.to_radians();
        let spl_rel_db = match preset {
            SubTopologyPreset::Cardioid => {
                let gain = (0.5 + 0.5 * rad.cos()).max(0.08);
                20.0 * gain.log10()
            }
            SubTopologyPreset::EndFire => {
                let gain = (0.58 + 0.42 * rad.cos()).max(0.14);
                20.0 * gain.log10()
            }
            SubTopologyPreset::ElectronicArc => {
                let gain = (0.76 + 0.24 * rad.cos()).max(0.32);
                20.0 * gain.log10()
            }
        };
        bins.push(PolarBinVm {
            azimuth_deg: az_deg,
            spl_rel_db: spl_rel_db.clamp(-24.0, 0.0),
        });
    }
    bins
}
