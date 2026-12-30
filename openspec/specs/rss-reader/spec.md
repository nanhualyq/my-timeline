# rss-reader Specification

## Purpose

Lets users subscribe to RSS/Atom feeds, fetch their entries into local storage, and read them with read/unread tracking — the minimal reading loop of the RSS reader.

## Requirements

### Requirement: User can add a feed by URL

The system SHALL accept a URL from the user and, when the URL points directly to an RSS or Atom feed, create a subscription for it. When the URL points to a web page rather than a feed, the system SHALL attempt to discover a feed linked from that page and subscribe to it. When the URL names a source the application collects itself, the system SHALL subscribe to that source instead of fetching it as a feed. The system SHALL reject the input with a visible error when none of these yields a subscription.

#### Scenario: Adding a direct feed URL

- **WHEN** the user submits a URL that returns a valid RSS or Atom feed
- **THEN** a new feed appears in the sidebar with its title and zero or more entries stored

#### Scenario: Adding a page URL with a discoverable feed

- **WHEN** the user submits a URL that returns an HTML page containing a link to a feed
- **THEN** the system subscribes to the linked feed and it appears in the sidebar

#### Scenario: Adding a custom-source URL

- **WHEN** the user submits a URL that names a source the application collects itself
- **THEN** a subscription for that source appears in the sidebar carrying the entries its first collection produced

#### Scenario: Adding an invalid URL

- **WHEN** the user submits a URL that is neither a valid feed, a page linking to one, nor a source the application collects itself
- **THEN** no feed is created and the user sees an error message


### Requirement: User can remove a feed

The system SHALL allow the user to remove a subscription, and removal SHALL also remove its stored entries. Removal SHALL be offered from a feed's own menu in the sidebar and from the actions menu of any entry row whose entry came from that feed, so a feed whose folder is collapsed can still be removed from its entries. Both routes SHALL ask for confirmation naming the feed and SHALL proceed only when the reader confirms. When the list is scoped to the removed feed, the selection SHALL fall back to "All entries", and an open entry that belonged to the removed feed SHALL close.

#### Scenario: Removing a feed

- **WHEN** the user removes a feed from the sidebar and confirms
- **THEN** the feed and all its entries disappear from the application and do not reappear after a restart

#### Scenario: Removing a feed from an entry row

- **WHEN** the user opens the actions menu of a row of that feed, chooses to delete the feed, and confirms
- **THEN** that feed and all its entries disappear, and the row the menu was opened on is no longer in the list

#### Scenario: Declining the confirmation

- **WHEN** the user opens a removal and dismisses the confirmation
- **THEN** the feed, its entries, and the current selection are unchanged

#### Scenario: Removing the feed the list is showing

- **WHEN** the user removes the feed whose entries the list is scoped to
- **THEN** the list falls back to "All entries" and any open entry of that feed closes


### Requirement: User can refresh a folder

The system SHALL provide a refresh action for a folder that fetches only the feeds assigned to it, and SHALL NOT open a dialog or otherwise interrupt the reader while it runs.

#### Scenario: Refreshing a folder

- **WHEN** the user refreshes a folder holding four feeds
- **THEN** only those four feeds are fetched and feeds outside the folder are unchanged

#### Scenario: A folder refresh does not block the application

- **WHEN** a folder refresh runs
- **THEN** the reader can still open entries and change the selection while it proceeds


### Requirement: Feed row actions live in a menu

The system SHALL expose a feed row's actions — edit, refresh, force refresh,
pause or resume fetching, and remove — through a single dropdown menu control on
that row, and the row SHALL display the feed's icon, its title, its unread badge,
a paused indicator while fetching is paused, and that menu control. While a feed
is paused, its refresh and force refresh menu items SHALL be present but not
activatable.

#### Scenario: Feed menu contents

- **WHEN** the user opens a feed row's menu
- **THEN** it offers "Edit…", "Refresh", "Force refresh", a pause or resume item naming the current state, and "Remove"

#### Scenario: Pausing from the feed menu

- **WHEN** the user chooses "Pause fetching" from a feed's menu
- **THEN** fetching that feed is paused, the row shows its paused indicator, and the menu offers "Resume fetching" while its refresh actions are not activatable

#### Scenario: Resuming from the feed menu

- **WHEN** the user chooses "Resume fetching" from a paused feed's menu
- **THEN** fetching that feed resumes and the paused indicator is gone

#### Scenario: Row shows only title and count

- **WHEN** a feed row is rendered
- **THEN** it shows the feed title, its unread badge, and the menu control, with no inline refresh button, folder select, or remove button beside the name

#### Scenario: Row shows icon

- **WHEN** a feed has an icon URL set or discovered
- **THEN** the feed row displays the icon (or a letter avatar when none is set) beside the title


### Requirement: User can edit a feed in a dialog

The system SHALL provide an edit dialog for a feed, opened from that feed's menu
in the sidebar and from the actions menu of any entry row whose entry came from
that feed, containing a folder assignment control that moves the feed between
folders or to uncategorized, a custom title input, a minimum-interval control, a
per-fetch entry-limit control, a pause-fetching switch, and read-only status
information (feed URL, last fetched time, last fetch error). A custom title SHALL
persist across refreshes — subsequent fetches SHALL NOT overwrite it — and
clearing the custom title SHALL revert the displayed title to the feed-provided
one. Removal SHALL NOT be part of the dialog.

The minimum-interval control SHALL take a whole number greater than zero and a
unit chosen from a fixed set — minutes, hours, days, weeks, months, years — and
SHALL open showing the value the feed currently carries. A subscription that has
not been given one SHALL carry one hour. A minute SHALL be the shortest
expressible interval, so one minute is accepted and anything shorter is refused.
A month SHALL count as thirty days and a year as three hundred and sixty-five
days. Saving the dialog with the interval unchanged SHALL leave it as it was, and
the control SHALL NOT offer a value the application cannot represent.

The per-fetch entry-limit control SHALL accept either an empty value, meaning no
limit, or a whole number of one or more entries. A subscription that has not been
given a limit SHALL carry none. Saving a value that is not a whole number of one
or more SHALL report the problem and leave the stored limit unchanged. The pause
switch SHALL open reflecting whether fetching is currently paused, and the status
information's next-fetch line SHALL say the feed is paused while the switch is
on.

The dialog holds fields the reader fills in, so clicking the overlay SHALL NOT
close it — in particular a text-selection drag that starts in a field and is
released outside the dialog, which reports its click on the overlay, SHALL leave
the dialog and its draft in place. Escape and the dialog's own Cancel control
remain the ways to dismiss it.

#### Scenario: Pausing from the dialog

- **WHEN** the user turns on the pause switch in a feed's edit dialog and saves
- **THEN** the feed is paused, its row shows the paused indicator, and it takes part in no fetch until resumed

#### Scenario: Setting a per-fetch entry limit

- **WHEN** the user enters a limit of twenty entries in the edit dialog and saves, then reopens it
- **THEN** the control shows twenty and the limit is stored on the feed

#### Scenario: Clearing the entry limit

- **WHEN** the user empties a previously set entry limit and saves
- **THEN** the feed returns to taking every entry its fetches offer

#### Scenario: An unrepresentable entry limit is refused

- **WHEN** the user enters zero, a fraction, or a negative number as the entry limit and saves
- **THEN** the dialog reports the problem and the stored limit is unchanged

#### Scenario: Assigning a folder from the dialog

- **WHEN** the user opens a feed's edit dialog, chooses a folder, and saves
- **THEN** the feed appears nested under that folder in the sidebar

#### Scenario: Opening the dialog from an entry row

- **WHEN** the user opens the actions menu of a row of that feed and chooses to edit the feed
- **THEN** the dialog opens for that row's feed, showing its current title, folder, and interval

#### Scenario: Setting a custom title

- **WHEN** the user sets a custom title and later refreshes the feed
- **THEN** the sidebar and reading pane keep showing the custom title after the refresh

#### Scenario: Clearing a custom title

- **WHEN** the user clears a previously set custom title and saves
- **THEN** the displayed title reverts to the title provided by the feed

#### Scenario: Status info is read-only

- **WHEN** the user opens the edit dialog
- **THEN** the feed URL, last fetched time, and last fetch error are shown and cannot be edited there

#### Scenario: A new subscription shows the default interval

- **WHEN** the user opens the edit dialog of a feed that has never had its interval set
- **THEN** the control shows one hour

#### Scenario: Setting an interval

- **WHEN** the user enters a value and a unit for the minimum interval and saves
- **THEN** reopening the dialog shows the same value and the same unit, and the feed is not fetched again until that gap has passed

#### Scenario: A day saved and reopened is still a day

- **WHEN** the user sets the minimum interval to one day and reopens the dialog
- **THEN** the control shows one day rather than an equivalent count of minutes or hours

#### Scenario: A sub-hour interval can be chosen

- **WHEN** the user sets the minimum interval to five minutes and reopens the dialog
- **THEN** the control shows five minutes, and the stored interval is five minutes

#### Scenario: One minute is the shortest accepted interval

- **WHEN** the user enters one minute and saves
- **THEN** the interval is stored, and the dialog shows when the feed may next be fetched

#### Scenario: A value the application cannot represent is refused

- **WHEN** the user enters a value of zero, a fraction, or a number outside the representable range and saves
- **THEN** the dialog reports the problem and the stored interval is unchanged


### Requirement: Feed failures are isolated and visible

A feed that fails to fetch or parse SHALL record a visible error on that feed without blocking or failing the refresh of other feeds. A subsequent successful refresh SHALL clear the recorded error.

#### Scenario: One feed fails during a full refresh

- **WHEN** a full refresh runs and one feed's request fails while others succeed
- **THEN** the failing feed shows an error indicator, the other feeds' entries are stored, and the refresh action completes

#### Scenario: A failing feed recovers

- **WHEN** a feed that previously failed is refreshed and succeeds
- **THEN** its entries are stored and its error indicator is cleared


### Requirement: Stored entries carry a plain-text excerpt and a cover image URL

For each entry it stores, the system SHALL persist a short plain-text excerpt and, when one can be derived, a cover image URL. An entry's stored body SHALL be the feed's own content for that entry, and SHALL be the feed's own summary when the feed gives no content. When the feed gives neither content nor summary, the stored body SHALL be the entry's Media RSS description, sanitised on the same terms as any other body; an entry with a body or a summary MUST ignore its media description. The excerpt SHALL be derived from the feed's own summary when the feed provides one, and otherwise from the entry's stored body; excerpts MUST be plain text with markup removed and consecutive whitespace collapsed, and SHALL be truncated to a bounded length at a word boundary. A cover image URL SHALL be derived from the entry's media or image attachments, or from the first image in its content, and SHALL be an absolute URL resolved against the entry's link or the feed's site address. The system SHALL NOT download or store image bytes.

#### Scenario: Feed supplies a summary

- **WHEN** a fetched entry carries a summary and full content
- **THEN** its stored excerpt is derived from the summary, not from the content

#### Scenario: Feed supplies only content

- **WHEN** a fetched entry carries content but no summary
- **THEN** its stored excerpt is derived from the beginning of that content with markup removed

#### Scenario: Feed supplies neither content nor summary

- **WHEN** a fetched entry carries a media description and neither content nor summary
- **THEN** its stored body and excerpt are derived from that description rather than being empty

#### Scenario: A media description does not displace a summary

- **WHEN** a fetched entry carries both a summary and a media description
- **THEN** its stored body and excerpt are derived from the summary, and the description is not stored as the body

#### Scenario: Nothing to show

- **WHEN** a fetched entry carries no content, no summary, and no media description
- **THEN** the entry is still stored, with the title as the only visible text

#### Scenario: Cover from a media attachment

- **WHEN** a fetched entry carries a media thumbnail or an image enclosure
- **THEN** its stored cover image URL is that image's URL

#### Scenario: Cover from content markup

- **WHEN** a fetched entry carries no media attachment but its content contains an image
- **THEN** its stored cover image URL is the first such image, resolved to an absolute URL

#### Scenario: Relative image reference

- **WHEN** a cover image reference is relative rather than absolute
- **THEN** it is stored as an absolute URL resolved against the entry's link or the feed's site address

#### Scenario: No derivable cover

- **WHEN** a fetched entry carries no image material at all
- **THEN** the entry is stored successfully with no cover image URL


### Requirement: Entries stored before row details existed are backfilled

The system SHALL, once, derive an excerpt and a cover image URL for entries stored before this data was captured, using their already-stored content, so the list gains row details without re-fetching every feed. The backfill SHALL NOT alter entry identity, read state, starred state, stored content, or publication times, and SHALL NOT need to run again once it has completed for an entry.

#### Scenario: Upgrading an existing database

- **WHEN** the application starts against a database whose entries predate cover and excerpt storage
- **THEN** every such entry receives an excerpt, and a cover URL when its stored content contains an image

#### Scenario: Re-running does not duplicate work

- **WHEN** the application starts again after a completed backfill
- **THEN** a backfilled entry is not processed a second time


### Requirement: Entries are deduplicated per feed

The system SHALL store each entry at most once per feed, using the entry's GUID as the identity and falling back to its link when no GUID is present. Re-fetching a feed SHALL NOT create duplicate entries; updated entry content SHALL update the existing record, together with the excerpt and cover image URL derived from that content.

#### Scenario: Re-fetching an unchanged feed

- **WHEN** a feed is refreshed and contains entries already stored
- **THEN** no duplicate entries are created

#### Scenario: Entries without GUIDs are identified by link

- **WHEN** a feed entry has no GUID but has a link that was already stored for that feed
- **THEN** the entry is not stored again

#### Scenario: An entry gains a cover on refresh

- **WHEN** a feed is refreshed and an already-stored entry now carries an image where it previously had none
- **THEN** that entry's stored cover image URL and excerpt are updated in place without creating a new entry


### Requirement: User can browse and filter entries

The system SHALL list stored entries newest first and SHALL offer an all-entries filter and an unread-only filter for every feed, every folder, and the global "All entries" list, through a single two-state control in the entry list's control row that shows which of the two is in effect. Every one of those lists SHALL open on the unread filter, and the filter SHALL apply to the current selection rather than to the global list only. The Starred view SHALL list every starred entry regardless of read state and SHALL NOT offer an unread filter. Selecting an entry SHALL display its content in the reading pane.

#### Scenario: Viewing unread entries

- **WHEN** the user selects the unread view
- **THEN** only entries not yet marked read are listed, newest first

#### Scenario: Viewing a single feed's entries

- **WHEN** the user selects a feed in the sidebar
- **THEN** only that feed's entries are listed, filtered to unread because that is the default

#### Scenario: Opening a list defaults to unread

- **WHEN** the application opens, or the user selects a feed or a folder for the first time
- **THEN** the list shows unread entries only

#### Scenario: The filter is one control that shows its state

- **WHEN** a feed's list is showing unread entries only
- **THEN** the filter control in the entry list's control row shows that unread is in effect, and activating it switches to the all-entries filter without changing the sidebar selection

#### Scenario: Choosing the all-entries filter inside a feed

- **WHEN** the user selects a feed and then the all-entries filter
- **THEN** that feed's read and unread entries are listed, and the sidebar selection stays on that feed

#### Scenario: The filter survives a change of selection

- **WHEN** the user switches a feed's list to the all-entries filter and then selects another feed
- **THEN** the newly selected feed lists read and unread entries too, because the chosen filter carries over

#### Scenario: Starred offers no filter

- **WHEN** the Starred view is selected
- **THEN** every starred entry is listed, read or unread, and no unread filter is offered


### Requirement: User can toggle read state

The system SHALL let the user mark an entry as read or unread, persist the state across restarts, and reflect it in the unread counts and unread filter.

#### Scenario: Marking an entry read

- **WHEN** the user marks an unread entry as read
- **THEN** the entry leaves the unread view, its feed's unread count decreases, and the state survives an application restart

#### Scenario: Marking an entry unread

- **WHEN** the user marks a read entry as unread
- **THEN** the entry reappears in the unread view with an incremented unread count


### Requirement: Entry content is sanitized before rendering

The system SHALL sanitize entry HTML in the Rust backend before it reaches the webview, stripping scripts and other active content, so that rendering an entry cannot execute attacker-supplied code.

The allowlist SHALL permit the media an entry may carry — `video`, `audio`, `source`, `track` and `picture`, each with only the attributes its playback needs (`src`, `poster`, `srcset`, `sizes`, `type`, `media`, `kind`, `srclang`, `label`, `default`, `controls`, `loop`, `muted`, `width`, `height`) — and SHALL permit `srcset` and `sizes` on `img` so a responsive image resolves as the publisher intended. Attributes that start playback on their own, at minimum `autoplay`, SHALL NOT be permitted.

#### Scenario: Rendering an entry containing a script tag

- **WHEN** an entry whose stored HTML contains a script tag is opened in the reading pane
- **THEN** the script does not execute and the rest of the entry content renders

#### Scenario: A feed's video survives sanitization

- **WHEN** an entry whose HTML carries a `video` element with a `source` child is stored
- **THEN** the stored HTML still carries that video and its source, and a `src` carrying a non-fetchable scheme is removed

#### Scenario: Autoplay is not carried over

- **WHEN** an entry's video element declares `autoplay`
- **THEN** the stored HTML carries the element without that attribute, so nothing starts playing or downloading on its own


### Requirement: Entry body text wraps within the reading pane

The reading pane SHALL render an entry's stored body so that a long link or any other unspaced run of characters never forces the article to scroll sideways: it SHALL break anywhere within the column instead of overflowing it, and the pane SHALL stay free of a horizontal scrollbar caused by the body text itself.

#### Scenario: A long link inside an entry

- **WHEN** an entry's stored HTML carries a link whose text has no break opportunities and is longer than the pane
- **THEN** the link breaks to fit the pane's width and no horizontal scrollbar appears because of it

#### Scenario: A long unspaced run inside an entry

- **WHEN** an entry's stored HTML carries a word with no break opportunities that is longer than the pane
- **THEN** it breaks to fit the pane's width and the rest of the article still scrolls vertically without horizontal movement


### Requirement: Entry media plays in the reading pane

The reading pane SHALL render a `video` or `audio` element carried by an entry as a control the reader can start: every such element SHALL be shown with playback controls enabled, inline rather than full-screen on a touch device, and SHALL NOT begin playing or downloading the whole file before the reader asks for it. An embedded element wider than the pane SHALL be fitted to the pane's width rather than forcing the article to scroll sideways.

#### Scenario: A feed's trailer is offered, not started

- **WHEN** the reader opens an entry whose content carries a `video` element
- **THEN** the pane shows a media element with playback controls that is not playing, and playing it is a deliberate action of the reader's

#### Scenario: Media fits the pane

- **WHEN** an embedded video or audio element is wider than the reading pane
- **THEN** it is scaled down to the pane's width and the article's text still wraps inside it without horizontal scrolling


### Requirement: Remote resources are requested over https

For every resource an entry tells the reading pane to fetch — images, including their `srcset` candidates, video and audio sources, posters and tracks — the system SHALL upgrade a plain `http` URL to `https` when the host is a domain name reached on the default port, and SHALL leave the URL alone otherwise (an explicit port, a host that is an IP literal, or `localhost`, where a TLS listener cannot be assumed). Link targets SHALL NOT be rewritten: following a link is the reader's action in another application, which handles both schemes.

The upgrade SHALL apply to the URL derived as an entry's cover image as well as to the stored entry content, and SHALL apply to entries stored before this policy existed.

#### Scenario: An http image host is fetched over https

- **WHEN** an entry's stored HTML carries an image whose source is `http://images.example.invalid/shot.jpg`
- **THEN** the pane requests `https://images.example.invalid/shot.jpg`

#### Scenario: An explicit port is left alone

- **WHEN** an image source is `http://images.example.invalid:8080/shot.jpg`
- **THEN** the URL is left exactly as written, because a non-default port usually has no TLS listener behind it

#### Scenario: Links are not rewritten

- **WHEN** an entry's HTML carries a link to `http://example.invalid/post`
- **THEN** the stored link target is unchanged

#### Scenario: Entries stored before the policy are repaired

- **WHEN** the application opens a database holding an entry stored before this policy
- **THEN** that entry's stored HTML and cover URL are upgraded to `https`, and opening the entry again does not repeat the work


### Requirement: The reading pane's title opens the original article

The reading pane SHALL render the open entry's title as the link to that entry's original article, and activating it SHALL open the article in the external browser while the application stays on the entry. The link SHALL carry the entry's URL as its target, so the platform's own link affordances — copying the link address, following it from a context menu — keep working. Where the entry has no link, the title SHALL be plain text and SHALL NOT be interactive. The pane SHALL NOT present a separate control whose purpose is to open the original article.

#### Scenario: Activating the title

- **WHEN** the reader activates the title of an entry that has a link
- **THEN** the article opens in the external browser and the reading pane still shows that entry

#### Scenario: The link address is available from the title

- **WHEN** the reader invokes the platform's link action on the title
- **THEN** the entry's original URL is what the platform offers

#### Scenario: An entry without a link

- **WHEN** the open entry has no link
- **THEN** its title is displayed as plain text that does nothing when activated, and the pane offers no other way to open an original article


### Requirement: The reading pane's read toggle is an icon control

The reading pane SHALL present its read/unread toggle as an icon-only control with no visible text label. Its glyph SHALL show the entry's current state — an open eye for a read entry, an eye struck through for an unread entry — and its accessible name SHALL state the action it performs: "Mark entry unread" for a read entry and "Mark entry read" for an unread one. Its purpose SHALL be carried by that accessible name rather than by a pressed state or a tooltip. Activating it SHALL have exactly the effect of the pane's existing read toggle: the open entry's read state changes, its list row and the sidebar's unread counts follow, and the glyph and accessible name update to offer the opposite action. The control SHALL keep the hit area the pane's controls require on a touch layout — at least 44 by 44 CSS pixels — even though it draws no button box.

#### Scenario: Marking the open entry read

- **WHEN** the reader activates the read toggle while reading an unread entry
- **THEN** the entry becomes read, the glyph becomes an open eye, and the control now offers "Mark entry unread"

#### Scenario: Marking the open entry unread

- **WHEN** the reader activates the read toggle while reading a read entry
- **THEN** the entry becomes unread, the glyph becomes a struck-through eye, and the sidebar's unread count increases

#### Scenario: The purpose is not only a tooltip

- **WHEN** the read toggle is shown on a touch layout
- **THEN** its purpose and target are available from its accessible name, without hovering

#### Scenario: The icon is still tappable

- **WHEN** a touch layout shows the read toggle with no button box around it
- **THEN** its tappable area is at least 44 by 44 CSS pixels


### Requirement: The reading pane header is a compact single block

The reading pane's header SHALL present its contents as one block rather than as a meta column beside a row of action buttons: the entry's title as the link above, a single muted line carrying the entry's author when it has one, the feed's title and the entry's publication time, and the header's controls aligned with the end of that block. The author SHALL lead that line, drawn as the author's avatar followed by the author's name when an avatar URL is stored and as the name alone otherwise, and the author name SHALL be the label that yields width — ellipsizing before the feed title, the publication time, or any control is pushed out. On a wide layout the title SHALL take the header's first line with the star and read toggles beside it, and the header SHALL remain fixed above the article — scrolling the article SHALL NOT move or hide it. On a narrow viewport the reading screen SHALL also keep a fixed header: the title SHALL take the header's first line and SHALL remain the link to the original article, the muted line SHALL sit beneath it with the action-menu control and the return control or unread figure, and scrolling the article SHALL move neither the header nor the title. The entry's star SHALL NOT be drawn in a narrow header. On a wide touch layout the previous/next steps SHALL stay in the header. No control on any layout SHALL carry a visible text label as its only content.

#### Scenario: Wide layout header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** the title and the two icon toggles share the header's first line, the feed title and publication time sit on the muted line below, and no control in the header is labelled only by text

#### Scenario: Narrow layout header

- **WHEN** the reading screen is displayed on a narrow viewport
- **THEN** a fixed header above the article holds the title on its first line and, beneath it, the muted meta line with the action-menu control and the return control or unread figure — and no star among them

#### Scenario: An entry with an author

- **WHEN** the open entry carries an author name
- **THEN** the muted line of the header shows the author's name, preceded by the author's avatar when one is stored, ahead of the feed title and the publication time

#### Scenario: An entry whose author has no avatar

- **WHEN** the open entry carries an author name and no avatar URL
- **THEN** the muted line shows the author's name with no avatar and no empty slot where an avatar would be

#### Scenario: A long author name

- **WHEN** the open entry's author name is longer than the space the muted line has for it
- **THEN** the author name ends in an ellipsis while the feed title, the publication time, and the header's controls all stay visible

#### Scenario: A long title

- **WHEN** the open entry's title is longer than the width available
- **THEN** the title wraps within its own block — beside the icon toggles on a wide layout without pushing them out of the header or out of reach, and within the header on a narrow one without pushing the meta line or its controls out of the header

#### Scenario: Scrolling the article

- **WHEN** the reader scrolls the open article
- **THEN** on both layouts the header, its title link, and its controls stay in place above the article while the article scrolls beneath them


### Requirement: Reader UI presents three panes

The application SHALL present a three-pane layout: a feed sidebar with unread counts and per-feed refresh actions, an entry list, and a reading pane showing the selected entry with a read/unread toggle. On a layout wide enough for the three panes the entry list SHALL offer a refresh action as a control in its header; on the one-pane layout that control SHALL NOT be shown and a downward pull at the top of the entry list SHALL refresh the current list's scope instead.

#### Scenario: Layout visible on launch

- **WHEN** the application window opens after a successful startup
- **THEN** the sidebar, entry list, and reading pane are all visible and navigable

#### Scenario: The wide layout offers a refresh control

- **WHEN** the application is displayed on a layout wide enough for the three panes
- **THEN** the entry list's header shows a refresh action

#### Scenario: The one-pane layout offers no refresh button

- **WHEN** the application is displayed on the one-pane layout
- **THEN** the entry list shows no refresh control of its own and a downward pull at the top of the list refreshes the current scope


### Requirement: Sidebar All entries badge follows the current filter

The system SHALL show a count badge on the "All entries" row in the sidebar containing the number of stored entries that the "All entries" list would show under the filter currently in effect: the library's unread entries while the unread filter is active, and every stored entry, read and unread alike, while the all-entries filter is active. The badge SHALL describe the whole library regardless of which feed, folder, or Starred view is currently selected, and SHALL agree with the total the entry list reports for that filter. The badge SHALL be hidden when the number it would show is zero, and SHALL stay current as entries arrive, are read or unread, or are removed.

#### Scenario: Count reflects stored entries

- **WHEN** the feeds hold 40 stored entries in total, of which 12 are unread, and the sidebar is displayed
- **THEN** the "All entries" badge shows 12 under the unread filter and 40 under the all-entries filter, matching the total the entry list reports for each

#### Scenario: Count includes read entries

- **WHEN** every stored entry has been marked read and the all-entries filter is active
- **THEN** the "All entries" badge still shows the total number of stored entries

#### Scenario: Badge hidden when there are no entries

- **WHEN** no entry is stored
- **THEN** no badge is shown on the "All entries" row under either filter

#### Scenario: Count updates after a refresh stores new entries

- **WHEN** a refresh stores five entries while the unread filter is active
- **THEN** the "All entries" badge increases by the number of those entries that are unread

#### Scenario: Badge hidden when the filtered count is zero

- **WHEN** every stored entry has been marked read and the unread filter is active
- **THEN** no badge is shown on the "All entries" row, and switching to the all-entries filter shows the stored total again

#### Scenario: Badge stays library-wide whatever is selected

- **WHEN** a single feed or a folder is selected and the unread filter is active
- **THEN** the "All entries" badge still shows the library's unread count, not that feed's or folder's count

#### Scenario: Badge follows the retained filter while Starred is selected

- **WHEN** the reader was on the unread filter and then selects the Starred view
- **THEN** the "All entries" badge still shows the library's unread count, which is what selecting "All entries" returns to

#### Scenario: Marking an entry read updates the badge

- **WHEN** the reader marks one unread entry read while the unread filter is active
- **THEN** the "All entries" badge decreases by one


### Requirement: The reading pane shows an entry's cover when its body carries no media

The entry a reader opens carries its cover image URL alongside its stored body, and the reading pane SHALL present that cover as a lead image at the top of the article when the entry's body carries no media of its own. The lead image SHALL be drawn below the pane's header, inside the article, so it scrolls with the text and the header stays in place.

A body "carries media of its own" when its stored HTML includes an `img`, `picture`, `video` or `audio` element. A body that carries media SHALL render exactly as stored and SHALL NOT be given a lead image, so an entry's cover is never shown twice. An entry with no cover image URL SHALL render its body alone and SHALL NOT reserve space for an image.

The lead image SHALL be the entry's cover URL as stored, SHALL be fitted to the pane's width, SHALL be scaled without cropping, and SHALL be capped in height so that a full-bleed poster does not fill the reading screen. It SHALL carry the entry's title as its alternative text. A lead image that fails to load SHALL be hidden, leaving no broken-image indicator and no placeholder, and the article's text SHALL render unchanged.

#### Scenario: A body with no media gets the cover

- **WHEN** the reader opens an entry whose body is text only and whose cover image URL was derived from the feed's own metadata
- **THEN** the pane shows that cover image above the article's text and below the header

#### Scenario: A body that already carries an image

- **WHEN** the reader opens an entry whose stored body contains an image and that also has a cover image URL
- **THEN** the pane renders the body as stored and shows no lead image

#### Scenario: A body that carries a video

- **WHEN** the reader opens an entry whose stored body contains a `video` element and that also has a cover image URL
- **THEN** the pane renders the video as stored and shows no lead image

#### Scenario: No cover to show

- **WHEN** the reader opens a text-only entry for which no cover image URL could be derived
- **THEN** the pane shows the article's text with no image and no empty image area

#### Scenario: The cover does not resolve

- **WHEN** the reader opens a text-only entry whose cover image URL returns an error
- **THEN** the pane shows the article's text with no broken-image indicator and no placeholder for the missing image

#### Scenario: A cover wider or taller than the pane

- **WHEN** the lead image is wider than the article or taller than the reading screen
- **THEN** it is scaled down to fit without cropping and the article still scrolls without sideways movement

#### Scenario: Moving to the next entry

- **WHEN** the reader moves from a text-only entry with a cover to one whose body carries its own image
- **THEN** the next entry renders without a lead image and the previous entry's cover is not left behind


### Requirement: Feed carries an icon URL

The system SHALL attempt to discover an icon URL for each feed when it is fetched, from the feed's own declared icon or image, and SHALL store it as an absolute URL. The system SHALL NOT overwrite a stored icon URL when a later fetch discovers a different one. The user SHALL be able to set or clear a feed's icon URL from the feed's edit dialog; once set, the value SHALL be treated as user-owned and SHALL NOT be replaced by later automatic discovery. Feeds without an icon SHALL be shown with a letter avatar derived from the feed title.

#### Scenario: Icon discovered at first fetch

- **WHEN** a feed is fetched and its document declares an icon
- **THEN** the feed stores the declared icon URL, resolved to an absolute URL

#### Scenario: Later discovery does not replace a stored icon

- **WHEN** a feed already stores an icon URL and is refreshed, and the refreshed document declares a different icon
- **THEN** the stored icon URL is unchanged

#### Scenario: User sets an icon URL

- **WHEN** the user opens a feed's edit dialog, enters an icon URL, and saves
- **THEN** the feed row, entry list, and reading pane show that icon

#### Scenario: User clears an icon URL

- **WHEN** the user clears a previously set icon URL and saves
- **THEN** the feed falls back to a letter avatar, and later refreshes do not restore a discovered icon

#### Scenario: Feed without an icon shows a letter avatar

- **WHEN** a feed has no icon URL stored
- **THEN** its row, list label, and reading-pane meta line show a letter avatar derived from the feed title


### Requirement: Stored entries carry an author name and an author avatar URL

For each entry it stores, the system SHALL persist the entry's author as a
display name and, when the ingestion path knows one, an absolute author avatar
URL. Both fields are optional: an entry whose source declares no author is stored
with no author, and an entry whose source knows no avatar is stored with no
avatar URL even when its author name is known. From a feed, the author name SHALL
be read from the entry's own author metadata — the Atom author's name, the Dublin
Core `dc:creator`, or an RSS 2.0 `<author>` value — with a parenthesised name
extracted from an RSS 2.0 author value such as `editor@example.com (Jane Doe)`
and a value that is only an email address discarded; a feed-level author SHALL
NOT be applied to its entries. No avatar URL SHALL be derived for a feed entry
from standard feed markup. A source that reads its own data SHALL supply the
author and the avatar URL it already knows for the entries it produces. The
author and avatar URL SHALL be refreshed together with the entry's other derived
fields when the entry is stored again, and SHALL NOT be backfilled for entries
stored before these fields existed. The fields are local ingest data and SHALL
NOT be carried in the sync document.

#### Scenario: A feed entry that declares an author

- **WHEN** a fetched entry declares an author name in its Atom author, Dublin Core
  creator, or a parenthesised RSS 2.0 author value
- **THEN** the stored entry carries that author name and no avatar URL

#### Scenario: A feed entry whose author is a bare email address

- **WHEN** a fetched entry's only author value is a bare email address
- **THEN** the stored entry carries no author

#### Scenario: A feed-level author is not copied to entries

- **WHEN** a feed declares an author at the feed level and its entries declare
  none of their own
- **THEN** those entries carry no author

#### Scenario: A source that knows an author and an avatar

- **WHEN** a source collects an entry with an author display name and an avatar
  URL
- **THEN** the stored entry carries both the name and the absolute avatar URL

#### Scenario: A stored entry without an author

- **WHEN** an entry collected from a source that declares no author is stored
- **THEN** it is stored successfully with no author and no avatar URL

#### Scenario: Re-fetching updates the author

- **WHEN** a feed that previously declared no author is fetched again and now
  declares one for an entry
- **THEN** the stored entry carries the new author

#### Scenario: Entries stored before the fields existed

- **WHEN** the application opens a database whose entries predate the author
  fields
- **THEN** those entries carry no author until their feed is fetched again


### Requirement: A feed keeps only its configured number of entries per fetch

Every subscription SHALL carry an optional per-fetch entry limit, absent by
default, meaning no limit. When a limit of N is set, every fetch of that
subscription — including the collection that creates it and every later refresh —
SHALL store only the first N entries of the feed's own entry list and discard
the remaining entries before they are written. The limit SHALL NOT delete entries
already stored when it is set or narrowed. Clearing the limit SHALL restore
storing every entry a later fetch offers, and widening it SHALL admit the
previously discarded entries on that fetch.

#### Scenario: A large fetch is trimmed to the limit

- **WHEN** a feed configured with a limit of 20 offers 200 entries in one fetch
- **THEN** only its first 20 entries are stored and the other 180 are not

#### Scenario: The limit does not delete stored entries

- **WHEN** a feed holding 50 stored entries has its limit narrowed to 10 and is refreshed
- **THEN** the 50 stored entries remain and new entries beyond the first 10 of the fetch are not stored

#### Scenario: No limit stores every entry

- **WHEN** a feed has no limit set and offers 200 entries
- **THEN** all 200 entries are stored

#### Scenario: Widening the limit admits the earlier entries

- **WHEN** a feed with a limit of 10 stored its first 10 entries and the limit is raised to 20 before the next fetch
- **THEN** the next fetch stores the entries from 11 through 20 as well


### Requirement: User can refresh all feeds manually without waiting for the run

The system SHALL provide a manual action that fetches the subscribed feeds that are due and stores new or updated entries, and the run SHALL complete in a bounded time with per-request timeouts. The run SHALL NOT hold the reader until every feed has answered: entries stored by the first feed that added any SHALL become visible and readable as soon as that feed finishes, and the remaining feeds SHALL continue in the background without progress, a completion summary, or a failure notice appearing in the application.

#### Scenario: Refreshing all feeds

- **WHEN** the user triggers a full refresh and the feeds respond successfully
- **THEN** new entries appear in the entry list ordered by publication time and each feed's last-fetched timestamp is updated

#### Scenario: A full refresh does not hold the list

- **WHEN** the user triggers a full refresh covering many feeds
- **THEN** the reader can open and read entries stored by the first feed that added any without waiting for the remaining feeds

#### Scenario: A failing feed does not hold the successful ones

- **WHEN** a full refresh runs and some feeds fail while others succeed
- **THEN** the successful feeds' entries are stored and become readable, and the run continues with the remaining feeds


### Requirement: User can refresh a single feed without disturbing reading

The system SHALL provide a manual per-feed refresh action that fetches only the selected feed and stores its entries. The run SHALL be the same kind of run as a full refresh, obeying the same rules, and it SHALL NOT refetch feeds that a run already in flight has fetched.

#### Scenario: Refreshing one feed

- **WHEN** the user triggers refresh on one feed
- **THEN** only that feed is fetched and its entries are updated; other feeds' data is unchanged

#### Scenario: A per-feed refresh leaves reading untouched

- **WHEN** the user refreshes one feed while an entry is open
- **THEN** the open entry and the loaded rows stay as they are, and any entries the feed added wait until the reader returns to the top of the list
