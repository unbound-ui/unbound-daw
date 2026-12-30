use std::collections::BTreeSet;

use super::model::{
    MasterManifestError, MasterManifestValidationReport, MasterQcFinding, MasterTrackSpec,
    QcIssueSeverity, ReleaseMasterManifest,
};
use super::rules::{
    format_spec_rule, validate_isrc, validate_relative_path, validate_sha256_hex, validate_upc_ean,
};

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9 + 63) & !63);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let offset = i * 4;
            *slot = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        for byte in word.to_be_bytes() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

pub fn compute_manifest_digest(manifest: &ReleaseMasterManifest) -> String {
    let mut canonical = String::new();
    canonical.push_str(&format!(
        "v={}|id={}|album={}|artist={}|upc={}|state={}\n",
        manifest.schema_version,
        manifest.release_id,
        manifest.album_title,
        manifest.artist_name,
        manifest.upc_ean.as_deref().unwrap_or(""),
        manifest.sign_off_state.code(),
    ));
    for fmt in &manifest.target_formats {
        canonical.push_str("fmt=");
        canonical.push_str(fmt.code());
        canonical.push('\n');
    }
    let mut sorted_tracks: Vec<&MasterTrackSpec> = manifest.tracks.iter().collect();
    sorted_tracks.sort_by(|a, b| a.track_id.cmp(&b.track_id));
    for track in sorted_tracks {
        canonical.push_str(&format!(
            "t={}|n={}|title={}|isrc={}|fmt={}|sr={}|bd={}|ch={}|len={}|hs={}|ts={}|lufs={:08x}|tp={:08x}|lra={:08x}|dc={:08x}|clip={}|sha={}|path={}\n",
            track.track_id,
            track.track_number,
            track.title,
            track.isrc.as_deref().unwrap_or(""),
            track.format.code(),
            track.sample_rate_hz,
            track.bit_depth,
            track.channel_count,
            track.duration_frames,
            track.head_silence_ms,
            track.tail_silence_ms,
            track.integrated_lufs.to_bits(),
            track.true_peak_dbtp.to_bits(),
            track.lra_lu.to_bits(),
            track.dc_offset_abs.to_bits(),
            track.clipped_samples,
            track.sha256_hex,
            track.relative_path,
        ));
    }
    for (k, v) in &manifest.metadata {
        canonical.push_str("meta=");
        canonical.push_str(k);
        canonical.push('=');
        canonical.push_str(v);
        canonical.push('\n');
    }
    sha256_hex(canonical.as_bytes())
}

fn push_finding(
    findings: &mut Vec<MasterQcFinding>,
    code: &str,
    track_id: Option<&str>,
    severity: QcIssueSeverity,
    message_zh: String,
) {
    findings.push(MasterQcFinding {
        code: code.to_string(),
        track_id: track_id.map(str::to_string),
        severity,
        message_zh,
    });
}

fn has_allowed_extension(path: &str, allowed: &[&str]) -> bool {
    let Some(ext) = path.rsplit('.').next() else {
        return false;
    };
    if ext.len() == path.len() {
        return false;
    }
    let lower = ext.to_ascii_lowercase();
    allowed.iter().any(|item| *item == lower)
}

pub fn validate_master_manifest(
    manifest: &ReleaseMasterManifest,
) -> Result<MasterManifestValidationReport, MasterManifestError> {
    if manifest.release_id.trim().is_empty() {
        return Err(MasterManifestError::EmptyReleaseId);
    }
    if let Some(upc) = manifest.upc_ean.as_deref() {
        validate_upc_ean(upc)?;
    }

    let mut seen_ids = BTreeSet::new();
    for track in &manifest.tracks {
        if !seen_ids.insert(track.track_id.as_str()) {
            return Err(MasterManifestError::DuplicateTrackId(
                track.track_id.clone(),
            ));
        }
        if let Some(isrc) = track.isrc.as_deref() {
            validate_isrc(isrc)?;
        }
        validate_sha256_hex(&track.sha256_hex)?;
        validate_relative_path(&track.relative_path)?;
    }

    let mut findings = Vec::new();
    if manifest.album_title.trim().is_empty() {
        push_finding(
            &mut findings,
            "ALBUM_TITLE_EMPTY",
            None,
            QcIssueSeverity::Warning,
            "专辑标题为空，建议发行前补充".to_string(),
        );
    }
    if manifest.artist_name.trim().is_empty() {
        push_finding(
            &mut findings,
            "ARTIST_NAME_EMPTY",
            None,
            QcIssueSeverity::Warning,
            "艺人名称为空，建议发行前补充".to_string(),
        );
    }
    if manifest.target_formats.is_empty() {
        push_finding(
            &mut findings,
            "NO_TARGET_FORMATS",
            None,
            QcIssueSeverity::Blocker,
            "未指定任何目标交付格式".to_string(),
        );
    }
    if manifest.tracks.is_empty() {
        push_finding(
            &mut findings,
            "NO_TRACKS",
            None,
            QcIssueSeverity::Blocker,
            "母带清单中未包含任何曲目交付件".to_string(),
        );
    }

    let mut covered_formats = BTreeSet::new();
    let mut seen_isrcs = BTreeSet::new();
    for track in &manifest.tracks {
        covered_formats.insert(track.format);
        let rule = format_spec_rule(track.format);
        let tid = Some(track.track_id.as_str());

        if !manifest.target_formats.contains(&track.format) {
            push_finding(
                &mut findings,
                "FORMAT_NOT_IN_TARGETS",
                tid,
                QcIssueSeverity::Warning,
                format!(
                    "曲目格式「{}」不在目标交付格式集合中",
                    track.format.label_zh()
                ),
            );
        }
        if !has_allowed_extension(&track.relative_path, rule.allowed_extensions) {
            push_finding(
                &mut findings,
                "FILE_EXTENSION_MISMATCH",
                tid,
                QcIssueSeverity::Blocker,
                format!(
                    "文件扩展名与「{}」不匹配，允许扩展名：{}",
                    track.format.label_zh(),
                    rule.allowed_extensions.join("/")
                ),
            );
        }
        if !rule.allowed_sample_rates_hz.contains(&track.sample_rate_hz) {
            push_finding(
                &mut findings,
                "SAMPLE_RATE_INVALID",
                tid,
                QcIssueSeverity::Blocker,
                format!(
                    "采样率 {} Hz 不符合「{}」规范",
                    track.sample_rate_hz,
                    track.format.label_zh()
                ),
            );
        }
        if !rule.allowed_bit_depths.contains(&track.bit_depth) {
            push_finding(
                &mut findings,
                "BIT_DEPTH_INVALID",
                tid,
                QcIssueSeverity::Blocker,
                format!(
                    "位深 {} 位不符合「{}」规范",
                    track.bit_depth,
                    track.format.label_zh()
                ),
            );
        }
        if track.channel_count < rule.min_channels || track.channel_count > rule.max_channels {
            push_finding(
                &mut findings,
                "CHANNEL_COUNT_INVALID",
                tid,
                QcIssueSeverity::Blocker,
                format!(
                    "声道数 {} 超出「{}」允许范围（{}~{}）",
                    track.channel_count,
                    track.format.label_zh(),
                    rule.min_channels,
                    rule.max_channels
                ),
            );
        }
        if track.duration_frames == 0 {
            push_finding(
                &mut findings,
                "DURATION_ZERO",
                tid,
                QcIssueSeverity::Blocker,
                "曲目音频帧数为 0，无法交付".to_string(),
            );
        }
        if !track.integrated_lufs.is_finite()
            || !track.true_peak_dbtp.is_finite()
            || !track.lra_lu.is_finite()
            || !track.dc_offset_abs.is_finite()
        {
            push_finding(
                &mut findings,
                "METRIC_NON_FINITE",
                tid,
                QcIssueSeverity::Blocker,
                "响度、真峰值、响度范围或直流偏置存在非有限数值".to_string(),
            );
        } else {
            if track.integrated_lufs < rule.min_lufs || track.integrated_lufs > rule.max_lufs {
                push_finding(
                    &mut findings,
                    "LOUDNESS_OUT_OF_RANGE",
                    tid,
                    QcIssueSeverity::Blocker,
                    format!(
                        "积分响度 {:.1} LUFS 超出「{}」允许范围（{:.1}~{:.1} LUFS）",
                        track.integrated_lufs,
                        track.format.label_zh(),
                        rule.min_lufs,
                        rule.max_lufs
                    ),
                );
            }
            if track.true_peak_dbtp > rule.max_true_peak_dbtp {
                push_finding(
                    &mut findings,
                    "TRUE_PEAK_EXCEEDED",
                    tid,
                    QcIssueSeverity::Blocker,
                    format!(
                        "真峰值 {:.2} dBTP 超过「{}」硬上限 {:.1} dBTP",
                        track.true_peak_dbtp,
                        track.format.label_zh(),
                        rule.max_true_peak_dbtp
                    ),
                );
            } else if track.true_peak_dbtp > rule.warn_true_peak_dbtp {
                push_finding(
                    &mut findings,
                    "TRUE_PEAK_HIGH",
                    tid,
                    QcIssueSeverity::Warning,
                    format!(
                        "真峰值 {:.2} dBTP 高于建议余量 {:.1} dBTP",
                        track.true_peak_dbtp, rule.warn_true_peak_dbtp
                    ),
                );
            }
            if track.lra_lu < 0.0 || track.lra_lu > rule.max_lra_lu {
                push_finding(
                    &mut findings,
                    "LRA_OUT_OF_RANGE",
                    tid,
                    QcIssueSeverity::Warning,
                    format!(
                        "响度范围 {:.1} LU 超过建议上限 {:.1} LU",
                        track.lra_lu, rule.max_lra_lu
                    ),
                );
            }
            if track.dc_offset_abs < 0.0 || track.dc_offset_abs > rule.max_dc_offset_abs {
                push_finding(
                    &mut findings,
                    "DC_OFFSET_HIGH",
                    tid,
                    QcIssueSeverity::Blocker,
                    format!(
                        "直流偏置 {:.4} 超过上限 {:.4}",
                        track.dc_offset_abs, rule.max_dc_offset_abs
                    ),
                );
            }
        }
        if track.clipped_samples > 0 {
            push_finding(
                &mut findings,
                "CLIPPED_SAMPLES_DETECTED",
                tid,
                QcIssueSeverity::Blocker,
                format!("检测到 {} 个削波采样点", track.clipped_samples),
            );
        }
        if track.head_silence_ms < rule.min_head_silence_ms {
            push_finding(
                &mut findings,
                "HEAD_SILENCE_TOO_SHORT",
                tid,
                QcIssueSeverity::Warning,
                format!(
                    "曲首静音 {} ms 短于建议值 {} ms",
                    track.head_silence_ms, rule.min_head_silence_ms
                ),
            );
        }
        if track.tail_silence_ms > rule.max_tail_silence_ms {
            push_finding(
                &mut findings,
                "TAIL_SILENCE_TOO_LONG",
                tid,
                QcIssueSeverity::Warning,
                format!(
                    "曲尾静音 {} ms 长于建议上限 {} ms",
                    track.tail_silence_ms, rule.max_tail_silence_ms
                ),
            );
        }
        if let Some(isrc) = track.isrc.as_deref() {
            let normalized: String = isrc.chars().filter(|ch| *ch != '-').collect();
            let key = (track.format, normalized);
            if !seen_isrcs.insert(key) {
                push_finding(
                    &mut findings,
                    "DUPLICATE_ISRC_IN_FORMAT",
                    tid,
                    QcIssueSeverity::Blocker,
                    format!(
                        "同一格式「{}」下存在重复 ISRC：{isrc}",
                        track.format.label_zh()
                    ),
                );
            }
        } else {
            push_finding(
                &mut findings,
                "ISRC_MISSING",
                tid,
                QcIssueSeverity::Info,
                "未填写国际标准录音代码（ISRC）".to_string(),
            );
        }
    }

    for required in &manifest.target_formats {
        if !covered_formats.contains(required) {
            push_finding(
                &mut findings,
                "TARGET_FORMAT_MISSING_TRACK",
                None,
                QcIssueSeverity::Blocker,
                format!("缺少目标格式「{}」对应的母带文件", required.label_zh()),
            );
        }
    }

    let blocker_count = findings
        .iter()
        .filter(|f| f.severity == QcIssueSeverity::Blocker)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| f.severity == QcIssueSeverity::Warning)
        .count();

    Ok(MasterManifestValidationReport {
        passed: blocker_count == 0,
        blocker_count,
        warning_count,
        findings,
        manifest_digest_hex: compute_manifest_digest(manifest),
    })
}
