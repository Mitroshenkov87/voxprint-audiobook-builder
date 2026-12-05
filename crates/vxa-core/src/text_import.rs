//! Text import: `.txt` (UTF-8), `.fb2` and `.epub`.
//!
//! The full text lands in `text/source.txt`; chapter hints (title + byte
//! offset) land in `text/hints.json` for FB2 sections and EPUB spine items.

use std::io::Read;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesText, Event};
use serde::{Deserialize, Serialize};

use crate::chapters::{self, ChapterHint};
use crate::error::{Result, VxaError};
use crate::project::Project;

/// Result of parsing one source document.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ImportedText {
    pub text: String,
    pub hints: Vec<ChapterHint>,
    /// Book title found inside the document (FB2 `<book-title>`, EPUB `dc:title`).
    pub title: Option<String>,
}

/// Import a source file into the project: writes `text/source.txt` and
/// `text/hints.json`, sets `project.source`, saves `project.json`.
pub fn import(project: &mut Project, file: &Path) -> Result<ImportedText> {
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| VxaError::usage(format!("cannot tell the format of {}", file.display())))?;
    let bytes = std::fs::read(file)
        .map_err(|e| VxaError::failed(format!("cannot read {}: {e}", file.display())))?;
    let imported = match ext.as_str() {
        "txt" => import_txt(&bytes)?,
        "fb2" => import_fb2(&bytes)?,
        "epub" => import_epub(&bytes)?,
        other => {
            return Err(VxaError::usage(format!(
                "unsupported format .{other} (expected .txt, .fb2 or .epub)"
            )));
        }
    };

    std::fs::create_dir_all(project.text_dir())?;
    std::fs::write(project.text_dir().join("source.txt"), &imported.text)?;
    chapters::write_hints(project, &imported.hints)?;
    project.source = file.file_name().map(|n| n.to_string_lossy().into_owned());
    if let Some(title) = &imported.title
        && !title.trim().is_empty()
    {
        project.title = title.trim().to_string();
    }
    project.save()?;
    Ok(imported)
}

/// Decode bytes as UTF-8 (BOM allowed), normalizing CRLF to LF.
fn decode_utf8(bytes: &[u8]) -> Result<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| VxaError::failed("the file is not valid UTF-8".to_string()))?;
    Ok(text.replace("\r\n", "\n"))
}

/// Plain text: the whole file, no hints.
pub fn import_txt(bytes: &[u8]) -> Result<ImportedText> {
    Ok(ImportedText {
        text: decode_utf8(bytes)?,
        ..ImportedText::default()
    })
}

// --- FB2 -----------------------------------------------------------------

/// `FictionBook`: `<body>` sections become chapter hints; `<p>` text is kept,
/// `<empty-line/>` and section titles become paragraph breaks.
pub fn import_fb2(bytes: &[u8]) -> Result<ImportedText> {
    let xml = decode_utf8(bytes)?;
    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(false);

    let mut out = String::new();
    let mut hints: Vec<ChapterHint> = Vec::new();
    let mut book_title: Option<String> = None;

    let mut in_body = false;
    let mut section_wants_title = 0usize; // section depth that still needs its hint
    let mut in_section_title = false;
    let mut in_book_title = false;
    let mut in_p = false;
    let mut buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                match name.as_slice() {
                    b"body" => {
                        // Skip named bodies (notes, comments).
                        let named = e
                            .attributes()
                            .flatten()
                            .any(|a| a.key.as_ref().as_bytes() == b"name");
                        if !named {
                            in_body = true;
                        }
                    }
                    b"section" if in_body => section_wants_title += 1,
                    b"title" if in_body && section_wants_title > 0 && !in_section_title => {
                        in_section_title = true;
                        buf.clear();
                    }
                    b"book-title" if !in_body => {
                        in_book_title = true;
                        buf.clear();
                    }
                    b"p" if in_body && !in_section_title => {
                        in_p = true;
                        buf.clear();
                    }
                    b"empty-line" if in_p => {
                        let para = normalize_ws(&buf);
                        if !para.is_empty() {
                            out.push_str(&para);
                            out.push_str("\n\n");
                        }
                        buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref().as_bytes() == b"empty-line" && in_p {
                    let para = normalize_ws(&buf);
                    if !para.is_empty() {
                        out.push_str(&para);
                        out.push_str("\n\n");
                    }
                    buf.clear();
                }
            }
            Ok(Event::Text(e)) => {
                if in_section_title || in_book_title || in_p {
                    buf.push_str(&xml_text(&e));
                }
            }
            Ok(Event::CData(e)) => {
                if in_section_title || in_book_title || in_p {
                    buf.push_str(&String::from_utf8_lossy(e.as_ref().as_bytes()));
                }
            }
            Ok(Event::End(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                match name.as_slice() {
                    b"body" => in_body = false,
                    b"section" if in_body => {
                        section_wants_title = section_wants_title.saturating_sub(1);
                    }
                    b"title" if in_section_title => {
                        in_section_title = false;
                        section_wants_title = section_wants_title.saturating_sub(1);
                        let title = normalize_ws(&buf);
                        if !title.is_empty() {
                            hints.push(ChapterHint {
                                title: title.clone(),
                                offset: out.len(),
                            });
                            out.push_str(&title);
                            out.push_str("\n\n");
                        }
                        buf.clear();
                    }
                    b"book-title" if in_book_title => {
                        in_book_title = false;
                        let title = normalize_ws(&buf);
                        if !title.is_empty() && book_title.is_none() {
                            book_title = Some(title);
                        }
                        buf.clear();
                    }
                    b"p" if in_p => {
                        in_p = false;
                        let para = normalize_ws(&buf);
                        if !para.is_empty() {
                            out.push_str(&para);
                            out.push_str("\n\n");
                        }
                        buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(VxaError::failed(format!("invalid FB2 XML: {e}"))),
            _ => {}
        }
    }

    Ok(ImportedText {
        text: out.trim().to_string(),
        hints,
        title: book_title,
    })
}

// --- EPUB ----------------------------------------------------------------

/// EPUB: `container.xml` -> OPF -> spine order; each spine item is one
/// chapter hint; XHTML is stripped to text with paragraph breaks.
pub fn import_epub(bytes: &[u8]) -> Result<ImportedText> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| VxaError::failed(format!("not a valid EPUB (zip): {e}")))?;

    let container = read_zip_entry(&mut zip, "META-INF/container.xml")
        .map_err(|e| VxaError::failed(format!("invalid EPUB: {e}")))?;
    let opf_path = parse_container(&container).ok_or_else(|| {
        VxaError::failed("invalid EPUB: no rootfile in container.xml".to_string())
    })?;
    let opf = read_zip_entry(&mut zip, &opf_path)
        .map_err(|e| VxaError::failed(format!("invalid EPUB: cannot read {opf_path}: {e}")))?;
    let package = parse_opf(&opf)?;
    let base = opf_path.rsplit_once('/').map(|(dir, _)| dir.to_string());

    let mut out = String::new();
    let mut hints = Vec::new();
    for (i, idref) in package.spine.iter().enumerate() {
        let Some(item) = package.manifest.get(idref) else {
            continue;
        };
        if !item.media_type.contains("html") {
            continue;
        }
        let path = normalize_zip_path(base.as_deref(), &item.href);
        let Ok(xhtml) = read_zip_entry(&mut zip, &path) else {
            continue;
        };
        let (text, heading) = strip_xhtml(&xhtml);
        if text.trim().is_empty() {
            continue;
        }
        let title = heading
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| format!("Chapter {}", i + 1));
        hints.push(ChapterHint {
            title,
            offset: out.len(),
        });
        out.push_str(text.trim());
        out.push_str("\n\n");
    }

    if hints.is_empty() {
        return Err(VxaError::failed(
            "the EPUB has no readable spine items".to_string(),
        ));
    }
    Ok(ImportedText {
        text: out.trim().to_string(),
        hints,
        title: package.title,
    })
}

fn read_zip_entry(
    zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
    name: &str,
) -> std::io::Result<String> {
    let mut entry = zip
        .by_name(name)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string()))?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn parse_container(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if e.local_name().as_ref().as_bytes() == b"rootfile" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref().as_bytes() == b"full-path" {
                            return Some(
                                String::from_utf8_lossy(attr.value.as_ref().as_bytes())
                                    .into_owned(),
                            );
                        }
                    }
                }
            }
            Ok(Event::Eof) => return None,
            Err(_) => return None,
            _ => {}
        }
    }
}

#[derive(Default)]
struct OpfPackage {
    manifest: std::collections::HashMap<String, OpfItem>,
    spine: Vec<String>,
    title: Option<String>,
}

struct OpfItem {
    href: String,
    media_type: String,
}

fn parse_opf(xml: &str) -> Result<OpfPackage> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut package = OpfPackage::default();
    let mut in_metadata_title = false;
    let mut buf = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                match name.as_slice() {
                    b"item" => {
                        let mut id = None;
                        let mut href = None;
                        let mut media_type = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref().as_bytes() {
                                b"id" => {
                                    id = Some(
                                        String::from_utf8_lossy(attr.value.as_ref().as_bytes())
                                            .into_owned(),
                                    );
                                }
                                b"href" => {
                                    href = Some(
                                        String::from_utf8_lossy(attr.value.as_ref().as_bytes())
                                            .into_owned(),
                                    );
                                }
                                b"media-type" => {
                                    media_type =
                                        String::from_utf8_lossy(attr.value.as_ref().as_bytes())
                                            .into_owned();
                                }
                                _ => {}
                            }
                        }
                        if let (Some(id), Some(href)) = (id, href) {
                            package.manifest.insert(id, OpfItem { href, media_type });
                        }
                    }
                    b"itemref" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref().as_bytes() == b"idref" {
                                package.spine.push(
                                    String::from_utf8_lossy(attr.value.as_ref().as_bytes())
                                        .into_owned(),
                                );
                            }
                        }
                    }
                    b"title" => {
                        in_metadata_title = true;
                        buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if in_metadata_title {
                    buf.push_str(&xml_text(&e));
                }
            }
            Ok(Event::End(e)) => {
                if e.local_name().as_ref().as_bytes() == b"title" && in_metadata_title {
                    in_metadata_title = false;
                    let title = normalize_ws(&buf);
                    if !title.is_empty() && package.title.is_none() {
                        package.title = Some(title);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(VxaError::failed(format!("invalid EPUB OPF: {e}"))),
            _ => {}
        }
    }
    Ok(package)
}

/// Join an OPF-relative href onto the OPF dir and normalize `.` / `..`.
fn normalize_zip_path(base: Option<&str>, href: &str) -> String {
    let mut parts: Vec<&str> = match base {
        Some(dir) if !href.starts_with('/') => dir.split('/').filter(|p| !p.is_empty()).collect(),
        _ => Vec::new(),
    };
    for part in href.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Strip XHTML to plain text: block-level tags become paragraph breaks,
/// scripts/styles are dropped. Returns (text, first heading text).
fn strip_xhtml(src: &str) -> (String, Option<String>) {
    let mut reader = Reader::from_str(src);
    reader.config_mut().trim_text(false);
    let mut out = String::new();
    let mut first_heading: Option<String> = None;
    let mut heading_depth = 0usize;
    let mut heading_buf = String::new();
    let mut skip_depth = 0usize;

    let is_heading = |n: &[u8]| matches!(n, b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6");
    let is_block = |n: &[u8]| {
        matches!(
            n,
            b"p" | b"div"
                | b"li"
                | b"section"
                | b"article"
                | b"blockquote"
                | b"tr"
                | b"table"
                | b"ul"
                | b"ol"
                | b"header"
                | b"footer"
                | b"aside"
                | b"nav"
                | b"br"
                | b"hr"
        )
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                if matches!(name.as_slice(), b"script" | b"style" | b"head") {
                    skip_depth += 1;
                } else if is_heading(&name) {
                    push_marker(&mut out);
                    heading_depth += 1;
                    heading_buf.clear();
                } else if is_block(&name) {
                    push_marker(&mut out);
                }
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                if is_block(&name) {
                    push_marker(&mut out);
                }
            }
            Ok(Event::Text(e)) => {
                if skip_depth == 0 {
                    let t = xml_text(&e);
                    out.push_str(&t);
                    if heading_depth > 0 {
                        heading_buf.push_str(&t);
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if skip_depth == 0 {
                    let t = String::from_utf8_lossy(e.as_ref().as_bytes()).into_owned();
                    out.push_str(&t);
                    if heading_depth > 0 {
                        heading_buf.push_str(&t);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                if matches!(name.as_slice(), b"script" | b"style" | b"head") {
                    skip_depth = skip_depth.saturating_sub(1);
                } else if is_heading(&name) {
                    if heading_depth > 0 {
                        heading_depth -= 1;
                        if heading_depth == 0 && first_heading.is_none() {
                            let h = normalize_ws(&heading_buf);
                            if !h.is_empty() {
                                first_heading = Some(h);
                            }
                        }
                    }
                    push_marker(&mut out);
                } else if is_block(&name) {
                    push_marker(&mut out);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break, // tolerate broken XHTML; keep what we have
            _ => {}
        }
    }

    (normalize_paragraphs(&out), first_heading)
}

/// Insert a paragraph marker (`\n\n`) unless we are at the start or already
/// have one.
fn push_marker(out: &mut String) {
    let trimmed_len = out.trim_end().len();
    out.truncate(trimmed_len);
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push_str("\n\n");
    }
}

/// Decode and unescape a text event (UTF-8, standard XML entities).
fn xml_text(e: &BytesText) -> String {
    let raw = String::from_utf8_lossy(e.as_ref().as_bytes()).into_owned();
    quick_xml::escape::unescape(&raw)
        .map(std::borrow::Cow::into_owned)
        .unwrap_or(raw)
}

/// Collapse all whitespace runs (incl. newlines and NBSP) to single spaces.
fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Turn marker-separated blocks into clean `\n\n`-separated paragraphs.
fn normalize_paragraphs(s: &str) -> String {
    s.split("\n\n")
        .map(normalize_ws)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FB2: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0">
  <description>
    <title-info><book-title>Тестовая книга</book-title></title-info>
  </description>
  <body>
    <section>
      <title><p>Глава 1</p></title>
      <p>Первый абзац <emphasis>книги</emphasis>.</p>
      <p>Второй абзац.</p>
    </section>
    <section>
      <title><p>Глава 2</p></title>
      <p>Текст второй главы.</p>
    </section>
  </body>
</FictionBook>"#;

    #[test]
    fn fb2_sections_become_hints() {
        let imported = import_fb2(FB2.as_bytes()).unwrap();
        assert_eq!(imported.title.as_deref(), Some("Тестовая книга"));
        assert_eq!(imported.hints.len(), 2);
        assert_eq!(imported.hints[0].title, "Глава 1");
        assert_eq!(imported.hints[1].title, "Глава 2");
        assert_eq!(imported.hints[0].offset, 0);
        assert!(imported.text.contains("Первый абзац книги."));
        assert!(imported.text.contains("Текст второй главы."));
        // Offsets point at the chapter starts in the final text.
        assert_eq!(
            &imported.text[imported.hints[1].offset..imported.hints[1].offset + "Глава 2".len()],
            "Глава 2"
        );
    }

    #[test]
    fn txt_bom_and_crlf() {
        let bytes = b"\xef\xbb\xbfLine one.\r\nLine two.\r\n";
        let imported = import_txt(bytes).unwrap();
        assert_eq!(imported.text, "Line one.\nLine two.\n");
        assert!(imported.hints.is_empty());
    }

    #[test]
    fn txt_invalid_utf8_fails() {
        let bytes = b"\xff\xfe invalid";
        assert_eq!(import_txt(bytes).unwrap_err().code(), 2);
    }

    #[test]
    fn epub_spine_order_and_strip() {
        let epub = build_test_epub();
        let imported = import_epub(&epub).unwrap();
        assert_eq!(imported.title.as_deref(), Some("Tiny Book"));
        assert_eq!(imported.hints.len(), 2);
        assert_eq!(imported.hints[0].title, "One");
        assert!(imported.text.contains("First chapter text."));
        assert!(imported.text.contains("Second chapter text."));
        assert!(!imported.text.contains("style"));
        let pos1 = imported.text.find("First chapter").unwrap();
        let pos2 = imported.text.find("Second chapter").unwrap();
        assert!(pos1 < pos2);
    }

    #[test]
    fn zip_path_normalization() {
        assert_eq!(
            normalize_zip_path(Some("OEBPS"), "ch1.xhtml"),
            "OEBPS/ch1.xhtml"
        );
        assert_eq!(
            normalize_zip_path(Some("OEBPS"), "text/../ch1.xhtml"),
            "OEBPS/ch1.xhtml"
        );
        assert_eq!(normalize_zip_path(None, "a/b.xhtml"), "a/b.xhtml");
    }

    /// Build a tiny two-chapter EPUB in memory.
    pub fn build_test_epub() -> Vec<u8> {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            let files: &[(&str, &str)] = &[
                (
                    "META-INF/container.xml",
                    r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
                ),
                (
                    "OEBPS/content.opf",
                    r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Tiny Book</dc:title></metadata>
  <manifest>
    <item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="ch2.xhtml" media-type="application/xhtml+xml"/>
    <item id="css" href="style.css" media-type="text/css"/>
  </manifest>
  <spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#,
                ),
                (
                    "OEBPS/ch1.xhtml",
                    r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>One</title><style>body{color:red}</style></head>
<body><h1>One</h1><p>First chapter text.</p></body></html>"#,
                ),
                (
                    "OEBPS/ch2.xhtml",
                    r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Two</title></head>
<body><h1>Two</h1><p>Second chapter text.</p></body></html>"#,
                ),
            ];
            for (name, body) in files {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.into_inner()
    }
}
