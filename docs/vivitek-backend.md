# Vivitek DH4665Z-BK backend

The `display_control::vivitek` backend controls a Vivitek DH4665Z-BK through
the projector's native TCP/Telnet interface. Use it when an application needs
picture controls that PJLink Class 1 does not expose.

<!-- Page brief:
Audience: Rust developers integrating a DH4665Z-BK.
Trigger: They need to connect, select a documented control, or understand Custom Light.
Goal: Let a developer use the backend without assuming unsupported protocol behavior.
Outcome: The developer can connect, issue supported commands, and identify hardware validation gaps.
Content type: Reference with one minimal usage task.
Scope: Transport, lifecycle, controls, Custom Light, and validation.
Exclusions: PJLink implementation, projector calibration, and undocumented web endpoints.
Evidence: Vivitek D4000 manual, Rust API, codec tests, and loopback transport tests.
-->

## Connect and issue commands

Enable the `tcp` feature and include TCP port 23 in the endpoint:

```rust
use display_control::{
    vivitek::{DisplayMode, LightMode, VivitekProjector},
    DisplayBackend,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut projector = VivitekProjector::open("192.168.1.21:23").await?;

    println!("{:?}", projector.information()?);
    println!("{:?}", projector.query_power_state().await?);

    projector.set_display_mode(DisplayMode::Srgb).await?;
    projector.set_light_mode(LightMode::Custom).await?;
    projector.close().await?;
    Ok(())
}
```

`open` reads the firmware version before it returns a ready handle. Each later
operation uses a new TCP connection. The backend does not retry commands. A
failed or cancelled operation invalidates the handle.

Set the projector's **Low Power Mode** to **On By LAN** if the application must
connect while the projector is in standby.

## Supported controls

The backend implements the commands documented for the Vivitek D4000 laser
series:

- Power target and reported system status
- Firmware version
- Brightness and contrast
- Color temperature and gamma
- Display mode
- Active input and input selection
- Light mode

The public enums preserve the vendor's documented values. Unknown response
values return `Error::UnknownProtocolValue`. The vendor's `Reset` system status
is available through `query_system_status`; it is not reported as another
`PowerState`.

The native protocol addresses projectors with IDs from 00 through 98. The
constructor defaults to 00. Use `open_with_id` for another configured ID. ID 99
is a broadcast address and cannot create a device handle.

## Custom Light controls laser output

Custom Light is a manually selected light-source output level. It is not the
image-menu Brightness control. The projector's OSD allows a Custom Light value
from 25 through 100 and describes it as a way to match the brightness of
multiple projectors.

The documented native command set can select `LightMode::Custom`, but it does
not include a command that changes the Custom Light level. The backend
therefore uses the level already stored in the projector. Set that level
through the OSD before remote selection.

The native command set also does not document a Brilliant Color command. The
backend does not automate the OSD or use undocumented HTTP endpoints for that
setting.

## Protocol and validation limits

The implementation follows the ASCII command column in the vendor manual. The
manual names the light-mode command `0319`; its hexadecimal column incorrectly
shows bytes for `0318`. Tests assert the documented ASCII frame
`V00S03195\r` for selecting Custom Light on projector ID 00.

Loopback tests cover fragmented responses, Telnet option negotiation, command
echoes, device rejection, invalid values, session invalidation, and exact
command frames.

A physical DH4665Z-BK on firmware `LX186-L95VV-P01` was identified through
PJLink as a Vivitek `DH4661Z` 1080p platform. Native port-23 reads confirmed
system status and light mode. This firmware returns its version as bare ASCII
instead of the manual's documented `P<value>` form, so the firmware decoder
accepts both forms. It rejected the documented image-control reads during the
validation session; those controls remain implemented from the vendor table
but are not yet hardware-confirmed. Validation must still establish whether
that rejection depends on the active source or display state, and whether all
firmware versions close port-23 connections cleanly after each command.

Vendor reference: [Vivitek D4000 Laser user manual](https://production.vivitek-api.hws7.nl/files/download/784/Vivitek%20User%20Manual%20D4000%20Laser%20English.pdf).
