# First JVC backend

Status: JVC D-ILA backend implemented from the external-control
protocol documentation. Simulated-peer validation and read-only hardware
identity/standby checks passed; powered-on validation remains outstanding. See the [README](../README.md) for usage and the
[JVC revision research](jvc-versioning.md) for document versions, identity
queries, authentication differences, and command compatibility.

## Protocol scope and test hardware

The backend follows JVC's external-control protocol, shared across projector
generations. There is no model allowlist or model argument in the API. Protocol
generations and documented command capabilities define compatibility; the
projector available for testing does not define the specification.

The implemented authentication exchange is `PJ_OK` / `PJREQ` / `PJACK`.
Explicit padded-password and SHA-256 authentication are implemented. Future protocol
differences should be represented by their documented behavior, not by naming
one available test device as the backend profile.

**DLA-X790R / DLA-RS540 is the available test-hardware context only.** Read-only standby results are recorded in the
[coverage reference](jvc-controls.md#standby-hardware-evidence); firmware remains deferred. Its manuals provide
additional evidence for the shared protocol.

## Protocol evidence

The linked manuals document receiving `PJ_OK`, sending `PJREQ`, and
receiving `PJACK`, with the authentication exchange completed within five
seconds after the greeting. They also identify `PJ_NG` and `PJNAK` as rejection
conditions. The RS540 printed manual, p.69, identifies TCP port 20554 and serial
settings of 19200 baud, eight data bits, no parity, and one stop bit.

The remote-control guide documents per-command connection establishment.
Physical testing checks the implementation against the available hardware;
that test does not define the protocol scope.

The RS540 manual's serial communication examples provide initial codec fixtures:

| Exchange | Hex bytes |
| --- | --- |
| Query power | `3F 89 01 50 57 0A` |
| Power acknowledgment | `06 89 01 50 57 0A` |
| Reported on state | `40 89 01 50 57 31 0A` |
| Request on | `21 89 01 50 57 31 0A` |
| Request standby | `21 89 01 50 57 30 0A` |

Read both acknowledgment and response for a query. An acknowledgment of a setter
is not proof of warm-up completion. The loopback reference-client checks below confirm that both inspected Python
clients send these frames over TCP. The reserved power value is discussed below;
no real device trace has been captured.

JVC's X790R product page also advertises Control4 SDDP. This is a discovery
research lead, not an implemented discovery method or evidence of DDC/CI.

## Full vendor command specification

JVC publishes a [47-page External Control Command Communication Specification,
version 1.0, 11 December 2015](https://support.jvc.com/consumer/support/documents/2015model_JVC_External_Control_Command_spec_v1_0.pdf).
It describes the 2015 protocol generation, with command tables and applicability
information across product families. Use the documented protocol and capability
differences when extending the command catalog. The catalog is not bounded by
which projector is available for testing.

Useful sections (printed page numbers):

- pp. 4–8: serial communication, framing and acknowledgment behavior.
- pp. 11–12: power commands and state table.
- pp. 25–29: adjustment commands and model applicability.
- pp. 30–39: parameter encodings, including picture modes and color profiles.
- pp. 40–42: worked adjustment/query exchanges.

This provides enough primary-source structure to start the codec. In particular,
the power table labels ASCII `3` as reserved, whereas one Python client calls it
warming. Do not reinterpret a reserved value as warming without protocol evidence.

The [X790R Function settings](https://manual3.jvckenwood.com/projector/mobile/dla/b5a-2360-02en/BONDSYgtmwtkld.php)
also document two setup requirements: ECO Mode must be Off for LAN/serial
control in standby, and Control4 must be On for SDDP detection.

## Connection contract and Arve reference

The [JVC Remote Control Guide, p.22](https://support.jvc.com/consumer/support/documents/DILAremoteControlGuide.pdf)
explicitly describes a fresh connection establishment for each command. It also
requires sending the command within five seconds of `PJACK`, and describes
projector closure five seconds after the exchange. This older guide provides
vendor support for the per-exchange approach; the linked manuals confirm the
five-second authentication deadline but does not repeat every lifecycle detail.

The implemented transaction is: TCP connect (the OS performs the three-way
handshake), receive `PJ_OK`, send `PJREQ`, receive `PJACK`, send command, consume
the complete ACK and any query response, then close. Authentication has one
shared deadline, not a fresh five-second allowance for each read/write. Rejection
or expiry closes the socket and returns an explicit error. A caller-initiated
subsequent attempt establishes a new TCP connection; no automatic command replay.

[Arve's jvcprojectortools](https://github.com/arvehj/jvcprojectortools/tree/2361e5e569ec7a75407b42fff2934fa69de21fd1)
is an additional source reference, inspected at commit
`2361e5e569ec7a75407b42fff2934fa69de21fd1`. Its README targets 2015 models.
The repository separates network authentication (`jvc_network.py`), command
framing/ACK handling (`jvc_protocol.py`), and typed command values
(`jvc_command.py`). It also implements binary gamma transfer, useful for later
catalog research rather than expanding the first power-control implementation.

Arve's implementation holds a context-managed connection across commands and
closes it on context exit. Its protocol layer can reconnect and retry once when
the connection closes. That retry behavior is not our approved contract and is
not being adopted. Arve was source-inspected, not run against hardware or the
loopback harness. No Arve source has been copied into this repository.

## Reproduced Python behavior

The [reference validation script](../tools/validate_jvc_references.py) imports
pinned upstream protocol modules unchanged and runs them against a localhost
TCP peer. It bypasses package initializers that require installed distribution
metadata. The peer supplies five power responses (`0`–`4`) and acknowledges one
set-on request. No real projector is contacted or powered on.

| Client | Observed connection lifecycle | Labels for power values 0–4 |
| --- | --- | --- |
| bezmi/jvc_projector | Six commands, six connections, six client closes | standby, lamp_on, cooling, reserved, emergency |
| iloveicedgreentea/pyjvcprojector | Six commands on one connection, then client close after the normal idle period | standby, on, cooling, warming, error |

Both completed `PJ_OK` → `PJREQ` → `PJACK`, emitted the expected power frames,
and consumed the simulated ACK/query responses. bezmi retains its default
600 ms command spacing; pyjvc's source defines a two-second idle disconnect.
These are reference implementation policies, not universal vendor requirements.
The implemented per-exchange Rust connection lifecycle follows the bezmi approach.

Recorded output: [reference validation JSON](evidence/jvc-reference-validation.json).
Reproduce with Python 3.10+ and `aiodns` installed, using clean checkouts at the
revisions recorded in that JSON (the script checks both revisions):

```sh
python tools/validate_jvc_references.py --bezmi /path/to/jvc_projector --pyjvc /path/to/pyjvcprojector
```

This checks normal client exchanges and closure. It does not validate physical
projector behavior, fragmented replies, error handling, or every catalog entry.
The Rust transaction tests separately exercise framing and failure paths.

## Evidence and remaining hardware checks

| Question | Evidence / remaining work |
| --- | --- |
| Hardware | DLA-X790R / DLA-RS540 identified by user; standby identity XHS3 acquired; firmware still deferred. |
| Connection lifecycle | The vendor guide documents lifecycle and timing; standby test reproduced immediate reconnect refusal and verified 750 ms spacing after closure. |
| Authentication | The linked manuals document PJ_OK / PJREQ / PJACK. Reject PJ_NG / PJNAK explicitly; no automatic alternate handshake or retry. |
| Power | Start with query and explicit on/standby targets. Preserve transitional states and unknown-value errors. |
| Reply framing | Separate command acknowledgment from query response; handle fragmented TCP reads and retain exact evidence. |
| Cleanup | Per-exchange socket release, error/cancellation invalidation, no retained idle socket and no automatic replay. |
| Timing | Use documented protocol timing and record observed hardware behavior. Do not copy an upstream sleep as a universal requirement. |

## Implementation status

1. Implemented a runtime-independent power codec, with explicit unknown-value
   errors, and a Tokio per-exchange TCP backend.
2. Simulator tests cover fragmented reads, truncated replies, malformed ACKs and
   responses, authentication rejection/deadline, response timeout, cancellation,
   explicit closure, and repeated commands using fresh connections.
3. Rust, CLI and Python expose the same implementation. Installed-wheel tests
   confirm Python cancellation releases the socket and invalidates the handle.
4. Physical standby power queries and sequential connections passed with the
   [documented spacing](jvc-controls.md#standby-hardware-evidence). Firmware and
   power changes still require an intentional powered-on hardware test.
5. `open()` now acquires identity, power, and available firmware before returning
   a ready handle; explicit refresh repeats acquisition. Catalog mappings resolve
   the documented power-on sequence value.
6. Input, picture settings, installation controls, additional generation catalogs,
   serial, SDDP discovery and binary calibration transfers are now implemented.
   See [current coverage](jvc-controls.md) for exact operations and remaining gaps.

The command set is not limited permanently to these first exchanges. Lens,
installation, processing, and other supported controls remain in the broader
library scope.

## References

- [X790R-family TCP authentication](https://manual3.jvckenwood.com/projector/mobile/dla/b5a-2360-02en/BONDSYdlfsatwy.php).
- [RS540-family TCP authentication](https://manual3.jvckenwood.com/projector/mobile/dla/b5a-2360-0Cen/BONDSYdlfsatwy.php).
- [RS540-family serial communication examples](https://manual3.jvckenwood.com/projector/mobile/dla/b5a-2360-0Cen/BONDSYvvzrrvmn.php).
- [RS440/540/640 printed manual](https://pro.jvc.com/pro/attributes/dila/manual/dla-rs440_540_640_manual.pdf), p.69.
- [X790R product specifications, including SDDP](https://www.jvc.com/usa/projectors/procision/dla-x790r/).
- [Official legacy JVC guide, v1.4](https://support.jvc.com/consumer/support/documents/DILAremoteControlGuide.pdf).
- [Inspected pyjvcprojector device implementation](https://github.com/iloveicedgreentea/pyjvcprojector/blob/a484707413a5f240c725d3cd5e9ed2772594075d/jvcprojector/device.py).
- [Its command catalog](https://github.com/iloveicedgreentea/pyjvcprojector/blob/a484707413a5f240c725d3cd5e9ed2772594075d/jvcprojector/const.py).

References inform protocol investigation; no third-party implementation has been
copied into this scaffold.

- [Pinned bezmi protocol implementation](https://github.com/bezmi/jvc_projector/blob/c2baa0923c14a5126ee790b1784a262359ff519b/src/jvc_projector_remote/jvcprojector.py).
