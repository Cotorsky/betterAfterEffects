//! The XMP of footage: its markers and descriptive fields.

use bae_model::ColdSort as _;
use bae_model::Value;

pub const DC: &str = "http://purl.org/dc/elements/1.1/";
pub const DM: &str = "http://ns.adobe.com/xmp/1.0/DynamicMedia/";
pub const FIELDS: &[(&str, &str, &str)] = &[
    (DC, "dc:title", "Document Title"),
    (DC, "dc:creator", "Author"),
    (DC, "dc:description", "Description"),
    (DC, "dc:subject", "Keywords"),
    (DC, "dc:rights", "Copyright Notice"),
    (DM, "xmpDM:scene", "Scene"),
    (DM, "xmpDM:shotName", "Shot Name"),
    (DM, "xmpDM:logComment", "Log Comment"),
];

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

/// Read descriptive fields at import, alongside the decoder's technical properties.
pub fn import_xmp(path: &std::path::Path, attrs: &mut std::collections::BTreeMap<String, Value>) {
    use std::io::Read as _;
    let Ok(file) = std::fs::File::open(path.with_extension("xmp")) else {
        return;
    };
    let mut xml = String::new();
    if file.take(2 << 20).read_to_string(&mut xml).is_err() {
        return;
    }
    let Ok(doc) = roxmltree::Document::parse(&xml) else {
        return;
    };
    for &(ns, field, _) in FIELDS {
        let name = field.split_once(':').unwrap().1;
        let key = (ns, name);
        let value = doc.descendants().find_map(|n| {
            if let Some(s) = n.attribute(key) {
                return Some(s.to_owned());
            }
            if !n.has_tag_name(key) {
                return None;
            }
            let strings: Vec<_> = n
                .descendants()
                .filter(|v| v.is_text())
                .filter_map(|v| v.text())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            Some(strings.join("; "))
        });
        if let Some(s) = value {
            attrs.insert(field.to_owned(), Value::String(s));
        }
    }
}

/// The markers of a file's XMP packet: every `xmpDM:Tracks` track (AE's
/// `comp_markers`, Premiere's Comment, Chapter, WebLink and FLVCuePoints),
/// times counted in the track's `xmpDM:frameRate` (`f30720` = 30720 a second,
/// `f30000s1001`). As AE 26 reads them (measured 2026-12-15): `name` becomes
/// the chapter and the cue point name, `location` the URL, `target` the
/// frame target.
pub fn xmp_markers(xml: &str) -> Vec<bae_motion::FootageMarker> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    // A property as an attribute (AE) or a child element (Premiere).
    fn field(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
        node.attribute((DM, name)).map(str::to_owned).or_else(|| {
            node.children()
                .find(|c| c.has_tag_name((DM, name)))
                .and_then(|c| c.text())
                .map(|t| t.trim().to_owned())
        })
    }
    // An `rdf:li` holds its properties directly or in an `rdf:Description`.
    fn body<'a, 'i>(li: roxmltree::Node<'a, 'i>) -> roxmltree::Node<'a, 'i> {
        li.children()
            .find(|c| c.has_tag_name((RDF, "Description")))
            .unwrap_or(li)
    }
    let mut out = Vec::new();
    for markers in doc
        .descendants()
        .filter(|n| n.has_tag_name((DM, "markers")))
    {
        let Some(track) = markers.parent_element() else {
            continue;
        };
        let (num, den) = field(track, "frameRate")
            .and_then(|r| {
                let r = r.strip_prefix('f')?;
                let (num, den) = r.split_once('s').unwrap_or((r, "1"));
                Some((num.parse::<i128>().ok()?, den.parse::<i128>().ok()?))
            })
            .filter(|&(n, d)| n > 0 && d > 0)
            .unwrap_or((1, 1));
        let time = |ticks: Option<String>| {
            let ticks: i128 = ticks?.parse().ok()?;
            let flicks = ticks * den * i128::from(bae_model::Time::FLICKS_PER_SECOND) / num;
            Some(bae_model::Time::from_flicks(i64::try_from(flicks).ok()?))
        };
        for li in markers.descendants().filter(|n| {
            n.has_tag_name((RDF, "li"))
                && n.parent_element().is_some_and(|p| {
                    p.has_tag_name((RDF, "Seq")) && p.parent_element() == Some(markers)
                })
        }) {
            let m = body(li);
            let Some(start) = time(field(m, "startTime")) else {
                continue;
            };
            let name = field(m, "name").filter(|n| !n.is_empty());
            out.push(bae_motion::FootageMarker {
                time: start,
                fields: bae_motion::MarkerFields {
                    duration: time(field(m, "duration")),
                    comment: field(m, "comment"),
                    chapter: name.clone(),
                    url: field(m, "location"),
                    frame_target: field(m, "target"),
                    cue_point_name: name,
                    ..Default::default()
                },
            });
        }
    }
    out.cold_sort_by_key(|m| m.time);
    out
}

/// The markers of the file at `path`: its embedded XMP, else a sidecar
/// `.xmp` next to it.
pub fn file_markers(path: &std::path::Path) -> Vec<bae_motion::FootageMarker> {
    let sidecar = || std::fs::read_to_string(path.with_extension("xmp")).ok();
    bae_media::xmp::packet(path)
        .or_else(sidecar)
        .map(|xml| xmp_markers(&xml))
        .unwrap_or_default()
}
