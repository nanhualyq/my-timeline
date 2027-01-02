//! Manual full-text fetching: decode an article page, extract its main
//! content, resolve references, and sanitize it through the shared entry
//! policy.
//!
//! The extractor is deliberately modest and built on `scraper`'s mutable tree:
//! prune obvious chrome, score candidate containers by their prose, serialize
//! the winner, then let `sanitize::entry_html_resolved` apply the same policy
//! as every other body and resolve relative references against the page base.
//! A page without enough visible text is refused rather than stored.

use crate::db;
use crate::fetch;
use crate::reader::SharedConn;
use crate::rowdetail;
use crate::sanitize;
use encoding_rs::Encoding;
use scraper::node::Element;
use scraper::{ElementRef, Html, Node, Selector};
use url::Url;

/// Fewer visible characters than this after sanitization is treated as "no
/// article content found": it catches JavaScript shells and error pages while
/// still accepting short news briefs.
pub const MIN_ARTICLE_CHARS: usize = 20;

/// Tags whose content is never article prose or media.
const PRUNE_TAGS: &[&str] = &[
    "script", "style", "noscript", "template", "svg", "canvas", "iframe", "form", "input",
    "button", "select", "option", "textarea", "nav", "header", "footer", "aside", "dialog",
    "menu", "object", "embed",
];

/// Class/id tokens that mark page chrome rather than the article.
const NEGATIVE_TOKENS: &[&str] = &[
    "comment", "comments", "share", "sharing", "social", "related", "sidebar", "menu", "nav",
    "navbar", "navigation", "ad", "ads", "advert", "advertisement", "promo", "promotion",
    "subscribe", "newsletter", "cookie", "cookies", "banner", "widget", "breadcrumb",
    "breadcrumbs", "sponsor", "sponsored",
];

/// Class/id tokens that suggest a content container.
const POSITIVE_TOKENS: &[&str] = &[
    "article", "content", "entry", "post", "story", "main", "body", "text",
];

/// Decode page bytes using the page's declared encoding: BOM first, then the
/// `Content-Type` charset, then a `<meta>` charset in the first 1024 bytes,
/// with lossy UTF-8 as the last resort.
pub fn decode_html(bytes: &[u8], content_type: Option<&str>) -> String {
    if let Some((encoding, bom_len)) = Encoding::for_bom(bytes) {
        let (text, _, _) = encoding.decode(&bytes[bom_len..]);
        return text.into_owned();
    }
    if let Some(label) = content_type.and_then(charset_from_content_type) {
        if let Some(encoding) = Encoding::for_label(label.as_bytes()) {
            let (text, _, _) = encoding.decode(bytes);
            return text.into_owned();
        }
    }
    if let Some(label) = meta_charset(&bytes[..bytes.len().min(1024)]) {
        if let Some(encoding) = Encoding::for_label(label.as_bytes()) {
            let (text, _, _) = encoding.decode(bytes);
            return text.into_owned();
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Whether a response's content type is an HTML document (or absent, in which
/// case the extractor decides by content).
pub fn is_html_content_type(content_type: Option<&str>) -> bool {
    let Some(value) = content_type else {
        return true;
    };
    let mime = value
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime.is_empty() || mime == "text/html" || mime == "application/xhtml+xml"
}

fn charset_from_content_type(value: &str) -> Option<String> {
    for part in value.split(';').skip(1) {
        let Some((name, raw)) = part.split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("charset") {
            continue;
        }
        let label = raw.trim().trim_matches(|c| c == '"' || c == '\'');
        if !label.is_empty() {
            return Some(label.to_string());
        }
    }
    None
}

fn meta_charset(head: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(head);
    let lower = text.to_ascii_lowercase();
    let mut search = lower.as_str();
    while let Some(pos) = search.find("<meta") {
        let after = &search[pos..];
        let end = after.find('>').map(|i| i + 1).unwrap_or(after.len());
        let tag = &after[..end];
        if let Some(cpos) = tag.find("charset") {
            let rest = &tag[cpos + "charset".len()..];
            let rest = rest
                .trim_start_matches(|c: char| c == '=' || c == '"' || c == '\'' || c.is_whitespace());
            let label: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            if !label.is_empty() {
                return Some(label);
            }
        }
        if end == 0 {
            break;
        }
        search = &after[end..];
    }
    None
}

/// Extract the main article HTML from `html` (whose address after redirects is
/// `page_url`), resolving references against the page's base and sanitizing
/// through the shared entry policy. `None` when the page carries no readable
/// article text.
pub fn extract_article(html: &str, page_url: &str) -> Option<String> {
    let mut document = Html::parse_document(html);
    let base = document_base(&document, page_url);
    prune(&mut document);
    let fragment = {
        let chosen = choose_candidate(&document)?;
        chosen.inner_html()
    };
    let sanitized = sanitize::entry_html_resolved(&fragment, &base);
    let visible = rowdetail::plain_text(&sanitized)
        .chars()
        .filter(|c| !c.is_whitespace())
        .count();
    if visible < MIN_ARTICLE_CHARS {
        None
    } else {
        Some(sanitized)
    }
}

/// Fetch the entry's linked article page, extract and store its main content
/// as the entry's displayed body, and return the effective entry.
///
/// The connection lock is held only to read the link and to write the result;
/// the network request and extraction happen without it. Errors are the reason
/// shown to the reader, and leave the entry untouched.
pub async fn fetch_and_store(
    conn: SharedConn,
    entry_id: i64,
) -> Result<db::EntryDto, String> {
    let link = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::entry_link(&guard, entry_id).map_err(|e| e.to_string())?
    };
    let link = match link {
        None => return Err(format!("entry {entry_id} not found")),
        Some(link) => link,
    };
    let link = link
        .map(|link| link.trim().to_string())
        .filter(|link| is_http_link(link))
        .ok_or_else(|| "This entry has no article link to fetch.".to_string())?;

    let page = fetch::fetch_page(&link).await.map_err(|e| e.message)?;
    if !is_html_content_type(page.content_type.as_deref()) {
        return Err("The linked page is not an HTML document.".to_string());
    }
    let html = decode_html(&page.bytes, page.content_type.as_deref());
    let extracted = extract_article(&html, &page.final_url)
        .ok_or_else(|| "No article content was found on the linked page.".to_string())?;

    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_entry_full_text(&guard, entry_id, &extracted)?;
    db::get_entry(&guard, entry_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("entry {entry_id} not found"))
}

fn is_http_link(link: &str) -> bool {
    Url::parse(link).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// The page's declared base address resolved against its final URL, or the
/// final URL itself.
fn document_base(document: &Html, page_url: &str) -> String {
    let selector = Selector::parse("base[href]").expect("static selector");
    if let Some(base) = document.select(&selector).next() {
        if let Some(href) = base.attr("href") {
            if let Ok(page) = Url::parse(page_url) {
                if let Ok(joined) = page.join(href.trim()) {
                    if matches!(joined.scheme(), "http" | "https") {
                        return joined.to_string();
                    }
                }
            }
        }
    }
    page_url.to_string()
}

fn prune(document: &mut Html) {
    let ids: Vec<_> = document
        .tree
        .root()
        .descendants()
        .filter(|node| match node.value() {
            Node::Element(el) => should_prune(el),
            _ => false,
        })
        .map(|node| node.id())
        .collect();
    for id in ids {
        if let Some(mut node) = document.tree.get_mut(id) {
            node.detach();
        }
    }
}

fn should_prune(el: &Element) -> bool {
    let name = el.name();
    if PRUNE_TAGS.contains(&name) {
        return true;
    }
    if el.attr("hidden").is_some() {
        return true;
    }
    if el
        .attr("aria-hidden")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
    {
        return true;
    }
    if let Some(style) = el.attr("style") {
        let compact: String = style
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if compact.contains("display:none") || compact.contains("visibility:hidden") {
            return true;
        }
    }
    has_any_token(el.id(), NEGATIVE_TOKENS)
        || el.classes().any(|class| has_any_token(Some(class), NEGATIVE_TOKENS))
}

fn has_any_token(text: Option<&str>, wanted: &[&str]) -> bool {
    let Some(text) = text else {
        return false;
    };
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .any(|token| {
            let lower = token.to_ascii_lowercase();
            wanted.contains(&lower.as_str())
        })
}

fn has_positive_token(el: &Element) -> bool {
    has_any_token(el.id(), POSITIVE_TOKENS)
        || el.classes().any(|class| has_any_token(Some(class), POSITIVE_TOKENS))
}

/// Choose the best content container: score candidates by non-link prose,
/// sentence punctuation, and paragraph count, with a preference for semantic
/// containers and content-like class/id names. Falls back to `body` when no
/// container carries the minimum amount of text.
fn choose_candidate(document: &Html) -> Option<ElementRef<'_>> {
    let containers =
        Selector::parse("article, main, section, div, td").expect("static selector");
    let links = Selector::parse("a").expect("static selector");
    let blocks = Selector::parse("p, pre, blockquote").expect("static selector");

    let mut best: Option<(f64, ElementRef<'_>)> = None;
    for el in document.select(&containers) {
        let text: String = el.text().collect();
        let text_len = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .count();
        if text_len < MIN_ARTICLE_CHARS {
            continue;
        }
        let link_len: usize = el
            .select(&links)
            .flat_map(|a| a.text())
            .map(|t| t.chars().filter(|c| !c.is_whitespace()).count())
            .sum();
        let density = (link_len as f64 / text_len as f64).clamp(0.0, 1.0);
        let punctuation = text
            .chars()
            .filter(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | '。' | '，' | '！' | '？' | '；' | '、'))
            .count();
        let block_count = el.select(&blocks).count();
        let mut score = text_len as f64 * (1.0 - density)
            + punctuation as f64 * 15.0
            + block_count as f64 * 20.0;
        match el.value().name() {
            "article" => score *= 1.35,
            "main" => score *= 1.2,
            _ => {}
        }
        if has_positive_token(el.value()) {
            score *= 1.15;
        }
        if best.as_ref().map(|(top, _)| score > *top).unwrap_or(true) {
            best = Some((score, el));
        }
    }

    if let Some((_, el)) = best {
        return Some(el);
    }
    let body = Selector::parse("body").expect("static selector");
    document.select(&body).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bom_header_and_meta_charsets() {
        let (gbk, _, _) = encoding_rs::GBK.encode("中文标题");
        assert_eq!(
            decode_html(&gbk, Some("text/html; charset=gbk")),
            "中文标题",
            "the Content-Type charset wins"
        );
        let meta_page = [
            br#"<html><head><meta charset="gbk"></head><body>"#.as_slice(),
            &gbk,
            br#"</body></html>"#,
        ]
        .concat();
        assert_eq!(
            decode_html(&meta_page, Some("text/html")),
            "<html><head><meta charset=\"gbk\"></head><body>中文标题</body></html>",
            "a meta charset is read from the page"
        );

        let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
        utf8_bom.extend_from_slice("带 BOM".as_bytes());
        assert_eq!(decode_html(&utf8_bom, None), "带 BOM");

        assert_eq!(
            decode_html("plain utf8 中文".as_bytes(), None),
            "plain utf8 中文",
            "no declaration falls back to UTF-8"
        );
    }

    #[test]
    fn content_type_must_be_html() {
        assert!(is_html_content_type(None));
        assert!(is_html_content_type(Some("text/html; charset=utf-8")));
        assert!(is_html_content_type(Some("application/xhtml+xml")));
        assert!(!is_html_content_type(Some("application/pdf")));
        assert!(!is_html_content_type(Some("image/png")));
    }

    #[test]
    fn extracts_article_and_drops_page_chrome() {
        let page = r#"<!DOCTYPE html>
        <html><head><title>Site</title><style>.x{color:red}</style></head>
        <body>
          <nav>NAVIGATION LINKS</nav>
          <header>SITE HEADER TEXT</header>
          <aside>SIDEBAR ADVERTISEMENT</aside>
          <div class="share-buttons">SHARE THIS</div>
          <div id="comments">COMMENTS FROM READERS</div>
          <article>
            <h1>Story headline</h1>
            <p>The first paragraph of the article carries enough prose to be the real story.</p>
            <p>The second paragraph continues with more details and a clear sentence.</p>
          </article>
          <footer>FOOTER COPYRIGHT</footer>
          <script>var secret = "SCRIPT CONTENT";</script>
        </body></html>"#;

        let html = extract_article(page, "https://news.example/story").expect("article found");
        assert!(html.contains("The first paragraph"), "{html}");
        assert!(html.contains("The second paragraph"), "{html}");
        for chrome in [
            "NAVIGATION",
            "SITE HEADER",
            "SIDEBAR",
            "SHARE THIS",
            "COMMENTS",
            "FOOTER",
            "SCRIPT CONTENT",
            "color:red",
        ] {
            assert!(!html.contains(chrome), "chrome leaked ({chrome}): {html}");
        }
    }

    #[test]
    fn extracts_densest_prose_block_without_semantic_tags() {
        let page = r#"<html><body>
          <div class="nav"><a href="/a">Home</a><a href="/b">World</a><a href="/c">Sport</a></div>
          <div class="sidebar">Subscribe to our newsletter for updates.</div>
          <div class="wrapper">
            <div class="teasers"><a href="/1">Link one</a><a href="/2">Link two</a></div>
            <div class="content">
              <p>This paragraph is the actual story, with enough detail to read.</p>
              <p>Another paragraph follows, adding context and a proper ending.</p>
            </div>
          </div>
        </body></html>"#;

        let html = extract_article(page, "https://news.example/story").expect("article found");
        assert!(html.contains("This paragraph is the actual story"), "{html}");
        assert!(html.contains("Another paragraph follows"), "{html}");
        assert!(!html.contains("Link one"), "{html}");
        assert!(!html.contains("Subscribe to our newsletter"), "{html}");
    }

    #[test]
    fn resolves_relative_references_against_the_final_page_url() {
        let page = r#"<html><body><article>
          <p>Read the <a href="../other">follow-up piece</a> for the full background.</p>
          <p><img src="/images/a.jpg" srcset="/images/a.jpg 1x, //cdn.example/b.jpg 2x" alt="a"></p>
          <p><video poster="/p.jpg"><source src="media/t.webm" type="video/webm"></video></p>
          <p>The final paragraph closes the article with enough text to qualify.</p>
        </article></body></html>"#;

        let html = extract_article(page, "https://site.example/articles/a.html").unwrap();
        assert!(
            html.contains(r#"href="https://site.example/other""#),
            "{html}"
        );
        assert!(
            html.contains(r#"src="https://site.example/images/a.jpg""#),
            "{html}"
        );
        assert!(
            html.contains(r#"srcset="https://site.example/images/a.jpg 1x, https://cdn.example/b.jpg 2x""#),
            "{html}"
        );
        assert!(
            html.contains(r#"poster="https://site.example/p.jpg""#),
            "{html}"
        );
        assert!(
            html.contains(r#"src="https://site.example/articles/media/t.webm""#),
            "{html}"
        );
        assert!(html.contains("<video"), "{html}");
    }

    #[test]
    fn resolves_against_a_declared_base_and_upgrades_http_media() {
        let page = r#"<html><head><base href="https://cdn.example/assets/"></head>
        <body><article>
          <p>A paragraph long enough to qualify as the article body text.</p>
          <p><img src="photo.jpg" alt="photo"><img src="http://cdn.example/two.jpg" alt="two"></p>
        </article></body></html>"#;

        let html = extract_article(page, "https://site.example/story").unwrap();
        assert!(
            html.contains(r#"src="https://cdn.example/assets/photo.jpg""#),
            "{html}"
        );
        assert!(
            html.contains(r#"src="https://cdn.example/two.jpg""#),
            "http media is upgraded like feed bodies: {html}"
        );
    }

    #[test]
    fn rejects_textless_and_too_short_pages() {
        let empty = "<html><body><article><script>var a=1;</script></article></body></html>";
        assert!(extract_article(empty, "https://site.example/x").is_none());

        let shell = "<html><body><article><p>Enable JavaScript.</p></article></body></html>";
        assert!(extract_article(shell, "https://site.example/x").is_none());
    }

    /// A local server for `fetch_and_store`: each route answers with its status,
    /// content type, and body; unknown paths answer 404.
    fn serve(routes: Vec<(&'static str, &'static str, &'static str, String)>) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let (status, content_type, body) = routes
                    .iter()
                    .find(|(p, _, _, _)| *p == path)
                    .map(|(_, status, content_type, body)| {
                        (*status, *content_type, body.clone())
                    })
                    .unwrap_or(("404 Not Found", "text/plain", "missing".to_string()));
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    fn conn_with_entry(link: Option<&str>) -> (SharedConn, i64) {
        let conn = std::sync::Arc::new(std::sync::Mutex::new(db::open_memory().unwrap()));
        let feed_id = {
            let guard = conn.lock().unwrap();
            let feed =
                db::insert_or_update_feed(&guard, "https://f.example/feed", "F", None, None)
                    .unwrap();
            db::upsert_entry(
                &guard,
                feed,
                "g1",
                "Headline",
                link,
                "<p>feed summary body</p>",
                "feed excerpt",
                None,
                Some("2026-01-01T00:00:00+00:00"),
                None,
                None,
            )
            .unwrap();
            let id: i64 = guard
                .query_row("SELECT id FROM entries WHERE guid = 'g1'", [], |r| r.get(0))
                .unwrap();
            (feed, id)
        };
        (conn, feed_id.1)
    }

    const ARTICLE_PAGE: &str = r#"<html><body>
        <nav>NAVIGATION</nav>
        <article>
          <p>The full article body replaces the truncated summary, with enough words to read.</p>
          <p>A second paragraph gives the extraction more prose to score.</p>
          <img src="/img/a.jpg" alt="a">
        </article>
        <footer>FOOTER</footer>
      </body></html>"#;

    #[tokio::test]
    async fn fetch_and_store_saves_the_extracted_body_and_returns_the_entry() {
        let base = serve(vec![("/article", "200 OK", "text/html; charset=utf-8", ARTICLE_PAGE.to_string())]);
        let link = format!("{base}/article");
        let (conn, id) = conn_with_entry(Some(&link));

        let entry = fetch_and_store(conn.clone(), id).await.unwrap();

        assert!(entry.content_html.contains("The full article body"), "{}", entry.content_html);
        assert!(entry.content_html.contains("A second paragraph"), "{}", entry.content_html);
        assert!(entry.content_html.contains("/img/a.jpg"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("NAVIGATION"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("FOOTER"), "{}", entry.content_html);
        assert_eq!(entry.title, "Headline");
        assert_eq!(entry.excerpt, "feed excerpt");

        let guard = conn.lock().unwrap();
        let feed_body: String = guard
            .query_row("SELECT content_html FROM entries WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(feed_body, "<p>feed summary body</p>", "the feed body stays stored separately");
        assert_eq!(
            db::get_entry(&guard, id).unwrap().unwrap().content_html,
            entry.content_html
        );
        let exported = crate::sync::export(&guard).unwrap().text;
        assert!(
            !exported.contains("The full article body"),
            "entry bodies never enter the sync document: {exported}"
        );
    }

    #[tokio::test]
    async fn fetch_and_store_survives_refresh_and_replaces_on_a_second_fetch() {
        let second_page = r#"<html><body><article>
          <p>The second extraction replaces the first one entirely with new prose.</p>
          <p>It too has a second paragraph so the content threshold is met.</p>
        </article></body></html>"#;
        let base = serve(vec![
            ("/article", "200 OK", "text/html; charset=utf-8", ARTICLE_PAGE.to_string()),
            ("/second", "200 OK", "text/html; charset=utf-8", second_page.to_string()),
        ]);
        let link = format!("{base}/article");
        let (conn, id) = conn_with_entry(Some(&link));

        fetch_and_store(conn.clone(), id).await.unwrap();

        // A later feed refresh rewrites the feed body; the full text stays.
        {
            let guard = conn.lock().unwrap();
            db::upsert_entry(
                &guard,
                1,
                "g1",
                "Headline",
                Some(&link),
                "<p>refreshed feed body</p>",
                "new excerpt",
                None,
                Some("2026-01-01T00:00:00+00:00"),
                None,
                None,
            )
            .unwrap();
            assert!(
                db::get_entry(&guard, id)
                    .unwrap()
                    .unwrap()
                    .content_html
                    .contains("The full article body")
            );
            assert_eq!(
                guard
                    .query_row("SELECT content_html FROM entries WHERE id = ?1", [id], |r| {
                        r.get::<_, String>(0)
                    })
                    .unwrap(),
                "<p>refreshed feed body</p>"
            );
        }

        // Point the entry at a second page and fetch again: the override is
        // replaced rather than kept beside the old one.
        {
            let guard = conn.lock().unwrap();
            guard
                .execute(
                    "UPDATE entries SET link = ?1 WHERE id = ?2",
                    rusqlite::params![format!("{base}/second"), id],
                )
                .unwrap();
        }
        let entry = fetch_and_store(conn.clone(), id).await.unwrap();
        assert!(entry.content_html.contains("The second extraction"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("The full article body"), "{}", entry.content_html);
    }

    #[tokio::test]
    async fn fetch_and_store_failures_leave_the_entry_unchanged() {
        let base = serve(vec![
            (
                "/pdf",
                "200 OK",
                "application/pdf",
                "%PDF-1.4 not html".to_string(),
            ),
            (
                "/empty",
                "200 OK",
                "text/html; charset=utf-8",
                "<html><body><article><p>Enable JavaScript.</p></article></body></html>"
                    .to_string(),
            ),
        ]);

        // Unknown entry and entries without a fetchable link are refused.
        let (conn, id) = conn_with_entry(None);
        let err = fetch_and_store(conn.clone(), 999).await.unwrap_err();
        assert!(err.contains("not found"), "{err}");
        let err = fetch_and_store(conn.clone(), id).await.unwrap_err();
        assert!(err.contains("no article link"), "{err}");
        {
            let guard = conn.lock().unwrap();
            guard
                .execute("UPDATE entries SET link = 'mailto:a@b.example' WHERE id = ?1", [id])
                .unwrap();
        }
        let err = fetch_and_store(conn.clone(), id).await.unwrap_err();
        assert!(err.contains("no article link"), "{err}");

        for (path, needle) in [
            (format!("{base}/missing"), "HTTP 404"),
            (format!("{base}/pdf"), "not an HTML document"),
            (format!("{base}/empty"), "No article content"),
        ] {
            let (conn, id) = conn_with_entry(Some(&path));
            {
                let guard = conn.lock().unwrap();
                db::set_read(&guard, id, true).unwrap();
                db::set_starred(&guard, id, true).unwrap();
            }
            let err = fetch_and_store(conn.clone(), id).await.unwrap_err();
            assert!(err.contains(needle), "{path}: {err}");
            let guard = conn.lock().unwrap();
            let entry = db::get_entry(&guard, id).unwrap().unwrap();
            assert_eq!(entry.content_html, "<p>feed summary body</p>");
            assert_eq!(entry.excerpt, "feed excerpt");
            assert!(entry.is_read && entry.is_starred, "other entry state unchanged");
            let full: Option<String> = guard
                .query_row("SELECT full_text_html FROM entries WHERE id = ?1", [id], |r| r.get(0))
                .unwrap();
            assert_eq!(full, None, "nothing was stored on failure");
            assert!(
                db::list_refresh_log(&guard, None, false, None, 10)
                    .unwrap()
                    .is_empty(),
                "full-text failures are not refresh attempts"
            );
        }
    }
}
