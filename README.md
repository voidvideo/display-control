# display-control

A Rust display-control library, beginning with JVC D-ILA power control
over TCP. Includes a CLI and async Python bindings. LGPL-3.0-or-later.

The backend implements the documented PJREQ/PJACK protocol, shared across
JVC D-ILA generations. It does not select or restrict devices by model name.
Password-authenticated protocol support is not implemented yet.

The first backend implements fresh power queries and explicit on/standby
requests. It has passed simulated-projector tests; hardware validation remains
outstanding. Discovery, serial transport, picture modes, and other brands remain
planned. `backends` lists implementation metadata, not discovered devices.

<!-- Brief: Developers integrating the first backend need runnable entry points
and precise outcome/lifecycle semantics. Goal: use the implemented JVC API.
Outline: Rust -> CLI -> Python -> lifecycle -> build -> design links.
Evidence: jvc.rs, CLI parser, PyO3 methods, codec and loopback tests.
Excludes: future API catalog and detailed protocol research (linked below). -->

## Use from Rust

In a sibling application, add the library and Tokio:

```toml
[dependencies]
display-control = { path = "../display-control/crates/display-control", features = ["tcp"] }
tokio = { version = "1", features = ["rt", "macros", "net", "time", "io-util"] }
```

```rust
use display_control::{jvc::JvcProjector, DisplayBackend};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut projector = JvcProjector::new("192.168.1.20:20554".parse()?);
    println!("{:?}", projector.query_power_state().await?);
    projector.close().await?;
    Ok(())
}
```

`set_power(PowerTarget::On)` and
`set_power(PowerTarget::Standby)` return a `CommandReceipt`; inspect its
`evidence()`. An acknowledgment means the projector accepted the command, not
that warm-up or cooling has completed. The core codec and types have no runtime
dependency; the TCP backend uses the application's Tokio runtime.

A compiled query example is available with
`cargo run -p display-control --features tcp --example jvc_power -- 192.168.1.20:20554`.

## Use the CLI

From this checkout:

```sh
cargo run -p display-control-cli -- backends
cargo run -p display-control-cli -- jvc --address 192.168.1.20:20554 power-state
```

Replace the example address with your projector's numeric IP and port. The query
prints a JSON string such as `"standby"`. The `power-on` and `power-standby`
subcommands change power and return `{"evidence":"acknowledged"}` on ACK.
Errors go to stderr with a nonzero exit status. No operation retries automatically.

## Use from Python

Build/install into an isolated environment (Python 3.10+ and current stable Rust):

```sh
python3 -m venv .venv
.venv/bin/python -m pip install 'maturin>=1.9,<2'
.venv/bin/maturin develop --locked
```

On Windows use `.venv\Scripts\python.exe` and `.venv\Scripts\maturin.exe`.
Run this example with that environment's Python:

```python
import asyncio
from display_control import JvcProjector

async def main():
    projector = JvcProjector("192.168.1.20:20554")
    try:
        print(await projector.query_power_state())
        # Explicit power changes: await projector.set_power("on") or ("standby").
        # These return "acknowledged", not confirmation of physical readiness.
    finally:
        await projector.close()

asyncio.run(main())
```

The extension bridges asyncio to Tokio internally. Methods on one handle are
serialized. Cancelling an in-flight operation closes its socket and invalidates
the handle; cancelling a call still waiting for the handle does not interrupt
another operation. `DisplayControlError.kind` identifies the failure category.
Transport and timeout errors also expose `transmission`: `not_attempted`,
`may_have_occurred`, or `completed` (bytes written, not physical completion).
Invalid constructor arguments and power targets raise `ValueError` before I/O.

## Connection and result semantics

Construction performs no I/O. Each command opens a fresh TCP connection,
authenticates, reads the entire ACK and any query response, and closes the socket.
`close()` marks the logical handle closed; it never powers off the projector.
After an error or in-flight cancellation, construct a new handle to explicitly
attempt another operation. There is no automatic retry or command replay.

Connect, greeting, and command-response phases each default to five seconds.
Rust's `with_timeout(Duration)` adjusts those phase deadlines; authentication and
command transmission retain the vendor's five-second upper bounds. These are
phase deadlines, not a single total-operation timeout.

Power values map to standby, on, cooling, and fault. Reserved value `3` and other
unknown values produce an error; this protocol implementation does not infer a warming state.
ECO Mode must be Off to permit LAN control while the projector is in standby.
See the [JVC protocol notes](docs/jvc-backend.md) for vendor evidence.

## Validate a contribution

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check -p display-control --no-default-features --locked
cargo doc --workspace --no-deps --locked
.venv/bin/python -m unittest discover -s python/tests
```

Rebuild the Python extension after native changes before running its tests.
Tests use loopback peers; they do not discover or control physical devices.
A minimum Rust version is not yet claimed. Linux validation is local; the CI
workflow also targets Windows.

## Design and contribution rules

The [design proposal](docs/design.md) covers the broader intended API. The
[terminology map](docs/terminology.md) records cross-brand semantics. These
proposals include features beyond the implemented power-control slice above.

Use exhaustive enum matches, validated IDs, typed errors, and command evidence.
Never turn unknown protocol values into known states or replay a command
implicitly. Keep socket lifetime and timing in the driver and preserve failure
and cancellation semantics in adapters.

All packages remain `publish = false`; no registry package or remote repository
has been created. Upstream dependencies retain their own licenses. See
COPYING.LESSER and COPYING for this project's license.
