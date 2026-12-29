# entry-list-empty-state Specification

## Purpose

Says why the entry list holds no rows — which of the several empties the reader is looking at — and offers the one action that would change it, instead of a single line that names only the absence of rows.

## Requirements

### Requirement: The empty list says which emptiness it is

When the entry list holds no rows, the system SHALL state which of these the reader is looking at, in words that name the state rather than the absence of rows: the library holds no subscriptions; the library holds no articles at all; an unread view has nothing left unread; the current scope holds no rows; the Starred view holds no starred entries; or an active search query matched no entries. The search emptiness SHALL name the query and SHALL take precedence over the scope and coverage messages while a search is active on a library that holds subscriptions. It SHALL NOT describe an unread view as having nothing left unread while the library holds no articles at all, and it SHALL NOT show the list's end-of-list marker while the list is empty. The message SHALL be shown where the rows would be, and SHALL NOT be shown while rows are present.

#### Scenario: A library with no subscriptions

- **WHEN** the reader opens an entry list in a library that has no subscriptions
- **THEN** the list says that there are no subscriptions yet

#### Scenario: A subscription that has produced no articles

- **WHEN** the reader opens an unread view whose library holds subscriptions but no articles
- **THEN** the list says that there is nothing yet rather than that everything has been read

#### Scenario: An unread view with nothing left unread

- **WHEN** the reader opens an unread view whose library holds articles and none of them is unread
- **THEN** the list says that everything in the view has been read

#### Scenario: A scope with no rows

- **WHEN** the reader opens a selection or view that holds no matching rows while the library holds articles
- **THEN** the list says that there is nothing here yet

#### Scenario: The Starred view holds nothing

- **WHEN** the reader opens the Starred view and no entry is starred
- **THEN** the list says that nothing has been starred yet

#### Scenario: A search with no matching entries

- **WHEN** a search query is active, the library holds subscriptions, and no entry matches the query
- **THEN** the list says that nothing matched the query and names the query, rather than saying the scope is empty or that the unread view has been read

#### Scenario: Rows are present

- **WHEN** the list holds at least one row
- **THEN** no empty-state message is shown

### Requirement: The empty list offers one action that would change it

The empty list SHALL offer at most one action, and that action SHALL be one that can change the state the message describes: adding a subscription — reaching the place where subscriptions are added — when the library holds none; showing all entries when an unread view whose library holds articles has caught up; checking for new articles otherwise, except while a search is active. It SHALL offer no action where none of those applies, including an active search whose query matched no entry, because a refresh cannot change what a query matches. The action SHALL be offered as a control of its own, SHALL be unavailable while a refresh is running, and SHALL NOT be offered alongside a second action.

#### Scenario: An empty library offers the way to fill it

- **WHEN** the library holds no subscriptions and the reader activates the empty list's action
- **THEN** the place where subscriptions are added opens, and no other action is offered beside it

#### Scenario: A caught-up unread view offers the way out of it

- **WHEN** an unread view whose library holds articles has caught up and the reader activates the empty list's action
- **THEN** the list switches to showing all entries, and checking for new articles is not offered beside it

#### Scenario: An empty scope offers a check

- **WHEN** a selection or view holds no rows while the library holds articles and the reader activates the empty list's action
- **THEN** a refresh of the list's scope starts, and switching the filter is not offered beside it

#### Scenario: The Starred view offers nothing

- **WHEN** the Starred view holds no starred entries
- **THEN** the message is shown with no action, because none of the offered actions would change it

#### Scenario: An empty search offers nothing

- **WHEN** a search query matched no entry
- **THEN** the message is shown with no action, because checking for new articles cannot change what the query matches

#### Scenario: The action waits for a refresh in flight

- **WHEN** a refresh is running while the list is empty
- **THEN** the empty list's action is shown unavailable rather than starting a second refresh
