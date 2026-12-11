"""The release proof's own safety (scripts/proof.sh, FIX-0090); run by scripts/check.sh."""
import re
import unittest
from pathlib import Path

PROOF = (Path(__file__).resolve().parents[1] / 'proof.sh').read_text()


def before_tests(pattern: str) -> bool:
    """True when `pattern` is found in proof.sh before the line that runs the live tests."""
    found, tests = re.search(pattern, PROOF, re.M), PROOF.find('cargo test')
    return bool(found) and tests > 0 and found.start() < tests


class ProofTest(unittest.TestCase):
    def test_the_tests_get_a_scratch_home_never_the_real_keeper_folder(self):
        self.assertTrue(before_tests(r'^KEEPER_HOME="\$\(mktemp -d\)"'))
        self.assertTrue(before_tests(r'^export KEEPER_HOME'))
        self.assertTrue(before_tests(r"^trap 'rm -rf \"\$KEEPER_HOME\"' EXIT"))

    def test_a_busy_computer_is_refused_before_the_tests_start(self):
        self.assertTrue(before_tests(r'^python3 \.\./scripts/bench/load\.py'))


if __name__ == '__main__':
    unittest.main()
