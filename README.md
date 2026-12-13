# display-control

A Rust display-control library with JVC D-ILA and Vivitek DH4665Z-BK backends.
The CLI and async Python bindings currently expose JVC. LGPL-3.0-or-later.

JVC supports catalog-selected picture and installation settings, power, TCP,
RS-232, SDDP discovery, and binary gamma/alignment transfers. See the
[coverage and evidence reference](docs/jvc-controls.md) for exact limits.
JVC validation includes simulated peers, Unix pseudoterminals, and read-only TCP
identity/standby queries on physical JVC hardware. Powered-on operation and
Windows execution remain outstanding. The Vivitek backend has simulated-peer
validation; physical DH4665Z-BK validation remains outstanding. Other brands
remain planned.

<!-- Brief: Developers integrating the first backend need runnable entry points
and precise outcome/lifecycle semantics. Goal: use the implemented JVC API.
Outline: Rust -> CLI -> Python -> lifecycle -> build -> design links.
Evidence: jvc.rs, CLI parser, PyO3 methods, codec and loopback tests.
Excludes: future API catalog and detailed protocol research (linked below). -->

## Use from Rust

Add the library and Tokio:

```toml
[dependencies]
display-control = { version = "0.1", features = ["tcp"] }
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

The Vivitek backend uses the model's native TCP/Telnet protocol on port 23:

```rust
use display_control::{vivitek::{LightMode, VivitekProjector}, DisplayBackend};

let mut projector = VivitekProjector::open("192.168.1.21:23").await?;
println!("{:?}", projector.query_power_state().await?);
projector.set_light_mode(LightMode::Custom).await?;
projector.close().await?;
```

See the [Vivitek backend reference](docs/vivitek-backend.md) for supported
controls, Custom Light behavior, network prerequisites, and validation limits.
Run the read-only example with
`cargo run -p display-control --features tcp --example vivitek_power -- 192.168.1.21:23`.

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
The [command catalog reference](docs/jvc-controls.md) describes the implemented settings and remaining gaps.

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
The [JVC protocol notes](docs/jvc-backend.md) link the vendor evidence. Select plain, padded-password, or SHA-256 authentication explicitly. Discovery is a separate operation and never opens a control handle.

## Settings, serial and discovery

List the acquired catalog before selecting a setting:

```python
projector = await JvcProjector.open("projector.local:20554")
print(await projector.commands())
print(await projector.query_setting("picture_mode"))
receipt = await projector.set_setting("picture_mode", "cinema")
print(receipt)  # {"evidence": "acknowledged"}
await projector.close()
```

Rust uses `query_setting("picture_mode").await?` and
`set_setting("picture_mode", jvc::SettingValue::Choice("cinema".into())).await?`.
Numeric values use `SettingValue::Number(-2)` in Rust and an integer in Python.
Choice strings and numeric values are validated before sending the command.

For SHA-256 authentication, Python accepts `open(address, password=password)`;
Rust accepts `open_authenticated(endpoint, Authentication::sha256(password)?,
Duration::from_secs(5)).await?`. The CLI reads the password from a file with
`--password-file path`; one final line ending is removed. Authentication is
selected before information acquisition, never inferred from an identity query.
For the 2021 plaintext protocol, use `Authentication::padded(password)?`, Python
`open(address, password=password, authentication="padded")`, or CLI
`--password-file path --authentication padded`. Passwords are padded to ten bytes;
no alternate authentication scheme is attempted. Omitting a password keeps plain
`PJREQ`, including for the X790R.

For optional readback verification, Rust offers `set_setting_verified`;
Python accepts `await projector.set_setting("picture_mode", "user_1", verify=True)`;
the CLI accepts `set picture_mode user_1 --verify`. Matching readback returns
`confirmed`; mismatch is an explicit verification error. See the
[command result contract](docs/jvc-controls.md#command-values-and-results).


Enable the Rust `serial` feature for `JvcProjector::open_serial("COM3",
Duration::from_secs(5)).await?`. Python exposes `await JvcProjector.open_serial("COM3")`.
The CLI and Python packages include serial support. Serial settings are fixed to
JVC's documented 19200/8N1/no-flow-control contract.

```sh
# Select your actual endpoint; these commands are examples, not automatic probes.
display-control jvc --address projector.local:20554 commands
display-control jvc --address projector.local:20554 get picture_mode
display-control jvc --address projector.local:20554 set picture_mode cinema
display-control jvc --address projector.local:20554 set-number contrast 10
display-control jvc --serial COM3 info
display-control serial-ports
display-control discover --local-address 192.168.1.10 --seconds 3
```

Python exports `serial_ports()` and
`await discover_jvc("192.168.1.10", seconds=3)`. Rust exports
`jvc::serial::serial_ports()` and
`jvc::discovery::discover(local_ipv4, window).await?`. Select a local interface
address for discovery. Enable Control4 on equipment requiring that setting.
The report contains candidates and rejected-packet diagnostics; advertisements
do not prove control support. The SDDP source port is not the TCP control port.

Calibration APIs are `query_gamma`/`set_gamma` and
`query_alignment`/`set_alignment`. CLI commands are `gamma-get`, `gamma-set`,
`alignment-get`, and `alignment-set`; setters read JSON arrays from a file.
See [calibration semantics](docs/jvc-controls.md#calibration-transfers) before
writing: these operations affect calibration storage and do not select a gamma
bank or create reserved alignment bytes for the caller.

## Validate a contribution

```sh
cargo fmt --all --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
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

`display-control-core`, `display-control`, and `display-control-cli` are published
from `https://github.com/voidvideo/display-control`. `display-control-python`
remains unpublished on crates.io (built with `maturin`). Upstream dependencies
retain their own licenses. See COPYING.LESSER and COPYING for this project's
license.
