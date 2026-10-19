"""Exercise pinned upstream clients against a loopback peer, never real hardware.

Run with Python 3.10+ and aiodns installed, supplying the two source checkouts.
Package initializers are bypassed to avoid installed-distribution metadata;
command, device, and connection modules are imported unchanged.
"""
import argparse
import asyncio
import importlib
import json
from pathlib import Path
import subprocess
import sys
import types

PINS = {
    "bezmi": "c2baa0923c14a5126ee790b1784a262359ff519b",
    "pyjvc": "a484707413a5f240c725d3cd5e9ed2772594075d",
}
QUERY = bytes.fromhex("3f890150570a")
SET_ON = bytes.fromhex("2189015057310a")
ACK = bytes.fromhex("06890150570a")
REPLY = bytes.fromhex("4089015057")


def load_package(name, directory):
    package = types.ModuleType(name)
    package.__path__ = [str(directory)]
    sys.modules[name] = package


class Peer:
    def __init__(self):
        self.connections = 0
        self.closed = 0
        self.commands = []
        self.errors = []
        self.closed_event = asyncio.Event()
        self.query_index = 0

    async def handle(self, reader, writer):
        self.connections += 1
        connection = self.connections
        try:
            writer.write(b"PJ_OK")
            await writer.drain()
            request = await reader.readexactly(5)
            if request != b"PJREQ":
                raise AssertionError(f"unexpected authentication: {request!r}")
            writer.write(b"PJACK")
            await writer.drain()
            while True:
                command = await reader.readline()
                if not command:
                    self.closed += 1
                    self.closed_event.set()
                    break
                self.commands.append({"connection": connection, "hex": command.hex()})
                if command == QUERY:
                    if self.query_index >= 5:
                        raise AssertionError("unexpected extra power query")
                    value = str(self.query_index).encode()
                    self.query_index += 1
                    writer.write(ACK + REPLY + value + b"\n")
                elif command == SET_ON:
                    writer.write(ACK)
                else:
                    raise AssertionError(f"unexpected command: {command.hex()}")
                await writer.drain()
        except Exception as error:
            self.errors.append(repr(error))
        finally:
            writer.close()
            await writer.wait_closed()

    async def wait_closed(self, expected):
        while self.closed < expected:
            self.closed_event.clear()
            await asyncio.wait_for(self.closed_event.wait(), 5)
        if self.errors:
            raise AssertionError(self.errors)


async def validate_bezmi():
    module = importlib.import_module("jvc_projector_remote.jvcprojector")
    peer = Peer()
    server = await asyncio.start_server(peer.handle, "127.0.0.1", 0)
    async with server:
        port = server.sockets[0].getsockname()[1]
        # Preserve the upstream 600 ms default spacing.
        client = module.JVCProjector("127.0.0.1", port=port)
        values = []
        for index in range(5):
            values.append(await asyncio.to_thread(client.power_state))
            await peer.wait_closed(index + 1)
        await asyncio.to_thread(client.power_on)
        await peer.wait_closed(6)
        assert values == ["standby", "lamp_on", "cooling", "reserved", "emergency"]
        assert peer.connections == 6
        assert [item["hex"] for item in peer.commands] == [QUERY.hex()] * 5 + [SET_ON.hex()]
        return {"power_values_0_to_4": values, "connections": peer.connections,
                "client_eof_count": peer.closed, "commands": peer.commands}


async def validate_pyjvc():
    module = importlib.import_module("jvcprojector.device")
    command = importlib.import_module("jvcprojector.command")
    peer = Peer()
    server = await asyncio.start_server(peer.handle, "127.0.0.1", 0)
    async with server:
        port = server.sockets[0].getsockname()[1]
        client = module.JvcDevice("127.0.0.1", port, 2)
        values = []
        try:
            for _ in range(5):
                query = command.JvcCommand("PW", is_ref=True)
                await client.send([query])
                assert query.ack
                values.append(query.response)
            target = command.JvcCommand("PW1")
            await client.send([target])
            assert target.ack
            # Observe upstream's normal idle disconnect, without calling disconnect.
            await peer.wait_closed(1)
            assert values == ["standby", "on", "cooling", "warming", "error"]
            assert peer.connections == 1
            assert [item["hex"] for item in peer.commands] == [QUERY.hex()] * 5 + [SET_ON.hex()]
            return {"power_values_0_to_4": values, "connections": peer.connections,
                    "client_eof_count": peer.closed, "idle_disconnect_seconds_in_source": module.KEEPALIVE_TTL,
                    "commands": peer.commands}
        finally:
            await client.disconnect()


async def main(args):
    roots = {"bezmi": args.bezmi, "pyjvc": args.pyjvc}
    for name, path in roots.items():
        actual = subprocess.check_output(["git", "-C", str(path), "rev-parse", "HEAD"], text=True).strip()
        if actual != PINS[name]:
            raise SystemExit(f"{name}: expected {PINS[name]}, found {actual}")
        dirty = subprocess.check_output(["git", "-C", str(path), "diff", "HEAD", "--"], text=True)
        if dirty:
            raise SystemExit(f"{name}: tracked source changes present")
    load_package("jvc_projector_remote", args.bezmi / "src/jvc_projector_remote")
    load_package("jvcprojector", args.pyjvc / "jvcprojector")
    results = {"validation": "loopback reference-client behavior; not hardware validation", "revisions": PINS}
    results["bezmi"] = await validate_bezmi()
    results["pyjvc"] = await validate_pyjvc()
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bezmi", type=Path, required=True)
    parser.add_argument("--pyjvc", type=Path, required=True)
    asyncio.run(main(parser.parse_args()))
