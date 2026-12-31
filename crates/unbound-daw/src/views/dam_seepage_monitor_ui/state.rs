#[derive(Debug, Clone, PartialEq)]
pub struct DamSeepageMonitorViewState {
    pub dam_name_zh: String,
    pub reservoir_level_m: f32,
    pub seepage_flow_l_s: f32,
    pub current_b_value: f32,
    pub shear_crack_ratio: f32,
    pub ae_triggered: bool,
    pub piping_active: bool,
    pub spectrum_bins_norm: Vec<f32>,
}

impl DamSeepageMonitorViewState {
    pub fn empty() -> Self {
        Self {
            dam_name_zh: String::from("待接入水利枢纽大坝"),
            reservoir_level_m: 0.0,
            seepage_flow_l_s: 0.0,
            current_b_value: 0.0,
            shear_crack_ratio: 0.0,
            ae_triggered: false,
            piping_active: false,
            spectrum_bins_norm: Vec::new(),
        }
    }
}
