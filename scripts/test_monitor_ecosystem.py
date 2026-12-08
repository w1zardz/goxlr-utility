import unittest

from monitor_ecosystem import compute_changes, parse_firmware_manifest, render_markdown


SAMPLE_MANIFEST = """<?xml version="1.0" encoding="UTF-8"?>
<UpdateManifest
    version="1.4.3.110"
    miniVersion="1.2.1.49"
    fwFullFileName="GoXLR-firmware-1.4.3.110.bin"
    fwMiniFileName="GoXLR-firmware-mini-1.2.1.49.bin" />
"""


def make_snapshot(head_sha="aaaaaaa", fw_full="1.4.3.110", fork_pushed="2026-12-01T00:00:00Z"):
    return {
        "generated_at": "2026-12-08T19:00:00Z",
        "upstream": {
            "repo": "GoXLR-on-Linux/goxlr-utility",
            "default_branch": "main",
            "head_sha": head_sha,
            "head_date": "2026-09-18T16:44:03Z",
            "head_message": "Merge pull request #269",
            "latest_release": {
                "tag": "v1.2.4",
                "name": "1.2.4",
                "published_at": "2026-02-23T23:11:23Z",
            },
            "open_issues": [
                {
                    "number": 273,
                    "title": "Sampler restart during flush",
                    "author": "tester",
                    "created_at": "2026-11-14T00:00:00Z",
                    "updated_at": "2026-11-14T00:00:00Z",
                    "comments": 0,
                    "url": "https://github.com/GoXLR-on-Linux/goxlr-utility/issues/273",
                }
            ],
            "open_prs": [],
            "our_fork": {
                "repo": "w1zardz/goxlr-utility",
                "default_branch": "main",
                "ahead_by": 2,
                "behind_by": 0,
            },
        },
        "active_forks": [
            {
                "repo": "example/fork",
                "url": "https://github.com/example/fork",
                "branch": "main",
                "pushed_at": fork_pushed,
                "ahead_by": 3,
                "behind_by": 0,
                "recent_commits": [
                    {"sha": "1234567", "date": fork_pushed, "message": "Fix USB bug"}
                ],
            }
        ],
        "watched_repos": [
            {
                "repo": "Skolastico/SlopXLR",
                "category": "competitor_fork",
                "url": "https://github.com/Skolastico/SlopXLR",
                "pushed_at": "2026-12-07T18:21:58Z",
                "recent_commits": [
                    {"sha": "76b73dd", "date": "2026-12-07T18:21:58Z", "message": "Security fix"}
                ],
            }
        ],
        "discovered_repos": [],
        "feeds": {
            "firmware": [
                {
                    "name": "stable",
                    "url": "https://example.invalid/manifest.xml",
                    "full_version": fw_full,
                    "mini_version": "1.2.1.49",
                }
            ],
            "drivers": [
                {
                    "name": "Driver 5.57",
                    "url": "https://example.invalid/driver.zip",
                    "status": 200,
                    "content_length": "4278628",
                    "last_modified": "Wed, 21 Jan 2026 19:08:01 GMT",
                }
            ],
        },
    }


class MonitorEcosystemTests(unittest.TestCase):
    def test_parse_firmware_manifest_extracts_versions(self):
        parsed = parse_firmware_manifest(SAMPLE_MANIFEST)
        self.assertEqual(parsed["full_version"], "1.4.3.110")
        self.assertEqual(parsed["mini_version"], "1.2.1.49")
        self.assertEqual(parsed["full_file"], "GoXLR-firmware-1.4.3.110.bin")

    def test_compute_changes_is_empty_when_unchanged(self):
        snap = make_snapshot()
        self.assertEqual(compute_changes(snap, snap), [])

    def test_compute_changes_detects_upstream_fork_and_firmware_updates(self):
        prev = make_snapshot()
        curr = make_snapshot(
            head_sha="bbbbbbb",
            fw_full="1.4.4.0",
            fork_pushed="2026-12-08T12:00:00Z",
        )
        changes = compute_changes(prev, curr)
        self.assertEqual(len(changes), 3)
        self.assertTrue(any("Upstream main moved" in c for c in changes))
        self.assertTrue(any("Active fork updated" in c for c in changes))
        self.assertTrue(any("Firmware manifest [stable] changed" in c for c in changes))

    def test_render_markdown_includes_sections_and_changes(self):
        snap = make_snapshot()
        md = render_markdown(snap, ["Upstream main moved: aaaaaaa -> bbbbbbb"])
        self.assertIn("# GoXLR Ecosystem Monitor Report", md)
        self.assertIn("Upstream main moved: aaaaaaa -> bbbbbbb", md)
        self.assertIn("Skolastico/SlopXLR", md)
        self.assertIn("1.4.3.110", md)


if __name__ == "__main__":
    unittest.main()
