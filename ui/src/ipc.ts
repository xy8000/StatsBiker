// The only file allowed to touch the Tauri IPC surface. Every command the UI
// may call is listed here, with the DTO shape `sb-ipc` serialises.

export interface CapabilitiesDto {
  ble: boolean;
  ant: boolean;
  platform: string;
}

export interface PairedDto {
  deviceId: string;
  control: boolean;
  power: boolean;
  cadence: boolean;
  elapsedMs: number;
}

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
