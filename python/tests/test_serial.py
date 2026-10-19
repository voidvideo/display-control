"""Exercise actual native serial opens on a Unix pseudoterminal, without hardware."""
import asyncio
import os
import sys
import unittest
from display_control import JvcProjector

@unittest.skipIf(sys.platform == "win32", "Unix pseudoterminal test")
class SerialTest(unittest.IsolatedAsyncioTestCase):
    async def test_open_acquires_information_and_queries_without_tcp_handshake(self):
        import tty
        master, slave = os.openpty()
        tty.setraw(slave)
        path = os.ttyname(slave)
        def peer():
            commands = []
            for payload in [b"ILAFPJ -- XHP3", b"0", b"0"]:
                command = bytearray()
                while not command.endswith(b"\n"):
                    command.extend(os.read(master, 1))
                commands.append(bytes(command))
                code = command[3:5]
                os.write(master, b"\x06\x89\x01" + code + b"\n@\x89\x01" + code + payload + b"\n")
            return commands
        task = asyncio.create_task(asyncio.to_thread(peer))
        try:
            device = await JvcProjector.open_serial(path)
            self.assertEqual(await device.query_power_state(), "standby")
            await device.close()
            self.assertEqual(await asyncio.wait_for(task, 2), [b"?\x89\x01MD\n", b"?\x89\x01PW\n", b"?\x89\x01PW\n"])
        finally:
            os.close(master)
            os.close(slave)
