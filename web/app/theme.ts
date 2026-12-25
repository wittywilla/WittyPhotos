// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The look the app gives the page. The view bridge sets its design tokens on :root (--surface, --text,
// --accent ...), which the stylesheet reads; this keeps the look's mode on the page.
export type Theme = { mode: 'light' | 'dark'; tokens: Record<string, string | number> }

export function applyTheme(t: Partial<Theme> | undefined, root: HTMLElement = document.documentElement) {
  if (t?.mode) root.dataset.mode = t.mode
}
