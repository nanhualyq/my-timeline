# refresh-log Specification

## Purpose
Keeps a bounded, device-local record of every fetch attempt each subscription has made — when it ran, whether it worked, how many entries it added, and why it failed — and gives the reader one place to read it from, so a failing or long-silent subscription can be diagnosed after the fact instead of from a hover-only dot that the next success erases.

## Requirements

### Requirement: Every fetch attempt is recorded

Every refresh attempt of a subscription SHALL be recorded in the refresh log, whatever triggered it — the automatic check, the list's refresh action or its shortcut, the pull gesture, a folder's refresh, a subscription's own refresh, or a forced refresh. An attempt that succeeded SHALL carry the number of entries it added (0 when the fetch brought nothing new); an attempt that failed SHALL carry 0 added entries, the reason the fetch failed, and the HTTP status when the server answered. The record SHALL carry the subscription the attempt belongs to and the time the attempt was made. Adding a subscription SHALL NOT record an attempt; its failure is reported by the add-subscription dialog and no subscription exists to attach a record to.

#### Scenario: A successful fetch is recorded with what it added

- **WHEN** a refresh of a subscription adds four entries
- **THEN** the log holds one attempt for that subscription, marked as successful, with four added entries and the time of the attempt

#### Scenario: A successful fetch that added nothing is still recorded

- **WHEN** a refresh of a subscription succeeds and brings no new entry
- **THEN** the log holds one successful attempt for that subscription with 0 added entries, so a subscription that is being fetched is distinguishable from one that is not

#### Scenario: A failed fetch is recorded with its status and reason

- **WHEN** a refresh of a subscription fails because the server answered `429 Too Many Requests`
- **THEN** the log holds one failed attempt for that subscription with 0 added entries, that HTTP status, and the reason text the attempt failed with

#### Scenario: A failure that never reached a server records no status

- **WHEN** a refresh of a subscription fails because the request timed out before any response arrived
- **THEN** the log holds one failed attempt for that subscription with no HTTP status and the reason text the attempt failed with

#### Scenario: Every trigger records the same way

- **WHEN** a subscription is fetched by the automatic check, by the list's refresh action, and by a forced refresh
- **THEN** each of those three attempts appears in the log, one record each, with the outcome that attempt actually had

#### Scenario: Adding a subscription records no attempt

- **WHEN** the reader adds a subscription whose address answers with a feed
- **THEN** the log holds no attempt for it until it is first refreshed

### Requirement: The log is opened from the sidebar in a modal dialog

The sidebar SHALL offer a plain navigation entry that opens the refresh log in a modal dialog, and that entry SHALL sit beside the Settings entry. Nothing else in the application SHALL report a refresh failure — no dot, badge, notice, or notification shall name a failed subscription or carry the reason. Closing the dialog SHALL return the application to the view the reader was on, with the selection and the list unchanged.

#### Scenario: The sidebar entry opens the log

- **WHEN** the reader activates the refresh-log entry in the sidebar
- **THEN** a modal dialog showing the recorded attempts opens over the application

#### Scenario: Closing the log leaves the view alone

- **WHEN** the reader closes the refresh-log dialog
- **THEN** the dialog disappears and the selection, the entry list, and the reading pane are as they were before it opened

#### Scenario: No failure indicator outside the log

- **WHEN** a subscription's most recent refresh failed
- **THEN** its sidebar row carries no error mark and no tooltip giving the reason, and the application shows no notice or notification about it

#### Scenario: The failure reason is not shown on the subscription

- **WHEN** the reader opens the edit dialog of a subscription whose most recent refresh failed
- **THEN** the dialog shows no last-error line, and the reason is read from the refresh log instead

### Requirement: The log lists attempts newest first

The dialog SHALL list recorded attempts newest first. Each row SHALL name the subscription the attempt belongs to, state when the attempt was made, and state its outcome: for a successful attempt, how many entries it added; for a failed attempt, that it failed together with the reason and, when the server answered, the status. A row's time SHALL be readable as a short age with the exact timestamp available on demand. An empty log SHALL say that nothing has been recorded yet rather than showing an empty list. The dialog SHALL initially show only the most recent attempts and SHALL offer to load further ones on demand.

#### Scenario: A row states the subscription, the time, and the outcome

- **WHEN** the reader opens the log after a subscription's refresh added seven entries two hours ago
- **THEN** the top row names that subscription, shows that it was two hours ago with the exact time available, and shows seven added entries

#### Scenario: A failed row states the reason and status

- **WHEN** the reader opens the log after a subscription's refresh failed with an HTTP refusal
- **THEN** that row names the subscription, that it failed, the status, and the reason

#### Scenario: Newest attempt is first

- **WHEN** the log holds attempts from several subscriptions at different times
- **THEN** they are listed with the most recent attempt first

#### Scenario: An empty log says so

- **WHEN** the reader opens the log on a library where no attempt has been recorded
- **THEN** the dialog states that nothing has been recorded yet

#### Scenario: More attempts are loaded on demand

- **WHEN** the log holds more attempts than the dialog shows at first and the reader asks for more
- **THEN** the next older attempts are appended below the ones already shown without closing or reordering the dialog

### Requirement: The log can be narrowed to failures

The dialog SHALL offer a failures-only switch, off every time the dialog opens, that narrows the list to failed attempts. Turning it off SHALL restore the full list. The switch SHALL apply to the attempts it has loaded and to the ones loaded afterwards.

#### Scenario: Failures only hides successes

- **WHEN** the reader turns the failures-only switch on
- **THEN** only failed attempts are listed

#### Scenario: Turning the switch off restores everything

- **WHEN** the reader turns the failures-only switch back off
- **THEN** successful and failed attempts are listed again, newest first

#### Scenario: The switch starts off on every open

- **WHEN** the reader turns the failures-only switch on, closes the dialog, and opens it again
- **THEN** the switch is off and both successful and failed attempts are shown

### Requirement: An attempt goes with its subscription

An attempt SHALL be removed together with the subscription it belongs to, and removing one subscription SHALL leave every other subscription's attempts untouched.

#### Scenario: Deleting a subscription removes its attempts

- **WHEN** the reader deletes a subscription that has recorded attempts and then opens the log
- **THEN** none of that subscription's attempts are listed

#### Scenario: Other subscriptions keep their attempts

- **WHEN** the reader deletes one subscription
- **THEN** the attempts recorded for every other subscription are still listed

### Requirement: The log is bounded

The log SHALL keep attempts from the last 30 days and at most the latest 50 attempts per subscription, whichever keeps fewer; older attempts beyond those limits SHALL be removed on the same cleanup that applies the entry retention window, and a subscription's retained attempts SHALL always be its own most recent ones. Pruning SHALL NOT remove a subscription's attempts while it holds 50 or fewer attempts from the last 30 days, and SHALL NOT affect any other subscription's attempts.

#### Scenario: Attempts older than thirty days are removed

- **WHEN** a cleanup runs and an attempt was recorded 31 days ago
- **THEN** that attempt is gone from the log

#### Scenario: A subscription keeps its latest fifty

- **WHEN** a subscription has sixty recorded attempts within the last 30 days and a cleanup runs
- **THEN** its fifty most recent attempts remain and its ten oldest are gone

#### Scenario: Pruning one subscription leaves the others alone

- **WHEN** a cleanup removes old attempts of one subscription and another subscription has attempts within both limits
- **THEN** every attempt of the other subscription remains

### Requirement: The log is device-local

The refresh log SHALL be stored with the device's own library and SHALL NOT be carried in the sync document, so two installations keep separate logs and syncing one with the other never adds, alters, or removes an attempt on either.

#### Scenario: Syncing does not move attempts

- **WHEN** an installation with recorded attempts exports or syncs its document to a second installation
- **THEN** the second installation's log is unchanged, and the first installation's log is unchanged by the sync

#### Scenario: Two installations keep their own logs

- **WHEN** two installations have each recorded attempts for the same subscription and sync with each other
- **THEN** each installation still lists only the attempts it recorded itself
