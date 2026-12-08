#!/usr/bin/env python3
"""GoXLR ecosystem monitor: tracks upstream, active forks, competitor repos,
issues/PRs, firmware manifests, and Windows driver downloads.

Uses Python 3 standard library only so it runs identically on Windows, macOS,
Linux, and GitHub Actions without extra dependencies.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import json
import os
import ssl
import sys
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

USER_AGENT = "w1zardz-goxlr-ecosystem-monitor/1.0"
GITHUB_API = "https://api.github.com"


def utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def _build_ssl_context() -> ssl.SSLContext:
    ctx = ssl.create_default_context()
    try:
        import certifi  # type: ignore[import-not-found]

        ctx.load_verify_locations(cafile=certifi.where())
        return ctx
    except Exception:
        pass
    if os.name == "nt":
        git_bundle = Path(r"C:\Program Files\Git\mingw64\etc\ssl\certs\ca-bundle.crt")
        if git_bundle.is_file():
            try:
                ctx.load_verify_locations(cafile=str(git_bundle))
            except Exception:
                pass
    return ctx


class HttpClient:
    def __init__(self, token: str | None = None, timeout: int = 15) -> None:
        self.token = token.strip() if token else None
        self.timeout = timeout
        self._ssl_ctx = _build_ssl_context()

    def _headers(self, github: bool = False) -> dict[str, str]:
        headers = {"User-Agent": USER_AGENT}
        if github:
            headers["Accept"] = "application/vnd.github+json"
            if self.token:
                headers["Authorization"] = f"Bearer {self.token}"
        return headers

    def get_json(self, url: str) -> Any:
        req = urllib.request.Request(url, headers=self._headers(github=url.startswith(GITHUB_API)))
        with urllib.request.urlopen(req, timeout=self.timeout, context=self._ssl_ctx) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def get_text(self, url: str) -> str:
        req = urllib.request.Request(url, headers=self._headers(github=False))
        with urllib.request.urlopen(req, timeout=self.timeout, context=self._ssl_ctx) as resp:
            return resp.read().decode("utf-8", errors="replace")

    def head(self, url: str) -> dict[str, Any]:
        req = urllib.request.Request(url, headers=self._headers(github=False), method="HEAD")
        with urllib.request.urlopen(req, timeout=self.timeout, context=self._ssl_ctx) as resp:
            return {
                "status": resp.status,
                "content_length": resp.headers.get("Content-Length"),
                "last_modified": resp.headers.get("Last-Modified"),
                "etag": resp.headers.get("ETag"),
            }


def parse_firmware_manifest(xml_text: str) -> dict[str, Any]:
    root = ET.fromstring(xml_text)
    return {
        "full_version": root.attrib.get("version"),
        "mini_version": root.attrib.get("miniVersion"),
        "full_file": root.attrib.get("fwFullFileName"),
        "mini_file": root.attrib.get("fwMiniFileName"),
    }


def first_line(text: str | None) -> str:
    if not text:
        return ""
    return text.splitlines()[0].strip()


def fetch_upstream_and_fork(
    client: HttpClient, upstream: str, our_fork: str
) -> dict[str, Any]:
    up_meta = client.get_json(f"{GITHUB_API}/repos/{upstream}")
    up_branch = up_meta.get("default_branch", "main")
    up_head = client.get_json(f"{GITHUB_API}/repos/{upstream}/commits/{up_branch}")
    up_sha = up_head["sha"]

    latest_release = None
    try:
        rel = client.get_json(f"{GITHUB_API}/repos/{upstream}/releases/latest")
        latest_release = {
            "tag": rel.get("tag_name"),
            "name": rel.get("name"),
            "published_at": rel.get("published_at"),
        }
    except Exception:
        latest_release = None

    raw_issues = client.get_json(
        f"{GITHUB_API}/repos/{upstream}/issues?state=open&per_page=50"
    )
    open_issues = []
    open_prs = []
    for item in raw_issues:
        entry = {
            "number": item["number"],
            "title": item["title"],
            "author": item["user"]["login"],
            "created_at": item["created_at"],
            "updated_at": item["updated_at"],
            "comments": item.get("comments", 0),
            "url": item["html_url"],
        }
        if "pull_request" in item:
            open_prs.append(entry)
        else:
            open_issues.append(entry)

    fork_status: dict[str, Any] = {"repo": our_fork}
    try:
        fork_meta = client.get_json(f"{GITHUB_API}/repos/{our_fork}")
        fork_branch = fork_meta.get("default_branch", "main")
        fork_owner = our_fork.split("/", 1)[0]
        cmp = client.get_json(
            f"{GITHUB_API}/repos/{upstream}/compare/{up_sha}...{fork_owner}:{fork_branch}"
        )
        fork_status.update(
            {
                "default_branch": fork_branch,
                "ahead_by": cmp.get("ahead_by", 0),
                "behind_by": cmp.get("behind_by", 0),
                "pushed_at": fork_meta.get("pushed_at"),
            }
        )
    except Exception as exc:
        fork_status["error"] = str(exc)

    return {
        "repo": upstream,
        "default_branch": up_branch,
        "head_sha": up_sha,
        "head_date": up_head["commit"]["author"]["date"],
        "head_message": first_line(up_head["commit"]["message"]),
        "latest_release": latest_release,
        "open_issues": open_issues,
        "open_prs": open_prs,
        "our_fork": fork_status,
    }


def fetch_active_forks(
    client: HttpClient,
    upstream: str,
    upstream_sha: str,
    our_fork: str,
    cfg: dict[str, Any],
) -> list[dict[str, Any]]:
    max_forks = int(cfg.get("max_forks_to_fetch", 200))
    active_since = cfg.get("active_since", "2025-06-01")
    max_compare = int(cfg.get("max_forks_to_compare", 50))
    inspect_branches = bool(cfg.get("inspect_non_default_branches", True))

    forks: list[dict[str, Any]] = []
    page = 1
    while len(forks) < max_forks:
        per_page = min(100, max_forks - len(forks))
        batch = client.get_json(
            f"{GITHUB_API}/repos/{upstream}/forks?sort=newest&per_page={per_page}&page={page}"
        )
        if not batch:
            break
        forks.extend(batch)
        if len(batch) < per_page:
            break
        page += 1

    upstream_branch_shas = {upstream_sha}
    if inspect_branches:
        try:
            up_branches = client.get_json(f"{GITHUB_API}/repos/{upstream}/branches?per_page=100")
            upstream_branch_shas.update(b["commit"]["sha"] for b in up_branches)
        except Exception:
            pass

    candidates = [
        f
        for f in forks
        if f.get("full_name", "").lower() != our_fork.lower()
        and (
            (f.get("pushed_at") or "") >= active_since
            or int(f.get("open_issues_count", 0)) > 0
        )
    ]
    candidates.sort(key=lambda f: f.get("pushed_at") or "", reverse=True)

    def inspect_one(fork: dict[str, Any]) -> dict[str, Any] | None:
        owner = fork["owner"]["login"]
        default_branch = fork.get("default_branch", "main")
        branch_names = [default_branch]
        if inspect_branches:
            try:
                raw_branches = client.get_json(
                    f"{GITHUB_API}/repos/{fork['full_name']}/branches?per_page=50"
                )
                seen_shas: set[str] = set()
                branch_names = []
                for b in raw_branches:
                    sha = b["commit"]["sha"]
                    if sha in upstream_branch_shas or sha in seen_shas:
                        continue
                    seen_shas.add(sha)
                    branch_names.append(b["name"])
            except Exception:
                branch_names = [default_branch]

        best: dict[str, Any] | None = None
        ahead_branches: list[str] = []
        for branch in branch_names:
            encoded_ref = urllib.parse.quote(f"{owner}:{branch}", safe=":")
            try:
                cmp = client.get_json(
                    f"{GITHUB_API}/repos/{upstream}/compare/{upstream_sha}...{encoded_ref}"
                )
            except Exception:
                continue
            ahead = int(cmp.get("ahead_by", 0))
            if ahead <= 0:
                continue
            ahead_branches.append(f"{branch}(+{ahead})")
            if best is None or ahead > best["ahead_by"]:
                commits = [
                    {
                        "sha": c["sha"][:7],
                        "date": c["commit"]["author"]["date"],
                        "message": first_line(c["commit"]["message"]),
                    }
                    for c in cmp.get("commits", [])[-5:]
                ]
                best = {
                    "repo": fork["full_name"],
                    "url": fork["html_url"],
                    "branch": branch,
                    "pushed_at": fork.get("pushed_at"),
                    "ahead_by": ahead,
                    "behind_by": int(cmp.get("behind_by", 0)),
                    "recent_commits": commits,
                }
        if best is not None:
            best["ahead_branches"] = ahead_branches
        return best

    ahead_forks: list[dict[str, Any]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        for res in pool.map(inspect_one, candidates[:max_compare]):
            if res is not None:
                ahead_forks.append(res)
    return ahead_forks


def fetch_watched_repos(
    client: HttpClient, watched: list[dict[str, Any]]
) -> list[dict[str, Any]]:
    def fetch_one(item: dict[str, Any]) -> dict[str, Any]:
        repo = item["repo"]
        entry: dict[str, Any] = {
            "repo": repo,
            "category": item.get("category", "watched"),
            "notes": item.get("notes", ""),
        }
        try:
            meta = client.get_json(f"{GITHUB_API}/repos/{repo}")
            commits = client.get_json(f"{GITHUB_API}/repos/{repo}/commits?per_page=3")
            entry.update(
                {
                    "url": meta["html_url"],
                    "stars": meta.get("stargazers_count", 0),
                    "open_issues": meta.get("open_issues_count", 0),
                    "language": meta.get("language"),
                    "pushed_at": meta.get("pushed_at"),
                    "recent_commits": [
                        {
                            "sha": c["sha"][:7],
                            "date": c["commit"]["author"]["date"],
                            "message": first_line(c["commit"]["message"]),
                        }
                        for c in commits
                    ],
                }
            )
        except Exception as exc:
            entry["error"] = str(exc)
        return entry

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        return list(pool.map(fetch_one, watched))


def fetch_discovered_repos(
    client: HttpClient, queries: list[str], known_repos: set[str]
) -> list[dict[str, Any]]:
    discovered: list[dict[str, Any]] = []
    seen = {r.lower() for r in known_repos}
    for query in queries:
        encoded = urllib.parse.quote(query)
        try:
            data = client.get_json(
                f"{GITHUB_API}/search/repositories?q={encoded}&sort=updated&per_page=20"
            )
        except Exception:
            continue
        for item in data.get("items", []):
            full = item["full_name"]
            if full.lower() in seen:
                continue
            seen.add(full.lower())
            discovered.append(
                {
                    "repo": full,
                    "url": item["html_url"],
                    "stars": item.get("stargazers_count", 0),
                    "language": item.get("language"),
                    "pushed_at": item.get("pushed_at"),
                    "description": (item.get("description") or "").strip(),
                }
            )
    discovered.sort(key=lambda r: r.get("pushed_at") or "", reverse=True)
    return discovered[:15]


def fetch_firmware_and_drivers(
    client: HttpClient,
    manifests: list[dict[str, str]],
    drivers: list[dict[str, str]],
) -> dict[str, Any]:
    fw_results = []
    for item in manifests:
        entry: dict[str, Any] = {"name": item["name"], "url": item["url"]}
        try:
            xml_text = client.get_text(item["url"])
            entry.update(parse_firmware_manifest(xml_text))
        except Exception as exc:
            entry["error"] = str(exc)
        fw_results.append(entry)

    drv_results = []
    for item in drivers:
        entry = {"name": item["name"], "url": item["url"]}
        try:
            entry.update(client.head(item["url"]))
        except Exception as exc:
            entry["error"] = str(exc)
        drv_results.append(entry)

    return {"firmware": fw_results, "drivers": drv_results}


def compute_changes(previous: dict[str, Any] | None, current: dict[str, Any]) -> list[str]:
    if not previous:
        return ["Initial ecosystem baseline captured."]

    changes: list[str] = []

    prev_up = previous.get("upstream", {})
    curr_up = current.get("upstream", {})
    if prev_up.get("head_sha") != curr_up.get("head_sha"):
        changes.append(
            f"Upstream main moved: {str(prev_up.get('head_sha'))[:7]} -> {str(curr_up.get('head_sha'))[:7]} ({curr_up.get('head_message')})"
        )

    prev_rel = (prev_up.get("latest_release") or {}).get("tag")
    curr_rel = (curr_up.get("latest_release") or {}).get("tag")
    if prev_rel != curr_rel:
        changes.append(f"Upstream release changed: {prev_rel} -> {curr_rel}")

    prev_issue_nums = {i["number"] for i in prev_up.get("open_issues", [])}
    for issue in curr_up.get("open_issues", []):
        if issue["number"] not in prev_issue_nums:
            changes.append(f"New upstream issue #{issue['number']}: {issue['title']}")

    prev_pr_nums = {p["number"] for p in prev_up.get("open_prs", [])}
    for pr in curr_up.get("open_prs", []):
        if pr["number"] not in prev_pr_nums:
            changes.append(f"New upstream PR #{pr['number']}: {pr['title']}")

    prev_forks = {f["repo"]: f.get("pushed_at") for f in previous.get("active_forks", [])}
    for fork in current.get("active_forks", []):
        if prev_forks.get(fork["repo"]) != fork.get("pushed_at"):
            latest = fork["recent_commits"][-1]["message"] if fork.get("recent_commits") else ""
            changes.append(
                f"Active fork updated: {fork['repo']} (+{fork['ahead_by']} ahead) — {latest}"
            )

    prev_watched = {
        w["repo"]: (w.get("recent_commits") or [{}])[0].get("sha")
        for w in previous.get("watched_repos", [])
    }
    for w in current.get("watched_repos", []):
        head_sha = (w.get("recent_commits") or [{}])[0].get("sha")
        if head_sha and prev_watched.get(w["repo"]) != head_sha:
            msg = w["recent_commits"][0]["message"]
            changes.append(f"Watched repo updated: {w['repo']} ({head_sha}) — {msg}")

    prev_fw = {
        f["name"]: (f.get("full_version"), f.get("mini_version"))
        for f in previous.get("feeds", {}).get("firmware", [])
    }
    for f in current.get("feeds", {}).get("firmware", []):
        key = (f.get("full_version"), f.get("mini_version"))
        if prev_fw.get(f["name"]) != key:
            changes.append(
                f"Firmware manifest [{f['name']}] changed: Full={key[0]}, Mini={key[1]}"
            )

    prev_drv = {
        d["name"]: (d.get("content_length"), d.get("last_modified"))
        for d in previous.get("feeds", {}).get("drivers", [])
    }
    for d in current.get("feeds", {}).get("drivers", []):
        key = (d.get("content_length"), d.get("last_modified"))
        if prev_drv.get(d["name"]) != key:
            changes.append(
                f"Driver download [{d['name']}] changed: len={key[0]}, modified={key[1]}"
            )

    return changes


def render_markdown(snapshot: dict[str, Any], changes: list[str]) -> str:
    up = snapshot["upstream"]
    fork = up.get("our_fork", {})
    rel = up.get("latest_release") or {}

    lines: list[str] = [
        "# GoXLR Ecosystem Monitor Report",
        "",
        f"Updated (UTC): `{snapshot['generated_at']}`",
        "",
        "## Changes Since Previous Run",
        "",
    ]
    if changes:
        for ch in changes:
            lines.append(f"- {ch}")
    else:
        lines.append("- No new commits, releases, issues, PRs, or driver/firmware updates detected.")

    lines.extend(
        [
            "",
            "## Upstream vs Our Fork",
            "",
            f"- **Upstream:** `{up['repo']}` (`{up['default_branch']}` @ `{up['head_sha'][:7]}`, {up['head_date']}): {up['head_message']}",
            f"- **Latest Release:** `{rel.get('tag', 'n/a')}` ({rel.get('published_at', 'n/a')})",
            f"- **Our Fork:** `{fork.get('repo')}` — ahead `{fork.get('ahead_by', '?')}`, behind `{fork.get('behind_by', '?')}`",
            "",
            "### Open Upstream PRs",
            "",
        ]
    )
    if up["open_prs"]:
        lines.append("| # | Author | Updated | Title |")
        lines.append("|---:|---|---|---|")
        for pr in up["open_prs"]:
            lines.append(
                f"| [#{pr['number']}]({pr['url']}) | `{pr['author']}` | {pr['updated_at'][:10]} | {pr['title']} |"
            )
    else:
        lines.append("_None._")

    lines.extend(["", "### Open Upstream Issues", ""])
    if up["open_issues"]:
        lines.append("| # | Author | Updated | Comments | Title |")
        lines.append("|---:|---|---|---:|---|")
        for issue in up["open_issues"]:
            lines.append(
                f"| [#{issue['number']}]({issue['url']}) | `{issue['author']}` | {issue['updated_at'][:10]} | {issue['comments']} | {issue['title']} |"
            )
    else:
        lines.append("_None._")

    lines.extend(["", "## Driver & Firmware Feeds", "", "| Feed | Details |", "|---|---|"])
    for fw in snapshot["feeds"]["firmware"]:
        if "error" in fw:
            lines.append(f"| Firmware `{fw['name']}` | Error: `{fw['error']}` |")
        else:
            lines.append(
                f"| Firmware `{fw['name']}` | Full `{fw.get('full_version')}`, Mini `{fw.get('mini_version')}` |"
            )
    for drv in snapshot["feeds"]["drivers"]:
        if "error" in drv:
            lines.append(f"| {drv['name']} | Error: `{drv['error']}` |")
        else:
            lines.append(
                f"| {drv['name']} | HTTP `{drv.get('status')}`, `{drv.get('content_length')}` bytes, `{drv.get('last_modified')}` |"
            )

    lines.extend(["", "## Active Forks Ahead of Upstream", ""])
    if snapshot["active_forks"]:
        lines.append("| Fork | Top Branch | Ahead / Behind | Last Push | Latest Commit |")
        lines.append("|---|---|---:|---|---|")
        for f in snapshot["active_forks"]:
            latest = f["recent_commits"][-1]["message"] if f.get("recent_commits") else ""
            branch_label = f"`{f['branch']}`"
            extra = len(f.get("ahead_branches") or [])
            if extra > 1:
                branch_label = f"`{f['branch']}` (+{extra - 1} more)"
            lines.append(
                f"| [{f['repo']}]({f['url']}) | {branch_label} | +{f['ahead_by']} / -{f['behind_by']} | {(f.get('pushed_at') or '')[:10]} | {latest} |"
            )
    else:
        lines.append("_No active forks ahead of upstream._")

    lines.extend(
        [
            "",
            "## Watched Companion & Competitor Repositories",
            "",
            "| Repository | Category | Last Push | Latest Commit |",
            "|---|---|---|---|",
        ]
    )
    for w in snapshot["watched_repos"]:
        if "error" in w:
            lines.append(f"| `{w['repo']}` | {w['category']} | — | Error: `{w['error']}` |")
        else:
            latest = w["recent_commits"][0]["message"] if w.get("recent_commits") else ""
            lines.append(
                f"| [{w['repo']}]({w['url']}) | {w['category']} | {(w.get('pushed_at') or '')[:10]} | {latest} |"
            )

    lines.extend(["", "## Newly Discovered Active GoXLR Repositories", ""])
    if snapshot["discovered_repos"]:
        lines.append("| Repository | Lang | Stars | Last Push | Description |")
        lines.append("|---|---|---:|---|---|")
        for d in snapshot["discovered_repos"]:
            desc = d["description"].replace("|", "\\|")[:120]
            lines.append(
                f"| [{d['repo']}]({d['url']}) | {d.get('language') or '—'} | {d.get('stars', 0)} | {(d.get('pushed_at') or '')[:10]} | {desc} |"
            )
    else:
        lines.append("_None beyond the watchlist._")

    lines.append("")
    return "\n".join(lines)


def run_monitor(
    watchlist_path: Path,
    json_out: Path,
    md_out: Path,
    token: str | None = None,
) -> tuple[dict[str, Any], list[str]]:
    cfg = json.loads(watchlist_path.read_text(encoding="utf-8"))
    previous = None
    if json_out.exists():
        try:
            previous = json.loads(json_out.read_text(encoding="utf-8"))
        except Exception:
            previous = None

    client = HttpClient(token=token)
    upstream_data = fetch_upstream_and_fork(client, cfg["upstream_repo"], cfg["our_fork"])
    active_forks = fetch_active_forks(
        client,
        cfg["upstream_repo"],
        upstream_data["head_sha"],
        cfg["our_fork"],
        cfg.get("fork_scan", {}),
    )
    watched_repos = fetch_watched_repos(client, cfg.get("watched_repos", []))

    known = {cfg["upstream_repo"], cfg["our_fork"]}
    known.update(item["repo"] for item in cfg.get("watched_repos", []))
    known.update(f["repo"] for f in active_forks)
    discovered = fetch_discovered_repos(client, cfg.get("github_search_queries", []), known)
    feeds = fetch_firmware_and_drivers(
        client, cfg.get("firmware_manifests", []), cfg.get("driver_downloads", [])
    )

    snapshot = {
        "generated_at": utc_now_iso(),
        "upstream": upstream_data,
        "active_forks": active_forks,
        "watched_repos": watched_repos,
        "discovered_repos": discovered,
        "feeds": feeds,
    }
    changes = compute_changes(previous, snapshot)
    markdown = render_markdown(snapshot, changes)

    json_out.parent.mkdir(parents=True, exist_ok=True)
    md_out.parent.mkdir(parents=True, exist_ok=True)
    json_out.write_text(json.dumps(snapshot, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    md_out.write_text(markdown, encoding="utf-8")

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as fh:
            fh.write(markdown)
            fh.write("\n")

    return snapshot, changes


def main(argv: list[str] | None = None) -> int:
    repo_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Monitor GoXLR ecosystem repositories and feeds.")
    parser.add_argument(
        "--watchlist",
        type=Path,
        default=repo_root / "scripts" / "ecosystem-watchlist.json",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=repo_root / "docs" / "ecosystem-status.json",
    )
    parser.add_argument(
        "--md-out",
        type=Path,
        default=repo_root / "docs" / "ECOSYSTEM-REPORT.md",
    )
    parser.add_argument(
        "--fail-on-changes",
        action="store_true",
        help="Exit with code 2 when ecosystem changes are detected.",
    )
    args = parser.parse_args(argv)

    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    snapshot, changes = run_monitor(args.watchlist, args.json_out, args.md_out, token=token)

    print(
        f"GoXLR ecosystem scan complete: {len(snapshot['active_forks'])} active forks ahead, "
        f"{len(snapshot['watched_repos'])} watched repos, {len(snapshot['discovered_repos'])} newly discovered, "
        f"{len(changes)} change(s)."
    )
    for ch in changes:
        print(f"  * {ch}")

    if args.fail_on_changes and changes:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
