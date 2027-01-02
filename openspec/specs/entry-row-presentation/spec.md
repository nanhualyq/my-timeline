# entry-row-presentation Specification

## Purpose

Defines what a single entry row in the entry list shows — cover thumbnail, title, excerpt, feed label, and relative time — and how each detail behaves when the underlying data is missing.

## Requirements

### Requirement: An entry row shows cover, title, excerpt, feed label, and time

Each entry row SHALL display, when available, a cover thumbnail, the entry title, a plain-text excerpt, the entry's author, the display name of the feed that provided the entry, and the entry's time. A row SHALL additionally keep its existing read indicator. A row SHALL show its starred state as a marker in the row's meta line and SHALL NOT reserve a control slot for it. Where a pointer can hover, a row SHALL additionally keep its star control and SHALL offer the entry's actions menu through the control described by the row-actions requirement below. On a touch layout the row SHALL NOT render a star control or an actions control, and the star SHALL be reachable by a leftward drag on the row while the row's actions SHALL be reachable through a long press. The feed display name SHALL be the same name the sidebar shows for that feed, including any custom title the reader has set.

#### Scenario: An entry with every detail available

- **WHEN** an entry with a cover image, an excerpt, an author, and a resolvable feed is listed
- **THEN** its row shows the cover thumbnail, the title, the excerpt, the author, the feed's display name, and the relative time, plus the star control and the actions control where a pointer can hover

#### Scenario: A feed the reader has renamed

- **WHEN** an entry belongs to a feed for which the reader has set a custom title
- **THEN** the row's feed label shows that custom title, not the title supplied by the feed

#### Scenario: A starred row on a touch layout

- **WHEN** a starred entry is listed on a touch layout
- **THEN** its row shows the starred state as a marker and offers no star control or actions control

#### Scenario: The row's width goes to its content

- **WHEN** a row is listed on a touch layout
- **THEN** the title and excerpt extend to the row's trailing edge, with no space held for a control the row does not show

#### Scenario: A starred row where a pointer can hover

- **WHEN** a starred entry is listed where a pointer can hover
- **THEN** its row shows the star control in its starred appearance, and does not duplicate that state as a second marker

### Requirement: A pointer layout's row controls sit at the trailing end of the meta line

Where a pointer can hover, a row SHALL draw its star control and its actions-menu trigger inside the row's meta line, pinned to the row's trailing edge with the star control first and the menu trigger after it, and SHALL NOT draw them beside the title or the excerpt. The title and the excerpt SHALL therefore extend to the row's trailing edge on a pointer layout exactly as they do on a touch layout, yielding no width to those two controls. On the meta line the author name and the feed label are what yield width to them: both SHALL ellipsize rather than push the time label or either control off the row, and the time label and both controls SHALL remain fully visible at every list width the layout offers. The controls' appearance, their reveal rules, and their reachable states SHALL be unchanged from the row-actions requirement: the menu trigger is still revealed by the pointer being over the row, by the entry cursor, and by keyboard focus.

#### Scenario: A long title gets the whole row

- **WHEN** an entry whose title fills two lines is listed where a pointer can hover
- **THEN** the title and the excerpt extend to the row's trailing edge, and the star control and the actions-menu trigger appear in the meta line below them, at that edge

#### Scenario: A long feed name on a narrow list

- **WHEN** a row where a pointer can hover shows a feed display name too long for the remaining space
- **THEN** the feed label ends in an ellipsis while the time label, the star control, and the actions-menu trigger all stay fully visible in the meta line

#### Scenario: A long author name and a long feed name

- **WHEN** a row where a pointer can hover shows an author name and a feed display name that together exceed the meta line's width
- **THEN** the author name and the feed label both ellipsize while the time label, the star control, and the actions-menu trigger all stay fully visible in the meta line

#### Scenario: The single-feed view's meta line

- **WHEN** the list is scoped to one feed, so the feed label is omitted
- **THEN** the meta line shows the author when the entry has one and the time label with the two controls at the row's trailing edge, with no empty label slot

#### Scenario: A touch row's meta line is unchanged

- **WHEN** a row is listed where no pointer can hover
- **THEN** its meta line carries the author, the feed label, the time label, and the starred marker, with no star control or actions control in it

### Requirement: A row's actions live in one menu

A row SHALL offer all its actions in a single menu, in this order: toggle the
entry's star, fetch the entry's full text, mark the rendered entries above it
read, edit the feed that provided the entry, delete that feed. The full-text
fetch item SHALL be present only when the entry's link is an `http` or `https`
URL, and SHALL be present but unavailable, labelled as fetching, while a
full-text fetch is in flight. The two feed actions SHALL act on the feed the
row's entry came from, not on the feed currently selected in the sidebar, and
SHALL reach the same dialog and the same confirmed removal the sidebar offers
for that feed. The batch item SHALL be present only when unread entries above
the row are rendered, and SHALL NOT be shown as an unavailable item; the two
feed actions SHALL be present on every row. The menu SHALL present the same
items in the same order wherever it is opened.

Where a pointer can hover, the menu SHALL be opened by the row's actions control
and by activating the row's context menu, and neither opening an existing entry
nor changing the selection. The actions control SHALL be visible for the row the
pointer is over, the row the entry cursor is on, and the row that holds keyboard
focus, so the menu is reachable without pointing at the row first. Where no
pointer can hover, the row SHALL render no actions control and the menu SHALL be
opened by a long press.

A menu opened over the list SHALL be drawn entirely inside the window and SHALL
NOT be clipped by the row it belongs to or by the list it is drawn over.

#### Scenario: The menu lists the row's actions

- **WHEN** the reader opens the menu of a row with an article link and 3 unread
  entries above it
- **THEN** it offers the star toggle, the full-text fetch item, an item stating
  that 3 entries above become read, an item that edits the entry's feed, and a
  destructive item that deletes that feed, in that order

#### Scenario: Nothing unread above the row

- **WHEN** the reader opens the menu of a row with no unread entries above it
- **THEN** it offers no batch item and still offers the full-text fetch item and
  the two feed items

#### Scenario: A row whose entry has no article link

- **WHEN** the reader opens the menu of a row whose entry has no `http` or
  `https` link
- **THEN** the menu offers no full-text fetch item and still offers the other
  items in their order

#### Scenario: A full-text fetch is in flight

- **WHEN** the reader opens a row's menu while a full-text fetch is running
- **THEN** the full-text fetch item is present but unavailable and says a fetch
  is in progress

#### Scenario: Opening the menu does not open the entry

- **WHEN** the reader opens a row's menu from its control or by right-clicking
  the row
- **THEN** the menu opens over the list and the reading pane keeps showing the
  entry it showed

#### Scenario: The control is visible for the cursor row

- **WHEN** the reader moves the entry cursor with the keyboard to a row and the
  pointer is elsewhere
- **THEN** that row's actions control is visible without the reader pointing at
  it

#### Scenario: A touch row renders no actions control

- **WHEN** the list is displayed on a touch layout
- **THEN** no row renders an actions control, and a long press on a row opens
  the menu

#### Scenario: A row near the bottom of the list

- **WHEN** the reader opens the menu of a row close to the bottom edge of the
  window
- **THEN** the whole menu is drawn inside the window with every item reachable

#### Scenario: The feed actions act on the row's own feed

- **WHEN** the list shows every feed's entries and the reader opens the menu on
  a row of one feed and chooses the edit action
- **THEN** the dialog that opens edits that row's feed, and not another feed's

#### Scenario: The menu closes when the list scrolls

- **WHEN** the reader opens a row's menu and then scrolls the list
- **THEN** the menu closes rather than being left over a different row

### Requirement: A row's height does not depend on which details it has

Rows SHALL keep a uniform height whether or not an entry has a cover image, an author, an author avatar, or an excerpt. A row without a cover SHALL NOT reserve an empty image slot, a row without an author SHALL NOT reserve an author slot, a row without an author avatar SHALL NOT reserve an avatar slot, and a row without an excerpt SHALL NOT render an empty placeholder line. Loading a row's cover image or a row's author avatar SHALL NOT change the height of any row or shift the position of rows already displayed.

#### Scenario: Mixed entries in one list

- **WHEN** the list contains entries with covers, authors, and avatars, and entries without them
- **THEN** every row has the same height and no row shows an empty image frame or placeholder slot

#### Scenario: An entry without an excerpt

- **WHEN** an entry has no derivable excerpt text
- **THEN** its row shows the title and feed label with no empty excerpt line

#### Scenario: Covers arriving late

- **WHEN** cover images finish loading after the rows are already displayed
- **THEN** no row changes height and the rows already on screen do not move

#### Scenario: Author avatars arriving late

- **WHEN** author avatars finish loading after the rows are already displayed
- **THEN** no row changes height and the rows already on screen do not move

### Requirement: Long titles and excerpts are truncated, not wrapped indefinitely

The title and the excerpt SHALL each be limited to at most two lines of text and SHALL be truncated with an ellipsis when longer. The full title SHALL remain readable through the reading pane after the entry is selected.

#### Scenario: A very long title

- **WHEN** an entry's title is longer than two lines
- **THEN** the row shows the first two lines ending in an ellipsis and the row height stays uniform

### Requirement: A cover image that cannot be displayed is hidden

When a row's cover image fails to load, the row SHALL hide the broken image and display no placeholder, keeping its height and the rest of its content unchanged.

#### Scenario: A cover URL that no longer resolves

- **WHEN** a listed entry's cover image returns an error
- **THEN** the row renders without an image, with the same height, and shows no broken-image indicator

### Requirement: Time is shown as a short relative interval

The row SHALL show the entry's time as a short relative interval rather than an absolute date: a "just now" label for less than 45 seconds, a minute count below one hour, an hour count below one day, a day count below seven days, and a short absolute date beyond that. A time in the future SHALL be shown as "just now". The relative label SHALL be updated while the list is displayed, so it does not become stale. The full timestamp SHALL be available from the row without opening the entry.

#### Scenario: Recent entry

- **WHEN** an entry was published 20 minutes ago
- **THEN** its row shows a "20m"-style label

#### Scenario: Entry older than a week

- **WHEN** an entry was published a month ago
- **THEN** its row shows a short absolute date instead of a day count

#### Scenario: Full timestamp on hover

- **WHEN** the reader hovers the relative time of a row
- **THEN** the entry's full publication timestamp is revealed

#### Scenario: Entry with no publication time

- **WHEN** an entry carries no publication time
- **THEN** its row's relative time is based on the time the entry was stored

#### Scenario: Label ages while the list stays open

- **WHEN** the list remains open as time passes
- **THEN** the relative labels grow without the reader reloading or scrolling

### Requirement: The feed label is omitted where it repeats the current selection

The feed label SHALL be shown in the global views (all entries and starred) and in a folder's view. It SHALL be omitted when the list is scoped to a single feed, because the sidebar already identifies that feed.

#### Scenario: All-entries view

- **WHEN** the reader is browsing all entries
- **THEN** each row shows the feed label

#### Scenario: Single-feed view

- **WHEN** the reader selects one feed in the sidebar
- **THEN** the rows omit the feed label and no space is left for it

### Requirement: A row shows the translated title and excerpt when available

When a translation exists for an entry's current title and excerpt, the row
SHALL display the translated title and excerpt in place of the originals; when
no translation exists, the row SHALL display the original texts as before.
The row SHALL NOT show one of the two fields translated while the other shows
its original.

#### Scenario: A translated entry's row

- **WHEN** an entry with a stored translation is listed
- **THEN** its row shows the translated title and the translated excerpt

#### Scenario: An entry with no translation

- **WHEN** an entry with no stored translation is listed
- **THEN** its row shows the original title and excerpt, indistinguishable
  from a row before this capability existed

#### Scenario: The translation arrives after the row was listed

- **WHEN** a translation is stored for an entry already shown untranslated,
  and the list is next loaded
- **THEN** both the title and the excerpt of that row show the translated text
  together

### Requirement: An entry row's author leads the meta line

When an entry carries an author name, its row SHALL show the author at the start
of the row's meta line, ahead of the feed label: the author's avatar followed by
the author's name when an avatar URL is stored, and the name alone otherwise. An
entry with no author SHALL leave the meta line exactly as it was, with no empty
slot or placeholder where an author would be; an entry with an author and no
avatar SHALL likewise reserve no space for an avatar, so the name starts where
the meta line starts. Because the author sits ahead of the feed label, a
single-feed view — where the feed label is omitted — still shows the author at
the start of its meta line. The author's avatar SHALL follow the row's cover
rules: it SHALL be requested lazily with no referrer, and an avatar that fails to
load SHALL be hidden with no placeholder and no effect on the row's height or the
rest of its content. The author name SHALL be the label that yields width on the
meta line — it SHALL ellipsize rather than push the feed label, the time label,
the starred marker, or either row control off the row.

#### Scenario: A row whose entry has an author and an avatar

- **WHEN** an entry carrying an author name and an avatar URL is listed
- **THEN** its row's meta line shows the author's avatar and the author's name before the feed label and the time

#### Scenario: A row whose entry has an author and no avatar

- **WHEN** an entry carrying an author name and no avatar URL is listed
- **THEN** its row's meta line shows the author's name with no avatar image and no slot reserved for one

#### Scenario: A row whose entry has no author

- **WHEN** an entry carrying no author is listed
- **THEN** its meta line shows the feed label and the time as before, with no author name and no placeholder

#### Scenario: A single-feed view shows the author

- **WHEN** the list is scoped to one feed, so the feed label is omitted, and its entries carry authors
- **THEN** each row's meta line shows the author at its start, followed by the time

#### Scenario: An author avatar that no longer resolves

- **WHEN** a listed entry's author avatar returns an error
- **THEN** the row renders without the avatar, keeping its height and the rest of its content unchanged, and shows no broken-image indicator

#### Scenario: A long author name on a narrow list

- **WHEN** a row's author name is too long for the meta line's remaining space
- **THEN** the author name ends in an ellipsis while the time label, the starred marker, and any row control stay fully visible

