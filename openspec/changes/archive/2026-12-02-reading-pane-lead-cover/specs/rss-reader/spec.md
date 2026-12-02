## ADDED Requirements

### Requirement: The reading pane shows an entry's cover when its body carries no media

The entry a reader opens carries its cover image URL alongside its stored body, and the reading pane SHALL present that cover as a lead image at the top of the article when the entry's body carries no media of its own. The lead image SHALL be drawn below the pane's header, inside the article, so it scrolls with the text and the header stays in place.

A body "carries media of its own" when its stored HTML includes an `img`, `picture`, `video` or `audio` element. A body that carries media SHALL render exactly as stored and SHALL NOT be given a lead image, so an entry's cover is never shown twice. An entry with no cover image URL SHALL render its body alone and SHALL NOT reserve space for an image.

The lead image SHALL be the entry's cover URL as stored, SHALL be fitted to the pane's width, SHALL be scaled without cropping, and SHALL be capped in height so that a full-bleed poster does not fill the reading screen. It SHALL carry the entry's title as its alternative text. A lead image that fails to load SHALL be hidden, leaving no broken-image indicator and no placeholder, and the article's text SHALL render unchanged.

#### Scenario: A body with no media gets the cover

- **WHEN** the reader opens an entry whose body is text only and whose cover image URL was derived from the feed's own metadata
- **THEN** the pane shows that cover image above the article's text and below the header

#### Scenario: A body that already carries an image

- **WHEN** the reader opens an entry whose stored body contains an image and that also has a cover image URL
- **THEN** the pane renders the body as stored and shows no lead image

#### Scenario: A body that carries a video

- **WHEN** the reader opens an entry whose stored body contains a `video` element and that also has a cover image URL
- **THEN** the pane renders the video as stored and shows no lead image

#### Scenario: No cover to show

- **WHEN** the reader opens a text-only entry for which no cover image URL could be derived
- **THEN** the pane shows the article's text with no image and no empty image area

#### Scenario: The cover does not resolve

- **WHEN** the reader opens a text-only entry whose cover image URL returns an error
- **THEN** the pane shows the article's text with no broken-image indicator and no placeholder for the missing image

#### Scenario: A cover wider or taller than the pane

- **WHEN** the lead image is wider than the article or taller than the reading screen
- **THEN** it is scaled down to fit without cropping and the article still scrolls without sideways movement

#### Scenario: Moving to the next entry

- **WHEN** the reader moves from a text-only entry with a cover to one whose body carries its own image
- **THEN** the next entry renders without a lead image and the previous entry's cover is not left behind
