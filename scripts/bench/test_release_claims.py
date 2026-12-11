"""The release documents (README.md, scripts/release.sh, scripts/release-mac.sh, docs/RELEASING.md)
never promise a build that does not happen (loop node N12; FIX-0095, FIX-0098); run by
scripts/check.sh. The README once said CI builds, signs and publishes every platform and offered
Windows and Linux downloads; no release is built on GitHub (its workflow only runs the checks on
Linux) and only Mac builds are released. The claim is also held to the workflows themselves.

A tripwire, not a proof: it matches known phrasings, and new wording needs a new pattern (for
example "released through CI", "signed via GitHub", "Windows builds are available"). Known limits: a sentence is judged by patterns (a builder word before a
release verb, or a done-verb then "by/on/in" a builder), so a claim worded with a verb not in
VERBS or DONE ("assembles", "deploys", "bundles"), or with the two more than 40 characters apart,
passes; "the GitHub releases …" reads as the noun (the release feed) and
passes; and a TRUE sentence such as "the check workflow builds the app on
Linux" is flagged (say "runs the checks" instead). New wording that slips through: add it to
test_reworded_promises_are_caught, then widen the pattern."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
READ = ['README.md', 'scripts/release.sh', 'scripts/release-mac.sh', 'docs/RELEASING.md']
#: What a release promise does, and who would be doing it on GitHub.
VERBS = (r"(builds?|built|compil\w*|signs?(?![- ]in)|signed|notari[sz]\w*|publish\w*|ships?|shipped|releases?|released"
         r"|produces?|uploads?|packages?|creates?|creates|triggers?)")
DONE = r"(built|compiled|signed|notari[sz]ed|published|shipped|released|produced|uploaded|packaged|created)"
BUILDERS = r"(\bCI\b|GitHub(?:'s)?|\brunners?\b|\bworkflows?\b|\bActions\b|\bpipeline\b)"
#: A sentence that says CI or GitHub builds, signs or publishes, or offers a Windows/Linux file.
FORBIDDEN = [
    re.compile(BUILDERS + r"[^.]{0,40}\b" + VERBS + r"\b", re.I),
    # The passive, verb first: "built and signed on GitHub's servers", "published by CI".
    re.compile(r"\b" + DONE + r"\b[^.]{0,40}\b(by|on|in)\b[^.]{0,10}" + BUILDERS, re.I),
    (OFFERS := re.compile(r'\b(Windows|Linux)\b[^.]{0,40}\b(downloads?|installers?|setup|ships?)\b'
                          r'|\b(downloads?|installers?)\b[^.]{0,20}\b(Windows|Linux)\b', re.I)),
    (FILE_NAMES := re.compile(r'\.(exe|msi|AppImage|deb)\b')),
    re.compile(r'\bautomatic(ally)? (built|signed|published|released|shipped)|(built|signed|published|released|shipped) automatically'
               r'|\bautomatically\b[^.]{0,20}\bon (GitHub|CI)\b', re.I),
    # GitHub does compile and test Keeper on Linux: "nothing is built" there is untrue too.
    re.compile(r'nothing (is )?built on GitHub|nothing builds on GitHub', re.I),
]
#: The negative statements. Only these words are taken out before a sentence is judged, so a
#: false claim in the same sentence ("…only runs the checks and then publishes…") is still caught.
ALLOWED = re.compile(r"[^.,:;]{0,30}\bnot (built|published) yet|no release is built on GitHub('s runners)?|only runs? the checks"
                     r"|nothing signs on GitHub( today)?"
                     # The noun ("the GitHub release feed", "this repository's GitHub releases") and links.
                     r"|\b(the|this repository's) GitHub releases?\b|https?://\S+", re.I)
#: A plan for later, said as one ("Once the in-house Windows and Linux build exists, Windows will
#: get …"): it may name the Windows and Linux files that do not exist yet (OFFERS, FILE_NAMES) and is
#: held to every other pattern, so "Once …, GitHub publishes it" is still caught.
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
        return [f for f in FORBIDDEN if not (PLANNED.match(s) and f in (OFFERS, FILE_NAMES))]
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
                      'Once the in-house Windows and Linux build exists, GitHub publishes it.',
                      # Found by review of 2c7cd31: other verbs, "GitHub's", the release done automatically.
                      'No release is built on GitHub: its workflow only runs the checks, then GitHub Actions ships the installers.',
                      'Nothing signs on GitHub today; the check workflow notarizes the Mac app.',
                      "GitHub's runners compile, sign and ship each version.",
                      'No release is built on GitHub, yet the runners create the DMG for every tag.',
                      'Each tag triggers the release automatically on GitHub.',
                      'CI ships every release to users.',
                      # Found by review of cfaa3a3: the passive, and an installer named after Windows.
                      'The app is built by GitHub Actions.',
                      'Each release is signed and published by CI.',
                      "The Mac app is built and signed on GitHub's servers.",
                      'Releases are built on GitHub.',
                      'Installers for Windows ship on each tag.']:
            with self.subTest(claim=claim):
                self.assertEqual(len(false_claims(claim)), 1, claim)

    def test_github_really_builds_no_release(self):
        """The README says no release is built on GitHub: hold that to every workflow file."""
        workflows = sorted((ROOT / '.github' / 'workflows').glob('*.y*ml'))
        self.assertTrue(workflows, 'the check workflow is read')
        for wf in workflows:
            with self.subTest(workflow=wf.name):
                self.assertEqual(RELEASE_STEPS.findall(wf.read_text()), [], f'{wf.name} builds, signs or publishes a release: correct the README first')

    def test_every_file_is_read(self):
        for name in READ:
            self.assertGreater(len(sentences((ROOT / name).read_text())), 5, name)


if __name__ == '__main__':
    unittest.main()
