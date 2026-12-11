"""The release gate's load check (scripts/bench/load.py, G18.2); run by scripts/check.sh."""
import unittest

from load import judge, note


class LoadTest(unittest.TestCase):
    def test_refuses_above_twice_the_cores(self):
        ok, why = judge(21.0, 10, False)
        self.assertFalse(ok)
        self.assertIn('load average 21.0 is over 20', why)
        self.assertIn('KEEPER_ALLOW_LOAD=1', why)

    def test_runs_at_the_limit_and_below(self):
        self.assertEqual(judge(20.0, 10, False), (True, ''))
        self.assertEqual(judge(0.5, 10, False), (True, ''))

    def test_runs_anyway_when_asked(self):
        self.assertEqual(judge(68.0, 10, True), (True, ''))

    def test_a_timeout_says_how_busy_the_computer_was(self):
        self.assertEqual(note(53.24, 10), ' (load average now 53.2, 10 cores)')


if __name__ == '__main__':
    unittest.main()
