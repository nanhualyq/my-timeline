## MODIFIED Requirements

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
