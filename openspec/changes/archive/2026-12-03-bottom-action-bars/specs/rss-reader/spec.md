## MODIFIED Requirements

### Requirement: The reading pane header is a compact single block

The reading pane's header SHALL present its contents as one block rather than as a meta column beside a row of action buttons: the entry's title as the link above, a single muted line carrying the feed's title and the entry's publication time, and the star and read toggles aligned with the end of that block. On a wide layout the title SHALL take the header's first line with the controls beside it, and the header SHALL remain fixed above the article — scrolling the article SHALL NOT move or hide it. On a narrow viewport the reading screen SHALL have no fixed header: the title SHALL open the scrolling article, the muted line SHALL sit with the star and read toggles in a bar fixed at the foot of the screen, and scrolling the article SHALL leave that bar in place while the title scrolls with the text. On a narrow viewport the return control or unread figure SHALL occupy that same foot bar; on a wide touch layout the previous/next steps SHALL stay in the header. No control on any layout SHALL carry a visible text label as its only content.

#### Scenario: Wide layout header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** the title and the two icon toggles share the header's first line, the feed title and publication time sit on the muted line below, and no control in the header is labelled only by text

#### Scenario: Narrow layout header

- **WHEN** the reading screen is displayed on a narrow viewport
- **THEN** there is no fixed header above the article: the title opens the scrolling content, and the muted meta line, the icon toggles, and the return control or unread figure sit in a bar fixed at the foot of the screen

#### Scenario: A long title

- **WHEN** the open entry's title is longer than the width available
- **THEN** the title wraps within its own block — beside the icon toggles on a wide layout without pushing them out of the header or out of reach, and without disturbing the foot bar on a narrow layout

#### Scenario: Scrolling the article

- **WHEN** the reader scrolls the open article
- **THEN** on a wide layout the header, its title link, and its controls stay in place above the article, and on a narrow layout the title scrolls with the article while the foot bar stays fixed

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
