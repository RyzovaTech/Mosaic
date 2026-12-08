# M.10.1–M.10.10 — source release architecture

Status: experimental source candidate workflow only. No public release, installer, tag or new upstream engine is published by this phase. The current Cargo workspace version remains 0.1.0. The original seven exact source trees and locked dependencies remain unchanged.

| Phase | Initial scope |
|---|---|
| M10.1 | Existing exact commit/tree inventory retained; verify against actual Git subtrees |
| M10.2 | Read-only seven-repository upstream HEAD detection, unknown is not up-to-date |
| M10.3 | Existing frontend, source pin, dependency and native runtime contracts remain mandatory |
| M10.4 | Explicit single-engine reviewed commit/tree preparation with isolated temporary Git index; local unreferenced candidate commit only |
| M10.5 | Derived source-candidate version 0.1.0-dev.g<12-char commit>; no public semver bump |
| M10.6 | First-parent change log (max 100) and explicit upstream pin changes |
| M10.7 | Exact-commit latest CI run/job/required-step validation from GitHub API |
| M10.8 | Previously tested exact ancestor source rollback evidence; no automatic rollback |
| M10.9 | Independent QA handoff and human approval remain separate requirements |
| M10.10 | Offline evidence/subtree tests on source inventory CI, existing full native regression preserved |

## Detect and review

After this workflow reaches the default branch, manually dispatch **Mosaic release evidence (no publication)** with mode detect. It uses GitHub read-only API calls to compare each known upstream default HEAD commit and tree with the current inventory. Changed is not necessarily ahead; ancestry, release notes, source diff, license/NOTICE, restricted brand assets, third-party licenses, dependencies, and adapter compatibility require review. Unknown is a failed scan, not a clean bill. No remote upstream content is executed or automatically imported.

## Prepare a source update

Use a trusted clean local clone, not a user workspace. Record a reviewed exact upstream commit and Git tree, then run:

    python3 scripts/prepare_upstream_candidate.py --base <exact-current-commit> --engine photocraft --commit <reviewed-upstream-sha> --tree <reviewed-tree-sha>

The script verifies the current seven pins and exact fetched commit/tree, rejects nested gitlinks and possible LFS pointers, checks required source files and declared license, then writes a local Git object using a temporary index. It does not touch the working tree or branch, execute engine code, push or merge. Fetch updates the local object database. Inspect the returned commit with git show and git diff. Review changes to audited seams, dependency licenses, assets, native file format compatibility, and locked inputs. Update frontend and dependency evidence in the candidate when genuinely required. Do not weaken existing tests merely to make new upstream pass. If approved for testing, create a new phase-upstream/<engine>-<short-sha> branch at the candidate, push and open a PR; full accelerated CI automatically runs on phase-* branches. Do not merge until exact head/base, required checks and actual runtime markers pass. Never force-push main. Repeat per engine or deliberately review a combined batch.

## Candidate evidence and rollback

The manual workflow's candidate mode accepts an exact earlier ancestor SHA with its own successful three workflow inventories. It verifies the checked-out candidate against the latest same-commit runs, eight native build jobs and final artifact/integration/source-audit steps, two locked shell jobs and source inventory. It requires cached/cold matrix mode evidence, not sequential fallback. The receipt is a read-only JSON report, not cryptographic attestation, reproducible binary guarantee, release approval or proof of user safety. A missing/skipped/failed job, newer failing run, wrong commit, missing ancestor or unavailable API fails closed. The API report relies on the actual scripts in the reviewed checkout; maintainers must separately inspect logs/required runtime markers and workflow diffs. The 14-day artifact is evidence, not an installer.

Use the previous verified source commit to rebuild a rollback candidate on a new branch; do not reset main or silently roll back user data. Verify compatibility with any files created by newer versions. No downloadable previous binary or automatic migration rollback is provided. Revalidate all release checks after any source change.

## Production gates

Experimental source evidence is not public-release readiness. M2 real user files, platform-native dialogs, clipboard/IME and default host migration; all-seven link/export/import coverage; real project reopen and durable recovery; branding, legal notices and license audit; signed native installers, platform/low-resource testing; independent QA and explicit founder approval remain. See [independent QA handoff](m10-independent-qa.md). No approval may be inferred from CI or AI-generated reports.
