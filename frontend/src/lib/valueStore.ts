// One value outside React state, for what changes on every pointer move: only the components
// that subscribe render when it changes, not the tree that owns the setter.

/** A value with subscribers, in the shape `useSyncExternalStore` reads. */
export interface ValueStore<T> {
  get: () => T;
  /** Replaces the value and tells the subscribers; a value `same` as the held one changes nothing. */
  set: (next: T) => void;
  subscribe: (listener: () => void) => () => void;
}

/** A store that holds `initial`; `same` says when a new value is the held one (default: identity). */
export function createValueStore<T>(initial: T, same: (a: T, b: T) => boolean = Object.is): ValueStore<T> {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set: (next) => {
      if (same(value, next)) return;
      value = next;
      for (const listener of [...listeners]) listener();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

/** Whether two flat records (or `null`) hold the same fields with the same values. */
export function sameFields<T extends object>(a: T | null, b: T | null): boolean {
  if (a === b) return true;
  if (a === null || b === null) return false;
  const keys = Object.keys(a) as (keyof T)[];
  return keys.length === Object.keys(b).length && keys.every((key) => Object.is(a[key], b[key]));
}
