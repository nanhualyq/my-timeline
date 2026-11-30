# custom-sources Specification

## Purpose

Lets the reader subscribe to sources that have no usable feed — or whose publisher-supplied identity fields cannot be trusted — by collecting them in code, as subscriptions that refresh, sync, and read like any other.

## Requirements

### Requirement: A source can be subscribed to by a custom-source URL

The system SHALL accept a URL of the form `timeline://<source>/<path>` in the same input that adds a feed, and SHALL create a subscription for it when a source built into this build claims that URL. Once created, such a subscription SHALL appear in the sidebar, be movable between folders, carry a minimum interval, be fetched by every existing refresh trigger, and take part in the sync document under the same rules as a feed subscription.

#### Scenario: Adding a custom source

- **WHEN** the reader submits `timeline://bbc/zhongwen/trad` and this build provides that source
- **THEN** a subscription appears in the sidebar carrying the entries the source collected, and no error is reported

#### Scenario: A custom source is refreshed like a feed

- **WHEN** a refresh trigger covers a custom-source subscription
- **THEN** the source is collected, its new entries are stored, and the refresh summary reports it the same way it reports a feed

#### Scenario: A custom source carries shared state

- **WHEN** an installation holding a custom-source subscription syncs with another installation holding the same source
- **THEN** the subscription, its folder, and its minimum interval are merged, and read and star marks pair by the same rules as a feed's

#### Scenario: A custom source is editable like a feed

- **WHEN** the reader opens the edit dialog of a custom-source subscription
- **THEN** it offers the same folder, custom title, and interval controls as for a feed, and shows the subscription's URL

### Requirement: The URL alone identifies the subscription

A custom-source URL SHALL carry no query string and no fragment; the system SHALL reject input that has either, with a message stating that a custom source takes no parameters and that a variant of a source is expressed as a path. The system SHALL store the claimed source's canonical form of the URL rather than the text the reader typed, so that two spellings of one source are one subscription rather than two.

#### Scenario: Parameters are refused rather than dropped

- **WHEN** the reader submits `timeline://bbc/zhongwen/trad?limit=10`
- **THEN** no subscription is created and the error states that a custom source takes no parameters

#### Scenario: One source written two ways stays one subscription

- **WHEN** the reader subscribes to a source and later submits the same source written with different letter case
- **THEN** the existing subscription is selected and fetched, and no second subscription is created

### Requirement: An unknown source is refused, and an uncollectable subscription fails visibly

The system SHALL refuse to add a custom-source URL whose source or path this build does not provide, and the error SHALL name the sources this build provides. A subscription naming a source this build does not provide — for instance one created by a newer build and received through sync — SHALL stay in the library, SHALL fail its refresh with a message saying the source is unknown to this build, SHALL NOT be reported as a network failure, and SHALL NOT be removed. One such subscription SHALL NOT prevent other subscriptions in the same run from being fetched.

#### Scenario: Unknown source at add time

- **WHEN** the reader submits `timeline://example/news` and no source of that name exists in this build
- **THEN** no subscription is created and the error names the sources this build provides

#### Scenario: Unknown path at add time

- **WHEN** the reader submits a URL whose source exists but whose path that source does not offer
- **THEN** no subscription is created and the error names the paths that source offers

#### Scenario: A synced subscription this build cannot collect

- **WHEN** a refresh covers a subscription whose source is unknown to this build alongside subscriptions it does collect
- **THEN** the refresh panel reports the unknown source as such, the other subscriptions are fetched, and the uncollectable subscription remains in the library

### Requirement: A source decides what identifies its entries

Each built-in source SHALL derive the identity of the entries it collects and SHALL keep that identity stable across collections, so that collecting an unchanged source again adds no entries and leaves stored read and star state untouched. Two entries the source considers the same article SHALL NOT both be stored by one collection.

#### Scenario: Collecting again adds nothing

- **WHEN** a source that has already been collected returns the same articles in a later collection
- **THEN** no entries are added and the read and star state of the stored entries is unchanged

#### Scenario: One collection stores one row per article

- **WHEN** one collection reports the same article more than once
- **THEN** the article is stored once and appears once in the entry list

### Requirement: BBC Chinese is provided as a built-in source

The system SHALL provide the sources `timeline://bbc/zhongwen/simp` and `timeline://bbc/zhongwen/trad`, collecting BBC Chinese's current articles with their titles, article links, and publication times. The identity of an entry from these sources SHALL be the article's own address, independent of any positional marker the publisher attaches to an entry, so that the same article collected at different times remains the same stored entry.

#### Scenario: A shifting publisher marker does not create a second entry

- **WHEN** the same article is collected at two different times with different positional markers attached by the publisher
- **THEN** the article occupies one row, and the read or star state recorded for it survives the second collection

#### Scenario: An article's address survives tracking parameters

- **WHEN** the publisher's entry carries tracking parameters on its article link, and those parameters change or disappear on a later collection
- **THEN** the article is still recognized as the same entry
