//! Speaker notes as native notesSlide parts (export) and extraction (import).
//! Notes are plain-markdown text; they never fetch or embed external content.
use anyhow::{bail, Context, Result};
use roxmltree::Node;
use crate::{package::{Package, A, P, R}, SlideInput, mdooxml};

const NOTES_CT: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml";
const NOTES_MASTER_CT: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml";
const THEME_CT: &str = "application/vnd.openxmlformats-officedocument.theme+xml";

/// Emit a notesSlide part for every slide carrying notes, wire the slide's
/// relationship to it, add a back-reference rel, and register the content type.
pub(crate) fn attach(parts: &mut Vec<(String, String)>, slides: &[SlideInput]) -> Result<()> {
    let mut overrides = String::new();
    let mut added = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let Some(notes) = slide.details.notes.as_ref().filter(|n| !n.trim().is_empty()) else { continue; };
        let n = i + 1;
        let notes_path = format!("ppt/notesSlides/notesSlide{n}.xml");
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notes xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 2"/><p:cNvSpPr/><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>
<p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 3"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{}</p:txBody></p:sp>
</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#,
            mdooxml::notes_paragraphs(notes, slide.details.language.as_deref().unwrap_or("en")).join("")
        );
        // Slide rels get a notesSlide relationship (rId is unique per slide).
        let slide_rels = parts.iter_mut().find(|(p, _)| p == &format!("ppt/slides/_rels/slide{n}.xml.rels"))
            .context("missing slide relationships")?;
        slide_rels.1 = slide_rels.1.replace("</Relationships>",
            &format!("<Relationship Id=\"rIdN{n}\" Type=\"{R}/notesSlide\" Target=\"../notesSlides/notesSlide{n}.xml\"/></Relationships>"));
        added.push((notes_path.clone(), xml));
        added.push((format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="{R}/slide" Target="../slides/slide{n}.xml"/>
</Relationships>"#)));
        overrides.push_str(&format!("<Override PartName=\"/ppt/notesSlides/notesSlide{n}.xml\" ContentType=\"{NOTES_CT}\"/>"));
    }
    if !added.is_empty() {
        let ct = parts.iter_mut().find(|(p, _)| p == "[Content_Types].xml").context("missing content types")?;
        ct.1 = ct.1.replace("</Types>", &format!("{overrides}</Types>"));
        parts.extend(added);
        link_notes_master(parts)?;
    }
    Ok(())
}

/// Every notes slide needs a notes master (PowerPoint refuses or repairs a
/// deck whose notes slides have none; trx-v2mp). Use the package's own when it
/// has one (a template), else add a minimal one with its own theme, listed in
/// presentation.xml. Then point every notes slide at it.
fn link_notes_master(parts: &mut Vec<(String, String)>) -> Result<()> {
    let existing = parts
        .iter()
        .map(|(p, _)| p.as_str())
        .find(|p| p.starts_with("ppt/notesMasters/") && is_xml_part(p))
        .map(str::to_string);
    let master = match existing {
        Some(path) => path,
        None => add_notes_master(parts)?,
    };
    let file = master.rsplit('/').next().context("notes master path")?.to_string();
    for (path, xml) in parts.iter_mut() {
        if path.starts_with("ppt/notesSlides/_rels/") && !xml.contains("/notesMaster\"") {
            *xml = xml.replace(
                "</Relationships>",
                &format!("<Relationship Id=\"rIdSldrNotesMaster\" Type=\"{R}/notesMaster\" Target=\"../notesMasters/{file}\"/></Relationships>"),
            );
        }
    }
    Ok(())
}

/// An XML part that is not a relationships part.
fn is_xml_part(path: &str) -> bool {
    std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) && !path.contains("/_rels/")
}

fn add_notes_master(parts: &mut Vec<(String, String)>) -> Result<String> {
    let has = |parts: &Vec<(String, String)>, p: &str| parts.iter().any(|(q, _)| q == p);
    // The notes master gets its own theme, a copy of the deck's.
    let theme = parts
        .iter()
        .find(|(p, _)| p == "ppt/theme/theme1.xml")
        .or_else(|| parts.iter().find(|(p, _)| p.starts_with("ppt/theme/") && is_xml_part(p)))
        .map(|(_, x)| x.clone())
        .context("the deck has no theme for its notes master")?;
    let theme_path = (2..1000)
        .map(|n| format!("ppt/theme/theme{n}.xml"))
        .find(|p| !has(parts, p))
        .context("no free theme name")?;
    let theme_file = theme_path.rsplit('/').next().unwrap_or("theme2.xml").to_string();
    let master_path = "ppt/notesMasters/notesMaster1.xml".to_string();

    let pres = parts.iter_mut().find(|(p, _)| p == "ppt/presentation.xml").context("missing presentation part")?;
    if !pres.1.contains("<p:notesMasterIdLst") {
        let list = "<p:notesMasterIdLst><p:notesMasterId r:id=\"rIdSldrNotesMaster\"/></p:notesMasterIdLst>";
        let at = pres.1.find("</p:sldMasterIdLst>").map(|i| i + "</p:sldMasterIdLst>".len())
            .context("presentation has no slide master list")?;
        pres.1.insert_str(at, list);
    }
    let rels = parts.iter_mut().find(|(p, _)| p == "ppt/_rels/presentation.xml.rels").context("missing presentation relationships")?;
    rels.1 = rels.1.replace(
        "</Relationships>",
        &format!("<Relationship Id=\"rIdSldrNotesMaster\" Type=\"{R}/notesMaster\" Target=\"notesMasters/notesMaster1.xml\"/></Relationships>"),
    );
    let ct = parts.iter_mut().find(|(p, _)| p == "[Content_Types].xml").context("missing content types")?;
    ct.1 = ct.1.replace(
        "</Types>",
        &format!("<Override PartName=\"/{master_path}\" ContentType=\"{NOTES_MASTER_CT}\"/><Override PartName=\"/{theme_path}\" ContentType=\"{THEME_CT}\"/></Types>"),
    );
    parts.push((theme_path, theme));
    parts.push((
        "ppt/notesMasters/_rels/notesMaster1.xml.rels".into(),
        format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/theme" Target="../theme/{theme_file}"/></Relationships>"#),
    ));
    parts.push((master_path.clone(), NOTES_MASTER_XML.to_string()));
    Ok(master_path)
}

/// A minimal notes master on the portrait notes page (6858000 x 9144000 EMU):
/// slide image above, notes body below, as PowerPoint lays it out.
const NOTES_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notesMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
<p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="381000" y="685800"/><a:ext cx="6096000" cy="3429000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp>
<p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 2"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" sz="quarter" idx="3"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="4343400"/><a:ext cx="5486400" cy="4114800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0"/><a:lstStyle/><a:p><a:pPr lvl="0"/><a:r><a:rPr lang="en-US"/><a:t>Notes</a:t></a:r></a:p></p:txBody></p:sp>
</p:spTree></p:cSld>
<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
<p:notesStyle><a:lvl1pPr marL="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:defRPr sz="1200" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl1pPr></p:notesStyle>
</p:notesMaster>"#;

/// Extract the notes text for a slide from its rels, or `None` when no
/// notesSlide exists. Notes with unsupported external references are surfaced
/// by the caller's report; the text itself is inert Markdown.
pub(crate) fn extract(package: &Package, slide_rels: &[crate::package::Relationship]) -> Result<Option<String>> {
    let Some(rel) = slide_rels.iter().find(|r| r.kind == format!("{R}/notesSlide") && !r.external) else {
        return Ok(None);
    };
    let doc = package.xml(&rel.target)?;
    // The body placeholder lives in a <p:sp>; prefer ph type="body" over sldImg.
    let body: Option<Node<'_, '_>> = doc.descendants()
        .filter(|n| n.has_tag_name((P, "ph")) && n.attribute("type").is_none_or(|t| t != "sldImg"))
        .find_map(|ph| ph.ancestors().find(|n| n.has_tag_name((P, "sp"))))
        .and_then(|sp| sp.descendants().find(|n| n.has_tag_name((P, "txBody"))));
    let Some(body) = body else { bail!("notes slide has no notes body"); };
    let mut out = String::new();
    for para in body.descendants().filter(|n| n.has_tag_name((A, "p"))) {
        let runs = para.children().filter(|n| n.has_tag_name((A, "r")))
            .map(|r| r.children().filter(|n| n.has_tag_name((A, "t"))).filter_map(|n| n.text()).collect::<String>())
            .collect::<Vec<_>>();
        if runs.is_empty() { continue; }
        if !out.is_empty() { out.push('\n'); }
        out.push_str(&runs.join(""));
    }
    let value = out.trim();
    Ok(if value.is_empty() { None } else { Some(value.to_owned()) })
}
