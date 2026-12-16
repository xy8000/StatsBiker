// The only file allowed to touch the Tauri IPC surface. Every command the UI
// may call is listed here; the DTO types come from the generated module so the
// Rust DTOs in `sb-ipc` stay the single source (Q5 = b).

import type { CapabilitiesDto, PairedDto } from "./ipc.generated";

export type { CapabilitiesDto, PairedDto } from "./ipc.generated";

type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

declare global {
  interface Window {
    __TAURI__?: { core: { invoke: Invoke } };
  }
}

function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const bridge = window.__TAURI__;
  if (!bridge) {
    return Promise.reject(new Error("not running inside the shell"));
  }
  return bridge.core.invoke<T>(command, args);
}

export const capabilities = () => invoke<CapabilitiesDto>("capabilities");

export const pairTrainer = (timeoutMs: number) =>
  invoke<PairedDto>("pair_trainer", { timeoutMs });
