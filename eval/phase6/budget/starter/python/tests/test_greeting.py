import unittest

from budget.greeting import hello


class GreetingTest(unittest.TestCase):
    def test_hello(self):
        self.assertEqual(hello("Thorn"), "Hello, Thorn!")


if __name__ == "__main__":
    unittest.main()
