// Keeps the `Link` of a founding with the account whose ticket opened the new group's first
// connection (`specs/yccg-cloud` criterion 133 b): the session cookie can become another person's
// while the founding runs, and a reconnect then fetches that person's ticket. Pure, so
// `tests/foundingPerson.test.ts` covers it.

const hex = (bytes: Uint8Array) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");

export class FoundingLink {
  /** For each group: the account of its first ticketed connection, and of its latest one (`""`
   * without a ticket). */
  private readonly accounts = new WeakMap<object, { first: string; latest: string }>();
  private bound: object | null = null;

  /** A connection of `group` opens with a ticket of `account` (empty: without a ticket). */
  opens(group: object, account: Uint8Array): void {
    const latest = hex(account);
    this.accounts.set(group, { first: this.accounts.get(group)?.first || latest, latest });
  }

  /** The `Link` of `group` is a founding's; `null`: the person pressed Link, for his own account. */
  bind(group: object | null): void {
    this.bound = group;
  }

  /** Whether the `Link` of `group` may go over its latest connection. */
  mayLink(group: object): boolean {
    if (group !== this.bound) {
      return true;
    }
    const known = this.accounts.get(group);
    return known !== undefined && known.latest !== "" && known.latest === known.first;
  }
}
