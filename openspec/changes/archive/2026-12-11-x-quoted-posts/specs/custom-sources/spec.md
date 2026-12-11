## MODIFIED Requirements

### Requirement: An X entry's row shows its text, its author, and a picture

An entry's title SHALL be the tweet's text, truncated to eighty characters, so
that the list shows what was written. Its list snippet SHALL be the author line
— the display name and the handle — rather than the beginning of the text, so
that the reader can tell whose tweet a row is without opening it.

The entry's body SHALL present the item's pictures and video posters first, then
the author row, then the text, then the quoted tweet. That order is what makes
the entry's cover well defined: the first image in the body is the tweet's own
picture when it has one, and the author's avatar when it does not, so a row has
a thumbnail whether or not the tweet carried a picture. An entry SHALL carry a
cover whenever its tweet has a picture or its author has an avatar.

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
- **THEN** each row shows the tweet's text as its title and the author line as
  its snippet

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

## ADDED Requirements

### Requirement: A tweet X delivers wrapped is read through the wrapper

X does not always deliver a tweet as a tweet: it may deliver it inside a wrapper
whose payload is that tweet — its own statement that the media is sensitive — or
deliver a placeholder standing in for a tweet it will not hand over. The source
SHALL read the tweet out of such a wrapper and SHALL NOT drop it because of the
wrapper's shape, wherever it reads a tweet: the timeline item's own tweet, the
tweet a retweet stands for, and the quoted tweet. An item that X delivers wrapped
SHALL be collected as an entry exactly as it would have been unwrapped, with the
same identity, so wrapping alone never changes which rows exist.

A wrapper that carries no tweet SHALL NOT be treated as a tweet, and SHALL NOT
fail the collection: the placeholder is one item's loss, not the timeline's.

#### Scenario: A wrapped timeline item is an entry

- **WHEN** a collection carries a tweet X delivered inside a wrapper
- **THEN** the item is collected, and its identity is the tweet's own address

#### Scenario: A retweet of a wrapped tweet keeps the original

- **WHEN** an item retweets a tweet X delivered inside a wrapper
- **THEN** the entry is the wrapped tweet's text, media and author, with the
  retweeting account named, and the entry's identity is the wrapped tweet's
  address

#### Scenario: A wrapped quote is read as a quote

- **WHEN** a collected tweet quotes a tweet X delivered inside a wrapper
- **THEN** the quoted tweet appears with its own author, text and media

#### Scenario: A wrapped retweet keeps X's warning
- **WHEN** an item retweets a tweet X delivered inside a wrapper that states a
  content warning
- **THEN** the entry states that warning next to the retweeted media, and the
  retweeting account is named before it

#### Scenario: A placeholder is not an entry

- **WHEN** a collection carries an item whose tweet X replaced with a
  placeholder it will not hand over
- **THEN** that item yields no entry, the collection succeeds, and the other
  items are unaffected
