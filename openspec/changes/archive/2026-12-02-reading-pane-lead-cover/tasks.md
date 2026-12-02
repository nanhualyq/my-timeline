## 1. Carry the cover with the fetched entry

- [x] 1.1 Add `image_url: Option<String>` to `db::EntryDto`, select it in `db::get_entry` and read it in `map_entry` (it is column 8 of the `entries` select). Verify with `cd src-tauri && cargo test` that the crate builds and the existing `db` tests still pass.
- [x] 1.2 Extend the `get_entry` test in `src-tauri/src/db.rs` so a stored entry with a cover is returned with that cover, and one without is returned with `None`. Verify with `cargo test get_entry_returns_content` that it passes.
- [x] 1.3 Add `image_url: string | null` to the `Entry` interface in `src/api.ts`, and return the field from the stub `get_entry` in `src/__tests__/fakeBackend.ts` (its seeded entries already carry `image_url`). Verify with `npm run check` that `vue-tsc` accepts the new field.

## 2. Show the lead image in the reading pane

- [x] 2.1 In `src/components/ReadingPane.vue`, add a memoized `bodyHasMedia` computed that parses `entry.content_html` through an inert `<template>` and queries `img, picture, video, audio`. Verify with a unit test in `src/__tests__/` that a body with an `<img>`, a `<picture>` and a `<video>` each report media, and that a text-only body does not.
- [x] 2.2 Add a `leadCover` computed that returns `entry.image_url` only when it is non-null, the entry is not the one whose cover previously failed to load, and `bodyHasMedia` is false. Verify with a unit test that a text-only entry with a cover yields the URL and that a covered entry whose body carries an image yields `null`.
- [x] 2.3 Render the lead image in the template as `<figure class="lead-cover"><img :src="leadCover" :alt="entry.title"></figure>` inside `article.content`, ahead of a new `div.content-html` that keeps `v-html="entry.content_html"`; keep the `ref="contentEl"` and the `pointerdown` drag handler on the article. Verify with a unit test that the figure precedes the body markup and that the article still carries `.content`.
- [x] 2.4 Add an `@error` handler on the lead image that records `entry.id` as the entry whose cover failed, so the figure disappears for that entry only and the next entry's cover still renders. Verify with a unit test that a failed cover removes the figure without a placeholder and that moving to another entry with a working cover shows it.
- [x] 2.5 Style `.lead-cover` so the image is fitted, never cropped and never taller than the reading screen: `max-width: 100%`, `max-height: 45vh`, `object-fit: contain`, centred, with a bottom margin, plus a comment recording why the height is capped. Verify by eye over CDP on `npm run dev:` a wide cover and a tall poster both fit without sideways scrolling.

## 3. Confirm nothing else moved

- [x] 3.1 Run the full frontend suite with `npm test` and the Rust suite with `cd src-tauri && cargo test`, confirming the pane's article-media, touch-gesture, keyboard and share tests still pass against the restructured article.
- [x] 3.2 Verify the share text does not change: open a text-only covered entry over CDP on the desktop build, take the shared/derived article text and confirm the lead image adds no characters.
- [x] 3.3 Verify end to end with a real feed whose entry carries a `media:thumbnail` and a text-only body (`adb reverse` + a local fixture as described in `AGENTS.md`, or an existing feed in the dev database): the row shows a cover, the reading pane shows it as a lead image, and an entry whose body already contains an image shows no lead image.
