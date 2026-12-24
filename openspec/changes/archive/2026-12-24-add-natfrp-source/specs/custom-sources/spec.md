## ADDED Requirements

### Requirement: SakuraFrp account status is provided as a built-in source

The system SHALL provide the source `natfrp` with the path `status`,
addressable as `timeline://natfrp/status`, collecting the reader's SakuraFrp
account state from the SakuraFrp v4 API with the access key the reader stores.
One collection SHALL read three endpoints of that API — the user's basic
information, the valid traffic plans, and the user's tunnels — and SHALL store
one snapshot entry describing the state those answers report when they are
collected. Only the GET endpoints that carry that state are read: no other
endpoint, no write, and no request without the access key.

The entry's title SHALL state the days remaining until the user group expires,
the account's remaining traffic, and the number of tunnels that are online.
The entry's body SHALL carry, from the answers the collection read:

- the user group's name and the instant it expires, read as Beijing time
  (UTC+8), and the days remaining until then;
- each valid traffic plan's remaining amount and the instant it expires, read
  as Beijing time (UTC+8), named by the plan's name when the API states one and
  by its identifier otherwise;
- the account's total remaining traffic and the traffic consumed today;
- how many of the user's tunnels are online out of how many the API lists, and
  for each online tunnel its name, its type, its remote address, and its local
  target as the API states them.

A tunnel the API does not report as online SHALL NOT be listed among the
running tunnels. A collection the API answers with no traffic plans, or with no
tunnels at all, SHALL succeed and state none, rather than failing or reporting
zero as if the API had said so.

Traffic amounts SHALL be stated as human-readable units scaled by 1024 (B, KB,
MB, GB, TB) with one decimal place. Days remaining SHALL be whole days counted
down from the collection instant, and an instant at or before the collection
instant SHALL be stated as expired.

The API answers a frozen account with a distinct account shape carrying the
freeze's title, reason and unfreeze time instead of the user group and traffic
figures. Such an answer SHALL be a successful collection carrying one entry
that states the account is frozen, the freeze's title and reason, and the
unfreeze time read as Beijing time (UTC+8) with the days remaining until it;
the entry SHALL NOT state remaining traffic, traffic plans, or tunnels, because
the API's answer does not carry them, and the collection SHALL NOT read the
other two endpoints.

An answer that cannot be read — a refusal carrying a response status, or a body
that is not the shape the endpoint promises — SHALL fail the collection with a
message naming which endpoint it was and what came back, including the response
status and the API's own `code` and `msg` when the API sent them, and SHALL NOT
be recorded as a collection that found nothing.

Every entry SHALL carry `https://www.natfrp.com/tunnel` as its link, SHALL carry
no image, and SHALL carry no author.

#### Scenario: Adding the source

- **WHEN** the reader submits `timeline://natfrp/status` with an access key
  stored and the API answers all three endpoints
- **THEN** a subscription appears in the sidebar holding one entry describing
  the account state those answers report, and no error is reported

#### Scenario: The entry states the three figures the reader asked for

- **WHEN** a collection reads a user group expiring 213 days later, a remaining
  traffic of `872307857818` bytes, and three tunnels of which three are online
- **THEN** the entry's title states `213` days, `812.4 GB`, and `3` online
  tunnels, and its body names the group's expiry in Beijing time and lists the
  three online tunnels with their types and remote addresses

#### Scenario: An expiry date is Beijing time

- **WHEN** the API states a user group expiry of `1797580800` and the
  collection runs at any moment before it
- **THEN** the body states that instant as `2026-12-18 16:00` Beijing time,
  and the days remaining are counted from the collection instant to that expiry,
  not from the date the collection ran

#### Scenario: An expired group is stated as expired rather than as negative days

- **WHEN** the API states a user group expiry at or before the collection
  instant
- **THEN** the entry states the expiry is expired and the title states no
  positive day count for it

#### Scenario: Each traffic plan is named with its own expiry

- **WHEN** the API answers valid traffic plans carrying `remaining` and
  `end_time`
- **THEN** the body carries one line per plan stating the plan's remaining
  amount and its expiry in Beijing time, using the plan's `name` when the answer
  carries one and its `id` when it does not

#### Scenario: Only online tunnels are listed as running

- **WHEN** the API lists five tunnels of which two are online, and one of the
  offline ones is marked as banned
- **THEN** the entry states that two of five tunnels are online and lists only
  those two by name, type, remote address and local target

#### Scenario: No traffic plans and no tunnels is not a failure

- **WHEN** the API answers an empty traffic-plan list and an empty tunnel list
- **THEN** the collection succeeds, the entry states that there are none, and no
  failure is reported

#### Scenario: A frozen account is a readable entry

- **WHEN** the API answers the user information with the freeze shape carrying
  a title, a reason and an unfreeze time
- **THEN** the collection succeeds with one entry stating that the account is
  frozen, the reason, and the unfreeze time in Beijing time with the days
  remaining, states no traffic or tunnels, and sends no traffic-plan or tunnel
  request

#### Scenario: A refused request fails visibly

- **WHEN** any of the three endpoints answers a refusal carrying a response
  status
- **THEN** the collection fails, the message names that endpoint and carries the
  status and the API's `code` and `msg`, and the subscription is not reported as
  having collected nothing

#### Scenario: A body that is not the promised shape fails visibly

- **WHEN** an endpoint answers `200` with a body that does not carry the fields
  the collection reads — a user group without an expiry, traffic that is not a
  pair of numbers, a tunnel list that is not a list
- **THEN** the collection fails with a message naming the endpoint and what came
  back, and the subscription is not reported as having collected nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `natfrp` and its `status` path among the sources this
  build provides

#### Scenario: The offer is the URL the source resolves

- **WHEN** the add-feed input offers the URLs this build accepts
- **THEN** the offers carry `timeline://natfrp/status` and that URL resolves to
  itself

### Requirement: A SakuraFrp entry is identified by its collection instant

The identity of an entry from `natfrp` SHALL be the instant the collection ran,
written in UTC to the second, as `timeline://natfrp/status/<instant>`, and the
entry's publication time SHALL be the same instant. The API carries no stamp of
its own for the account state, so the collection instant is what distinguishes
one snapshot from the next: every collection SHALL yield one entry, a later
collection SHALL be a new entry even when the state is unchanged, and two
collections within the same second SHALL occupy one row whose contents are
refreshed in place with its read and star state kept.

The identity SHALL NOT depend on the account state, on a calendar date, or on
the subscription's refresh interval, so changing the interval SHALL NOT re-key
entries already stored and SHALL only change how many snapshots later
collections record.

Because the instant is the collecting installation's own clock, two
installations collecting the same account state at different moments derive
different identities and do not pair that snapshot's read and star marks
through sync; a snapshot collected by two installations in the same second does
pair them.

#### Scenario: One collection is one entry

- **WHEN** a collection reads the account state successfully
- **THEN** exactly one entry is stored, its identity is
  `timeline://natfrp/status/` followed by the collection instant in UTC, and its
  publication time is that instant

#### Scenario: A later collection is a new entry even when nothing changed

- **WHEN** the account state is identical at two collections an hour apart
- **THEN** two entries are stored, each carrying its own collection instant, and
  the earlier entry's contents and read and star state are untouched

#### Scenario: Two collections in the same second are one row

- **WHEN** two collections run within the same second
- **THEN** they derive the same identity, the row's contents are refreshed in
  place, and its read and star state are preserved

#### Scenario: Changing the interval does not re-key the past

- **WHEN** a subscription that is collected hourly is changed to collect every
  ten minutes
- **THEN** the entries already stored keep their identities and their read and
  star state, and only later snapshots are recorded at the finer rate

### Requirement: The SakuraFrp source collects with an access key the reader stores

The SakuraFrp API requires a personal access key (访问密钥), so the source SHALL
collect with the key the reader stores in the Settings dialog. With no key
stored, the collection SHALL fail with a message naming the missing access key
and where the reader stores it, and SHALL NOT send a request. The key SHALL be
sent only to `api.natfrp.com`, over HTTPS, as the API's bearer credential, and
SHALL NOT be written into the subscription URL, the entry, a failure message, or
the sync document.

The stored key SHALL stay in this library's own storage and SHALL NOT be written
into the sync document, so that syncing with another installation never carries
it.

When the API refuses the key, the collection SHALL fail with a message carrying
the API's own refusal — its `code` and `msg`, such as `401 访问密钥无效` — rather
than with an empty account state.

#### Scenario: The source is subscribed before a key is stored

- **WHEN** the reader submits `timeline://natfrp/status` on a library that has
  stored no access key
- **THEN** no request is sent, and the message names the missing access key and
  the Settings section that stores it

#### Scenario: A stored key is used

- **WHEN** the reader stores an access key and the account status is collected
- **THEN** the collection reads the three endpoints with that key and no
  credential is reported as missing

#### Scenario: A refused key fails with the API's own refusal

- **WHEN** the API answers a collection with its invalid-key refusal
  `{"code":401,"msg":"访问密钥无效"}`
- **THEN** the collection fails with a message carrying `401` and
  `访问密钥无效`, and the subscription is not reported as having collected
  nothing

#### Scenario: The key reaches no other output

- **WHEN** a collection runs, succeeds or fails, with a stored access key
- **THEN** the subscription URL, the stored entry, and any recorded failure
  message carry no part of the key

#### Scenario: The key does not travel with sync

- **WHEN** the library holding a stored key syncs with another installation
- **THEN** the document they exchange carries no key, and the other
  installation's SakuraFrp collections still fail for want of one
