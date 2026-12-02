/**
 * The dropdown menus are drawn into the document body, not into the component
 * that owns their trigger: a panel inside a row would be clipped by the row and
 * by the list's scroll port, so it is teleported out.
 *
 * That makes `wrapper.find(".row-menu-panel")` useless — these helpers are how
 * the tests reach it. The triggers themselves stay in place and are found
 * through the wrapper as before.
 */

/** The panel that is open now.
 *
 *  A panel is drawn into the body, so one a previous test left open would be
 *  found too; the tests that use these helpers unmount their wrapper, and only
 *  one panel can be open at a time anyway. */
export function menuPanel(): HTMLElement | null {
  return document.body.querySelector<HTMLElement>(".row-menu-panel");
}

export function menuItemButtons(): HTMLButtonElement[] {
  return [
    ...document.body.querySelectorAll<HTMLButtonElement>(".row-menu-item"),
  ];
}

export function menuItemLabels(): string[] {
  return menuItemButtons().map((button) => button.textContent?.trim() ?? "");
}

/** Click the first item whose label starts with `prefix`. */
export function clickMenuItemStartingWith(prefix: string): void {
  const item = menuItemButtons().find((button) =>
    (button.textContent?.trim() ?? "").startsWith(prefix),
  );
  if (!item) {
    throw new Error(
      `no menu item starting with "${prefix}"; the panel offers ${JSON.stringify(menuItemLabels())}`,
    );
  }
  item.click();
}

/** Click a menu item by its label, the way a reader would. */
export function clickMenuItem(label: string): void {
  const item = menuItemButtons().find(
    (button) => (button.textContent?.trim() ?? "") === label,
  );
  if (!item) {
    throw new Error(
      `no menu item "${label}"; the panel offers ${JSON.stringify(menuItemLabels())}`,
    );
  }
  item.click();
}
