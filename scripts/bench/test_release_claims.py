"""README.md and scripts/release.sh never promise a build that does not happen (loop node N12);
run by scripts/check.sh. The README said CI builds, signs and publishes every platform and offered
Windows and Linux downloads; no release is built on GitHub (its workflow only runs the checks on
Linux) and only Mac builds are released. The claim is held to the workflows themselves, and a
reworded promise (a workflow that "produces" installers, a Windows download) is caught too."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
READ = ['README.md', 'scripts/release.sh', 'scripts/release-mac.sh', 'docs/RELEASING.md']
#: A sentence that says CI or GitHub builds, signs or publishes, or offers a Windows/Linux file.
FORBIDDEN = [
    re.compile(r'\bCI\b[^.]{0,40}\b(builds?|signs?(?![- ]in)|publish)', re.I),
    re.compile(r'GitHub (Actions|runners?)?[^.]{0,20}\b(builds?|signs?(?![- ]in)|publish)', re.I),
    re.compile(r'\.(exe|msi|AppImage|deb)\b'),
    re.compile(r'\b(workflows?|Actions|pipeline)\b[^.]{0,40}\b(builds?|signs?|publish\w*|releases?|produces?|uploads?|packages?)\b', re.I),
    re.compile(r'\b(Windows|Linux)\b[^.]{0,40}\b(downloads?|installers?|setup)\b', re.I),
    re.compile(r'\bautomatic(ally)? (built|signed|published|released)', re.I),
    # GitHub does compile and test Keeper on Linux: "nothing is built" there is untrue too.
    re.compile(r'nothing (is )?built on GitHub|nothing builds on GitHub', re.I),
]
#: The negative statements. Only these words are taken out before a sentence is judged, so a
#: false claim in the same sentence ("…only runs the checks and then publishes…") is still caught.
ALLOWED = re.compile(r"[^.,:;]{0,30}\bnot (built|published) yet|no release is built on GitHub('s runners)?|only runs? the checks"
                     r"|nothing signs on GitHub( today)?|a GitHub build that has since been removed", re.I)
#: A plan for later, said as one ("Once the in-house Windows and Linux build exists, Windows will
#: get …"): it may name the files that do not exist yet (the file-name pattern, FORBIDDEN[2]) and
#: is held to every other pattern.
PLANNED = re.compile(r'^Once the in-house Windows and Linux build exists\b')
#: What a workflow would hold if GitHub did build, sign or publish a release.
RELEASE_STEPS = re.compile(r'tauri-action|gh release|action-gh-release|upload-artifact|codesign|notarytool|tauri build', re.I)


def sentences(text):
    # One line per sentence (comments' leading # and wrapped lines folded), so a plan or a
    # negative statement is recognised however the file wraps it.
    parts = re.split(r'(?<=[.!?])\s+|\n\s*\n', text)
    return [' '.join(p.replace('\n#', ' ').split()).lstrip('# ') for p in parts if p.strip()]


def false_claims(text):
    def judged(s):
        return [f for i, f in enumerate(FORBIDDEN) if not (i == 2 and PLANNED.match(s))]
    return [s for s in sentences(text) if any(f.search(ALLOWED.sub(' ', s)) for f in judged(s))]


class ReleaseClaimsTest(unittest.TestCase):
    def test_readme_and_release_script_promise_only_real_builds(self):
        for name in READ:
            with self.subTest(file=name):
                self.assertEqual(false_claims((ROOT / name).read_text()), [])

    def test_the_old_claims_are_caught_and_the_true_ones_pass(self):
        old = ('Releases (maintainers): `bash scripts/release.sh` tags the version and CI builds, signs and publishes every platform. '
               'On Windows run the `-setup.exe` (or the `.msi`); on Linux use the `.AppImage` or install the `.deb`.')
        self.assertEqual(len(false_claims(old)), 2)
        self.assertEqual(false_claims('Windows and Linux builds are not built yet. No release is built on GitHub: its workflow only runs the checks, on Linux. CI runs the checks on Linux.'), [])

    def test_reworded_promises_are_caught(self):
        for claim in ['The GitHub workflow produces the installers for every platform.',
                      'Our pipeline signs and uploads each version.',
                      'Windows users can grab the download from the releases page.',
                      'Each version is automatically published.',
                      'Nothing is built on GitHub.',
                      # A true negative statement does not clear a false claim beside it.
                      'The workflow only runs the checks and then publishes the Windows installer.',
                      'No release is built on GitHub, but the workflow uploads the Linux installer.',
                      'GitHub signs every release.',
                      'Nothing signs on GitHub today, but GitHub builds the app.',
                      # A plan may name files not built yet, never claim GitHub makes them.
                      'Once the in-house Windows and Linux build exists, GitHub publishes it.']:
            with self.subTest(claim=claim):
                self.assertEqual(len(false_claims(claim)), 1, claim)

    def test_github_really_builds_no_release(self):
        """The README says no release is built on GitHub: hold that to every workflow file."""
        workflows = sorted((ROOT / '.github' / 'workflows').glob('*.y*ml'))
        self.assertTrue(workflows, 'the check workflow is read')
        for wf in workflows:
            with self.subTest(workflow=wf.name):
                self.assertEqual(RELEASE_STEPS.findall(wf.read_text()), [], f'{wf.name} builds, signs or publishes a release: correct the README first')

    def test_both_files_are_read(self):
        for name in READ:
            self.assertGreater(len(sentences((ROOT / name).read_text())), 5, name)


if __name__ == '__main__':
    unittest.main()
