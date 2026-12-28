# UI Research Notes (PHASE-00 input to PHASE-01 shell)

Source: `ui-ux-pro-max` skill searches (2026-12-29) + PLAN §32/App. I (normative).

## Adopted from the skill

- **Visible focus on every interactive control**, including inside dialogs (ux/Focus States, High).
  → `--focus-ring: 2px solid var(--accent)` token; never `outline:none` without replacement.
- **Focus never obscured** by sticky bars/overlays (WCAG 2.2 AA minimum): top bar is in-flow
  (not overlaying), panels use `scroll-padding` where content scrolls under headers.
- **Native semantic controls with accessible names** (`<button aria-pressed>` over clickable
  `<div>`s; chips expose state). → All shell controls are real `<button>`/`<input>`.
- **Dark-mode-first, high-contrast text** (4.5:1 normal text) — agrees with PLAN App. I tokens;
  slate/charcoal families from the search corroborate the chosen palette direction.
- **Reduced motion**: functional transitions ≤120 ms, disabled under `prefers-reduced-motion`.

## Rejected / out of scope for this desktop workstation

- Landing-page pattern from `--design-system` (FAQ/hero) — wrong product class; the shell is
  a dense IDE frame, evaluated on task completion, not conversion.
- Mobile-only rules (safe areas, 44pt touch targets, Dynamic Type, API `gsap` motion) —
  desktop WebView app: keyboard + pointer are primary; density tokens (22/28px rows) stay.
- Green CTA accent (`#22C55E` "code dark + run green") — PLAN restricts accent to ONE
  restrained interactive colour; green remains a *status* colour only.

## Typography decision

Search suggested JetBrains Mono + IBM Plex Sans. PLAN App. I already mandates mono-with-tabular
numbers for addresses and a system sans stack. PHASE-01 shell uses system stacks (zero webfont
bytes, instant first paint, offline); JetBrains Mono/IBM Plex Sans become a PHASE-06 evaluation
behind the same tokens if system stacks fail legibility QA on the WebView matrix.

## PHASE-01 shell obligations (from PLAN §32.1 states)

Shell must honestly render: connecting → connected (real ping) / disconnected (retry),
no-project empty state (Create/Open), project-open state (real metadata), and error state
(message + hint from the B.4 wire codes). No decorative panels, no fake buttons.
