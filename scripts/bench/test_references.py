"""Every workflow and script the release scripts and docs name exists (loop node N10); run by
scripts/check.sh. release.sh told the person releasing to watch a GitHub build (release.yml)
that had been deleted, so a release could look stuck on a build that would never start."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
#: Where the release path is described or run.
READERS = ['scripts', 'docs', '.github', 'ARCHITECTURE.md', 'README.md']
#: A path to a workflow or to one of Keeper's scripts, as written in those files.
NAMED = re.compile(r'(?<![\w./-])((?:\.github/workflows/[\w.-]+\.ya?ml)|(?:scripts/[\w/.-]+\.(?:sh|py)))')
#: Plans and proposals describe what may come; only the release path is held to the disk.
SKIP = ('docs/plans/', 'docs/proposals/')


def readers():
    for name in READERS:
        path = ROOT / name
        files = [path] if path.is_file() else [p for p in path.rglob('*') if p.is_file()] if path.is_dir() else []
        for file in files:
            rel = file.relative_to(ROOT).as_posix()
            if file.suffix in ('.sh', '.py', '.md', '.yml', '.yaml') and not rel.startswith(SKIP):
                yield rel, file.read_text(errors='replace')


def missing():
    """[(file that names it, the path it names)] for every named path that is not on disk."""
    return sorted({(rel, named) for rel, text in readers() for named in NAMED.findall(text) if not (ROOT / named).exists()})


class ReferencesTest(unittest.TestCase):
    def test_every_named_workflow_and_script_exists(self):
        self.assertEqual(missing(), [], 'named in a release script or doc but not on disk')

    def test_the_reader_finds_paths_and_ignores_lookalikes(self):
        self.assertEqual(NAMED.findall('run scripts/release-mac.sh then .github/workflows/check.yml'), ['scripts/release-mac.sh', '.github/workflows/check.yml'])
        self.assertEqual(NAMED.findall('../scripts/bench/load.py and my-scripts/x.sh'), [])
        self.assertTrue(any(rel == 'scripts/release.sh' for rel, _ in readers()), 'the release script itself is read')


if __name__ == '__main__':
    unittest.main()
