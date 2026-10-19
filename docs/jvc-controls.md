# JVC control API and coverage

<!-- Brief: Audience: library integrators and driver contributors. Trigger: which
JVC operations can I use, and what evidence supports them? Goal: describe the
implemented control surface and its exact limits. Type: reference. Scope:
catalogs, command semantics, transport and discovery coverage, source conflicts.
Excludes: hardware certification and other manufacturers. Evidence: command
modules, transaction tests, native Python tests, linked vendor tables and pinned
reference clients. Outline: coverage -> command values -> calibration -> sources
-> remaining gaps. -->

The backend implements catalog-selected settings, TCP and serial transactions,
SDDP discovery, and binary calibration transfers. Rust, Python and the CLI use
the same backend. Validation includes simulated peers, Unix pseudoterminals, and the bounded
standby hardware checks recorded below. Powered-on controls remain unvalidated.

## Implemented operations

| Area | Implemented behavior |
| --- | --- |
| Opening | Resolve the supplied endpoint, authenticate, acquire identity, power, and firmware when powered on; return a handle only on success. |
| Power | Fresh state query and explicit on/standby targets. |
| Input | HDMI 1/2 selection and query; signal-present query. |
| Picture | Picture mode, color profile, color temperature, gamma selection, contrast, brightness, color, tint, gain/offset, tone and color-management adjustments. Choices vary by catalog. |
| Installation | Aspect, masking and mask edges, lens movement, lens lock/pattern, installation orientation, pixel alignment, keystone, screen adjustment, and documented memory operations. |
| Processing | Catalog-specific aperture/lamp/laser controls, motion processing, HDR controls, and HDMI range/color-space selection. |
| Information | Identity, firmware, signal presence, resolution, frequency, light-source hours, and additional HDR metadata where catalogued. |
| Remote | Explicit 16-bit vendor remote-code pass-through, encoded as four uppercase hex digits. Key semantics come from the device's remote-code document. |
| Calibration | Gamma read/write: 256 little-endian `u16` entries. Panel-zone read/write: exact 256-byte block. Writes consume both acknowledgments. |
| TCP authentication | Plain `PJREQ`, explicitly selected NUL-padded plaintext, or SHA-256 password authentication. No authentication negotiation or automatic retries. |
| Serial | 19200 baud, eight data bits, no parity, one stop bit, no flow control. Same command codecs, without the LAN handshake. Port enumeration does not probe devices. |
| Discovery | One SDDP search on a caller-selected IPv4 interface, bounded reply collection, JVC candidates and rejected-packet diagnostics. No control connection is opened. |

`commands()` describes the settings available in the acquired reference catalog.
It is not a claim that every setting is usable in the current picture mode or
installed firmware. Documented mode dependencies remain device-enforced. An
unrecognised identity can use shared settings (including contrast, brightness,
input and the shared picture-mode choices) and fixed-format binary calibration.
It does not acquire a guessed generation catalog. Generation-dependent encodings,
such as gamma selection and mask choices, still require a definition. Listing a
command describes its encoding, not proof that the connected device supports it.

## Command values and results

Each descriptor contains an ID, vendor command code, read/write flags, encoding,
and catalog reference. Choice values use stable lowercase names such as
`cinema`, `hdmi_1`, and `custom_1`. Numeric commands accept signed 16-bit integers,
encoded as four hexadecimal ASCII bytes: `-2` becomes `FFFE`.

The signed range is the **wire encoding range**, not a universal physical
adjustment range. Picture mode and device settings can impose smaller limits.
The library does not clamp values. Frequency fields end in `_x100` to expose
the documented scaling explicitly. Mask edges and calibration gains remain
vendor adjustment units.

A setter returns an acknowledgment receipt, not a claim that a motor stopped,
a picture mode finished switching, or the device applied a value. Use Rust `set_setting_verified`, Python `set_setting(..., verify=True)`, or CLI
`set` / `set-number` with `--verify` to write once and read once. Matching readback
returns `confirmed`; a mismatch returns `VerificationFailed` (Python kind
`verification_failed`) and leaves the handle usable. This confirms the reported
setting, not completion of mechanical movement. Write-only commands cannot be
verified and are rejected before sending. No polling or replay is performed. Unknown response values and
malformed replies are errors. Invalid local choices and read/write violations
fail before command I/O and leave the handle usable; an exchange failure or
cancellation invalidates it.

Older `lens_memory_load/save` and newer `installation_memory_load/save` remain
separate names because installation memories include more state. Save is exposed
only where the acquired table defines it: the 2015 lens-memory and 2024
installation catalogs. The 2018, 2021 and 2025 catalogs expose installation load.

Lens movement uses explicit `start` and `stop` choices. Closing a handle or
cancelling an operation does **not** send a motor-stop command. No hidden stop,
polling, mode change, or replay is performed.

## Calibration transfers

`query_gamma(channel)` and `set_gamma(channel, table)` operate on the currently
selected custom gamma bank. The caller selects the appropriate gamma mode/bank;
the library does not change it implicitly. Channels are red, green and blue.
Writes affect projector calibration storage.

`query_alignment(channel)` returns the exact 256-byte block for red or blue.
The first 242 bytes encode 121 horizontal/vertical pairs as signed offsets in
`-31..=31`. Keep the reserved tail from the read when constructing an edited
block. `set_alignment` validates offset range and block length; it does not
invent reserved-byte values or perform a hidden read/modify/write.

Binary replies have fixed lengths and may contain newline bytes. They do not use
the text reply parser. A write is acknowledged only after the second ACK. The
configured command-response deadline covers the entire exchange; Rust callers
can select a longer timeout when needed.

## Catalog evidence

| Reference catalog | Acquired identity suffixes | Primary evidence |
| --- | --- | --- |
| 2015 | XHP1/2/3 | [JVC 2015 v1.0](https://support.jvc.com/consumer/support/documents/2015model_JVC_External_Control_Command_spec_v1_0.pdf), command/applicability and parameter tables. |
| 2018 | A2B1/2/3; B2A1/2/3 aliases | [JVC 2018 v1.2, 9 October 2018](https://www.us.jvc.com/projectors/pdf/2018_ILA-FPJ_Ext_Command_List_v1.2.pdf). B2A aliases are corroborated by the pinned Python reference below. |
| 2021 | B5A1/2/3 and B5B1 | [JVC PJ11010001B v1.0, 27 July 2021, mirrored PDF](https://device.report/m/678cbfd4482203e534e73bcf1c1cb14453dbe947c6a02f970329fb43bceb7869.pdf), pp.25–39. |
| 2024 | D8A1/2 | [JVC PJ14020001B v1.0](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/2024-D_ILA_External_command_(Ver1.0).pdf). |
| 2025 | B8A1/2 | [JVC PJ14010001B v2.0](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/External-command_for-LEO4(Ver2.0).pdf). |

These dates identify source documents, not negotiated API versions. Catalogs are
not assumed to be supersets. Firmware revisions can change available choices;
no complete firmware-to-feature threshold map has been established.

Additional evidence:

- [2021 JVC LAN specification v1.1, pp. 5–6](https://www.avsforum.com/attachments/ilafpj2021_lanconnection_spec_en-pdf.3593222/): `PJREQ_` plus an 8–10 character ASCII password padded with NUL bytes to ten bytes. `PJ_NG` reports busy/unavailable (`DeviceUnavailable`, Python `device_unavailable`); `PJNAK` reports authentication rejection. A command timeout is not evidence that a command is unsupported.
- [2024 JVC LAN specification](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/LANconnection_spec_2024_EN.pdf): SHA-256 of password bytes followed by `JVCKWPJ`, sent as `PJREQ_` plus 64 ASCII hex digits. Password API accepts 8–10 printable non-space ASCII bytes and adds no implicit padding.
- [Pinned pyjvcprojector](https://github.com/iloveicedgreentea/pyjvcprojector/tree/a484707413a5f240c725d3cd5e9ed2772594075d): identity aliases and two-byte color-temperature/gamma encoders. Its automatic authentication switching is not adopted.
- [Pinned Arve reference](https://github.com/arvehj/jvcprojectortools/tree/2361e5e569ec7a75407b42fff2934fa69de21fd1): older one-byte temperature/gamma encodings, signed numeric encoding, and binary transfers. No implementation source was copied.
- [SDDP reference implementation and observed JVC packets](https://github.com/sammck/sddp-discovery-protocol): search/reply format and multicast endpoint. This is observed protocol evidence, not a public Control4 specification.

The older temperature/gamma fields use one byte. Newer parameter tables and the
Python encoders use two; some copied examples still show one. We follow the
newer tables and encoders, without trying alternate encodings. Identity tables
also contain stale hex rows; the ASCII identities corroborated by reference
clients are used. Firmware response framing is discussed in
[JVC revision notes](jvc-versioning.md).

## Standby hardware evidence

On 2026-10-19, the user-identified X790R/RS540 returned `ILAFPJ -- XHS3`
from `MD` and `0` (standby) from `PW`. Plain authentication succeeded.
A traced CLI acquisition completed the identity query, closed its connection,
then received connection refusal on the immediately following power-query
connection. Inserting 750 ms after closure allowed acquisition and a subsequent
power query to complete. The patched CLI then passed direct `info` and
`power-state` checks. No power-on, settings, firmware or calibration commands
were sent; firmware acquisition remained deferred.

Successful TCP transactions now close the socket and wait 750 ms before
returning. This spacing is corroborated by the pinned Python client's connection
interval and this hardware test, not a universal vendor minimum. The wait is
outside the command-response deadline, applies to TCP only, and performs no
retry. Cancellation during the wait invalidates the logical handle; the socket
is already closed. Separate concurrent handles/processes are not coordinated.

`XHS3` remains an unknown catalog until its generation mapping is established.
Receiving its identity is not evidence for assigning a nearby command table.

## Remaining evidence and implementation gaps

- Further physical validation: firmware responses, powered-on commands,
  authentication variants, cancellation/error closure, timing across generations
  and simultaneous-client behavior. Standby plain-authentication checks passed.
- Windows runtime and packaging execution. Unix serial tests cannot certify
  Windows COM-port behavior.
- Intermediate X-series identity/catalog mappings, including the observed XHS3 and XHR/XHK. Their
  names in reference clients do not prove the full command/parameter catalog.
- Firmware-specific extensions beyond each referenced table. Later identities
  and unknown values remain explicit rather than being assigned a nearby catalog.
- Name editing, calibrator strings, named remote-key catalogs, network
  configuration, ISF data blocks, and other specialised commands not yet exposed.
  Their framing, availability and side effects need separate fixtures and APIs.
- Some table/example conflicts and mode-dependent value meanings remain
  unresolved; omitted controls are not reported as implemented.

The available X790R/RS540 remains test hardware, not a restriction on the backend
or a substitute for generation evidence.
