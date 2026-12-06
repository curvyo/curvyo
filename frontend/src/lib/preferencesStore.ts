/**
 * The page's copy of `preferences.toml` (`specs/0175-editing-basics` criterion 19), over a host
 * that only moves text: read once, the defaults on any failure, a failed write keeps the choice
 * for this run only.
 */

/** The two host commands, as `platform/host`'s `invoke` serves them. */
export type HostInvoke = <T>(command: string, args?: { text: string }) => Promise<T>;

export interface PreferencesStore {
  /** Reads the file once; a missing or unreadable file means every preference at its default. */
  ready: () => Promise<void>;
  /** The kept text, `null` when the defaults apply. */
  text: () => string | null;
  /** Keeps `newText` and writes it; a failed write is swallowed. */
  store: (newText: string) => void;
}

export function createPreferencesStore(invoke: HostInvoke): PreferencesStore {
  let kept: string | null = null;
  let loading: Promise<void> | null = null;
  return {
    ready: () => {
      loading ??= invoke<string | null>("read_preferences_file").then(
        (read) => {
          kept = read;
        },
        () => {
          kept = null;
        },
      );
      return loading;
    },
    text: () => kept,
    store: (newText) => {
      kept = newText;
      invoke("write_preferences_file", { text: newText }).catch(() => undefined);
    },
  };
}
