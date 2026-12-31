// Tells the other open forms of a connector that one of them applied, so that they read its setup
// again (`specs/0177` criterion 58). No React and no `@/` import, so the tests load it without a
// bundler.

const forms = new Map<string, Set<() => void>>();

/** Follows the Applies on the connector `key`; returns how to stop. */
export function followApplies(key: string, reread: () => void): () => void {
  const set = forms.get(key) ?? new Set<() => void>();
  forms.set(key, set.add(reread));
  return () => {
    set.delete(reread);
    if (set.size === 0 && forms.get(key) === set) forms.delete(key);
  };
}

/** An Apply on `key` was taken: every follower but the one that applied reads again. */
export function announceApplied(key: string, applied: () => void): void {
  for (const reread of forms.get(key) ?? []) if (reread !== applied) reread();
}
