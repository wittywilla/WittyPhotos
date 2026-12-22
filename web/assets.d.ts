// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A text file is put into the page's script by the build (scripts/build.mjs), as its words.
declare module '*.txt' {
  const text: string
  export default text
}
