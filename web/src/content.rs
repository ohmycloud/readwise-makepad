//! Browser-safe projection of the core's canonical chapter blocks.
//! Never trust the Makepad HTML subset as a browser XSS sanitizer.
use readwise_core::{
    books::epub_meta::{ChapterInfo, LoadedChapters, TocEntry, split_blocks},
    vocab::{
        annotate::{RUBY_SEP, annotate_html},
        lemma::lemmatize,
    },
};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, OnceLock},
};

#[cfg(test)]
static PLAIN_TEXT_CLEANER: LazyLock<ammonia::Builder<'static>> = LazyLock::new(|| {
    let mut builder = ammonia::Builder::default();
    builder.tags(HashSet::new()).link_rel(None);
    builder
});

static ANNOTATE_CLEANER: LazyLock<ammonia::Builder<'static>> = LazyLock::new(|| {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(&["ruby", "rt", "rp"])
        .add_generic_attributes(&["id"])
        .add_tag_attributes("ruby", &["data-lemma", "data-known", "tabindex", "role"])
        .add_tag_attributes("span", &["class"])
        .add_tag_attributes("pre", &["class"])
        .add_tag_attributes("code", &["class"]);
    builder
});

pub struct Chapter {
    pub title: String,
    pub blocks: Vec<String>,
    pub text: Vec<String>,
    highlighted_code: Vec<OnceLock<String>>,
}

impl Chapter {
    /// Returns cached syntax-highlighted HTML for pure `<pre>` code blocks
    /// (which never receive ruby annotations), or `None` for prose/mixed blocks.
    pub fn cached_highlighted_code(&self, index: usize) -> Option<&str> {
        let block = self.blocks.get(index)?;
        if !block.starts_with("<pre")
            || !block.ends_with("</pre>")
            || block[..block.len() - "</pre>".len()].contains("</pre>")
        {
            return None;
        }
        let slot = self.highlighted_code.get(index)?;
        Some(
            slot.get_or_init(|| {
                let cleaned = ANNOTATE_CLEANER.clean(block).to_string();
                crate::syntax::highlight(&cleaned)
            })
            .as_str(),
        )
    }
}

pub struct BookContent {
    raw: Vec<ChapterInfo>,
    prepared: Vec<OnceLock<Chapter>>,
    sources: Arc<HashMap<String, usize>>,
    book_id: String,
    book_dir: PathBuf,
    pub toc: Vec<TocEntry>,
    media: Arc<Mutex<MediaRegistry>>,
    domain: OnceLock<Option<&'static str>>,
    pub bytes: usize,
}

#[derive(Default)]
struct MediaRegistry {
    files: Vec<PathBuf>,
    index: HashMap<PathBuf, usize>,
}

impl MediaRegistry {
    fn register(&mut self, path: PathBuf) -> usize {
        if let Some(&idx) = self.index.get(&path) {
            return idx;
        }
        let idx = self.files.len();
        self.index.insert(path.clone(), idx);
        self.files.push(path);
        idx
    }
}

impl BookContent {
    pub fn chapter_count(&self) -> usize {
        self.raw.len()
    }

    pub fn chapter_title(&self, index: usize) -> Option<&str> {
        self.raw.get(index).map(|c| c.title.as_str())
    }

    pub fn domain(&self) -> Option<&'static str> {
        *self.domain.get_or_init(|| {
            readwise_core::vocab::dictionary::detect_dominant_domain(
                self.raw.iter().map(|c| c.html.as_str()),
            )
        })
    }

    pub fn media_path(&self, index: usize) -> Option<PathBuf> {
        self.media.lock().unwrap().files.get(index).cloned()
    }

    #[cfg(test)]
    pub fn media_len(&self) -> usize {
        self.media.lock().unwrap().files.len()
    }

    #[cfg(test)]
    pub fn prepared_count(&self) -> usize {
        self.prepared.iter().filter(|c| c.get().is_some()).count()
    }

    /// Cheap blank check directly on raw PDF chapter HTML without running `ammonia`.
    pub fn is_blank_pdf_page(&self, index: usize) -> bool {
        self.raw
            .get(index)
            .is_some_and(readwise_core::books::epub_meta::is_blank_pdf_page)
    }

    /// Lazily sanitizes and splits a single chapter on first access, avoiding
    /// upfront work across hundreds of unopened PDF pages or EPUB chapters.
    pub fn chapter(&self, index: usize) -> Option<&Chapter> {
        self.prepared
            .get(index)?
            .get_or_init(|| self.prepare_chapter(index))
            .into()
    }

    fn prepare_chapter(&self, index: usize) -> Chapter {
        let raw = &self.raw[index];
        let media = self.media.clone();
        let root = self.book_dir.clone();
        let id = self.book_id.clone();
        let sources = self.sources.clone();
        let source = PathBuf::from(&raw.source_path);
        let mut cleaner = ammonia::Builder::default();
        cleaner
            .add_generic_attributes(&["id"])
            .add_tag_attributes("pre", &["class"])
            .add_tag_attributes("code", &["class"])
            .rm_tags(&["ruby", "rt", "rp"])
            .url_schemes(["http", "https"].into_iter().collect())
            .attribute_filter(move |tag, attr, value| {
                if matches!(tag, "pre" | "code") && attr == "class" {
                    return crate::syntax::language_class(value).map(Cow::Owned);
                }
                if attr == "id" || attr == "name" {
                    return Some(Cow::Owned(format!("content-{value}")));
                }
                if tag == "img" && attr == "src" {
                    let path = private_media(Path::new(value), &root)?;
                    let idx = media.lock().unwrap().register(path);
                    return Some(Cow::Owned(format!("/media/{id}/{idx}")));
                }
                if tag == "a" && attr == "href" {
                    if let Some(fragment) = value.strip_prefix('#') {
                        return Some(Cow::Owned(format!("#content-{fragment}")));
                    }
                    if value.starts_with("https://") || value.starts_with("http://") {
                        return Some(Cow::Borrowed(value));
                    }
                    let (target, fragment) = value.split_once('#').unwrap_or((value, ""));
                    let target = source.parent().unwrap_or(Path::new("")).join(target);
                    let target_idx = sources.get(&archive_path(&target))?;
                    let suffix = if fragment.is_empty() {
                        String::new()
                    } else {
                        format!("#content-{fragment}")
                    };
                    return Some(Cow::Owned(format!("/read/{id}/{target_idx}{suffix}")));
                }
                Some(Cow::Borrowed(value))
            });
        // Split BEFORE browser cleanup so native block numbers remain stable.
        let blocks: Vec<String> = split_blocks(&raw.html)
            .into_iter()
            .map(|block| cleaner.clean(&block).to_string())
            .collect();
        let text: Vec<String> = blocks
            .iter()
            .map(|block| canonical_block_text(block))
            .collect();
        let highlighted_code = (0..blocks.len()).map(|_| OnceLock::new()).collect();
        Chapter {
            title: raw.title.clone(),
            blocks,
            text,
            highlighted_code,
        }
    }
}

pub fn media_type(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

pub fn private_media(path: &Path, book_dir: &Path) -> Option<PathBuf> {
    let root = book_dir.canonicalize().ok()?;
    private_media_in_canonical_root(path, &root)
}

fn private_media_in_canonical_root(path: &Path, canonical_root: &Path) -> Option<PathBuf> {
    let path = path.canonicalize().ok()?;
    (path.starts_with(canonical_root) && path.is_file() && media_type(&path).is_some())
        .then_some(path)
}

fn prescan_chapter_media(html: &str, canonical_root: &Path, media: &mut MediaRegistry) {
    if !html.contains("<img") {
        return;
    }
    let mut rest = html;
    while let Some(img_pos) = rest.find("<img") {
        rest = &rest[img_pos + 4..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let attrs = &rest[..tag_end];
        rest = &rest[tag_end + 1..];
        if let Some(src_pos) = attrs.find("src=\"") {
            let after = &attrs[src_pos + 5..];
            if let Some(quote_end) = after.find('"') {
                let raw_src = html_escape::decode_html_entities(&after[..quote_end]);
                if let Some(path) =
                    private_media_in_canonical_root(Path::new(raw_src.as_ref()), canonical_root)
                {
                    media.register(path);
                }
            }
        }
    }
}

fn archive_path(path: &Path) -> String {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}

pub fn prepare(loaded: LoadedChapters, book_id: &str, book_dir: &Path) -> BookContent {
    let sources: Arc<HashMap<String, usize>> = Arc::new(
        loaded
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| (archive_path(Path::new(&c.source_path)), i))
            .collect(),
    );
    let bytes = loaded
        .chapters
        .iter()
        .map(|c| c.html.len() + c.title.len())
        .sum();
    let mut media = MediaRegistry::default();
    if let Ok(canonical_root) = book_dir.canonicalize() {
        for chapter in &loaded.chapters {
            prescan_chapter_media(&chapter.html, &canonical_root, &mut media);
        }
    }
    let prepared = (0..loaded.chapters.len()).map(|_| OnceLock::new()).collect();
    BookContent {
        raw: loaded.chapters,
        prepared,
        sources,
        book_id: book_id.to_owned(),
        book_dir: book_dir.to_owned(),
        toc: loaded.toc,
        media: Arc::new(Mutex::new(media)),
        domain: OnceLock::new(),
        bytes,
    }
}

/// Fast canonical text extraction for an already `ammonia`-sanitized block.
/// Matches `plain_text(&annotate(block, empty, empty))` (including `<br>` inside
/// `<pre>` becoming `\n`) without running two redundant `ammonia` parses or `syntect`.
fn canonical_block_text(cleaned_html: &str) -> String {
    let mut stripped = String::with_capacity(cleaned_html.len());
    let bytes = cleaned_html.as_bytes();
    let mut i = 0;
    let mut in_pre = false;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let start = i;
            let mut quote = None;
            i += 1;
            while i < bytes.len() {
                match (quote, bytes[i]) {
                    (Some(q), b) if q == b => quote = None,
                    (None, b'"' | b'\'') => quote = Some(bytes[i]),
                    (None, b'>') => {
                        i += 1;
                        break;
                    }
                    _ => {}
                }
                i += 1;
            }
            let tag = &cleaned_html[start..i];
            if tag == "<pre>" || tag.starts_with("<pre ") {
                in_pre = true;
            } else if tag == "</pre>" {
                in_pre = false;
            } else if in_pre && tag == "<br>" {
                stripped.push('\n');
            }
        } else {
            let next_tag = cleaned_html[i..]
                .find('<')
                .map_or(bytes.len(), |off| i + off);
            stripped.push_str(&cleaned_html[i..next_tag]);
            i = next_tag;
        }
    }
    html_escape::decode_html_entities(&stripped).into_owned()
}

/// Canonical DOM text, without annotation nodes. Unlike native TextFlow offsets,
/// these coordinates count exactly the browser text nodes (including code LF).
#[cfg(test)]
pub fn plain_text(html: &str) -> String {
    let text = PLAIN_TEXT_CLEANER.clean(html).to_string();
    html_escape::decode_html_entities(&text).into_owned()
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn annotate(block: &str, glosses: &HashMap<String, String>, known: &HashSet<String>) -> String {
    // The core emits Makepad's private ruby separator. Convert only that trusted
    // structure, escape glossary text before injection, and keep ALL ruby slots,
    // even for known words. Hiding rt must never change paragraph geometry.
    let annotated = annotate_html(block, glosses, &HashSet::new());
    let mut out = String::with_capacity(annotated.len() * 2);
    let mut rest = annotated.as_str();
    while let Some(start) = rest.find("<ruby>") {
        out.push_str(&rest[..start]);
        rest = &rest[start + "<ruby>".len()..];
        let Some(end) = rest.find("</ruby>") else {
            break;
        };
        let body = &rest[..end];
        if let Some((word, gloss)) = body.split_once(RUBY_SEP) {
            let lemma = lemmatize(word);
            let is_known = known.contains(&lemma)
                || known.contains(&readwise_core::vocab::lemma::normalize_token(word));
            out.push_str(&format!(
                "<ruby tabindex=\"0\" role=\"button\" data-lemma=\"{}\" data-known=\"{is_known}\"><span class=\"word\">{word}</span><rt>{gloss}</rt></ruby>",
                escape(&lemma),
            ));
        } else {
            out.push_str(&escape(body));
        }
        rest = &rest[end + "</ruby>".len()..];
    }
    out.push_str(rest);
    let cleaned = ANNOTATE_CLEANER.clean(&out).to_string();
    if cleaned.contains("<pre") {
        crate::syntax::highlight(&cleaned)
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use readwise_core::books::epub_meta::ChapterInfo;

    fn source(html: &str) -> LoadedChapters {
        LoadedChapters {
            chapters: vec![ChapterInfo {
                title: "Test".into(),
                html: html.into(),
                source_path: "text/ch1.xhtml".into(),
                figure_targets: HashMap::new(),
            }],
            toc: vec![],
        }
    }

    #[test]
    fn glossary_markup_is_text_and_known_words_keep_identical_ruby_slots() {
        let glosses =
            HashMap::from([("solitude".into(), escape("独处 <script>alert(1)</script>"))]);
        let unknown = annotate("<p>solitude</p>", &glosses, &HashSet::new());
        let known = annotate(
            "<p>solitude</p>",
            &glosses,
            &HashSet::from(["solitude".into()]),
        );
        assert!(!unknown.contains("<script>"));
        assert!(unknown.contains("&lt;script&gt;"));
        assert_eq!(
            unknown.replace("data-known=\"false\"", "data-known=\"true\""),
            known
        );
        assert!(known.contains("<rt>独处"));
    }

    #[test]
    fn browser_projection_removes_scripts_handlers_forms_and_untrusted_urls() {
        let root = tempfile::tempdir().unwrap();
        let html = r#"<p onclick="alert(1)" style="position:fixed">Safe<script>alert(2)</script><a href="javascript:alert(3)">link</a><img src="https://tracker.invalid/a.png" onerror="alert(4)"></p><iframe src="/api/known"></iframe><form action="/api/import"><input></form>"#;
        let book = prepare(source(html), "test", root.path());
        let html = book.chapter(0).unwrap().blocks.join("");
        for bad in [
            "<script",
            "onclick",
            "onerror",
            "javascript:",
            "<iframe",
            "<form",
            "<input",
            "position:fixed",
            "tracker.invalid",
        ] {
            assert!(!html.contains(bad), "{bad}: {html}");
        }
    }

    #[test]
    fn code_keeps_language_but_never_publisher_styles_or_glosses() {
        let root = tempfile::tempdir().unwrap();
        let book = prepare(
            source(
                "<pre id=\"code\" class=\"fixed language-rust\" style=\"position:fixed\"><code>fn main() {\n    let solitude = &quot;&lt;script&gt;&quot;;\n}</code></pre>",
            ),
            "test",
            root.path(),
        );
        let raw = &book.chapter(0).unwrap().blocks[0];
        assert!(raw.contains("class=\"language-rust\""));
        assert!(!raw.contains("position:fixed"));
        let result = annotate(
            raw,
            &HashMap::from([("solitude".into(), "独处".into())]),
            &HashSet::new(),
        );
        assert!(result.contains("style=\"color:"));
        assert!(result.contains("id=\"content-code\""));
        assert!(!result.contains("<ruby"));
        assert!(!result.contains("<script>"));
        assert_eq!(
            readwise_core::books::epub_meta::code_block_text(&result),
            readwise_core::books::epub_meta::code_block_text(raw)
        );
    }

    #[test]
    fn canonical_block_text_matches_annotated_plain_text_including_code_breaks() {
        let root = tempfile::tempdir().unwrap();
        let samples = [
            "<p>A &amp; B &lt;tag&gt; <em>italic</em> 中文🌿</p>",
            "<pre class=\"language-rust\"><code>let x = 1;<br>let y = &quot;a&gt;b&quot;;\n</code></pre>",
            "<p id=\"content-a>b\">hello <code>foo()</code></p>",
        ];
        for sample in samples {
            let book = prepare(source(sample), "test", root.path());
            let ch = book.chapter(0).unwrap();
            for (block, text) in ch.blocks.iter().zip(&ch.text) {
                let reference = plain_text(&annotate(block, &HashMap::new(), &HashSet::new()));
                assert_eq!(text, &reference, "block={block}");
            }
        }
    }

    #[test]
    fn media_is_confined_to_the_owned_book_directory() {
        let root = tempfile::tempdir().unwrap();
        let book = root.path().join("book");
        std::fs::create_dir(&book).unwrap();
        std::fs::write(book.join("image.png"), b"png").unwrap();
        std::fs::write(root.path().join("outside.png"), b"secret").unwrap();
        assert!(private_media(&book.join("image.png"), &book).is_some());
        assert!(private_media(&root.path().join("outside.png"), &book).is_none());
        let html = format!("<p><img src=\"{}\"></p>", book.join("image.png").display());
        let prepared = prepare(source(&html), "book-id", &book);
        assert!(
            prepared
                .chapter(0)
                .unwrap()
                .blocks
                .join("")
                .contains("/media/book-id/0")
        );
        assert_eq!(prepared.media_len(), 1);
        assert!(
            !prepared
                .chapter(0)
                .unwrap()
                .blocks
                .join("")
                .contains(&root.path().display().to_string())
        );
    }

    #[test]
    fn chapters_prepare_lazily_while_media_indices_remain_deterministic() {
        let root = tempfile::tempdir().unwrap();
        let book = root.path().join("book");
        std::fs::create_dir(&book).unwrap();
        std::fs::write(book.join("first.png"), b"png1").unwrap();
        std::fs::write(book.join("second.png"), b"png2").unwrap();
        let loaded = LoadedChapters {
            chapters: vec![
                ChapterInfo {
                    title: "One".into(),
                    html: format!("<p><img src=\"{}\"></p>", book.join("first.png").display()),
                    source_path: "ch1.xhtml".into(),
                    figure_targets: HashMap::new(),
                },
                ChapterInfo {
                    title: "Two".into(),
                    html: "<p>Middle chapter</p>".into(),
                    source_path: "ch2.xhtml".into(),
                    figure_targets: HashMap::new(),
                },
                ChapterInfo {
                    title: "Three".into(),
                    html: format!(
                        "<p><img src=\"{}\"></p><pre class=\"language-rust\"><code>let n = 1;</code></pre>",
                        book.join("second.png").display()
                    ),
                    source_path: "ch3.xhtml".into(),
                    figure_targets: HashMap::new(),
                },
            ],
            toc: vec![],
        };
        let prepared = prepare(loaded, "lazy-book", &book);
        assert_eq!(prepared.prepared_count(), 0);
        assert_eq!(prepared.media_len(), 2);
        assert!(prepared.media_path(0).unwrap().ends_with("first.png"));
        assert!(prepared.media_path(1).unwrap().ends_with("second.png"));

        // Opening chapter 2 first prepares only chapter 2 and keeps media index 1.
        let ch2 = prepared.chapter(2).unwrap();
        assert_eq!(prepared.prepared_count(), 1);
        assert!(ch2.blocks.join("").contains("/media/lazy-book/1"));
        assert!(ch2.cached_highlighted_code(1).unwrap().contains("data-syntax=\"true\""));
        assert!(ch2.cached_highlighted_code(0).is_none());
    }
}
