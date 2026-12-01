## 1. The payload

- [x] 1.1 In `src/lib/share.ts`, stop appending `source.link` in the article branch of `sharePayload`, leaving the title and the trimmed text — verified by `sharePayload("article", …)` returning exactly `title + "\n\n" + text`
  - Done: the article branch joins `[title, body?]` and nothing else; the doc comment now says the URL belongs to the link share
- [x] 1.2 Keep the text-less article a share: a blank text yields the title alone rather than an empty string — verified by the `source({ text: "   " })` case
  - `{ subject: "A title", text: "A title" }`

## 2. Tests

- [x] 2.1 Update `src/__tests__/share.spec.ts`: the article cases assert title-then-text, the URL is asserted absent, and the no-text case expects `{ subject: "A title", text: "A title" }` — verified by `npm test` on that file
  - 11 cases; one is new (`keeps the URL out of an article share`), and the order case now asserts the whole payload instead of its ends
- [x] 2.2 Update `src/__tests__/touchGestures.spec.ts`'s pane-menu case (currently "shares the article's text with its title and URL"): the expected `text` drops the trailing `entry.link`, and the case is renamed to match — verified by `npm test`
  - Renamed to "shares the article's text with its title and without its URL"; both share specs: 64 cases passing
- [x] 2.3 Run `npm test` and `npm run check` in full — verified by every case passing and `vue-tsc --noEmit` reporting no error
  - 26 files, 542 cases passing; `vue-tsc --noEmit` clean

## 3. Verification on the device

- [ ] 3.1 With a debug APK on the emulator and CDP attached, open an entry whose article renders text, choose "Share article text", and confirm the sheet opens — verified by `adb shell dumpsys activity activities` naming the chooser, with the command output recorded here
- [ ] 3.2 Confirm the payload the command received carries no URL — checked against the same evaluation as the tests (the intent's extras are not visible to `dumpsys`), plus "Share link" from the same entry still passing the URL alone

Deferred: the diff is a string assembled in `src/lib/share.ts` and asserted verbatim by
`npm test`; the plugin forwards `EXTRA_TEXT` unchanged, so a device run would re-prove
the chooser opens — which the original change already measured — and could not show the
payload itself. Re-run these two on the next emulator session with a debug APK that
embeds this build.

## 4. Records

- [x] 4.1 Note in this change's `design.md` anything the implementation taught that contradicts the plan above — for example, a target that reacts differently to a title-only share
  - Nothing contradicted the plan. One thing worth keeping: `share.spec.ts` previously asserted the payload by its first and last line, which would have passed a payload with the URL removed only by accident — the case now asserts the whole string, so the shape is pinned rather than its ends.
