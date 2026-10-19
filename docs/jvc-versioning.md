# JVC control protocol revisions and compatibility

<!-- Brief: Contributors need to represent JVC protocol evolution without tying
API scope to available test hardware. Goal: distinguish vendor document versions,
wire identification, authentication, and command semantics. Evidence: linked JVC
specifications and pinned Python sources. Outline: finding -> evidence -> wire
identification -> proposed library mapping -> unresolved details. Research and
architecture guidance only; no new runtime behavior is implemented here. -->

JVC publishes command specifications for product families and revises those
specifications. The inspected documents do not define one globally ordered,
negotiated API version. A document's “Ver. 1.0” is not a value the caller should
supply as `JvcApiVersion::V1`.

Keep four things separate: document revision, device identity, device software
version, and LAN authentication behavior. Commands share framing while their
availability, parameters, and meanings can differ across catalogs.

## Primary-source evidence

| Specification | Vendor identification | What it establishes |
| --- | --- | --- |
| [2015 command catalog](https://support.jvc.com/consumer/support/documents/2015model_JVC_External_Control_Command_spec_v1_0.pdf) | Cover: PJ06030001B, v1.0, 11 Dec 2015; RS400/500/600 and related X-series families | Shared framing, command tables, and applicability columns. Power value `3` is reserved (p.11). |
| [2024 command catalog](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/2024-D_ILA_External_command_(Ver1.0).pdf) | PJ14020001B, v1.0, 6 Nov 2024; NZ700/NZ500 families and regional aliases | Another v1.0 with a different document identity. `MD` and `IFSV` queries and the same basic header/unit/command/data/end framing. |
| [2025 command revision](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/External-command_for-LEO4(Ver2.0).pdf) | PJ14010001B, v2.0, 8 Oct 2025; NZ900/NZ800 families and regional aliases | Separate family catalog. Power value `3` denotes the power-on sequence (p.12); command applicability and parameter tables remain important. |
| [2024 LAN connection specification](https://www.jvc.com/content/dam/jvc/usa/projectors/installers-calibrators/LANconnection_spec_2024_EN.pdf) | v1.0, 9 Dec 2024; covers both of the newer families above | Separate connection contract: SHA-256 password authentication, configurable port, and conditional 60-second idle disconnect. |

The newer PDFs are linked from JVC's [installer documents page](https://www.jvc.com/usa/projectors/installers-calibrators/).
Document numbers above come from covers. The 2015 PDF has inconsistent document
numbers in its cover and page footers; record the URL, revision date, and digest
as well as the cover ID when maintaining provenance.

A second command difference: the 2015 adjustment table describes `PMST` as a
numeric smoothing adjustment, whereas the 2025 table describes it as Smoother
with enumerated data. Reusing a command identifier does not guarantee that its
parameter codec remains interchangeable (2015 p.26; 2025 pp.27,34).

## What the projector reports

`MD` reports a vendor identification payload, not a negotiated protocol version.
The catalog maps that payload to product families and regional aliases. For
example, the 2024 catalog has `ILAFPJ -- D8A1` / `D8A2`; the 2025 catalog has
`ILAFPJ -- B8A1` / `B8A2` (pp.23 and 25 respectively). Preserve the raw payload;
do not infer a release year by decoding an undocumented naming pattern.

`IFSV` reports device software version. It is distinct from the revision printed
on a command specification. Neither query is an API-version handshake. No
capability-enumeration command was identified in the inspected command tables;
that is a research finding, not a claim about every JVC protocol ever shipped.

The current [pyjvcprojector reference](https://github.com/iloveicedgreentea/pyjvcprojector/blob/a484707413a5f240c725d3cd5e9ed2772594075d/jvcprojector/projector.py)
queries identity and software version, maps identity codes to names, and selects
some additional queries using model-family checks. Its software-version query
is conditional on power being on. It does not ask callers to select a global
API version. [Arve's command definitions](https://github.com/arvehj/jvcprojectortools/blob/2361e5e569ec7a75407b42fff2934fa69de21fd1/jvc_command.py)
also map `MD` responses to groups of devices, not one test projector.

## How the library should represent this

This is the mapping from the evidence. Identity acquisition and catalog-selected controls are implemented; the catalog
is still incomplete. See [current coverage](jvc-controls.md).

- Keep one JVC backend and common framing/transport code. Do not require a retail
  model name just to send shared commands.
- Store catalog provenance as document ID + revision + date + source, separate
  from the library's own release version. Do not make unrelated catalog versions
  globally comparable.
- Expose raw identity and software-version queries. Interpret those using
  documented mappings; retain an unknown identity as unknown metadata.
- Describe command support and parameter semantics in catalog data. Reuse common
  definitions and attach documented family/firmware differences where required.
  Do not assume every later catalog is a superset of every earlier catalog.
- Select authentication explicitly from its documented connection contract.
  Authentication happens before identity queries; `PJ_OK` alone does not tell
  us which password scheme to use. No automatic alternate-authentication attempts.
- Keep support evidence separate from hardware validation. An unknown identity
  does not redefine shared framing or justify silently selecting another catalog.
  If a requested command requires unresolved semantics, report that explicitly.

Firmware should affect support only where a vendor revision or measured evidence
establishes the threshold. These PDFs do not supply a complete mapping from
firmware versions to every catalog revision. Do not invent one from release dates.

## Consequences for the existing implementation

The library implements the plain `PJREQ` handshake and common power frames.
`open()` reads `MD`, checks power, and reads `IFSV` when on. Information is held
by the returned display handle, refreshed only explicitly or by opening a new
handle. Unknown identity remains explicit. Firmware while off is marked deferred.

The catalog mapping recognizes XHP1/2/3, A2B1/2/3 and B2A aliases, B5A1/2/3,
B5B1, D8A1/2, and B8A1/2 identity payloads. It distinguishes reserved power value `3` in the older
catalog from the power-on sequence in the newer catalogs. This mapping is source
provenance for that semantic rule, not automatic selection of every feature in
the latest firmware. Other identities still use common power frames and retain
unknown support for the ambiguous value.

The per-command socket lifecycle remains unchanged. The expanded backend adds
explicit padded-password/SHA-256 authentication and RS-232 without retaining idle TCP sockets.

Firmware parsing follows the general `@` response framing and the pinned Python
protocol implementation; it does not accept the ACK-with-data form illustrated
in the inconsistent newer PDF example. It preserves the six-byte ASCII payload
without interpreting version-number punctuation or padding. This path is tested
against a simulator, with physical-projector confirmation still outstanding.

## Retrieved artifact provenance

Retrieved 2026-10-19. PDFs are referenced, not redistributed in this repository.

| File | SHA-256 |
| --- | --- |
| 2024-D_ILA_External_command_(Ver1.0).pdf | `950a8379536c9984f90d9fdec0c2223ff3387c3f7ad7dab901dba41f8cd6940b` |
| External-command_for-LEO4(Ver2.0).pdf | `cc2f96a5131290da0c512647a89c2309665158adabed38e6a94fb7f70efbd5f6` |
| LANconnection_spec_2024_EN.pdf | `97561ed19243f1513f8b516e32c0065e6808c0a13227b700945159670b3d77c6` |
