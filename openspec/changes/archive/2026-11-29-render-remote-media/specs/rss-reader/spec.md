## MODIFIED Requirements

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

## ADDED Requirements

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
