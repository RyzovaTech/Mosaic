# Restart readiness and critical path

The native menu stabilization passed all 6 checks on PR #24 (run 47264841999), and #24 merged as d42074921d4c325dd6a2c7e4ce4570fbd8d7e337. PR #25, #26 and #27 all passed their full sequential seven-editor gate, then failed at the initial fresh-process topology assertion. Logs show host map_state=0 and no visible top-level windows immediately after layout publication. This is an ordering race in the test startup, not evidence that native file opening failed.

Wait for the actual native host to become viewable before topology assertions. Keep the single-window/focus/content/clean-exit assertions intact. Add an early fresh-process restart gate using the saved original Photo/Film menu-preflight fixtures before compiling five remaining peers. Preserve the full seven-workspace run and its original subsequent restart gate. No upstream source, native capability or acceptance assertion removed. No compiled artifact publication.

Prior failures: 47264862476, 47264954547, 47265037571. New runtime verification required.

On #27, the existing Photo/Film live-file and auto-restore acceptance sequence is also moved ahead of the remaining five builds. Its assertions and markers are unchanged; the later full seven-editor and lifecycle gates still run.