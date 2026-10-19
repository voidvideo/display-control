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
    let mut projector = JvcProjector::open("192.168.1.20:20554").await?;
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

Replace the example address with your projector's IP or hostname and port.
The CLI opens and identifies the display before executing the subcommand.
Use `info` to print the acquired information without changing the projector. The query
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
    projector = await JvcProjector.open("192.168.1.20:20554")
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
Invalid power targets raise `ValueError` before command I/O. Invalid endpoints
fail during `open()`; no ready handle is returned.

## Connection and result semantics

`open(endpoint).await` resolves the endpoint, authenticates, reads `MD` identity,
queries power, and reads `IFSV` firmware when power is on. It returns a ready
handle only after acquisition succeeds. All these operations are read-only.
There is no global cache and no caller-supplied model restriction. Hostnames use
the first DNS address returned, without trying alternatives on connection failure.

`information()` returns the local snapshot in Rust; Python exposes the same
snapshot as `await projector.information()` (no network traffic). Raw identity
and firmware bytes are preserved as ASCII strings, including firmware padding.
If the projector is not on during acquisition, firmware is explicitly
`deferred_until_power_on`. A later power query does not secretly retry firmware.
Use `refresh_information().await` / `await projector.refresh_information()` to
reacquire it. Opening a new handle also acquires fresh information.

Known identification payloads resolve to documented catalog references. A
catalog reference is not a claim that the projector runs that document's exact
firmware revision. Unknown identities remain unknown; common power commands
still use their documented framing. The implemented capability distinction is
power value `3`: the documented 2024/2025 families interpret it as warming; the
2015 catalog reserves it, and unknown catalogs report it as an unknown value.
The broader command/capability catalog remains future work.

Each query or setter opens a fresh TCP connection, authenticates, reads its ACK
and response, and closes. Commands reuse the acquired information; they do not
repeat identification. `close()` marks the logical handle closed and never
powers off the projector. A failed/cancelled command or refresh invalidates the
handle; its old information cannot be accessed through it. Open a new handle to
make another explicit attempt. There is no automatic retry or command replay.

DNS resolution, connect, greeting, and command-response phases default to five
seconds each. `open_with_timeout(endpoint, Duration)` adjusts those deadlines
in Rust; authentication and command transmission retain their five-second upper
bounds. Open performs several transactions, so this is not a total-open timeout.

ECO Mode must be Off for standby LAN control on equipment with that setting.
The [JVC protocol notes](docs/jvc-backend.md) link the vendor evidence. The current
transport still implements plain `PJREQ`; password authentication and network
discovery are not implemented by this change.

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
