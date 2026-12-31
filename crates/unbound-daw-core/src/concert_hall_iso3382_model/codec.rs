use super::types::{ConcertHallIso3382Model, HallModelError, HallUsageClass, OCTAVE_BAND_COUNT};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn push_str(buf: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_quantized_f64(buf: &mut Vec<u8>, value: f64) {
    let scaled = (value * 1_000_000.0).round() as i64;
    buf.extend_from_slice(&scaled.to_le_bytes());
}

fn push_band_array(buf: &mut Vec<u8>, values: &[f64; OCTAVE_BAND_COUNT]) {
    for &value in values {
        push_quantized_f64(buf, value);
    }
}

fn usage_discriminant(usage: HallUsageClass) -> u8 {
    match usage {
        HallUsageClass::SymphonyHall => 1,
        HallUsageClass::OperaHouse => 2,
        HallUsageClass::ChamberMusicHall => 3,
        HallUsageClass::LectureAuditorium => 4,
        HallUsageClass::MultiPurposeTheater => 5,
        HallUsageClass::OpenPlanOffice => 6,
    }
}

fn encode_canonical_payload(model: &ConcertHallIso3382Model) -> Vec<u8> {
    let mut buf = Vec::with_capacity(256 + model.points.len() * 512);
    buf.extend_from_slice(&model.schema_version.to_le_bytes());
    push_str(&mut buf, &model.geometry.hall_name);
    buf.push(usage_discriminant(model.geometry.usage));
    push_quantized_f64(&mut buf, model.geometry.length_m);
    push_quantized_f64(&mut buf, model.geometry.width_m);
    push_quantized_f64(&mut buf, model.geometry.height_m);
    push_quantized_f64(&mut buf, model.geometry.volume_m3);
    push_quantized_f64(&mut buf, model.geometry.surface_area_m2);
    buf.extend_from_slice(&model.geometry.seat_count.to_le_bytes());

    buf.extend_from_slice(&(model.points.len() as u64).to_le_bytes());
    for (&key, point) in &model.points {
        buf.extend_from_slice(&key.to_le_bytes());
        buf.extend_from_slice(&point.point_id.to_le_bytes());
        push_str(&mut buf, &point.zone_label);
        buf.push(point.source_index);
        for coord in point.position_m {
            push_quantized_f64(&mut buf, coord);
        }
        push_band_array(&mut buf, &point.metrics.edt_s);
        push_band_array(&mut buf, &point.metrics.t20_s);
        push_band_array(&mut buf, &point.metrics.t30_s);
        push_band_array(&mut buf, &point.metrics.c80_db);
        push_band_array(&mut buf, &point.metrics.d50_ratio);
        push_band_array(&mut buf, &point.metrics.ts_ms);
        push_band_array(&mut buf, &point.metrics.strength_g_db);
        push_band_array(&mut buf, &point.metrics.lateral_lf80);
        push_band_array(&mut buf, &point.metrics.inr_db);
        push_band_array(&mut buf, &point.metrics.regression_r2);
        push_quantized_f64(&mut buf, point.indirect_sti);
    }
    buf
}

impl ConcertHallIso3382Model {
    pub fn recompute_checksum(&mut self) -> Result<u64, HallModelError> {
        let raw = encode_canonical_payload(self);
        let digest = fnv1a_64(&raw);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), HallModelError> {
        let expected = self.checksum_fnv1a_64;
        let actual = fnv1a_64(&encode_canonical_payload(self));
        if actual != expected {
            return Err(HallModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn export_extra_field_json(&self) -> Result<String, HallModelError> {
        self.validate()?;
        self.verify_checksum()?;
        serde_json::to_string(self).map_err(|err| HallModelError::CodecFailed(err.to_string()))
    }

    pub fn import_extra_field_json(payload: &str) -> Result<Self, HallModelError> {
        let parsed: Self = serde_json::from_str(payload)
            .map_err(|err| HallModelError::CodecFailed(err.to_string()))?;
        parsed.validate()?;
        parsed.verify_checksum()?;
        Ok(parsed)
    }
}
