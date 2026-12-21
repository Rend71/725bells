# 725Bells Responsive Interface Design

[Bahasa Indonesia](desain.md) | **English**

This document summarizes the clean-room visual direction for **725Bells**,
read as “Seven to Five Bells” — bells from seven in the morning to five
in the afternoon. **725Bells** is the primary name for school, office,
personal, and other scheduling; these initial screen designs use the
school case as the first example. No other product's logo, icons,
assets, or exact layout is copied.

## Screen principles

- **Desktop/laptop:** six-section navigation (Data, Alokasi, Aturan,
  Susun, Jadwal, Terbit — Data, Allocations, Rules, Arrange, Schedule,
  Publish), a dense weekly grid with sticky day/period headers, a
  collapsible panel of unplaced cards, filters, conflict warnings,
  solver progress, and a synchronization status bar.
- **Tablet:** three collapsible panels for the allocation list, the
  allocation form, and rules and lesson periods. The form shows
  multi-select class groups, participant groups, block size defaulting
  to 0, combined-parallel/separate mode, a card-pattern preview, and
  teacher load.
- **Phone:** a one-day view with a sticky day picker, group chips, large
  touch-friendly cards, a bottom sheet for unplaced cards and conflicts,
  and bottom navigation.

## Schedule grid

- Scrolling and zoom happen inside the grid area, not by shifting the
  whole page.
- Combined cards span the related group columns; block cards span period
  rows; breaks are separators a block may not cross.
- Besides drag-and-drop, there must be a tap-card-then-tap-target-slot
  path, a conflict preview, and undo. This path matters for touch and
  accessibility.
- Large grids need virtualization to stay light.

## Visual system

- Default visual language **Institutional**: Plus Jakarta Sans, a pale
  sidebar in light mode, deep navy surfaces in dark mode, the active
  menu as a contrast block, teal accents, white/navy cards with 12px
  radius, 8px-radius controls, fine lines, and sparing shadows.
- Schedule cards use soft tints in light mode and dark tints in dark
  mode, always with a left accent line and text labels for blocks,
  combined cards, warnings, and conflicts. Status must never be
  distinguished by color alone.
- Tabular period numerals, legible line icons, a visible focus ring, and
  touch targets of at least 44 px on phone/tablet.
- Light/dark tokens and their contrast test results are in
  [palet.en.md](palet.en.md).
- The interface is available in Bahasa Indonesia and English via an
  always-reachable ID | EN switcher. Switching language does not reload
  the app and does not change the user's data content.
- Buttons use a sparing light layer: top highlight, bottom bevel,
  contact shadow, and a very thin halo on the primary action; secondary
  controls are calmer. Selected states stay readable from label and
  contrast, not glow alone. Inspiration sources and adaptation limits
  are recorded in [tauri-prototipe.en.md](tauri-prototipe.en.md).
- The open 725Bells core can be reused by an internal or private system
  with its own theme and data. A reuser's theme, logo, identity, and
  data do not enter this public repository.

## Implementation boundaries

The Rust core does not depend on the UI. The same view state serves web,
desktop, and Android: filters, selected day/group, zoom, card panel,
solver status, and synchronization status. The app-shell choice (for
example Tauri or a web wrapper) is decided from evidence about offline
and solver needs, not from pictures alone.
