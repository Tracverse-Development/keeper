"""README.md and scripts/release.sh never promise a build that does not happen (loop node N12);
run by scripts/check.sh. The README said CI builds, signs and publishes every platform and offered
Windows and Linux downloads; nothing is built on GitHub and only Mac builds are released."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
READ = ['README.md', 'scripts/release.sh']
#: A sentence that says CI or GitHub builds, signs or publishes, or offers a Windows/Linux file.
FORBIDDEN = [
    re.compile(r'\bCI\b[^.]{0,40}\b(builds?|signs?|publish)', re.I),
    re.compile(r'GitHub (Actions|runners?)?[^.]{0,20}\b(builds?|publish)', re.I),
    re.compile(r'\.(exe|msi|AppImage|deb)\b'),
]
#: The same sentence may say so when it says it does not happen yet.
ALLOWED = re.compile(r'not (built|published) yet|nothing (is )?built on GitHub|nothing builds on GitHub', re.I)


def sentences(text):
    return [s.strip() for s in re.split(r'(?<=[.!?])\s+|\n\s*\n', text) if s.strip()]


def false_claims(text):
    return [s for s in sentences(text) if any(f.search(s) for f in FORBIDDEN) and not ALLOWED.search(s)]


class ReleaseClaimsTest(unittest.TestCase):
    def test_readme_and_release_script_promise_only_real_builds(self):
        for name in READ:
            with self.subTest(file=name):
                self.assertEqual(false_claims((ROOT / name).read_text()), [])

    def test_the_old_claims_are_caught_and_the_true_ones_pass(self):
        old = ('Releases (maintainers): `bash scripts/release.sh` tags the version and CI builds, signs and publishes every platform. '
               'On Windows run the `-setup.exe` (or the `.msi`); on Linux use the `.AppImage` or install the `.deb`.')
        self.assertEqual(len(false_claims(old)), 2)
        self.assertEqual(false_claims('Windows and Linux builds are not built yet. Nothing is built on GitHub. CI runs the checks on Linux.'), [])

    def test_both_files_are_read(self):
        for name in READ:
            self.assertGreater(len(sentences((ROOT / name).read_text())), 5, name)


if __name__ == '__main__':
    unittest.main()
