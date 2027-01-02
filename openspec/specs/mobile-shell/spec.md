# mobile-shell Specification

## Purpose

Lets the reader use the same local library on an Android phone, where the screen is one pane wide and there is no mouse or keyboard: feeds live behind a drawer, the entry list and the reading screen take turns, and every action that desktop reaches through hover or a keystroke is reachable by touch.

## Requirements

### Requirement: The application runs as an Android app

The application SHALL be installable and launchable on Android devices and SHALL present the same reader frontend as the desktop build, storing its library in the device's application data directory. The library SHALL persist across application restarts and SHALL be independent of any other installation of the application.

#### Scenario: Launching the app on a device

- **WHEN** the installed application is started on an Android device
- **THEN** the reader frontend loads with the library stored on that device and no blank screen or resource-load error appears

#### Scenario: Data survives a restart

- **WHEN** the reader adds a feed, closes the application, and starts it again
- **THEN** the feed and its entries are still present

#### Scenario: A second installation has its own library

- **WHEN** the application is installed on a device while another installation already holds subscriptions
- **THEN** the new installation starts with its own empty library and the two do not share data

### Requirement: Wide viewports keep the three-column layout

When the viewport is wide enough to hold the sidebar, the entry list, and the reading pane side by side, the application SHALL render them as the three simultaneous columns it renders on desktop, with the same content and ordering. Narrow-viewport behavior SHALL NOT alter the wide layout, and the primary pointer's coarseness SHALL NOT change how many columns the wide layout shows.

#### Scenario: A wide window on desktop

- **WHEN** the application runs in a window wide enough for three columns
- **THEN** the sidebar, entry list, and reading pane are visible at the same time as before this change

#### Scenario: A wide viewport on a tablet

- **WHEN** the application runs on an Android device whose width holds three columns
- **THEN** the same three-column layout is presented

### Requirement: Narrow viewports show one pane at a time

When the viewport is too narrow for three columns, the application SHALL present exactly one pane at a time: the entry list by default, the reading pane once an entry is opened, and the sidebar only as an overlay. The entry list SHALL remain usable at phone widths, with each row still showing its cover, title, excerpt, feed label, and time according to the existing row rules.

#### Scenario: Opening the app on a phone

- **WHEN** the application is launched on a phone-sized viewport
- **THEN** the entry list for the current selection is shown, without the sidebar or reading pane beside it

#### Scenario: No horizontally clipped content

- **WHEN** a narrow viewport displays the entry list or the reading pane
- **THEN** the pane uses the full viewport width and no content requires horizontal scrolling

### Requirement: The entry list's control row holds one line

The entry list's controls SHALL occupy a single line: as the header at the top of
the list on a wide layout, and as the bar at the foot of the list on a narrow one.
They SHALL fit at the narrowest width each layout supports — 320 CSS pixels of
viewport width on a narrow layout, and the entry list column of a window at the
desktop shell's minimum width — without wrapping onto a second line and without
any control's own label wrapping inside it. The row SHALL carry the control that
opens the drawer on a narrow layout, the unread filter, the Starred toggle, and
sync; the batch mark action where the current list offers one; and the refresh
control on the layout that offers it. Every control in the row SHALL keep the
touch-target minimum wherever that minimum applies.

#### Scenario: A narrow viewport at 320 pixels

- **WHEN** the application runs at 320 CSS pixels of viewport width on a touch layout
- **THEN** the entry list's bottom bar shows every control it offers on one line, and the bar is one row of touch-sized controls plus its padding

#### Scenario: The entry list column in the smallest window

- **WHEN** the application runs in a window at the desktop shell's minimum width
- **THEN** the entry list's header shows its controls on one line, with no control's label wrapped inside it

#### Scenario: Compaction does not shrink the targets

- **WHEN** a touch layout renders the compacted control row on either layout
- **THEN** each control in it presents a target of at least 44 by 44 CSS pixels

#### Scenario: A list with no batch action still fits

- **WHEN** the Starred view is shown, where no batch mark action is offered
- **THEN** the remaining controls still hold one line and nothing reflows when the view changes

### Requirement: The sidebar is an overlay drawer on narrow viewports

On a narrow viewport the sidebar SHALL be reachable from a control that is always visible in the entry list's bottom bar, SHALL open over the list with a dimmed backdrop, and SHALL close on backdrop tap, on selection of a feed, folder, or global view, or on the existing sidebar toggle. Choosing a selection SHALL leave the reader on the entry list for that selection.

#### Scenario: Opening the drawer

- **WHEN** the reader activates the navigation control on a narrow viewport
- **THEN** the sidebar appears over the entry list with a backdrop behind it

#### Scenario: Selecting a feed closes the drawer

- **WHEN** the drawer is open and the reader activates a folder or feed row
- **THEN** the drawer closes and the entry list shows that selection's entries

#### Scenario: Dismissing the drawer without selecting

- **WHEN** the drawer is open and the reader taps the backdrop
- **THEN** the drawer closes and the current selection is unchanged

### Requirement: The reading screen is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and whenever the entry list becomes visible again while an entry is open — the reader returning from the reading screen by any of the routes the platform offers, or the viewport widening back to the three-column layout — the list SHALL show the entry that is open as the selected row and bring it into view if it is outside the visible rows. When the row is already within the visible rows, the list's own scroll position SHALL be left as it was. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL show a fixed header of its own: the entry's title SHALL open that header as the link to the original article, and the feed title and publication time, the action-menu control, and the return control or unread figure SHALL sit with it; the entry's star SHALL sit in the floating control at the foot of the reading screen instead. The header SHALL stay in place while the article scrolls beneath it. It SHALL NOT place its actions in a further row of text-labelled buttons.

#### Scenario: Opening an entry

- **WHEN** the reader taps an entry row on a narrow viewport
- **THEN** the reading screen for that entry fills the viewport and the entry is marked read

#### Scenario: Returning to the list

- **WHEN** the reader leaves the reading screen by any of the routes the platform offers
- **THEN** the entry list reappears with the entry that was open as its selected row, visible within the list

#### Scenario: Returning after reading several entries

- **WHEN** the reader opens an entry, swipes through several further entries, and then leaves the reading screen
- **THEN** the entry list is shown with the entry last read as its selected row and visible within the list

#### Scenario: Returning through the platform's back action

- **WHEN** the reader opens an entry, swipes to a further entry, and leaves the reading screen with the platform's back action or back gesture — the only route a platform that provides one offers
- **THEN** the entry list reappears with the entry last read as its selected row, visible within the list

#### Scenario: Crossing back to the wide layout

- **WHEN** the reader has an entry open on a narrow viewport and the viewport widens to the three-column layout
- **THEN** the entry list is shown with the open entry as its selected row and visible within the list

#### Scenario: The reading screen has its own actions

- **WHEN** the reading screen is shown
- **THEN** it offers the entry's star through the floating control at the foot of the screen, the rest of its actions through the header's menu control, and the link to the original article through the entry's title in the header, and it offers a control that returns to the list only where the platform provides no back action of its own

#### Scenario: The actions do not cost a row

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its chrome is the fixed header — the title on the first line, the feed with the publication time, the menu control, and the return control or unread figure on the second — plus the floating star control over the article's foot, no action is placed in a further row of text-labelled buttons, and the article fills the space between them

#### Scenario: The title stays with the header

- **WHEN** the reader scrolls the open article on a narrow viewport
- **THEN** the header and the title it holds stay in place above the article while the article scrolls, and the title does not leave the screen

#### Scenario: Every action is still reachable

- **WHEN** the reader is inside an article on a touch device and wants to star it, mark it read or unread, move to another entry, or open the original article
- **THEN** all of them remain available on the reading screen, each with a target of at least 44 by 44 CSS pixels

### Requirement: The reading screen's star sits at the foot of the screen

On a narrow viewport the reading screen SHALL offer the entry's star as a persistent control drawn over the foot of the article rather than in the header. It SHALL show the entry's current star state, SHALL toggle that star when activated without scrolling or navigating the article, SHALL present a target of at least 44 by 44 CSS pixels on a touch layout, and SHALL stay legible over the article's content. Holding it SHALL open the reading screen's action menu and SHALL NOT change the star. It SHALL be drawn only on a narrow viewport, where the header holds no star, and SHALL NOT appear on a wide layout. It SHALL sit clear of the system's navigation gesture area and of any report the application shows at the foot of the screen.

#### Scenario: Starring from the foot of the article

- **WHEN** the reader activates the floating star control on a narrow reading screen
- **THEN** the open entry becomes starred, the control shows the starred state, and the article neither scrolls nor navigates

#### Scenario: Unstarring the same way

- **WHEN** the reader activates the floating star control while the open entry is starred
- **THEN** the entry is no longer starred and the control shows the unstarred state

#### Scenario: Holding the control opens the menu without starring

- **WHEN** the reader holds the floating star control past the hold threshold
- **THEN** the reading screen's action menu opens, the entry's star is unchanged, and releasing the press afterwards changes nothing

#### Scenario: The header keeps a visible route to the same menu

- **WHEN** the reader wants the reading screen's actions without holding any control
- **THEN** the action-menu control in the header opens the same menu

#### Scenario: A report at the foot does not cover the control

- **WHEN** a refresh or sync report is shown at the foot of the screen while the reading screen is open
- **THEN** the floating star control remains visible and tappable, with the report stacked below it rather than over it

#### Scenario: The wide layout keeps its star in the header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** no floating star control is drawn, and the header's star toggles the entry as it does today

#### Scenario: Clear of the system's gesture area

- **WHEN** the reading screen is shown on a device with a gesture navigation area
- **THEN** the floating star control sits above that area and is tappable there

### Requirement: The reading pane's actions live in one menu

On every layout, the reading pane SHALL show the entry's star as an icon control
of its own — in the header on a wide layout, in the floating control at the foot
of the reading screen on a narrow one — and SHALL offer its remaining actions
through a single control that opens the application's action menu. The menu
SHALL carry the full-text fetch action where the entry has an `http` or `https`
link, the entry's read toggle, the previous and next entry, an action that
returns the article to its beginning, and — where the platform offers a sharing
interface — the entry's two share actions. Actions that cannot be performed at
the moment, such as moving past either end of the list and the full-text fetch
while a fetch is in flight, SHALL be present but unavailable rather than
silently missing.

On a narrow viewport the read toggle and the previous/next steps SHALL NOT also
be drawn inline: the menu is where they are. On a wide viewport they MAY remain
inline as shortcuts, and the menu SHALL offer the same items regardless. The
menu SHALL be reachable on every layout from its control in the header, which
requires no gesture, and on a narrow viewport also from the floating star
control when it is held; both routes SHALL open the same menu with the same
items.

The control that opens the menu SHALL carry an accessible name, SHALL present a
target of at least 44 by 44 CSS pixels on a touch layout, and every item in the
menu SHALL present the same minimum. Opening the menu SHALL change nothing about
the entry; dismissing it SHALL change nothing either.

#### Scenario: The star stays inline

- **WHEN** the reading screen is shown
- **THEN** the entry's star is a control of its own — in the header on a wide
  layout, in the floating control at the foot of the reading screen on a narrow
  one — and not an item in the menu

#### Scenario: The menu holds the rest

- **WHEN** the reader opens the action-menu control on an entry with an article
  link
- **THEN** the menu offers the full-text fetch action, the entry's read toggle,
  the previous entry, the next entry, the action that returns the article to its
  beginning, and the share actions where the platform can share

#### Scenario: An entry without an article link

- **WHEN** the reader opens the action-menu control on an entry with no `http` or
  `https` link
- **THEN** the menu offers no full-text fetch action and still offers the other
  items

#### Scenario: A full-text fetch is in flight

- **WHEN** the reader opens the action-menu control while a full-text fetch is
  running
- **THEN** the full-text fetch action is present but unavailable and says a
  fetch is in progress

#### Scenario: The ends of the list

- **WHEN** the open entry is the first or last of the list and the menu is
  opened
- **THEN** the action for the missing direction is shown as unavailable, and
  choosing it does nothing

#### Scenario: Returning to the beginning of the article

- **WHEN** the reader has scrolled into an article and chooses the action that
  returns to its beginning
- **THEN** the article is scrolled back to its first element, and the entry, its
  star, and its read state are unchanged

#### Scenario: A narrow header keeps two lines

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its chrome stays at most two lines — the title on the header's first
  line, and the feed with the publication time beside the menu control and the
  return control or unread figure on the second — with the star in the floating
  control over the article's foot

#### Scenario: A wide layout keeps its shortcuts

- **WHEN** the reading pane is shown beside the other columns
- **THEN** the read toggle and the previous/next steps are still drawn inline,
  and the menu control opens a menu with the same items

#### Scenario: The menu's items meet the touch minimum

- **WHEN** a touch layout shows the action menu
- **THEN** each item and the control that opened it present a target of at least
  44 by 44 CSS pixels

#### Scenario: Dismissing the menu

- **WHEN** the reader dismisses the action menu without choosing an item
- **THEN** the entry is unchanged and the reading screen still shows it

### Requirement: The return control follows the platform's back action

On a narrow viewport, the reading screen SHALL show a visible control that returns to the entry list only where the platform provides no back action the reader can perform. Where the platform does provide one — an Android back button or back gesture, which the application already unwinds — the reading screen SHALL NOT duplicate it with its own control.

#### Scenario: No duplicate control on Android

- **WHEN** the reading screen is shown on a device whose platform provides a back action
- **THEN** the reading screen shows no control that returns to the entry list, and the platform's back action returns to the list as before

#### Scenario: A platform without a back action keeps the control

- **WHEN** the reading screen is shown on a narrow viewport whose platform provides no back action
- **THEN** the reading screen shows the control that returns to the entry list, and activating it returns to the list

### Requirement: The reading screen reports the selection's remaining unread entries

On a narrow viewport, the reading screen SHALL show how many entries of the current selection are still unread, occupying the position the return control occupies where that control is shown. The figure SHALL describe the selection whose list the screen was opened from — a single feed, a folder including its feeds, or the whole library under the "All entries" view — and SHALL NOT report only the rows the list has loaded. The figure SHALL include a visible unit rather than being a bare number, SHALL decrease when an entry becomes read while the screen is open, and SHALL increase when an entry is marked unread. It SHALL be informational: it SHALL NOT be a control, SHALL NOT be focusable, and activating it SHALL change nothing.

#### Scenario: Opening the first unread entry of a feed

- **WHEN** the reader opens an entry from a feed with 12 unread entries
- **THEN** the reading screen shows "12 unread" and, because opening marks the entry read, then shows "11 unread"

#### Scenario: A folder figure covers its feeds

- **WHEN** the reader opens an entry from a folder holding two feeds with 3 and 4 unread entries
- **THEN** the reading screen reports 7 unread

#### Scenario: The figure follows the reader

- **WHEN** the reader swipes to further unread entries, or marks the open entry unread
- **THEN** the figure decreases or increases to match the selection's unread entries

#### Scenario: Nothing unread remains

- **WHEN** every entry of the current selection is read
- **THEN** the reading screen shows no unread figure, neither a zero nor an empty badge

#### Scenario: Starred shelf has no unread figure

- **WHEN** the reading screen is shown for an entry opened from the Starred selection
- **THEN** no unread figure is shown

#### Scenario: The figure is not a control

- **WHEN** the reader taps or activates the unread figure
- **THEN** the screen does not navigate, mark anything read, or otherwise change state

### Requirement: Back navigation unwinds the narrow layout

On a narrow viewport, the system back action SHALL close the reading screen when it is open, otherwise close the drawer when it is open, and otherwise leave the application. The same unwinding SHALL apply to an open dialog or overlay, which SHALL close first — including the open media gallery, the reading screen's action menu and an entry row's long-press menu, which SHALL close before the reading screen or the list beneath them.

#### Scenario: Back from the reading screen

- **WHEN** the reading screen is open and the reader performs the system back action
- **THEN** the reading screen closes and the entry list is shown

#### Scenario: Back from the drawer

- **WHEN** the entry list is shown with the drawer open and the reader performs the system back action
- **THEN** the drawer closes and the entry list remains

#### Scenario: Back from an open dialog

- **WHEN** a dialog is open on a narrow viewport and the reader performs the system back action
- **THEN** the dialog closes and the underlying view is unchanged

#### Scenario: Back from the reading screen's action menu

- **WHEN** the reading screen's action menu is open and the reader performs the system back action
- **THEN** the menu closes, the reading screen remains open on the same entry, and a further back action closes the reading screen

#### Scenario: Back from the media gallery

- **WHEN** the media gallery is open over the reading screen and the reader performs the system back action
- **THEN** the gallery closes, the reading screen remains open on the same entry as it was, and a further back action closes the reading screen

#### Scenario: Back at the top level

- **WHEN** the entry list is shown with no drawer, screen, or dialog open and the reader performs the system back action
- **THEN** the application leaves, as the platform expects

### Requirement: Every desktop action is reachable by touch

On a touch layout, every action available on desktop SHALL be reachable without a hover state and without relying on a tooltip, through a gesture, a long-press menu, or a visible control. Row-level actions that desktop reveals on hover — including starring an entry and marking the entries above it read — SHALL be reachable by gesture and by the row's long-press menu, and no action SHALL be available only while a pointer rests on a row.

#### Scenario: Marking entries above read by touch

- **WHEN** a touch layout shows a row with unread entries above it
- **THEN** the action that marks those entries read is reachable by dragging the row rightward and through the row's long-press menu

#### Scenario: Starring by touch

- **WHEN** the reader drags an entry row leftward past the commit threshold, or chooses the star toggle from the row's long-press menu
- **THEN** the entry's starred state toggles without opening the entry

#### Scenario: No tooltip-only labels

- **WHEN** a control's purpose is conveyed on desktop only by a tooltip
- **THEN** the same control conveys its purpose through visible text or an accessible name on a touch layout

#### Scenario: Hover styling does not stick

- **WHEN** a row is tapped on a touch device and the pointer moves away
- **THEN** the row does not retain the hover appearance

### Requirement: Touch targets are large enough to hit

On a touch layout, every interactive control in the entry list, reading screen, sidebar, dialogs, and the row long-press menu SHALL present a touch target of at least 44 by 44 CSS pixels, and each entry row SHALL remain at least 44 CSS pixels tall, without shrinking the visible row content below its existing layout rules.

#### Scenario: Row controls meet the minimum

- **WHEN** a touch layout renders the entry list's controls and the reading screen's controls — in the header on a wide layout, and on a narrow one in the header and in the floating star control
- **THEN** each control's tappable area is at least 44 by 44 CSS pixels

#### Scenario: The row's own targets meet the minimum

- **WHEN** a touch layout renders an entry row
- **THEN** the row is at least 44 CSS pixels tall and every item in its long-press menu is at least 44 by 44 CSS pixels

#### Scenario: Rows keep their proportions

- **WHEN** touch targets are enlarged on a touch layout
- **THEN** entry rows still show cover, title, excerpt, feed label, and time without the meta line overlapping adjacent rows

### Requirement: Dialogs fit and dismiss on narrow viewports

On a narrow viewport, the settings, feed-edit, folder, and confirmation dialogs SHALL fit within the viewport, SHALL scroll internally when their content exceeds the available height, and SHALL be dismissible through their close control and through the system back action. Confirmation requests that use prompts SHALL be usable without a physical keyboard.

#### Scenario: Opening settings on a phone

- **WHEN** the reader opens the settings dialog on a phone-sized viewport
- **THEN** the dialog fits within the viewport, its actions are reachable, and no control is clipped

#### Scenario: A tall dialog scrolls

- **WHEN** a dialog's content is taller than the viewport
- **THEN** the dialog's content scrolls inside the dialog and the underlying view does not scroll

#### Scenario: Confirming from touch

- **WHEN** the reader removes a feed and a confirmation is required
- **THEN** the confirmation offers tap-able accept and cancel choices and respects the system back action

### Requirement: Content respects system insets

On Android, the narrow layout SHALL keep its topmost and bottommost content clear of the status bar, the navigation gesture area, and the on-screen keyboard, so that the entry list's first rows, the reading screen's header and title, the entry list's bottom bar, the reading screen's floating star control, and focused inputs are not obscured.

#### Scenario: Header below the status bar

- **WHEN** the application is shown on a device with a status bar
- **THEN** the narrow layout's topmost content — the entry list's first row and the reading screen's title in its header — is fully visible below it

#### Scenario: Bottom bars clear of the navigation area

- **WHEN** the application is shown on a device with a gesture navigation area
- **THEN** the entry list's bottom bar and the reading screen's floating star control are fully visible, and every control in them is tappable above that area

#### Scenario: Inputs stay visible while typing

- **WHEN** the reader focuses the add-feed field and the on-screen keyboard appears
- **THEN** the field and the action that submits it remain visible above the keyboard

### Requirement: Refreshing is available on resume

On a narrow viewport the application SHALL keep the existing manual refresh actions reachable, and a refresh activated that way SHALL NOT block interaction while it runs. Returning to the foreground SHALL NOT start a refresh of its own: the feeds of the current selection are fetched by the reader's own action, or by the automatic check one timer period later, whichever comes first. A refresh that fails SHALL be reported as it is everywhere else, leaving the list usable.

While the application is not in the foreground it SHALL schedule no fetch of its own.

#### Scenario: Returning to the app refreshes

- **WHEN** the application is brought back to the foreground after being in the background
- **THEN** nothing is fetched at the moment of returning, and a feed whose minimum interval has passed is fetched by the automatic check that follows, when automatic updating is on

#### Scenario: Manual refreshes stay reachable

- **WHEN** the reader is on a narrow viewport
- **THEN** the manual refresh actions are reachable and refresh the current selection without blocking the list

#### Scenario: A failed refresh is reported without blocking

- **WHEN** a refresh fails for one or more feeds
- **THEN** the failure is reported as the existing refresh reporting does and the list remains usable

#### Scenario: No background work while stopped

- **WHEN** the application is not in the foreground
- **THEN** it schedules no fetch of its own and performs no reading-loop work

### Requirement: Touch affordances follow the primary pointer, not the width

The application SHALL apply its touch affordances — row gestures, the row long-press menu, touch-sized targets, and the absence of hover-revealed controls — whenever the viewport is too narrow for three columns or the primary pointer is coarse. The choice between one pane and three columns SHALL continue to follow the viewport's width and SHALL NOT change because the primary pointer is coarse.

#### Scenario: A landscape phone

- **WHEN** the application runs on a device whose primary pointer is coarse and whose wide but short viewport is too narrow to hold three usable columns
- **THEN** the reader gets the one-pane layout with the touch affordances

#### Scenario: A tablet in landscape

- **WHEN** the application runs on a coarse-pointer device whose viewport holds three columns
- **THEN** the three columns are shown, and the rows within the entry list offer the touch affordances rather than hover-revealed controls

#### Scenario: A desktop window

- **WHEN** the application runs in a desktop window with a fine pointer
- **THEN** rows keep their hover-revealed controls and no row gesture acts on them
