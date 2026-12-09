## ADDED Requirements

### Requirement: X's home timeline is provided as a built-in source

The system SHALL provide the source `x.com` with the path `home`, collecting the
reader's authenticated X home timeline — `timeline://x.com/home`. One collection
SHALL request twenty items and SHALL store an entry for every item of the answer
that carries a tweet, in the order X returns them, with the tweet's own creation
time as its publication time so that an entry is ordered by when it was posted
rather than by when it was collected. The number of items the answer carries is
X's to choose and is commonly more than the number requested, so the collection
SHALL NOT drop items it was given.

An item that is not a tweet — a promoted slot, a module, a cursor — SHALL be
skipped rather than stored as an entry. A tweet SHALL be collected with its
text, its author, its pictures, its videos and animated GIFs, and the tweet it
quotes when it quotes one. A retweet SHALL be collected as the content it
retweets, with a line naming the account that retweeted it.

An answer that carries no timeline item SHALL fail the collection with a message
saying that no item was read from the answer, so that a response this build
cannot read is visible to the reader rather than appearing as a refresh that
found nothing.

#### Scenario: Adding the timeline

- **WHEN** the reader submits `timeline://x.com/home` with credentials stored
  and X answers with timeline items
- **THEN** a subscription appears in the sidebar holding an entry per tweet,
  each linking to its status address, and no error is reported

#### Scenario: Collecting again adds nothing

- **WHEN** the same timeline is collected twice and the items are unchanged
- **THEN** no second row appears for a tweet already stored, and its read or
  star state survives

#### Scenario: An entry is ordered by when it was posted

- **WHEN** a tweet posted two days ago is collected today
- **THEN** the entry carries the tweet's own time rather than the time of the
  collection that read it

#### Scenario: A promoted slot is not an entry

- **WHEN** the answer carries an item that is not a tweet
- **THEN** no entry is stored for it and the remaining items are collected

#### Scenario: A retweet carries what it retweets

- **WHEN** the timeline carries a retweet of a tweet with pictures
- **THEN** the entry shows the original tweet's text and pictures, with a line
  naming the account that retweeted it

#### Scenario: An answer with no item fails visibly

- **WHEN** X answers a collection with a body this build reads as carrying no
  timeline item
- **THEN** the collection fails with a message saying that no item was read, and
  the subscription is not reported as having collected nothing

### Requirement: The X source collects with a cookie the reader stores

The X timeline is not readable anonymously, so the source SHALL collect with a
cookie the reader stores in the Settings dialog. With no cookie stored, the
collection SHALL fail with a message that names the missing credential and where
the reader stores it, and SHALL NOT send a request the answer of which cannot be
an item. When X refuses the request because the credentials are not accepted,
the collection SHALL fail with a message carrying the refusal's status rather
than with an empty timeline.

The stored cookie SHALL stay in this library's own storage and SHALL NOT be
written into the sync document, so that syncing with another installation never
carries it.

#### Scenario: The timeline is subscribed before a cookie is stored

- **WHEN** the reader submits `timeline://x.com/home` on a library that has
  stored no cookie
- **THEN** no request is sent, and the message names the missing cookie and the
  Settings section that stores it

#### Scenario: A stored cookie is used

- **WHEN** the reader stores a cookie and the timeline is collected
- **THEN** the collection reads the timeline and no credential is reported as
  missing

#### Scenario: A refused cookie fails with the refusal

- **WHEN** X answers the collection with a refusal status because the stored
  cookie is no longer accepted
- **THEN** the collection fails with a message carrying that status

#### Scenario: The cookie does not travel with sync

- **WHEN** the library holding a stored cookie syncs with another installation
- **THEN** the document they exchange carries no cookie, and the other
  installation's X collections still fail for want of one

### Requirement: The X source recovers when X rotates what its endpoint requires

The identifiers X's home-timeline endpoint requires change when X ships
front-end code, and a build that only carried them would start failing with no
change of its own. The source SHALL therefore recover from such a rotation
without an application update: when the request is refused in a way that
indicates the identifiers no longer match, it SHALL re-derive them from X's own
front-end code, retry the collection once with the derived values, and use them
for later collections until they are refused again. A retry that is also refused
SHALL fail the collection with the status the endpoint returned.

#### Scenario: The endpoint starts refusing after a rotation

- **WHEN** X has shipped new front-end code and the compiled-in request is
  refused
- **THEN** the source re-derives the identifiers, retries once, and the reader's
  subscription keeps collecting without the application being updated

#### Scenario: The derived values are reused

- **WHEN** a collection has re-derived the identifiers and later collections run
- **THEN** they use the derived values directly rather than re-deriving on every
  refresh

#### Scenario: A retry that is also refused fails with the status

- **WHEN** the retried request is refused as well
- **THEN** the collection fails with the status the endpoint returned, and the
  failure is not reported as an empty timeline

### Requirement: An X entry is identified by the status address of the tweet it stands for

Each entry's identity and link SHALL be the status address of the tweet the
timeline item stands for: the original author and the original tweet's id when
the item is a retweet, and the tweeting account and id otherwise. The address
SHALL be the same at every collection, whatever position the item holds in the
timeline, so that the same tweet collected again remains the same stored entry
with its read and star state intact.

Because a retweet is identified by the tweet it retweets, a tweet and a retweet
of it SHALL be one stored entry rather than two rows carrying the same text.

#### Scenario: A tweet collected at two positions is one entry

- **WHEN** the same tweet appears at different positions in two collections
- **THEN** it occupies one row, and its read and star state recorded before the
  second collection survives it

#### Scenario: A tweet and a retweet of it are one entry

- **WHEN** one collection carries both a tweet and a retweet of that tweet
- **THEN** the subscription holds one row for them, and no second row appears
  when the collection runs again

#### Scenario: Two different tweets are two entries

- **WHEN** the timeline carries two tweets with different ids
- **THEN** each occupies its own row with its own read state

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
