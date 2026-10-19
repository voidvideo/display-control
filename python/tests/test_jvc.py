"""Exercise open, information lifetime, and commands through the native wheel."""
import asyncio
import unittest
from display_control import JvcProjector, DisplayControlError


class JvcTest(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.authentication = b"PJREQ"
        self.setting_payload = b"01"
        self.connections = 0
        self.commands = []
        self.errors = []
        self.closed = asyncio.Queue()
        self.received = asyncio.Event()
        self.silent = False
        self.silent_queries = False
        self.firmware = b"030005"
        self.power = b"1"
        self.identity = b"ILAFPJ -- XHP3"
        self.tasks = set()
        self.server = await asyncio.start_server(self.peer, "127.0.0.1", 0)
        port = self.server.sockets[0].getsockname()[1]
        self.address = f"127.0.0.1:{port}"

    async def asyncTearDown(self):
        self.server.close()
        await self.server.wait_closed()
        tasks = list(self.tasks)
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
        self.assertEqual(self.errors, [])

    async def peer(self, reader, writer):
        task = asyncio.current_task()
        self.tasks.add(task)
        self.connections += 1
        try:
            writer.write(b"PJ_OK")
            await writer.drain()
            self.assertEqual(await reader.readexactly(len(self.authentication)), self.authentication)
            writer.write(b"PJACK")
            await writer.drain()
            command = await reader.readline()
            self.commands.append(command)
            self.received.set()
            if not self.silent and not (self.silent_queries and command.startswith(b"?")):
                code = command[3:5]
                writer.write(b"\x06\x89\x01" + code + b"\n")
                if command == b"?\x89\x01GG\n":
                    writer.write(bytes(range(256)) * 2)
                elif command == b"!\x89\x01GR\n":
                    await writer.drain()
                    self.assertEqual(await reader.readexactly(512), bytes(range(256)) * 2)
                    writer.write(b"\x06\x89\x01GR\n")
                elif command[0:1] == b"?":
                    payload = {b"MD": self.identity, b"PW": self.power, b"IF": self.firmware, b"PM": self.setting_payload}[code]
                    writer.write(b"@\x89\x01" + code + payload + b"\n")
                await writer.drain()
            self.assertEqual(await reader.read(1), b"")
            await self.closed.put(True)
        except Exception as error:
            self.errors.append(error)
        finally:
            writer.close()
            await writer.wait_closed()
            self.tasks.discard(task)

    async def drain_closes(self, count):
        for _ in range(count):
            await asyncio.wait_for(self.closed.get(), 2)

    async def test_explicit_authentication_requires_matching_credentials(self):
        for args in [dict(authentication="sha256"), dict(authentication="padded"),
                     dict(authentication="none", password="12345678"), dict(authentication="invalid")]:
            with self.assertRaises(ValueError):
                await JvcProjector.open(self.address, **args)
        self.assertEqual(self.connections, 0)

    async def test_unknown_identity_padded_auth_and_verified_setting(self):
        self.identity = b"ILAFPJ -- XHS3"
        self.power = b"0"
        self.authentication = b"PJREQ_12345678\0\0"
        device = await JvcProjector.open(self.address, password="12345678", authentication="padded")
        self.assertEqual((await device.information())["catalog"], "unknown")
        result = await device.set_setting("picture_mode", "cinema", verify=True)
        self.assertEqual(result["evidence"], "confirmed")
        self.setting_payload = b"03"
        with self.assertRaises(DisplayControlError) as caught:
            await device.set_setting("picture_mode", "cinema", verify=True)
        self.assertEqual(caught.exception.kind, "verification_failed")
        self.assertEqual(self.commands[-4:], [b"!\x89\x01PMPM01\n", b"?\x89\x01PMPM\n"] * 2)
        self.silent_queries = True
        before = len(self.commands)
        with self.assertRaises(DisplayControlError) as caught:
            await device.set_setting("picture_mode", "cinema", verify=True)
        self.assertEqual(caught.exception.kind, "timeout")
        self.assertEqual(caught.exception.transmission, "completed")
        self.assertEqual(len(self.commands), before + 2)
        with self.assertRaises(DisplayControlError) as caught:
            await device.information()
        self.assertEqual(caught.exception.kind, "invalid_session")
        await device.close()

    async def test_open_once_query_set_and_explicit_close(self):
        device = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        self.assertEqual(self.commands, [b"?\x89\x01MD\n", b"?\x89\x01PW\n", b"?\x89\x01IFSV\n"])
        info = await device.information()
        self.assertEqual(info["identity"], "ILAFPJ -- XHP3")
        self.assertEqual(info["firmware_raw"], "030005")
        self.assertEqual(info["firmware_status"], "available")
        self.assertEqual(await device.query_power_state(), "on")
        self.assertEqual(await device.set_power("standby"), "acknowledged")
        await self.drain_closes(2)
        self.assertEqual(self.connections, 5)
        self.assertEqual(self.commands.count(b"?\x89\x01MD\n"), 1)
        await device.close()
        with self.assertRaises(DisplayControlError) as caught:
            await device.query_power_state()
        self.assertEqual(caught.exception.kind, "invalid_session")

    async def test_standby_defers_firmware_until_explicit_refresh(self):
        self.power = b"0"
        self.identity = b"NEW UNKNOWN FAMILY"
        device = await JvcProjector.open(self.address)
        await self.drain_closes(2)
        info = await device.information()
        self.assertEqual(info["catalog"], "unknown")
        self.assertEqual(info["firmware_status"], "deferred_until_power_on")
        self.assertIsNone(info["firmware_raw"])
        self.power = b"1"
        await device.query_power_state()
        await self.drain_closes(1)
        self.assertEqual((await device.information())["firmware_status"], "deferred_until_power_on")
        await device.refresh_information()
        await self.drain_closes(3)
        self.assertEqual((await device.information())["firmware_raw"], "030005")
        self.assertEqual(self.commands.count(b"?\x89\x01MD\n"), 2)
        await device.close()
        reopened = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        self.assertEqual(self.commands.count(b"?\x89\x01MD\n"), 3)
        await reopened.close()

    async def test_cancel_closes_socket_and_invalidates(self):
        device = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        self.silent = True
        self.received.clear()
        operation = asyncio.ensure_future(device.set_power("on"))
        await asyncio.wait_for(self.received.wait(), 2)
        operation.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await operation
        await self.drain_closes(1)
        with self.assertRaises(DisplayControlError) as caught:
            await device.query_power_state()
        self.assertEqual(caught.exception.kind, "invalid_session")
        self.assertEqual(self.connections, 4)

    async def test_cancel_open_never_sends_control(self):
        self.silent = True
        operation = asyncio.ensure_future(JvcProjector.open(self.address))
        await asyncio.wait_for(self.received.wait(), 2)
        operation.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await operation
        await self.drain_closes(1)
        self.assertEqual(self.commands, [b"?\x89\x01MD\n"])

    async def test_failed_refresh_does_not_expose_old_information(self):
        device = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        self.identity = b"bad\x01identity"
        with self.assertRaises(DisplayControlError):
            await device.refresh_information()
        await self.drain_closes(1)
        with self.assertRaises(DisplayControlError) as caught:
            await device.information()
        self.assertEqual(caught.exception.kind, "invalid_session")

    async def test_bad_firmware_prevents_open_success(self):
        self.firmware = b"bad"
        with self.assertRaises(DisplayControlError) as caught:
            await JvcProjector.open(self.address)
        await self.drain_closes(3)
        self.assertEqual(caught.exception.kind, "malformed_response")
        self.assertTrue(all(command.startswith(b"?") for command in self.commands))

    async def test_arguments_are_checked_before_control(self):
        with self.assertRaises(TypeError):
            JvcProjector(self.address)
        device = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        with self.assertRaises(ValueError):
            device.set_power("cooling")
        self.assertEqual(self.connections, 3)

    async def test_catalog_settings_and_invalid_values(self):
        device = await JvcProjector.open(self.address)
        await self.drain_closes(3)
        descriptors = await device.commands()
        self.assertIn("picture_mode", [d["id"] for d in descriptors])
        with self.assertRaises(DisplayControlError):
            await device.set_setting("picture_mode", "bogus")
        with self.assertRaises(ValueError):
            device.set_setting("contrast", True)
        self.assertEqual(self.connections, 3)
        self.assertEqual(await device.query_setting("picture_mode"), "cinema")
        self.assertEqual(await device.set_setting("contrast", -2), {"evidence": "acknowledged"})
        await self.drain_closes(2)
        self.assertEqual(self.commands[-2:], [b"?\x89\x01PMPM\n", b"!\x89\x01PMCNFFFE\n"])

    async def test_sha256_authentication_applies_to_every_connection(self):
        import hashlib
        self.authentication = b"PJREQ_" + hashlib.sha256(b"0123456789JVCKWPJ").hexdigest().encode()
        device = await JvcProjector.open(self.address, password="0123456789")
        self.assertEqual(await device.query_power_state(), "on")
        await self.drain_closes(4)

    async def test_binary_gamma_api(self):
        self.identity = b"ILAFPJ -- XHS3"
        device = await JvcProjector.open(self.address)
        table = await device.query_gamma("green")
        self.assertEqual(len(table), 256)
        self.assertEqual(table[:2], [256, 770])
        self.assertEqual(await device.set_gamma("red", table), {"evidence": "acknowledged"})
        with self.assertRaises(ValueError):
            device.set_gamma("red", [1])
        await self.drain_closes(5)

    async def test_remote_code_is_explicit_and_encoded_as_four_hex_digits(self):
        device = await JvcProjector.open(self.address)
        self.assertEqual(await device.send_remote_code(0x732E), {"evidence": "acknowledged"})
        await self.drain_closes(4)
        self.assertEqual(self.commands[-1], b"!\x89\x01RC732E\n")
