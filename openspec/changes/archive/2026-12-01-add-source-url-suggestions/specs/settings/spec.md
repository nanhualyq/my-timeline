## ADDED Requirements

### Requirement: The add-feed input suggests the sources this build provides

The add-feed input SHALL offer, as autocomplete candidates, the subscription URLs of the custom sources this build provides, and SHALL continue to accept any text the reader types, so a publisher feed URL and a source URL outside the offered set remain submittable. The candidates SHALL be obtained from the application rather than compiled into the frontend, so that the offers follow the sources the running build actually collects. The input's own hint text SHALL name the `timeline://` form, so the source route is discoverable before the candidate list is opened. When the application provides no custom sources, the input SHALL show no candidates and no hint that a source exists.

#### Scenario: Focusing the add-feed input offers the sources

- **WHEN** the reader opens the Settings dialog and focuses the add-feed input
- **THEN** the input offers one candidate per custom-source URL this build provides, each of the form `timeline://<source>/<path>`

#### Scenario: A candidate fills the input

- **WHEN** the reader picks an offered candidate
- **THEN** the input holds that URL and submitting it creates the subscription, with no error

#### Scenario: Typed text is still submitted as typed

- **WHEN** the reader types a publisher feed URL that is not among the candidates and submits it
- **THEN** the application subscribes to it exactly as it does without the candidate list

#### Scenario: Candidates follow the build, not the frontend

- **WHEN** a source is added to or removed from the build, with no change to the frontend
- **THEN** the offered candidates are exactly the URLs of the sources that build provides

#### Scenario: A build with no sources offers no candidates

- **WHEN** the running build provides no custom sources
- **THEN** the add-feed input offers no candidates and its hint text does not imply that a source subscription is available
