# Rust display-control library: research and interface proposal

Status: design proposal, 2026-10-19. The initial JVC TCP power backend now exists; see the README
for implemented Rust, CLI, and Python surfaces. Device APIs and examples below remain proposed, not
compile-tested hardware APIs. No package has been published.

<!-- Page brief: Audience: library contributors and application developers who
know Rust. Goal: define a reviewable consumption API informed by projector
protocol research. Outcome: evaluate imports, connections, commands, results,
runtime ownership, and remaining research. Type: architecture/design.
Scope: eight projector brands, reference implementations, proposed Rust API.
Excludes: automation editor implementation, changes to VoidVideo runtime,
hardware certification, publication. Evidence: linked vendor documents and
upstream repositories examined during the research; proposed contracts are
explicitly separated from existing capabilities.
Outline: purpose -> usage -> capabilities -> results -> lifecycle -> runtime
comparison -> research matrix -> open decisions. -->

## Purpose and boundaries

Build a standalone FOSS Rust display-control library, beginning with projectors. Applications
such as VoidVideo, Node-RED adapters, command-line utilities, and Python bindings
should be able to share its protocol implementations. The library handles
device communication; the caller decides when an action should run.

The first-pass research scope is JVC, Sony, Epson, BenQ, XGIMI, Valerion, Christie, and
Barco, including older serial-controlled models. These are research targets,
not claims of implemented compatibility. Picture-mode switching, lens memory,
power, input, and status queries are examples of the broader control surface.

Broader display support, including TVs, monitors, AWOL, Samsung, and LG, is a
long-term direction. It does not add drivers or DDC/CI implementation to the
first pass; expansion will proceed incrementally.

An automation editor, WebSocket event subscriptions to VoidVideo, and scripting
execution remain caller concerns. The library does not require Python or
JavaScript to execute protocols implemented in Rust.

## Importing and using the library

Working name: `display-control`, imported as `display_control`. Name
availability, crate layout, and version remain undecided. The local
path below describes a future sibling checkout, not an existing directory.

```toml
[dependencies]
display-control = { path = "../display-control", default-features = false, features = ["tokio", "jvc", "tcp"] }
tokio = { version = "1", features = ["rt", "macros", "net", "time"] }
```

The proposed first API uses an explicit driver, endpoint, protocol generation, and
timeouts. The generation selects documented command mappings; it does not claim that
the connected hardware has been verified. Authentication is explicit too.

```rust
use std::time::Duration;
use display_control::{
    ConnectionOptions, Endpoint, Authentication, PowerTarget,
    drivers::jvc::{Jvc, JvcProfile},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Illustrative protocol generation; test hardware does not define API scope.
    let options = ConnectionOptions {
        endpoint: Endpoint::tcp("192.168.1.50", 20554),
        authentication: Authentication::None,
        connect_timeout: Duration::from_secs(5),
        command_timeout: Duration::from_secs(3),
    };

    let mut projector = Jvc::connect(JvcProfile::XSeries, options).await?;

    // This operation changes projector power. The caller chooses to issue it.
    let receipt = projector.set_power(PowerTarget::On).await?;
    println!("Command result: {receipt:?}");

    // A separate device query; acceptance of power-on is not proof of readiness.
    let power = projector.query_power_state().await?;
    println!("Reported power state: {power:?}");

    projector.close().await?;
    Ok(())
}
```

The example performs no automatic retry, reconnect, or repeated state polling.
It demonstrates API shape, not a universal power-on sequence. Device-specific
warm-up and command availability remain visible to the caller.

### Serial connections use the same command interface

Enable the proposed `serial` feature and select the appropriate profile and
serial parameters. The driver validates that the profile supports the chosen
transport before opening the connection. These values are illustrative, not
recommended settings for every projector:

```rust
use display_control::{Endpoint, SerialSettings, DataBits, Parity, StopBits, FlowControl};

let endpoint = Endpoint::serial(SerialSettings {
    port: "COM3".into(),
    baud_rate: 9_600,
    data_bits: DataBits::Eight,
    parity: Parity::None,
    stop_bits: StopBits::One,
    flow_control: FlowControl::None,
});
// Put endpoint in ConnectionOptions, then connect the explicitly selected driver.
```

The caller supplies the port and settings from the model's protocol guide.
TCP, UDP, and serial are distinct endpoint variants. An unsuccessful connection
does not cause a switch to a different protocol or transport.

## Discovery, enumeration, and explicit probing

Discovery is a separate API from connecting and controlling a device. It returns
candidates for the caller to select; it does not open a control session or
automatically choose a control protocol. Expose the same operations through
Rust, Python, and the proposed executable.

| Proposed operation | Behavior | Result |
| --- | --- | --- |
| `discover_network(options).await` | Run explicitly selected discovery methods on selected local interfaces for a bounded observation window. Each method documents whether it listens for advertisements or sends discovery queries. | Candidates plus a completion/error result for each method/interface. |
| `serial_ports()` | Enumerate OS-visible serial ports without sending projector commands. | Port names and available adapter metadata; not confirmed projector identities. |
| `probe_identity(profile, connection_options).await` | Open the specified endpoint with the specified protocol/settings and perform its documented read-only identity exchange. Close the probe session afterward. | Queried identity or an explicit error; no persistent control handle. |

Candidate records contain the observed network address, advertised service/port
when present, optional manufacturer/model/serial fields, discovery method, local
interface, and observation time. Unknown values stay absent. An advertised
service is evidence about that service, not proof of control support or
authentication success. Preserve method provenance when merging observations;
do not merge devices merely because they share a model name.

Proposed Rust usage, inside an async function returning a compatible `Result`:

```rust
use std::time::Duration;
use display_control::discovery::{
    discover_network, DiscoveryMethod, NetworkDiscoveryOptions,
};

let report = discover_network(NetworkDiscoveryOptions {
    local_addresses: vec!["192.168.1.10".parse()?],
    methods: vec![DiscoveryMethod::SonySdap],
    observation_window: Duration::from_secs(5),
}).await?;

for candidate in &report.candidates {
    println!("{candidate:?}");
}
for method_result in &report.method_results {
    println!("{method_result:?}");
}
```

The address is the caller's selected local interface address, not a target
subnet to scan. Sony SDAP is a concrete reference: the existing
[Sony Python implementation](https://github.com/apaperclip/sony_projector_protocol)
listens for advertisements and keeps control-protocol selection separate.
Discovery methods for the other brands still need protocol-specific research;
this API does not promise universal network discovery.

Proposed Python equivalent, inside an async function:

```python
from display_control import discovery

report = await discovery.discover_network(
    local_addresses=["192.168.1.10"],
    methods=[discovery.DiscoveryMethod.SONY_SDAP],
    observation_window_seconds=5.0,
)
for candidate in report.candidates:
    print(candidate)
for method_result in report.method_results:
    print(method_result)
```

Completing the observation window without observations yields an empty candidate
list, not a conclusion that no projector exists. Bind failures, unsupported
methods, and receive errors are explicit method failures, not empty successful
results. A report with any method failures is incomplete; observed candidates
retain their evidence but do not conceal the failures. Invalid options fail
before discovery starts. Cancellation stops discovery and closes its resources;
it is not reported as a completed observation window.

Serial enumeration can use the Rust
[`serialport::available_ports`](https://docs.rs/serialport/latest/serialport/fn.available_ports.html)
facility. USB adapter manufacturer/serial metadata identifies the adapter, not
the attached projector. Identity probing requires the caller's chosen port,
baud rate, framing, profile, and credentials where applicable. It does not cycle
through baud rates or protocols, change projector settings, or wake the device.
If the selected protocol has no documented identity query, report that probing
is unsupported. Explicitly configured endpoints remain usable independently of
discovery; discovery is not a prerequisite for connecting.

## Python bindings with PyO3

Use [PyO3](https://pyo3.rs/) for a Python extension backed by the same Rust
implementation. Keep the binding crate separate so Rust consumers do not depend
on Python. Package platform-specific wheels with
[maturin](https://www.maturin.rs/tutorial); installing a matching wheel should
not require users to install Rust. Python versions and wheel platforms remain
to be selected, with Windows explicitly included in the intended targets.

Proposed Python package/import name: `display_control`, subject to name
availability. This is an API sketch, not an installable package or tested example:

```python
import asyncio
from display_control import Authentication, ConnectionOptions, Endpoint, PowerTarget
from display_control.jvc import Jvc, JvcProfile


async def main():
    options = ConnectionOptions(
        endpoint=Endpoint.tcp("192.168.1.50", 20554),
        authentication=Authentication.none(),
        connect_timeout_seconds=5.0,
        command_timeout_seconds=3.0,
    )
    async with await Jvc.connect(JvcProfile.X_SERIES, options) as projector:
        receipt = await projector.set_power(PowerTarget.ON)
        print(receipt.evidence)
        print(await projector.query_power_state())


asyncio.run(main())
```

The async context manager closes the session on exit; it does not power off the
projector. This mirrors the Rust example's explicit action and result semantics.
Inside an existing Python event loop, callers await operations directly instead
of invoking `asyncio.run()`.

Propose [pyo3-async-runtimes with its Tokio bridge](https://github.com/PyO3/pyo3-async-runtimes)
to convert Rust futures into Python awaitables. Python owns its asyncio loop;
the binding layer manages the Rust runtime used by the extension. PyO3 alone
does not make Tokio I/O run on Python's event loop. Runtime initialization,
shutdown, interpreter support, and cancellation propagation require binding-level
tests before this contract is implemented. See the
[PyO3 async integration guide](https://pyo3.rs/main/ecosystem/async-await.html).

Keep protocol work in Rust, including authentication, framing, and response
parsing. Map structured Rust errors to Python exceptions while preserving device
rejection details and whether a command may have been transmitted. Expose the
same capability descriptors and receipt evidence to Python. Device I/O must not
block the Python event loop or hold the interpreter lock while waiting.

Python permits concurrent calls on the same object, unlike the proposed Rust
`&mut self` interface. The binding should reject a second in-flight operation
with an explicit busy error; it must not silently introduce an unbounded queue.
Cancellation retains the session semantics described below. A synchronous Python
facade remains an open convenience option, not part of this initial async sketch.

PyO3 is a binding mechanism, not a licensing exception. The licensing direction
is LGPL-3.0-or-later, with distribution requirements described below.

## Distribution and contribution goals

The chosen licensing direction for original library code is **LGPL-3.0-or-later**.
The goal is a shared FOSS device-control core that many automation systems can
use and ship, with improvements contributed back to that core. This proposal
records the decision; it does not relicense VoidVideo or any third-party code.

Provide three consumption surfaces backed by the same protocol implementation:

| Surface | Intended consumer | Distribution shape |
| --- | --- | --- |
| Rust API | Native Rust applications | Cargo library with typed async methods. |
| Python API | Python automation and integrations | PyO3 extension packaged as platform wheels. |
| Standalone executable | Automation systems able to launch a process | Native executable with structured requests, JSON results, and documented exit codes. |

The executable is a proposed additional adapter, not a second protocol engine.
It owns its runtime and translates commands into core API calls. One-shot
invocation versus a persistent stdin/stdout session remains undecided: the
latter can retain device connections between actions. Neither requires an HTTP
server or an automation editor. Connection configuration and credentials need
an explicit input design before command-line examples become a stable contract.

LGPL allows integration into applications under other licenses subject to its
conditions. Distributed library modifications remain covered, but the license
does **not** require contributors to submit changes upstream. Encourage that
through documented driver contribution steps, protocol tests, and model/firmware
test records. See [GNU's LGPL linking guidance](https://www.gnu.org/licenses/gpl-faq.en.html#LGPLStaticVsDynamic)
and the [LGPLv3 text](https://www.gnu.org/licenses/lgpl-3.0.html).

Before release, define the source, notices, and replacement/relinking materials
for each artifact. Rust static linking and Python wheels need particular
attention; selecting LGPL alone does not establish compliant packaging. Audit
the licenses of adopted implementations separately. The exact executable and
binding packaging arrangements remain design work.

## Common operations and model-specific capabilities

The [cross-brand terminology map](terminology.md) records
canonical meanings, native command names, source revisions, and unresolved
mappings for all eight initial brands. It separates picture presets from broader
recalls and signal telemetry from input interpretation and image processing.

Expose familiar operations through typed methods where their meanings align:

| Proposed method | Meaning |
| --- | --- |
| `query_identity().await` | Query available device identity; unavailable fields remain explicitly unknown. |
| `query_power_state().await` | Query reported power state, including transitional states where exposed. |
| `set_power(target).await` | Request on or standby; return the evidence provided by the protocol. |
| `inputs()` / `select_input(id).await` | List known selectable inputs and request one. |
| `picture_modes()` / `select_picture_mode(id).await` | List known modes for the selected profile/context and request one. |
| `capabilities()` | Describe supported operations and whether each supports setting, querying, or both. |

Do not create one universal enum containing every manufacturer's picture modes.
Use opaque, driver-qualified identifiers with readable labels and provenance.
The identifiers come from the library's descriptors, not from UI labels or
array positions. A mode ID is only valid for its driver/profile context.

```rust
// Proposed editor flow: display choices, save the chosen stable identifier.
for mode in projector.picture_modes()? {
    println!("{}: {}", mode.id(), mode.label());
}

// Later, the application loads the user's saved choice.
let selected = projector.resolve_picture_mode(&saved_mode_id)?;
let receipt = projector.select_picture_mode(selected.id()).await?;
```

This fragment assumes an existing connection and a caller-owned `saved_mode_id`.
It does not select a mode automatically. A removed or invalid identifier is an
error, not a request to use another mode.

Capabilities distinguish three cases: supported, unsupported, and unknown.
Descriptor provenance identifies whether information comes from a documented
profile, a live device query, or a hardware-tested record. A supported command
may still be unavailable in the device's current power/input state; that remains
a reported device error.

For operations that do not share semantics across brands, expose typed
driver-specific APIs. For example, JVC installation modes and Barco Pulse
properties need not be forced into an identical command vocabulary.

### One implementation for Rust callers and visual editors

A proposed dynamic interface would expose `OperationDescriptor` values containing
a stable ID, label, parameter types, allowed values, and result evidence support.
An editor can build controls from these descriptors and call:

```rust
let operation = projector.operation(&saved_operation_id)?;
let command = operation.validate(saved_arguments)?;
let receipt = projector.execute(command).await?;
```

Here the saved operation ID and arguments belong to the caller. Validation
rejects unknown operations and invalid parameter values before sending bytes.
Typed methods and dynamic execution must invoke the same protocol implementation
and result handling. This is a proposed extension of the API, not a commitment
to implement an editor or a general-purpose scripting engine.

## Rust correctness and naming conventions

These conventions define the proposed library contract; no compiler settings or
CI checks have been implemented yet. They apply to the core and to the meaning
preserved by Python and executable adapters.

### Types enforce valid requests

Use enums for finite states and explicit `match` arms for every variant of enums
we own. Do not use wildcard arms to hide newly added states. A raw wire-value
match can have an explicit error arm for unrecognized values; it must not turn
an unknown value into a known state. Exhaustive handling proves coverage, not
that each arm implements the correct behavior.

Separate requested power targets from observed states:

```rust
pub enum PowerTarget {
    On,
    Standby,
}

pub enum PowerState {
    On,
    Standby,
    Warming,
    Cooling,
    Fault,
}
```

This is an initial vocabulary, not proof that every device reports these states.
Unknown protocol values must produce a typed error with the raw value preserved.
Adding a genuinely new observed state requires an explicit mapping decision.
Keep central control enums exhaustive; adding variants may require a breaking
release. Use `#[non_exhaustive]` selectively because it requires downstream
callers to handle unspecified future variants.

Use distinct newtypes for `PictureModeId`, `InputId`, and `LensMemoryId`. Keep
validated fields private and validate fallible construction with `Result` or
`TryFrom`. Newtypes prevent mixing identifier kinds; execution must additionally
check driver/profile ownership and current command availability. Deserialization
and Python conversion must pass through the same validation, not bypass it.

Represent physical units explicitly, such as `Duration`, rather than unlabelled
numbers. Preserve native ranges for vendor controls; do not invent conversions
between semantically different scales. Use `Option` for legitimate absence,
`Result` for failure, and the capability model for supported/unsupported/unknown.
Do not collapse query failures into absent values.

### Names reveal effects

| Naming pattern | Contract |
| --- | --- |
| `query_power_state().await`, `query_identity().await` | Fresh device exchange; failure is returned. |
| `capabilities()`, `picture_modes()` | Local descriptors with provenance and profile/context scope. |
| `set_power(target).await` | Request a target and return command evidence. |
| `select_picture_mode(id).await` | Select a discrete device-specific choice. |
| `recall_lens_memory(id).await` | Recall saved lens settings with documented scope. |
| `send_remote_key(key).await` | Remote action, including toggle or menu semantics where applicable. |
| `encode_*`, `decode_*` | Pure transformations with no transport or runtime dependency. |
| `as_*`, `to_*`, `into_*` | Follow Rust view, retaining-conversion, and consuming-conversion conventions. |

Use `UpperCamelCase` for types and `snake_case` for methods/modules. Keep the
same semantic vocabulary in bindings. Reserve generic `execute` for the dynamic
operation interface. The cross-brand terminology map defines which concepts
share a meaning; similar vendor labels alone do not justify merging them.

### Errors and lifecycle remain explicit

Return typed errors with underlying causes. Device input and caller configuration
must not trigger `unwrap`, `expect`, or deliberate panics in production paths.
Do not erase errors into strings in the core; adapters must preserve categories,
transmission status, and command evidence in their native result representations.

Mark receipts `#[must_use]` and deny `unused_must_use` in our crates. This detects
accidental ignored results, but explicit discards remain possible and downstream
lint policy belongs to the consumer. Review must still check evidence handling.
The existing session contract governs ordering, cancellation, and shutdown; a
cancelled command cannot be represented as an unattempted command once bytes may
have been sent. No implicit retries or command replay are introduced.

### Additional correctness checks proposed for implementation

These are recommended validation measures for the future library, not new
runtime features:

| Check | Defect it should detect |
| --- | --- |
| Compile-fail API examples | Passing an input ID as a picture-mode ID, or an observed power state as a target. |
| Vendor/captured packet fixtures | Wrong command bytes, byte order, framing, or reply interpretation. Round-trip tests alone can let encoder and decoder share the same mistake. |
| Streaming parser tests | Replies split at every byte boundary, multiple frames in one read, incomplete frames, invalid lengths, and unexpected response codes. Incomplete data is pending until EOF/deadline establishes failure. |
| Property tests and parser fuzzing | Panics, arithmetic errors, and violations of documented parser invariants on arbitrary input. Apply protocol/profile frame limits before allocating from received length fields. |
| Scripted transport tests | Partial writes, EOF, delayed replies, timeout and cancellation at exchange stages; verify transmission evidence and that an invalidated session rejects further commands. |
| Adapter contract tests | Rust, Python, and executable paths preserve errors, choice IDs, evidence, and cancellation semantics without independently implementing device behavior. |
| Build and API checks | Formatting, selected Clippy lints, doctests once the crate exists, and builds for supported features/platforms and the declared minimum Rust version. |

Prefer safe Rust in protocol code. Proposed enforcement is `forbid(unsafe_code)`
in the codec/core crate; this is not a claim that dependencies or the PyO3
boundary contain no unsafe code. Any necessary unsafe interoperability belongs
in a narrow, separately reviewed boundary with documented invariants.

Rust references: [exhaustive matching](https://doc.rust-lang.org/book/ch06-02-match.html),
[enum evolution](https://doc.rust-lang.org/reference/attributes/type_system.html),
[argument validation](https://rust-lang.github.io/api-guidelines/dependability.html),
[naming](https://github.com/rust-lang/api-guidelines/blob/master/src/naming.md),
and [must-use diagnostics](https://doc.rust-lang.org/stable/reference/attributes/diagnostics.html).
For async implementation review, consult [Tokio cancellation safety](https://docs.rs/tokio/latest/tokio/macro.select.html);
not every read operation is safe to abandon and resume.

## What successful completion means

Proposed result types distinguish the evidence available:

```rust
#[must_use = "inspect the command evidence before reporting success"]
pub struct CommandReceipt {
    pub evidence: CommandEvidence,
}

pub enum CommandEvidence {
    Sent,           // Complete command handed to transport; device outcome unknown.
    Acknowledged,   // Device accepted the command; physical completion not implied.
    Confirmed,      // Protocol-defined completion or explicit matching state readback.
}
```

An `Ok(CommandReceipt)` means the requested exchange completed at the stated
evidence level. Only `Confirmed` establishes the requested device outcome;
`Sent` and `Acknowledged` must not be displayed as confirmed physical success.
No extra readback query is implied by a setter unless its method contract
explicitly includes one. A query returns observed data, not a cached substitute.

While an exchange is active it is pending. A timeout is a failure with an
explicit outcome-unknown marker if transmission may have occurred. Error
categories should include invalid arguments, unsupported operation/transport,
authentication failure, device rejection, timeout, disconnection, and malformed
response. Preserve whether transmission was not attempted, may have occurred,
or completed so callers can interpret failures accurately.

There is no automatic replay after a timeout or disconnect. The caller receives
the error and decides what to do next. Credentials must not appear in debug
representations or returned diagnostic text.

## Session ownership, ordering, and shutdown

The caller owns a logical projector handle and the async runtime. The driver
owns the TCP socket lifecycle: retaining a handle does not mean retaining an
open socket. The first design uses `&mut self` for exchanges, making one
in-flight command per handle the default API shape. This keeps request/reply
ordering explicit; multiple projectors can still operate concurrently through
separate handles. This does not coordinate other processes or independently
created handles targeting the same projector.

### Connection lifetime belongs to the driver profile

Each model/protocol profile must establish its connection lifetime from protocol
evidence. One exchange may require a fresh connection and handshake; another
protocol may support a persistent session. Do not assume persistence because
the transport is TCP, or impose per-command reconnection on every protocol.
Unknown lifecycle requirements remain an explicit profile research gap.

For a per-exchange profile, the driver performs:

1. Open TCP and complete the required greeting/authentication handshake.
2. Send the command within the profile's timing constraints.
3. Consume and validate the complete acknowledgment and response required by
   that command. Flushing outgoing bytes does not establish exchange completion.
4. Perform the specified shutdown and release the socket before reporting the
   exchange finished. A subsequent caller-requested command starts a new
   connection; it does not replay the previous command.

The logical handle remains usable after normal per-exchange closure. The
proposed `connect(...).await` constructor must document its initial exchange
before implementation; its name must not promise an indefinitely open socket.
Users should not have to call `close()` after every command to satisfy a
projector's protocol.

Profiles must record handshake and response deadlines, command spacing, idle
connection rules, and any required disconnect sequence. Timing values need
model/protocol evidence; there is no universal delay or automatic retry policy.

### Evidence and limits

The [JVC D-ILA control guide, version 1.4, page 22](https://support.jvc.com/consumer/support/documents/DILAremoteControlGuide.pdf)
describes connection establishment before each command and five-second timing
windows for the listed legacy LAN models. It is evidence for those models, not
a lifecycle specification for every newer JVC projector.

The inspected [pyjvcprojector exchange implementation](https://github.com/iloveicedgreentea/pyjvcprojector/blob/a484707413a5f240c725d3cd5e9ed2772594075d/jvcprojector/device.py)
uses delayed disconnects and command spacing; an implementation comment reports
lockups even on NZ models when sending commands too quickly. This is useful
implementation experience, not a verified universal timing requirement. Do not
copy its keepalive behavior or delay values without profile validation.

The user's prior projector problem may have involved connection retention,
incomplete replies, or command timing. Its cause has not been established.

### Cleanup, cancellation, and verification

`close().await` terminates the session and releases its transport. Dropping the
handle releases resources but does not perform a device action. Cancellation
after bytes may have been sent does not undo the command. The proposed contract
marks that session unusable for further commands until explicitly closed and a
new session established, preventing a late response from being mistaken for a
new command's reply.

Per-exchange socket ownership must release the transport on success, failure,
and cancellation, including failures during the handshake. A persistent profile
retains its socket only across successful exchanges; failed or cancelled
exchanges release and invalidate it. Normal shutdown can
await the protocol's close procedure; Rust `Drop` cannot promise an asynchronous
exchange or confirmation that the remote device has released its session.
Cancellation must not leave a retained socket waiting for another command.
If cleanup fails after a command was acknowledged or confirmed, report the
cleanup failure while preserving that command evidence; do not imply the device
action was undone or invite an automatic replay.

Scripted TCP-peer tests must verify handshake ordering, complete reply parsing,
profile-specific connection reuse/closure, command spacing, and socket release
on error and cancellation. Include fragmented replies, delayed responses, and
peer closure; verify that invalidated sessions reject new commands. Hardware
validation must separately establish that the projector accepts the next
connection and releases its control slot. A local socket close alone does not
prove firmware behavior.

Protocols with unsolicited messages need an explicit receive/event design.
Whether this requires a caller-driven session future or an owned receive task
is an open design decision. No background polling or per-device worker threads
are assumed here. Implementing this library does not itself authorize changes
to VoidVideo's execution owners.

## Runtime proposal: independent codecs, Tokio client

Keep command encoding, parsing, and model catalogs independent of the async
runtime. Use Tokio for the first network/serial client implementation, subject
to dependency inspection and Windows validation. Do not implement a second
runtime backend solely to claim runtime independence.

| Option | Evidence and fit | Decision still needed |
| --- | --- | --- |
| [Tokio](https://docs.rs/tokio/latest/tokio/runtime/index.html) | TCP/UDP, timers, current-thread or multithread execution; [tokio-serial](https://github.com/berkowski/tokio-serial) supplies async serial, including Windows test paths. | Minimal feature selection and actual Windows serial behavior. |
| [smol](https://docs.rs/smol/latest/smol/) | TCP/UDP, timers, small executor; documents `async-compat` for Tokio-based libraries. | Native serial strategy and whether adopted dependencies still require Tokio. No footprint comparison measured yet. |
| Blocking Rust | `std::net` and [serialport](https://github.com/serialport/serialport-rs), with Windows port enumeration and blocking I/O. | Suitable for a synchronous client, but concurrent sessions/events need caller execution management. |

A Tokio current-thread executor can serve this workload without allocating a
worker per CPU. It must remain driven while operations run. Rust consumers can
use their existing runtime; a future CLI or language adapter would own its own
runtime lifecycle. No scripting language runtime is required by the protocol
core. Python bindings use the PyO3 approach above; Node-RED bindings and a C ABI
remain separate design decisions.

Proposed feature names are `tokio`, `tcp`, `udp`, `serial`, and individual driver
names. The implementation should explicitly declare their dependency relations;
the Cargo example above is illustrative, not a validated feature matrix.

## Projector research and reference implementations

Sources below were identified during initial research. Repository descriptions
are evidence of existing work, not proof of quality, license compatibility, or
support for every model. Inspect implementation, license, tests, and firmware
coverage before adopting code. Record exact revisions during that audit.

| Brand and research families | Protocol material | Existing code | Main investigation |
| --- | --- | --- | --- |
| JVC: X/RS, NX/N, NZ | [Official D-ILA control guide](https://support.jvc.com/consumer/support/documents/DILAremoteControlGuide.pdf): serial/network framing and acknowledgments; older model coverage. | Python: [pyjvcprojector](https://github.com/iloveicedgreentea/pyjvcprojector), [jvc_projector](https://github.com/bezmi/jvc_projector). | Binary framing, network handshake/authentication, command sequencing, newer-model catalogs. |
| Sony: HW/VW, XW | [XW network controls](https://helpguide.sony.net/vpl/xw8100/v1/en/contents/TP1001688586.html), [ADCP configuration](https://helpguide.sony.net/vpl/xw8100/v1/en/contents/TP1001689518.html). | Python: [pySDCP-extended](https://github.com/kennymc-c/pySDCP-extended), [sony_projector_protocol](https://github.com/apaperclip/sony_projector_protocol), [ADCP integration](https://github.com/kennymc-c/ucr-integration-sonyADCP). | Separate SDCP/PJ Talk and ADCP implementations; serial differences; model-specific command lists. |
| Epson: Home Cinema/EH-TW, LS, older serial models | [Home-projector ESC/VP21 guide](https://files.support.epson.com/pdf/pltw1_/pltw1_cm.pdf), [LS11000/LS12000 guide](https://download3.ebz.epson.net/dsc/f/03/00/16/41/09/6077b29ff5c641b04a5cd74fe0795a0b34b35912/UsersGuide_EHLS12000B_EN_Rev07.pdf). | Python integration: [uc-intg-epson](https://github.com/mase1981/uc-intg-epson). | ESC/VP21 serial, ESC/VP.net sessions, delimiters/errors; older ESC/VP versions; model-specific PJLink/web support. |
| BenQ: W/HT/TK/X, older W models | [Official W5800 RS-232/LAN guide](https://esupportdownload.benq.com/esupport/PROJECTOR%20FOR%20CONSUMER/Control%20Protocols/W5800/W5800_RS232%20Control%20Guide_1.0.1_Windows_250409141831.pdf). | Python: [benqprojector.py](https://github.com/rrooggiieerr/benqprojector.py). | Shared ASCII encoding across transports; queries and unsupported/blocked responses. Upstream labels native network-projector support experimental. |
| XGIMI: Horizon/smart families; TITAN separately | No universal vendor protocol verified in this research. | Python: [Xgimi-4-Home-Assistant](https://github.com/manymuch/Xgimi-4-Home-Assistant); experimental [TITAN bridge](https://github.com/digunderground/titan-bridge). | Local UDP, exact supported models, remote keys versus discrete commands. TITAN hardware-bridge results are separate evidence. |
| Valerion: VisionMaster Plus/Plus2/Pro/Pro2/Max | [Official AWOL Link entry point](https://support.valerion.com/hc/en-us/articles/17088458288143-What-is-AWOL-Link), [linked command sheet](https://docs.google.com/spreadsheets/d/1HawY81mBVMd1gWJ_ILrx36kF0Edu8lhr/edit): UDP port 4352. | No standalone Python/Rust implementation verified in the initial search. | Extract complete command catalog, replies, and firmware coverage. The retrieved sheet exposed transport details but not its command rows. |
| Christie: M, Mirage, HS/Jazz, cinema families | [M serial API](https://www.christiedigital.com/globalassets/resources/public/020-100224-11-christie-lit-tech-ref-m-series-serial-commands.pdf), [Mirage 4K](https://www.christiedigital.com/globalassets/resources/public/020-101449-03-christie-lit-tech-ref-m4k-serial-api.pdf), [Jazz](https://www.christiedigital.com/globalassets/resources/public/020-103859-02-christie-lit-tech-ref-js-series-wuxga-api.pdf), [third-party API](https://www.christiedigital.com/globalassets/resources/public/020-102861-12-Christie-LIT-TECH-REF-3rd-Party-API.pdf). | JavaScript: [Companion Christie module](https://github.com/bitfocus/companion-module-christie-projector). C++: [ofxPJControl](https://github.com/nullboundary/ofxPJControl). | Family-specific catalogs, serial/network sessions, queries and asynchronous messages. |
| Barco: Pulse residential/professional, legacy separately | [Official Pulse Prospector/API documentation entry point](https://www.barco.com/it/support/docs/R5916611). | Rust: [barco-pulse-rs](https://github.com/efstratios97/barco-pulse-rs); C++: [ofxPJControl](https://github.com/nullboundary/ofxPJControl). | Persistent TCP JSON-RPC, authentication, method/property catalogs, events; legacy protocols require independent research. |

Cross-brand references: [official PJLink specifications](https://pjlink.jbmia.or.jp/english/)
and the Rust [pjlink crate](https://docs.rs/crate/pjlink/latest). The examined
crate release is 0.2.0 from 2019 and describes unparsed responses; current
specification coverage must be checked before reuse.

The examined [barco-pulse-rs manifest](https://github.com/efstratios97/barco-pulse-rs/blob/master/Cargo.toml)
declares MPL-2.0, Tokio with `full`, and HTTP/YAML dependencies. This provides a
concrete Rust reference, but neither its dependency footprint nor code should
be adopted without inspection. Our LGPL choice does not change upstream terms.

## Decisions and next research

| Question | Proposed position or remaining work |
| --- | --- |
| How do Rust callers use it? | Explicit driver/profile, explicit connection options, typed async methods, caller-owned session. |
| How do editors use it? | Proposed operation descriptors and validated dynamic commands sharing the typed implementation. |
| Discovery? | Separate network discovery, serial enumeration, and explicit identity probing. Research methods per family; expose candidates and per-method outcomes through all adapters. |
| Runtime? | Provisional Tokio client with runtime-independent codecs; compare measured dependencies before final selection. |
| Common versus vendor-specific API? | Common semantic operations plus driver-specific commands and capability metadata; see the [terminology map](terminology.md) for initial mappings and evidence gaps. |
| Full model list? | Expand each family into model/firmware/transport records; distinguish documented, implemented, and hardware-tested support. |
| Event delivery? | Inspect unsolicited-message protocols before choosing receive ownership and subscription API. |
| Authentication types? | Audit actual handshakes before finalizing credential variants and profile requirements. |
| Python? | PyO3 extension with proposed asyncio API, pyo3-async-runtimes/Tokio bridge, and maturin wheels. Select Python versions and verify Windows packaging. |
| Distribution? | LGPL-3.0-or-later direction accepted. Rust crate, PyO3 wheels, and standalone executable share the core. Choose name/repository, executable request lifecycle, and compliant packaging. |

The next evidence pass should inspect the referenced code and vendor command
catalogs for each family, recording framing, authentication, timing, replies,
events, transport settings, license, and test evidence. Use those findings to
revise this interface before implementing the library. No single automation
example defines the library's acceptance criteria.
