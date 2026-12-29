# library-search Specification

## Purpose
Lets the reader find a subscription by its title or address and an article by words in its title or summary, across the whole local library rather than by scrolling a date-ordered list.

## Requirements

### Requirement: Search covers feeds and entries across the whole library

While a non-empty query is active, the system SHALL search every subscription and every stored entry in the library, regardless of which feed, folder or Starred selection was showing when the query was entered.

For a feed, the searched fields SHALL be its display title (the reader's custom title when one is set, otherwise the feed's own title), the feed's own unlisted title when a custom title is set, the feed's URL, and its site URL. For an entry, the searched fields SHALL be its title, its translated title while translation is displayed, its stored plain-text excerpt, and its translated excerpt under the same rule.

The system SHALL NOT match on an entry's HTML body or on an entry's link. No stored row SHALL be modified by a search.

#### Scenario: A subscription found by its address

- **WHEN** the reader searches for part of a subscription's feed URL
- **THEN** that subscription is offered among the matches

#### Scenario: A subscription found by a title the reader replaced

- **WHEN** a subscription carries a custom display title and the reader searches for part of its original title or for its site address
- **THEN** that subscription is offered among the matches

#### Scenario: An article found by a word in its title

- **WHEN** the reader searches for a word that occurs in an article's title and nowhere else
- **THEN** that article appears among the matching entry rows

#### Scenario: An article found by a word in its excerpt

- **WHEN** the reader searches for a word that occurs in an article's stored excerpt but not in its title
- **THEN** that article appears among the matching entry rows

#### Scenario: A word that occurs only in the article body does not match

- **WHEN** the reader searches for a word that occurs only in an article's HTML body, beyond the stored excerpt
- **THEN** that article is not among the matching entry rows

#### Scenario: An entry link is not searched

- **WHEN** the reader searches for a string that occurs only in an entry's link
- **THEN** that entry is not among the matching entry rows

#### Scenario: Translated text follows the display rule

- **WHEN** translation is displayed and the reader searches for a word of an article's translated title
- **THEN** that article matches; and while translation is off the same query does not match it through the translated text

### Requirement: Query terms are matched as literal, case-insensitive substrings

The system SHALL split the query on whitespace into terms and ignore empty terms. A row SHALL match when every term occurs as a substring of at least one of that row's searched fields, and SHALL NOT match when any term occurs in none of them. Substring matching SHALL be case-insensitive for ASCII letters and SHALL treat non-ASCII characters without case folding, so CJK text matches without word segmentation. The characters `%` and `_` SHALL be matched literally rather than as wildcards.

A query that is empty or consists only of whitespace SHALL NOT be a search: the list keeps showing what the current selection shows.

#### Scenario: Terms spread across fields

- **WHEN** the reader searches for two terms, one occurring only in an article's title and the other only in its excerpt
- **THEN** that article appears among the matching entry rows

#### Scenario: One term missing

- **WHEN** the reader searches for two terms and no row contains both
- **THEN** no entry row matches

#### Scenario: CJK text matches as a plain substring

- **WHEN** the reader searches for a two-character Chinese word occurring inside an article's title
- **THEN** that article appears among the matching entry rows

#### Scenario: Case does not matter for ASCII letters

- **WHEN** the reader searches for a word in lowercase and an article's title contains it in uppercase
- **THEN** that article matches

#### Scenario: Wildcard characters are literal

- **WHEN** the reader searches for `100%` or `a_b`
- **THEN** only rows containing those literal strings match, and a lone `%` does not match every row

#### Scenario: Clearing the field is not a search

- **WHEN** the query field holds only whitespace
- **THEN** the list shows the current selection's entries and no search matches are listed

### Requirement: Feed matches are offered above the entry rows

While a search is active, the system SHALL list the subscriptions matching the query above the matching entry rows, each showing the subscription's display title and address. Choosing one SHALL end the search, clear the query, and select that subscription's list. When no subscription matches, no subscription section SHALL be shown. The feed matches SHALL be reachable and activatable without a pointer.

#### Scenario: A matching subscription is listed and opens its feed

- **WHEN** a subscription matches the query and the reader chooses it
- **THEN** the query is cleared, the search ends, and the list shows that subscription's entries

#### Scenario: No subscription matches

- **WHEN** no subscription matches the query
- **THEN** only the matching entry rows are shown, with no subscription section

### Requirement: Search results behave as an ordinary entry list

Matching entry rows SHALL be presented as ordinary entry rows — with their feed label, icon, publication time, read state, star state and row menu — ordered newest first in the same order the list always uses, and loaded in the same bounded batches with the same progress total. Opening a matching row SHALL show it in the reading pane as usual, and the row's read, star and feed actions SHALL keep working. A refresh that stores new entries SHALL leave the loaded rows in place as it does for any other list.

A search SHALL cover read and unread entries alike and SHALL NOT be restricted by the list's unread filter; the filter toggle SHALL NOT be offered while a search is active.

#### Scenario: Read entries are found

- **WHEN** the reader searches for a word occurring only in an article that has already been read
- **THEN** that article appears among the matching entry rows

#### Scenario: A long result set loads in batches

- **WHEN** more entries match the query than one batch holds
- **THEN** the first batch is shown, further batches load as the reader scrolls, and the progress total states how many entries match

#### Scenario: Opening and marking a match

- **WHEN** the reader opens a matching row and then marks it read or stars it
- **THEN** the reading pane shows it and the row's state updates the same way it does in any other list

#### Scenario: The unread filter is not offered during a search

- **WHEN** a search is active
- **THEN** the unread filter toggle is not available and every matching entry is shown regardless of read state

### Requirement: The search can be started from the list and ended to return

The system SHALL offer a search control in the entry list's header that opens a query field, and the query field SHALL stay visible for as long as the search is active on every layout. The results SHALL follow the query as it changes, without a separate submit action. Ending the search — by clearing the query field, by the search control, or by choosing a sidebar selection — SHALL return the list to the selection and unread filter that were in effect before the search began, without a query left over. The search state SHALL NOT persist across an application restart.

#### Scenario: Starting and ending a search

- **WHEN** the reader has a folder's unread entries showing, searches, and then clears the query
- **THEN** the same folder's list under the same unread filter is shown again

#### Scenario: Choosing a feed from the sidebar ends the search

- **WHEN** a search is active and the reader selects a feed or folder in the sidebar
- **THEN** the query is cleared and the selected scope's list is shown

#### Scenario: The search survives the layout it was started in

- **WHEN** the reader starts a search on the one-pane layout and then switches to a two-pane window
- **THEN** the active query and its results are still shown

#### Scenario: A restart does not reopen a search

- **WHEN** the reader quits and reopens the application after searching
- **THEN** the application opens with its default selection and no query

### Requirement: A search with no matches says so

While a search is active and no entry matches the query, the entry list SHALL state that nothing matched the query, naming the query, in place of the rows, and SHALL NOT use the messages for an empty library, an empty scope, a caught-up unread view, or an empty Starred shelf; and SHALL NOT offer a refresh action, because a refresh cannot change what a query matches.

#### Scenario: A query with no hits

- **WHEN** the reader searches for a string that occurs in no feed and no stored entry
- **THEN** the list says nothing matched that query and offers no refresh action

#### Scenario: A feed matches but no entry does

- **WHEN** the query matches a subscription but no stored entry
- **THEN** the subscription is listed, and the entry area says nothing matched the query

#### Scenario: A query clears into results

- **WHEN** the reader edits a query with no matches into one that matches entries
- **THEN** the matching rows are shown and the no-match message is gone
