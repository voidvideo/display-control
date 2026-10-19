"""Exercise the installed native wheel against a loopback TCP peer."""
import asyncio
import unittest
from display_control import JvcProjector, DisplayControlError


class JvcTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.connections = 0
        self.commands = []
        self.errors = []
        self.closed = asyncio.Queue()
        self.received = asyncio.Event()
        self.silent = False
        self.tasks = set()
        self.server = await asyncio.start_server(self.peer, "127.0.0.1", 0)
        port = self.server.sockets[0].getsockname()[1]
        self.device = JvcProjector(f"127.0.0.1:{port}")

    async def asyncTearDown(self):
        self.server.close()
        await self.server.wait_closed()
        for task in self.tasks:
            task.cancel()
        await asyncio.gather(*self.tasks, return_exceptions=True)
        self.assertEqual(self.errors, [])

    async def peer(self, reader, writer):
        task = asyncio.current_task()
        self.tasks.add(task)
        self.connections += 1
        try:
            writer.write(b"PJ_OK")
            await writer.drain()
            self.assertEqual(await reader.readexactly(5), b"PJREQ")
            writer.write(b"PJACK")
            await writer.drain()
            command = await reader.readline()
            self.commands.append(command)
            self.received.set()
            if not self.silent:
                writer.write(b"\x06\x89\x01PW\n")
                if command == b"?\x89\x01PW\n":
                    writer.write(b"@\x89\x01PW1\n")
                await writer.drain()
            self.assertEqual(await reader.read(1), b"")
            await self.closed.put(True)
        except Exception as error:
            self.errors.append(error)
        finally:
            writer.close()
            await writer.wait_closed()
            self.tasks.discard(task)

    async def test_query_set_and_explicit_close(self):
        self.assertEqual(await self.device.query_power_state(), "on")
        await asyncio.wait_for(self.closed.get(), 2)
        self.assertEqual(await self.device.set_power("standby"), "acknowledged")
        await asyncio.wait_for(self.closed.get(), 2)
        self.assertEqual(self.connections, 2)
        self.assertEqual(self.commands, [b"?\x89\x01PW\n", b"!\x89\x01PW0\n"])
        await self.device.close()
        with self.assertRaises(DisplayControlError) as caught:
            await self.device.query_power_state()
        self.assertEqual(caught.exception.kind, "invalid_session")

    async def test_cancel_closes_socket_and_invalidates(self):
        self.silent = True
        operation = asyncio.ensure_future(self.device.set_power("on"))
        await asyncio.wait_for(self.received.wait(), 2)
        operation.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await operation
        await asyncio.wait_for(self.closed.get(), 2)
        with self.assertRaises(DisplayControlError) as caught:
            await self.device.query_power_state()
        self.assertEqual(caught.exception.kind, "invalid_session")
        self.assertEqual(self.connections, 1)

    async def test_arguments_are_checked_before_io(self):
        with self.assertRaises(ValueError):
            self.device.set_power("cooling")
        with self.assertRaises(ValueError):
            JvcProjector("bad-address")
        self.assertEqual(self.connections, 0)
