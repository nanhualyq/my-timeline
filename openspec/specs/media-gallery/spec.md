# media-gallery Specification

## Purpose

Lets a reader enlarge the images and videos an entry carries — full screen,
one at a time, in the order the article presents them, with their position
shown — without leaving the article they are reading.

## Requirements

### Requirement: An article image opens the gallery on that image

On every layout, activating an image the reading pane renders — a body image or
the lead cover — SHALL open the gallery showing that image, and SHALL NOT
follow a link the image is wrapped in. The activation SHALL be a press that
travelled no further than the drag slop, so a drag that scrolls the article or
switches entries SHALL NOT open the gallery.

#### Scenario: Tapping an image opens it

- **WHEN** the reader taps the second of three images in the article
- **THEN** the gallery opens showing that image, with the count reading `2 / 3`

#### Scenario: A drag does not open the gallery

- **WHEN** the reader drags on an image and the drag scrolls the article or switches entries
- **THEN** the article scrolls or the entry switches as the drag does, and the gallery does not open

#### Scenario: The lead cover opens the gallery

- **WHEN** the reader taps the lead cover of an entry whose body carries no media
- **THEN** the gallery opens showing the cover with the count reading `1 / 1`

#### Scenario: A linked image opens the gallery instead of navigating

- **WHEN** the reader taps an image wrapped in a link to the original article
- **THEN** the gallery opens and the application stays on the reading screen

### Requirement: The gallery shows the entry's media in order with a count

The gallery SHALL show every image and video the entry's rendering carries, in
document order, one item per view, each fitted entirely within the viewport
without cropping, and SHALL show the reader which item is showing and how many
items there are (for example `3 / 12`).

#### Scenario: Items follow the article's order

- **WHEN** the reader opens the gallery on an entry whose article contains an image, then a video, then a second image
- **THEN** switching forward from the first item reaches the video and then the second image, and the count advances from `1 / 3` to `3 / 3`

#### Scenario: A tall or wide item is fully visible

- **WHEN** an item is shown whose natural size exceeds the viewport in one dimension
- **THEN** the whole item is visible within the viewport, scaled down, and no part of it is cropped

#### Scenario: A single-item gallery still counts

- **WHEN** the entry carries exactly one image
- **THEN** the gallery opens on it and the count reads `1 / 1`

### Requirement: A horizontal drag switches items

On a touch layout, dragging leftward in the gallery SHALL show the next item
and dragging rightward SHALL show the previous one — the same direction
vocabulary the reading pane's entry swipe uses. The drag SHALL be claimed only
after locking to the horizontal direction, so a predominantly vertical drag
SHALL switch nothing. At the first or last item a further drag SHALL leave the
item where it is and return it to its resting position on release.

#### Scenario: Dragging left shows the next item

- **WHEN** the reader drags leftward on the first of several items and passes the commit distance
- **THEN** the second item is shown and the count advances

#### Scenario: The ends bounce

- **WHEN** the reader drags rightward on the first item and releases
- **THEN** no item change happens and the item returns to its resting position

#### Scenario: A vertical drag switches nothing

- **WHEN** the reader drags up or down in the gallery and releases
- **THEN** the item shown and the count are unchanged

### Requirement: Tapping the enlarged image closes the gallery

Activating the image shown in the gallery SHALL close it and return to the
reading screen as it was; activating the backdrop or the close control SHALL
close it likewise. A drag SHALL NOT close the gallery: only a press that
travelled no further than the drag slop counts as a tap. Activating a video
item SHALL operate its playback controls and SHALL NOT close the gallery.

#### Scenario: Tapping the image closes it

- **WHEN** the reader taps the image being shown
- **THEN** the gallery closes and the reading screen shows the same entry where it was

#### Scenario: Tapping the backdrop closes it

- **WHEN** the reader taps the dark area beside the item
- **THEN** the gallery closes and the reading screen is unchanged

#### Scenario: A drag does not close the gallery

- **WHEN** the reader drags in the gallery and releases short of the commit distance
- **THEN** the gallery stays open and the item is back at its resting position

#### Scenario: Tapping a video does not close the gallery

- **WHEN** the reader taps a video item that is showing
- **THEN** the gallery stays open and the video's controls respond to the tap

### Requirement: Gallery video follows the reading pane's media policy

A video item SHALL be shown with playback controls enabled and
`preload="metadata"`, SHALL NOT start playing on its own, and SHALL stop
playing when the reader switches away from it or closes the gallery.

#### Scenario: A video is offered, not started

- **WHEN** the reader switches to a video item in the gallery
- **THEN** the video shows its controls and is not playing

#### Scenario: Switching away stops playback

- **WHEN** a video is playing and the reader switches to another item or closes the gallery
- **THEN** playback stops

### Requirement: A hardware keyboard drives the gallery

Where the application can receive hardware keyboard input, the arrow keys
SHALL switch the gallery's items — right for the next, left for the previous —
and SHALL do nothing at the ends, where no item lies. The up and down arrow
keys SHALL NOT switch items.

#### Scenario: Arrow keys switch items

- **WHEN** the gallery is open with several items and the reader presses the right arrow
- **THEN** the next item is shown and the count advances

#### Scenario: The arrow keys do nothing at the ends

- **WHEN** the gallery is open on its first item and the reader presses the left arrow
- **THEN** the item shown and the count are unchanged

#### Scenario: The up and down arrows do nothing

- **WHEN** the gallery is open and the reader presses the up or down arrow
- **THEN** the item shown and the count are unchanged
