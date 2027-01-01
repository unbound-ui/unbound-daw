use super::{
    AdmBedObjectDocument, AdmContentEntry, AdmObjectEntry, AdmProgrammeEntry, AdmTimecode,
    BedLayout, BedSpeaker, ChannelAssignment, ChannelFormatId, ConflictKind, ContentId,
    DialogueKind, ObjectId, ObjectPosition, PackFormatId, ProgrammeId, TimecodeRange, TrackUid,
};

fn tc(raw: &str) -> AdmTimecode {
    match AdmTimecode::parse(raw) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "时间码解析失败：{err}");
            loop {}
        }
    }
}

fn range(start: &str, end: &str) -> TimecodeRange {
    match TimecodeRange::new(tc(start), tc(end)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "时间码范围构建失败：{err}");
            loop {}
        }
    }
}

#[test]
fn id_parsing_and_display_roundtrip() {
    let pid = ProgrammeId::parse("APR_1001");
    assert!(pid.is_ok());
    if let Ok(v) = pid {
        assert_eq!(v.to_string(), "APR_1001");
        assert_eq!(v.value(), 0x1001);
    }

    let cid = ContentId::parse("ACO_10A2");
    assert!(cid.is_ok());
    if let Ok(v) = cid {
        assert_eq!(v.to_string(), "ACO_10A2");
    }

    let oid = ObjectId::parse("AO_0F01");
    assert!(oid.is_ok());
    if let Ok(v) = oid {
        assert_eq!(v.to_string(), "AO_0F01");
    }

    assert!(PackFormatId::parse("AP_00010002").is_ok());
    assert!(ChannelFormatId::parse("AC_00030004").is_ok());
    assert!(TrackUid::parse("ATU_0000000A").is_ok());

    assert!(ProgrammeId::parse("APR_100").is_err());
    assert!(ProgrammeId::parse("APR_100g").is_err());
    assert!(ObjectId::parse("ACO_1001").is_err());
    assert!(TrackUid::parse("ATU_0000000z").is_err());
}

#[test]
fn bed_layout_validation_and_speaker_membership() {
    assert_eq!(BedLayout::Atmos714.channel_count(), 12);
    assert!(BedLayout::Atmos714.contains(BedSpeaker::Ltf));
    assert!(!BedLayout::Surround51.contains(BedSpeaker::Ltf));
    assert!(BedSpeaker::Lfe.is_lfe());
    assert!(BedSpeaker::Rtr.is_height());
    assert!(!BedSpeaker::L.is_height());

    let uid = TrackUid::parse("ATU_00000001");
    let pack = PackFormatId::parse("AP_00010003");
    let ch = ChannelFormatId::parse("AC_00010001");
    assert!(uid.is_ok() && pack.is_ok() && ch.is_ok());
    if let (Ok(u), Ok(p), Ok(c)) = (uid, pack, ch) {
        let bad_speaker = ChannelAssignment::new_bed(
            1,
            u,
            p,
            c,
            BedLayout::Surround51,
            BedSpeaker::Ltf,
            "顶部左",
        );
        assert!(bad_speaker.is_err());

        let bad_track =
            ChannelAssignment::new_bed(0, u, p, c, BedLayout::Surround51, BedSpeaker::L, "左声道");
        assert!(bad_track.is_err());

        let ok_bed =
            ChannelAssignment::new_bed(1, u, p, c, BedLayout::Surround51, BedSpeaker::L, "左声道");
        assert!(ok_bed.is_ok());
    }
}

#[test]
fn object_position_and_timecode_bounds() {
    assert!(ObjectPosition::new(0.0, 0.0, 1.0).is_ok());
    assert!(ObjectPosition::new(-181.0, 0.0, 0.5).is_err());
    assert!(ObjectPosition::new(0.0, 91.0, 0.5).is_err());
    assert!(ObjectPosition::new(0.0, 0.0, 1.2).is_err());
    assert!(ObjectPosition::new(f64::NAN, 0.0, 0.5).is_err());

    assert!(AdmTimecode::new(0, 59, 59, 999).is_ok());
    assert!(AdmTimecode::new(100, 0, 0, 0).is_err());
    assert!(AdmTimecode::new(0, 60, 0, 0).is_err());
    assert!(AdmTimecode::new(0, 0, 60, 0).is_err());
    assert!(AdmTimecode::new(0, 0, 0, 1000).is_err());
    assert!(AdmTimecode::parse("00:01:02.34").is_err());

    let r1 = range("00:00:00.000", "00:00:10.000");
    let r2 = range("00:00:05.000", "00:00:15.000");
    let r3 = range("00:00:10.000", "00:00:20.000");
    assert_eq!(r1.duration_ms(), 10_000);
    assert!(r1.overlaps(r2));
    assert!(!r1.overlaps(r3));
    assert!(TimecodeRange::new(tc("00:00:10.000"), tc("00:00:10.000")).is_err());
}

#[test]
fn valid_document_passes_and_produces_stable_fingerprint() {
    let Ok(mut doc) = AdmBedObjectDocument::new(48_000) else {
        assert!(false, "文档初始化失败");
        return;
    };
    let (Ok(pid), Ok(cid), Ok(oid_bed), Ok(oid_obj)) = (
        ProgrammeId::parse("APR_1001"),
        ContentId::parse("ACO_1001"),
        ObjectId::parse("AO_1001"),
        ObjectId::parse("AO_1002"),
    ) else {
        assert!(false, "标识解析失败");
        return;
    };
    let (Ok(u1), Ok(u2), Ok(p1), Ok(p2), Ok(c1), Ok(c2)) = (
        TrackUid::parse("ATU_00000001"),
        TrackUid::parse("ATU_00000002"),
        PackFormatId::parse("AP_00010003"),
        PackFormatId::parse("AP_00030001"),
        ChannelFormatId::parse("AC_00010001"),
        ChannelFormatId::parse("AC_00030001"),
    ) else {
        assert!(false, "轨道标识解析失败");
        return;
    };
    let Ok(pos) = ObjectPosition::new(30.0, 15.0, 0.8) else {
        assert!(false, "坐标构建失败");
        return;
    };
    let (Ok(a1), Ok(a2)) = (
        ChannelAssignment::new_bed(
            1,
            u1,
            p1,
            c1,
            BedLayout::Atmos712,
            BedSpeaker::L,
            "床声道左",
        ),
        ChannelAssignment::new_object(2, u2, p2, c2, 1, pos, "人声对象"),
    ) else {
        assert!(false, "声道映射构建失败");
        return;
    };
    let (Ok(obj_bed), Ok(obj_dyn)) = (
        AdmObjectEntry::new(
            oid_bed,
            "主床声道",
            range("00:00:00.000", "00:01:00.000"),
            vec![a1],
            0.0,
            false,
            false,
        ),
        AdmObjectEntry::new(
            oid_obj,
            "对白对象",
            range("00:00:05.000", "00:00:40.000"),
            vec![a2],
            -1.5,
            false,
            true,
        ),
    ) else {
        assert!(false, "对象构建失败");
        return;
    };
    let Ok(content) = AdmContentEntry::new(
        cid,
        "主混音内容",
        DialogueKind::Mixed,
        vec![oid_bed, oid_obj],
    ) else {
        assert!(false, "内容构建失败");
        return;
    };
    let Ok(prog) = AdmProgrammeEntry::new(
        pid,
        "主节目",
        range("00:00:00.000", "00:01:00.000"),
        vec![cid],
    ) else {
        assert!(false, "节目构建失败");
        return;
    };

    assert!(doc.add_object(obj_bed).is_ok());
    assert!(doc.add_object(obj_dyn).is_ok());
    assert!(doc.add_content(content).is_ok());
    assert!(doc.add_programme(prog).is_ok());
    assert!(doc.unreferenced_objects().is_empty());

    let summary = doc.validate();
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.programme_count, 1);
        assert_eq!(s.content_count, 1);
        assert_eq!(s.object_count, 2);
        assert_eq!(s.bed_channel_count, 1);
        assert_eq!(s.object_channel_count, 1);
        assert_eq!(s.fingerprint_fnv1a64, doc.fingerprint_fnv1a64());
    }
}

#[test]
fn detects_reference_range_uid_and_overlap_conflicts() {
    let Ok(mut doc) = AdmBedObjectDocument::new(48_000) else {
        assert!(false, "文档初始化失败");
        return;
    };
    let (Ok(pid), Ok(cid), Ok(missing_cid), Ok(oid1), Ok(oid2), Ok(missing_oid)) = (
        ProgrammeId::parse("APR_1001"),
        ContentId::parse("ACO_1001"),
        ContentId::parse("ACO_9999"),
        ObjectId::parse("AO_1001"),
        ObjectId::parse("AO_1002"),
        ObjectId::parse("AO_9999"),
    ) else {
        assert!(false, "标识解析失败");
        return;
    };
    let (Ok(u_dup), Ok(p1), Ok(c1)) = (
        TrackUid::parse("ATU_00000001"),
        PackFormatId::parse("AP_00010003"),
        ChannelFormatId::parse("AC_00010001"),
    ) else {
        assert!(false, "轨道标识解析失败");
        return;
    };
    let (Ok(a1), Ok(a2)) = (
        ChannelAssignment::new_bed(
            1,
            u_dup,
            p1,
            c1,
            BedLayout::Surround51,
            BedSpeaker::C,
            "中置A",
        ),
        ChannelAssignment::new_bed(
            1,
            u_dup,
            p1,
            c1,
            BedLayout::Surround51,
            BedSpeaker::C,
            "中置B",
        ),
    ) else {
        assert!(false, "声道映射构建失败");
        return;
    };
    let (Ok(obj1), Ok(obj2)) = (
        AdmObjectEntry::new(
            oid1,
            "对象A",
            range("00:00:00.000", "00:00:20.000"),
            vec![a1],
            0.0,
            false,
            false,
        ),
        AdmObjectEntry::new(
            oid2,
            "对象B",
            range("00:00:10.000", "00:01:30.000"),
            vec![a2],
            0.0,
            false,
            false,
        ),
    ) else {
        assert!(false, "对象构建失败");
        return;
    };
    let Ok(content) = AdmContentEntry::new(
        cid,
        "内容A",
        DialogueKind::Dialogue,
        vec![oid1, oid2, missing_oid],
    ) else {
        assert!(false, "内容构建失败");
        return;
    };
    let Ok(prog) = AdmProgrammeEntry::new(
        pid,
        "节目A",
        range("00:00:00.000", "00:01:00.000"),
        vec![cid, missing_cid],
    ) else {
        assert!(false, "节目构建失败");
        return;
    };

    assert!(doc.add_object(obj1).is_ok());
    assert!(doc.add_object(obj2).is_ok());
    assert!(doc.add_content(content).is_ok());
    assert!(doc.add_programme(prog).is_ok());

    let report = doc.detect_conflicts();
    assert!(!report.is_clean());
    assert_eq!(report.count_by_kind(ConflictKind::DanglingContentRef), 1);
    assert_eq!(report.count_by_kind(ConflictKind::DanglingObjectRef), 1);
    assert_eq!(
        report.count_by_kind(ConflictKind::ObjectOutsideProgrammeRange),
        1
    );
    assert_eq!(report.count_by_kind(ConflictKind::DuplicateTrackUid), 1);
    assert_eq!(report.count_by_kind(ConflictKind::DuplicateBedSpeaker), 1);
    assert_eq!(
        report.count_by_kind(ConflictKind::TrackIndexTimecodeOverlap),
        1
    );

    let err = doc.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("校验失败"));
    }
}

#[test]
fn non_overlapping_track_reuse_and_object_index_conflict() {
    let Ok(mut doc) = AdmBedObjectDocument::new(96_000) else {
        assert!(false, "文档初始化失败");
        return;
    };
    let (Ok(oid1), Ok(oid2), Ok(oid3)) = (
        ObjectId::parse("AO_0001"),
        ObjectId::parse("AO_0002"),
        ObjectId::parse("AO_0003"),
    ) else {
        assert!(false, "标识解析失败");
        return;
    };
    let (Ok(u1), Ok(u2), Ok(u3), Ok(p), Ok(c), Ok(pos)) = (
        TrackUid::parse("ATU_00000011"),
        TrackUid::parse("ATU_00000012"),
        TrackUid::parse("ATU_00000013"),
        PackFormatId::parse("AP_00030001"),
        ChannelFormatId::parse("AC_00030001"),
        ObjectPosition::new(0.0, 0.0, 1.0),
    ) else {
        assert!(false, "轨道标识解析失败");
        return;
    };
    let (Ok(a1), Ok(a2), Ok(a3)) = (
        ChannelAssignment::new_object(3, u1, p, c, 7, pos, "槽位7-A"),
        ChannelAssignment::new_object(3, u2, p, c, 7, pos, "槽位7-B"),
        ChannelAssignment::new_object(4, u3, p, c, 7, pos, "槽位7-C"),
    ) else {
        assert!(false, "声道映射构建失败");
        return;
    };
    let (Ok(o1), Ok(o2), Ok(o3)) = (
        AdmObjectEntry::new(
            oid1,
            "片段1",
            range("00:00:00.000", "00:00:10.000"),
            vec![a1],
            0.0,
            false,
            true,
        ),
        AdmObjectEntry::new(
            oid2,
            "片段2",
            range("00:00:10.000", "00:00:20.000"),
            vec![a2],
            0.0,
            false,
            true,
        ),
        AdmObjectEntry::new(
            oid3,
            "片段3",
            range("00:00:15.000", "00:00:25.000"),
            vec![a3],
            0.0,
            false,
            true,
        ),
    ) else {
        assert!(false, "对象构建失败");
        return;
    };

    assert!(doc.add_object(o1).is_ok());
    assert!(doc.add_object(o2).is_ok());
    assert!(doc.add_object(o3).is_ok());

    let report = doc.detect_conflicts();
    assert_eq!(
        report.count_by_kind(ConflictKind::TrackIndexTimecodeOverlap),
        0
    );
    assert_eq!(
        report.count_by_kind(ConflictKind::ObjectIndexTimecodeOverlap),
        1
    );
}
