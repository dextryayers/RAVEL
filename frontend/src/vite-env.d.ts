/// <reference types="vite/client" />

declare global {
  interface Window {
    /** Present only inside the Tauri WebView (never in a plain browser). */
    __TAURI_INTERNALS__?: unknown;
  }
}

export {};
