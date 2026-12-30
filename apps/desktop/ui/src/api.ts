import type { ChangeRecord } from "../../../../contracts/typescript/ChangeRecord";
import type { CleanupReport } from "../../../../contracts/typescript/CleanupReport";
import type { Config } from "../../../../contracts/typescript/Config";
import type { ErrorReport } from "../../../../contracts/typescript/ErrorReport";
import type { Finding } from "../../../../contracts/typescript/Finding";
import type { GameEvent } from "../../../../contracts/typescript/GameEvent";
import type { GameProfile } from "../../../../contracts/typescript/GameProfile";
import type { Optimization } from "../../../../contracts/typescript/Optimization";
import type { Profile } from "../../../../contracts/typescript/Profile";
import type { Snapshot } from "../../../../contracts/typescript/Snapshot";
import type { StartupEntry } from "../../../../contracts/typescript/StartupEntry";
import type { SystemInfo } from "../../../../contracts/typescript/SystemInfo";

/** Commands of `apps/desktop/src/main.rs`: arguments and result. */
interface Commands {
  system_info: [undefined, SystemInfo];
  diagnose: [undefined, Finding[]];
  optimizations: [undefined, Optimization[]];
  profiles: [undefined, Profile[]];
  apply: [{ id: string }, ChangeRecord | null];
  history: [undefined, ChangeRecord[]];
  restore: [{ record: string; force: boolean }, ChangeRecord];
  startup_entries: [undefined, StartupEntry[]];
  set_startup: [{ id: string; enabled: boolean }, ChangeRecord | null];
  scan_cleanup: [{ kinds: string[] }, CleanupReport[]];
  clean: [{ kinds: string[] }, CleanupReport[]];
  games: [undefined, GameProfile[]];
  set_game: [{ game: GameProfile }, null];
  remove_game: [{ process: string }, null];
  games_watch_start: [undefined, null];
  games_watch_stop: [undefined, null];
  get_config: [undefined, Config];
  set_setting: [{ name: string; value: string }, Config];
  update_ready: [undefined, string | null];
  update_restart: [undefined, null];
  translations: [undefined, Record<string, string>];
  monitor_start: [undefined, null];
  monitor_pause: [undefined, null];
  monitor_resume: [undefined, null];
}

interface Events {
  snapshot: Snapshot;
  game: GameEvent;
  game_watch_failed: ErrorReport;
  update_ready: string;
}

interface AppWindow {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  close(): Promise<void>;
}

declare global {
  interface Window {
    __TAURI__: {
      core: { invoke(command: string, args?: unknown): Promise<unknown> };
      event: {
        listen(event: string, handler: (event: { payload: unknown }) => void): Promise<() => void>;
      };
      window: { getCurrentWindow(): AppWindow };
    };
  }
}

export function call<K extends keyof Commands>(
  command: K,
  ...args: Commands[K][0] extends undefined ? [] : [Commands[K][0]]
): Promise<Commands[K][1]> {
  return window.__TAURI__.core.invoke(command, args[0]) as Promise<Commands[K][1]>;
}

export function listen<K extends keyof Events>(
  event: K,
  handler: (payload: Events[K]) => void,
): Promise<() => void> {
  return window.__TAURI__.event.listen(event, ({ payload }) => handler(payload as Events[K]));
}

export function appWindow(): AppWindow {
  return window.__TAURI__.window.getCurrentWindow();
}

export function isErrorReport(error: unknown): error is ErrorReport {
  return typeof error === "object" && error !== null && "code" in error && "message" in error;
}
