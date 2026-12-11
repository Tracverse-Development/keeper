"""Every workflow and script the release scripts and docs name exists (loop node N10); run by
scripts/check.sh. release.sh told the person releasing to watch a GitHub build (release.yml)
that had been deleted, so a release could look stuck on a build that would never start."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
#: Where the release path is described or run.
READERS = ['scripts', 'docs', '.github', 'ARCHITECTURE.md', 'README.md']
#: A workflow named anywhere, a URL included (".../actions/workflows/release.yml" was the bug).
WORKFLOW = re.compile(r'workflows/([\w.-]+\.ya?ml)')
#: One of Keeper's scripts, however it is reached ("bash scripts/x.sh", "./scripts/…",
#: "$root/scripts/…", "../scripts/…"), but not a lookalike folder such as "my-scripts/".
SCRIPT = re.compile(r'(?<![\w-])(scripts/[\w/.-]+\.(?:sh|py))')
#: Plans and proposals describe what may come; only the release path is held to the disk.
SKIP = ('docs/plans/', 'docs/proposals/', 'scripts/bench/test_references.py')  # this file names missing paths on purpose


def readers():
    for name in READERS:
        path = ROOT / name
        files = [path] if path.is_file() else [p for p in path.rglob('*') if p.is_file()] if path.is_dir() else []
        for file in files:
            rel = file.relative_to(ROOT).as_posix()
            if file.suffix in ('.sh', '.py', '.md', '.yml', '.yaml') and not rel.startswith(SKIP):
                yield rel, file.read_text(errors='replace')


def named(text):
    """Every repo path `text` names: workflows under .github/workflows/, scripts as written."""
    return [f'.github/workflows/{w}' for w in WORKFLOW.findall(text)] + SCRIPT.findall(text)


def missing():
    """[(file that names it, the path it names)] for every named path that is not on disk."""
    return sorted({(rel, path) for rel, text in readers() for path in named(text) if not (ROOT / path).exists()})


class ReferencesTest(unittest.TestCase):
    def test_every_named_workflow_and_script_exists(self):
        self.assertEqual(missing(), [], 'named in a release script or doc but not on disk')

    def test_the_reader_finds_every_form_and_ignores_lookalikes(self):
        self.assertEqual(named('echo "Building: https://github.com/$repo/actions/workflows/release.yml"'), ['.github/workflows/release.yml'], 'the line FIX-0093 fixed')
        self.assertEqual(named('bash scripts/release-mac.sh; ./scripts/proof.sh; "$root/scripts/bench/load.py"; ../scripts/a.py'), ['scripts/release-mac.sh', 'scripts/proof.sh', 'scripts/bench/load.py', 'scripts/a.py'])
        self.assertEqual(named('my-scripts/x.sh and subscripts/y.py'), [])

    def test_every_place_it_reads_is_really_read(self):
        read = [rel for rel, _ in readers()]
        for place in READERS:
            self.assertTrue(any(rel == place or rel.startswith(place + '/') for rel in read), f'{place} was not read: a guard that reads nothing passes')


if __name__ == '__main__':
    unittest.main()
