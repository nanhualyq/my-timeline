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

use crate::rowdetail;

/// Elements whose `src`, `srcset` or `poster` names a resource to fetch.
const MEDIA_ELEMENTS: &[&str] = &["img", "source", "video", "audio", "track"];

/// Tags an entry's own media arrives in. `picture` carries no resource of its
/// own; it is the wrapper that makes a `source` inside it legal.
const MEDIA_TAGS: &[&str] = &["video", "audio", "source", "track", "picture"];

/// Sanitize one entry's HTML for the reading pane.
///
/// Idempotent: sanitizing an already-sanitized fragment returns it unchanged.
pub fn entry_html(raw: &str) -> String {
    builder(None).clean(raw).to_string()
}

/// Sanitize HTML extracted from an article page whose address (or declared
/// base) is `base`.
///
/// Relative and protocol-relative references — link targets, media
/// `src`/`poster`, and every `srcset` candidate — are resolved against `base`
/// before the shared entry policy runs, so stored full text works without the
/// page around it. Only absolute `http(s)` targets survive: any other scheme
/// (including `javascript:` and `data:`) loses its attribute. Link targets keep
/// their scheme as written once absolute, the same way `entry_html` leaves
/// them alone; media resources go through [`rowdetail::resolve_url`], which
/// applies the policy's `http`→`https` upgrade.
pub fn entry_html_resolved(raw: &str, base: &str) -> String {
    builder(Some(base.to_string())).clean(raw).to_string()
}

/// What the reading pane is allowed to render, and what is upgraded on the way.
fn builder(base: Option<String>) -> ammonia::Builder<'static> {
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
        .attribute_filter(move |element, attribute, value| match attribute {
            "href" if element == "a" => match base.as_deref() {
                Some(base) => resolve_href(value, base),
                None => Some(Cow::Borrowed(value)),
            },
            "src" | "poster" if MEDIA_ELEMENTS.contains(&element) => match base.as_deref() {
                Some(base) => rowdetail::resolve_url(value.trim(), &[base]).map(Cow::Owned),
                None => Some(upgrade_url(value)),
            },
            "srcset" if MEDIA_ELEMENTS.contains(&element) => match base.as_deref() {
                Some(base) => resolve_srcset(value, base),
                None => Some(upgrade_srcset(value)),
            },
            _ => Some(Cow::Borrowed(value)),
        });
    builder
}

/// Resolve a link target against `base`, keeping only absolute `http(s)` URLs.
///
/// An already-absolute target is left as written (minus surrounding whitespace),
/// so the policy that links are the reader's business stays intact; only a
/// relative or protocol-relative one is joined to the page's base.
fn resolve_href<'u>(value: &'u str, base: &str) -> Option<Cow<'u, str>> {
    let candidate = value.trim();
    if candidate.is_empty() {
        return None;
    }
    if let Ok(url) = Url::parse(candidate) {
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        return Some(if candidate.len() == value.len() {
            Cow::Borrowed(value)
        } else {
            Cow::Owned(candidate.to_string())
        });
    }
    let joined = Url::parse(base).ok()?.join(candidate).ok()?;
    matches!(joined.scheme(), "http" | "https").then(|| Cow::Owned(joined.to_string()))
}

/// Resolve a `srcset` list against `base`, dropping candidates that do not
/// resolve to an `http(s)` URL. An empty result removes the attribute.
///
/// Candidates are comma-separated, but a `data:` URL's own comma is part of
/// the URL, so a candidate starting with `data:` is rejoined with the chunk
/// after its comma before it is rejected as a non-`http(s)` target.
fn resolve_srcset<'u>(value: &'u str, base: &str) -> Option<Cow<'u, str>> {
    let parts: Vec<&str> = value.split(',').collect();
    let mut out = String::new();
    let mut i = 0;
    while i < parts.len() {
        let mut candidate = parts[i].trim().to_string();
        if candidate.to_ascii_lowercase().starts_with("data:") && i + 1 < parts.len() {
            i += 1;
            candidate = format!("{},{}", candidate, parts[i].trim());
        }
        i += 1;
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            continue;
        }
        let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        let (url, descriptor) = trimmed.split_at(end);
        let Some(resolved) = rowdetail::resolve_url(url, &[base]) else {
            continue;
        };
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(&resolved);
        out.push_str(descriptor);
    }
    if out.is_empty() {
        None
    } else {
        Some(Cow::Owned(out))
    }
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

    #[test]
    fn resolved_sanitizer_resolves_relative_and_protocol_relative_references() {
        let base = "https://site.example/articles/a.html";
        let html = entry_html_resolved(
            r#"<p>
                 <a href="../other">other</a>
                 <a href="/root">root</a>
                 <a href="http://plain.example/p">plain</a>
                 <img src="/images/a.jpg" srcset="/images/a.jpg 1x, //cdn.example/b.jpg 2x" alt="a">
                 <video poster="/p.jpg"><source src="//cdn.example/t.webm" type="video/webm"></video>
               </p>"#,
            base,
        );
        assert!(html.contains(r#"href="https://site.example/other""#), "{html}");
        assert!(html.contains(r#"href="https://site.example/root""#), "{html}");
        assert!(
            html.contains(r#"href="http://plain.example/p""#),
            "an already-absolute link keeps its scheme as written: {html}"
        );
        assert!(html.contains(r#"src="https://site.example/images/a.jpg""#), "{html}");
        assert!(
            html.contains(r#"srcset="https://site.example/images/a.jpg 1x, https://cdn.example/b.jpg 2x""#),
            "{html}"
        );
        assert!(html.contains(r#"poster="https://site.example/p.jpg""#), "{html}");
        assert!(html.contains(r#"src="https://cdn.example/t.webm""#), "{html}");
    }

    #[test]
    fn resolved_sanitizer_drops_non_http_targets() {
        let base = "https://site.example/articles/a.html";
        let html = entry_html_resolved(
            r#"<p>
                 <a href="javascript:alert(1)">js</a>
                 <a href="mailto:a@b.example">mail</a>
                 <img src="data:image/png;base64,AAAA" alt="data">
                 <img srcset="data:image/png;base64,AAAA 1x" alt="srcset">
                 <video src="javascript:alert(2)"></video>
               </p>"#,
            base,
        );
        assert!(!html.contains("javascript:"), "{html}");
        assert!(!html.contains("mailto:"), "{html}");
        assert!(!html.contains("data:"), "{html}");
        assert!(!html.contains("href="), "{html}");
        assert!(!html.contains("src="), "{html}");
        assert!(!html.contains("srcset="), "{html}");
        assert!(html.contains("js") && html.contains("data") && html.contains("srcset"));
    }
}
