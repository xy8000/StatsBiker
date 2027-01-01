// The shared one-line device-name cell (issue 732, NFR-63). ui/src/lib/ is
// where the repo keeps shared primitives that are not Penpot contract
// components (spinner.css, deviceStatus.ts, linkBars.ts).

import "./nameCell.css";

/** The class defined in nameCell.css. */
export const NAME_CELL_CLASS = "sb-name-cell";

/**
 * Write a device name as a one-line truncated cell and expose the whole text
 * in `title` (the full name stays readable; the accessible name is the text
 * itself and is never shortened). `""` removes the tooltip so an empty slot
 * never carries an empty title.
 */
export function writeNameCell(element: HTMLElement, name: string): void {
  element.classList.add(NAME_CELL_CLASS);
  element.textContent = name;
  if (name === "") {
    element.removeAttribute("title");
  } else {
    element.setAttribute("title", name);
  }
}

/** Clear the truncation for a cell that must wrap again (ListTile opt-in). */
export function clearNameCell(element: HTMLElement): void {
  element.classList.remove(NAME_CELL_CLASS);
  element.removeAttribute("title");
}
