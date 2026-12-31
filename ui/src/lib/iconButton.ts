// A native icon button for a chrome slot — the back chevron and the header
// action of cmp / screen-header and cmp / screen-header-phone.
//
// It is a real <button type="button"> in the light DOM: tabbable and
// keyboard-activatable by the browser (Enter and Space fire a click), no
// fill or stroke of its own (base.css resets the native button), sized by
// lib/iconButton.css from the NFR-63 density tokens. The caller owns the
// `click` listener; the accessible name is the button's aria-label and the
// glyph is hidden from assistive technology. The glyph is a catalogue string
// (the chrome text glyphs) or a Node (an inline SVG drawn by the caller).

import "./iconButton.css";

export interface IconButton {
  button: HTMLButtonElement;
  glyph: HTMLSpanElement;
}

export function createIconButton(
  buttonClass: string,
  glyphClass: string,
  label: string,
  glyph: string | Node
): IconButton {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `sb-icon-button ${buttonClass}`;
  button.setAttribute("aria-label", label);

  const glyphEl = document.createElement("span");
  glyphEl.className = `sb-icon-button__glyph ${glyphClass}`;
  glyphEl.setAttribute("aria-hidden", "true");
  if (typeof glyph === "string") glyphEl.textContent = glyph;
  else glyphEl.replaceChildren(glyph);
  button.replaceChildren(glyphEl);

  return { button, glyph: glyphEl };
}
