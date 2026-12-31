# ADR e7py: The open connector protocol: version ranges, client identity, published spec and conformance cases

**Status:** Proposed (architect, 2026-12-14) **(Proposal)**. It rests on three customer answers
of 2026-12-14:
- Frage 5tsb A: third-party clients work like `curvyoctl` today. They pair by the owner's
  one-time code, the owner chooses the role, the name is information only, and the safety
  limits are enforced in the connector.
- Frage 438y A: the spec is CC0.
- Frage hp73 B: the spec lives in `curvyo/connector`.

Spec [`1n95`](../../specs/1n95-open-machine-connector/specification.md) slice B. Amends
[ADR 0035](0035-machine-connector-protocol.md) §6 (exact version equality) and
[ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) (the client list) by reader's notes.

*Amended by [ADR 0hq1](0hq1-outputs-from-operations-and-the-held-hand-switch.md), 2026-12-27: `Addons.pins`, an optional field.*

## Context

- Today `PROTOCOL_VERSION = 1` and `Handshake` accepts only `Hello.protocol == 1`. A newer client
  and an older connector cannot talk, even when the client needs nothing new.
- `Message` has no `deny_unknown_fields`, so an older peer ignores new optional fields.
- `connector-io/src/session.rs` already answers a frame it cannot decode with an `Error`
  (`UnknownType` or `Malformed`) and keeps the connection open after `Hello`. Clients already
  fall back on `UnknownType` (`watch.rs`: maintenance, add-ons).
- `Hello { protocol, software, version }` exists, and `software` and `version` are required.
  Nothing records them: `clients.rs` holds the token and the role only.
- The only definition of the wire is `tests/golden_messages.rs`.

Options for versioning:

- **A. Keep exact equality and bump on every change.** Lost: every addition breaks every older
  client.
- **B. A range of major versions in `Hello`, plus a minor number per major (chosen).**
- **C. A list of feature names instead of a minor number.** Lost: the list grows without bound,
  both sides have to keep the names forever, and a number already orders the additions. The
  spec's "capabilities" are a different thing: what a *machine* takes (formats and modes), not
  what the protocol has.

## Decision

1. **The handshake.**
   - `Hello.protocol` stays and now means the **lowest** major the client speaks.
   - `Hello` gains two optional fields: `protocol_max` (absent: equal to `protocol`) and `minor`
     (absent: 0).
   - The connector picks the highest major in both ranges. It answers `Welcome` with three new
     optional fields: `protocol` (absent: 1), `minor` (its minor for that major, absent: 0) and
     `protocol_range: [min, max]`.
   - With no overlap, it sends `Error { code: UnsupportedProtocol, range: [min, max] }` (the
     field `range` is new and optional) and closes, as today.
   - A connector on main today checks `protocol == 1` and ignores the new fields. A new client
     that sends `protocol: 1, protocol_max: 2` therefore keeps working with it, with no retry.
2. **What a minor version may add.** An optional field, a message, or an enum variant.
   - A sender uses an addition only when the peer's minor includes it. The connector knows the
     client's minor from `Hello`, and the client knows the connector's minor from `Welcome`.
   - After `Hello`, an unknown `type` is answered with `UnknownType`, and the connection stays
     open. This is today's behaviour, now a rule for every implementation, with a golden test.
   - Renaming or removing anything, changing a meaning, or changing the framing or security
     needs a new major.
   - A connector speaks every major that a released Curvyo app still uses. Dropping a major is
     its own ADR.
   - Minor 0 of major 1 is the message set at the merge of slice B. Each later addition raises
     the minor by one, and the spec names the minor each message and field came with.
3. **Client identity.**
   - `Hello.software` and `Hello.version` stay required; 1n95 B3 is adjusted, because an old
     client sends them too.
   - When a client pairs, the connector stores them in that client's record (`clients.json`),
     cut to 64 characters with control characters removed, and updates them on every
     authenticated `Hello`.
   - `ListClients` returns them, and the owner's client list in the Machine pane and in
     `curvyoctl clients` shows them.
   - They are **information, not authentication**. No rule reads them: the token and the role
     decide (Frage 5tsb A). An allow-list by name (Frage 5tsb C) gives no security, because the
     name can be forged.
4. **The published spec.** It lives in `docs/protocol/` of `curvyo/connector`, licensed CC0-1.0
   (`docs/protocol/LICENSE`). Until the move of [ADR 72h7](72h7-connector-in-its-own-repository.md)
   it lives in `curvyo-connector-core/protocol/`, and the filter renames that path.
   - `connector-protocol.md` covers the framing (WebSocket over TLS 1.3, one JSON frame per
     message, `ws://` only on loopback, ADR 7xv5), pinning and pairing (SPAKE2 code to token),
     the handshake and the version rules of decisions 1 and 2, every message with its fields and
     minor, the errors, the job state machine, and the roles and locks.
   - `examples/<Message>.json` holds one file per message, written by the golden test. This is
     the machine-readable part.
   - A test fails when a message in `golden_messages.rs` has no section or no example (1n95 B4).
   - A JSON Schema generated by `schemars` lost for now: it is a new dependency, and the schema
     of serde-tagged enums reads worse than the examples. It can be added when a third party
     asks.
5. **The conformance cases.** They live in `conformance/cases/*.jsonl` of `curvyo/connector`,
   licensed CC0-1.0, and are language-neutral.
   - Each line is `{"send": <frame>}` or `{"expect": <frame>}`. Inside an expected frame,
     `"$any"` matches any value and `"$name"` binds a value that later lines reuse (token,
     job id).
   - The runner is `curvyoctl conformance <url> --code <pairing code>`. It plays the client
     against a connector.
   - CI runs it against the fake controller and the virtual GRBL. A test double server that
     breaks one rule must fail it (1n95 B5).
   - A runner that plays the *connector*, to check third-party clients, comes when the first such
     client asks (CLAUDE.md §5, nothing speculative).
6. **What a third-party client may do** is unchanged (Frage 5tsb A):
   - it pairs by the one-time code that the owner issues;
   - it has the role the owner chose and can be revoked;
   - motion needs the owner role and #685's locks;
   - every safety limit is enforced in the connector;
   - nothing leaves the local network.

## Consequences

- The app and the connector can be updated in either order. This is what makes the two
  repositories of ADR 72h7 workable.
- `ErrorCode` stays as it is. `Error` gains an optional `range`, and `Welcome` and `Hello` gain
  optional fields: all of it is additive, and the golden files grow.
- `clients.json` gains two optional fields. Older files load unchanged.
- Each wire PR updates the spec, the examples and, when a rule changes, a conformance case. The
  test of decision 4 enforces the first two.
- **Risk:** a peer sends an addition that the other side's minor lacks. This is mitigated by
  decision 2's rule and by the conformance case "an old-minor client gets no new message".

Note 2026-12-27: ADR [nht4](nht4-machine-tool-table-held-by-the-connector.md) adds three minor messages, `GetToolTable`, `SetToolTable` and `ToolTable`, as additions under decision 2.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md) takes major **2** before this ADR's ranges are built. Refusing a client that cannot name a machine is not an
addition, so it cannot be a minor (decision 2). When the ranges are built, the lowest major is 2.

Note 2026-12-30: ADR [zc4t](zc4t-looping-frame-and-frame-power-in-the-connector.md) adds the optional fields `SubmitJob.looped`, `SubmitJob.replaces` and `Welcome.frame`, the messages `FrameKeep` and `FrameLoopEnd` and the variant `RejectReason::FramePower`. Until the minors are built, `Welcome.frame` is how a client knows them; they become one minor then. Since protocol 2 the capability is per machine: `frame` of the machine's entry in `Machines` (`specs/0177` MM5) instead of `Welcome.frame`.
