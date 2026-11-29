//! Entry HTML sanitization, plus the one URL policy that travels with it.
//!
//! Ingest (`fetch.rs`), cover derivation (`rowdetail.rs`) and the one-time
//! repair of stored rows (`db.rs`) all come through here, so what the reading
//! pane may render has exactly one home.
//!
//! Two things here go beyond `ammonia::clean`'s defaults:
//!
//! * **Media.** A feed's own `video` element (with its `source`) is the
//!   publisher's trailer, and ammonia's default allowlist has neither tag, so
//!   the media was dropped at ingest for every platform. Its `img` allowlist
//!   also lacks `srcset`, which flattened every responsive image to one size.
//! * **Scheme.** A release Android build sets `usesCleartextTraffic="false"`,
//!   so an `http` image a feed still points at is refused before it leaves the
//!   webview, while the same row renders on the desktop. Resource URLs are
//!   upgraded to `https` — the upgrade Chrome and Firefox already apply to
//!   mixed content, and what the publishers' own servers redirect to — so those
//!   images stay reachable. Link targets are left as written: following one
//!   leaves the app for a program with its own policy.

use std::borrow::Cow;

use url::{Host, Url};

/// Elements whose `src`, `srcset` or `poster` names a resource to fetch.
const MEDIA_ELEMENTS: &[&str] = &["img", "source", "video", "audio", "track"];

/// Tags an entry's own media arrives in. `picture` carries no resource of its
/// own; it is the wrapper that makes a `source` inside it legal.
const MEDIA_TAGS: &[&str] = &["video", "audio", "source", "track", "picture"];

/// Sanitize one entry's HTML for the reading pane.
///
/// Idempotent: sanitizing an already-sanitized fragment returns it unchanged.
pub fn entry_html(raw: &str) -> String {
    builder().clean(raw).to_string()
}

/// What the reading pane is allowed to render, and what is upgraded on the way.
fn builder() -> ammonia::Builder<'static> {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(MEDIA_TAGS)
        // `autoplay` and `preload` are deliberately absent: a feed must not
        // start a download of its own accord, and the reading pane sets
        // `preload="metadata"` on what it renders. `loading` and `decoding` are
        // kept when the publisher wrote them, so a lazy image stays lazy.
        .add_tag_attributes(
            "video",
            [
                "src", "poster", "controls", "loop", "muted", "playsinline", "width", "height",
            ],
        )
        .add_tag_attributes("audio", ["src", "controls", "loop", "muted"])
        .add_tag_attributes("source", ["src", "srcset", "sizes", "type", "media"])
        .add_tag_attributes(
            "track",
            ["src", "kind", "srclang", "label", "default"],
        )
        .add_tag_attributes("img", ["srcset", "sizes", "loading", "decoding"])
        // Anything else is passed through untouched: `None` here would mean
        // "remove this attribute".
        .attribute_filter(|element, attribute, value| match attribute {
            "src" | "poster" if MEDIA_ELEMENTS.contains(&element) => Some(upgrade_url(value)),
            "srcset" if MEDIA_ELEMENTS.contains(&element) => Some(upgrade_srcset(value)),
            _ => Some(Cow::Borrowed(value)),
        });
    builder
}

/// `http` → `https` for a URL the webview has to fetch, or the value unchanged.
///
/// Only an absolute URL reached on the default port is upgraded. An explicit
/// port, an IP-literal host and `localhost` are left alone: a TLS listener
/// cannot be assumed there, and a local fixture server (see `AGENTS.md`) would
/// simply stop answering.
pub fn upgrade_url(candidate: &str) -> Cow<'_, str> {
    match upgraded(candidate) {
        Some(url) => Cow::Owned(url),
        None => Cow::Borrowed(candidate),
    }
}

/// `upgrade_url` for a `srcset`: a comma-separated list of `url [descriptor]`
/// candidates, of which only the URL part is upgraded.
pub fn upgrade_srcset(value: &str) -> Cow<'_, str> {
    let mut out = String::with_capacity(value.len());
    let mut changed = false;
    for (index, candidate) in value.split(',').enumerate() {
        if index > 0 {
            out.push(',');
        }
        // Leading whitespace belongs to the list, not to the URL.
        let trimmed = candidate.trim_start();
        out.push_str(&candidate[..candidate.len() - trimmed.len()]);
        let end = trimmed
            .find(char::is_whitespace)
            .unwrap_or(trimmed.len());
        match upgraded(&trimmed[..end]) {
            Some(url) => {
                out.push_str(&url);
                changed = true;
            }
            None => out.push_str(&trimmed[..end]),
        }
        out.push_str(&trimmed[end..]);
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(value)
    }
}

/// The upgraded URL, or `None` when this rule does not apply to it.
///
/// The scheme is spliced onto the original text rather than re-serialized, so
/// percent-encoding and everything else after the scheme stay as written.
fn upgraded(candidate: &str) -> Option<String> {
    let url = Url::parse(candidate).ok()?;
    if url.scheme() != "http" || url.port().is_some() {
        return None;
    }
    match url.host() {
        Some(Host::Domain(host)) if !host.eq_ignore_ascii_case("localhost") => {}
        _ => return None,
    }
    let (_scheme, rest) = candidate.split_once("://")?;
    Some(format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_feeds_video_and_its_source() {
        let html = entry_html(
            r#"<p><video muted loop autoplay preload="auto" poster="https://cdn.example/p.jpg">
                 <source src="https://cdn.example/trailer.webm" type="video/webm">
               </video></p>"#,
        );
        assert!(html.contains("<video"), "{html}");
        assert!(html.contains(r#"poster="https://cdn.example/p.jpg""#), "{html}");
        assert!(
            html.contains(r#"<source src="https://cdn.example/trailer.webm" type="video/webm">"#),
            "{html}"
        );
        // Not carried over: nothing may start on its own.
        assert!(!html.contains("autoplay"), "{html}");
        assert!(!html.contains("preload"), "{html}");
    }

    #[test]
    fn drops_unplayable_sources() {
        let html = entry_html(
            r#"<video src="javascript:alert(1)"><source src="data:video/webm;base64,AAAA"></video>"#,
        );
        assert!(!html.contains("javascript:"), "{html}");
        assert!(!html.contains("data:"), "{html}");
    }

    #[test]
    fn keeps_responsive_image_candidates() {
        let html = entry_html(
            r#"<img src="https://img.example/a.jpg" srcset="https://img.example/a.jpg 1x, https://img.example/a2.jpg 2x" sizes="100vw" alt="a">"#,
        );
        assert!(html.contains(r#"srcset="https://img.example/a.jpg 1x, https://img.example/a2.jpg 2x""#), "{html}");
        assert!(html.contains(r#"sizes="100vw""#), "{html}");
    }

    #[test]
    fn upgrades_http_resources() {
        let html = entry_html(
            r#"<p><img src="http://img.example/a.jpg">
               <video poster="http://img.example/p.jpg"><source src="http://cdn.example/t.webm"></video>
               <img srcset="http://img.example/a.jpg 1x, http://img.example/b.jpg 2x"></p>"#,
        );
        assert!(html.contains(r#"src="https://img.example/a.jpg""#), "{html}");
        assert!(html.contains(r#"poster="https://img.example/p.jpg""#), "{html}");
        assert!(html.contains(r#"src="https://cdn.example/t.webm""#), "{html}");
        assert!(
            html.contains(r#"srcset="https://img.example/a.jpg 1x, https://img.example/b.jpg 2x""#),
            "{html}"
        );
        assert!(!html.contains("http://"), "{html}");
    }

    #[test]
    fn leaves_urls_tls_cannot_be_assumed_for() {
        for value in [
            "http://img.example:8080/a.jpg",  // explicit port
            "http://127.0.0.1/a.jpg",         // IP literal
            "http://10.0.2.2/a.jpg",          // the emulator's host loopback
            "http://localhost/a.jpg",         // a local fixture server
            "//img.example/a.jpg",            // protocol-relative, resolved by the page
            "/a.jpg",                         // relative
            "https://img.example/a.jpg",      // nothing to do
        ] {
            assert_eq!(upgrade_url(value), value, "{value}");
        }
    }

    #[test]
    fn leaves_links_alone() {
        let html = entry_html(r#"<a href="http://example.invalid/post">post</a>"#);
        assert!(html.contains(r#"href="http://example.invalid/post""#), "{html}");
    }

    #[test]
    fn is_idempotent() {
        let raw = r#"<p>Body<img src="http://img.example/a.jpg"><video autoplay><source src="http://cdn.example/t.webm"></video></p>"#;
        let once = entry_html(raw);
        assert_eq!(entry_html(&once), once);
    }
}
