# Mosaic independent QA handoff — proposed Astra Dot or human tester

Status: not executed. No compatible installer or Dot session has been provisioned here. Test the exact candidate SHA and platform only in a controlled isolated environment, using disposable synthetic creative documents. Do not use real user files, private accounts, secrets or unrelated machine data. No developer write, deployment or merge permissions. A human reviewer remains accountable.

## Before testing
- Record candidate SHA, candidate evidence run, operating system, hardware/VM, available RAM, install/start method and package hash if an actual package exists.
- If only the private Linux/X11 synthetic fixture is available, report that scope explicitly. Do not substitute the old metadata-only default application for the native integration host or claim ordinary user installation works.
- Verify read-only access to test instructions and writable disposable test directory; stop if data boundaries are unclear.

## Acceptance tasks
1. Fresh startup and lazy engine initialization; navigation across all seven original engines. Record which actual UI/controls are usable.
2. Create, edit, save, reopen and close a synthetic native document per engine. Test cancel, dirty close and save failure only in disposable files.
3. Universal Project, shared assets, search, pins/recent inspections and standalone mode. Mark unavailable operations blocked.
4. Explicit Photo-to-Film link, pause/resume, missing source, snapshot/independent, retained content. Other routes must be reported as unsupported unless actually qualified.
5. Split Photo/Film, resize and switch focus, test keyboard isolation, return to single without closing.
6. Output saved PNGs, create checkpoints, restore copy, verify original bytes unchanged. No destructive tests on non-fixture data.
7. Low-resource mode, seven-engine session retention, observed responsiveness and crashes. Do not invent FPS or RAM reductions.
8. Look for duplicate chrome, confusing flows, inaccessible controls, unexpected network/account demands, missing notices and inconsistent branding.

## Report schema
For each task: PASS / FAIL / BLOCKED / NOT RUN; exact steps, expected/actual, platform and candidate SHA, sanitized screenshots/logs when authorized, severity, reproducibility, data loss/security concern and suggested improvement. Record unavailable features separately. A PASS requires direct observation, not source inference. Stop and escalate potential data loss, privacy or security problems. No automatic issue creation containing private data. No release approval by the tester. Founder reviews findings and decides next scope.
