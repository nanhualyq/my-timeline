## REMOVED Requirements

### Requirement: An X entry's row shows its text, its author, and a picture

**Reason**: The entry now carries its author name and avatar as their own fields,
shown in the list row's meta line and the reading-pane header. Covering a tweet
that has no picture with its author's avatar duplicates that avatar in the article
content, and moving the pictures ahead of the text existed only so the first image
in the body would be the cover.

**Migration**: The entry's author and author avatar fields and the way they are
shown are unchanged. What changes is the cover rule — a cover comes only from the
tweet's own picture — and the body order, which returns to text, then pictures,
then the quoted tweet. Entries stored before this change keep their old cover and
body until their timeline is fetched again.

## ADDED Requirements

### Requirement: An X entry shows its text before its pictures and takes a cover only from its own picture

An entry's title SHALL be the tweet's text, truncated to eighty characters, so
that the list shows what was written. Its list snippet SHALL be the opening of
the tweet's own text rather than the author line, so that a row says what was
written while the author is carried by the entry's own author field. The entry's
author SHALL be stored as the entry's author name — the author's display name, or
the handle alone when the author carries no display name — together with the
author's avatar URL as the entry's author avatar, rather than as an author row
inside the body.

The entry's body SHALL present the text, then the item's pictures and video
posters, then the quoted tweet, and SHALL NOT carry an author row of its own.
Pictures SHALL NOT be moved ahead of the text. The entry's cover SHALL be the
tweet's own picture when it has one, and an entry whose tweet carries no picture
SHALL have no cover: the author's avatar SHALL NOT be used as the entry's cover,
neither as the row's thumbnail nor as the reading pane's lead image.

A quoted tweet SHALL appear after the text, attributed to its own author, with
its own text and its own pictures and video posters. What the quoted tweet
carries SHALL NOT become the entry's cover and SHALL NOT alter its title or its
snippet, so that quoting a picture is not a way to change what the row looks
like. Pictures inside the quote SHALL be drawn smaller than the quoting tweet's
own pictures, so that the reader can tell the quoted post's media from the
quoting post's.

When X states that the media of a tweet the entry shows requires a content
warning — the tweet's own, or a quoted post's — the entry SHALL state that
warning alongside that media, rather than presenting it without comment. The
warning a retweet carries SHALL be the one X stated about the tweet the retweet
stands for.

When the answer carries no readable quoted tweet, the entry SHALL still show
that the tweet quotes one, as a link to the quoted post's address when the
answer carries that address, so that a quote is never silently absent.

#### Scenario: The list shows the text and the author

- **WHEN** the reader scans the list holding collected tweets
- **THEN** each row shows the tweet's text as its title, the opening of the text as its snippet, and the tweet's author as the entry's author

#### Scenario: The author and avatar are entry fields

- **WHEN** a collected tweet's author carries a display name and an avatar
- **THEN** the stored entry carries that display name as its author and the avatar URL as its author avatar

#### Scenario: A tweet whose author has no display name

- **WHEN** a collected tweet's author carries a handle but no display name
- **THEN** the stored entry's author is the handle

#### Scenario: The body carries no author row

- **WHEN** a collected tweet is opened in the reading pane
- **THEN** its body begins with its text, carries no author row of its own, and the author is shown by the pane's meta line instead

#### Scenario: The text comes before the pictures

- **WHEN** a collected tweet carries both text and a picture
- **THEN** the entry's body places the text before the picture

#### Scenario: A tweet with a picture is covered by that picture

- **WHEN** a collected tweet carries a picture
- **THEN** the row's thumbnail is that picture, and the reading pane leads with it when the body carries no media of its own

#### Scenario: A tweet without a picture has no cover

- **WHEN** a collected tweet carries no picture, even when its author has an avatar
- **THEN** the entry has no cover, and the author's avatar appears only as the entry's author avatar, not as a thumbnail or a lead image

#### Scenario: A quoted tweet follows the text

- **WHEN** a collected tweet quotes another tweet
- **THEN** the quoted tweet appears after the text, attributed to its own author

#### Scenario: A quoted tweet keeps its own pictures

- **WHEN** a collected tweet quotes a tweet that carries a picture
- **THEN** the quoted tweet's body shows that picture inside the quote, and the
  row's thumbnail is still the quoting tweet's own picture or absent when the
  quoting tweet carries none

#### Scenario: Quoted media that X warns about says so

- **WHEN** the quoted post's media arrives with a content warning from X
- **THEN** the entry shows the quoted media together with that warning

#### Scenario: A quote that cannot be read is a link

- **WHEN** a collected tweet quotes a post the answer carries no text for, only
  its address
- **THEN** the entry shows the quote as a link to that address, and the row
  carries no quoted text it does not have
