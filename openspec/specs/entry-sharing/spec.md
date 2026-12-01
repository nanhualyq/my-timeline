# entry-sharing Specification

## Purpose

Lets a reader hand the entry they are reading to another application through the platform's own sharing interface, as either just its link or the article's text alone.

## Requirements

### Requirement: The reading screen shares the open entry

Where the platform offers a sharing interface, the reading screen SHALL offer exactly two share actions for the entry it shows: sharing the entry's link, and sharing the entry's article text. Activating either SHALL hand the content to the platform's own sharing interface, with the entry's title as its subject, and SHALL NOT require any request to a server. Where the platform offers no sharing interface, neither action SHALL be offered and no other control SHALL stand in for them.

Sharing SHALL be side-effect free: the entry's read state, starred state, position in the list, and the entry shown on the reading screen SHALL be unchanged afterwards, whether the reader completes the share or dismisses the platform's interface without picking a target.

#### Scenario: Sharing an entry's link

- **WHEN** the reader chooses the share-link action on the reading screen of an entry that has a link, on a platform that offers a sharing interface
- **THEN** the platform's sharing interface opens with the entry's URL as the content to share and the entry's title as its subject

#### Scenario: Sharing an entry's article text

- **WHEN** the reader chooses the share-article-text action on the reading screen of an entry that has readable text and a link
- **THEN** the platform's sharing interface opens with the entry's title and the article's text as the content to share, and the entry's URL is not part of it

#### Scenario: Dismissing the platform's interface

- **WHEN** the reader dismisses the platform's sharing interface without choosing a target
- **THEN** the reading screen still shows the same entry, and the entry's read and starred states are what they were before

#### Scenario: Sharing does not change the entry

- **WHEN** the reader shares an entry that is unread
- **THEN** the entry is still unread, and sharing has changed nothing but what the platform's interface was handed

#### Scenario: A platform with no sharing interface

- **WHEN** the reading screen is shown on a platform that offers no sharing interface
- **THEN** neither share action is offered, and the reading screen's menu holds no control that claims to share

### Requirement: The two share payloads say exactly what they carry

The link payload SHALL be the entry's URL alone, with the entry's title as the subject and no article text. The article-text payload SHALL be the entry's title first, then the article's text as the reader sees it on the reading screen, and SHALL NOT carry the entry's URL — the link share is the action that carries it, and a URL appended to the article's text is a duplicate of that action that most targets render again as a link preview.

The article's text SHALL be the text that is rendered on the reading screen, with the boundaries between paragraphs, headings, list items, table rows, and quoted or preformatted blocks preserved as line breaks, and with the text of content the screen does not render — scripts, stylesheets, and hidden elements — absent. Images SHALL contribute no text.

An entry that has no link SHALL NOT be offered the link action. An entry whose article renders no text SHALL still offer the article-text action, whose payload then carries the entry's title and nothing else, rather than an empty message or a URL only the link share should carry.

#### Scenario: The link payload

- **WHEN** the reader shares an entry's link
- **THEN** the shared content is the URL and nothing else, and the subject is the entry's title

#### Scenario: The article-text payload's order

- **WHEN** the reader shares an entry's article text
- **THEN** the shared content begins with the entry's title, continues with the article's text, and contains no URL of the entry

#### Scenario: Block boundaries survive

- **WHEN** the article renders several paragraphs, a list, and a quoted block
- **THEN** the shared text keeps them apart as separate lines rather than running them together

#### Scenario: Hidden markup contributes nothing

- **WHEN** the article's stored markup contains a script, a stylesheet, or an element the screen hides
- **THEN** none of their text appears in the shared content

#### Scenario: An entry without a link

- **WHEN** the reading screen shows an entry that has no link
- **THEN** the share-link action is not offered, and the article-text action still shares the title and text

#### Scenario: An entry whose article renders no text

- **WHEN** the reading screen shows an entry whose article renders no readable text
- **THEN** sharing its article text produces the entry's title alone, never an empty message and never the entry's URL
