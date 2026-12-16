// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import { host } from './bridge'

/** A short message in the app, which draws it as it draws its own. */
export function toast(text: string, tone: 'info' | 'success' | 'warning' | 'error' = 'info') {
  void host().notify(text, tone).catch(() => {})
}
