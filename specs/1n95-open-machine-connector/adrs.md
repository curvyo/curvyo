# ADRs for 1n95 (open machine connector and machine database)

- [72h7](../../docs/adr/72h7-connector-in-its-own-repository.md): the connector crates and `curvyo-dnssd-io` move to
  `curvyo/connector` (MIT OR Apache-2.0, spec CC0) after #685 and the crate edges; precondition is every copyright
  holder's consent; pinned git dependency here. Slices D (edges first), B to J (built there).
- [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md): one database copy and parser in
  `connector-core`, embedded by app and connector; the newer release wins whole over the paired connection. Slice A.
  Supersedes ADR qhxy (PR #685) decisions 3 to 5; its decision 6 is slice F.
- [e7py](../../docs/adr/e7py-open-connector-protocol.md): major range and minor in `Hello`/`Welcome`, client identity as
  information, published spec and conformance cases. Slices B and G.
- Builds on: [0035](../../docs/adr/0035-machine-connector-protocol.md) (protocol),
  [0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md) (`curvyoctl`, client list),
  [0048](../../docs/adr/0048-vectrace-crate.md) (pattern for an external crate),
  [0107](../../docs/adr/0107-desktop-app-starts-a-local-connector.md) (sibling server binary),
  [7xv5](../../docs/adr/7xv5-no-unencrypted-data-on-the-network.md) (TLS, loopback only for `ws://`),
  [g7d3](../../docs/adr/g7d3-machine-type-extension-points-are-descriptor-tables.md) (dialect tables stay in the app).
- Still to write: planner location (slice E), controller kind extension (slice H, one ADR per kind).
