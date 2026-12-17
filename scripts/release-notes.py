#!/usr/bin/env python3
"""Release notes and CHANGELOG entries from the commits since the last tag.

The release workflow cuts a tag vX.Y.Z and needs two texts for it: the GitHub
release body and the entry at the top of CHANGELOG.md. Both are generated here
from the conventional commits in ``<previous tag>..<rev>``, so the notes state
what actually changed and nothing is retyped by hand:

    python3 scripts/release-notes.py --tag v0.0.2                  # print the notes
    python3 scripts/release-notes.py --tag v0.0.2 --out notes.md   # write them to a file
    python3 scripts/release-notes.py --tag v0.0.2 --prepend CHANGELOG.md
    python3 scripts/release-notes.py --self-test

* The previous tag is the highest ``vX.Y.Z`` tag reachable from the released
  revision; the range is ``<previous>..<rev>`` (``--rev`` defaults to the tag
  itself when it exists, else ``HEAD``).
* Merge commits are skipped (the PR merge commits carry no change of their
  own) and so is the release bookkeeping commit ``chore(release): vX.Y.Z``.
* Commits are grouped by conventional type: feat -> Features, fix -> Fixes,
  perf, refactor, docs/design/penpot, test, build/ci, chore, style, revert,
  everything else -> Other changes.
* A first release has no previous tag: its notes are the one line
  "Initial release." — there is no commit range to list.
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

TAG_RE = re.compile(r"^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
CONVENTIONAL_RE = re.compile(
    r"^(?P<type>[A-Za-z]+)(?:\((?P<scope>[^)]*)\))?(?P<bang>!)?:\s*(?P<desc>.+)$"
)
# The bump commit the release workflow itself creates — bookkeeping, not a change.
RELEASE_COMMIT_RE = re.compile(r"^chore\(release\): v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")

# Section order and the conventional types each section collects. Types not
# named here (and commits that are not conventional at all) land in the last
# section, "Other changes".
SECTIONS: list[tuple[str, frozenset[str]]] = [
    ("Features", frozenset({"feat"})),
    ("Fixes", frozenset({"fix"})),
    ("Performance", frozenset({"perf"})),
    ("Refactoring", frozenset({"refactor"})),
    ("Documentation", frozenset({"docs", "design", "penpot"})),
    ("Tests", frozenset({"test"})),
    ("Build and CI", frozenset({"build", "ci"})),
    ("Chores", frozenset({"chore"})),
    ("Style", frozenset({"style"})),
    ("Reverts", frozenset({"revert"})),
]
OTHER_SECTION = "Other changes"


class NotesError(RuntimeError):
    """A refusal — the message is shown to the operator."""


@dataclass
class Commit:
    sha: str
    subject: str


@dataclass
class Notes:
    tag: str
    date: str
    first_release: bool = False
    previous_tag: str | None = None
    sections: dict[str, list[str]] = field(default_factory=dict)

    def render(self) -> str:
        lines = [f"## {self.tag} — {self.date}", ""]
        if self.first_release:
            lines += ["Initial release.", ""]
            return "\n".join(lines)
        if not self.sections:
            lines += [f"No commits since {self.previous_tag}.", ""]
            return "\n".join(lines)
        for title, entries in self.sections.items():
            lines.append(f"### {title}")
            lines.append("")
            lines += [f"- {entry}" for entry in entries]
            lines.append("")
        return "\n".join(lines)


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def previous_tag(repo: Path, rev: str, target_tag: str) -> str | None:
    """Highest vX.Y.Z tag reachable from rev, other than the tag being cut."""
    result = git(repo, "tag", "--list", "v*", "--merged", rev, "--sort=-v:refname")
    if result.returncode != 0:
        raise NotesError(f"git tag failed: {result.stderr.strip()}")
    for line in result.stdout.splitlines():
        tag = line.strip()
        if tag == target_tag or not TAG_RE.match(tag):
            continue
        return tag
    return None


def commits_between(repo: Path, previous: str | None, rev: str) -> list[Commit]:
    revision_range = f"{previous}..{rev}" if previous else rev
    result = git(repo, "log", "--no-merges", "--format=%h%x1f%s", revision_range)
    if result.returncode != 0:
        raise NotesError(f"git log {revision_range} failed: {result.stderr.strip()}")
    commits: list[Commit] = []
    for line in result.stdout.splitlines():
        if "\x1f" not in line:
            continue
        sha, subject = line.split("\x1f", 1)
        commits.append(Commit(sha=sha.strip(), subject=subject.strip()))
    return commits


def section_of(commit_type: str | None) -> str:
    if commit_type is None:
        return OTHER_SECTION
    for title, types in SECTIONS:
        if commit_type in types:
            return title
    return OTHER_SECTION


def entry_for(commit: Commit) -> tuple[str, str]:
    """(section title, markdown entry) for one commit."""
    match = CONVENTIONAL_RE.match(commit.subject)
    if not match:
        return OTHER_SECTION, f"{commit.subject} (`{commit.sha}`)"
    scope = match.group("scope")
    description = match.group("desc").strip()
    prefix = f"**{scope}**: " if scope else ""
    return section_of(match.group("type").lower()), f"{prefix}{description} (`{commit.sha}`)"


def build_notes(repo: Path, tag: str, rev: str | None = None, date: str | None = None) -> Notes:
    if not TAG_RE.match(tag):
        raise NotesError(f"tag {tag!r} is not a vMAJOR.MINOR.PATCH tag (e.g. v0.0.2)")
    resolved_date = date or datetime.now(timezone.utc).date().isoformat()
    if rev is None:
        has_tag = git(repo, "rev-parse", "-q", "--verify", f"refs/tags/{tag}").returncode == 0
        rev = tag if has_tag else "HEAD"
    previous = previous_tag(repo, rev, tag)
    if previous is None:
        return Notes(tag=tag, date=resolved_date, first_release=True)

    notes = Notes(tag=tag, date=resolved_date, previous_tag=previous)
    grouped: dict[str, list[str]] = {}
    for commit in commits_between(repo, previous, rev):
        if RELEASE_COMMIT_RE.match(commit.subject):
            continue
        title, entry = entry_for(commit)
        grouped.setdefault(title, []).append(entry)
    order = [title for title, _ in SECTIONS] + [OTHER_SECTION]
    notes.sections = {title: grouped[title] for title in order if title in grouped}
    return notes


def prepend_changelog(changelog: Path, notes: Notes) -> None:
    """Insert the entry above the newest existing entry (or at the end)."""
    if not changelog.is_file():
        raise NotesError(f"missing {changelog}")
    text = changelog.read_text(encoding="utf-8")
    heading = f"## {notes.tag} "
    if any(line.startswith(heading) or line.rstrip() == f"## {notes.tag}" for line in text.splitlines()):
        raise NotesError(f"{changelog} already has an entry for {notes.tag}")
    entry = notes.render()
    lines = text.splitlines(keepends=True)
    first_entry = next(
        (index for index, line in enumerate(lines) if line.startswith("## ")), None
    )
    if first_entry is None:
        prefix = text if text.endswith("\n\n") else text.rstrip("\n") + "\n\n"
        changelog.write_text(prefix + entry, encoding="utf-8")
        return
    before = "".join(lines[:first_entry])
    after = "".join(lines[first_entry:])
    if not before.endswith("\n\n"):
        before = before.rstrip("\n") + "\n\n"
    changelog.write_text(before + entry + after, encoding="utf-8")


def self_test() -> int:
    failures: list[str] = []

    def check(label: str, condition: bool, detail: str = "") -> None:
        if not condition:
            failures.append(f"{label}: {detail}" if detail else label)

    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        env_git = ["git", "-C", str(repo)]
        git(repo, "init", "-q", "-b", "main")

        def commit(subject: str, filename: str) -> None:
            (repo / filename).write_text(subject + "\n", encoding="utf-8")
            subprocess.run([*env_git, "add", filename], check=True, capture_output=True)
            subprocess.run(
                [
                    *env_git,
                    "-c",
                    "user.name=Self Test",
                    "-c",
                    "user.email=selftest@example.invalid",
                    "commit",
                    "-q",
                    "-m",
                    subject,
                ],
                check=True,
                capture_output=True,
            )

        def tag(name: str) -> None:
            subprocess.run(
                [
                    *env_git,
                    "-c",
                    "user.name=Self Test",
                    "-c",
                    "user.email=selftest@example.invalid",
                    "tag",
                    "-a",
                    name,
                    "-m",
                    name,
                ],
                check=True,
                capture_output=True,
            )

        commit("chore: initial commit", "a.txt")
        first = build_notes(repo, "v0.0.1", date="2026-12-16")
        check("first release flagged", first.first_release)
        check("first release text", first.render() == "## v0.0.1 — 2026-12-16\n\nInitial release.\n", first.render())

        tag("v0.0.1")
        commit("chore(release): v0.0.1", "b.txt")
        commit("feat(ui): add the app shell", "c.txt")
        commit("fix(shell): keep the window title", "d.txt")
        commit("docs: explain the flow", "e.txt")
        commit("Give the shell a runtime", "f.txt")
        commit("chore(release): v0.0.2", "g.txt")
        tag("v0.0.2")

        notes = build_notes(repo, "v0.0.2", date="2026-12-17")
        check("previous tag found", notes.previous_tag == "v0.0.1", str(notes.previous_tag))
        rendered = notes.render()
        check("heading", rendered.startswith("## v0.0.2 — 2026-12-17\n"), rendered)
        check("features section", "### Features\n\n- **ui**: add the app shell (`" in rendered, rendered)
        check("fixes section", "### Fixes\n\n- **shell**: keep the window title (`" in rendered, rendered)
        check("docs section", "### Documentation\n\n- explain the flow (`" in rendered, rendered)
        check("other section", "### Other changes\n\n- Give the shell a runtime (`" in rendered, rendered)
        check("release commit skipped", "chore(release)" not in rendered, rendered)
        check("section order", rendered.index("### Features") < rendered.index("### Fixes") < rendered.index("### Documentation") < rendered.index("### Other changes"), rendered)

        # An explicit rev (the dispatch path, before the bump commit is tagged).
        before_tag = build_notes(repo, "v0.0.3", rev="HEAD", date="2026-12-18")
        check("rev HEAD previous", before_tag.previous_tag == "v0.0.2", str(before_tag.previous_tag))
        check("rev HEAD empty range", "No commits since v0.0.2." in before_tag.render(), before_tag.render())

        # prepend: above the newest entry, refusing a duplicate.
        changelog = repo / "CHANGELOG.md"
        changelog.write_text(
            "# Changelog\n\nHeader prose.\n\n## v0.0.1 — 2026-12-16\n\nInitial release.\n",
            encoding="utf-8",
        )
        prepend_changelog(changelog, notes)
        text = changelog.read_text(encoding="utf-8")
        check("prepend keeps the header first", text.startswith("# Changelog\n\nHeader prose.\n\n## v0.0.2 —"), text)
        check("prepend keeps the old entry", "## v0.0.1 — 2026-12-16\n\nInitial release.\n" in text, text)
        try:
            prepend_changelog(changelog, notes)
        except NotesError:
            pass
        else:
            failures.append("prepend: a duplicate entry was accepted")
        empty = repo / "EMPTY.md"
        empty.write_text("# Changelog\n\nHeader prose.\n", encoding="utf-8")
        prepend_changelog(empty, notes)
        check(
            "prepend appends when there is no entry yet",
            empty.read_text(encoding="utf-8").startswith("# Changelog\n\nHeader prose.\n\n## v0.0.2 —"),
            empty.read_text(encoding="utf-8"),
        )

        for bad_tag in ("0.0.2", "v0.0", "v0.0.2-rc1"):
            try:
                build_notes(repo, bad_tag)
            except NotesError:
                continue
            failures.append(f"accepted a bad tag {bad_tag!r}")

    if failures:
        for failure in failures:
            print(f"FAIL {failure}", file=sys.stderr)
        return 1
    print("release-notes: self-test PASS")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--tag", help="the release tag being cut, e.g. v0.0.2")
    ap.add_argument("--rev", default=None, help="released revision (default: the tag, else HEAD)")
    ap.add_argument("--repo", default=str(ROOT), help="repository path")
    ap.add_argument("--date", default=None, help="entry date (default: today, UTC)")
    ap.add_argument("--out", default=None, help="also write the notes to this file")
    ap.add_argument("--prepend", default=None, metavar="CHANGELOG", help="prepend the entry to this changelog")
    ap.add_argument("--self-test", action="store_true", help="run the built-in checks and exit")
    args = ap.parse_args(argv)

    if args.self_test:
        return self_test()
    if not args.tag:
        ap.error("--tag is required (or --self-test)")

    try:
        notes = build_notes(Path(args.repo), args.tag, rev=args.rev, date=args.date)
        rendered = notes.render()
        if args.prepend:
            prepend_changelog(Path(args.prepend), notes)
        if args.out:
            out = Path(args.out)
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(rendered, encoding="utf-8")
    except NotesError as error:
        message = f"::error::{error}" if os.environ.get("GITHUB_ACTIONS") == "true" else str(error)
        print(message, file=sys.stderr)
        return 1
    sys.stdout.write(rendered)
    return 0


if __name__ == "__main__":
    sys.exit(main())
