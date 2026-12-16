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

export abstract class SbElement extends HTMLElement {
  // Attribute names whose presence means boolean true (`disabled`, ...).
  static booleanAttributes: readonly string[] = [];

  #renderQueued = false;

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
    for (const [name, value] of Object.entries(props)) {
      if (value === undefined) continue;
      record[name] = value;
    }
    this.requestRender();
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
