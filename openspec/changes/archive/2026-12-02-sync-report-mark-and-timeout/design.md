## Context

See proposal.md for the motivation and `specs/webdav-sync/spec.md` for the contract. The relevant current state:

- `src/components/SyncNotice.vue` is presentational: it renders `status.detail` behind a "Sync: "/"Sync failed: " prefix, marks the container with a `failed` class (dark red background), and offers a `×` dismiss button that emits `dismiss`. Its doc comment states the current rule — "It stays until dismissed rather than timing out" — and is the thing this change contradicts.
- It is mounted by `App.vue` inside `NoticeStack`, which already stacks it with the undo offer and the refresh panel, and is `v-if="syncReport"`. Two producers assign `syncReport`: the entry list control's `sync-report` event and `runSyncFromKeyboard` (the `y` key).
- `App.vue` already owns two timers of this kind: `undoTimer` (`UNDO_WINDOW_MS = 3000`) and `summaryTimer` (`SUMMARY_LINGER_MS = 4000`).
- The outcome set is `synced | created | nothing_changed | failed` (`SyncOutcome` in `src/api.ts`); `applied` is a separate fact and must not drive the mark, or a download-only sync would report a failure-style mark for a successful run.

## Goals / Non-Goals

**Goals:**

- The report says success or failure before the reader reads a word, using the conventional pair (green check / red cross).
- A successful report never needs to be dismissed; a failed one still waits for the reader.
- The two producers of a report keep needing nothing but `syncReport.value = status`, so a future third producer cannot forget to arm a timer.

**Non-Goals:**

- No change to what a sync does, what `detail` says, or whether the view refreshes.
- No change to the undefined/unconfigured path: `startSync` returning null still produces no report at all.
- No animation, fade, or slide: retiring by unmount is enough, and a transition would add a motion-preference question the change has no reason to open.
- Not touching the refresh panel's or the undo bar's lifetimes, even though they share the notice area.

## Decisions

**The timer lives in `SyncNotice.vue`, not in `App.vue`.** `App.vue` arms its timers from the one function that creates the state (`armUndo`, the runner's `onDone`), but a sync report has two creation sites today and the component is the only place that sees every one of them. `App.vue` keeps its one-line assignments, and a `watch` on the `status` prop — `immediate`, clearing the previous timer before arming a new one — re-arms the window whenever a second sync replaces the first.

- Alternative considered: a `syncTimer` beside `undoTimer`, armed in both producers. Rejected: two call sites to keep in step, and a third timer variable in a 1800-line component for a rule that belongs to the notice's own presentation.
- Note the watch compares by reference. It fires because each sync resolves with a fresh object from `invoke`; a producer that re-assigned the *same* object twice would not restart the window. That is worth a comment at the watch, not a defensive copy.

**The mark is a filled circular badge, not a bare glyph.** `×` (U+00D7) already means "dismiss" in this very component, so a bare red cross would sit in the same row as a second, differently-behaved `×`. A `✓`/`✕` inside a filled circle of the outcome's colour reads as status in every icon set the reader has met, and the two controls stay visually distinct: filled badge on the left, bare glyph on the right. The badge is `aria-hidden`; the sentence already names the outcome, and a screen reader announcing "check mark level 1" before "Sync failed" would be noise.

- Colour is not the only signal — the glyph differs too — so the mark survives a red/green colour-vision difference. That is why the pair is `✓`/`✕` rather than two dots of different colour.
- `applied` decides nothing here: the mark follows `outcome === "failed"`, so a download-only `nothing_changed` sync that changed the local library still shows the success mark, matching how its own sentence reads.

**The 4-second window becomes one shared constant,** `NOTICE_LINGER_MS` in a new `src/lib/notice.ts`, imported by `App.vue` (replacing its local `SUMMARY_LINGER_MS`, same value) and by `SyncNotice.vue`. The requirement binds the two windows together, so two literals that must agree would be a rule enforced only by a comment.

- Alternative considered: a local `SUCCESS_LINGER_MS = 4000` inside the component. Rejected for the reason above; the two would drift the first time someone tunes one of them.
- The timer is cleared in `onUnmounted`, so a report removed by dismissal or by replacement cannot leave a `setTimeout` emitting `dismiss` into nothing — and a jsdom spec that finishes early does not leave an armed timer behind.

**Failure keeps the existing dismiss control unchanged.** A failure's reason is text the reader may still be reading when the window would have expired, so it waits. Its dismissal is the same `×` button that exists today; only the badge is added beside the sentence.

## Risks / Trade-offs

- [A 4-second success report can still be missed] → It carries no actionable content (the change it describes is already visible in the refreshed list, and the sync control has already cleared its pending mark), so missing it costs nothing; the Settings status line keeps the record.
- [Four seconds over the list's bottom rows is four seconds of obscured content on a phone] → The notice area is a single stacked column with `pointer-events: none` on the region and `auto` on the children, so a tap that lands on the badge area still reaches the notice rather than the list; the reader loses sight of the last row, not the ability to tap it. The previous behaviour was strictly worse: the same occlusion, indefinitely.
- [Tests that assert `.sync-notice` right after activation could now depend on timing] → They assert immediately, with real timers unmoved, so they keep passing; the retirement itself is asserted with `vi.useFakeTimers()` in a focused component spec, as `undo.spec.ts` already does for a timer-driven notice.
- [The badge's green on the dark notice background could fail contrast] → The badge carries a white glyph on a solid colour, so the glyph's contrast is against the badge, not the notice; the tones are chosen for that pair (dark green / dark red, like the existing `#7a2020` failure background) rather than the bright UI accents.

## Measured after implementation (headless Edge, WebView2 runtime 158)

- The badge renders 18.4 × 18.4 CSS px with `border-radius: 50%` — a circle at both the desktop and the 411 px viewport — vertically centred on the report's line, and it costs the toast 30.4 px of width (the badge plus the row's 0.75rem gap) and **no height**: the report is 38.4 px tall with or without it. It cannot reflow the list because it is not in the list's header; at 411 px wide with a long detail the toast stayed inside the viewport.
- The retirement window is observable on a real clock: present 1.2 s after the click, absent at 4.6 s, while a failed report was still on screen after 6.2 s and its `×` still removed it.

## Migration Plan

None. No stored state, no API, no Rust change; a reader who never syncs never sees the notice.

## Open Questions

None.
