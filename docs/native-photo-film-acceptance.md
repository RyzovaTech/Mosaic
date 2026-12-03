# PhotoCraft and FilmCraft original UI acceptance

## Automated private Linux/X11 gate

The seven-editor proof now adds three alternating PhotoCraft/FilmCraft cycles after resize. Each tab switch must put X11 focus on the active child and keep exactly one visible top-level window. XTEST invokes the original Edit > Undo and Redo commands using the original keyboard bindings. Read-only probes observe PhotoCraft pixels and FilmCraft's actual active-sequence marker. Each cycle checks restored unsaved state; the existing workspace, save/reopen and clean-exit checks remain mandatory. This verifies native commands, **not pointer interaction with visible menus**.

## Remaining visible-menu evidence

On a private Linux/X11 display, start the real Mosaic composition host with the original locked PhotoCraft and FilmCraft peers and disposable fixture documents only. In each editor click its visible Edit menu and Undo/Redo using the pointer, with no direct engine or fixture edit command for undo/redo. Repeat across three tab cycles; record the active/focused child, visible menu placement within the host, Photo pixel change, Film marker removal/restoration and any persistent selection or zoom that was deliberately set. Confirm keyboard focus returns to each editor after its menu closes and the other document remains unchanged. Record failure distinctly if an original menu is hidden, routed to the wrong editor, clipped, or escapes to a separate visible top-level window.

A green fixture does not qualify real file dialogs, crash recovery, non-X11 platforms, or public distribution.
