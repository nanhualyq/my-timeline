//! Douban's hot lists, as a custom source.
//!
//! Three ranked lists, one JSON endpoint each. The work is small: ask Douban,
//! keep the items the subscription asked for, and hand them to the shared ingest
//! rules. There is no feed to rewrite and nothing to scrape, so there is nothing
//! that rots when Douban changes its HTML.
//!
//! Two facts about the upstream decide the shape of this file:
//!
//! * **The referer.** The mobile API answers `400 invalid_request_1284` to a
//!   request that does not name Douban's own site in `Referer`, and `200` to one
//!   that does. Measured: the user agent decides nothing — curl's own, this
//!   app's, and a mobile Chrome one all behave identically.
//! * **Two item shapes.** `movie_hot` and `movie_showing` describe a film with
//!   `cover.url`, `info`, `directors`, `actors`, `release_date`; `tv_hot` has
//!   none of those and uses `pic.large`, `card_subtitle`, `episodes_info`
//!   instead. One struct with fallbacks covers both. The shared entry builder is
//!   then written once, which is why a TV entry can carry a cover here while the
//!   feed this replaces never produced one at all.
//!
//! A collection that keeps nothing is still a collection: a minimum rating
//! nothing meets yields an empty subscription, not a failed one. That case used
//! to be an HTTP response, so it had to be given a status, and the status chosen
//! was `502` — which is why a feed that was merely filtering looked like an
//! outage.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use serde::Deserialize;
use url::Url;

/// The lists this source offers, named after Douban's own collection ids.
const PATHS: &[&str] = &["movie_hot", "tv_hot", "movie_showing"];

/// How many items one collection asks for.
///
/// Douban answers with whatever the list currently holds, capped at this:
/// `movie_hot` holds 30, `tv_hot` 201 and `movie_showing` 57, so this is the
/// first page of the ranking rather than the whole of a long one.
const ITEMS: u32 = 50;

/// The referer Douban's mobile API requires. Nothing else in the request is
/// load-bearing.
const REFERER: &str = "https://m.douban.com/movie/";

/// Where a subject's own page lives. Douban assigns the id, keeps it for the
/// subject's life, and it is what an entry is identified by.
const SUBJECT: &str = "https://movie.douban.com/subject/";

/// Where a list's items live on Douban's site, for the feed's own link.
const SITE: &str = "https://movie.douban.com/";

pub struct Douban;

impl Source for Douban {
    fn name(&self) -> &'static str {
        "douban"
    }

    fn paths(&self) -> &'static [&'static str] {
        PATHS
    }

    /// The lists, plus the one thing a list of paths cannot say: what a value
    /// after a path may be.
    ///
    /// `paths` is a finite list and this source's path space is not —
    /// `movie_hot/8`, `movie_hot/8.1`, … — so the error names the shape rather
    /// than every path it would accept.
    fn path_help(&self) -> String {
        let lists = PATHS
            .iter()
            .map(|path| format!("{path}[/<min>]"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{lists}, where <min> is a rating from 0 to 10 with at most one decimal place")
    }

    fn canonical_path(&self, path: &str) -> Option<String> {
        let path = path.trim_matches('/').to_ascii_lowercase();
        let (collection, rest) = match path.split_once('/') {
            Some((collection, value)) => (collection, Some(value)),
            None => (path.as_str(), None),
        };
        if !PATHS.contains(&collection) {
            return None;
        }
        let Some(value) = rest else {
            return Some(collection.to_string());
        };
        let min = minimum(value)?;
        // A zero minimum constrains nothing, so it canonicalises to no minimum
        // at all: `movie_hot/0` and `movie_hot` must not be two subscriptions.
        Some(if min == 0.0 {
            collection.to_string()
        } else {
            format!("{collection}/{}", write_min(min))
        })
    }

    fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a> {
        Box::pin(collect(canonical))
    }
}

/// The collection and minimum rating a canonical URL names.
///
/// The whole URL, not its path: a source is handed the canonical form a
/// subscription stores, and re-reading the path out of it here is what keeps the
/// two in agreement. Measured the hard way — a first version took the argument
/// for a path and refused every subscription the real app tried to add, which no
/// unit test noticed because they all built their fixtures from the path.
fn canonical_parts(canonical: &str) -> Option<(String, Option<f64>)> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    let (collection, rest) = match path.split_once('/') {
        Some((collection, value)) => (collection.to_string(), Some(value.to_string())),
        None => (path, None),
    };
    let collection = PATHS
        .iter()
        .find(|known| **known == collection.as_str())?
        .to_string();
    let Some(value) = rest else {
        return Some((collection, None));
    };
    let min = minimum(&value)?;
    Some((collection, (min > 0.0).then_some(min)))
}

/// A minimum rating in the only shape a path may carry: zero to ten, with at most
/// one decimal place.
///
/// Checked character by character because parsing alone would also accept `inf`,
/// `1e3`, `+8` and `08.` — none of which is a threshold a reader typed on
/// purpose, and all of which would then be a subscription of their own.
fn minimum(value: &str) -> Option<f64> {
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (value, None),
    };
    let shaped = !whole.is_empty()
        && whole.len() <= 2
        && whole.bytes().all(|b| b.is_ascii_digit())
        && match fraction {
            None => true,
            Some(fraction) => {
                // `8.50` is `8.5` written with a trailing zero and is accepted;
                // `8.55` is a value this grammar cannot express, and is refused
                // rather than rounded into one.
                !fraction.is_empty()
                    && fraction.bytes().all(|b| b.is_ascii_digit())
                    && fraction.trim_end_matches('0').len() <= 1
            }
        };
    if !shaped {
        return None;
    }
    let value: f64 = value.parse().ok()?;
    (0.0..=10.0).contains(&value).then_some(value)
}

/// A minimum the way a path writes it: whole numbers without a trailing `.0`,
/// and at most one decimal place otherwise.
fn write_min(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// The endpoint one list is read from.
///
/// Split out from the collection because it is the part that can be wrong without
/// the network saying so: a URL built from the wrong segment answers `404` for
/// every subscription of that list, which looks exactly like a source that
/// stopped working.
fn upstream_url(collection: &str) -> String {
    format!(
        "https://m.douban.com/rexxar/api/v2/subject_collection/{collection}/items?start=0&count={ITEMS}"
    )
}

/// One item of a list, in the union of the shapes Douban uses for films and for
/// series. Everything but the id is optional: the two shapes disagree about which
/// fields exist, and a subject Douban has not rated yet carries no rating.
#[derive(Debug, Deserialize)]
struct Subject {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    year: Option<String>,
    /// Films: "韩国 / 剧情 爱情 / 李沧东 / 全度妍 薛景求".
    #[serde(default)]
    info: Option<String>,
    /// Series: the same material, prefixed with the year.
    #[serde(default)]
    card_subtitle: Option<String>,
    /// Series only: "26集全".
    #[serde(default)]
    episodes_info: Option<String>,
    /// Films only: "09.06", a month and day with no year.
    #[serde(default)]
    release_date: Option<String>,
    /// Films: the poster.
    #[serde(default)]
    cover: Option<Poster>,
    /// Series: the poster, under another name and with two sizes.
    #[serde(default)]
    pic: Option<Poster>,
    #[serde(default)]
    directors: Option<Vec<String>>,
    #[serde(default)]
    actors: Option<Vec<String>>,
    #[serde(default)]
    rating: Option<Rating>,
}

#[derive(Debug, Deserialize)]
struct Poster {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    large: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Rating {
    #[serde(default)]
    value: Option<f64>,
    #[serde(default)]
    count: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Answer {
    #[serde(default)]
    subject_collection_items: Vec<Subject>,
}

fn parse(bytes: &[u8]) -> Result<Vec<Subject>, FetchError> {
    let answer: Answer = serde_json::from_slice(bytes).map_err(|e| {
        FetchError::plain(format!(
            "douban answered with something that is not a list: {e}"
        ))
    })?;
    Ok(answer.subject_collection_items)
}

/// The poster of a film or a series, whichever shape the list used.
fn cover_of(subject: &Subject) -> Option<&str> {
    subject
        .cover
        .as_ref()
        .and_then(|poster| poster.url.as_deref())
        .or_else(|| {
            subject
                .pic
                .as_ref()
                .and_then(|poster| poster.large.as_deref())
        })
}

/// The "region / genre / people" line, whichever shape the list used.
fn subline_of(subject: &Subject) -> Option<&str> {
    subject.info.as_deref().or(subject.card_subtitle.as_deref())
}

/// A subject's score, when Douban has one.
///
/// A missing or zero `value` is the absence of a rating, not a score of zero: a
/// new release has no score yet, and treating that as "rated 0" would put it
/// below every rated film rather than beside none of them.
fn rating_of(subject: &Subject) -> Option<f64> {
    subject
        .rating
        .as_ref()
        .and_then(|rating| rating.value)
        .filter(|value| *value > 0.0)
}

/// The lines of an entry's body, in the order the replaced feed used.
fn description_lines(subject: &Subject) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(value) = rating_of(subject) {
        let count = subject.rating.as_ref().and_then(|rating| rating.count);
        lines.push(match count.filter(|count| *count > 0) {
            Some(count) => format!("评分：{value}（{count}人评价）"),
            None => format!("评分：{value}"),
        });
    }
    for (label, people) in [("导演", &subject.directors), ("主演", &subject.actors)] {
        if let Some(people) = people.as_ref().filter(|people| !people.is_empty()) {
            lines.push(format!("{label}：{}", people.join(" / ")));
        }
    }
    for (label, value) in [
        ("年份", subject.year.as_deref()),
        ("类型", subline_of(subject)),
        ("集数", subject.episodes_info.as_deref()),
        ("上映日期", subject.release_date.as_deref()),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            lines.push(format!("{label}：{value}"));
        }
    }
    lines
}

/// An entry's HTML: the poster, then its lines.
///
/// No `style` on the image. The sanitizer drops it at ingest — the same sanitizer
/// dropped it from the feed this replaces — so a collector that wrote one would
/// be describing a layout that never reaches the reading pane.
fn body_html(subject: &Subject) -> String {
    let mut html = String::new();
    if let Some(cover) = cover_of(subject) {
        html.push_str(&format!(
            r#"<img src="{}" alt="{}">"#,
            escape(cover),
            escape(subject.title.as_deref().unwrap_or(""))
        ));
    }
    let lines = description_lines(subject);
    if !lines.is_empty() {
        let lines = lines
            .iter()
            .map(|line| escape(line))
            .collect::<Vec<_>>()
            .join("<br>");
        html.push_str(&format!("<p>{lines}</p>"));
    }
    html
}

/// Text escaped for the HTML a collector builds.
///
/// `finish_entry` sanitises what comes out of here, but ammonia parses it first:
/// an unescaped `<` in a title would be read as markup rather than as the title's
/// own character.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// One subject as a stored entry, through the shared ingest rules.
fn entry(subject: &Subject) -> ParsedEntry {
    let address = format!("{SUBJECT}{}/", subject.id);
    let html = body_html(subject);
    fetch::finish_entry(EntryParts {
        guid: &address,
        title: subject.title.as_deref(),
        link: Some(&address),
        // No abstract of its own: the snippet comes from the body.
        summary_html: "",
        body_html: &html,
        // A collector writes the body itself, so there is no media text to fall back to.
        fallback_html: "",
        // The lists carry no publication time. `release_date` is a month and a
        // day with no year, so any date built from it would be invented, and
        // around New Year it would sort the newer release first. The store dates
        // an entry by when it was first collected instead.
        published_at: None,
        declared_cover: cover_of(subject).map(str::to_string),
        bases: &[],
        author: None,
        author_avatar_url: None,
    })
}

fn channel_title(collection: &str, minimum: Option<f64>) -> String {
    let list = match collection {
        "tv_hot" => "豆瓣电影 - 最近热门电视剧",
        "movie_showing" => "豆瓣电影 - 正在热映",
        _ => "豆瓣电影 - 最近热门电影",
    };
    match minimum {
        Some(min) => format!("{list}（评分 ≥ {}）", write_min(min)),
        None => list.to_string(),
    }
}

/// The collected list, with the items the minimum rating keeps.
fn feed(collection: &str, minimum: Option<f64>, subjects: &[Subject]) -> ParsedFeed {
    let entries = subjects
        .iter()
        .filter(|subject| match minimum {
            Some(min) => rating_of(subject).is_some_and(|value| value >= min),
            None => true,
        })
        .map(entry)
        .collect();
    ParsedFeed {
        title: channel_title(collection, minimum),
        site_url: Some(SITE.to_string()),
        icon_url: None,
        entries,
    }
}

async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    let (collection, minimum) = canonical_parts(canonical)
        .ok_or_else(|| FetchError::plain(format!("not a Douban list: {canonical}")))?;
    let (bytes, _final_url) = fetch::fetch_bytes_with(
        &upstream_url(&collection),
        &[("Referer", REFERER), ("Accept", "application/json")],
    )
    .await?;
    let subjects = parse(&bytes)?;
    Ok(feed(&collection, minimum, &subjects))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One item of each shape `movie_hot` uses, trimmed to the fields this source
    /// reads: two rated, one Douban has not rated yet.
    const MOVIES: &str = r#"{"subject_collection_items":[
      {"id":"36847425","title":"可能的爱","year":"2026",
       "info":"韩国 / 剧情 爱情 / 李沧东 / 全度妍 薛景求","release_date":"09.06",
       "cover":{"url":"https://img3.doubanio.com/p1.jpg"},
       "directors":["李沧东"],"actors":["全度妍","薛景求"],
       "rating":{"value":8.6,"count":93711}},
      {"id":"37215318","title":"黑球","year":"2026","info":"西班牙 / 剧情",
       "cover":{"url":"https://img3.doubanio.com/p2.jpg"},
       "directors":["哈维尔"],"actors":[],"rating":{"value":8.0,"count":50781}},
      {"id":"39999999","title":"尚无评分","year":"2026","info":"美国 / 剧情",
       "cover":{"url":"https://img3.doubanio.com/p3.jpg"},"rating":{"count":0}}
    ]}"#;

    /// The shape `tv_hot` uses instead: no `cover.url`, no `info`, no
    /// `directors`/`actors`, and a score of 9.1 that a `movie_hot` minimum of 9
    /// can actually meet.
    const SERIES: &str = r#"{"subject_collection_items":[
      {"id":"35235320","title":"漫长的季节","year":"2026",
       "pic":{"large":"https://img2.doubanio.com/t1.jpg","normal":"https://img2.doubanio.com/t1s.jpg"},
       "card_subtitle":"2026 / 中国大陆 / 剧情 悬疑 / 某某","episodes_info":"26集全",
       "rating":{"value":9.1,"count":1234}},
      {"id":"35235321","title":"未评分剧","year":"2026",
       "pic":{"large":"https://img2.doubanio.com/t2.jpg"},
       "card_subtitle":"2026 / 日本 / 剧情","episodes_info":"12集全","rating":{"count":0}}
    ]}"#;

    #[test]
    fn the_three_lists_and_nothing_else_are_offered() {
        for path in PATHS {
            assert_eq!(Douban.canonical_path(path).as_deref(), Some(*path));
        }
        assert_eq!(Douban.canonical_path("movies"), None);
        // A trailing separator is not a value: it is already trimmed by the
        // resolver, so it names the list itself.
        assert_eq!(Douban.canonical_path("movie_hot/").as_deref(), Some("movie_hot"));
    }

    #[test]
    fn one_constraint_is_one_path_however_it_is_written() {
        for (written, canonical) in [
            ("movie_hot/8", "movie_hot/8"),
            ("movie_hot/8.0", "movie_hot/8"),
            ("movie_hot/08", "movie_hot/8"),
            ("movie_hot/8.50", "movie_hot/8.5"),
            ("movie_hot/8.000", "movie_hot/8"),
            ("movie_hot/10.0", "movie_hot/10"),
            ("movie_hot/9.9", "movie_hot/9.9"),
            ("TV_HOT/9", "tv_hot/9"),
            ("/movie_showing/7.5/", "movie_showing/7.5"),
        ] {
            assert_eq!(
                Douban.canonical_path(written).as_deref(),
                Some(canonical),
                "{written}"
            );
        }
    }

    #[test]
    fn a_threshold_of_zero_is_no_threshold() {
        // Otherwise `movie_hot` and `movie_hot/0` would be one constraint held by
        // two subscriptions, each with half the read marks.
        assert_eq!(Douban.canonical_path("movie_hot/0").as_deref(), Some("movie_hot"));
        assert_eq!(Douban.canonical_path("movie_hot/0.0").as_deref(), Some("movie_hot"));
    }

    #[test]
    fn values_outside_the_grammar_are_not_paths() {
        for written in [
            "movie_hot/11",
            "movie_hot/8.55",
            "movie_hot/8.05",
            "movie_hot/recent",
            "movie_hot/-1",
            "movie_hot/+8",
            "movie_hot/8.",
            "movie_hot/.5",
            "movie_hot/100",
            "movie_hot/8/9",
        ] {
            assert_eq!(Douban.canonical_path(written), None, "{written}");
        }
    }

    #[test]
    fn a_canonical_url_is_read_for_its_path() {
        // What a subscription stores and what `collect` is handed.
        assert_eq!(
            canonical_parts("timeline://douban/movie_hot/8"),
            Some(("movie_hot".to_string(), Some(8.0)))
        );
        assert_eq!(
            canonical_parts("timeline://douban/tv_hot"),
            Some(("tv_hot".to_string(), None))
        );
        assert_eq!(canonical_parts("timeline://douban/movies"), None);
        assert_eq!(canonical_parts("timeline://douban/movie_hot/11"), None);
        assert_eq!(canonical_parts("not a url"), None);
    }

    #[test]
    fn the_path_error_states_what_a_value_after_a_path_may_be() {
        let help = Douban.path_help();
        for path in PATHS {
            assert!(help.contains(path), "{help}");
        }
        assert!(help.contains("0 to 10"), "{help}");
        assert!(help.contains("one decimal place"), "{help}");
    }

    #[test]
    fn each_list_reads_its_own_collection() {
        for (collection, url) in [
            (
                "movie_hot",
                "https://m.douban.com/rexxar/api/v2/subject_collection/movie_hot/items?start=0&count=50",
            ),
            (
                "tv_hot",
                "https://m.douban.com/rexxar/api/v2/subject_collection/tv_hot/items?start=0&count=50",
            ),
            (
                "movie_showing",
                "https://m.douban.com/rexxar/api/v2/subject_collection/movie_showing/items?start=0&count=50",
            ),
        ] {
            assert_eq!(upstream_url(collection), url);
        }
    }

    #[test]
    fn a_film_and_a_series_each_yield_the_poster_their_shape_carries() {
        let film = parse(MOVIES.as_bytes()).unwrap();
        assert_eq!(cover_of(&film[0]), Some("https://img3.doubanio.com/p1.jpg"));

        let series = parse(SERIES.as_bytes()).unwrap();
        assert_eq!(cover_of(&series[0]), Some("https://img2.doubanio.com/t1.jpg"));
    }

    #[test]
    fn a_series_names_its_region_genre_and_episode_count() {
        let series = parse(SERIES.as_bytes()).unwrap();
        let lines = description_lines(&series[0]);
        assert!(lines.iter().any(|line| line == "评分：9.1（1234人评价）"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "年份：2026"), "{lines:?}");
        assert!(
            lines.iter().any(|line| line == "类型：2026 / 中国大陆 / 剧情 悬疑 / 某某"),
            "{lines:?}"
        );
        assert!(lines.iter().any(|line| line == "集数：26集全"), "{lines:?}");
    }

    #[test]
    fn a_film_names_its_people_and_its_release_date() {
        let film = parse(MOVIES.as_bytes()).unwrap();
        let lines = description_lines(&film[0]);
        assert!(lines.iter().any(|line| line == "导演：李沧东"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "主演：全度妍 / 薛景求"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "类型：韩国 / 剧情 爱情 / 李沧东 / 全度妍 薛景求"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "上映日期：09.06"), "{lines:?}");
        // An empty cast list is not a line about the cast.
        let lines = description_lines(&film[1]);
        assert!(!lines.iter().any(|line| line.starts_with("主演")), "{lines:?}");
    }

    #[test]
    fn an_entry_is_the_subject_page_with_its_poster() {
        let movies = parse(MOVIES.as_bytes()).unwrap();
        let entries = feed("movie_hot", None, &movies).entries;
        let first = &entries[0];

        assert_eq!(first.guid, "https://movie.douban.com/subject/36847425/");
        assert_eq!(first.link.as_deref(), Some("https://movie.douban.com/subject/36847425/"));
        assert_eq!(first.published_at, None, "the lists carry no publication time");
        assert_eq!(first.image_url.as_deref(), Some("https://img3.doubanio.com/p1.jpg"));
        assert!(first.content_html.contains("https://img3.doubanio.com/p1.jpg"));
        assert!(first.content_html.contains("可能的爱"));
        assert!(!first.excerpt.is_empty(), "the body stands in for the abstract");
    }

    #[test]
    fn a_title_is_escaped_rather_than_read_as_markup() {
        // The body carries the title as the poster's alt text, so that is where
        // an unescaped quote or angle bracket would break the markup.
        let subjects = parse(
            br#"{"subject_collection_items":[{"id":"1","title":"Tom & Jerry <3","rating":{"value":8},
                 "cover":{"url":"https://img.example/p.jpg"}}]}"#,
        )
        .unwrap();
        let entries = feed("movie_hot", None, &subjects).entries;
        assert!(
            entries[0].content_html.contains(r#"alt="Tom &amp; Jerry &lt;3""#),
            "{}",
            entries[0].content_html
        );
        assert_eq!(
            entries[0].title, "Tom & Jerry <3",
            "the stored title is text, and the reading pane escapes it on render"
        );
    }

    #[test]
    fn a_minimum_keeps_only_the_items_that_meet_it() {
        let movies = parse(MOVIES.as_bytes()).unwrap();
        let all = feed("movie_hot", None, &movies);
        assert_eq!(all.entries.len(), 3);

        let rated = feed("movie_hot", Some(8.0), &movies);
        let titles: Vec<&str> = rated.entries.iter().map(|entry| entry.title.as_str()).collect();
        assert_eq!(titles, vec!["可能的爱", "黑球"]);

        let higher = feed("movie_hot", Some(8.5), &movies);
        assert_eq!(higher.entries.len(), 1, "8.0 does not meet 8.5");
    }

    #[test]
    fn an_unrated_item_meets_no_minimum() {
        let movies = parse(MOVIES.as_bytes()).unwrap();
        let rated = feed("movie_hot", Some(1.0), &movies);
        assert!(
            !rated.entries.iter().any(|entry| entry.title == "尚无评分"),
            "the third fixture item has no score, which is not a score of zero"
        );
        let all = feed("movie_hot", None, &movies);
        assert!(all.entries.iter().any(|entry| entry.title == "尚无评分"));
    }

    #[test]
    fn a_minimum_nothing_meets_is_an_empty_list_not_a_failure() {
        let movies = parse(MOVIES.as_bytes()).unwrap();
        let collected = feed("movie_hot", Some(9.5), &movies);
        assert!(collected.entries.is_empty());
        assert_eq!(collected.title, "豆瓣电影 - 最近热门电影（评分 ≥ 9.5）");
    }

    #[test]
    fn each_list_is_titled_and_says_what_it_was_collected_with() {
        assert_eq!(channel_title("movie_hot", None), "豆瓣电影 - 最近热门电影");
        assert_eq!(channel_title("tv_hot", None), "豆瓣电影 - 最近热门电视剧");
        assert_eq!(channel_title("movie_showing", None), "豆瓣电影 - 正在热映");
        assert_eq!(
            channel_title("tv_hot", Some(9.0)),
            "豆瓣电影 - 最近热门电视剧（评分 ≥ 9）"
        );
        assert_eq!(
            channel_title("movie_showing", Some(8.5)),
            "豆瓣电影 - 正在热映（评分 ≥ 8.5）"
        );
    }

    #[test]
    fn a_payload_that_is_not_a_list_says_so() {
        let error = parse(b"<html>rate limited</html>").unwrap_err();
        assert!(error.message.contains("not a list"), "{}", error.message);
        assert_eq!(error.status, None, "the request itself succeeded");
    }
}
