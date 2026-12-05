# Native restart acceptance

The existing private X11 test already checks same-process save and reopen using fixture files. This follow-up closes the real host and both original editor processes, starts a new X11 display with fresh host and peer profiles, opens Photo and Film through the real workspace chooser, and checks the reopened Photo pixels and Film marker across three tab-switch cycles. It also checks clean state, one visible top-level, native focus, and clean exit. Only fixed synthetic documents and the expected Photo pixels cross the process boundary.

This is explicit workspace re-entry through the chooser, not automatic restoration of open tabs. The experimental host constructs an empty chrome at startup; it has no durable workspace registry. Automatic tab/session restoration, user-document admission, unsaved recovery, and real file dialogs remain separate and are not certified by this gate.
