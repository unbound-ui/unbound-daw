use super::*;

fn sample_format(container: AudioContainer, bit_depth: BitDepth) -> StemRenderFormat {
    StemRenderFormat {
        container,
        sample_rate_hz: 48_000,
        bit_depth,
        channels: ChannelLayout::Stereo,
        dither: DitherMode::Triangular,
        normalize: NormalizeMode::TruePeakCentidb(-100),
        tail_ms: 2_000,
        include_effects: true,
        include_automation: true,
        split_interleaved: false,
    }
}

fn sample_job(
    job_id: &str,
    stem_id: &str,
    stem_name: &str,
    path: &str,
    end_frame: u64,
    priority: u16,
) -> StemBounceJob {
    StemBounceJob {
        job_id: job_id.to_string(),
        stem_id: stem_id.to_string(),
        stem_name: stem_name.to_string(),
        stem_kind: StemKind::Track,
        priority,
        enqueue_order: 0,
        range: SampleRange {
            start_frame: 0,
            end_frame,
        },
        format: sample_format(AudioContainer::Wav, BitDepth::Int24),
        relative_output_path: path.to_string(),
        depends_on: BTreeSet::new(),
        status: BounceJobStatus::Pending,
        attempt: 0,
        max_attempts: 3,
        checksum_algorithm: ChecksumAlgorithm::Sha256,
        expected_checksum: None,
        actual_checksum: None,
        actual_bytes: None,
        actual_frames: None,
        last_error: None,
        tags: BTreeSet::new(),
    }
}

fn sample_queue(
    conflict_policy: ConflictPolicy,
    dispatch_policy: QueueDispatchPolicy,
) -> Result<StemBounceQueueSpec, StemBounceError> {
    StemBounceQueueSpec::new(
        "q_main",
        "Album_One",
        "exports/stems",
        2,
        16,
        conflict_policy,
        dispatch_policy,
        ChecksumAlgorithm::Sha256,
    )
}

#[test]
fn sha256_matches_standard_vectors() {
    let empty = ChecksumDigest::compute(ChecksumAlgorithm::Sha256, b"");
    assert_eq!(
        empty.hex,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let abc = ChecksumDigest::compute(ChecksumAlgorithm::Sha256, b"abc");
    assert_eq!(
        abc.hex,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let multi = ChecksumDigest::compute(
        ChecksumAlgorithm::Sha256,
        b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
    );
    assert_eq!(
        multi.hex,
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert!(abc.matches_bytes(b"abc"));
    assert!(!abc.matches_bytes(b"abd"));
}

#[test]
fn crc32_and_fnv1a64_match_known_vectors() {
    let crc = ChecksumDigest::compute(ChecksumAlgorithm::Crc32, b"123456789");
    assert_eq!(crc.hex, "cbf43926");

    let fnv_empty = ChecksumDigest::compute(ChecksumAlgorithm::Fnv1a64, b"");
    assert_eq!(fnv_empty.hex, "cbf29ce484222325");

    let fnv_a = ChecksumDigest::compute(ChecksumAlgorithm::Fnv1a64, b"a");
    assert_eq!(fnv_a.hex, "af63dc4c8601ec8c");
}

#[test]
fn checksum_parse_rejects_bad_length_and_chars() {
    assert!(ChecksumDigest::parse(ChecksumAlgorithm::Crc32, "CBF43926").is_ok());
    assert!(ChecksumDigest::parse(ChecksumAlgorithm::Crc32, "1234").is_err());
    assert!(ChecksumDigest::parse(ChecksumAlgorithm::Crc32, "zzzz1234").is_err());
    assert!(ChecksumDigest::parse(ChecksumAlgorithm::Sha256, "abcd").is_err());
}

#[test]
fn sample_range_and_format_calculations() -> Result<(), StemBounceError> {
    let r = SampleRange::new(48_000, 144_000)?;
    assert_eq!(r.frame_count(), 96_000);
    assert_eq!(r.duration_ms(48_000)?, 2_000);
    let r2 = SampleRange::new(100_000, 160_000)?;
    assert!(r.overlaps(r2));
    let r3 = SampleRange::new(144_000, 192_000)?;
    assert!(!r.overlaps(r3));

    assert!(SampleRange::new(100, 100).is_err());
    assert!(SampleRange::new(200, 100).is_err());

    let wav24 = sample_format(AudioContainer::Wav, BitDepth::Int24);
    assert_eq!(wav24.tail_frames()?, 96_000);
    assert_eq!(wav24.total_frames(r)?, 192_000);
    assert_eq!(wav24.effective_dither(), DitherMode::Triangular);
    assert_eq!(wav24.estimated_bytes(r)?, 192_000 * 2 * 3 + 128);

    let float32 = sample_format(AudioContainer::Bwf, BitDepth::Float32);
    assert_eq!(float32.effective_dither(), DitherMode::None);
    assert_eq!(float32.estimated_bytes(r)?, 192_000 * 2 * 4 + 1024);

    Ok(())
}

#[test]
fn format_validation_errors_are_chinese() {
    let mut fmt = sample_format(AudioContainer::Wav, BitDepth::Int16);
    fmt.sample_rate_hz = 1_000;
    let err = match fmt.validate() {
        Err(e) => e,
        Ok(()) => return,
    };
    assert!(err.to_string().contains("采样率"));

    fmt.sample_rate_hz = 48_000;
    fmt.tail_ms = 120_000;
    let err_tail = match fmt.validate() {
        Err(e) => e,
        Ok(()) => return,
    };
    assert!(err_tail.to_string().contains("尾音"));

    fmt.tail_ms = 500;
    fmt.normalize = NormalizeMode::PeakCentidb(150);
    let err_norm = match fmt.validate() {
        Err(e) => e,
        Ok(()) => return,
    };
    assert!(err_norm.to_string().contains("归一化"));
}

#[test]
fn naming_template_renders_and_rejects_invalid_tokens() -> Result<(), StemBounceError> {
    let tpl =
        StemNamingTemplate::new("{index}_{project}_{stem}_{kind}_{rate}_{depth}_{take}.{ext}")?;
    let fmt = sample_format(AudioContainer::Flac, BitDepth::Int24);
    let rendered = tpl.render("My Album: V1", "Lead/Vox*", 7, StemKind::Bus, &fmt, 2)?;
    assert_eq!(rendered, "007_My_Album_V1_Lead_Vox_bus_48000_24b_t02.flac");

    assert!(StemNamingTemplate::new("").is_err());
    assert!(StemNamingTemplate::new("{unknown}.wav").is_err());
    assert!(StemNamingTemplate::new("{stem.wav").is_err());
    assert!(StemNamingTemplate::new("stem}.wav").is_err());
    Ok(())
}

#[test]
fn conflict_policies_work_as_specified() -> Result<(), StemBounceError> {
    let mut q_fail = sample_queue(ConflictPolicy::Fail, QueueDispatchPolicy::Fifo)?;
    q_fail.enqueue(sample_job("j1", "s1", "Kick", "drums/kick.wav", 48_000, 1))?;
    assert!(matches!(
        q_fail.enqueue(sample_job("j2", "s2", "Kick2", "drums/kick.wav", 48_000, 1)),
        Err(StemBounceError::DuplicateOutputPath(_))
    ));

    let mut q_skip = sample_queue(ConflictPolicy::SkipExisting, QueueDispatchPolicy::Fifo)?;
    q_skip.enqueue(sample_job("j1", "s1", "Kick", "drums/kick.wav", 48_000, 1))?;
    q_skip.enqueue(sample_job("j2", "s2", "Kick2", "drums/kick.wav", 48_000, 1))?;
    assert_eq!(
        q_skip.jobs.get("j2").map(|j| j.status),
        Some(BounceJobStatus::Skipped)
    );

    let mut q_suffix = sample_queue(ConflictPolicy::AutoSuffix, QueueDispatchPolicy::Fifo)?;
    q_suffix.enqueue(sample_job("j1", "s1", "Kick", "drums/kick.wav", 48_000, 1))?;
    q_suffix.enqueue(sample_job("j2", "s2", "Kick2", "drums/kick.wav", 48_000, 1))?;
    q_suffix.enqueue(sample_job("j3", "s3", "Kick3", "drums/kick.wav", 48_000, 1))?;
    assert_eq!(
        q_suffix
            .jobs
            .get("j2")
            .map(|j| j.relative_output_path.as_str()),
        Some("drums/kick_01.wav")
    );
    assert_eq!(
        q_suffix
            .jobs
            .get("j3")
            .map(|j| j.relative_output_path.as_str()),
        Some("drums/kick_02.wav")
    );
    Ok(())
}

#[test]
fn dependency_graph_detects_missing_and_cycles() -> Result<(), StemBounceError> {
    let mut q = sample_queue(
        ConflictPolicy::Fail,
        QueueDispatchPolicy::DependencyTopological,
    )?;
    let mut a = sample_job("job_a", "s1", "A", "a.wav", 48_000, 10);
    a.depends_on.insert("job_missing".to_string());
    q.enqueue(a)?;
    assert!(matches!(
        q.validate_graph(),
        Err(StemBounceError::MissingDependency { .. })
    ));

    let mut qc = sample_queue(
        ConflictPolicy::Fail,
        QueueDispatchPolicy::DependencyTopological,
    )?;
    let mut j1 = sample_job("j1", "s1", "One", "one.wav", 48_000, 1);
    j1.depends_on.insert("j2".to_string());
    let mut j2 = sample_job("j2", "s2", "Two", "two.wav", 48_000, 1);
    j2.depends_on.insert("j1".to_string());
    qc.enqueue(j1)?;
    qc.enqueue(j2)?;
    assert!(matches!(
        qc.validate_graph(),
        Err(StemBounceError::DependencyCycle(_))
    ));
    Ok(())
}

#[test]
fn dispatch_policies_order_ready_jobs_deterministically() -> Result<(), StemBounceError> {
    let mut q = sample_queue(ConflictPolicy::Fail, QueueDispatchPolicy::PriorityDesc)?;
    q.max_concurrency = 3;
    q.enqueue(sample_job("j1", "s1", "Low", "low.wav", 96_000, 1))?;
    q.enqueue(sample_job("j2", "s2", "High", "high.wav", 48_000, 9))?;
    q.enqueue(sample_job("j3", "s3", "Mid", "mid.wav", 24_000, 5))?;
    q.refresh_readiness()?;
    assert_eq!(q.next_dispatchable(3)?, vec!["j2", "j3", "j1"]);

    q.dispatch_policy = QueueDispatchPolicy::Fifo;
    assert_eq!(q.next_dispatchable(3)?, vec!["j1", "j2", "j3"]);

    q.dispatch_policy = QueueDispatchPolicy::ShortestFirst;
    assert_eq!(q.next_dispatchable(3)?, vec!["j3", "j2", "j1"]);
    Ok(())
}

#[test]
fn end_to_end_queue_completion_retry_and_manifest_verification() -> Result<(), StemBounceError> {
    let mut q = sample_queue(
        ConflictPolicy::Fail,
        QueueDispatchPolicy::DependencyTopological,
    )?;
    let drums = sample_job("drums", "s_drums", "Drums", "stems/drums.wav", 48_000, 10);
    let mut master = sample_job(
        "master",
        "s_master",
        "Master",
        "stems/master.wav",
        48_000,
        20,
    );
    master.stem_kind = StemKind::Master;
    master.depends_on.insert("drums".to_string());
    let master_payload = b"master-pcm-bytes";
    master.expected_checksum = Some(ChecksumDigest::compute(
        ChecksumAlgorithm::Sha256,
        master_payload,
    ));

    q.enqueue(drums)?;
    q.enqueue(master)?;
    q.refresh_readiness()?;

    assert_eq!(
        q.jobs.get("drums").map(|j| j.status),
        Some(BounceJobStatus::Ready)
    );
    assert_eq!(
        q.jobs.get("master").map(|j| j.status),
        Some(BounceJobStatus::Blocked)
    );

    q.transition_job("drums", BounceJobStatus::Running)?;
    q.fail_job("drums", "磁盘瞬时写入超时")?;
    assert_eq!(
        q.jobs.get("drums").map(|j| j.status),
        Some(BounceJobStatus::Failed)
    );
    assert_eq!(q.retry_failed()?, vec!["drums"]);
    assert_eq!(
        q.jobs.get("drums").map(|j| j.status),
        Some(BounceJobStatus::Ready)
    );

    q.transition_job("drums", BounceJobStatus::Running)?;
    let drums_payload = b"drums-pcm-bytes";
    let drums_digest = q.complete_job("drums", drums_payload, 48_000)?;
    q.refresh_readiness()?;
    assert_eq!(
        q.jobs.get("master").map(|j| j.status),
        Some(BounceJobStatus::Ready)
    );

    q.transition_job("master", BounceJobStatus::Running)?;
    let err = q.complete_job("master", b"corrupted", 48_000);
    assert!(matches!(err, Err(StemBounceError::ChecksumMismatch { .. })));
    assert_eq!(q.retry_failed()?, vec!["master"]);
    q.transition_job("master", BounceJobStatus::Running)?;
    let master_digest = q.complete_job("master", master_payload, 48_000)?;

    let summary = q.summary();
    assert_eq!(summary.succeeded, 2);
    assert_eq!(summary.failed, 0);
    assert_eq!(
        summary.verified_bytes,
        (drums_payload.len() + master_payload.len()) as u64
    );

    let manifest = q.build_manifest(1_767_329_530_000)?;
    let tsv = manifest.to_canonical_tsv();
    let parsed = BounceManifest::parse_canonical_tsv(&tsv)?;
    assert_eq!(manifest, parsed);
    assert_eq!(
        manifest.compute_manifest_digest(),
        parsed.compute_manifest_digest()
    );

    let mut observed = BTreeMap::new();
    observed.insert(
        "stems/drums.wav".to_string(),
        ObservedBounceArtifact {
            relative_output_path: "stems/drums.wav".to_string(),
            byte_len: drums_payload.len() as u64,
            frame_count: 48_000,
            checksum: drums_digest.clone(),
        },
    );
    observed.insert(
        "stems/master.wav".to_string(),
        ObservedBounceArtifact {
            relative_output_path: "stems/master.wav".to_string(),
            byte_len: master_payload.len() as u64,
            frame_count: 48_000,
            checksum: master_digest,
        },
    );
    let ok_report = parsed.verify_against(&observed);
    assert!(ok_report.all_verified);
    assert_eq!(ok_report.verified_count, 2);
    assert_eq!(ok_report.issue_count, 0);

    observed.insert(
        "stems/extra.wav".to_string(),
        ObservedBounceArtifact {
            relative_output_path: "stems/extra.wav".to_string(),
            byte_len: 10,
            frame_count: 5,
            checksum: ChecksumDigest::compute(ChecksumAlgorithm::Sha256, b"extra"),
        },
    );
    if let Some(item) = observed.get_mut("stems/drums.wav") {
        item.byte_len += 1;
    }
    let bad_report = parsed.verify_against(&observed);
    assert!(!bad_report.all_verified);
    assert_eq!(bad_report.verified_count, 1);
    assert_eq!(bad_report.issue_count, 2);
    Ok(())
}

#[test]
fn invalid_paths_and_cancelled_manifest_rules() -> Result<(), StemBounceError> {
    let mut q = sample_queue(ConflictPolicy::Fail, QueueDispatchPolicy::Fifo)?;
    assert!(
        q.enqueue(sample_job("bad1", "s1", "Bad", "../escape.wav", 1000, 1))
            .is_err()
    );
    assert!(
        q.enqueue(sample_job("bad2", "s2", "Bad", "/abs.wav", 1000, 1))
            .is_err()
    );
    assert!(
        q.enqueue(sample_job("bad3", "s3", "Bad", "a:b.wav", 1000, 1))
            .is_err()
    );

    q.enqueue(sample_job("j1", "s1", "One", "one.wav", 1000, 1))?;
    assert!(matches!(
        q.build_manifest(100),
        Err(StemBounceError::ManifestNotReady(_))
    ));
    assert_eq!(q.cancel_pending(), 1);
    let empty_manifest = q.build_manifest(100)?;
    assert!(empty_manifest.entries.is_empty());
    Ok(())
}
