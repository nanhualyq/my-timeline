## Context

The interval gate lives in exactly one place: `refreshScope()` in `src/App.vue`,
which filters a scope's targets through `dueTargets()` before handing them to
the shared runner. The option that lifts it already exists — `gate: false` —
and is currently passed by the single-feed row-menu refresh and, implicitly,
by the retry action (which starts from a failed set rather than a scope). The
backend never checks intervals, `src/lib/refresh.ts` only sees the targets it
is handed, and no schema or sync document is involved.

So force mode is a target-selection concern with no new mechanism: the work is
menu surface, event plumbing, and the spec/test contract that follows from
moving one existing behaviour. See proposal.md for motivation; the behavior
contract is in the `feed-refresh`, `rss-reader`, and `feed-folders` deltas.

## Goals / Non-Goals

**Goals:**

- Every menu that can refresh a scope offers both a normal and a force item,
  with normal as the default of every non-menu trigger.
- Force lifts only the interval gate; the run's politeness rules are untouched.
- The reader can tell the two apart from the menu labels alone — no hidden mode.

**Non-Goals:**

- No force variant of the list's refresh action, its keyboard shortcut, the
  pull gesture, or the schedule. Those stay normal by construction.
- No backend, schema, or sync-document change.
- No change to how the panel summarizes a run beyond force runs naturally
  reporting zero skipped feeds.

## Decisions

### D1: Force is `gate: false` on more callers, not a new mode

`refreshScope(sel, { gate: false })` already means "fetch this scope now". The
folder and whole-library force paths call it with the same option the
single-feed path uses today; the single-feed path keeps the option but stops
passing it unconditionally.

Alternatives considered:

- *A `force` field on `RefreshTarget`* — would push mode knowledge into the
  runner, where it changes nothing observable, and would touch every runner
  test for a distinction only the trigger cares about. Rejected.
- *A backend `force` parameter on `refresh_feed`* — the backend has no
  interval knowledge to bypass; adding a parameter would invent one. Rejected.

### D2: The menu carries a boolean on the existing events

`Sidebar.vue`'s `refreshOne` / `refreshFolder` emits gain a trailing
`force: boolean` argument rather than each gaining a second event, and the
`RowMenu` key maps straight to it (`"refresh"` → false, `"forceRefresh"` →
true). One handler in `App.vue` per scope, no duplicated wiring, and the emit
site reads as what it is. The whole-library force is a new key on the global
menu that reaches `refreshScope({ kind: "all" }, { gate: false })`.

Alternative: separate `forceRefreshOne` / `forceRefreshFolder` events —
rejected as two more events to wire for one boolean, with the risk that a
future caller wires one and forgets the other.

### D3: The All entries menu becomes always rendered

Its `RowMenu` is currently behind `v-if="unreadCount > 0"` because "Mark all
as read" was its only action. The force item makes the menu useful with nothing
unread, so the `v-if` (and its now-obsolete comment) goes away. The *item*
rule is unchanged: `markAllItem()` still returns nothing when the library holds
no unread entries, which is what `bulk-mark-read` requires — that spec constrains
the action's availability, not the menu control's.

### D4: Menu order and labels

Items are placed as `Refresh` then `Force refresh` (folder: `Refresh folder`
then `Force refresh folder`), so the ordinary action keeps its position and the
force item sits where the eye already is. The All entries item is
`Force refresh all`. These exact labels are quoted in the `rss-reader` and
`feed-folders` deltas; the `feed-refresh` delta describes the force actions
without quoting the whole-library label, so that one wording can still be
adjusted without a spec edit.

### D5: Force does not override de-duplication or pacing

A force trigger feeds targets into the same single run: the `covered` set still
prevents a second fetch of a feed the in-flight run already dispatched, and
host gap, concurrency, and rate-limit backoff apply unchanged (both are
requirements in `feed-refresh`). Force answers "don't consult the calendar", not
"ignore the run's rules". The visible consequence — a force click during a run
does not re-fetch what the run already took — is the same non-duplication every
trigger honours today.

### D6: Touch layout gets force for free

The sidebar menus render through `RowMenu`, which becomes a `TouchMenu` sheet
when `touch` is set, so the long-press sheets carry the force items with no
separate work. The touch menu-item list assertions must follow.

## Risks / Trade-offs

- [Menu-list assertions in `sidebar.spec.ts`, `touchGestures.spec.ts`, and the
  `app.spec.ts` menu helpers enumerate items] → Update the expected lists as
  part of the menu task; these are the first tests the change breaks.
- [`refreshInterval.spec.ts`'s "fetches a feed whose own refresh names it,
  interval or not" now describes the opposite behaviour] → Rewrite it as a
  gated-normal assertion and add a sibling for the force event; the scenario in
  the delta is written to be checked either way.
- [A reader who used the single-feed `Refresh` as "fetch now" loses that with
  no gesture] → The force item sits directly beneath it, the behaviour change
  is called out in the proposal, and the spec scenario documents the new
  gating. This is the accepted cost of the chosen split.
- [Force on an empty scope (empty folder, empty library) still reports
  nothing] → Identical to today's ordinary refresh of an empty scope; no new
  silent-failure mode is introduced.
- [Two adjacent refresh items invite a mis-click] → Accepted: the items differ
  in label, the consequence of force is a fetch (never data loss), and the
  alternative — burying force behind a submenu — costs a level of navigation in
  a list that deliberately has none.

## Migration Plan

None: a frontend-only behaviour change with no data, schema, or backend
component. Rollback is reverting the commit; nothing persists that would need
cleaning up.

## Open Questions

None. Label wording for the whole-library item (D4) is the only remaining
cosmetic choice and is deliberately left unquoted in the specs so it can be
settled during implementation without a spec edit.
