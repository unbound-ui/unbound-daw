use serde::{Deserialize, Serialize};

use crate::model::{BusKind, Project};

use super::commercial::{
    CommercialBuildOptions, build_commercial_project_with_options, commercial_template_descriptor,
};
use super::types::{
    CommercialTemplateId, LoudnessScenario, MAX_WIZARD_BPM_MILLI, MIN_WIZARD_BPM_MILLI, MusicalKey,
    MusicalScale, TemplateStudioError,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickStartWizardConfig {
    pub project_name: String,
    pub genre: CommercialTemplateId,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: MusicalKey,
    pub musical_scale: MusicalScale,
    pub loudness_scenario: LoudnessScenario,
    pub enable_group_buses: bool,
    pub enable_reverb_send: bool,
    pub enable_delay_send: bool,
    pub enable_master_protection_chain: bool,
}

impl QuickStartWizardConfig {
    pub fn for_genre(genre: CommercialTemplateId) -> Self {
        let desc = commercial_template_descriptor(genre);
        Self {
            project_name: format!("{} 起步工程", desc.name),
            genre,
            bpm_milli: desc.default_bpm_milli,
            time_sig_numerator: desc.time_sig_numerator,
            time_sig_denominator: desc.time_sig_denominator,
            musical_key: desc.musical_key,
            musical_scale: desc.musical_scale,
            loudness_scenario: desc.loudness_scenario,
            enable_group_buses: true,
            enable_reverb_send: true,
            enable_delay_send: true,
            enable_master_protection_chain: true,
        }
    }

    pub fn validate(&self) -> Result<(), TemplateStudioError> {
        if self.project_name.trim().is_empty() {
            return Err(TemplateStudioError::EmptyTemplateName);
        }
        if !(MIN_WIZARD_BPM_MILLI..=MAX_WIZARD_BPM_MILLI).contains(&self.bpm_milli) {
            return Err(TemplateStudioError::InvalidBpmMilli(self.bpm_milli));
        }
        if self.time_sig_numerator == 0
            || self.time_sig_numerator > 16
            || !matches!(self.time_sig_denominator, 2 | 4 | 8 | 16)
        {
            return Err(TemplateStudioError::InvalidTimeSignature {
                numerator: self.time_sig_numerator,
                denominator: self.time_sig_denominator,
            });
        }
        Ok(())
    }
}

impl Default for QuickStartWizardConfig {
    fn default() -> Self {
        Self::for_genre(CommercialTemplateId::ModernPopHybrid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardTrackPreviewItem {
    pub name: String,
    pub target_bus_name: String,
    pub color_index: u8,
    pub send_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardBusPreviewItem {
    pub name: String,
    pub kind: BusKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardPreviewSummary {
    pub project_name: String,
    pub genre_name: String,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: MusicalKey,
    pub musical_scale: MusicalScale,
    pub loudness_scenario: LoudnessScenario,
    pub tracks: Vec<WizardTrackPreviewItem>,
    pub group_buses: Vec<WizardBusPreviewItem>,
    pub return_buses: Vec<WizardBusPreviewItem>,
    pub has_master_protection_chain: bool,
}

pub fn preview_quick_start(
    config: &QuickStartWizardConfig,
) -> Result<WizardPreviewSummary, TemplateStudioError> {
    config.validate()?;
    let desc = commercial_template_descriptor(config.genre);

    let group_buses: Vec<WizardBusPreviewItem> = if config.enable_group_buses {
        desc.group_buses
            .iter()
            .map(|bus| WizardBusPreviewItem {
                name: bus.name.to_owned(),
                kind: BusKind::Group,
            })
            .collect()
    } else {
        Vec::new()
    };

    let return_buses: Vec<WizardBusPreviewItem> = desc
        .return_buses
        .iter()
        .filter(|bus| {
            if bus.is_delay {
                config.enable_delay_send
            } else {
                config.enable_reverb_send
            }
        })
        .map(|bus| WizardBusPreviewItem {
            name: bus.name.to_owned(),
            kind: BusKind::Return,
        })
        .collect();

    let has_reverb = config.enable_reverb_send && desc.return_buses.iter().any(|b| !b.is_delay);
    let has_delay = config.enable_delay_send && desc.return_buses.iter().any(|b| b.is_delay);

    let tracks = desc
        .tracks
        .iter()
        .map(|track| {
            let target_bus_name = if config.enable_group_buses {
                desc.group_buses
                    .get(track.group_bus_index)
                    .map_or_else(|| "主输出总线".to_owned(), |g| g.name.to_owned())
            } else {
                "主输出总线".to_owned()
            };
            let mut send_count = 0;
            if has_reverb && track.send_reverb_db_tenths.is_some() {
                send_count += 1;
            }
            if has_delay && track.send_delay_db_tenths.is_some() {
                send_count += 1;
            }
            WizardTrackPreviewItem {
                name: track.name.to_owned(),
                target_bus_name,
                color_index: track.color_index,
                send_count,
            }
        })
        .collect();

    Ok(WizardPreviewSummary {
        project_name: config.project_name.trim().to_owned(),
        genre_name: desc.name.to_owned(),
        bpm_milli: config.bpm_milli,
        time_sig_numerator: config.time_sig_numerator,
        time_sig_denominator: config.time_sig_denominator,
        musical_key: config.musical_key,
        musical_scale: config.musical_scale,
        loudness_scenario: config.loudness_scenario,
        tracks,
        group_buses,
        return_buses,
        has_master_protection_chain: config.enable_master_protection_chain,
    })
}

pub fn generate_quick_start_project(
    config: &QuickStartWizardConfig,
) -> Result<Project, TemplateStudioError> {
    config.validate()?;
    let desc = commercial_template_descriptor(config.genre);
    build_commercial_project_with_options(
        desc,
        CommercialBuildOptions {
            project_name: config.project_name.trim(),
            bpm_milli: config.bpm_milli,
            time_sig_numerator: config.time_sig_numerator,
            time_sig_denominator: config.time_sig_denominator,
            musical_key: config.musical_key,
            musical_scale: config.musical_scale,
            loudness_scenario: config.loudness_scenario,
            enable_group_buses: config.enable_group_buses,
            enable_reverb_send: config.enable_reverb_send,
            enable_delay_send: config.enable_delay_send,
            enable_master_protection_chain: config.enable_master_protection_chain,
        },
    )
}
