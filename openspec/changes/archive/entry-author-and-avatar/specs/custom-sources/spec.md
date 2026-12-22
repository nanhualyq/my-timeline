## MODIFIED Requirements

### Requirement: An X entry's row shows its text, its author, and a picture

An entry's title SHALL be the tweet's text, truncated to eighty characters, so
that the list shows what was written. Its list snippet SHALL be the opening of
the tweet's own text rather than the author line, so that a row says what was
written while the author is carried by the entry's own author field. The entry's
author SHALL be stored as the entry's author name — the author's display name, or
the handle alone when the author carries no display name — together with the
author's avatar URL as the entry's author avatar, rather than as an author row
inside the body.

The entry's body SHALL present the item's pictures and video posters first, then
the text, then the quoted tweet, and SHALL NOT carry an author row of its own.
The entry's cover SHALL be the tweet's own picture when it has one and the
author's avatar when it does not, so a row has a thumbnail whether or not the
tweet carried a picture. An entry SHALL carry a cover whenever its tweet has a
picture or its author has an avatar.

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
- **THEN** its body begins with its pictures or its text, carries no author row of its own, and the author is shown by the pane's meta line instead

#### Scenario: A tweet with a picture is covered by that picture

- **WHEN** a collected tweet carries a picture
- **THEN** the row's thumbnail is that picture rather than the author's avatar

#### Scenario: A tweet without a picture is covered by the avatar

- **WHEN** a collected tweet carries no picture but its author has an avatar
- **THEN** the row's thumbnail is the avatar, so the row is not without a
  thumbnail

#### Scenario: A quoted tweet follows the text

- **WHEN** a collected tweet quotes another tweet
- **THEN** the quoted tweet appears after the text, attributed to its own author

#### Scenario: A quoted tweet keeps its own pictures

- **WHEN** a collected tweet quotes a tweet that carries a picture
- **THEN** the quoted tweet's body shows that picture inside the quote, and the
  row's thumbnail is still the quoting tweet's own picture or its author's
  avatar

#### Scenario: Quoted media that X warns about says so

- **WHEN** the quoted post's media arrives with a content warning from X
- **THEN** the entry shows the quoted media together with that warning

#### Scenario: A quote that cannot be read is a link

- **WHEN** a collected tweet quotes a post the answer carries no text for, only
  its address
- **THEN** the entry shows the quote as a link to that address, and the row
  carries no quoted text it does not have
