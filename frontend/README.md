# RAVEL Frontend

Lit Web Components + strict TypeScript on Vite, hosted by Tauri 2
(PLAN ADR-0001/0012). No React, no Monaco.

## Develop

```bash
npm ci
npm run build        # tsc --noEmit + vite build → dist/
npm run typecheck    # strict tsc only
npm run dev          # Vite on http://localhost:1420 (Tauri devUrl)
```

In a plain browser there is **no backend**: the shell renders the honest
disconnected state (the Rust core is unreachable outside the Tauri
WebView). Open the desktop app (`cargo tauri dev` from the workspace root,
or the packaged build) for live IPC. No mock backend is ever substituted.

## Layout (PLAN §15)

```text
src/
  main.ts                  entrypoint: tokens + shell mount + first connect
  styles/                  tokens.css (App. I theme/density tokens), base.css
  contracts/dto.ts         wire DTO mirrors + runtime guards (unknown → narrow)
  services/ipc-client.ts   the ONLY Tauri invoke wrapper (validate/timeout/errors)
  stores/                  project-store (connection/project view state),
                           ui-store (theme/density/session log)
  shell/                   ravel-app (frame + layout persistence + shortcuts),
                           topbar (status chips + quick actions)
  panels/                  project / centre / settings / console panels
editors/ graphs/           arrive PHASE-06/07 (CodeMirror 6, Sigma.js) —
                           deliberately absent until they have real services
```

## Rules

- Domain state lives in Rust; stores hold view state only.
- Every IPC response passes a `contracts/dto.ts` guard; errors surface as
  typed `ApiError` (message + hint rendered verbatim, never swallowed).
- Components unsubscribe from stores on `disconnectedCallback`.
- Styling comes exclusively from `styles/tokens.css` custom properties
  (dark/light × comfortable/compact density); no hardcoded colours.
- Every interactive element is a semantic control with a visible focus
  ring and an accessible name; status is never colour-only.

## Stack pins

Node 20 LTS (`.nvmrc`), Lit 3.3, Vite 6.4, TypeScript 5.9,
`@tauri-apps/api` 2.13 — exact resolution in `package-lock.json` (committed).
