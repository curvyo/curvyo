import type { LinkEntry } from "@/lib/connectorLink";

/** What `set_send_canonical` takes: the canonical versions the connector reads joined by commas,
 * `""` while unknown (`specs/bkdk` S1b-C36). The session greys a job that needs a version missing
 * from them with "This machine needs a newer connector". */
export function canonicalOf(entry: Pick<LinkEntry, "canonical">): string {
  return (entry.canonical ?? []).join(",");
}
