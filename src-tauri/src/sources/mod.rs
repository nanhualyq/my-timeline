//! Custom sources: subscriptions whose entries are collected by code in this
//! build rather than read from a publisher feed.
//!
//! A source is addressed by a URL, `{scheme}://<source>/<path>`, and that URL is
//! the subscription's whole identity — it is what `feeds.url` stores and what
//! the sync document pairs read and star marks by. Three rules follow from that
//! and none of them is decorative:
//!
//! * **The URL carries no parameters.** A variant of a source is a path
//!   (`timeline://bbc/zhongwen/trad`), so each variant is a subscription in its
//!   own right, with its own interval and its own unread count. A query string
//!   is refused rather than dropped: silently ignoring `?limit=10` looks exactly
//!   like a setting that took effect.
//! * **A source's name and paths are permanent.** An existing subscription names
//!   them, and two installations only agree on what a mark belongs to because
//!   they derive the same string. A source that must stop keeps its name and
//!   returns a fixed failure instead of being deleted from the registry.
//! * **A source decides what identifies an entry.** The publisher's GUID is not
//!   trustworthy everywhere, so a collector derives identity itself and freezes
//!   that rule: changing it re-stores every article as new and drops its read
//!   state on every device.
//!
//! Sources are compiled in on purpose. A source has to decide what to collect and
//! what makes two collected entries the same article, and no configuration format
//! expresses that without becoming a scripting language.

use crate::fetch::{FetchError, ParsedFeed};
use std::future::Future;
use std::pin::Pin;
use url::Url;

pub mod bbc;
pub mod caixin;
pub mod cdt;
pub mod douban;
pub mod dxy;
pub mod fitgirl;
pub mod gold;
pub mod google_news;
pub mod lianhezaobao;
pub mod natfrp;
pub mod x;

/// The scheme a custom-source subscription's URL begins with.
pub const SCHEME: &str = "timeline";

/// A collection in flight. Boxed because sources are used behind a trait object
/// and `async fn` in a trait is not object-safe.
pub type Collecting<'a> = Pin<Box<dyn Future<Output = Result<ParsedFeed, FetchError>> + Send + 'a>>;

/// One source this build provides.
pub trait Source: Sync {
    /// The name between the scheme and the first path segment.
    fn name(&self) -> &'static str;
    /// The paths this source offers, in the canonical form used in URLs.
    fn paths(&self) -> &'static [&'static str];
    /// The canonical path when this source offers `path`, otherwise `None`.
    ///
    /// The source owns this decision because it owns the meaning of the path: a
    /// source whose paths are site sections can fold case, while one whose path
    /// is free text (a search term, a user handle) must not.
    fn canonical_path(&self, path: &str) -> Option<String>;
    /// How this source's paths are written, for the error that refuses one.
    ///
    /// [`paths`](Source::paths) can only list a finite set, and a source whose
    /// paths continue with a value (`movie_hot/8`) has one that is not finite, so
    /// a source like that states the shape here instead of enumerating. The
    /// default is the plain list, which is honest for a source with no such
    /// continuation.
    fn path_help(&self) -> String {
        self.paths().join(", ")
    }
    /// The canonical form of a subscription URL this source claims, from its
    /// canonical path and its optional query string, or the message refusing it.
    ///
    /// The default answers the path alone and refuses every parameter: without
    /// this, a source's query string could only be dropped silently, which looks
    /// exactly like a setting that took effect. A source that accepts parameters
    /// — or one whose bare path is not a subscription on its own — overrides
    /// this and writes the whole canonical URL itself, so that two spellings of
    /// one subscription are one subscription rather than two.
    fn canonical_url(&self, path: &str, query: Option<&str>) -> Result<String, String> {
        match query {
            None => Ok(format!("{SCHEME}://{}/{path}", self.name())),
            Some(_) => Err(format!(
                "a {SCHEME}:// source takes no parameters; a variant of a source is a path, e.g. {}",
                example_url()
            )),
        }
    }
    /// Every URL this build will subscribe to as this source, for the add input
    /// to offer as candidates.
    ///
    /// The default is one URL per path. A source whose accepted URLs carry
    /// parameters overrides this, because its bare paths would not resolve.
    fn offers(&self) -> Vec<String> {
        self.paths()
            .iter()
            .map(|path| format!("{SCHEME}://{}/{path}", self.name()))
            .collect()
    }
    /// Collect the subscription named by `canonical`.
    fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a>;
}

/// Every source this build provides. Adding a site is one file and one line here.
static BBC: bbc::Bbc = bbc::Bbc;
static CAIXIN: caixin::Caixin = caixin::Caixin;
static CDT: cdt::Cdt = cdt::Cdt;
static DOUBAN: douban::Douban = douban::Douban;
static DXY: dxy::Dxy = dxy::Dxy;
static FITGIRL: fitgirl::FitGirl = fitgirl::FitGirl;
static GOLD: gold::Gold = gold::Gold;
static GOOGLE: google_news::GoogleNews = google_news::GoogleNews;
static LIANHEZAOBAO: lianhezaobao::Lianhezaobao = lianhezaobao::Lianhezaobao;
static NATFRP: natfrp::Natfrp = natfrp::Natfrp;
static X: x::X = x::X;

// The tests need a subscription that exists without an upstream: every real
// source is network-backed, and a test that reached the internet is a test that
// fails in a train. It is registered only in the test build, so nothing can
// subscribe to it in a real one.
#[cfg(test)]
static FIXTURE: fixture::Fixture = fixture::Fixture;
#[cfg(not(test))]
static SOURCES: &[&dyn Source] = &[&BBC, &CAIXIN, &CDT, &DOUBAN, &DXY, &FITGIRL, &GOLD, &GOOGLE, &LIANHEZAOBAO, &NATFRP, &X];
#[cfg(test)]
static SOURCES: &[&dyn Source] = &[
    &BBC,
    &CAIXIN,
    &CDT,
    &DOUBAN,
    &DXY,
    &FITGIRL,
    &GOLD,
    &GOOGLE,
    &LIANHEZAOBAO,
    &NATFRP,
    &X,
    &FIXTURE,
];

#[cfg(test)]
pub mod fixture {
    //! A source that answers from a fixed document instead of the network.

    use super::{Collecting, Source};
    use crate::fetch::{self, FetchError};

    /// The subscription address the fixture claims.
    pub const URL: &str = "timeline://fixture/feed";
    /// A path whose collection fails, for the failure paths of refresh and add.
    pub const BROKEN_URL: &str = "timeline://fixture/broken";

    const PATHS: &[&str] = &["feed", "broken"];

    const FEED: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Fixture Source</title><link>https://fixture.example/</link>
<item><title>F1</title><link>https://fixture.example/1</link><guid>f-1</guid>
  <description>&lt;p&gt;First&lt;/p&gt;</description></item>
<item><title>F2</title><link>https://fixture.example/2</link><guid>f-2</guid>
  <description>&lt;p&gt;Second&lt;/p&gt;</description></item>
</channel></rss>"#;

    pub struct Fixture;

    impl Source for Fixture {
        fn name(&self) -> &'static str {
            "fixture"
        }

        fn paths(&self) -> &'static [&'static str] {
            PATHS
        }

        fn canonical_path(&self, path: &str) -> Option<String> {
            let path = path.trim_matches('/').to_ascii_lowercase();
            PATHS.contains(&path.as_str()).then_some(path)
        }

        fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a> {
            Box::pin(async move {
                if canonical == BROKEN_URL {
                    return Err(FetchError::plain("fixture source is broken"));
                }
                fetch::parse_feed(FEED.as_bytes()).map_err(FetchError::plain)
            })
        }
    }
}

/// What a custom-source URL resolved to.
pub struct Resolved {
    pub source: &'static dyn Source,
    /// The canonical URL. This, not the reader's input, is what a subscription
    /// stores — otherwise two spellings of one source would be two subscriptions
    /// holding half its read state each.
    pub url: String,
}

/// Why a URL is not a usable custom source.
#[derive(Debug)]
pub enum ResolveError {
    /// Not a custom-source URL at all: the caller should treat it as a feed URL.
    NotCustom,
    /// A custom-source URL this build will not act on, and the message to show
    /// the reader. Unlike [`NotCustom`](ResolveError::NotCustom) this is not a
    /// fallback: the input was meant as a source and cannot be used as one.
    Rejected(String),
}

/// Resolve a user-supplied URL to the source that claims it.
pub fn resolve(input: &str) -> Result<Resolved, ResolveError> {
    let parsed = Url::parse(input.trim()).map_err(|_| ResolveError::NotCustom)?;
    if parsed.scheme() != SCHEME {
        return Err(ResolveError::NotCustom);
    }
    // A non-special scheme keeps its host as written, so the case is folded here
    // rather than assumed. `timeline:bbc/top` (no authority) has no host at all.
    let Some(name) = parsed.host_str().filter(|h| !h.is_empty()).map(str::to_ascii_lowercase)
    else {
        return Err(ResolveError::Rejected(format!(
            "a custom source URL looks like {SCHEME}://<source>/<path>, e.g. {}",
            example_url()
        )));
    };
    let Some(source) = SOURCES.iter().copied().find(|s| s.name() == name) else {
        return Err(ResolveError::Rejected(format!(
            "unknown source \"{name}\"; this build provides: {}",
            names()
        )));
    };
    // A fragment names nothing a subscription can address, for any source —
    // including one that accepts parameters.
    if parsed.fragment().is_some() {
        return Err(ResolveError::Rejected(format!(
            "a {SCHEME}:// source URL takes no fragment; e.g. {}",
            example_url()
        )));
    }
    let path = parsed.path().trim_matches('/');
    let Some(canonical_path) = source.canonical_path(path) else {
        return Err(ResolveError::Rejected(format!(
            "source \"{}\" has no path \"{path}\"; it provides: {}",
            source.name(),
            source.path_help()
        )));
    };
    let url = source
        .canonical_url(&canonical_path, parsed.query())
        .map_err(ResolveError::Rejected)?;
    Ok(Resolved { source, url })
}

fn names() -> String {
    SOURCES.iter().map(|s| s.name()).collect::<Vec<_>>().join(", ")
}

/// Every URL this build will subscribe to as a custom source, for the input that
/// adds a subscription to offer as candidates.
///
/// Each source states its own offers ([`Source::offers`]), never its
/// [`Source::path_help`]: `paths` is by construction the set
/// [`Source::canonical_path`] accepts with nothing after it, so every path-derived
/// string subscribes. A source whose path space continues with a value
/// (`movie_hot/8`) is therefore offered in its plain form, which is a URL it
/// accepts, rather than as a template that `resolve` would refuse; and a source
/// that needs parameters writes them into its offer so that its offer resolves.
///
/// Derived from the registry and not written down anywhere else, so a source added
/// to (or removed from) this build changes the offers with no second edit — the
/// failure this avoids is suggesting a URL the application then rejects.
pub fn suggestions() -> Vec<String> {
    SOURCES.iter().flat_map(|source| source.offers()).collect()
}

/// One URL that this build would accept, for the error messages that have to
/// show the shape rather than describe it.
fn example_url() -> String {
    match SOURCES.first() {
        Some(source) => format!("{SCHEME}://{}/{}", source.name(), source.paths().first().unwrap_or(&"")),
        None => format!("{SCHEME}://<source>/<path>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejection(input: &str) -> String {
        match resolve(input) {
            Ok(resolved) => panic!("{input} resolved to {}", resolved.url),
            Err(ResolveError::Rejected(message)) => message,
            Err(ResolveError::NotCustom) => panic!("{input} was not seen as a custom-source URL"),
        }
    }

    #[test]
    fn a_claimed_url_resolves_to_its_source_and_canonical_form() {
        let resolved = resolve("timeline://bbc/zhongwen/trad").unwrap();
        assert_eq!(resolved.source.name(), "bbc");
        assert_eq!(resolved.url, "timeline://bbc/zhongwen/trad");
    }

    #[test]
    fn two_spellings_canonicalise_to_one_url() {
        // Non-special schemes keep their host as written, and the path is the
        // source's to fold, so this is the pair that proves both halves.
        let shouting = resolve("timeline://BBC/Zhongwen/Trad").unwrap();
        let plain = resolve("timeline://bbc/zhongwen/trad").unwrap();
        assert_eq!(shouting.url, plain.url);
    }

    #[test]
    fn parameters_are_refused_rather_than_dropped() {
        let message = rejection("timeline://bbc/zhongwen/trad?limit=10");
        assert!(message.contains("takes no parameters"), "{message}");
        assert!(message.contains("is a path"), "{message}");
    }

    #[test]
    fn a_fragment_is_refused_too() {
        let message = rejection("timeline://bbc/zhongwen/trad#top");
        assert!(message.contains("takes no fragment"), "{message}");
    }

    #[test]
    fn an_unknown_source_carrying_a_query_is_still_an_unknown_source() {
        // The host is settled before the parameters are: a URL naming a source
        // this build does not provide is that, whatever it carries after it.
        let message = rejection("timeline://example/news?url=https%3A%2F%2Fexample.com%2F");
        assert!(message.contains("unknown source"), "{message}");
    }

    #[test]
    fn an_unknown_source_names_what_this_build_provides() {
        let message = rejection("timeline://example/news");
        assert!(message.contains("unknown source"), "{message}");
        assert!(message.contains("bbc"), "{message}");
    }

    #[test]
    fn an_unknown_path_names_the_paths_its_source_offers() {
        let message = rejection("timeline://bbc/zhongwen/xx");
        assert!(message.contains("no path"), "{message}");
        assert!(message.contains("zhongwen/trad"), "{message}");
    }

    #[test]
    fn a_douban_list_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://douban/tv_hot").unwrap();
        assert_eq!(resolved.source.name(), "douban");
        assert_eq!(resolved.url, "timeline://douban/tv_hot");

        let threshold = resolve("timeline://douban/movie_hot/9.0").unwrap();
        assert_eq!(threshold.url, "timeline://douban/movie_hot/9");
    }

    #[test]
    fn a_caixin_list_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://caixin/news").unwrap();
        assert_eq!(resolved.source.name(), "caixin");
        assert_eq!(resolved.url, "timeline://caixin/news");

        let shouting = resolve("timeline://CAIXIN/News").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn a_fitgirl_feed_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://FITGIRL/Feed").unwrap();
        assert_eq!(resolved.source.name(), "fitgirl");
        assert_eq!(resolved.url, "timeline://fitgirl/feed");
    }

    #[test]
    fn an_x_home_url_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://x.com/home").unwrap();
        assert_eq!(resolved.source.name(), "x.com");
        assert_eq!(resolved.url, "timeline://x.com/home");

        // The host is opaque for a non-special scheme, so the case the reader
        // types is folded here and the path by the source.
        let shouting = resolve("timeline://X.COM/Home").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn a_gold_price_url_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://gold-price/new").unwrap();
        assert_eq!(resolved.source.name(), "gold-price");
        assert_eq!(resolved.url, "timeline://gold-price/new");

        let shouting = resolve("timeline://GOLD-PRICE/NEW").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn a_natfrp_status_url_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://natfrp/status").unwrap();
        assert_eq!(resolved.source.name(), "natfrp");
        assert_eq!(resolved.url, "timeline://natfrp/status");

        let shouting = resolve("timeline://NATFRP/STATUS").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn a_natfrp_status_with_continuation_is_refused() {
        let message = rejection("timeline://natfrp/status/1");
        assert!(message.contains("no path"), "{message}");
        assert!(message.contains("status"), "{message}");
    }

    #[test]
    fn the_gold_price_offer_is_the_url_it_resolves_to() {
        let offers: Vec<_> = suggestions()
            .into_iter()
            .filter(|url| url.contains("gold-price"))
            .collect();
        assert_eq!(offers, vec!["timeline://gold-price/new"]);
        assert_eq!(resolve(&offers[0]).unwrap().url, offers[0]);
    }

    #[test]
    fn the_fitgirl_offer_is_the_url_it_resolves_to() {
        let offers: Vec<_> = suggestions()
            .into_iter()
            .filter(|url| url.contains("fitgirl"))
            .collect();
        assert_eq!(offers, vec!["timeline://fitgirl/feed"]);
        assert_eq!(resolve(&offers[0]).unwrap().url, offers[0]);
    }

    #[test]
    fn a_caixin_blog_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://caixin/blog/wuxiaobo").unwrap();
        assert_eq!(resolved.source.name(), "caixin");
        assert_eq!(resolved.url, "timeline://caixin/blog/wuxiaobo");

        // The slug is a DNS label, so its case is folded by the source.
        let shouting = resolve("timeline://CAIXIN/BLOG/Wuxiaobo").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn an_unknown_path_in_caixin_names_the_path_it_offers() {
        let message = rejection("timeline://caixin/photos");
        assert!(message.contains("no path"), "{message}");
        assert!(message.contains("news"), "{message}");
    }

    #[test]
    fn a_caixin_path_without_an_author_states_the_blog_shape() {
        // `blog` is in no offer and no list, because it is not a subscription
        // on its own — so the refusal is what says how the path is written.
        for input in [
            "timeline://caixin/blog",
            "timeline://caixin/blog/wuxiaobo/extra",
            "timeline://caixin/blog/wu xiaobo",
        ] {
            let message = rejection(input);
            assert!(message.contains("blog/<author-slug>"), "{input}: {message}");
            assert!(message.contains("news"), "{input}: {message}");
        }
    }

    #[test]
    fn the_blog_path_is_not_offered_without_its_author() {
        // Every offered URL resolves unchanged, and `blog` alone would not, so
        // the input offers `caixin`'s list and nothing else.
        let offers: Vec<_> = suggestions()
            .into_iter()
            .filter(|url| url.contains("caixin"))
            .collect();
        assert_eq!(offers, vec!["timeline://caixin/news"]);
    }

    #[test]
    fn a_dxy_list_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://dxy/articles").unwrap();
        assert_eq!(resolved.source.name(), "dxy");
        assert_eq!(resolved.url, "timeline://dxy/articles");

        let shouting = resolve("timeline://DXY/Articles").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn a_cdt_news_url_resolves_to_its_canonical_form() {
        let resolved = resolve("timeline://cdt/news").unwrap();
        assert_eq!(resolved.source.name(), "cdt");
        assert_eq!(resolved.url, "timeline://cdt/news");

        let shouting = resolve("timeline://CDT/News").unwrap();
        assert_eq!(shouting.url, resolved.url);
    }

    #[test]
    fn an_unknown_value_in_a_douban_path_states_the_range() {
        let message = rejection("timeline://douban/movie_hot/11");
        assert!(message.contains("movie_hot[/<min>]"), "{message}");
        assert!(message.contains("0 to 10"), "{message}");
        assert!(message.contains("one decimal place"), "{message}");
    }

    #[test]
    fn the_unknown_source_error_names_every_source_this_build_has() {
        let message = rejection("timeline://example/news");
        for name in [
            "bbc",
            "caixin",
            "cdt",
            "douban",
            "dxy",
            "fitgirl",
            "gold-price",
            "google.com",
            "lianhezaobao",
            "natfrp",
            "x.com",
        ] {
            assert!(message.contains(name), "{message}");
        }
    }

    #[test]
    fn a_url_without_an_authority_says_what_the_shape_is() {
        let message = rejection("timeline:bbc");
        assert!(message.contains("timeline://<source>/<path>"), "{message}");
    }

    #[test]
    fn a_feed_url_is_not_a_custom_source() {
        assert!(matches!(
            resolve("https://fixture.example/rss"),
            Err(ResolveError::NotCustom)
        ));
    }

    #[test]
    fn every_offered_url_is_one_this_build_accepts_unchanged() {
        // The point of offering a URL is that submitting it works, so resolving it
        // has to succeed *and* leave it alone: a suggestion that canonicalises to
        // something else is a suggestion that is not the subscription it names.
        let offered = suggestions();
        assert!(!offered.is_empty(), "this build provides sources");
        for url in &offered {
            let resolved = resolve(url).unwrap_or_else(|_| panic!("{url} is offered but refused"));
            assert_eq!(&resolved.url, url, "{url} is offered in a form that changes");
        }
    }

    #[test]
    fn the_offers_are_exactly_the_paths_the_names_this_build_has() {
        let offered = suggestions();
        let mut hosts: Vec<String> = offered
            .iter()
            .map(|url| Url::parse(url).unwrap().host_str().unwrap().to_string())
            .collect();
        hosts.sort();
        hosts.dedup();
        let mut provided: Vec<String> =
            SOURCES.iter().map(|s| s.name().to_string()).collect();
        provided.sort();
        assert_eq!(hosts, provided, "no source is missing and none is invented");

        // Every offer is one of the offering source's own paths — not a path from
        // another source, and not one the source never claimed.
        for url in &offered {
            let parsed = Url::parse(url).unwrap();
            let name = parsed.host_str().unwrap();
            let path = parsed.path().trim_matches('/');
            let source = SOURCES.iter().find(|s| s.name() == name).unwrap();
            assert!(
                source.paths().contains(&path),
                "{url} names a path {name} does not offer"
            );
        }

        // One offer per path, no duplicates: two spellings of one URL would show
        // as two identical rows in the input's list.
        let mut unique = offered.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), offered.len(), "{offered:?}");
    }
}