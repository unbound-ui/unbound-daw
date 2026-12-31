mod types;

#[cfg(test)]
mod tests;

pub use types::{
    AccentLevel, ClickCueTimeline, ClickSection, ClickSubdivision, ClickTimelineError,
    CuePromptEvent, CuePromptKind, MAX_CLICK_BPM, MAX_TIME_SIG_NUMERATOR, MIN_CLICK_BPM,
};

impl ClickSection {
    pub fn end_bar(&self) -> u32 {
        self.start_bar.saturating_add(self.bar_count)
    }

    pub fn contains_bar(&self, bar: u32) -> bool {
        bar >= self.start_bar && bar < self.end_bar()
    }

    pub fn is_drop_click_bar(&self, bar: u32) -> bool {
        self.contains_bar(bar) && self.drop_click_bars.contains(&bar)
    }
}

impl ClickCueTimeline {
    pub fn validate(&self) -> Result<(), ClickTimelineError> {
        let mut ordered_sections: Vec<&ClickSection> = self.sections.values().collect();
        ordered_sections.sort_by_key(|section| section.start_bar);

        let mut prev_end: Option<u32> = None;
        for section in ordered_sections {
            if !section.bpm.is_finite() || !(MIN_CLICK_BPM..=MAX_CLICK_BPM).contains(&section.bpm) {
                return Err(ClickTimelineError::InvalidBpm);
            }
            if !is_valid_time_signature(section.time_sig_num, section.time_sig_den) {
                return Err(ClickTimelineError::InvalidTimeSignature);
            }
            if section.accent_pattern.is_empty() {
                return Err(ClickTimelineError::EmptyAccentPattern);
            }
            if let Some(end) = prev_end
                && section.start_bar < end
            {
                return Err(ClickTimelineError::OverlappingSection {
                    bar: section.start_bar,
                });
            }
            let section_end = section.end_bar();
            prev_end = Some(match prev_end {
                Some(existing) if existing > section_end => existing,
                _ => section_end,
            });
        }

        for cue in self.cues.values() {
            let Some(section) = self.section_at_bar(cue.bar) else {
                return Err(ClickTimelineError::CueOutOfRange {
                    cue_id: cue.cue_id.clone(),
                });
            };
            if !cue.beat.is_finite() || cue.beat < 0.0 || cue.beat > f64::from(section.time_sig_num)
            {
                return Err(ClickTimelineError::CueOutOfRange {
                    cue_id: cue.cue_id.clone(),
                });
            }
        }

        Ok(())
    }

    pub fn section_at_bar(&self, bar: u32) -> Option<&ClickSection> {
        self.sections
            .values()
            .find(|section| section.contains_bar(bar))
    }

    pub fn is_drop_click_at_bar(&self, bar: u32) -> bool {
        self.section_at_bar(bar)
            .is_some_and(|section| section.is_drop_click_bar(bar))
    }

    pub fn cues_in_bar_range(&self, start_bar: u32, end_bar: u32) -> Vec<&CuePromptEvent> {
        if start_bar > end_bar {
            return Vec::new();
        }
        let mut matched: Vec<&CuePromptEvent> = self
            .cues
            .values()
            .filter(|cue| cue.bar >= start_bar && cue.bar <= end_bar)
            .collect();
        matched.sort_by(|a, b| {
            a.bar
                .cmp(&b.bar)
                .then_with(|| a.beat.total_cmp(&b.beat))
                .then_with(|| a.cue_id.cmp(&b.cue_id))
        });
        matched
    }

    pub fn total_bars(&self) -> u32 {
        self.sections
            .values()
            .map(|section| section.bar_count)
            .fold(0u32, u32::saturating_add)
    }
}

fn is_valid_time_signature(num: u8, den: u8) -> bool {
    (1..=MAX_TIME_SIG_NUMERATOR).contains(&num) && matches!(den, 1 | 2 | 4 | 8 | 16 | 32)
}
