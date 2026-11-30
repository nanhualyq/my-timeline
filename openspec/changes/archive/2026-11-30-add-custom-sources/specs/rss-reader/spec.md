## MODIFIED Requirements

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
