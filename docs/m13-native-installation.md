# M.13 first batch — internal native installation and lifecycle

This is a local **synthetic QA-only** Linux x86-64 staging/launch path, not a public beta, system installer or production user-file editor. The earlier default worker application remains unchanged. The original seven editor source trees and lockfiles remain exact. M11 distribution is blocked; do not distribute staged files, publish archives or assume rights cleared. Astra's M12 admission report identified a missing authorized GUI environment, not a product defect. No Dot environment is provisioned here.

## Local developer staging

In a trusted, owner-authorized isolated Ubuntu 24.04-compatible QA machine, check out the exact candidate and provision the existing native CI runtime dependencies. Build the eight binaries locally using the existing locked build procedure, or use the existing same-run artifact verifier (with exact source checkout and run ID) on authorized internally staged inputs. Do not obtain or run untrusted binaries. The staging tool records local checksums and source identity but cannot attest that arbitrary input bytes originated from that commit. Existing source/CI verification is separate.

Use a fresh private directory for the local session. The destination package must not exist; the input binary directory must contain exactly host, photocraft, vectorcraft, filmcraft, effectcraft, lightcraft, designcraft, pdfcraft.

    commit=$(git rev-parse HEAD)
    python3 scripts/qa_install.py stage --bins /trusted/verified-native --package /private/mosaic-qa --commit "$commit" --acknowledge-internal
    python3 /private/mosaic-qa/launch.py check --package /private/mosaic-qa --commit "$commit" --acknowledge-internal
    mkdir -m 700 /private/mosaic-session
    MOSAIC_PRIVATE_XVFB=1 xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" python3 /private/mosaic-qa/launch.py launch --package /private/mosaic-qa --session /private/mosaic-session --commit "$commit" --acknowledge-internal

For interactive viewing, use an already authorized isolated X11 display without a window manager, with an approved private view/input path. The headless xvfb-run command by itself does not provide GUI access to a Dot. The environment flag is an operator assertion, not isolation enforcement. Use a disposable VM with no real user files or credentials, and control network/clipboard/file access externally. The existing fixture host/peer IPC, fixed synthetic document creation, assert-based errors and abort cleanup are not production sandboxing. The launcher uses fresh profiles, checks binary hashes/ELF format/loader dependencies and preserves session files; it never deletes them or installs system-wide. Failed incomplete staging can remain and must be reviewed rather than overwritten. No signing or archive extraction. Source NOTICE and selected upstream license/brand/icon files included for internal evidence only, not a complete distribution bundle.

## Native close boundary

The local installed preview shows Close empty workspace and Exit preview. Photo, Vector, Design and PDF support a native tab snapshot; peer must confirm **no dirty documents, no open native document IDs, no active native document** in the command frame. Dirty or open documents refuse; unavailable tab projection refuses. Save/close through the original editor first. Film, Effects and Light are not qualified for this control. Pending/split/overlay sessions cannot start close. No implicit save/discard or force close added; native exit and clean acknowledgment required. Exit preview only with no live peers. Existing synthetic command/abort policy remains; no general real-user-file guarantees. Runtime test qualifies Photo only: dirty refusal, saved-but-open refusal, explicit internal preview Close saved Photo document action (original native close command), empty-session close, preserved saved bytes and clean host exit via actual staged launcher.

## Remaining M13 phases

- Complete per-engine close/idle and uncertain-exit handling; replace assertion/kill-based fixture lifecycle and private command channel.
- Real native picker, document admission, save/update/reopen and crash recovery for actual user files; clipboard/IME, default host migration.
- Platform-neutral native host architecture and Windows/macOS validation; Linux normal desktop/window-manager integration.
- Qualified all-engine links and export, persistent project reopening, independent GUI QA and release-specific SBOM/notice/asset review.
- Native OS installation, signing, upgrade/uninstall, rollback and legal clearance before public beta. No production installers or public release in this batch.

CI retains all prior gates and adds local package integrity tests plus actual installed Linux preview native close test. No new public binary artifact uploads.

## CI follow-up

Run 48240972328 failed only the new positive package structure test: pathlib mkdir(parents=True, mode=0o700) gave an intermediate notices directory default permissions. The checker correctly refused it. The real stager already creates each intermediate directory explicitly with mode 0700. Match that layout in the test fixture and add a negative test for a 0755 intermediate directory. No package validation relaxation, source pin, binary, runtime assertion, or workflow change. Fresh CI is required.

## Installed Photo close regression follow-up

Run 48241442073 built all eight binaries and passed the previous native gates, local staging and integrity; the installed Photo test timed out after Ctrl+W with the native document still not confirmed closed. The shortcut failure is unresolved, not waived as a keyboard pass. Exercise the original visible File > Close menu using the existing bounded visual locator and real pointer input instead for the M13 workspace-close gate. Require the original empty native tab projection, byte-for-byte preservation of the saved synthetic document, clean peer acknowledgment and clean host exit. No fixture close, synthetic tab record or forced exit substitutes for the original UI action. Independently qualify the keyboard shortcut before broader beta readiness. New CI evidence is required.

## Installed close second follow-up

Run 48252366789 passed all eight builds, prior native gates and local integrity, but timed out locating the original File > Close row. Both original Ctrl+W and File-menu close interactions remain unqualified in this installed context. Do not claim either passed. Add a separate, explicit internal preview **Close saved Photo document** control. The peer rechecks dirty state, single active native document, exact synthetic saved path, and actual original native command outcome; no implicit save or discard. The test exercises the visible Mosaic control, dirty refusal, empty-session refusal, actual empty tab projection, same live workspace, saved bytes preservation, separate workspace close and clean host exit. This is a new narrowly scoped UI action, not evidence that original editor keyboard/menu actions work. Broader beta remains blocked on those interactions and the existing M11 restrictions.

## Installed terminal-click regression follow-up

Run 48260611070 passed all eight builds, the previous native gates, local staging/integrity, the new Photo document-close assertions, and clean native peer/host exit. The test nevertheless failed with `host exited early: 0` while awaiting a post-release frame from an already closed host. Keep all normal click frame checks. For the actual Exit preview button only, require stable layout, hit target, observed press, actual XTEST release, a fresh button-specific host admission record, zero process exit, clean host exit record, and unchanged saved bytes after exit. No generic early-exit allowance, no automatic exit, no change to native close guards. Full fresh CI is required. Original editor keyboard/menu close interactions remain unresolved.

## M13B.1 — installed native document lifecycle expansion (candidate)

The visible internal preview Close saved native document action now admits Photo, Vector, Design and PDF. Each peer independently checks the native dirty state, exact single active document, expected synthetic saved path and real empty session after close. Vector, Design and PDF use their existing native close APIs and refuse missing, symlinked, hardlinked, empty or oversized fixture files. PDF missing session entries fail closed. The installed regression extends the existing Photo gate with native edit/save fixtures and actual UI clicks for unsaved/dirty refusal, clean-but-open workspace refusal, document close, empty-session refusal and workspace shutdown, with byte preservation through final host exit. The additional edit/save IPC is only for the isolated synthetic test marker; this is not a user-facing save picker. Design native Save As remains fixture-only. Original source trees are unchanged. Film, Effects and Light have project/catalog lifecycle semantics and remain unsupported in this installed close control; do not invent tab identities. Original Photo shortcut/menu close, real document picker, arbitrary user-file handling, uncertainty handling and M11 release rights remain unresolved. No public distribution or beta approval. Fresh CI required.

## M13B.2 — installed native project and catalog shutdown (candidate)

Film and Effects now expose an explicit Close saved project and workspace action. The adapter checks the clean native revision, exact private saved project path, regular single-link bounded file, and listed native background jobs before invoking the actual original close command. Film never requests force. Effects needs the wrapper dirty guard because its command directly replaces the project. Both require a pathless clean reset and native clean peer exit. Light exposes Flush catalog and close workspace: it checks the actual on-disk private library path and known unsaved persistence errors, invokes native journal/snapshot close, and keeps the lock until peer destruction. It does not model a catalog as a document or claim no disk writes on close. Existing renderer shutdown remains required. CI extends the installed gate with real project edit/save, unsaved and dirty refusal, preserved bytes through host exit, catalog persist/reopen validation, final catalog snapshot and owner-note removal. Light is autosaving: no fabricated dirty state or persistence-fault injection is claimed. All existing gates retained; only outer installed suite budget increases for three additional engines. These checks cover synthetic fixtures, not arbitrary projects, complete background-work coverage, crash-safe handling or production authorization. Fresh CI required. M11 and original Photo menu/shortcut blockers unchanged.
