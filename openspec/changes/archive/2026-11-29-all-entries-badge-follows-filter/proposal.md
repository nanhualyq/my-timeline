## Why

The "All entries" row's badge always reports the whole library, even though the
list under it is filtered. On the unread filter — the filter every list opens on
— the badge therefore names a figure the list never shows: a reader with 12,000
stored entries and 40 unread sees `40` in the header's progress line and `12000`
on the row. Two numbers for the same list make the badge look broken, and it
cannot be read as "how much is in here".

## What Changes

- The "All entries" badge follows the list's current filter: on the unread
  filter it shows the library's unread entries, on the all-entries filter the
  library's total, read and unread alike.
- The badge stays hidden when the figure it would show is zero, so a fully read
  library shows no badge under the unread filter (and still shows the total
  under the all-entries filter).
- The badge keeps describing the whole library under whichever filter the
  "All entries" row will use, whichever feed or folder is currently selected.
  While the Starred view is selected it follows the retained filter, which is
  the filter "All entries" returns to.
- Feed, folder, and Starred badges are unchanged: a feed's and a folder's badge
  keeps counting unread entries, and the Starred badge keeps counting every
  starred entry, because the Starred view has no unread filter.
- No new backend command or field: the two figures already arrive together in
  `entry_counts`, so the row switches between them without an extra round trip.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rss-reader`: the "All entries" sidebar badge reports the count matching the
  current filter rather than the stored total unconditionally, including when it
  is hidden.

## Impact

- `src/App.vue`: the value passed to the sidebar becomes filter-aware, derived
  from the entry counts already held.
- `src/components/Sidebar.vue`: the `allCount` prop changes meaning to "the count
  the All entries row shows"; its rendering and hide rule stay as they are.
- `src/__tests__/sidebar.spec.ts`, `src/__tests__/app.spec.ts`: badge
  expectations per filter, plus the fully read library case.
- `openspec/specs/rss-reader/spec.md`: the badge requirement and its scenarios
  are replaced by the filter-aware wording.
- No Rust, IPC, database, or persisted-state change.
