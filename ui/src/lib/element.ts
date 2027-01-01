// SbElement — the base class for every light-DOM Web Component of the UI
// (plan §2.4 "Component contract", §3 order 03).
//
// What every component inherits:
//   - light DOM only (no shadow root); the component class `.sb-<kebab>` sits
//     on the host element (the custom element itself);
//   - attributes and properties are one state: an observed attribute assignment
//     is written back to the same-named property (kebab-case -> camelCase),
//     and a property setter reflects its value into the attribute through
//     reflectString / reflectBoolean. Setters must early-return on an unchanged
//     value, which keeps that round trip finite;
//   - render() runs at most once per microtask: any number of property or
//     attribute changes inside one tick coalesce into one requestRender();
//   - emit(name, detail) dispatches one bubbling CustomEvent; the contract's
//     user action is `sb-action` with `{ name }` in detail.

/**
 * How a declared string prop reads its input and reflects it into the DOM.
 * The shapes the hand-written accessors repeated:
 *   - default: a missing value reads as "", the attribute always mirrors the word;
 *   - `trimmed`: a blank or whitespace-only word stores `blank` ("" by default);
 *   - `reflect: "non-empty"`: "" removes the attribute, a word mirrors it;
 *   - `nullable`: a missing value stores `null` instead of "".
 */
export interface TextPropOptions {
  /** attribute name when it is not the prop's kebab-case (`primaryLabel` -> `primary-label`). */
  attr?: string;
  /** the word before any assignment; default "" (null when `nullable`). */
  initial?: string | null;
  /** getter fallback for the empty word (the old `|| DEFAULT_…`). */
  fallback?: string;
  /** a missing (null / undefined) value stores `null` instead of "". */
  nullable?: boolean;
  /** only a non-blank string is stored; a blank input stores `blank` (default ""). */
  trimmed?: boolean;
  /** the word stored for a blank input in `trimmed` mode; default "". */
  blank?: string;
  /** attribute write: "always" (default, "" too), "non-empty" ("" removes it),
   *  "non-null" (only a word is mirrored), "never". */
  reflect?: "always" | "non-empty" | "non-null" | "never";
}

/** A declared string prop: its initial word, or its options. */
export type TextPropDecl = string | TextPropOptions;

/** The string props of one element: property name -> initial word or options. */
export type TextProps = Record<string, TextPropDecl>;

/**
 * How a declared boolean prop reads its input. The shapes the hand-written
 * accessors repeated:
 *   - `"boolean"` (the default): `Boolean(value)`;
 *   - `"strict"`: only `true` is true (`value === true`);
 *   - `"attribute"`: the untyped attribute read — `true`, `""`, `"true"` or the
 *     attribute's own name (a markup-written `<sb-x stale>`) is true;
 *   - `"presence"`: `true`, `""` or `"true"`.
 */
export interface BoolPropOptions {
  /** the value before any assignment; default false. */
  initial?: boolean;
  mode?: "boolean" | "strict" | "attribute" | "presence";
}

/** A declared boolean prop: its initial value, or its options. */
export type BoolPropDecl = boolean | BoolPropOptions;

/** The boolean props of one element: property name -> initial value or options. */
export type BoolProps = Record<string, BoolPropDecl>;

/** Resolve a raw prop assignment into the stored word (or null). */
function textValue(options: TextPropOptions, raw: unknown): string | null {
  if (options.nullable === true) return typeof raw === "string" ? raw : null;
  if (typeof raw !== "string") return options.blank ?? "";
  if (options.trimmed === true && raw.trim() === "") return options.blank ?? "";
  return raw;
}

/** A text word from an untyped caller: anything but a string reads as "". */
export function textWord(value: unknown): string {
  return typeof value === "string" ? value : "";
}

/** A nullable text word from an untyped caller: anything but a string reads as null. */
export function nullableTextWord(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

/** Resolve a raw boolean prop assignment (see BoolPropOptions). */
function boolValue(options: BoolPropOptions, raw: unknown, attr: string): boolean {
  switch (options.mode) {
    case "strict":
      return raw === true;
    case "attribute":
      return raw === true || raw === "" || raw === "true" || raw === attr;
    case "presence":
      return raw === true || raw === "" || raw === "true";
    default:
      return Boolean(raw);
  }
}

export abstract class SbElement extends HTMLElement {
  // Attribute names whose presence means boolean true (`disabled`, ...).
  static readonly booleanAttributes: readonly string[] = [];
  // String props whose getter/setter pair SbElement installs on every
  // instance (see TextPropOptions): one declarative row replaces the
  // hand-written accessor boilerplate every component used to repeat. The
  // class declares the typed property (`declare label: string`).
  static readonly textProps: TextProps = {};
  // Boolean props the same way: `declare checked: boolean` in the class.
  static readonly boolProps: BoolProps = {};

  #renderQueued = false;
  #textValues = new Map<string, string | null>();
  #boolValues = new Map<string, boolean>();

  constructor() {
    super();
    this.#installProps();
  }

  #installProps(): void {
    const ctor = this.constructor as typeof SbElement;
    for (const [prop, decl] of Object.entries(ctor.textProps)) {
      const options: TextPropOptions = typeof decl === "string" ? { initial: decl } : decl;
      this.#textValues.set(prop, options.initial ?? (options.nullable === true ? null : ""));
      Object.defineProperty(this, prop, {
        configurable: true,
        get: () => this.#readText(prop, options),
        set: (raw: unknown) => this.#writeText(prop, options, raw)
      });
    }
    for (const [prop, decl] of Object.entries(ctor.boolProps)) {
      const options: BoolPropOptions = typeof decl === "boolean" ? { initial: decl } : decl;
      this.#boolValues.set(prop, options.initial ?? false);
      Object.defineProperty(this, prop, {
        configurable: true,
        get: () => this.#boolValues.get(prop) ?? false,
        set: (raw: unknown) => this.#writeBool(prop, options, raw)
      });
    }
  }

  #writeBool(prop: string, options: BoolPropOptions, raw: unknown): void {
    const attr = toKebabCase(prop);
    const next = boolValue(options, raw, attr);
    if (next === this.#boolValues.get(prop)) return;
    this.#boolValues.set(prop, next);
    this.reflectBoolean(attr, next);
    this.requestRender();
  }

  #readText(prop: string, options: TextPropOptions): string | null {
    const stored = this.#textValues.get(prop) ?? null;
    if (options.fallback !== undefined && stored === "") return options.fallback;
    return stored;
  }

  /**
   * Seed a declared text prop without going through the setter: a component
   * whose initial word is not a static spec row (the pref rows read their
   * sample from the constructor's catalogue keys) sets it here.
   */
  protected initText(prop: string, value: string | null): void {
    this.#textValues.set(prop, value);
  }

  /**
   * Write the text slots of one render pass: `texts` maps a slot name to its
   * word, and the matching slot of `slots` is hidden when the word is "".
   */
  protected writeSlots<S extends object>(slots: S, texts: Record<string, string>): void {
    const record = slots as Record<string, HTMLElement | undefined>;
    for (const [name, text] of Object.entries(texts)) {
      const slot = record[name];
      if (slot !== undefined) setSlotText(slot, text);
    }
  }

  #writeText(prop: string, options: TextPropOptions, raw: unknown): void {
    const next = textValue(options, raw);
    if (next === this.#textValues.get(prop)) return;
    this.#textValues.set(prop, next);
    this.#reflectText(prop, options, next);
    this.requestRender();
  }

  #reflectText(prop: string, options: TextPropOptions, next: string | null): void {
    const mode = options.reflect ?? (options.nullable === true ? "never" : "always");
    if (mode === "never" || next === null) return;
    const attr = options.attr ?? toKebabCase(prop);
    if (next === "" && mode === "non-empty") {
      this.removeAttribute(attr);
      return;
    }
    this.reflectString(attr, next);
  }

  connectedCallback(): void {
    this.requestRender();
  }

  attributeChangedCallback(
    name: string,
    oldValue: string | null,
    newValue: string | null
  ): void {
    if (oldValue === newValue) return;
    this.writeAttributeToProperty(name, newValue);
    this.requestRender();
  }

  /** Queue exactly one render for the next microtask. */
  requestRender(): void {
    if (this.#renderQueued) return;
    this.#renderQueued = true;
    queueMicrotask(() => {
      this.#renderQueued = false;
      this.render();
    });
  }

  /** Render the light DOM from the current props; one call per microtask. */
  protected abstract render(): void;

  /** Dispatch one bubbling contract event (`sb-action` carries `{ name }`). */
  emit<T>(name: string, detail?: T): void {
    const init: CustomEventInit<T> = { bubbles: true, composed: true };
    if (detail !== undefined) init.detail = detail;
    this.dispatchEvent(new CustomEvent<T>(name, init));
  }

  /**
   * Assign a props object to the component: every known key goes through its
   * typed property setter (so the attribute reflects it) and all changes land
   * in one batched render. Undefined values are skipped.
   */
  applyProps(props: Record<string, unknown>): void {
    const record = this as unknown as Record<string, unknown>;
    let changed = false;
    for (const [name, value] of Object.entries(props)) {
      if (value === undefined) continue;
      const before = record[name];
      record[name] = value;
      // Reading before/after covers declared text/bool props, hand-written
      // setters (which early-return on an unchanged value) and plain fields
      // alike: a poll that re-assigns identical props neither renders nor
      // reparents a child's busy ring.
      if (record[name] !== before) changed = true;
    }
    if (changed) this.requestRender();
  }

  /** Reflect a string property into its attribute without echoing back. */
  protected reflectString(attribute: string, value: string): void {
    if (this.getAttribute(attribute) === value) return;
    this.setAttribute(attribute, value);
  }

  /** Reflect a boolean property into an attribute's presence. */
  protected reflectBoolean(attribute: string, value: boolean): void {
    if (this.hasAttribute(attribute) === value) return;
    this.toggleAttribute(attribute, value);
  }

  private writeAttributeToProperty(name: string, value: string | null): void {
    const prop = toCamelCase(name);
    const record = this as unknown as Record<string, unknown>;
    if (!(prop in this)) return;
    const booleans = (this.constructor as typeof SbElement).booleanAttributes;
    record[prop] = booleans.includes(name) ? value !== null : value ?? "";
  }
}

/** `max-width` -> `maxWidth` (the attribute/property name bridge). */
export function toCamelCase(name: string): string {
  return name.replace(/-([a-z0-9])/g, (_match, char: string) => char.toUpperCase());
}

/** `primaryLabel` -> `primary-label` (the property/attribute name bridge). */
export function toKebabCase(name: string): string {
  return name.replace(/[A-Z]/g, (char: string) => `-${char.toLowerCase()}`);
}

// ---- write-on-change DOM helpers -----------------------------------------
//
// The live ride screen polls at 10 Hz (POLL_INTERVAL_MS), so a graph re-render
// runs up to ten times a second. Every unconditional `textContent = …` or
// `setAttribute(…)` replaces a text node or queues a mutation even when the
// value is the value already on screen: on the window switch that meant the
// button's child text node was replaced 10 times a second, so a click whose
// press and release fell on two sides of a poll could land on a target that
// no longer existed (operator report 2026-12-20: the switch reacted only about
// every tenth press). These helpers make a render pass write nothing when
// nothing changed.

/** Set `element.textContent` only when the rendered text differs. */
export function setTextIfChanged(element: HTMLElement, text: string): void {
  if (element.textContent !== text) element.textContent = text;
}

/** Set an attribute only when its current value differs. */
export function setAttributeIfChanged(element: Element, name: string, value: string): void {
  if (element.getAttribute(name) !== value) element.setAttribute(name, value);
}

/** Remove an attribute only when it is present. */
export function removeAttributeIfPresent(element: Element, name: string): void {
  if (element.hasAttribute(name)) element.removeAttribute(name);
}

/** Toggle the `hidden` property only when it differs. */
export function setHiddenIfChanged(element: HTMLElement, hidden: boolean): void {
  if (element.hidden !== hidden) element.hidden = hidden;
}

/** Write one text slot: an empty word hides the slot, a word shows it. */
export function setSlotText(slot: HTMLElement, text: string): void {
  slot.hidden = text === "";
  slot.textContent = text;
}

/** Add or remove one class only when its presence differs. */
export function setClassIfChanged(element: Element, name: string, on: boolean): void {
  if (element.classList.contains(name) !== on) element.classList.toggle(name, on);
}

/** One row of a keyed child list: its identity key, a content signature and the builder. */
export interface KeyedRow {
  readonly key: string;
  readonly signature: string;
  build: () => HTMLElement;
}

/**
 * Keyed child reconcile: keep a child when its key and signature match (never
 * moving or rebuilding it), replace a child whose signature changed, build a
 * child for a new key, and drop children whose key vanished. Each built child
 * is stamped with `data-row-key` / `data-row-signature`.
 *
 * A poll that re-renders a list must not re-attach an unchanged row: moving a
 * node in the DOM restarts its CSS animations (issue 731), so a busy ring
 * inside a kept row would flicker.
 */
export function reconcileKeyedChildren(host: HTMLElement, rows: readonly KeyedRow[]): void {
  const existing = Array.from(host.children) as HTMLElement[];
  const byKey = new Map<string, HTMLElement>();
  for (const child of existing) {
    const key = child.dataset.rowKey;
    if (key !== undefined) byKey.set(key, child);
  }
  const wanted: HTMLElement[] = [];
  for (const row of rows) {
    const found = byKey.get(row.key);
    byKey.delete(row.key);
    if (found !== undefined && found.dataset.rowSignature === row.signature) {
      wanted.push(found);
      continue;
    }
    const node = row.build();
    node.dataset.rowKey = row.key;
    node.dataset.rowSignature = row.signature;
    wanted.push(node);
  }
  for (const child of existing) {
    if (!wanted.includes(child)) child.remove();
  }
  for (let i = 0; i < wanted.length; i += 1) {
    const node = wanted[i]!;
    if (host.children[i] === node) continue;
    host.insertBefore(node, host.children[i] ?? null);
  }
}
