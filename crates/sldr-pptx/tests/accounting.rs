use std::{collections::BTreeMap, io::{Read, Write}};
use sldr_pptx::{build_deck, build_deck_with_report, import, import_with_report, validate_package, Disposition, SlideDetails, SlideInput, Theme, ZoneContent};
use sldr_renderer::LayoutRegistry;

fn deck() -> Vec<u8> {
    let registry = LayoutRegistry::builtin();
    build_deck(&Theme::from_flavor(&Default::default()), "Synthetic", &[SlideInput { details: Default::default(),
        layout: registry.get("framed").unwrap(),
        fields: vec![("content".into(), ZoneContent::Markdown("- Original".into()))],
    }]).unwrap()
}
fn mutate(bytes: &[u8], change: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut parts = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap(); let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap(); parts.insert(f.name().to_owned(), data);
    }
    change(&mut parts);
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in parts { w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap(); w.write_all(&bytes).unwrap(); }
    w.finish().unwrap().into_inner()
}
fn replace(parts: &mut BTreeMap<String, Vec<u8>>, part: &str, from: &str, to: &str) {
    let text = String::from_utf8(parts[part].clone()).unwrap();
    assert!(text.contains(from)); parts.insert(part.into(), text.replace(from, to).into_bytes());
}

#[test]
fn manual_textbox_and_freeform_are_not_silent_success() {
    let edited = mutate(&deck(), |parts| replace(parts, "ppt/slides/slide1.xml", "</p:spTree>",
        "<p:sp><p:nvSpPr><p:cNvPr id=\"99\" name=\"Manual textbox\"/></p:nvSpPr><p:txBody><a:p><a:r><a:t>Manual addition</a:t></a:r></a:p></p:txBody></p:sp><p:sp><p:nvSpPr><p:cNvPr id=\"100\" name=\"Freeform\"/></p:nvSpPr><p:spPr><a:custGeom/></p:spPr></p:sp></p:spTree>"));
    assert!(import(&edited).is_err());
    let converted = import_with_report(&edited).unwrap();
    let omitted: Vec<_> = converted.report.findings.iter().filter(|f| f.disposition == Disposition::Unsupported).collect();
    assert_eq!(omitted.len(), 2);
    assert_eq!(omitted.iter().map(|f| f.element.as_str()).collect::<Vec<_>>(), ["99", "100"]);
    converted.report.enforce(true).unwrap();
    assert!(converted.value[0].body.contains("Original"));
    let json = serde_json::to_value(&converted.report).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(serde_json::from_value::<sldr_pptx::Report>(json).unwrap(), converted.report);
}

#[test]
fn malformed_relationships_and_duplicate_shape_ids_fail() {
    for (from, to) in [("../slideLayouts/slideLayout1.xml", "../../../../escape.xml"),
        ("../slideLayouts/slideLayout1.xml", "../missing.xml"), ("Id=\"rId1\"", "Broken=\"rId1\"")] {
        let bytes = mutate(&deck(), |p| replace(p, "ppt/slides/_rels/slide1.xml.rels", from, to));
        assert!(validate_package(&bytes).is_err()); assert!(import_with_report(&bytes).is_err());
    }
    let bytes = mutate(&deck(), |p| replace(p, "ppt/slides/slide1.xml", "id=\"2\"", "id=\"1\""));
    assert!(validate_package(&bytes).is_err());
}

#[test]
fn unknown_attributes_on_known_text_report_exact_locator() {
    let bytes = mutate(&deck(), |p| replace(p, "ppt/slides/slide1.xml", "<a:rPr lang=\"en-US\"", "<a:rPr sz=\"9900\" lang=\"en-US\""));
    let report = import_with_report(&bytes).unwrap().report;
    assert!(report.findings.iter().any(|f| f.element.ends_with("/rPr@sz") && f.disposition == Disposition::Unsupported));
    assert!(report.enforce(false).is_err());
}

#[test]
fn unsupported_zones_fields_and_markdown_are_accounted_for() {
    let registry = LayoutRegistry::builtin();
    let mut layout = registry.get("framed").unwrap().clone();
    layout.zones[0].rep = sldr_renderer::ZoneRep::Shape;
    layout.zones[1].rep = sldr_renderer::ZoneRep::Bake;
    let slides = [SlideInput { details: Default::default(), layout: &layout, fields: vec![
        ("content".into(), ZoneContent::Markdown("![missing](absent.png)\n\n<div>Effect</div>".into())),
        ("unknown".into(), ZoneContent::Text("Unmapped".into())),
    ] }];
    let theme = Theme::from_flavor(&Default::default());
    assert!(build_deck(&theme, "Strict", &slides).is_err());
    let result = build_deck_with_report(&theme, "Lossy", &slides).unwrap();
    for feature in ["shape", "bake", "inline_image", "html", "unmapped_field"] {
        assert!(result.report.findings.iter().any(|f| f.feature == feature), "{feature}");
    }
}

#[test]
#[test]
fn notes_round_trip_preserves_speaker_notes_and_source() {
    let registry = LayoutRegistry::builtin();
    let theme = Theme::from_flavor(&Default::default());
    let bytes = build_deck(&theme, "Notes", &[SlideInput {
        layout: registry.get("framed").unwrap(),
        fields: vec![("content".into(), ZoneContent::Markdown("- Body".into()))],
        details: SlideDetails { source_id: Some("notes-slide".into()), notes: Some("Remember the punchline.\nSecond line.".into()), ..Default::default() },
    }]).unwrap();
    // A notesSlide part must exist, be content-typed, and carry a rel back.
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.as_slice())).unwrap();
    let mut names = Vec::new();
    for i in 0..z.len() { names.push(z.by_index(i).unwrap().name().to_owned()); }
    assert!(names.contains(&"ppt/notesSlides/notesSlide1.xml".into()));
    assert!(names.contains(&"ppt/notesSlides/_rels/notesSlide1.xml.rels".into()));
    let ct = { let mut f = z.by_name("[Content_Types].xml").unwrap(); let mut s=String::new(); std::io::Read::read_to_string(&mut f,&mut s).unwrap(); s };
    assert!(ct.contains("notesSlide+xml"));
    let slide_rels = { let mut f = z.by_name("ppt/slides/_rels/slide1.xml.rels").unwrap(); let mut s=String::new(); std::io::Read::read_to_string(&mut f,&mut s).unwrap(); s };
    assert!(slide_rels.contains("/notesSlide"));
    // Schema-valid for PowerPoint (which offers "Repair" otherwise): every
    // txBody holds at least one a:p, and an override colour map is complete,
    // so the notes inherit the master's mapping.
    let notes_xml = { let mut f = z.by_name("ppt/notesSlides/notesSlide1.xml").unwrap(); let mut s=String::new(); std::io::Read::read_to_string(&mut f,&mut s).unwrap(); s };
    assert!(notes_xml.contains("<a:masterClrMapping/>"), "notes must inherit the master colour map");
    assert!(!notes_xml.contains("<a:overrideClrMapping/>"), "an empty overrideClrMapping lacks its required attributes");
    let doc = roxmltree::Document::parse(&notes_xml).unwrap();
    for tb in doc.descendants().filter(|n| n.tag_name().name() == "txBody") {
        assert!(tb.children().any(|c| c.tag_name().name() == "p"), "txBody without a:p is schema-invalid");
    }
    drop(z);
    // Import preserves both notes and the stable source identity.
    let imported = import(&bytes).unwrap();
    assert_eq!(imported[0].notes.as_deref(), Some("Remember the punchline.\nSecond line."));
    assert_eq!(imported[0].source_id.as_deref(), Some("notes-slide"));
    assert!(imported[0].identity.is_some());
}

#[test]
fn plain_deck_is_deterministic_and_valid() {
    assert_eq!(deck(), deck());
    validate_package(&deck()).unwrap().enforce(false).unwrap();
    import(&deck()).unwrap();
}

#[test]
fn unsafe_archive_paths_and_bounded_bomb_are_rejected() {
    for name in ["../escape.xml", "/absolute.xml", "ppt/../escape.xml", "ppt\\escape.xml"] {
        let bytes = mutate(&deck(), |p| { p.insert(name.into(), b"<x/>".to_vec()); });
        assert!(validate_package(&bytes).is_err());
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("bomb.xml", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
    zip.write_all(&vec![b' '; 32 * 1024 * 1024 + 1]).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(bytes.len() < 100_000);
    assert!(validate_package(&bytes).unwrap_err().to_string().contains("limit"));
}

#[test]
fn powerpoint_shrink_to_fit_state_is_not_an_edit() {
    // PowerPoint records autofit shrinking in the slide on save.
    let bytes = mutate(&deck(), |p| replace(p, "ppt/slides/slide1.xml", "<a:bodyPr/>", "<a:bodyPr><a:normAutofit fontScale=\"90000\" lnSpcReduction=\"10000\"/></a:bodyPr>"));
    let report = import_with_report(&bytes).unwrap().report;
    assert!(!report.findings.iter().any(|f| f.element.contains("normAutofit")), "{:?}", report.findings);
    assert!(import(&bytes).is_ok());
}

#[test]
fn freeform_text_box_round_trips_strict() {
    // A freeform block exports as a text box and imports back as the same
    // zone, with nothing the strict audit does not understand.
    let registry = LayoutRegistry::builtin();
    let mut def = registry.get("freeform").unwrap().clone();
    def.zones.push(sldr_renderer::Zone { name: "block1".into(), ph: None, idx: None,
        rep: sldr_renderer::ZoneRep::PlaceholderText, x: 10.0, y: 20.0, w: 30.0, h: 15.0 });
    let bytes = build_deck_with_report(&Theme::from_flavor(&Default::default()), "Free", &[SlideInput {
        details: SlideDetails { source_id: Some("s.md".into()), ..Default::default() }, layout: &def,
        fields: vec![("block1".into(), ZoneContent::Markdown("Hello **there**".into()))],
    }]).unwrap().value;
    let converted = import_with_report(&bytes).unwrap();
    let noise: Vec<_> = converted.report.findings.iter().filter(|f| f.disposition != Disposition::Converted).map(|f| format!("{} {} {}", f.element, f.feature, f.disposition as u8)).collect();
    assert!(noise.is_empty(), "strict import complained: {noise:?}");
    let slides = converted.value;
    let z = slides[0].zones.iter().find(|z| z.zone == "block1").expect("block1 imported");
    assert_eq!(z.value.trim(), "Hello **there**");
    assert_eq!(z.changed, Some(false));
}

/// trx-v2mp: notes slides need a notes master, or PowerPoint refuses or
/// repairs the deck. A native deck with notes gets one (with its own theme),
/// listed in presentation.xml in schema order and linked from every notes
/// slide; a deck without notes gets none.
#[test]
fn notes_get_a_notes_master_that_every_notes_slide_links_to() -> anyhow::Result<()> {
    use anyhow::{ensure, Context};
    let registry = LayoutRegistry::builtin();
    let theme = Theme::from_flavor(&Default::default());
    let slide = |notes: Option<&str>| -> anyhow::Result<SlideInput> {
        Ok(SlideInput {
            layout: registry.get("framed").context("framed layout")?,
            fields: vec![("content".into(), ZoneContent::Markdown("- Body".into()))],
            details: SlideDetails { notes: notes.map(str::to_string), ..Default::default() },
        })
    };
    let read = |bytes: &[u8]| -> anyhow::Result<BTreeMap<String, String>> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        let mut parts = BTreeMap::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let mut s = String::new();
            if f.read_to_string(&mut s).is_ok() { parts.insert(f.name().to_owned(), s); }
        }
        Ok(parts)
    };

    let bytes = build_deck(&theme, "Notes", &[slide(Some("First"))?, slide(None)?, slide(Some("Third"))?])?;
    let parts = read(&bytes)?;
    let part = |name: &str| parts.get(name).with_context(|| format!("missing {name}"));
    let master = part("ppt/notesMasters/notesMaster1.xml")?;
    let doc = roxmltree::Document::parse(master)?;
    let clr = doc.descendants().find(|n| n.tag_name().name() == "clrMap").context("notes master has no clrMap")?;
    ensure!(clr.attributes().count() == 12, "clrMap needs all twelve mappings");
    for tb in doc.descendants().filter(|n| n.tag_name().name() == "txBody") {
        ensure!(tb.children().any(|c| c.tag_name().name() == "p"), "txBody without a:p");
    }
    ensure!(part("ppt/notesMasters/_rels/notesMaster1.xml.rels")?.contains("Target=\"../theme/theme2.xml\""));
    ensure!(part("ppt/theme/theme2.xml")? == part("ppt/theme/theme1.xml")?, "the notes theme copies the deck theme");
    let ct = part("[Content_Types].xml")?;
    ensure!(ct.contains("/ppt/notesMasters/notesMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml"));
    ensure!(ct.contains("/ppt/theme/theme2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml"));
    let pres = part("ppt/presentation.xml")?;
    let order: Vec<usize> = ["</p:sldMasterIdLst>", "<p:notesMasterIdLst><p:notesMasterId r:id=\"rIdSldrNotesMaster\"/>", "<p:sldIdLst>"]
        .iter().map(|s| pres.find(s).unwrap_or(usize::MAX)).collect();
    ensure!(order[0] < order[1] && order[1] < order[2] && order[2] != usize::MAX, "notesMasterIdLst between sldMasterIdLst and sldIdLst: {pres}");
    ensure!(part("ppt/_rels/presentation.xml.rels")?.contains("Id=\"rIdSldrNotesMaster\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster\" Target=\"notesMasters/notesMaster1.xml\""));
    for n in [1, 3] {
        let rels = part(&format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"))?;
        ensure!(rels.contains("/notesMaster\" Target=\"../notesMasters/notesMaster1.xml\""), "notes slide {n}: {rels}");
    }
    ensure!(!parts.contains_key("ppt/notesSlides/notesSlide2.xml"), "a slide without notes gets no notes slide");
    ensure!(parts.keys().filter(|p| p.starts_with("ppt/notesMasters/") && p.ends_with(".xml")).count() == 1);
    validate_package(&bytes)?.enforce(false)?;
    let imported = import(&bytes)?;
    ensure!(imported[0].notes.as_deref() == Some("First") && imported[2].notes.as_deref() == Some("Third"));

    let plain = read(&build_deck(&theme, "Plain", &[slide(None)?])?)?;
    ensure!(!plain.keys().any(|p| p.contains("notesMaster") || p == "ppt/theme/theme2.xml"), "no notes, no notes master");
    ensure!(!plain["ppt/presentation.xml"].contains("notesMasterIdLst"));
    Ok(())
}
