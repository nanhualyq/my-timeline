## ADDED Requirements

### Requirement: 财新's author blog list is provided as a built-in source

The system SHALL provide the source `caixin` with the open-ended path
`blog/<author-slug>`, where `<author-slug>` is the subdomain the author's blog
is served from — the author at `https://<author-slug>.blog.caixin.com/` — and
SHALL collect that author's posts, carrying the items the list holds when it is
collected. The slug SHALL be canonicalised by folding its letter case, so that
the same author written in different cases is one subscription rather than two.
`blog` with no slug, a slug followed by a further path segment, and a slug that
is not a domain label SHALL be refused, and the error SHALL state how such a
path is written.

A collection SHALL read the author's blog page for the author identity the site
itself uses, and then that author's post list, and nothing else: it SHALL send
no credential, SHALL contact no host other than the publisher's own, and SHALL
NOT fetch the posts themselves. An answer that carries no author identity — an
address that is not an author's blog, for instance — SHALL fail the collection
with a message naming the slug, and SHALL NOT be collected as the site-wide
post list that the same endpoint answers when no author is named.

Each entry SHALL carry its title, the publisher's brief as its summary, the
publisher's thumbnail as its image when the post carries one, the post's own
address as both its identity and its link, and the publication time the
publisher states for the post, read as an absolute instant, so that the same
post collected again remains the same stored entry and an entry is ordered by
when it was published rather than by when it was collected.

#### Scenario: Adding an author's blog

- **WHEN** the reader submits `timeline://caixin/blog/wuxiaobo` and 财新 answers
  with that author's posts
- **THEN** a subscription appears in the sidebar holding those posts, each
  linking to its address on the author's own blog, and no error is reported

#### Scenario: One author written two ways stays one subscription

- **WHEN** the reader subscribes to `timeline://caixin/blog/wuxiaobo` and later
  submits `timeline://CAIXIN/BLOG/Wuxiaobo`
- **THEN** the existing subscription is selected and fetched, and no second
  subscription is created

#### Scenario: A path without an author is refused

- **WHEN** the reader submits `timeline://caixin/blog`, or
  `timeline://caixin/blog/wuxiaobo/extra`, or `timeline://caixin/blog/wu xiaobo`
- **THEN** no subscription is created and the error states that such a path is
  written `blog/<author-slug>`

#### Scenario: The blog path is not offered without its value

- **WHEN** the subscription input offers the URLs this build accepts
- **THEN** the offers for `caixin` carry `timeline://caixin/news` only, because
  `timeline://caixin/blog` is not a subscription this build can collect, and no
  offer carries placeholder text

#### Scenario: An entry carries its brief and its thumbnail

- **WHEN** the reader subscribes to `timeline://caixin/blog/wuxiaobo` and a
  collected post carries a brief and a thumbnail
- **THEN** the entry's snippet is the brief rather than the beginning of the
  title, and its image is that thumbnail; a post carrying no thumbnail is
  collected without one rather than not at all

#### Scenario: An entry is dated by the post's own publication time

- **WHEN** the publisher states a publication time of `1796797272000` for a post
  and any collection reads it later
- **THEN** the entry's stored time is the instant `2026-12-09T06:21:12+00:00`,
  its ordering day is the day the post was published, and the collection's own
  clock takes no part in dating it

#### Scenario: Collecting again adds nothing

- **WHEN** the same author's blog is collected at two different times and the
  posts are unchanged
- **THEN** no second row appears for a post already stored, and its read or star
  state survives

#### Scenario: An address that is not an author's blog fails visibly

- **WHEN** the reader submits a slug whose blog page carries no author
  identity, such as a name that is not an author of this publisher
- **THEN** the collection fails with a message naming the slug, and the
  subscription is not reported as having collected nothing and is not given the
  publisher's site-wide post list instead

#### Scenario: An answer that is not a post list fails visibly

- **WHEN** the publisher answers the post-list read with something other than a
  payload carrying a list of posts, such as a refusal carrying a response
  status
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: A list with no items is not a failure

- **WHEN** the publisher answers with a post list that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries,
  and no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL whose source this build does not provide
- **THEN** the error names `caixin` among the sources this build provides, and
  an unknown path of `caixin` states the shape of its blog path alongside its
  `news` path
