import unittest
import display_control

class CatalogTest(unittest.TestCase):
    def test_implemented_backends_are_listed(self):
        self.assertEqual(
            display_control.backend_catalog(),
            [
                ("jvc", "JVC D-ILA", "implemented"),
                ("vivitek-dh4665z-bk", "Vivitek DH4665Z-BK", "implemented"),
            ],
        )

    def test_version(self):
        self.assertTrue(display_control.__version__.startswith("0.1.0"))

if __name__ == "__main__":
    unittest.main()
