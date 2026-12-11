"""The release gate's load check (scripts/bench/load.py, G18.2); run by scripts/check.sh."""
import unittest

from load import judge, note, wait_for_quiet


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



class FakeTime:
    """A clock that moves only when the check sleeps, so a 10-minute wait takes no time."""
    def __init__(self):
        self.now, self.slept = 0.0, []

    def sleep(self, s):
        self.slept.append(s)
        self.now += s


class WaitTest(unittest.TestCase):
    # FIX-0094: the gate waits for a computer calming down after the proof, never runs on a busy one.
    def test_still_refuses_when_the_load_stays_high(self):
        t = FakeTime()
        ok, why = wait_for_quiet(lambda: 49.1, 10, False, wait=600, step=15, sleep=t.sleep, clock=lambda: t.now)
        self.assertFalse(ok)
        self.assertIn('load average 49.1 is over 20', why)
        self.assertIn('waited 600 s', why)
        self.assertEqual(sum(t.slept), 600)

    def test_runs_once_the_load_falls_inside_the_wait(self):
        t = FakeTime()
        readings = iter([24.7, 22.0, 19.5])
        ok, why = wait_for_quiet(lambda: next(readings), 10, False, sleep=t.sleep, clock=lambda: t.now)
        self.assertEqual((ok, why), (True, ''))
        self.assertEqual(t.slept, [15, 15])

    def test_a_quiet_computer_or_run_anyway_does_not_wait(self):
        t = FakeTime()
        self.assertEqual(wait_for_quiet(lambda: 5.0, 10, False, sleep=t.sleep, clock=lambda: t.now), (True, ''))
        self.assertEqual(wait_for_quiet(lambda: 80.0, 10, True, sleep=t.sleep, clock=lambda: t.now), (True, ''))
        self.assertEqual(t.slept, [])


if __name__ == '__main__':
    unittest.main()
