use std::collections::BTreeMap;

use super::types::{
    BIOACOUSTIC_CATALOG_SCHEMA_VERSION, BioacousticCatalogError, BioacousticSpeciesCatalog,
    MonitoringSiteProfile, SpeciesCallRecord, SpeciesVocalSignature, TaxonClass, VerificationState,
};

pub(crate) fn validate_species_signature(
    sig: &SpeciesVocalSignature,
) -> Result<(), BioacousticCatalogError> {
    if sig.species_id.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_SPECIES_ID",
            "物种编号不能为空",
        ));
    }
    if sig.scientific_name.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_SCIENTIFIC_NAME",
            "物种拉丁学名不能为空",
        ));
    }
    if sig.common_name_zh.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_COMMON_NAME",
            "物种中文名不能为空",
        ));
    }
    if !sig.min_freq_hz.is_finite()
        || !sig.max_freq_hz.is_finite()
        || !sig.peak_freq_hz.is_finite()
        || !sig.min_snr_db.is_finite()
    {
        return Err(BioacousticCatalogError::new(
            "NON_FINITE_VOCAL_PARAM",
            "物种声学频率与信噪比参数必须为有限浮点数",
        ));
    }
    if sig.min_freq_hz <= 0.0 || sig.min_freq_hz >= sig.max_freq_hz {
        return Err(BioacousticCatalogError::new(
            "INVALID_FREQ_RANGE",
            "物种最低频率必须大于零且严格小于最高频率",
        ));
    }
    if sig.peak_freq_hz < sig.min_freq_hz || sig.peak_freq_hz > sig.max_freq_hz {
        return Err(BioacousticCatalogError::new(
            "INVALID_PEAK_FREQ",
            "物种峰值频率必须位于最低频率与最高频率之间",
        ));
    }
    if sig.min_duration_ms == 0 || sig.min_duration_ms > sig.max_duration_ms {
        return Err(BioacousticCatalogError::new(
            "INVALID_DURATION_RANGE",
            "物种最小时长必须大于零且不大于最大时长",
        ));
    }
    if sig.tags.iter().any(|tag| tag.trim().is_empty()) {
        return Err(BioacousticCatalogError::new(
            "EMPTY_SPECIES_TAG",
            "物种标签不可包含空白项",
        ));
    }
    Ok(())
}

pub(crate) fn validate_site_profile(
    site: &MonitoringSiteProfile,
) -> Result<(), BioacousticCatalogError> {
    if site.site_id.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_SITE_ID",
            "监测样点编号不能为空",
        ));
    }
    if site.site_name_zh.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_SITE_NAME",
            "监测样点中文名称不能为空",
        ));
    }
    if site.habitat_zh.trim().is_empty() {
        return Err(BioacousticCatalogError::new(
            "EMPTY_HABITAT",
            "生境类型描述不能为空",
        ));
    }
    if !site.latitude_deg.is_finite() || !(-90.0..=90.0).contains(&site.latitude_deg) {
        return Err(BioacousticCatalogError::new(
            "INVALID_LATITUDE",
            "监测样点纬度必须位于 -90 到 90 度之间",
        ));
    }
    if !site.longitude_deg.is_finite() || !(-180.0..=180.0).contains(&site.longitude_deg) {
        return Err(BioacousticCatalogError::new(
            "INVALID_LONGITUDE",
            "监测样点经度必须位于 -180 到 180 度之间",
        ));
    }
    if !site.elevation_m.is_finite() || !(-500.0..=9_000.0).contains(&site.elevation_m) {
        return Err(BioacousticCatalogError::new(
            "INVALID_ELEVATION",
            "监测样点海拔必须为有效范围数值（-500 至 9000 米）",
        ));
    }
    if !site.mic_sensitivity_dbfs_per_pa.is_finite() {
        return Err(BioacousticCatalogError::new(
            "INVALID_MIC_SENSITIVITY",
            "麦克风灵敏度必须为有限浮点数",
        ));
    }
    if site.sample_rate_hz == 0 {
        return Err(BioacousticCatalogError::new(
            "INVALID_SAMPLE_RATE",
            "监测样点采样率必须大于零",
        ));
    }
    Ok(())
}

pub(crate) fn validate_call_record(
    catalog: &BioacousticSpeciesCatalog,
    record: &SpeciesCallRecord,
) -> Result<(), BioacousticCatalogError> {
    if record.record_id == 0 {
        return Err(BioacousticCatalogError::new(
            "INVALID_RECORD_ID",
            "叫声记录编号必须大于零",
        ));
    }
    if !catalog.sites.contains_key(&record.site_id) {
        return Err(BioacousticCatalogError::new(
            "MISSING_SITE_REF",
            format!("监测样点编号不存在：{}", record.site_id),
        ));
    }
    if !catalog.species.contains_key(&record.species_id) {
        return Err(BioacousticCatalogError::new(
            "MISSING_SPECIES_REF",
            format!("物种编号不存在：{}", record.species_id),
        ));
    }
    if record.duration_ms == 0 {
        return Err(BioacousticCatalogError::new(
            "INVALID_RECORD_DURATION",
            "叫声持续时长必须大于零毫秒",
        ));
    }
    if !record.peak_freq_hz.is_finite() || record.peak_freq_hz <= 0.0 {
        return Err(BioacousticCatalogError::new(
            "INVALID_RECORD_FREQ",
            "叫声峰值频率必须为正的有限浮点数",
        ));
    }
    if !record.snr_db.is_finite() {
        return Err(BioacousticCatalogError::new(
            "INVALID_RECORD_SNR",
            "叫声信噪比必须为有限浮点数",
        ));
    }
    if !record.confidence.is_finite() || !(0.0..=1.0).contains(&record.confidence) {
        return Err(BioacousticCatalogError::new(
            "INVALID_CONFIDENCE",
            "叫声检测置信度必须位于 0.0 到 1.0 之间",
        ));
    }
    Ok(())
}

impl BioacousticSpeciesCatalog {
    pub(crate) fn validate_all(&self) -> Result<(), BioacousticCatalogError> {
        if self.schema_version != BIOACOUSTIC_CATALOG_SCHEMA_VERSION {
            return Err(BioacousticCatalogError::new(
                "UNSUPPORTED_SCHEMA_VERSION",
                format!("不支持的物种目录架构版本：{}", self.schema_version),
            ));
        }
        for (key, sig) in &self.species {
            if key != &sig.species_id {
                return Err(BioacousticCatalogError::new(
                    "SPECIES_KEY_MISMATCH",
                    format!("物种目录键名与内部编号不一致：{key}"),
                ));
            }
            validate_species_signature(sig)?;
        }
        for (key, site) in &self.sites {
            if key != &site.site_id {
                return Err(BioacousticCatalogError::new(
                    "SITE_KEY_MISMATCH",
                    format!("监测样点键名与内部编号不一致：{key}"),
                ));
            }
            validate_site_profile(site)?;
        }
        for (key, record) in &self.records {
            if *key != record.record_id {
                return Err(BioacousticCatalogError::new(
                    "RECORD_KEY_MISMATCH",
                    format!("叫声记录键名与内部编号不一致：{key}"),
                ));
            }
            validate_call_record(self, record)?;
        }
        Ok(())
    }

    pub fn upsert_species(
        &mut self,
        sig: SpeciesVocalSignature,
    ) -> Result<(), BioacousticCatalogError> {
        validate_species_signature(&sig)?;
        self.species.insert(sig.species_id.clone(), sig);
        self.recompute_checksum();
        Ok(())
    }

    pub fn upsert_site(
        &mut self,
        site: MonitoringSiteProfile,
    ) -> Result<(), BioacousticCatalogError> {
        validate_site_profile(&site)?;
        self.sites.insert(site.site_id.clone(), site);
        self.recompute_checksum();
        Ok(())
    }

    pub fn append_call_record(
        &mut self,
        record: SpeciesCallRecord,
    ) -> Result<(), BioacousticCatalogError> {
        validate_call_record(self, &record)?;
        if self.records.contains_key(&record.record_id) {
            return Err(BioacousticCatalogError::new(
                "DUPLICATE_RECORD_ID",
                format!("叫声记录编号已存在：{}", record.record_id),
            ));
        }
        self.records.insert(record.record_id, record);
        self.recompute_checksum();
        Ok(())
    }

    pub fn update_verification(
        &mut self,
        record_id: u64,
        state: VerificationState,
        note_zh: String,
    ) -> Result<(), BioacousticCatalogError> {
        let Some(record) = self.records.get_mut(&record_id) else {
            return Err(BioacousticCatalogError::new(
                "RECORD_NOT_FOUND",
                format!("未找到待复核的叫声记录编号：{record_id}"),
            ));
        };
        record.state = state;
        record.reviewer_note_zh = note_zh;
        self.recompute_checksum();
        Ok(())
    }

    pub fn count_by_taxon(&self) -> BTreeMap<TaxonClass, usize> {
        let mut counts = BTreeMap::new();
        for sig in self.species.values() {
            let entry = counts.entry(sig.taxon_class).or_insert(0);
            *entry += 1;
        }
        counts
    }
}
