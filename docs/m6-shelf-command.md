# M.6.1–M.6.10 — initial native Shelf and Command Palette

Base 566de10a3bf2eac062aa1f0bfdc0980c296a4488. Native host-owned panel, no separate window, no WebView. Existing project metadata and native linking coordinator remain authoritative. No original ArtCraft source or Cargo lockfile changes.

| Phase | Scope |
|---|---|
| M6.1 | Project-scoped typed Shelf index |
| M6.2 | Actual M3 shared asset metadata and current package availability |
| M6.3 | Recent explicit inspections, bounded and deduplicated (not native-open history) |
| M6.4 | Local session pins, project isolation and removal pruning |
| M6.5 | Bounded case-insensitive document/asset/category search and filters |
| M6.6 | Typed Command Palette with single-result Enter action |
| M6.7 | Context-specific Home, Links, Shelf, Link Artwork allowlist; no arbitrary shell commands |
| M6.8 | Existing Photo→Film native publication/link command exposed; generic direct shelf insertion intentionally disabled |
| M6.9 | Ctrl+K when Mosaic chrome owns focus, Escape return, native peer hidden during panel |
| M6.10 | Native project Shelf and command palette tests, prior regression gates retained |

Private fixtures only. Pins and recent inspection state reset when leaving project; no persistent library or genuine native-open recency. No arbitrary paths exposed to peers, no automatic insertion or native document reopening from package, no global shortcut grab, no claim of seven-engine asset insertion. Photo-to-Film publication is existing fixed native adapter. Command Palette exposes it only with current eligible source and saved destination; runtime test checks availability and executes Navigator command, retaining actual M5 native transfer test. Production file admission, persisted pins and history, verified all-seven import adapters, package-native session integration and screen-reader testing remain. No production launch migration.
