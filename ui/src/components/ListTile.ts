// cmp / list-tile -> ListTile (contract: docs/design-system/
// component-contract.json; master 358 x 72: bg, a 6 px status dot, name
// 13/400 in color.text.primary, meta 11/400 in color.text.secondary,
// status-label 12/600; tokens color.bg.surface, color.status.success,
// color.text.primary, color.text.secondary).
//
// Light DOM, class `.sb-list-tile` on the host. Regions in fixed order
// (NFR-30): status dot, title, meta, trailing status label. render() owns the
// host's children and builds the regions once, then toggles `hidden` — the
// consumer never projects light-DOM children.
//
// Props (the master's layer names in brackets):
//   title   [name]          default the catalogue sample `Workout name`.
//   meta    [meta]          default the catalogue sample; "" hides the line.
//   status  [status-label]  default the catalogue sample `Synced`; "" hides
//                           the label and the dot — a status is a dot plus a
//                           word, never a dot alone (style-guide §20 rule 3).
//   status-busy  boolean attribute: the status is in progress, so the shared
//                busy ring (`.sb-spinner`, ui/src/lib/deviceStatus.ts) sits
//                beside the status word (§20 rule 8; the word keeps meaning).
//   action                  sb-action name. Set => the row is a button
//                           (role="button", tabindex 0; click, Enter and Space
//                           emit one bubbling `sb-action` `{ name: action }`).
//                           Unset (the default) => a plain, inert row.

import "./ListTile.css";
import { t } from "../copy/strings";
import { applyDeviceStatus } from "../lib/deviceStatus";
import {
  SbElement,
  setHiddenIfChanged,
  setSlotText,
  type BoolProps,
  type TextProps
} from "../lib/element";
import { clearNameCell, writeNameCell } from "../lib/nameCell";

interface ListTileParts {
  dot: HTMLSpanElement;
  title: HTMLSpanElement;
  meta: HTMLSpanElement;
  status: HTMLSpanElement;
  statusLine: HTMLSpanElement;
}

export class ListTile extends SbElement {
  static readonly observedAttributes = ["title", "meta", "status", "action", "status-busy", "truncate-title"];
  static override readonly booleanAttributes = ["status-busy", "truncate-title"];

  static override readonly textProps: TextProps = {
    title: t("components.listTile.title"),
    meta: t("components.listTile.meta"),
    status: t("components.listTile.status"),
    action: { initial: "", reflect: "non-empty" }
  };

  static override readonly boolProps: BoolProps = {
    statusBusy: false,
    truncateTitle: false
  };

  declare action: string;
  declare meta: string;
  declare status: string;
  declare statusBusy: boolean;
  declare title: string;
  declare truncateTitle: boolean;

  #parts: ListTileParts | null = null;

  constructor() {
    super();
    this.addEventListener("click", this.onClick);
    this.addEventListener("keydown", this.onKeydown);
  }

  /** Title actually rendered: the prop or the master sample. */
  get displayTitle(): string {
    return this.title || t("components.listTile.title");
  }

  /** True when the tile carries an action and is therefore a button. */
  get activatable(): boolean {
    return this.action !== "";
  }

  protected render(): void {
    this.classList.add("sb-list-tile");
    const parts = this.ensureParts();

    parts.title.textContent = this.displayTitle;
    if (this.truncateTitle) {
      writeNameCell(parts.title, this.displayTitle);
    } else {
      clearNameCell(parts.title);
    }

    setSlotText(parts.meta, this.meta);

    const statusHidden = this.status === "";
    setHiddenIfChanged(parts.status, statusHidden);
    // The shared status line (word + busy ring while the status is in
    // progress; ui/src/lib/deviceStatus.ts, §20 rules 3 and 8): drawn into the
    // persistent host so a re-render keeps the ring node (issue 731).
    applyDeviceStatus(parts.statusLine, { word: this.status, busy: this.statusBusy });
    setHiddenIfChanged(parts.dot, statusHidden);

    if (this.activatable) {
      this.setAttribute("role", "button");
      this.setAttribute("tabindex", "0");
    } else {
      this.removeAttribute("role");
      this.removeAttribute("tabindex");
    }
  }

  private ensureParts(): ListTileParts {
    if (this.#parts) return this.#parts;

    const dot = document.createElement("span");
    dot.className = "sb-list-tile__dot";
    dot.setAttribute("aria-hidden", "true");

    const title = document.createElement("span");
    title.className = "sb-list-tile__title";

    const meta = document.createElement("span");
    meta.className = "sb-list-tile__meta";

    const status = document.createElement("span");
    status.className = "sb-list-tile__status";
    const statusLine = document.createElement("span");
    statusLine.className = "sb-device-status";
    status.append(statusLine);

    this.replaceChildren(dot, title, meta, status);
    this.#parts = { dot, title, meta, status, statusLine };
    return this.#parts;
  }

  private readonly onClick = (): void => {
    if (!this.activatable) return;
    this.emit("sb-action", { name: this.action });
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (!this.activatable || event.repeat) return;
    if (event.key !== "Enter" && event.key !== " " && event.key !== "Spacebar") {
      return;
    }
    event.preventDefault();
    this.emit("sb-action", { name: this.action });
  };
}

if (!customElements.get("sb-list-tile")) {
  customElements.define("sb-list-tile", ListTile);
}
