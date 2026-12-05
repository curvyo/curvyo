# 0170 QR studio: UX notes

ux-engineer, 2026-12-04. **Revision 2** (same day): aligned with the lead's decisions in
`specification.md` (criteria 1 to 50, S1 to S9, Fragen 503 to 508 with their defaults) and the contract of
ADR 0108 (`adrs.md` Q1 to Q12). Revision 1's open questions are decided (section 18); where a sentence or a
field list here differs from a criterion, **the criterion wins** and the lead tells the UX engineer.
**Revision 3** (same day): slices 4 and 5 are Ready; sections 15 (Checks) and 16 (series) are full notes
against criteria 51 to 72, `adrs.md` items 13 to 28, the ADR 0108 slice 4 amendment and ADR 0111.

Covers milestone P0 of the customer concept of 2026-12-04 (slices 1 to 3: structured content types,
Encoded content, Edit raw, the help line) and slices 4 (scan checks, section 15) and 5 (serial codes,
section 16) in full. Written against `specs/0144-qr-and-barcodes/ux-notes.md` (sections 3 to 5, 10,
11.4, 12, 13), `specs/0151-generator-ui-polish/ux-notes.md` (section 4, P4.5), `docs/design-system.md`
(rows "QR code block", "Barcode block", "Multi-line text field", "Text field", "Inline confirm", "Armed
action", "No popups in the properties panel", "Hidden, not disabled", "No solution outline"),
[`docs/ui-elements.md`](../../docs/ui-elements.md) (§0 Copy and Icon rule, §4, §6, §7, §10 to §12, §15 to
§17) and the built `GeneratorBlock.tsx` and `InlinePickList.tsx`.

Rules applied: no popup in the panel (pick lists open inline, dates are typed), hidden not disabled, no
notice after a success, tokens only (no new colour, no new token), every button with a symbol, all copy
English, sentence case, no emoji. How to operate a control goes into its tooltip (ui-elements §0 Copy,
Frage 458 A); the help line of each type (section 3.6) is the customer's criterion (S2, criterion 10).
Every choice not fixed by a criterion or a decided Frage is **(Proposal)**, vetoable at the demo.

Words: **type** = the content type; **form** = the rows a type shows; **payload** = the encoded bytes
(`content`, ADR 0108 Q3); **entry** = one item of a repeated part (one phone number of a contact).

## 1. Where it lives

- **Style tab, Generator block of a QR code, group "Content"**, after the preset row and the Symbology
  group (`0144` 11.4, `0151` P1), before Size. Rows top down: **Type** (section 2), the **form** of the
  type (sections 5 to 7), the **problem lines** that belong to no field (capacity, large code; section
  9), the **help line** (3.6), the **Encoded content** foldout (section 8). Nothing else in the block moves.
- **QR code only** (Frage 505 A): 1D codes keep their one-line Content field (`0144` 11.6), Data Matrix
  its multi-line field.
- **The pending block** (`0151` section 4) shows the same group: the maker picks a type and fills the
  form before placing; the ghost follows the payload on every keystroke; type and fields are remembered
  with the other values (`0151` 4.5); the reset slot leads back to URL `https://example.com`.

## 2. The Type pick

- **Row:** the panel row grid, label "Type" (60px; the group heading says "Content"), then the **pick
  list** button (`InlinePickList`, 176 x 28): the type's symbol 16px, its name, the chevron 12px.
  Accessible name "Content type, Contact". The list opens **inline under the row, 244px wide**, pushing
  the rows below (ui-elements §12); no popup. In contract terms it is a `Choice` of up to 24 options with
  `group` and `detail` (ADR 0108 decision 5), drawn as a pick list because it has more than eight.
- **Rows** 28px (36 coarse): symbol 16px, name 14px, the **format** as the muted `detail` at the right (it
  names the convention, the concept's "target network and format clearly visible"). The chosen row has the
  List row "selected" look (`--value-fill` and the 3px bar, `aria-selected="true"`).
- **Groups** with a non-focusable caption (11px muted, 24px; the options sit in `role="group"`s named by
  the caption) **(Proposal)**. Rows appear with their slice: slice 1 lists Text, URL, Phone, Email and SMS
  in criterion 1's order; the full table below is the order from slice 3 on.

| Group | Type | Symbol (Lucide) | Detail | Slice |
|---|---|---|---|---|
| Basics | Text | `Type` | plain text | 1 |
| | URL | `Link` | `https://` | 1 |
| | Wi-Fi | `Wifi` | `WIFI:` | 2 |
| Contact | Contact | `Contact` | vCard | 2 |
| | Phone | `Phone` | `tel:` | 1 |
| | Email | `Mail` | `mailto:` | 1 |
| | SMS | `MessageSquare` | `sms:` | 1 |
| Events and places | Calendar | `CalendarDays` | iCalendar | 3 |
| | Location | `MapPin` | `geo:` or map link | 2 |
| Payments | Payment | `Landmark` | EPC QR, SEPA | 3 |
| | Crypto | `Coins` | `bitcoin:` (BIP-21) | 3 |
| Links and data | Social | `AtSign` | profile link | 3 |
| | Media | `Play` | link | 3 |
| | File | `FileText` | link | 3 |
| | Product | `Package` | GTIN, GS1 link | 3 |
| | Smart home | `House` | link | 3 |
| | JSON | `Braces` | JSON | 3 |

  No brand glyphs (Social, Crypto, Media): a logo is a trademark and Lucide has none to rely on.
- **Keys:** Enter or Space opens with focus on the chosen row (scrolled into view); Up, Down, Home, End
  move over options (captions skipped); **a printable key jumps to the next option starting with that
  letter** ("s" walks SMS, Social, Smart home); Enter, Space or a press picks; Escape closes and returns
  focus to the button; Tab closes. No search field (17 rows with type-ahead).
- **After a pick** the list closes and focus goes to the **first field of the new form** **(Proposal)**;
  picking the current type closes the list and changes nothing. One step "QR code: Content type".
- **Raw text** is not a row: it is the state of an old code, of a code back from another symbology, and
  of a raw edit no type reads back (section 4). The button then reads "Raw text" with `FileCode`, no row
  is selected.
- **Several codes selected** with different types: the button reads "Mixed" (`--field-placeholder`), no
  form, no Encoded content; a pick switches each code to that type (section 4.1 for each).

## 3. Rules for every form

### 3.1 Fields

- **One-line field:** the Text field (28px, white, 1px `--field-border`, 5px, 14px, 244px wide) with its
  **label inside the left edge** (12px `--panel-muted-fg`, measured, text starts 8px after it), the
  `NumberField` anatomy applied to text (ui-elements §10, the machine settings rows). One column, so long
  labels ("Organisation") and long values both fit; 8px between rows. A unit sits inside the right edge
  ("°", "EUR", "BTC"); numbers are right-aligned and tabular.
- **Input hints** (ADR 0108 `TextInput`): `Url`, `Email`, `Phone` set the field's `inputmode` and
  `autocomplete="off"`; `Decimal` right-aligns with tabular figures; `Date` and `Time` take the typed
  forms the generator parses (`24.12.2026`, `5pm`) and the generator writes the ISO text back at commit
  (the one exception to "fields keep what was typed", ADR 0108 decision 5); `Secret` is the masked field
  of 3.4. No date picker popup: a date is typed (the panel has no popups; criterion 19's "picker" is read
  as this typed field).
- **Multi-line field** (Text, Message, Body, Note, Description, JSON): the `0144` multi-line field (one
  line growing to five, then scrolling inside), its label as a 12px muted caption above it (16px, 4px
  gap; the "Burns" row precedent), Ctrl+Enter commits. JSON and the raw editor use `font-mono` 12px.
- **Choice of two to four named states** (Mode, Format, Reference or Message): a segmented control
  (`ToggleGroup`, ui-elements §7), four long names in two rows of two 122px cells (the `0144` rule);
  longer open lists (Platform, Map, Time zone): a labelled pick list row as in section 2.
- **On/off** (Hidden network, All day, Validate): a toggle button 244 x 28 with symbol (ui-elements §6).
- **Keys** as the house text field: Enter commits and returns focus to the canvas, Tab commits and moves
  on, a press elsewhere commits, Escape restores the stored value and writes nothing; every key typed
  stays in the field. **Every keystroke previews** the code and the Encoded content; one undo step per
  field when focus leaves (S5).
- **Fields keep exactly what the maker typed** (criterion 11a): spaces, case, a missing scheme, a pasted
  phone format; only Encoded content shows the normalised bytes; a rebuild never rewrites a field. A
  change of meaning is never silent: it is a **fix button** in a problem line (3.2).
- **Placeholders:** a required field may show **one example of its format** where it is not obvious
  (precedent "Server address"): "+49 30 1234567", "2026-12-24", "17:00", "52.52". An empty **optional**
  field shows "Optional" in `--field-placeholder`, or, where a criterion asks the field to say something,
  that text (File Label: "Layer name, not in the code"). Required fields are not marked; their error
  names them.
- **Tooltips** (side left, 400ms) carry one-sentence helper texts a field needs ("Link only: a picture
  inside the code would not fit.", criterion 20). No helper line under a field.

### 3.2 Problems: error, warning, info

| Tier | When (criterion 11c, Frage 506 A) | Look | Code on the canvas |
|---|---|---|---|
| **Error** | the payload cannot be built or would certainly fail: a required field empty, a value out of range, a character the format cannot carry, a failed checksum (IBAN, crypto address, GTIN), too long | the `0144` section 5 line under **its field**: 2px `--field-invalid` border, `aria-invalid`, `TriangleAlert` 12px and 12px `--field-invalid` text, `aria-describedby`, announced politely once, lasting, rows below move | the last valid geometry in the **No solution outline** (`0144` section 5); the typed values are stored; **no export is blocked** |
| **Warning** | built but may not work everywhere: no country code, WEP, credentials in a link, `http`, JSON that does not parse, a bad email address | the Colours contrast-line look under its field: `TriangleAlert` 12px, 12px `--toolbar-icon` text, `role="status"`, no `aria-invalid`, lasting | drawn as asked |
| **Info** | a fact worth knowing, nothing wrong: an SMS over 160 characters, a large code (criterion 23) | 12px `--panel-muted-fg`, `Info` 12px, `role="status"` | drawn as asked |

- Lines appear **at commit**, never while typing, and go at the commit that fixes them. The sentence
  names the rule and, where one exists, the fix; **never the content** (S3, S5). One line per field; an
  error outranks a warning, a warning an info.
- **Fix button** (criteria 3, 8, 29, 40): a 12px text link (ui-elements §4, `--editor-accent`) at the end
  of the line, a real `<button>`: "Use https://", "Use a decimal point", "Set to M", "Use the URL type".
  Its press writes the fix, one step named by the field ("QR code: URL"), and focus stays in the field.

### 3.3 Required fields and their error sentences

Where a criterion gives the sentence it is used as is ("Enter a name or an organisation", "Year needed
for vCard 3.0", "Check digits do not match", "Mainnet addresses only", "Use a decimal point", "Ambiguous:
pick before or after the change"); the rest **(Proposal)**: "Enter a link.", "Enter a network name.",
"Enter a password.", "Enter a number.", "Enter an email address.", "Enter a title.", "Enter a start
date.", "Enter a latitude.", "Enter a longitude.", "Enter the recipient's name.", "Enter an IBAN.",
"Enter an address." (Crypto, Smart home), "Enter a profile.", "Enter a GTIN.", "Enter a text to encode."
(Text, JSON; the `0144` sentence).

### 3.4 Sensitive fields and the S1 line

> **Changed 2026-12-05 (customer review of #574), see section 20.** The S1 line ("Stored in this document and shared with it.") is removed; masking, Show and Copy stay.

- **Wi-Fi password** (criterion 15): the field is masked (`Secret` hint) with a **Show** icon button
  inside its right edge (24 x 24, `Eye` / `EyeOff`, `aria-pressed`, name and tooltip "Show password" /
  "Hide password"). The same Show governs the **Encoded content**, which masks the password as
  `••••••••` while it is off; Copy copies the real text; **Edit raw turns Show on** (8.2). Show is view
  state: not stored, off again when the code is deselected. It differs from the library's Access token
  row ("no Show") on purpose: this password ends up printed on a sign and the maker must be able to check
  it; the token is a credential that never leaves the key store.
- **The S1 line**, last line of the Wi-Fi, Payment and Crypto forms, 12px muted (the Access token
  statement precedent): **"Stored in this document and shared with it."** It is true because the fields
  are plain text in the document's record and travel wherever the document goes: save, recovery copy, a
  share, a workspace room the maker joined (end-to-end encrypted sync), and a preset when the maker keeps
  the content (S1). Nothing is stored anywhere else (logs, notices, history labels, the library index,
  preferences). No sentence claims "secure" or "nothing leaves the machine". **(Proposal**, a reading of
  S1's "the form says so in one line": these three forms, not every form.)
- **Presets** (criterion 11b): for Wi-Fi, Payment and Crypto the "Keep the content" checkbox of Save as
  preset (`0151` P4.5) starts **off** (then the preset stores styles only, no type, fields or payload); a
  preset row's line 2 never shows a password (it shows the network name).

### 3.5 Units and ranges

Coordinates in decimal degrees, at most 6 decimals ("°", criterion 28); amounts in the currency of the
format ("EUR" two decimals, "BTC" up to 8, no exponent); dates `YYYY-MM-DD`, times 24-hour `HH:MM`; byte
counts as "47 / 2331 bytes" (criterion 9; no thousands separator, as the "too long" sentence).

### 3.6 The help line

> **Changed 2026-12-05 (customer review of #574), see section 20.** The help line is removed: no scanner sentence and no type sentence under a form. The rest of this section is history.

- One block **under the form** (criterion 10), 12px `--panel-muted-fg`, no glyph, not a live region,
  wrapping in 244px; the Type button's `aria-describedby` points to it.
- **First sentence, the scanner sentence (S2):** "A scanner may offer to <act>." then **"What happens
  depends on the scanner app and the phone."** Never "will", "opens", "pays", "connects", "runs",
  "guaranteed", "secure", "verified".
- **Then the type's own sentence** where a criterion gives one (Payment, Crypto, Social, File, Smart home,
  Wi-Fi, Product; the tables of section 5).
- For **Raw text** the act is what the payload reads as (`read`, ADR 0108 Q2): "Reads as a link. A
  scanner may offer to open it. ..."; nothing recognised: "A scanner may show this text. ...".

## 4. Type switch, old codes, Raw text

### 4.1 The switch

- **One step "QR code: Content type"**; Size, Modules, Finder, Error correction, Logo, Colours, Advanced,
  fill, stroke, operations and the layer name are untouched (S7). The centre stays (`0144` section 9).
- **Fields of every type used on the code are kept and saved** (criterion 11a, ADR 0108 Q3: each type its
  own keys), so a type picked again shows them as they were; only the current type is encoded.
- **A fresh form** (a type never filled on this code) is filled from the current payload when the new
  type reads it (`read`): Raw text `WIFI:T:WPA;S:Cafe;P:...;;` picked as Wi-Fi fills Network name,
  Security and Password; `https://...` picked as URL fills the link. Otherwise it starts at the type's
  defaults (Wi-Fi Security WPA/WPA2/WPA3, Contact vCard 3.0, Location Geo link, Payment EPC 002, Product
  Web page) and empty fields **(Proposal)**.
- **A switch to an empty form** leaves the code in that type's error state: the required field's error
  line shows at once, the canvas keeps the last valid code in the No solution outline until the maker
  types (a placeholder payload would put invented data into a real code).

### 4.2 Old codes

- A QR code saved before this feature opens as **Raw text**, its bytes and look exactly as stored
  (criterion 8). Nothing is converted on open or save.
- **URL suggestion** (criterion 8): when the Raw text is a valid URL, an info line (3.2 look) under the
  field: "Looks like a URL." with the fix button **"Use the URL type"**, offered only when the URL type
  writes the same bytes; otherwise the line reads "Looks like a URL. The URL type would change its
  bytes." with no button. The press is one step "QR code: Content type".
- **Import into the form** (criterion 24): when the Raw text begins with `BEGIN:VCARD` (or in Edit raw of
  a Contact), a secondary button **Import into the form** (`FileInput`, 244 x 28) under the field. A press
  that places every line makes the code a Contact with the fields filled, one step. If lines cannot be
  placed, nothing converts and the button is replaced in place by a block (the Inline confirm surface,
  no destructive action): "3 lines not kept: X-ABC, KEY, X-FOO." (property names, never values) and one
  button **Keep raw text** (`Check`, focused) that closes the block **(Proposal**, a reading of criterion
  24's "cancelled unless the maker chooses Keep raw text": no silent loss, no forced import).
- A new code from the Generators bar is **URL, `https://example.com`**: the same bytes, version and ghost
  as `0144` section 2 (criterion 1).

### 4.3 Raw text

The form is the `0144` multi-line Content field, accessible name "QR code content"; no Encoded content
foldout (the field is the content); the capacity line and the byte count as section 9.

## 5. The forms

Field rows top down; "req." marks the fields an empty value is an error for (not shown to the maker).
Under each table: the help line (3.6), errors (E), warnings (W), infos (I). Sentences quoted from a
criterion carry its number.

### 5.1 Text (criterion 2)

The `0144` multi-line field, caption "Text". Help: "A scanner may show this text." E: "Enter a text to
encode."

### 5.2 URL (criterion 3)

| Row | Element | Notes |
|---|---|---|
| URL | one-line, `Url`, req., placeholder "https://example.com" | IDN shown as typed; Punycode and percent-encoding visible in Encoded content |

Help: "A scanner may offer to open this address." E: no scheme, with the fix "Use https://" (3); "This
is not a complete link." W: `javascript:`, `data:`, `vbscript:`, `file:` "Some scanners may run or open
this directly" (3); `http` "Not encrypted" (3); a user name or password inside the link.

### 5.3 Phone and SMS (criteria 4, 6)

| Row | Element | Notes |
|---|---|---|
| Number | one-line, `Phone`, req., placeholder "+49 30 1234567" | spaces, dashes, dots and brackets left out of the payload only |
| Message (SMS) | multi-line, optional | |

Help: Phone "A scanner may offer to call this number."; SMS "A scanner may offer to write this text
message." E: no digit at all. W: fewer than 3 or more than 20 digits; no country code ("Without a
country code the number works in one country only."). I (SMS): over 160 characters "May send as several
messages" (6).

### 5.4 Email (criterion 5)

| Row | Element | Notes |
|---|---|---|
| To | one-line, `Email`, req. unless Subject or Body is filled | several addresses, comma separated |
| Cc, Bcc | one-line, `Email`, optional | in More fields (6.3 look) **(Proposal)** |
| Subject | one-line, optional | |
| Body | multi-line, optional | line breaks encoded as `%0D%0A` |

Help: "A scanner may offer to write this email." E: To empty with nothing else. W: a bad address,
naming the entry ("Address 2 is not an email address.").

### 5.5 Wi-Fi (criteria 13 to 15)

| Row | Element | Notes |
|---|---|---|
| Network name | one-line, req. | 1 to 32 bytes |
| Security | four choices in two rows of two 122px cells: **WPA/WPA2/WPA3 \| WPA3 only** / **WEP \| None**, default WPA/WPA2/WPA3 | accessible names "WPA, WPA2 or WPA3 personal", "WPA3 only (SAE)" |
| Password | one-line, `Secret`, Show (3.4), req. | hidden with None (value kept) |
| Hidden network | toggle button, `WifiOff`, off | |
| (S1 line) | 3.4 | |

Help: "A scanner may offer to join this network. What happens depends on the scanner app and the phone.
Reading WPA3 depends on the phone and the scanner." (15). E: SSID length; WPA 8 to 63 characters or 64
hex digits; WEP 5, 13, 10 or 26 characters (14). W: None with a password "The password is ignored" (14);
WEP "Many phones no longer join WEP networks." Escaping and hex-quoting show in Encoded content only.

### 5.6 Payment (criteria 38 to 40, Frage 504 A)

| Row | Element | Notes |
|---|---|---|
| EPC version | segmented **002 \| 001** on the row grid, default 002 | 001 makes BIC required |
| Recipient name | one-line, req. | at most 70 characters |
| IBAN | one-line, req., tabular | spaces and case left as typed; the payload removes and upper-cases |
| BIC | one-line, optional (req. with 001) | |
| Amount | one-line, `Decimal`, unit "EUR", optional | empty: the payer enters it; 0.01 to 999 999 999.99 |
| Purpose code | one-line, optional | up to 4 letters |
| Reference or Message | segmented **Reference \| Message** (2 x 122px), then one field | Reference at most 35, Message at most 140 characters; never both |
| Information | one-line, optional | at most 70 |
| (S1 line) | 3.4 | |

Help: "Fills a transfer in a banking app that reads this format. You confirm and send it there." (40),
nothing else. E: "IBAN is too short for DE: 22 characters", "Check digits do not match" (39); a field over
its limit; over 331 bytes, naming the limit (38). W: "EPC transfers cover SEPA countries"; a BIC whose
country differs from the IBAN's (39); an error correction other than M, with the fix **"Set to M"**
(40; the level is never changed by itself). The Encoded content shows the IBAN in full.

### 5.7 Crypto (criterion 41, Frage 504 A)

| Row | Element | Notes |
|---|---|---|
| Network | read-only row (ADR 0108 `editable_when`): "Network" label, 12px "Bitcoin (bitcoin:, BIP-21)" | one network, so no choice |
| Address | multi-line field, `font-mono` 12px, req., breaks anywhere | wraps so every character can be checked |
| Amount | one-line, `Decimal`, unit "BTC", optional | up to 8 decimals |
| Label, Message | one-line, optional | |
| (S1 line) | 3.4 | |

Help: "A wallet app may offer to fill in a payment. What happens depends on the scanner app and the
phone. Not every wallet reads a Bitcoin link." (41). E: "Mainnet addresses only"; a bad checksum ("Check
digits do not match"); mixed case in a Bech32 address.

### 5.8 Calendar (criteria 35 to 37)

| Row | Element | Notes |
|---|---|---|
| Title | one-line, req. | |
| Start | `Date` field 160px (label "Start" inside, placeholder "2026-12-24") + 4 + `Time` field 80px ("17:00") | |
| End | the same pair, optional | empty: no end in the code |
| All day | toggle button, `CalendarDays` | on: the time fields are hidden (values kept); End is the **last day** (the code stores the day after, 36) |
| Time zone | labelled pick list: **This computer (Europe/Berlin)** (default), **UTC**, **Floating** (detail "the scanner's local time") | no zone search list (CAL-ZONE, 35) |
| Location | one-line, optional | |
| Description | multi-line, optional | |
| URL | one-line, `Url`, optional | |

- The shell stores the zone's offsets for the event's dates in the **same commit** as a Start, End or
  zone edit (`set_generated_values`, ADR 0108 Q8): one step, named by the field the maker edited.
- **Daylight-saving edge** (36): a time in the skipped hour is an error; a time in the repeated hour shows
  the error "Ambiguous: pick before or after the change" with a segmented **Before \| After** (2 x 122px)
  right under it, which writes the choice, one step **(Proposal)**.
- Help: "A scanner may offer to add this event to a calendar. What happens depends on the scanner app and
  the phone." E: "Enter a title.", "Enter a start date.", End before Start, an impossible date.

### 5.9 Social (criterion 42)

| Row | Element | Notes |
|---|---|---|
| Platform | labelled pick list: Instagram, X, Facebook, LinkedIn, YouTube, TikTok, GitHub, Mastodon, Telegram, WhatsApp, Other URL; detail the domain | no brand glyphs |
| Profile | one-line, req., placeholder "Name or profile link" (WhatsApp: "Number") | a full link of the platform's host is taken as is |

Help: "A scanner may offer to open this profile. What happens depends on the scanner app and the phone.
Profiles can move or disappear." (42). E: a link with `user:password@` (42). W: a name outside the
platform's character set.

### 5.10 File and Media (criteria 43, 44)

- **File:** File URL (one-line, `Url`, req.), Label (one-line, optional, placeholder "Layer name, not in
  the code"; it names the object's layer). Help: "A scanner may offer to open this address. ... The file
  itself is not inside the code." W: `http`.
- **Media:** Media URL (one-line, `Url`, req.); a recognised provider shows as a muted word inside the
  field's right edge ("YouTube", "Spotify") **(Proposal)**; a pasted `spotify:` URI or YouTube short link
  becomes the https URL in Encoded content (44), the field keeps what was pasted (11a). Help as URL.

### 5.11 Product (criterion 45)

| Row | Element | Notes |
|---|---|---|
| Mode | segmented **Web page \| GTIN \| GS1 Digital Link** (76, 56, 108px), default Web page | |
| URL | one-line, req. | Web page (rules of 5.2) |
| GTIN | one-line, req., 8, 12, 13 or 14 digits | GTIN and GS1 Digital Link |
| Lot or batch, Serial | one-line, optional, at most 20 characters | Digital Link (AI 10, 21) |
| Expiry | `Date` field, optional | Digital Link (AI 17, written `YYMMDD`) |
| Resolver | one-line, `Url`, default `https://id.gs1.org` | Digital Link |

Help: Web page as URL; GTIN "A scanner may show the number. ..."; Digital Link "A scanner may offer to
open this address. ... Syntax checked." (never "GS1 conformant", S2). E: a bad check digit (the code is
never corrected by itself); "A GTIN has 8, 12, 13 or 14 digits."

### 5.12 Smart home (criterion 46)

| Row | Element | Notes |
|---|---|---|
| Mode | segmented **HTTPS endpoint \| Deep link** (2 x 122px) | |
| Address | one-line, `Url`, req. | |

Help: "The code only carries the address. The app that opens it decides whether anything happens and
asks you to confirm." (46). E (Deep link): `javascript:`, `data:`, `vbscript:`, `file:`. W: `http` for
HTTPS endpoint; a query with `token`, `key`, `secret`, `password`, `access_token` or `auth`: "Anyone who
sees the printed code can read this secret" (46). Matter setup codes are a later mode (SMART-MATTER).

### 5.13 JSON (criterion 47)

Multi-line field, caption "JSON", `font-mono` 12px, req.; then **Validate** (toggle button,
`CheckCheck`, default on) and **Compact** (secondary, `Minimize2`, 244 x 28; one step "QR code: JSON").
Compact's tooltip states the saving before the press ("Saves 120 bytes"), hidden when the text is already
compact; after the press the byte count shows the result and no notice appears (house rule) **(Proposal**,
a reading of criterion 47's "shows the byte saving"). Help: "A scanner may show this as text. ..."
W (Validate on): the first syntax error with line and column ("Not valid JSON: line 3, column 5").

## 6. Contact (vCard) in detail (criteria 16 to 24)

### 6.1 Layout, compact first view

```
Type       [Contact                v]
[vCard 3.0       ][vCard 4.0       ]        <- Format, segmented 2 x 122px
Name                                         <- 12px muted caption
[Given name   Maria                     ]
[Family name  Muster                    ]
Organisation
[Organisation  Optional                 ]
[Title         Optional                 ]
Phones                                 [+]   <- caption, Add phone 24px
[Mobile v][+49 170 1234567     ][trash]
Emails                                 [+]
[Work   v][maria@example.com   ][trash]
> More fields                     2 filled   <- disclosure
A scanner may offer to save this contact. What happens depends ...
> Encoded content             412 / 1273 bytes at M
```

- **Order** is criterion 16's: Format; Name; Organisation; Phones; Emails; then in **More fields**: the
  name details (Prefix, Additional names, Suffix, Formatted name, Nickname), the organisation details
  (Department, Role), Addresses, Websites, Note, Birthday, Photo URL, Social profiles.
- Every part is a `role="group"` named by its caption.
- **Formatted name** (`FN`, criterion 16) is automatic from the parts ("prefix given additional family
  suffix", or the organisation when there is no name), shown as the placeholder in `--field-derived-fg`
  (`Generated.automatic`); typing overrides it; while overridden a 12px text link **"Reset to automatic"**
  (`RotateCcw`) sits under the field, one step.

### 6.2 Repeated entries (`ParamKind::Entries`, ADR 0108 Q4)

| Part | Entry row (244px) | Types | Cap |
|---|---|---|---|
| Phones | type pick 72 + 4 + field 140 + 4 + Remove 24 | Mobile, Work, Home, Fax, Other | 8 |
| Emails | the same | Work, Home, Other | 8 |
| Addresses | head row: type pick 72 + "Address 2" 12px muted + Remove 24 at the right; then PO box; Extended address; Street; City; Region; Postal code 96 + 4 + Country 144 (one-line fields, labels inside) | Work, Home, Other | 4 |
| Websites | field 216 + 4 + Remove 24 | none | 4 |
| Social profiles | platform pick 72 (the 5.9 list, Other) + field 140 + Remove 24 | the platforms | 8 |

- **Type pick** in an entry: the `InlinePickList` at 72px (word and chevron; "Mobile" fits), its list
  244px wide under the entry, the keys of section 2. Accessible names "Phone 2 type, Work", "Phone 2",
  "Remove phone 2". The **first entry is the preferred one** (16).
- **Add:** a 24 x 24 `Plus` icon button at the right of the part's caption (the section heading action of
  ui-elements §17), name and tooltip "Add phone"; it adds an empty entry with the next unused type
  (Phones: Mobile, Work, Home, Other; Emails: Work, Home, Other) and **focuses its field**. At the cap the
  button is hidden. Add is view state (ADR 0108): **an empty entry is not stored and not encoded**; the
  first commit of text in it writes the list, one step "QR code: Phones".
- **Empty part:** a part with no stored entry shows **one empty entry**; its Remove is hidden.
- **Remove:** `Trash2` 24 x 24 plain icon button, acts **at once**, one step "QR code: Phones" (reversible,
  so it never asks). Focus goes to the next entry's field, else the previous one's, else the part's Add.
- **No reordering** (VCARD-ORDER, criterion 16): a maker who needs another first removes and re-adds.
- **Tab order** inside an entry: type pick, field, Remove; then the next entry; the caption's Add comes
  before the part's first entry.

### 6.3 More fields

- **Disclosure row** (ui-elements §17): 244 x 28, chevron 12px, "More fields" 14px, at the right the
  muted count of filled fields inside ("2 filled"; nothing when none), `aria-expanded`, `aria-controls`.
  It is the params' "More fields" group, folded by the shell's label rule as Advanced is (ADR 0108
  decision 5): closed by default, the open state lasts while the block is shown, not stored. The count is
  the honest sign of data out of view; the Encoded content always shows everything.
- **Birthday:** `Date` field, placeholder "1980-05-17"; `--MM-DD` only in 4.0. **Photo URL:** one-line
  `Url`, tooltip "Link only: a picture inside the code would not fit." (20). **Note:** multi-line.

### 6.4 Problems and size

- E: "Enter a name or an organisation" (under Given name when every name part and Organisation are empty,
  17); "Year needed for vCard 3.0" and an impossible date (19); a phone with a character outside digits,
  `+`, spaces, `-`, `(`, `)` (22). W: a bad email (5), a website that is not an absolute `http(s)` URL,
  a field the chosen version cannot carry, naming it (22). Social lines carry the info in the help line
  that scanners differ in showing them (21).
- I (criterion 23): above QR version 15 at the chosen error correction, "Large codes need big, sharp
  modules to scan: try fewer fields or a larger code" (section 9 place). The form never drops a field to
  make it fit; over capacity is the error of section 9. Clear area on raises the level to H or the
  highest that fits (`0144` section 6), so a full card can turn the capacity error on there.

## 7. Location in detail (criteria 27 to 32)

| Row | Element | Notes |
|---|---|---|
| Latitude | one-line, `Decimal`, req., unit "°", placeholder "52.52" | -90 to 90, at most 6 decimals |
| Longitude | the same, placeholder "13.405" | -180 to 180 |
| Mode | segmented **Geo link \| Map link** (2 x 122px), **default Geo link** (`geo:`) | lead decision 2026-12-04 (MAP-DEFAULT decided) |
| Map | labelled pick list: **OpenStreetMap** (default), Google Maps, Apple Maps; detail the host | Map link only (hidden otherwise, value kept): the selectable second mode |
| Label | one-line, optional | shown for Geo link and Apple Maps (the outputs that carry one), hidden otherwise, value kept; tooltip on Geo link: "The label is not part of the geo: standard; phones differ in showing it." (27) |

- **Paste a pair** into either field (criterion 29): "52.5200, 13.4050" with a comma, semicolon, tab or
  spaces between, with or without brackets; degrees and decimal minutes and degrees, minutes, seconds
  with N, S, E, W, converted to decimal degrees: it fills **both** fields, **one step "QR code:
  Coordinates"** (`set_generated_values`), focus stays in the field. Anything else pastes as text.
- E: a range error names the range ("Latitude runs from -90 to 90."); a decimal comma, with the fix
  **"Use a decimal point"** (29); a clearly swapped pair, "Latitude first" with the fix **"Swap"**
  **(Proposal**, the fix button); NaN, infinity, exponent notation (28).
- Help: Geo link "A scanner may offer to open this place in a map app. What happens depends on the scanner
  app and the phone."; Map link "A scanner may offer to open this map link. ..." No map preview, no lookup
  by address, no altitude (30).

## 8. Encoded content (criterion 7)

### 8.1 The foldout

- **Disclosure row** (6.3 look), "Encoded content", at the right the used and available bytes at the
  chosen error correction, **"47 / 2331 bytes at M"** (S4, criterion 9; the unit the encoder used, as
  `0144` section 5). Over the limit the detail is `--field-invalid`. **Closed by default**, open state not
  stored. Absent for Text and Raw text (the field is the content), which show the same readout as a muted
  line under their field.
- **Open, top down:**
  1. A 28px row: "Version 3, byte mode" 12px muted at the left (the QR version and the mode that fits,
     criterion 7); at the right **Show control characters** (`Pilcrow`, 24 x 24 icon toggle,
     `aria-pressed`, criterion 7's "on request").
  2. The read-only block (the `0169` Copy form block: `font-mono` 12px, the white field ground
     `--tile-bg`, 1px `--field-border`, 5px, 8px padding, `select-text`, `overflow-wrap: anywhere`), the
     payload line by line; **up to 12 lines, then it scrolls inside** (the multi-line field's exception).
     With Show control characters on, CR, LF, tab and the other control characters show as their control
     pictures (`␍` `␊` `␉`) in `--panel-muted-fg`. A masked password reads `••••••••` (3.4). Links are
     text, never anchors. In contract terms the row is a Text param read-only by `editable_when` (ADR
     0108).
  3. One row: **Edit raw** toggle button (`Pencil`, 144px, `aria-pressed`; narrower than the 244px panel
     toggle so Copy shares the row, **(Proposal)**) at the left, **Copy** (`Copy`, outline, 96px, the
     `0169` button: "Copied" for 2s with `role="status"`; "Select and copy" with the block selected when
     the clipboard refuses) at the right. Copy copies the exact payload, the password included.

### 8.2 Edit raw (Frage 503 A, criterion 7)

- **Edit raw on:** the block becomes the `0144` multi-line field in `font-mono` 12px (Ctrl+Enter
  commits), focused, caret at the end; **the form above is hidden, its values kept**; the Type row and
  the help line stay. In a Wi-Fi code the password's Show turns on (3.4). Turning it on writes nothing.
- **A commit the type reads back exactly** (`read_exact`: a vCard edited by hand that is still a vCard)
  updates the fields; the type stays.
- **A commit the type cannot read back** makes the code **Raw text** in the same step: the button reads
  "Raw text", the help line reads the payload (3.6). **No confirm** (A): the fields of the previous type
  stay on the object and come back with their values when that type is picked again, and Ctrl+Z restores
  type and fields. One step "QR code: Encoded content".
- **Edit raw off** restores the form; an uncommitted raw draft is dropped as Escape does.
- This rests on criterion 11a keeping every type's fields; if the customer ever drops sensitive fields
  of inactive types (ADR 0108 decision 4's option B), a raw edit of a Wi-Fi, Payment or Crypto code could
  lose them after a save and option B's confirm would be needed for those types.

**Frage 503 (QR-PAYLOAD-EDIT)**, labels as in `specification.md`; default A:
- **A:** Raw edits at any time behind the **Edit raw** switch; a payload the type cannot read back
  becomes Raw text; the type's fields stay on the object and come back with a pick; **no confirm** (Ctrl+Z
  reverses it). **Recommendation and default.**
- **B:** As A, but the first commit that cannot be read back is held by an inline confirm: "This text is
  no longer a valid Contact. The code takes it as raw text; your Contact fields are kept." **Cancel** or
  **Use raw text** (the Inline confirm look under the field: Cancel focused, 400ms guard; Cancel restores
  the draft to the generated payload).
- **C:** No raw editing of a structured type: Encoded content is read-only with Copy; raw bytes are
  edited only as Raw text (old codes). The Edit raw toggle is then absent.

## 9. Capacity and the code-level lines

- **Capacity error** while the payload does not fit, after the form, the error look of 3.2 without a
  field border (`aria-describedby` from the Encoded content row): **"Too long for a QR code at error
  correction M: 2412 bytes, at most 2331."** (`0144` section 5, criterion 9). The last valid geometry
  stays in the No solution outline. Lowering the error correction or shortening any field clears it.
- **Large code info** (criterion 23) in the same place, info look.
- **Clear area on** raises the level to H or the highest that fits (`0144` section 6); its knock-on
  sentence stays under the Error correction strip as built.

## 10. Scan preview (SCAN-PREVIEW, criterion 10)

In slices 1 to 3 the scan preview **is** the help line plus Encoded content: they show the decoded text
and the likely action, and no link is ever opened (no anchor, no "Open" button, no link handling in the
block). The read-back of the drawn symbol arrives with the scan check (15.4).

## 11. Several codes, symbology switch, presets, convert

- **Several QR codes of one type:** the form shows; a field whose values differ shows "Mixed"; a commit
  writes that field to all (`0144` section 4); a repeated part whose lists differ shows one entry reading
  "Mixed" and a commit or Add replaces the list on all **(Proposal)**. Encoded content is hidden.
  Different types: section 2.
- **Symbology switch** (`0144` 11.4, Frage 505 A, ADR 0092 note in `adrs.md`): QR to a 1D code or Data
  Matrix hands the payload over as that code's Content; the type and fields are dropped and Undo restores
  them; a code that comes back to QR is **Raw text** with its bytes (S6).
- **Presets:** section 3.4.
- **Convert to paths, Object to path:** unchanged (one step, as built); the type goes with the generator.
- **Placement on the canvas:** unchanged from `0144` sections 2 and 9 (the payload's version decides the
  size, a change keeps the centre).

## 12. Build without types (criterion 8, S9)

No UI in this build: a code edited in a build without these types keeps bytes and look and loses type and
fields; this build then shows it as Raw text (4.2). No notice on open.

## 13. Undo steps (S5)

One step per field when focus leaves, named by the field's label, never by content: "QR code: Content
type", "QR code: URL", "QR code: Network name", "QR code: Password", "QR code: Security", "QR code: Hidden
network", "QR code: Given name", "QR code: Phones" (any commit, Add with text, or Remove in the part),
"QR code: Addresses", "QR code: Coordinates" (a pasted pair), "QR code: Start" (with its stored offsets),
"QR code: Encoded content", "QR code: Format". A fix button's step is its field's. Show, Show control
characters, a disclosure, an Add without text, Copy and the Compact tooltip are no steps. No step name,
notice or log holds content (S1, S5).

## 14. Accessibility

- **Tab order** is screen order: Type, the form top down (inside a part: caption Add, then per entry type
  pick, field, Remove), a fix button after its line's field, More fields, the help line is not a stop,
  the Encoded content row, Show control characters, Edit raw, Copy, then Size. One Tab stop per segmented
  control and per pick list.
- Every field has a visible label (inside, or the caption above for multi-line fields); the accessible
  name repeats it; entries are numbered ("Phone 2", "Address 2, City"). Parts are `role="group"`s named
  by their caption.
- Errors: `aria-invalid` and `aria-describedby` on the field, announced politely once. Warnings and infos:
  `role="status"`, no `aria-invalid`, linked by `aria-describedby`. The capacity line is described from the
  Encoded content row; the help line from the Type button.
- Show buttons are `aria-pressed`; a masked password is announced as "hidden".
- Pick lists: `aria-expanded`, `aria-controls`, `role="listbox"` with captions as non-focusable groups,
  `aria-selected` on the chosen row, type-ahead. Touch: 36px rows and controls (`pointer-coarse`).
- Tokens only; nothing animates (S8).

## 15. Slice 4: the Checks group (criteria 51 to 60, Ready)

Revision 3 (2026-12-04): full notes, replacing the sketch. Contract: ADR 0108 amendment A3 to A8. Every
point with a criterion number is **Decided**; the rest **(Proposal)**.

### 15.1 Place and layout

> **Changed 2026-12-05 (customer review of #574), see section 20.** The fixed note (last line of the group) is removed.

- **Group "Checks"** in the Generator block of a QR code (single code and series), **after Colours, before
  Advanced**; an ordinary open group (not folded): the three statements are what the maker must not miss
  **(Proposal)**. Absent from a pending code (`0151`: nothing placed, nothing to check) and from 1D codes
  and Data Matrix.
- Top down: the **Encoding valid** statement, the **Decoder test** statement, the **Run decoder test**
  button, the **Conditions** disclosure, the **Fit for the chosen manufacturing** statement, the fixed note.

```
Checks
(v) Encoding valid                         Passed
    Quiet zone 4 modules. Contrast 21 : 1 on the document background.
(o) Decoder test                           Not run
    The code changed since the last test.
[ScanSearch  Run decoder test                   ]
> Conditions                                 2 on
(-) Fit for the chosen manufacturing  Not available
    No minimum size is stored for this material or machine.
A software decoder does not replace ISO/IEC 15415 grading or a test with real phones and material.
```

### 15.2 A statement row

- **Head row**, 28px: state glyph 16px, the statement name 14px `--toolbar-icon`, the **state word** 12px
  right-aligned. One look per state (glyph and word, never colour alone):

| State | Glyph (Lucide) | Word | Colour |
|---|---|---|---|
| Passed | `CircleCheck` | Passed | `--toolbar-icon` |
| Warning | `TriangleAlert` | Warning | `--toolbar-icon` |
| Failed | `CircleX` | Failed | `--field-invalid` |
| Not run | `CircleDashed` | Not run | `--panel-muted-fg` |
| Not available | `CircleMinus` | Not available | `--panel-muted-fg` |

- **Why lines** under it, 12px `--panel-muted-fg`, one sentence each, wrapping in 244px with a 20px
  indent (under the name), the line of a warning or failure first. They name rules and numbers, **never a
  value of the content** (S1, S5). Each statement is a `role="group"` named "Encoding valid, Passed" and
  so on; the Why lines are its `aria-describedby`.
- **Never merged into one verdict** (criterion 51, Decided): no summary chip, no total, no green tick for
  the group, no word "guaranteed", "scans everywhere", "100 %" or "verified" anywhere (S2).
- The **fixed note** (criterion 51, Decided) is the group's last line, 12px muted, always shown: "A
  software decoder does not replace ISO/IEC 15415 grading or a test with real phones and material."

### 15.3 Encoding valid

- **Never Not run** (criterion 51, Decided): it is the generator's last result for the stored values,
  recomputed after every commit (not per keystroke), so it is current whenever the group is shown.
- **Failed** when the generator refused (the No solution state, `0144` section 5): Why "The content cannot
  be encoded: <the field's error sentence>." **Warning** when it built with notes (section 3.2 warnings):
  Why "Built with 2 warnings in the content."
- **The static checks** (criteria 54 to 57, ADR 0108 A6) are Why lines of this statement, and the
  statement takes the worst of its lines **(Proposal**, a reading for the lead: they are computed without
  the decoder from the code as stored, which is this statement's scope; the manufacturing statement is
  CNC only):
  - Quiet zone: "Quiet zone is 2 modules; 4 is the QR standard" (warning, 54), "No quiet zone" (failure).
    **Without a Background part and not inverted** the line adds **"The result depends on what is around
    the code; other objects are not checked."** (criterion 54, Decided).
  - Contrast: "Contrast 2.4 : 1 on the Background, at least 3 : 1 needed" (failure), "... 4.5 : 1
    recommended" (warning); the ground is named: "on the Background", "on the document background", "on
    white (no background)" (55); a gradient "at its worst module"; light on dark adds the info "Not every
    scanner reads inverted codes" (55).
  - Module size: "Modules 0.20 mm: small modules need a sharp process; test on the real material"
    (warning below 0.25 mm, failure below 0.15 mm, 56). It follows a resize at once.
  - Logo: "The logo area uses 60 % of what error correction H can recover. High error correction does not
    guarantee a read" (warning above half, 57).
  - Passed with no finding: one line naming what was checked, "Quiet zone 4 modules. Contrast 21 : 1 on
    the document background."

### 15.4 Decoder test and Run decoder test

- **Not run** until pressed, and **after any change of the code** (a field, a style value, a move that
  changes the ground, an undo): Why "The code changed since the last test." (criterion 51, Decided). A
  reopen, a deselect and a new session read Not run.
- **Run decoder test** (criterion 52, Decided): secondary button 244 x 28, `ScanSearch`. Runs **on demand
  only, in a background worker** (A3); while it runs the button shows the Busy look (`LoaderCircle`
  spinning, `motion-safe`, label "Testing…", width unchanged, `aria-busy`) and the statement reads "Not run"
  with Why "Testing…"; the canvas and panel stay usable. A press while running, or a change of the code,
  **replaces** the running test (the worker restarts); Escape does nothing to it.
- **Passed:** "Read back exactly by rqrr 0.11.0 at 10 pixels per module on the document background." plus
  the conditions when any ("... with blur 2 px, rotation 15°"). **Failed:** "No code found by rqrr 0.11.0
  ..." or "rqrr 0.11.0 read other bytes ..."; with an outer Circle finder the line adds "Known gap: this
  decoder often misses circle finders." (A5, the recorded false negative).
- **Decoded text** (the scan preview of section 10, read back): under a Passed or Failed-with-other-bytes
  result a disclosure "Decoded text" (6.3 look, closed) opens the 8.1 block look with the decoded bytes,
  a masked Wi-Fi password as in 3.4, links as text, never anchors.
- **Results are session state and never saved** (criterion 59, A7, Decided): not in the document, the
  history, a preset, a recovery copy or a room; dropped on deselect. Running the test writes no step.

### 15.5 Conditions

- **Disclosure** "Conditions" (6.3 look) with the muted count of conditions on ("2 on"; nothing when none),
  closed by default, not stored. Inside, one **Value field** (244 x 28, label inside, unit) per condition
  in the pipeline's fixed order (A4); 0 is off and the field shows "Off" in `--field-placeholder`:

| Condition | Unit | Range (A4, Proposal) | Step (Shift) |
|---|---|---|---|
| Rotation | ° | -180 to 180 | 1 (15) |
| Tilt | ° | 0 to 60 | 1 (10) |
| Module growth | % | -40 to +40, signed | 1 (10) |
| Blur | px | 0 to 10 | 1 (2) |
| Contrast loss | % | 0 to 90 | 1 (10) |
| Downsampling | px per module | 10 (off) down to 1 | 1 (3) |
| Noise | level | 0 to 64 | 1 (8) |

- Every field is a Value field, so it drags, clicks, types and **answers the mouse wheel by
  `useSliderWheel`** (one notch one step, Shift the large step, a burst one commit; `0168`). The values
  are session state with the result (not stored, no undo step) **(Proposal)**; changing one sets the
  Decoder test to Not run.
- **Fixed seeds** (criterion 53, Decided): noise uses seed 1; the same values give the same bitmap, so a
  Passed or Failed is repeatable. No "Randomize". The Why line of a result lists every condition that was
  on. Several conditions run as one combined test.
- Tab order inside: the fields top down; Escape in a field restores its value as any Value field.

### 15.6 Fit for the chosen manufacturing

- **CNC page** with the code in a CNC operation: the tool is the largest diameter among the operations it
  runs with; Why "Smallest feature 0.40 mm (estimated) against a 0.50 mm tool" → **Failed** below the
  diameter, **Warning** within 1.2 times, **Passed** above (criterion 58, Decided). The word "estimated" is
  always in the line.
- **CNC page, no operation:** **Not available**, Why **"Assign the code to an operation"** (criterion 58,
  Decided).
- **Laser, plotter or embroidery page:** **Not available**, Why **"No minimum size is stored for this
  material or machine"** (criterion 58, Decided). On a drawing or sketch page: Not available, "Place the
  code on a machine page to check it." **(Proposal)**.

### 15.7 Series

On a series (section 16) the statements test the **representative** (the first valid row, ADR 0111
decision 2); the Encoding valid Why adds "Row 1 of 500 tested; the series check is in Data." The per-row
results are the pre-flight of section 16.6.

## 16. Slice 5: series (criteria 61 to 72, Ready)

Revision 3 (2026-12-04): full notes, replacing the sketch. Model: ADR 0111 (one template with a data
source, derived instances, Frage 507 A). **Materialize** (each row an ordinary code) is **Later** (criterion
61, Decided): no button, no menu entry, no hint in this slice.

### 16.1 Place in the Generator block

> **Changed 2026-12-05 (customer review of #574), see section 20.** The **Data** group is no longer after Content: it sits **inside the collapsed Advanced group** (after its rows, shown when Advanced is open).

| Group | Where | Shown when |
|---|---|---|
| **Data** | directly after **Content**, before Size (the source feeds the content's placeholders) | always on a placed QR code (Source None is one row) |
| **Layout** | directly after **Size** | Source is Counter or Table |
| **Checks** | after Colours (section 15) | always |

Not on a pending code: a series starts from a placed code **(Proposal)**. The subject line reads "QR series"
while Source is not None, the Layers row the same with the `QrCode` glyph; history labels "QR series:
<field>" (ADR 0111 decision 15).

### 16.2 Source

- **Row:** segmented **None \| Counter \| Table** (80, 80, 84px), the group heading "Data" is its label;
  default None (criterion 61, Decided). One step "QR series: Source".
- **Turning it on** (Counter or Table):
  - a **Raw text** code becomes type **Text** with the same bytes in the same step (criterion 61, Decided);
  - with **linked clones** the press is refused: the strip stays at None and the refusal notice
    (validation chip look, `role="alert"`, 8s) under the strip reads **"Unlink the clones of this code
    first"** (criterion 61, Decided).
- **Back to None** keeps the counter, the table and the layout in the record (they come back with a pick)
  and the code shows the first valid row's payload until the next field edit (ADR 0111 decision 2).

### 16.3 Counter (criterion 62, Decided)

| Row | Element | Notes |
|---|---|---|
| Start, End | two Number fields side by side (120 + 4 + 120), label inside, integers, right-aligned | ±10^15; arrows step 1, Shift 10 |
| Step | Number field 120, default 1 | negative allowed; 0 is an error |
| Digits | Number field 120, 0 to 18 | zero-padded, the sign before the padding (`-007`) |
| Prefix, Suffix | one-line fields 244, optional | literal text, at most 64 bytes each, no placeholders |
| (count) | read-only line 12px muted: "500 codes: SN-0001 to SN-0500" | first and last value as they will be written |

- Number fields (no track): ranges of 10^15 do not suit a dragged track, so these are the plain Number
  fields of ui-elements §10 and do **not** answer the wheel (`0168` scope: plain number fields are not
  sliders) **(Proposal)**.
- Errors under the field (3.2 look): "Step 0 makes no series.", "Start is beyond End for this Step.",
  "More than 10,000 codes: at most 10,000 in one series." (the limit named, 62), "Prefix is longer than 64
  bytes."
- `{serial}` is the counter value.

### 16.4 Table (criteria 63, 64, Decided)

- **No table yet:** a secondary button **Load table…** (`FileInput`, 244 x 28) opens the system file
  picker (CSV, TSV, TXT). Nothing is uploaded (S1); no file path is stored.
- **Loading:** a Load (and a Reload, and a template commit) of a large table waits for the pre-flight
  under a **busy state** (criterion 70, Decided): the Data group shows "Loading table…" with `LoaderCircle`
  12px (`motion-safe`) and `aria-busy`, its rows are `inert` (the "Loading font" precedent), the canvas
  keeps drawing the previous state; at most about 1 s for 10,000 rows.
- **Loaded:** a 28px row: `Table` 16px, the file name 14px (truncated, full name in the tooltip), at the
  right **Reload** (`RefreshCw` 24 x 24, "Reload table": re-reads the file picked in this session, else
  opens the picker) and **Load another** (`FileInput` 24 x 24, "Load another table…"). Under it 12px muted:
  "500 rows, 4 columns, semicolon-separated". One step "QR series: Load table" / "Reload table".
- **Placeholders line**, 12px muted, `select-text`, `font-mono` for the names: "Placeholders: {serial}
  {product} {batch} {date} ..." (the built-ins and every column; it names state, so it is not a hint).
- **File-level errors** keep the previous table and show under the row (3.2 error look): "Save the table as
  UTF-8.", "Row 12, column 3: a quote inside an unquoted field.", "Row 12: the quote is not closed.",
  "The header has an empty column name.", "Column name used twice: batch.", "Column names serial and date
  are reserved.", "More than 10,000 rows.", "Larger than 5,000,000 bytes." Row-level problems go to the
  pre-flight (16.6).
- **Missing table** (a file whose table asset is gone): alert line "The table is missing from this file"
  and Load table…; 0 rows.
- **Date** row (both sources): `Date` field, optional, "Date" inside, placeholder "2026-12-24"; it is
  `{date}` (written `YYYY-MM-DD`, never the clock, criterion 64, Decided). Using `{date}` with no date is
  a field error "Enter a date for {date}." on the field that uses it.

### 16.5 Template fields and column mapping (criterion 64, Decided)

- While Source is not None every **text field of the content form** (one-line and multi-line, entry fields
  included) shows a **Column** button inside its right edge: 24 x 24, `Columns3`, name and tooltip
  "Column for Given name". It opens an inline pick list under the field: `{serial}`, `{date}`, then every
  column (detail: the first row's cell, truncated); a pick **writes `{column}` as the field text**, one
  step "QR code: Given name", focus back in the field. The field width shrinks by 28px; hidden with Source
  None.
- Typing works too: any text field takes `{name}` placeholders, `{{` and `}}` for braces (the grammar of
  ADR 0111 decision 4). Choices, switches and entry types (Wi-Fi Security, vCard phone type) stay fixed.
- **Template errors** under the field (3.2 error look, they block the whole series): "Unknown placeholder
  {prodcut}.", "A { is not closed.", "Empty placeholder {}.", "Enter a date for {date}." (placeholder
  names are template text, not content).
- The **form shows the template**, the **Encoded content shows the first valid row** (criterion 67,
  Decided) with the disclosure detail "Row 1 of 500 · 47 / 2331 bytes at M".

### 16.6 Pre-flight lines (criteria 65, 66, Decided)

At the end of the Data group, in this order, in the 3.2 looks:

1. **Summary** (info look when all are OK, error look otherwise): "500 rows OK." / "498 of 500 rows OK, 2
   with errors."
2. **Row errors**, at most 5 listed, then "and 12 more": "Row 17, Given name: Enter a name or an
   organisation." (row, field, reason; the header is row 0); "Row 233: too long for error correction M."
   Each row number is a text button that opens that row in the preview (16.7).
3. **Duplicates** (warning, never blocks): "3 rows repeat an earlier payload: 12 = 4, 40 = 39, 41 = 39."
   (first 10).
4. **Short rows** (warning): "Row 8 has fewer cells than the header; the rest read as empty."
5. **Version spread** (info): "Rows need QR versions 3 to 5."
6. **Module size** against the slice 4 constants (warning or error look as 15.3).

The lines are `role="status"` (summary) and linked to the Data group; nothing is ever silently skipped.

### 16.7 Batch preview (criterion 67, Decided)

- **Strip** under the pre-flight lines: cells of 76 x 96px, three per row, 8px apart: the code of row 1,
  the middle row `(n + 1) div 2`, row n, then up to three rows with an error (de-duplicated, row order). A
  cell: the symbol drawn at 72 x 72 on white (a blocked row: a dashed `--destructive` frame with
  `TriangleAlert` 16px), its caption 12px "Row 250" (`--field-invalid` for an error row).
- `role="listbox"` named "Batch preview", one Tab stop, Left / Right / Home / End move, the chosen cell in
  the List row selected look. Choosing a cell shows below the strip:
- **Row detail:** a stepper row "Row [ 250 ] of 500" (a Number field 80px, `ChevronLeft` / `ChevronRight`
  24 x 24 "Previous row" / "Next row"; Enter goes to the typed row) and the row's payload in the 8.1 block
  look (masked password as 3.4), and its error sentence when it has one. Any row can be shown; it is
  generated on demand. Session state only, no step.
- **Empty states:** Source with 0 rows (no table, a missing table, Start beyond End): no strip, the line
  "No rows." **(Proposal)**.

### 16.8 Size for all (criterion 68, Decided)

- In **Size**, while a series runs: segmented **Largest version \| Each by its own** (2 x 122px), default
  Largest version, with a 12px muted line stating the effect in millimetres: "All codes 37.0 mm (version
  5)." / "Codes 29.0 to 37.0 mm (versions 3 to 5)." One step "QR series: Size for all".
- **Module size** and **Width** are **read-only in a series** (criterion 69, Decided): drawn in the
  derived look (`--field-derived-fg`), `aria-readonly="true"`, no drag, **no wheel** (`useSliderWheel`
  ignores read-only fields, `0168` criterion 5), tooltip "Set Source to None to change it." Width shows the
  largest symbol. The canvas shows **no resize handles** on a series (move and rotate stay).

### 16.9 Layout (criterion 69, Decided)

| Row | Element | Notes |
|---|---|---|
| Columns | Value field, count, 1 to 1000 | wheel by `useSliderWheel` |
| Rows | read-only row "Rows 50" (derived from the count and Columns) | `aria-readonly`, derived look, no wheel |
| Pitch x, Pitch y | Value fields, mm, **automatic** by default (the symbol with its quiet zone and label, plus 5 mm), shown in the automatic look with its reset slot | wheel by `useSliderWheel`; a typed value leaves automatic |
| Label under the code | toggle button, `Type` 16px, off | |
| Label text | one-line field, default `{serial}`, placeholders as 16.5 | label on |
| Font | the `0144` 11.9 Font row | label on |
| Size | Value field, mm | label on |

- No Order row: row by row is the only order (the one-cell precedent) **(Proposal)**.
- **Work area warning** (warning look, last line of Layout): "Only 120 of 500 codes fit on the page."
  (criterion 69, Decided).
- Steps "QR series: Columns", "QR series: Pitch x", "QR series: Label".

### 16.10 Read-only controls in a series (criterion 61, Decided)

A recorded exception to "hidden, not disabled" (the controls name a state the series keeps): **Symbology**
strip and **Edit raw** toggle show `aria-disabled` at 40 %, keep their Tab stop and say why in the tooltip
"Set Source to None first" (ADR 0111 decision 2). Module size, Width and Rows: 16.8, 16.9.

### 16.11 On the canvas (criterion 67, Decided)

- **The whole grid is drawn** in place of the single code, cells in the viewport through the encode cache;
  below one device pixel per module a cell is a flat square in the module colour at 25 % opacity; a blocked
  row's cell is a dashed `--destructive` frame with its row number (screen only, never output). The
  selection box is the series' extent (all cells and labels). While cells are still being encoded the
  canvas draws what is ready, nothing flickers back to blank.

### 16.12 Convert, export, jobs and other commands

> **Changed 2026-12-05 (customer review of #574), see section 20.** The panel has no Convert to paths button for a QR code; **Object to path** of the Select bar converts a series (same step, cap and sentence; a refusal shows under that button).

- **Any row with an error** (criterion 66, Decided): Convert to paths, every export, print and every job
  **refuse** with **"2 rows cannot be encoded: 17, 233. Fix or remove them."** (at most 10 numbers, then
  "and 12 more"); Convert's refusal is the action notice under its button, exports and jobs use their own
  refusal place. The canvas still draws the series.
- **Convert to paths** (criterion 69, Decided): one step "QR series: Convert to paths", a group "QR
  series" with one compound path per code in row order. Above the **32 MB** cap it refuses before any work
  with **"Too large to convert: 4,000 codes need about 46 MB; 2,700 fit in 32 MB."** (the number that fits,
  Proposal wording).
- **Create clone, Detach part, booleans, Combine, Stroke to path** refuse on a series with "Convert the
  series to paths first" (ADR 0111 decision 2), in each command's refusal place.
- **Codes extension disabled:** every output refuses "This QR series needs the Codes extension".

### 16.13 Keyboard and accessibility

- Tab order: Source, the source rows (Counter fields or the table row and its buttons, Placeholders line is
  not a stop), Date, the pre-flight row buttons, the Batch preview strip, the stepper, then Size (Size for
  all), Layout rows, Checks.
- Every field has its label inside; read-only fields are `aria-readonly` and announce their value; the
  busy Data group is `aria-busy`; the summary line is `role="status"`; refusals `role="alert"`.
- Value fields (Pitch, Columns, label Size, the Conditions) answer the wheel by `useSliderWheel`; Number
  fields and read-only fields do not.

### 16.14 Empty and edge states

| State | Shows |
|---|---|
| Source None | the Source strip only |
| Counter with an error | the field's error, no strip, "No rows." |
| Table not loaded | Load table…, Date, no strip |
| Table missing from the file | alert line, Load table…, 0 rows |
| Loading | "Loading table…", group inert, `aria-busy` |
| All rows blocked | summary "0 of 500 rows OK, 500 with errors", strip of the first three error rows, outputs refuse |
| Placeholder error | the field error; the whole series blocked: "The template has an error; no row is built." |

## 17. Contract and components (ADR 0108 decision 5 and the shell)

What revision 1 asked for, and where it is now:

| Need | Where |
|---|---|
| Pick list of more than eight options with captions and details | `Choice` up to 24 options, `ChoiceOption.group` and `detail` (ADR 0108); the shell draws it as a pick list |
| One-line text with label inside, units, masked password, dates, times | `ParamKind::Text { multiline, input: TextInput }` (`Url`, `Email`, `Phone`, `Decimal`, `Date`, `Time`, `Secret`); the label inside and the unit are the shell's |
| Repeated entries with type, Add, Remove, cap | `ParamKind::Entries { kinds, fields, max }`, one list value per part, Add as view state |
| Read-only row (Encoded content, Crypto Network) | `Param.editable_when` |
| Content marker (presets, notices, history, batch) | `Param.content` |
| Derived text (Formatted name) | `Generated.automatic` on a Text stored empty |
| More fields disclosure | the shell's label rule, as Advanced |
| Several keys in one step (pasted coordinates, calendar offsets) | session call `set_generated_values` |
| Time zone | offsets stored by the shell at the edit (ADR 0108 Q8), not passed at generation |
| Per-type fields kept | flat `<type>_<field>` keys (Q3) |

Still for the shell (front end, no contract item): `InlinePickList` captions, row symbols,
`aria-selected` on the chosen row (hard-coded false today), focus on the chosen row when opening,
first-letter type-ahead, a 72px button with a 244px list under its row; the Show button of a `Secret`
field and its masking in Encoded content; Show control characters; the fix button in a problem line; the
info look; the URL suggestion and Import into the form (4.2); Compact's tooltip (5.13).

## 18. Questions (all decided)

| Question | Decided as | Where |
|---|---|---|
| Frage 503 raw editing | A, no confirm (default) | criterion 7, section 8.2 |
| VCARD-VERSION, CRYPTO-NETWORKS | vCard 3.0 default with 4.0; Bitcoin BIP-21 only (Frage 504 A) | criteria 16, 41 |
| CONTENT-SYMBOLOGY | QR only; back to QR is Raw text (Frage 505 A) | S6, section 11 |
| PROBLEM-TIERS | errors keep the last valid code, warnings inform, no export blocked (Frage 506 A) | criterion 11c, section 3.2 |
| KEPT-FIELDS | fields keep what was typed; every type's fields kept and saved | criterion 11a, sections 3.1, 4.1 |
| SENSITIVE-PRESETS | Keep the content off for Wi-Fi, Payment, Crypto | criterion 11b, section 3.4 |
| VCARD-ORDER | no reordering | criterion 16, section 6.2 |
| CAL-ZONE | this computer (default), UTC, Floating; no search list | criterion 35, section 5.8 |
| MAP-DEFAULT | Geo link default, OpenStreetMap map link the second mode (lead, 2026-12-04) | criterion 27, section 7 |
| FILE-TITLE | Label not encoded, names the layer | criterion 43, section 5.10 |
| SMART-MATTER | later mode | criterion 46 |
| SCAN-PREVIEW | help line plus Encoded content in slices 1 to 3; read-back in slice 4 | criterion 10, section 10 |
| Checks: three statements, Encoding valid never Not run, Decoder test Not run after any change | Decided | criterion 51, sections 15.2 to 15.4 |
| Decoder test on demand in a worker, rqrr 0.11.0, results session state only | Decided | criteria 52, 59, section 15.4 |
| Conditions with fixed seeds | Decided | criterion 53, section 15.5 |
| Quiet zone Why without Background; contrast ground named | Decided | criteria 54, 55, section 15.3 |
| Manufacturing: "Assign the code to an operation"; Not available on laser, plotter, embroidery | Decided | criterion 58, section 15.6 |
| Series: one template, derived instances, Materialize later | Decided (Frage 507 A) | criterion 61, ADR 0111, section 16 |
| Raw text becomes Text; Edit raw and Symbology read-only; clones refuse | Decided | criterion 61, sections 16.2, 16.10 |
| Counter, Table, placeholders, column mapping, `{date}` never the clock | Decided | criteria 62 to 64, sections 16.3 to 16.5 |
| Pre-flight, refusal "2 rows cannot be encoded: 17, 233." | Decided | criteria 65, 66, sections 16.6, 16.12 |
| Preview first, middle, last, wrong rows; whole grid on the canvas | Decided | criterion 67, sections 16.7, 16.11 |
| Size for all; Module size and Width read-only; Rows derived; Convert cap 32 MB naming how many fit; work area warning | Decided | criteria 68, 69, sections 16.8, 16.9, 16.12 |
| Busy state while a large table loads | Decided | criterion 70, section 16.4 |

Readings for the product owner (no Frage; the criterion wins if he disagrees): the static checks
(quiet zone, contrast, module size, logo) as Why lines of Encoding valid, which takes their worst state
(15.3); Checks open, not folded (15.1); no series on a pending code (16.1); Module size read-only in a
series, set before Source is turned on (16.8); the S1 line on three forms
only (3.4); criterion 19's "picker" as a typed date (3.1); criterion 24's "Keep raw text" as the only
button when lines cannot be placed (4.2); criterion 47's byte saving shown in Compact's tooltip (5.13);
Cc and Bcc in More fields (5.4).

## 19. For `docs/design-system.md` when Done

The Type pick (grouped pick list with symbols and format details), the label-inside one-line text field,
the repeated entry row and the part caption with Add, the More fields disclosure with its filled count, the
password field with Show, the warning and info lines with the fix button, the help line, the Encoded
content foldout with Show control characters, Edit raw and Copy; the Checks group (statement row, state
glyphs and words, Run decoder test, Conditions); the Data and Layout groups (Source, Counter, table row,
Column button, pre-flight lines, Batch preview strip and row stepper, read-only series fields). Draft rows
are in "QR content types (`0170`, draft)" and "QR checks and series (`0170`, draft)".

## 20. Review of PR #574 (customer, 2026-12-05)

- **Typing.** A text field (every QR content type, the entry lists, Prefix, Suffix, Date, label text and the
  counter fields) keeps a **local draft**: a key regenerates nothing. The draft is written as one undo step on
  blur (Tab, a press elsewhere), Enter (Ctrl+Enter in a multi-line field) and after **400 ms** without typing;
  the code and the problem lines follow the write. The field always shows what was typed, valid or not (the
  problem line under it names the rule, the code keeps the last valid bytes). Escape drops the draft. Edit raw
  commits on blur and Ctrl+Enter only. Choice, switch and pick rows write at once.
- **Advanced holds Data.** The QR block's collapsed **Advanced** group (Quiet zone) holds the **Data** group
  after its rows: Source, counter or table, placeholders, Date, pre-flight lines and the Batch preview strip.
  The **Layout** group still follows Size while a series runs.
- **No explanatory lines.** Removed: the help line of every type, the S1 storage line, the fixed decoder note.
  The Symbology group's "Set Source to None first" line stays for now (it names why a control is read-only; the
  lead may move it into a tooltip).
- **Convert.** No Convert to paths in the QR panel; the Select bar's **Object to path** converts the code or the
  series. A refusal ("2 rows cannot be encoded: 17, 233. Fix or remove them.") is the notice under that button.
