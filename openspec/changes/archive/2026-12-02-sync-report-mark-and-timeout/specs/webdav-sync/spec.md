## ADDED Requirements

### Requirement: A sync report states its outcome at a glance and only a failure waits to be dismissed

The transient report of a sync's outcome SHALL carry a mark that identifies the outcome without reading the sentence: a check in green for an outcome that did not fail (`synced`, `created`, `nothing_changed`), and a cross in red for `failed`. The mark SHALL be a filled badge rather than a bare glyph, so it cannot be mistaken for the report's dismiss control, and it SHALL be hidden from assistive technology because the sentence already names the outcome.

The mark SHALL NOT replace the sentence: the report SHALL still say what the sync did, or why it failed, in words. A reader who cannot see the mark SHALL still be told the same outcome.

A report whose outcome did not fail SHALL retire on its own after a short window, so that a successful sync never has to be dismissed to uncover the list behind it. That window SHALL be the same one the refresh report already uses for a finished run, because both are the same kind of "this is done" statement in the same area.

A report whose outcome failed SHALL NOT retire on its own: it SHALL stay until the reader dismisses it, because the reason it names is the part worth reading more than once. It SHALL remain dismissible by the same control that dismisses it today.

The rules SHALL be the same wherever the report appears, since the entry list's sync control and the `y` key produce one report, not two.

#### Scenario: A successful sync clears itself away

- **WHEN** the reader activates the sync control and the sync completes without failing
- **THEN** the report carries the success mark, and after the retirement window it is gone without the reader touching it

#### Scenario: Every non-failed outcome carries the same success mark

- **WHEN** a sync reports `synced`, `created`, or `nothing_changed`
- **THEN** the report carries the green check and retires on its own, including the `nothing_changed` outcome that applied changes to the local library

#### Scenario: A failure waits for the reader

- **WHEN** the reader activates the sync control and the sync fails
- **THEN** the report carries the red cross and the reason, and it is still on screen after the retirement window has passed

#### Scenario: The failure can still be dismissed

- **WHEN** a failed report is on screen and the reader activates its dismiss control
- **THEN** the report is removed

#### Scenario: A second sync restarts the window

- **WHEN** the reader syncs twice in a row and both succeed
- **THEN** the second report replaces the first and is given the full retirement window of its own, rather than inheriting the first one's remaining time

#### Scenario: The mark adds to the sentence rather than replacing it

- **WHEN** the reader reads the report with a screen reader, or reads the text of a failure
- **THEN** the outcome and, on failure, the reason are still stated in words

#### Scenario: The keyboard's report obeys the same rule

- **WHEN** the reader presses `y`, the sync succeeds, and the reader waits
- **THEN** the report that appears in the notice area retires on its own exactly as the control's does
