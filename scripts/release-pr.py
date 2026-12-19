#!/usr/bin/env python3
"""Create the signed release commit and open the release PR against main.

``main`` is protected: a pull request is required, the 15 CI status checks are
required (strict), and the ``protect main`` ruleset requires verified commit
signatures with no bypass actor. The ``version`` job of ``release.yml``
therefore cannot ``git commit`` as ``github-actions[bot]`` and push to ``main``
(an unsigned GITHUB_TOKEN commit is rejected with GH013), and it cannot use a
plain branch push either.

This script does what the workflow needs, in one step:

1. checks that ``main`` is still at the commit the job checked out;
2. creates the release branch at that commit (``POST /git/refs``);
3. creates the release commit (``chore(release): vX.Y.Z``) on the branch with
   the GitHub GraphQL mutation ``createCommitOnBranch`` — GitHub signs that
   commit itself, so it is a *verified* commit and the
   ``required_signatures`` rule accepts it;
4. reads the commit back and refuses to continue unless GitHub reports
   ``verification.verified == true``;
5. opens the pull request ``release/vX.Y.Z`` -> ``main``.

A PR opened with ``GITHUB_TOKEN`` starts its ``pull_request`` workflow runs in
approval-required state (GitHub Actions does not auto-start runs for events
triggered by ``GITHUB_TOKEN``); a user with write access approves the runs in
the merge box, waits for the required checks and merges. The token may only
open the PR when the repository allows it: Settings → Actions → General →
Workflow permissions → "Allow GitHub Actions to create and approve pull
requests" (``PUT /repos/{owner}/{repo}/actions/permissions/workflow`` with
``can_approve_pull_request_reviews=true``); while that is off the PR call fails
with the setting named and the half-made branch is deleted again. The tag is cut
locally (``git tag -s``) on the merged main commit afterwards and its push runs
only ``build`` + ``release``.

    python3 scripts/release-pr.py \\
        --repo OWNER/REPO --base main --branch release/v0.1.2 --tag v0.1.2 \\
        --main-sha "$(git rev-parse HEAD)" --notes-file notes.md \\
        --file Cargo.toml --file Cargo.lock ... \\
        --summary-file "$GITHUB_STEP_SUMMARY"
    python3 scripts/release-pr.py --self-test

The token comes from ``GH_TOKEN`` or ``GITHUB_TOKEN``. On success the script
prints ``branch=``, ``commit=``, ``pr=`` and ``pr_url=`` lines (for
``$GITHUB_OUTPUT``).
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import sys
import tempfile
import threading
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

TAG_RE = re.compile(r"^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
BRANCH_PREFIX = "release/"

COMMIT_MUTATION = """
mutation CreateReleaseCommit($input: CreateCommitOnBranchInput!) {
  createCommitOnBranch(input: $input) {
    commit { oid url }
    ref { name }
  }
}
"""


class ReleasePrError(RuntimeError):
    """A refusal — the message is shown to the operator."""


class ApiError(ReleasePrError):
    def __init__(self, message: str, status: int | None = None):
        super().__init__(message)
        self.status = status


def api_json(
    method: str,
    url: str,
    token: str,
    payload: dict | None = None,
) -> dict:
    """Call the GitHub API and return the decoded JSON object."""
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    request = urllib.request.Request(
        url,
        data=data,
        method=method,
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "Content-Type": "application/json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "statsbiker-release-pr",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            raw = response.read().decode("utf-8")
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as exc:
        body = exc.read().decode("utf-8", "replace")
        raise ApiError(
            f"{method} {url} failed with HTTP {exc.code}: {body.strip()[:1000]}",
            status=exc.code,
        ) from exc
    except urllib.error.URLError as exc:
        raise ApiError(f"{method} {url} failed: {exc.reason}") from exc


def build_pr_body(tag: str, base: str, notes: str) -> str:
    return f"""Automated release PR for **{tag}**.

`{base}` is protected (pull request, required status checks, required signed
commits; no bypass actor), so `release.yml` no longer pushes the release commit
directly. This branch was created by the `version` job of `release.yml`.

- Commit `chore(release): {tag}` was created with GitHub's GraphQL
  `createCommitOnBranch` mutation, so GitHub signed it and it is a verified
  commit — an unsigned `GITHUB_TOKEN` commit is rejected by the
  `required_signatures` rule on `{base}`.
- Because this PR was opened with `GITHUB_TOKEN`, its workflow runs start in
  **approval-required** state. A user with write access must approve them in the
  merge box, then wait for the required checks and merge the PR.
- No tag exists yet: the release commit only lands on `{base}` when this PR is
  merged. After merging, cut the signed annotated tag on the merged commit and
  push it (the tag push runs only `build` and `release`):

  ```sh
  git fetch origin && git tag -s -m "{tag}" {tag} origin/main && git push origin refs/tags/{tag}
  ```

<details>
<summary>Release notes ({tag})</summary>

{notes.strip()}

</details>
"""


def _validate(
    repo: str,
    base: str,
    branch: str,
    tag: str,
    main_sha: str,
    files: list[str],
) -> None:
    if repo.count("/") != 1 or not all(repo.split("/")):
        raise ReleasePrError(f"invalid --repo {repo!r}; expected OWNER/REPO")
    if not base or "/" in base:
        raise ReleasePrError(f"invalid --base {base!r}")
    if not TAG_RE.match(tag):
        raise ReleasePrError(f"invalid --tag {tag!r}; expected vX.Y.Z")
    if branch != f"{BRANCH_PREFIX}{tag}":
        raise ReleasePrError(
            f"--branch must be {BRANCH_PREFIX}{tag} for tag {tag}, got {branch!r}"
        )
    if not re.fullmatch(r"[0-9a-f]{40}", main_sha):
        raise ReleasePrError(f"invalid --main-sha {main_sha!r}; expected 40 hex chars")
    if not files:
        raise ReleasePrError("no changed files given (--file PATH)")
    if len(set(files)) != len(files):
        raise ReleasePrError("duplicate --file paths")


def open_release_pr(
    *,
    repo: str,
    base: str,
    branch: str,
    tag: str,
    main_sha: str,
    notes: str,
    files: list[str],
    token: str,
    api_url: str = "https://api.github.com",
    graphql_url: str | None = None,
    summary_file: str | None = None,
) -> dict:
    """Create branch + signed commit + PR; return {branch, commit, pr, pr_url}."""
    _validate(repo, base, branch, tag, main_sha, files)
    api = api_url.rstrip("/")
    graphql = graphql_url or f"{api}/graphql"

    additions = []
    for path in files:
        path_obj = Path(path)
        if not path_obj.is_file():
            raise ReleasePrError(f"changed file {path!r} does not exist")
        content = path_obj.read_bytes()
        if not content:
            raise ReleasePrError(f"changed file {path!r} is empty")
        additions.append(
            {
                "path": path,
                "contents": base64.b64encode(content).decode("ascii"),
            }
        )

    # 1. main must still be where the job checked it out — never open a release
    #    PR against a stale base.
    ref = api_json("GET", f"{api}/repos/{repo}/git/ref/heads/{base}", token)
    current_sha = ref.get("object", {}).get("sha")
    if current_sha != main_sha:
        raise ReleasePrError(
            f"{base} is at {current_sha}, the job checked out {main_sha} — "
            f"{base} moved during the run; dispatch the release again"
        )

    # 2. The release branch must not exist yet: an existing branch is either an
    #    open release PR or a stale failed attempt the operator has to look at.
    try:
        api_json("GET", f"{api}/repos/{repo}/git/ref/heads/{branch}", token)
    except ApiError as exc:
        if exc.status != 404:
            raise
    else:
        raise ReleasePrError(
            f"branch {branch} already exists — a release PR for {tag} may "
            f"already be open; merge or delete it before dispatching again"
        )

    api_json(
        "POST",
        f"{api}/repos/{repo}/git/refs",
        token,
        {"ref": f"refs/heads/{branch}", "sha": main_sha},
    )

    try:
        # 3. GitHub creates and signs the commit; the branch exists at main_sha, so
        #    expectedHeadOid is the compare-and-swap guard against a concurrent push.
        response = api_json(
            "POST",
            graphql,
            token,
            {
                "query": COMMIT_MUTATION,
                "variables": {
                    "input": {
                        "branch": {
                            "repositoryNameWithOwner": repo,
                            "branchName": branch,
                        },
                        "expectedHeadOid": main_sha,
                        "message": {
                            "headline": f"chore(release): {tag}",
                            "body": (
                                f"Release {tag}: bump the one version source "
                                "(Cargo.toml, Cargo.lock, version.generated.ts) and "
                                "prepend the CHANGELOG entry.\n"
                            ),
                        },
                        "fileChanges": {
                            "additions": additions,
                            "deletions": [],
                        },
                    }
                },
            },
        )
        if response.get("errors"):
            details = "; ".join(
                str(err.get("message", err)) for err in response["errors"]
            )
            raise ReleasePrError(f"createCommitOnBranch failed: {details}")
        commit = (
            response.get("data", {}).get("createCommitOnBranch", {}).get("commit")
            or {}
        )
        commit_oid = commit.get("oid")
        commit_url = commit.get("url", "")
        if not commit_oid:
            raise ReleasePrError("createCommitOnBranch returned no commit oid")

        # 4. Prove the commit is signed and verified before opening the PR: the
        #    required_signatures rule on main rejects anything else.
        commit_info = api_json("GET", f"{api}/repos/{repo}/commits/{commit_oid}", token)
        verification = commit_info.get("commit", {}).get("verification", {})
        if verification.get("verified") is not True:
            raise ReleasePrError(
                f"commit {commit_oid} is not a verified commit "
                f"(reason: {verification.get('reason', 'unknown')}) — the "
                "required_signatures rule on main would reject this PR"
            )

        # 5. Open the PR against the protected main.
        try:
            pull = api_json(
                "POST",
                f"{api}/repos/{repo}/pulls",
                token,
                {
                    "title": f"chore(release): {tag}",
                    "head": branch,
                    "base": base,
                    "body": build_pr_body(tag, base, notes),
                },
            )
        except ApiError as exc:
            if exc.status in (403, 422):
                # GITHUB_TOKEN may only open pull requests when the repository
                # allows Actions to create them (off by default). Name the
                # setting so the operator can flip it instead of guessing.
                raise ApiError(
                    f"{exc} — if the token is GITHUB_TOKEN, the repository must "
                    "allow Actions to create pull requests: Settings → Actions → "
                    "General → Workflow permissions → \"Allow GitHub Actions to "
                    "create and approve pull requests\" (gh api -X PUT "
                    f"repos/{repo}/actions/permissions/workflow "
                    "-f default_workflow_permissions=read "
                    "-F can_approve_pull_request_reviews=true)",
                    status=exc.status,
                ) from exc
            raise
    except ReleasePrError:
        # Never leave the half-made release branch behind: it would block the
        # next dispatch ("branch already exists") without an open PR.
        try:
            api_json(
                "DELETE",
                f"{api}/repos/{repo}/git/refs/heads/{branch}",
                token,
            )
        except ReleasePrError:
            pass
        raise
    number = pull.get("number")
    pr_url = pull.get("html_url", "")
    if number is None:
        raise ReleasePrError("create pull request returned no number")

    result = {
        "branch": branch,
        "commit": commit_oid,
        "pr": str(number),
        "pr_url": pr_url,
    }
    if summary_file:
        with open(summary_file, "a", encoding="utf-8") as handle:
            handle.write(
                f"## Release PR for {tag}\n\n"
                f"- branch: `{branch}`\n"
                f"- signed commit: {commit_url or commit_oid}\n"
                f"- pull request: {pr_url}\n\n"
                "A user with write access must approve the PR's workflow runs "
                "(a `GITHUB_TOKEN`-opened PR starts them in approval-required "
                "state), wait for the required checks and merge. Then cut the "
                "signed tag on `main`:\n\n"
                "```sh\n"
                f'git fetch origin && git tag -s -m "{tag}" {tag} origin/main '
                f"&& git push origin refs/tags/{tag}\n"
                "```\n\n"
            )
    return result


# ── self-test against a local fake GitHub API (no network) ──────────────────


class _FakeGitHub:
    def __init__(self, repo: str, base: str, branch: str, main_sha: str):
        self.repo = repo
        self.base_ref_path = f"/repos/{repo}/git/ref/heads/{base}"
        self.branch_ref_path = f"/repos/{repo}/git/ref/heads/{branch}"
        self.main_sha = main_sha
        self.branch_exists = False
        self.verified = True
        self.verification_reason = "valid"
        self.commit_oid = "b" * 40
        self.fail_pr_status: int | None = None
        self.fail_pr_message = "Resource not accessible by integration"
        self.deleted_refs: list[str] = []
        self.requests: list[tuple[str, str, dict | None]] = []
        self.ref_payload: dict | None = None
        self.graphql_input: dict | None = None
        self.pr_payload: dict | None = None
        self.server = HTTPServer(("127.0.0.1", 0), self._handler())
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    @property
    def url(self) -> str:
        host, port = self.server.server_address[:2]
        return f"http://{host}:{port}"

    def start(self) -> "_FakeGitHub":
        self.thread.start()
        return self

    def stop(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=5)

    def _handler(self):
        fake = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, format: str, *args) -> None:  # noqa: A002,A003
                return

            def _body(self) -> dict | None:
                length = int(self.headers.get("Content-Length", "0") or "0")
                if not length:
                    return None
                return json.loads(self.rfile.read(length).decode("utf-8"))

            def _send(self, status: int, payload: dict | None = None) -> None:
                raw = b"" if status == 204 else json.dumps(payload or {}).encode("utf-8")
                self.send_response(status)
                if status != 204:
                    self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                if raw:
                    self.wfile.write(raw)

            def do_GET(self) -> None:  # noqa: N802
                fake.requests.append(("GET", self.path, None))
                if self.path == fake.base_ref_path:
                    self._send(200, {"object": {"sha": fake.main_sha}})
                elif self.path == fake.branch_ref_path:
                    if fake.branch_exists:
                        self._send(200, {"object": {"sha": fake.main_sha}})
                    else:
                        self._send(404, {"message": "Not Found"})
                elif self.path == f"/repos/{fake.repo}/commits/{fake.commit_oid}":
                    self._send(
                        200,
                        {
                            "commit": {
                                "verification": {
                                    "verified": fake.verified,
                                    "reason": fake.verification_reason,
                                }
                            }
                        },
                    )
                else:
                    self._send(404, {"message": f"unexpected GET {self.path}"})

            def do_POST(self) -> None:  # noqa: N802
                payload = self._body()
                fake.requests.append(("POST", self.path, payload))
                if self.path == f"/repos/{fake.repo}/git/refs":
                    fake.ref_payload = payload
                    self._send(201, {"ref": payload["ref"]})
                elif self.path == "/graphql":
                    fake.graphql_input = payload["variables"]["input"]
                    self._send(
                        200,
                        {
                            "data": {
                                "createCommitOnBranch": {
                                    "commit": {
                                        "oid": fake.commit_oid,
                                        "url": "https://example.invalid/commit",
                                    },
                                    "ref": {
                                        "name": fake.graphql_input["branch"][
                                            "branchName"
                                        ]
                                    },
                                }
                            }
                        },
                    )
                elif self.path == f"/repos/{fake.repo}/pulls":
                    if fake.fail_pr_status is not None:
                        self._send(
                            fake.fail_pr_status, {"message": fake.fail_pr_message}
                        )
                        return
                    fake.pr_payload = payload
                    self._send(
                        201,
                        {
                            "number": 42,
                            "html_url": f"https://example.invalid/{fake.repo}/pull/42",
                        },
                    )
                else:
                    self._send(404, {"message": f"unexpected POST {self.path}"})

            def do_DELETE(self) -> None:  # noqa: N802
                payload = self._body()
                fake.requests.append(("DELETE", self.path, payload))
                if self.path.startswith(f"/repos/{fake.repo}/git/refs/heads/"):
                    fake.deleted_refs.append(self.path)
                    self._send(204)
                else:
                    self._send(404, {"message": f"unexpected DELETE {self.path}"})

        return Handler


def _expect_error(needle: str, fn) -> None:
    try:
        fn()
    except ReleasePrError as exc:
        if needle not in str(exc):
            raise AssertionError(f"expected {needle!r} in error {str(exc)!r}")
        return
    raise AssertionError(f"expected an error containing {needle!r}")


def run_self_test() -> None:
    repo = "xy8000/StatsBiker"
    base = "main"
    tag = "v0.1.2"
    branch = f"release/{tag}"
    main_sha = "a" * 40
    notes = "## Features\n\n- the thing"

    with tempfile.TemporaryDirectory(prefix="release-pr-selftest-") as tmp:
        root = Path(tmp)
        files = {}
        for name, text in {
            "Cargo.toml": "[workspace.package]\nversion = \"0.1.2\"\n",
            "Cargo.lock": "version = \"0.1.2\"\n",
            "CHANGELOG.md": "## 0.1.2\n",
            "ui/src/version.generated.ts": "export const VERSION = '0.1.2';\n",
        }.items():
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
            files[name] = path
        summary = root / "summary.md"

        fake = _FakeGitHub(repo, base, branch, main_sha).start()
        try:
            result = open_release_pr(
                repo=repo,
                base=base,
                branch=branch,
                tag=tag,
                main_sha=main_sha,
                notes=notes,
                files=[str(path) for path in files.values()],
                token="test-token",
                api_url=fake.url,
                summary_file=str(summary),
            )

            assert result == {
                "branch": branch,
                "commit": fake.commit_oid,
                "pr": "42",
                "pr_url": f"https://example.invalid/{repo}/pull/42",
            }, result
            assert fake.ref_payload == {
                "ref": f"refs/heads/{branch}",
                "sha": main_sha,
            }, fake.ref_payload
            commit_input = fake.graphql_input
            assert commit_input["branch"]["repositoryNameWithOwner"] == repo
            assert commit_input["branch"]["branchName"] == branch
            assert commit_input["expectedHeadOid"] == main_sha
            assert commit_input["message"]["headline"] == f"chore(release): {tag}"
            additions = {
                entry["path"]: base64.b64decode(entry["contents"])
                for entry in commit_input["fileChanges"]["additions"]
            }
            for path in files.values():
                assert additions[str(path)] == path.read_bytes(), path
            assert commit_input["fileChanges"]["deletions"] == []
            assert fake.pr_payload["title"] == f"chore(release): {tag}"
            assert fake.pr_payload["head"] == branch
            assert fake.pr_payload["base"] == base
            body = fake.pr_payload["body"]
            assert tag in body and notes in body
            assert f'git tag -s -m "{tag}" {tag} origin/main' in body
            assert "approval-required" in body
            summary_text = summary.read_text(encoding="utf-8")
            assert branch in summary_text and "pull/42" in summary_text
            # The commit was verified before the PR was created.
            order = [path for method, path, _ in fake.requests]
            verify_index = order.index(f"/repos/{repo}/commits/{fake.commit_oid}")
            pr_index = order.index(f"/repos/{repo}/pulls")
            assert verify_index < pr_index, order

            # A stale main SHA is refused before anything is written.
            _expect_error(
                "moved during the run",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch="release/v0.1.3",
                    tag="v0.1.3",
                    main_sha="c" * 40,
                    notes=notes,
                    files=[str(path) for path in files.values()],
                    token="test-token",
                    api_url=fake.url,
                ),
            )

            # An existing release branch is refused (an open PR or stale attempt).
            fake.branch_exists = True
            _expect_error(
                "already exists",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[str(path) for path in files.values()],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
            fake.branch_exists = False

            # An unsigned/unverified commit is refused: required_signatures
            # would reject the PR on main. The half-made branch is deleted so
            # the next dispatch is not blocked by "branch already exists".
            fake.verified = False
            fake.verification_reason = "unsigned"
            fake.deleted_refs.clear()
            _expect_error(
                "not a verified commit",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[str(path) for path in files.values()],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
            assert fake.deleted_refs == [
                f"/repos/{repo}/git/refs/heads/{branch}"
            ], fake.deleted_refs
            fake.verified = True

            # A token that may not open pull requests (the repository's
            # "Allow GitHub Actions to create and approve pull requests" is
            # off by default) gets the setting named, and the branch is cleaned
            # up again.
            fake.fail_pr_status = 403
            fake.deleted_refs.clear()
            _expect_error(
                "Allow GitHub Actions to create and approve pull requests",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[str(path) for path in files.values()],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
            assert fake.deleted_refs == [
                f"/repos/{repo}/git/refs/heads/{branch}"
            ], fake.deleted_refs
            fake.fail_pr_status = None

            # Argument validation.
            for bad_tag in ("0.1.2", "v0.1", "v0.1.2-rc1", "v01.2.3"):
                _expect_error(
                    "invalid --tag",
                    lambda bad_tag=bad_tag: open_release_pr(
                        repo=repo,
                        base=base,
                        branch=branch,
                        tag=bad_tag,
                        main_sha=main_sha,
                        notes=notes,
                        files=[str(path) for path in files.values()],
                        token="test-token",
                        api_url=fake.url,
                    ),
                )
            _expect_error(
                "no changed files",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
            _expect_error(
                "does not exist",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[str(root / "missing.txt")],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
            _expect_error(
                "duplicate --file",
                lambda: open_release_pr(
                    repo=repo,
                    base=base,
                    branch=branch,
                    tag=tag,
                    main_sha=main_sha,
                    notes=notes,
                    files=[str(files["Cargo.toml"]), str(files["Cargo.toml"])],
                    token="test-token",
                    api_url=fake.url,
                ),
            )
        finally:
            fake.stop()

    print("release-pr: self-test PASS")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", help="OWNER/REPO")
    parser.add_argument("--base", default="main", help="base branch (main)")
    parser.add_argument("--branch", help="release branch, release/vX.Y.Z")
    parser.add_argument("--tag", help="release tag, vX.Y.Z")
    parser.add_argument("--main-sha", help="commit sha of main the job checked out")
    parser.add_argument("--notes-file", help="release notes file for the PR body")
    parser.add_argument(
        "--file",
        action="append",
        default=[],
        help="changed file to include in the commit (repeatable)",
    )
    parser.add_argument("--api-url", default="https://api.github.com")
    parser.add_argument("--graphql-url", default=None)
    parser.add_argument("--summary-file", default=None)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        run_self_test()
        return 0

    missing = [
        name
        for name in ("repo", "branch", "tag", "main_sha", "notes_file")
        if not getattr(args, name)
    ]
    if missing:
        parser.error(
            "missing required options: "
            + ", ".join("--" + name.replace("_", "-") for name in missing)
        )
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        print(
            "release-pr: GH_TOKEN or GITHUB_TOKEN is not set",
            file=sys.stderr,
        )
        return 1
    try:
        notes = Path(args.notes_file).read_text(encoding="utf-8")
        result = open_release_pr(
            repo=args.repo,
            base=args.base,
            branch=args.branch,
            tag=args.tag,
            main_sha=args.main_sha,
            notes=notes,
            files=args.file,
            token=token,
            api_url=args.api_url,
            graphql_url=args.graphql_url,
            summary_file=args.summary_file,
        )
    except ReleasePrError as exc:
        print(f"release-pr: {exc}", file=sys.stderr)
        return 1
    except OSError as exc:
        print(f"release-pr: {exc}", file=sys.stderr)
        return 1
    for key in ("branch", "commit", "pr", "pr_url"):
        print(f"{key}={result[key]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
